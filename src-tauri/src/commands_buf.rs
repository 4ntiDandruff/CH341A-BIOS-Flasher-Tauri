use crate::diff::{compute_diff, md5_hex, CompareResult};
use crate::error::DiagnosticError;
use crate::hex::{build_hex_page, search_buffer, HexPage, SearchHit};
use crate::state::{
    basename_of, read_bounded_file, write_bounded_file, AppState, BackupResult, BufferSummary,
    MAX_BIOS_BYTES, MAX_LOG_BYTES,
};

#[tauri::command]
pub fn load_file(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<BufferSummary, DiagnosticError> {
    state.ensure_not_busy()?;
    let data = read_bounded_file(&path, MAX_BIOS_BYTES, "ERR_IO_FILE_0x401")?;
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    g.replace_buffer(data, basename_of(&path), true, false);
    Ok(g.summary())
}

#[tauri::command]
pub fn backup_bios(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<BackupResult, DiagnosticError> {
    let data = state.require_buf()?;
    let written_md5 = md5_hex(&data);
    write_bounded_file(&path, &data, MAX_BIOS_BYTES)?;
    let mut g = state.lock_inner()?;
    if g.md5 == written_md5 {
        g.mark_saved(basename_of(&path));
    }
    Ok(BackupResult {
        path,
        md5: written_md5,
        size_bytes: data.len(),
    })
}

#[tauri::command]
pub fn get_buffer_summary(
    state: tauri::State<'_, AppState>,
) -> Result<BufferSummary, DiagnosticError> {
    Ok(state.lock_inner()?.summary())
}

#[tauri::command]
pub fn get_hex_page(
    offset: usize,
    limit: usize,
    state: tauri::State<'_, AppState>,
) -> Result<HexPage, DiagnosticError> {
    let g = state.lock_inner()?;
    build_hex_page(&g.data, &g.diff_offsets, offset, limit)
}

#[tauri::command]
pub fn search_hex(
    query: String,
    start_offset: usize,
    state: tauri::State<'_, AppState>,
) -> Result<SearchHit, DiagnosticError> {
    search_buffer(&state.lock_inner()?.data, &query, start_offset)
}

#[tauri::command]
pub fn save_diagnostic_log(path: String, content: String) -> Result<String, DiagnosticError> {
    write_bounded_file(&path, content.as_bytes(), MAX_LOG_BYTES)?;
    Ok(path)
}

#[tauri::command]
pub fn compare_file(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<CompareResult, DiagnosticError> {
    let data_a = state.require_buf()?;
    let data_b = read_bounded_file(&path, MAX_BIOS_BYTES, "ERR_DIFF_EMPTY_0x402")?;
    let ref_md5 = md5_hex(&data_a);
    let (res, offsets) = compute_diff(&data_a, &data_b)?;
    let mut g = state.lock_inner()?;
    if g.md5 == ref_md5 {
        g.diff_offsets = offsets;
    }
    Ok(res)
}

#[tauri::command]
pub fn clear_diff(state: tauri::State<'_, AppState>) {
    if let Ok(mut g) = state.lock_inner() {
        g.diff_offsets.clear();
    }
}
