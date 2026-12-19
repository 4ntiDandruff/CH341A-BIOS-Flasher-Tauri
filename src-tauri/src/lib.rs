pub mod chips;
pub mod diff;
pub mod dmi;
pub mod error;
pub mod flashrom;
pub mod hex;
pub mod me;
pub mod state;
pub mod tempfile;

#[cfg(test)]
mod tests;

use crate::chips::{lookup_chip, resolve_resource, validate_chip_name, ChipInfo};
use crate::diff::{compute_diff, md5_hex, CompareResult};
use crate::dmi::{inject_dmi_bytes, overwrite_dmi_in_place};
use crate::error::DiagnosticError;
use crate::flashrom::{check_blank_bytes, check_usb_present, emit_log, ensure_usb, exec_instant_flash, exec_read_multipass, parse_detect_output, parse_verify_output, parse_wp_output, run_flashrom_raw, run_flashrom_streaming, selected_chip_or_err, validate_passes, DetectResult, OpResult, WpStatus};
use crate::hex::{build_hex_page, search_buffer, HexPage, SearchHit};
use crate::me::{clean_me_with_script, extract_me_bytes, replace_me_bytes};
use crate::state::{basename_of, read_bounded_file, write_bounded_file, AppState, BackupResult, BufferSummary, MAX_BIOS_BYTES, MAX_LOG_BYTES};
use crate::tempfile::TempFile;
use std::fs;
use std::time::Instant;
use tauri::Manager;

async fn run_blocking<T: Send + 'static, F: FnOnce() -> Result<T, DiagnosticError> + Send + 'static>(f: F) -> Result<T, DiagnosticError> {
    tauri::async_runtime::spawn_blocking(f).await
        .map_err(|e| diagnose_err!("ERR_HW_BUSY_0x100", "Worker thread gagal diselesaikan", e.to_string()))?
}

async fn with_hw_chip<T: Send + 'static, F: FnOnce(&AppState, String) -> Result<T, DiagnosticError> + Send + 'static>(app: tauri::AppHandle, f: F) -> Result<T, DiagnosticError> {
    run_blocking(move || {
        let state = app.state::<AppState>();
        let _lock = state.acquire_hw_lock()?;
        ensure_usb()?;
        let chip = selected_chip_or_err(&state)?;
        f(&state, chip)
    }).await
}

fn op_ok(message: &str, t0: Instant, raw_output: String) -> OpResult {
    OpResult { ok: true, message: message.to_string(), duration_ms: t0.elapsed().as_millis() as u64, raw_output }
}

fn run_buf_op(state: &AppState, chip: &str, flag: &str, stage: &str, window: &tauri::Window) -> Result<String, DiagnosticError> {
    let tmp = TempFile::with_data("bios_op", "bin", &state.require_buf()?)
        .map_err(|e| diagnose_err!("ERR_IO_FILE_0x401", "Gagal membuat temp file operasi", e.to_string()))?;
    let p = tmp.path_str();
    run_flashrom_streaming(&["-p", "ch341a_spi", "-c", chip, flag, &p], window, stage, 0.0, 100.0)
}

#[tauri::command]
async fn check_usb() -> bool {
    tauri::async_runtime::spawn_blocking(check_usb_present).await.unwrap_or(false)
}

#[tauri::command]
async fn detect_chip(window: tauri::Window, app: tauri::AppHandle) -> Result<DetectResult, DiagnosticError> {
    run_blocking(move || {
        let state = app.state::<AppState>();
        let _lock = state.acquire_hw_lock()?;
        ensure_usb()?;
        emit_log(&window, "Mendeteksi chip SPI lewat CH341A...");
        let clear = || if let Ok(mut g) = state.lock_inner() { g.selected_chip = None; g.chip_info = None; };
        let (_, combined) = run_flashrom_raw(&["-p", "ch341a_spi"], true).inspect_err(|_| clear())?;
        let chips = parse_detect_output(&combined);
        if chips.is_empty() {
            clear();
            let low = combined.to_lowercase();
            let code = if low.contains("permission denied") || low.contains("couldn't open") { "ERR_FLASHROM_EXEC_0x104" } else { "ERR_HW_NO_CHIP_0x102" };
            return Err(diagnose_err!(code, "Chip SPI tidak terdeteksi - cek klip/soket dan voltase", combined));
        }
        let selected = chips[0].clone();
        let chip_info = lookup_chip(&state.chip_db(&app), &selected);
        let mut g = state.lock_inner()?;
        g.selected_chip = Some(selected.clone());
        g.chip_info = Some(chip_info.clone());
        Ok(DetectResult { detected: true, chips, selected, chip_info, raw_output: combined })
    }).await
}

#[tauri::command]
fn select_chip(chip: String, app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Result<ChipInfo, DiagnosticError> {
    state.ensure_not_busy()?;
    let valid = validate_chip_name(&chip)?;
    let info = lookup_chip(&state.chip_db(&app), &valid);
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    g.selected_chip = Some(valid);
    g.chip_info = Some(info.clone());
    Ok(info)
}

#[tauri::command]
async fn read_bios(passes: u8, window: tauri::Window, app: tauri::AppHandle) -> Result<BufferSummary, DiagnosticError> {
    validate_passes(passes)?;
    with_hw_chip(app, move |state, chip| {
        let data = exec_read_multipass(&chip, passes, &window)?;
        let mut g = state.lock_inner()?;
        g.replace_buffer(data, format!("chip:{chip}"), false, false);
        Ok(g.summary())
    }).await
}

#[tauri::command]
async fn write_bios(window: tauri::Window, app: tauri::AppHandle) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |state, chip| {
        let t0 = Instant::now();
        let raw = run_buf_op(state, &chip, "-w", "Menulis Chip", &window)?;
        Ok(op_ok("Penulisan firmware ke chip selesai", t0, raw))
    }).await
}

#[tauri::command]
async fn verify_bios(window: tauri::Window, app: tauri::AppHandle) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |state, chip| {
        let t0 = Instant::now();
        let raw = run_buf_op(state, &chip, "-v", "Verifikasi Chip", &window).map_err(|e| {
            let u = e.context.to_uppercase();
            if u.contains("FAILED") || u.contains("MISMATCH") || u.contains("DOES NOT MATCH") {
                diagnose_err!("ERR_VERIFY_MISMATCH_0x103", "Verifikasi gagal: isi chip berbeda dari buffer", e.context)
            } else { e }
        })?;
        Ok(op_ok(&parse_verify_output(&raw)?, t0, raw))
    }).await
}

#[tauri::command]
async fn erase_bios(window: tauri::Window, app: tauri::AppHandle) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        let t0 = Instant::now();
        let raw = run_flashrom_streaming(&["-p", "ch341a_spi", "-c", &chip, "-E"], &window, "Menghapus Chip", 0.0, 100.0)?;
        Ok(op_ok("Chip berhasil dihapus (buffer RAM dipertahankan)", t0, raw))
    }).await
}

#[tauri::command]
async fn blank_check_bios(window: tauri::Window, app: tauri::AppHandle) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        let t0 = Instant::now();
        let tmp = TempFile::new("bios_blank", "bin").map_err(|e| diagnose_err!("ERR_IO_FILE_0x401", "Gagal membuat temp blank check", e.to_string()))?;
        let p = tmp.path_str();
        let raw = run_flashrom_streaming(&["-p", "ch341a_spi", "-c", &chip, "-r", &p], &window, "Blank Check", 0.0, 100.0)?;
        let bytes = fs::read(tmp.path()).map_err(|e| diagnose_err!("ERR_IO_FILE_0x401", "Gagal baca temp blank", e.to_string()))?;
        check_blank_bytes(&bytes)?;
        Ok(op_ok("BLANK_OK: Seluruh byte chip bernilai 0xFF", t0, raw))
    }).await
}

#[tauri::command]
async fn instant_flash(window: tauri::Window, app: tauri::AppHandle) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |state, chip| exec_instant_flash(&chip, &state.require_buf()?, &window)).await
}

#[tauri::command]
async fn check_wp(app: tauri::AppHandle) -> Result<WpStatus, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        let (_, raw) = run_flashrom_raw(&["-p", "ch341a_spi", "-c", &chip, "--wp-status"], false)
            .map_err(|e| diagnose_err!("ERR_WP_OPERATION_0x110", "Gagal membaca status Write-Protect", e.context))?;
        Ok(parse_wp_output(&raw))
    }).await
}

#[tauri::command]
async fn disable_wp(window: tauri::Window, app: tauri::AppHandle) -> Result<WpStatus, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        run_flashrom_streaming(&["-p", "ch341a_spi", "-c", &chip, "--wp-disable"], &window, "Membuka Write-Protect", 0.0, 60.0)
            .map_err(|e| diagnose_err!("ERR_WP_OPERATION_0x110", "Gagal membuka Write-Protect chip", e.context))?;
        let (_, raw) = run_flashrom_raw(&["-p", "ch341a_spi", "-c", &chip, "--wp-status"], false)
            .map_err(|e| diagnose_err!("ERR_WP_OPERATION_0x110", "Gagal cek ulang status Write-Protect", e.context))?;
        Ok(parse_wp_output(&raw))
    }).await
}

#[tauri::command]
fn load_file(path: String, state: tauri::State<'_, AppState>) -> Result<BufferSummary, DiagnosticError> {
    state.ensure_not_busy()?;
    let data = read_bounded_file(&path, MAX_BIOS_BYTES, "ERR_IO_FILE_0x401")?;
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    g.replace_buffer(data, basename_of(&path), true, false);
    Ok(g.summary())
}

#[tauri::command]
fn backup_bios(path: String, state: tauri::State<'_, AppState>) -> Result<BackupResult, DiagnosticError> {
    let data = state.require_buf()?;
    let written_md5 = md5_hex(&data);
    write_bounded_file(&path, &data, MAX_BIOS_BYTES)?;
    let mut g = state.lock_inner()?;
    if g.md5 == written_md5 { g.mark_saved(basename_of(&path)); }
    Ok(BackupResult { path, md5: written_md5, size_bytes: data.len() })
}

#[tauri::command]
fn get_buffer_summary(state: tauri::State<'_, AppState>) -> Result<BufferSummary, DiagnosticError> { Ok(state.lock_inner()?.summary()) }

#[tauri::command]
fn get_hex_page(offset: usize, limit: usize, state: tauri::State<'_, AppState>) -> Result<HexPage, DiagnosticError> {
    let g = state.lock_inner()?;
    build_hex_page(&g.data, &g.diff_offsets, offset, limit)
}

#[tauri::command]
fn search_hex(query: String, start_offset: usize, state: tauri::State<'_, AppState>) -> Result<SearchHit, DiagnosticError> {
    search_buffer(&state.lock_inner()?.data, &query, start_offset)
}

#[tauri::command]
fn save_diagnostic_log(path: String, content: String) -> Result<String, DiagnosticError> {
    write_bounded_file(&path, content.as_bytes(), MAX_LOG_BYTES)?;
    Ok(path)
}

#[tauri::command]
fn compare_file(path: String, state: tauri::State<'_, AppState>) -> Result<CompareResult, DiagnosticError> {
    let (data_a, data_b) = (state.require_buf()?, read_bounded_file(&path, MAX_BIOS_BYTES, "ERR_DIFF_EMPTY_0x402")?);
    let ref_md5 = md5_hex(&data_a);
    let (res, offsets) = compute_diff(&data_a, &data_b)?;
    let mut g = state.lock_inner()?;
    if g.md5 == ref_md5 { g.diff_offsets = offsets; }
    Ok(res)
}

#[tauri::command]
fn clear_diff(state: tauri::State<'_, AppState>) { if let Ok(mut g) = state.lock_inner() { g.diff_offsets.clear(); } }

#[tauri::command]
fn overwrite_dmi_value(offset: usize, old_value: String, new_value: String, state: tauri::State<'_, AppState>) -> Result<BufferSummary, DiagnosticError> {
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    if g.data.is_empty() { return Err(diagnose_err!("ERR_BUFFER_EMPTY_0x106", "Buffer BIOS kosong", "buffer_len: 0")); }
    let mut cloned = g.data.clone();
    overwrite_dmi_in_place(&mut cloned, offset, &old_value, &new_value)?;
    g.mutate_buffer(cloned);
    Ok(g.summary())
}

#[tauri::command]
fn inject_dmi_files(old_path: String, new_path: String, state: tauri::State<'_, AppState>) -> Result<BufferSummary, DiagnosticError> {
    state.ensure_not_busy()?;
    let old_data = read_bounded_file(&old_path, MAX_BIOS_BYTES, "ERR_DMI_EMPTY_0x201")?;
    let new_data = read_bounded_file(&new_path, MAX_BIOS_BYTES, "ERR_DMI_EMPTY_0x201")?;
    let merged = inject_dmi_bytes(&old_data, &new_data)?;
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    g.replace_buffer(merged, "merged_ready_to_flash.bin".to_string(), false, true);
    Ok(g.summary())
}

#[tauri::command]
async fn clean_me_region(mode: String, app: tauri::AppHandle) -> Result<BufferSummary, DiagnosticError> {
    run_blocking(move || {
        let state = app.state::<AppState>();
        let _lock = state.acquire_hw_lock()?;
        let data = state.require_buf()?;
        let script = resolve_resource(&app, "me_cleaner.py")
            .ok_or_else(|| diagnose_err!("ERR_ME_SPAWN_FAIL_0x306", "Resource me_cleaner.py tidak ditemukan", "me_cleaner.py missing"))?;
        let cleaned = clean_me_with_script(&data, &mode, "python3", &script)?;
        let mut g = state.lock_inner()?;
        g.mutate_buffer(cleaned);
        Ok(g.summary())
    }).await
}

#[tauri::command]
fn extract_me_region(path: String, state: tauri::State<'_, AppState>) -> Result<BackupResult, DiagnosticError> {
    let me_bytes = extract_me_bytes(&state.require_buf()?)?;
    write_bounded_file(&path, &me_bytes, MAX_BIOS_BYTES)?;
    Ok(BackupResult { path, md5: md5_hex(&me_bytes), size_bytes: me_bytes.len() })
}

#[tauri::command]
fn replace_me_region(donor_path: String, state: tauri::State<'_, AppState>) -> Result<BufferSummary, DiagnosticError> {
    state.ensure_not_busy()?;
    let (data, donor) = (state.require_buf()?, read_bounded_file(&donor_path, MAX_BIOS_BYTES, "ERR_ME_DONOR_INVALID_0x309")?);
    let patched = replace_me_bytes(&data, &donor)?;
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    g.mutate_buffer(patched);
    Ok(g.summary())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            check_usb, detect_chip, select_chip, read_bios, write_bios, verify_bios, erase_bios,
            blank_check_bios, instant_flash, check_wp, disable_wp, load_file, backup_bios,
            get_buffer_summary, get_hex_page, search_hex, save_diagnostic_log, compare_file,
            clear_diff, overwrite_dmi_value, inject_dmi_files, clean_me_region, extract_me_region,
            replace_me_region
        ])
        .run(tauri::generate_context!())
        .expect("Gagal menjalankan BIOS Flasher Professional");
}
