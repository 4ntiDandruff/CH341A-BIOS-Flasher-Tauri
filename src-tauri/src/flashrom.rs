use crate::chips::ChipInfo;
use crate::diagnose_err;
use crate::diff::md5_hex;
use crate::error::DiagnosticError;
use crate::state::AppState;
use crate::tempfile::TempFile;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader};
use crate::platform::{check_ch341a_usb, flashrom_bin, new_command, CH341A_USB_ID};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Instant;
use tauri::Emitter;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectResult {
    pub detected: bool,
    pub chips: Vec<String>,
    pub selected: String,
    pub chip_info: ChipInfo,
    pub raw_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpResult {
    pub ok: bool,
    pub message: String,
    pub duration_ms: u64,
    pub raw_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WpStatus {
    pub supported: bool,
    pub enabled: bool,
    pub mode: String,
    pub range: String,
    pub raw_output: String,
}

#[derive(Debug, Clone, Serialize)]
struct ProgressPayload {
    percent: f64,
    stage: String,
}

#[derive(Debug, Clone, Serialize)]
struct LogPayload {
    message: String,
}

pub fn emit_log(window: &tauri::Window, msg: &str) {
    let _ = window.emit("operation-log", LogPayload { message: msg.to_string() });
}

fn emit_progress(window: &tauri::Window, percent: f64, stage: &str) {
    let _ = window.emit(
        "operation-progress",
        ProgressPayload { percent: percent.clamp(0.0, 100.0), stage: stage.to_string() },
    );
}

pub fn parse_progress(line: &str) -> Option<f64> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\d{1,3})%").expect("progress regex"))
        .captures(line)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .map(|v| v.clamp(0.0, 100.0))
}

pub fn parse_detect_output(combined: &str) -> Vec<String> {
    static RE_FOUND: OnceLock<Regex> = OnceLock::new();
    static RE_ALL: OnceLock<Regex> = OnceLock::new();
    static RE_Q: OnceLock<Regex> = OnceLock::new();
    let re_found = RE_FOUND.get_or_init(|| Regex::new(r#"(?:Found|Detected|Identified)\s+.*?chip\s+"([^"]+)""#).expect("r1"));
    let mut chips = Vec::new();
    for cap in re_found.captures_iter(combined) {
        let n = cap[1].trim().to_string();
        if !n.is_empty() && !chips.contains(&n) {
            chips.push(n);
        }
    }
    if chips.is_empty() {
        if let Some(pos) = combined.find("Multiple flash chip definitions match") {
            let re_all = RE_ALL.get_or_init(|| Regex::new(r#""([^"]+)""#).expect("r2"));
            for cap in re_all.captures_iter(&combined[pos..]) {
                let n = cap[1].trim().to_string();
                if n.len() >= 4 && !n.contains(' ') && !chips.contains(&n) {
                    chips.push(n);
                }
            }
        }
    }
    if chips.is_empty() && !combined.to_lowercase().contains("no eeprom/flash device found") {
        let re_q = RE_Q.get_or_init(|| Regex::new(r#""([A-Z][A-Za-z0-9_.-]+\d+[A-Za-z0-9_./()-]*)""#).expect("r3"));
        for cap in re_q.captures_iter(combined) {
            let n = cap[1].trim().to_string();
            let low = n.to_ascii_lowercase();
            if !low.starts_with("ch341a") && !chips.contains(&n) {
                chips.push(n);
            }
        }
    }
    chips
}

pub fn parse_verify_output(output: &str) -> Result<String, DiagnosticError> {
    let upper = output.to_uppercase();
    let ok = upper.contains("VERIFIED")
        || upper.contains("VERIFICATION SUCCESSFUL")
        || (upper.contains("VERIFY") && upper.contains("SUCCESS"));
    if ok && !upper.contains("FAILED") && !upper.contains("MISMATCH") && !upper.contains("DOES NOT MATCH") {
        Ok("VERIFIED".to_string())
    } else {
        Err(diagnose_err!(
            "ERR_VERIFY_MISMATCH_0x103",
            "Verifikasi gagal: isi chip tidak cocok dengan buffer",
            output.trim().to_string()
        ))
    }
}

pub fn check_blank_bytes(bytes: &[u8]) -> Result<(), DiagnosticError> {
    if bytes.is_empty() {
        return Err(diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Hasil baca chip kosong (0 byte)", "empty"));
    }
    if let Some((off, &val)) = bytes.iter().enumerate().find(|(_, &b)| b != 0xFF) {
        return Err(diagnose_err!(
            "ERR_BLANK_NOT_EMPTY_0x107",
            format!("Chip tidak kosong: byte 0x{:02X} ditemukan pada offset 0x{:08X}", val, off),
            format!("first_non_ff: 0x{:08X}, value: 0x{:02X}", off, val)
        ));
    }
    Ok(())
}

pub fn parse_wp_output(output: &str) -> WpStatus {
    static RE_ZERO_LEN: OnceLock<Regex> = OnceLock::new();
    let (mut mode, mut range) = ("unknown".to_string(), "unknown".to_string());
    for line in output.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("Protection mode:") {
            mode = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Protection range:") {
            range = v.trim().to_string();
        }
    }
    let supported = !output.to_lowercase().contains("not supported") && mode != "unknown";
    let re_zero = RE_ZERO_LEN.get_or_init(|| Regex::new(r"(?i)\b(?:length|len)=(?:0x0+|0)\b").expect("wp zero"));
    let range_empty = range == "unknown" || range.to_lowercase().contains("(none)") || re_zero.is_match(&range);
    let enabled = supported && (!mode.eq_ignore_ascii_case("disabled") || !range_empty);
    WpStatus { supported, enabled, mode, range, raw_output: output.trim().to_string() }
}

pub fn validate_passes(passes: u8) -> Result<u8, DiagnosticError> {
    if (1..=3).contains(&passes) {
        Ok(passes)
    } else {
        Err(diagnose_err!("ERR_READ_INVALID_PASS_0x111", "Jumlah pass Safe Read wajib 1, 2, atau 3", format!("passes: {}", passes)))
    }
}

pub fn verify_multipass_md5(dumps: &[Vec<u8>]) -> Result<Vec<u8>, DiagnosticError> {
    let first = dumps.first().filter(|d| !d.is_empty()).ok_or_else(|| {
        diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Hasil baca chip kosong", "pass 1 empty")
    })?;
    let ref_hash = md5_hex(first);
    for (idx, dump) in dumps.iter().enumerate().skip(1) {
        let h = md5_hex(dump);
        if h != ref_hash {
            return Err(diagnose_err!(
                "ERR_READ_UNSTABLE_0x108",
                format!("Safe Read tidak stabil: MD5 pass #{} berbeda dari pass #1", idx + 1),
                format!("pass1_md5={}, pass{}_md5={}", ref_hash, idx + 1, h)
            ));
        }
    }
    Ok(first.clone())
}

pub fn check_usb_present() -> bool {
    check_ch341a_usb()
}

pub fn ensure_usb() -> Result<(), DiagnosticError> {
    if check_usb_present() {
        Ok(())
    } else {
        Err(diagnose_err!("ERR_HW_NO_USB_0x101", "Programmer CH341A USB (1a86:5512) tidak terdeteksi", format!("usb({CH341A_USB_ID}): not found")))
    }
}

pub fn selected_chip_or_err(state: &AppState) -> Result<String, DiagnosticError> {
    state.lock_inner()?.selected_chip.clone().ok_or_else(|| {
        diagnose_err!("ERR_CHIP_EMPTY_0x105", "Chip belum dipilih - jalankan Detect Chip terlebih dahulu", "selected_chip: None")
    })
}

pub fn run_flashrom_raw(args: &[&str], allow_nonzero: bool) -> Result<(bool, String), DiagnosticError> {
    let out = new_command(flashrom_bin()).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).output().map_err(|e| {
        diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Gagal menjalankan binary flashrom", format!("args={:?}, err={}", args, e))
    })?;
    let combined = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).trim().to_string();
    if out.status.success() || allow_nonzero {
        Ok((out.status.success(), combined))
    } else {
        Err(diagnose_err!("ERR_FLASHROM_EXEC_0x104", format!("flashrom keluar dengan kode {:?}", out.status.code()), combined))
    }
}

pub fn run_flashrom_streaming(
    args: &[&str],
    window: &tauri::Window,
    stage: &str,
    p_start: f64,
    p_end: f64,
) -> Result<String, DiagnosticError> {
    emit_log(window, &format!("Menjalankan: flashrom {}", args.join(" ")));
    emit_progress(window, p_start, stage);
    let mut child = new_command(flashrom_bin()).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| {
        diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Gagal menjalankan flashrom", e.to_string())
    })?;
    let spawn_reader = |pipe: Box<dyn std::io::Read + Send>, win: tauri::Window, stg: String| {
        std::thread::spawn(move || {
            let mut lines = Vec::new();
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if let Some(pct) = parse_progress(&line) {
                    emit_progress(&win, p_start + (pct / 100.0) * (p_end - p_start), &stg);
                }
                emit_log(&win, &line);
                lines.push(line);
            }
            lines.join("\n")
        })
    };
    let out_h = child.stdout.take().map(|s| spawn_reader(Box::new(s), window.clone(), stage.to_string()));
    let err_h = child.stderr.take().map(|s| spawn_reader(Box::new(s), window.clone(), stage.to_string()));
    let wait_res = child.wait();
    let combined = format!(
        "{}\n{}",
        out_h.and_then(|h| h.join().ok()).unwrap_or_default(),
        err_h.and_then(|h| h.join().ok()).unwrap_or_default()
    ).trim().to_string();
    let status = wait_res.map_err(|e| diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Gagal menunggu flashrom", e.to_string()))?;
    if status.success() {
        emit_progress(window, p_end, stage);
        Ok(combined)
    } else {
        Err(diagnose_err!("ERR_FLASHROM_EXEC_0x104", format!("{} gagal (exit {:?})", stage, status.code()), combined))
    }
}

pub fn exec_read_multipass(chip: &str, passes: u8, window: &tauri::Window) -> Result<Vec<u8>, DiagnosticError> {
    let step = 100.0 / f64::from(passes);
    let (mut first_dump, mut ref_hash) = (Vec::new(), String::new());
    for idx in 0..passes {
        let tmp = TempFile::new("bios_read", "bin").map_err(|e| diagnose_err!("ERR_IO_FILE_0x401", "Gagal membuat temp read", e.to_string()))?;
        let p_str = tmp.path_str();
        let stage = if passes == 1 { "Membaca Chip".to_string() } else { format!("Safe Read Pass {}/{}", idx + 1, passes) };
        let p0 = f64::from(idx) * step;
        run_flashrom_streaming(&["-p", "ch341a_spi", "-c", chip, "-r", &p_str], window, &stage, p0, p0 + step)?;
        let dump = fs::read(tmp.path()).map_err(|e| diagnose_err!("ERR_IO_FILE_0x401", "Gagal membaca temp dump", e.to_string()))?;
        if dump.is_empty() { return Err(diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Hasil baca chip kosong", format!("pass {} empty", idx + 1))); }
        let h = md5_hex(&dump);
        if idx == 0 { ref_hash = h; first_dump = dump; } else if h != ref_hash {
            return Err(diagnose_err!("ERR_READ_UNSTABLE_0x108", format!("Safe Read tidak stabil: MD5 pass #{} berbeda dari pass #1", idx + 1), format!("pass1_md5={ref_hash}, pass{}_md5={h}", idx + 1)));
        }
    }
    if first_dump.is_empty() { Err(diagnose_err!("ERR_FLASHROM_EXEC_0x104", "Hasil baca chip kosong", "pass 1 empty")) } else { Ok(first_dump) }
}

pub fn exec_instant_flash(chip: &str, data: &[u8], window: &tauri::Window) -> Result<OpResult, DiagnosticError> {
    let t0 = Instant::now();
    let tmp = TempFile::with_data("bios_instant", "bin", data).map_err(|e| diagnose_err!("ERR_IO_FILE_0x401", "Gagal membuat temp Instant Mode", e.to_string()))?;
    let p_str = tmp.path_str();
    let out_e = run_flashrom_streaming(&["-p", "ch341a_spi", "-c", chip, "-E"], window, "Instant 1/3: Erase", 0.0, 33.0)?;
    let out_w = run_flashrom_streaming(&["-p", "ch341a_spi", "-c", chip, "-w", &p_str], window, "Instant 2/3: Write", 33.0, 66.0)?;
    let out_v = run_flashrom_streaming(&["-p", "ch341a_spi", "-c", chip, "-v", &p_str], window, "Instant 3/3: Verify", 66.0, 100.0)
        .map_err(|e| diagnose_err!("ERR_INSTANT_VERIFY_0x109", "Instant Mode gagal pada tahap Verify", e.context))?;
    parse_verify_output(&out_v).map_err(|e| diagnose_err!("ERR_INSTANT_VERIFY_0x109", "Instant Mode gagal verifikasi akhir", e.context))?;
    Ok(OpResult {
        ok: true,
        message: "Instant Mode selesai: Erase, Write, dan Verify 100% cocok".to_string(),
        duration_ms: t0.elapsed().as_millis() as u64,
        raw_output: format!("{out_e}\n{out_w}\n{out_v}"),
    })
}
