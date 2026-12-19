use crate::diagnose_err;
use crate::error::DiagnosticError;
use crate::platform::new_command;
use crate::tempfile::TempFile;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

pub(crate) const IFD_FLVALSIG_U32: u32 = 0x0FF0_A55A;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeInfo {
    pub found: bool,
    pub platform: String,
    pub ifd_valid: bool,
    pub freg2_base: Option<usize>,
    pub freg2_limit: Option<usize>,
    pub offset: String,
    pub size_kb: usize,
    pub version: String,
    pub status: String,
}

impl Default for MeInfo {
    fn default() -> Self {
        Self {
            found: false,
            platform: "Non-Intel / Unknown".to_string(),
            ifd_valid: false,
            freg2_base: None,
            freg2_limit: None,
            offset: "Not Found".to_string(),
            size_kb: 0,
            version: "Unknown".to_string(),
            status: "Unknown".to_string(),
        }
    }
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    let slice = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn find_ifd_pos(data: &[u8]) -> Option<usize> {
    if read_u32_le(data, 0x10) == Some(IFD_FLVALSIG_U32) {
        Some(0x10)
    } else if read_u32_le(data, 0x00) == Some(IFD_FLVALSIG_U32) {
        Some(0x00)
    } else {
        None
    }
}

pub(crate) fn parse_ifd_freg2(data: &[u8]) -> Option<(usize, usize)> {
    let ifd_pos = find_ifd_pos(data)?;
    let flmap0 = read_u32_le(data, ifd_pos + 4)?;
    let frba = (((flmap0 >> 16) & 0xFF) as usize) * 0x10;
    let freg2_off = if frba > 0 && frba + 12 <= data.len() { frba + 8 } else { 0x48 };
    let freg2 = read_u32_le(data, freg2_off)?;
    let base = ((freg2 & 0x7FFF) as usize) * 0x1000;
    let limit = (((freg2 >> 16) & 0x7FFF) as usize) * 0x1000 + 0xFFF;
    // Region ME tidak pernah menimpa IFD 4 KB pertama (0x0000..0x0FFF).
    if base >= 0x1000 && base < limit && limit < data.len() {
        Some((base, limit))
    } else {
        None
    }
}

fn re_me_ver() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(\d{1,2}\.\d{1,2}\.\d{1,2}\.\d{4})\b").expect("me ver"))
}

pub fn analyze_me_region(data: &[u8]) -> MeInfo {
    let mut info = MeInfo::default();
    if data.is_empty() {
        return info;
    }

    let ifd_pos = find_ifd_pos(data);
    let freg2 = parse_ifd_freg2(data);
    info.ifd_valid = ifd_pos.is_some();
    if let Some((base, limit)) = freg2 {
        info.freg2_base = Some(base);
        info.freg2_limit = Some(limit);
        info.size_kb = (limit - base + 1) / 1024;
    }

    // Prioritaskan $FPT di dalam rentang FREG2 valid agar tidak tertipu teks $FPT di luar region ME.
    let fpt_pos = match freg2 {
        Some((b, l)) => data[b..=l].windows(4).position(|w| w == b"$FPT").map(|rel| b + rel),
        None => data.windows(4).position(|w| w == b"$FPT"),
    };

    if let Some(pos) = fpt_pos {
        info.found = true;
        info.platform = if info.ifd_valid { "Intel IFD" } else { "Intel ME (No IFD)" }.to_string();
        info.offset = format!("0x{:08X}", pos);

        let end = (pos + 512).min(data.len());
        let ascii: String = data[pos..end]
            .iter()
            .map(|&b| if (0x20..=0x7E).contains(&b) { b as char } else { ' ' })
            .collect();
        info.version = re_me_ver()
            .find(&ascii)
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "Intel ME (Generic)".to_string());

        if info.size_kb == 0 {
            info.size_kb = 2048;
        }

        info.status = match read_u32_le(data, pos + 0x14) {
            Some(entries) if entries == 0 || entries > 128 => "Clean / Unconfigured".to_string(),
            Some(_) => "Initialized (Dirty)".to_string(),
            None => "Unknown (header terlalu pendek)".to_string(),
        };
    } else if info.ifd_valid {
        info.platform = "Intel IFD".to_string();
        info.status = "IFD Valid ($FPT Tidak Ditemukan)".to_string();
    }

    info
}

pub fn extract_me_bytes(data: &[u8]) -> Result<Vec<u8>, DiagnosticError> {
    let (base, limit) = parse_ifd_freg2(data).ok_or_else(|| {
        diagnose_err!(
            "ERR_ME_NO_IFD_0x308",
            "Dump tidak memiliki Intel Flash Descriptor (IFD/FREG2) yang valid",
            format!("buffer_len: {}", data.len())
        )
    })?;
    Ok(data[base..=limit].to_vec())
}

pub fn replace_me_bytes(data: &[u8], donor: &[u8]) -> Result<Vec<u8>, DiagnosticError> {
    let (base, limit) = parse_ifd_freg2(data).ok_or_else(|| {
        diagnose_err!(
            "ERR_ME_NO_IFD_0x308",
            "Dump tidak memiliki Intel Flash Descriptor (IFD/FREG2) yang valid",
            format!("buffer_len: {}", data.len())
        )
    })?;
    let slot_size = limit - base + 1;
    if donor.is_empty() || donor.len() > slot_size {
        return Err(diagnose_err!(
            "ERR_ME_DONOR_INVALID_0x309",
            format!("Ukuran donor ME tidak valid: {} byte (slot FREG2: {} byte)", donor.len(), slot_size),
            format!("donor_len: {}, slot_size: {}", donor.len(), slot_size)
        ));
    }
    if find_ifd_pos(donor).is_some() {
        return Err(diagnose_err!(
            "ERR_ME_DONOR_INVALID_0x309",
            "File donor berisi full BIOS dump (FLVALSIG terdeteksi), bukan ME region murni",
            format!("donor_len: {}", donor.len())
        ));
    }
    let has_fpt = donor.get(0x00..0x04) == Some(b"$FPT") || donor.get(0x10..0x14) == Some(b"$FPT");
    if !has_fpt {
        return Err(diagnose_err!(
            "ERR_ME_DONOR_INVALID_0x309",
            "File donor tidak memuat header $FPT pada offset 0x00 maupun 0x10",
            format!("donor_len: {}", donor.len())
        ));
    }

    let mut out = data.to_vec();
    out[base..base + donor.len()].copy_from_slice(donor);
    if base + donor.len() <= limit {
        out[base + donor.len()..=limit].fill(0xFF);
    }
    Ok(out)
}

pub fn clean_me_with_script(
    data: &[u8],
    mode: &str,
    python_bin: &str,
    script_path: &Path,
) -> Result<Vec<u8>, DiagnosticError> {
    if data.is_empty() {
        return Err(diagnose_err!("ERR_BUFFER_EMPTY_0x106", "Buffer BIOS kosong - Read atau Load File terlebih dahulu", "data_len: 0"));
    }
    let soft_flag = match mode {
        "python_strip" => false,
        "python_soft" => true,
        _ => {
            return Err(diagnose_err!(
                "ERR_ME_MODE_UNSUPPORTED_0x307",
                "Mode ME Clean tidak didukung (gunakan python_strip atau python_soft)",
                format!("mode: {}", mode)
            ));
        }
    };
    if !script_path.exists() {
        return Err(diagnose_err!(
            "ERR_ME_SPAWN_FAIL_0x306",
            "Skrip me_cleaner.py tidak ditemukan di resource aplikasi",
            format!("script_path: {}", script_path.display())
        ));
    }

    let tin = TempFile::with_data("me_in", "bin", data)
        .map_err(|e| diagnose_err!("ERR_ME_TEMP_IO_0x303", "Gagal menulis temp input ME", e.to_string()))?;
    let tout = TempFile::new("me_out", "bin")
        .map_err(|e| diagnose_err!("ERR_ME_TEMP_IO_0x303", "Gagal membuat temp output ME", e.to_string()))?;

    let script_str = script_path.to_string_lossy().into_owned();
    let in_str = tin.path_str();
    let out_str = tout.path_str();

    let mut args: Vec<&str> = vec![&script_str];
    if soft_flag {
        args.push("-S");
    }
    args.push(&in_str);
    args.push("-O");
    args.push(&out_str);

    let output = new_command(python_bin).args(&args).output().map_err(|e| {
        diagnose_err!("ERR_ME_SPAWN_FAIL_0x306", "Gagal menjalankan Python untuk me_cleaner.py", format!("{}: {}", python_bin, e))
    })?;

    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(diagnose_err!(
            "ERR_ME_PYTHON_FAIL_0x305",
            "me_cleaner.py gagal memproses image BIOS",
            format!("{}\n{}", stdout.trim(), stderr.trim()).trim().to_string()
        ));
    }

    let cleaned = fs::read(tout.path())
        .map_err(|e| diagnose_err!("ERR_ME_READ_OUT_0x304", "Gagal membaca hasil output ME Cleaner", e.to_string()))?;
    if cleaned.is_empty() {
        return Err(diagnose_err!("ERR_ME_READ_OUT_0x304", "Output hasil ME Cleaner kosong (0 byte)", format!("mode: {}", mode)));
    }
    Ok(cleaned)
}
