use crate::chips::resolve_resource;
use crate::commands_hw::run_blocking;
use crate::diagnose_err;
use crate::diff::md5_hex;
use crate::dmi::{inject_dmi_bytes, overwrite_dmi_in_place};
use crate::error::DiagnosticError;
use crate::me::{clean_me_with_script, extract_me_bytes, replace_me_bytes};
use crate::platform::python_bin;
use crate::state::{
    read_bounded_file, write_bounded_file, AppState, BackupResult, BufferSummary, MAX_BIOS_BYTES,
};
use tauri::Manager;

#[tauri::command]
pub fn overwrite_dmi_value(
    offset: usize,
    old_value: String,
    new_value: String,
    state: tauri::State<'_, AppState>,
) -> Result<BufferSummary, DiagnosticError> {
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    if g.data.is_empty() {
        return Err(diagnose_err!(
            "ERR_BUFFER_EMPTY_0x106",
            "Buffer BIOS kosong",
            "buffer_len: 0"
        ));
    }
    let mut cloned = g.data.clone();
    overwrite_dmi_in_place(&mut cloned, offset, &old_value, &new_value)?;
    g.mutate_buffer(cloned);
    Ok(g.summary())
}

#[tauri::command]
pub fn inject_dmi_files(
    old_path: String,
    new_path: String,
    state: tauri::State<'_, AppState>,
) -> Result<BufferSummary, DiagnosticError> {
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
pub async fn clean_me_region(
    mode: String,
    app: tauri::AppHandle,
) -> Result<BufferSummary, DiagnosticError> {
    run_blocking(move || {
        let state = app.state::<AppState>();
        let _lock = state.acquire_hw_lock()?;
        let data = state.require_buf()?;
        let script = resolve_resource(&app, "me_cleaner.py").ok_or_else(|| {
            diagnose_err!(
                "ERR_ME_SPAWN_FAIL_0x306",
                "Resource me_cleaner.py tidak ditemukan",
                "me_cleaner.py missing"
            )
        })?;
        let cleaned = clean_me_with_script(&data, &mode, python_bin(), &script)?;
        let mut g = state.lock_inner()?;
        g.mutate_buffer(cleaned);
        Ok(g.summary())
    })
    .await
}

#[tauri::command]
pub fn extract_me_region(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<BackupResult, DiagnosticError> {
    let me_bytes = extract_me_bytes(&state.require_buf()?)?;
    write_bounded_file(&path, &me_bytes, MAX_BIOS_BYTES)?;
    Ok(BackupResult {
        path,
        md5: md5_hex(&me_bytes),
        size_bytes: me_bytes.len(),
    })
}

#[tauri::command]
pub fn replace_me_region(
    donor_path: String,
    state: tauri::State<'_, AppState>,
) -> Result<BufferSummary, DiagnosticError> {
    state.ensure_not_busy()?;
    let data = state.require_buf()?;
    let donor = read_bounded_file(&donor_path, MAX_BIOS_BYTES, "ERR_ME_DONOR_INVALID_0x309")?;
    let patched = replace_me_bytes(&data, &donor)?;
    let mut g = state.lock_inner()?;
    state.ensure_not_busy()?;
    g.mutate_buffer(patched);
    Ok(g.summary())
}
