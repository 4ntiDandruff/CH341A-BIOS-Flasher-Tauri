use crate::diagnose_err;
use crate::error::DiagnosticError;
use crate::flashrom::{
    check_blank_bytes, ensure_usb, exec_instant_flash, exec_read_multipass, parse_verify_output,
    run_flashrom_streaming, selected_chip_or_err, validate_passes, OpResult,
};
use crate::state::{AppState, BufferSummary};
use crate::tempfile::TempFile;
use std::fs;
use std::time::Instant;
use tauri::Manager;

pub(crate) async fn run_blocking<T, F>(f: F) -> Result<T, DiagnosticError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, DiagnosticError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| {
        diagnose_err!(
            "ERR_HW_BUSY_0x100",
            "Worker thread gagal diselesaikan",
            e.to_string()
        )
    })?
}

pub(crate) async fn with_hw_chip<T, F>(app: tauri::AppHandle, f: F) -> Result<T, DiagnosticError>
where
    T: Send + 'static,
    F: FnOnce(&AppState, String) -> Result<T, DiagnosticError> + Send + 'static,
{
    run_blocking(move || {
        let state = app.state::<AppState>();
        let _lock = state.acquire_hw_lock()?;
        ensure_usb()?;
        let chip = selected_chip_or_err(&state)?;
        f(&state, chip)
    })
    .await
}

pub(crate) fn run_chip_stream(
    chip: &str,
    extra: &[&str],
    stage: &str,
    p_end: f64,
    win: &tauri::Window,
) -> Result<String, DiagnosticError> {
    let mut args = vec!["-p", "ch341a_spi", "-c", chip];
    args.extend_from_slice(extra);
    run_flashrom_streaming(&args, win, stage, 0.0, p_end)
}

fn op_ok(message: &str, t0: Instant, raw_output: String) -> OpResult {
    OpResult {
        ok: true,
        message: message.to_string(),
        duration_ms: t0.elapsed().as_millis() as u64,
        raw_output,
    }
}

fn run_buf_op(
    state: &AppState,
    chip: &str,
    flag: &str,
    stage: &str,
    win: &tauri::Window,
) -> Result<String, DiagnosticError> {
    let tmp = TempFile::with_data("bios_op", "bin", &state.require_buf()?).map_err(|e| {
        diagnose_err!(
            "ERR_IO_FILE_0x401",
            "Gagal membuat temp file operasi",
            e.to_string()
        )
    })?;
    let p = tmp.path_str();
    run_chip_stream(chip, &[flag, &p], stage, 100.0, win)
}

#[tauri::command]
pub async fn read_bios(
    passes: u8,
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<BufferSummary, DiagnosticError> {
    validate_passes(passes)?;
    with_hw_chip(app, move |state, chip| {
        let data = exec_read_multipass(&chip, passes, &window)?;
        let mut g = state.lock_inner()?;
        g.replace_buffer(data, format!("chip:{chip}"), false, false);
        Ok(g.summary())
    })
    .await
}

#[tauri::command]
pub async fn write_bios(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |state, chip| {
        let t0 = Instant::now();
        let raw = run_buf_op(state, &chip, "-w", "Menulis Chip", &window)?;
        Ok(op_ok("Penulisan firmware ke chip selesai", t0, raw))
    })
    .await
}

#[tauri::command]
pub async fn verify_bios(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |state, chip| {
        let t0 = Instant::now();
        let raw = run_buf_op(state, &chip, "-v", "Verifikasi Chip", &window).map_err(|e| {
            let u = e.context.to_uppercase();
            if u.contains("FAILED") || u.contains("MISMATCH") || u.contains("DOES NOT MATCH") {
                diagnose_err!(
                    "ERR_VERIFY_MISMATCH_0x103",
                    "Verifikasi gagal: isi chip berbeda dari buffer",
                    e.context
                )
            } else {
                e
            }
        })?;
        Ok(op_ok(&parse_verify_output(&raw)?, t0, raw))
    })
    .await
}

#[tauri::command]
pub async fn erase_bios(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        let t0 = Instant::now();
        let raw = run_chip_stream(&chip, &["-E"], "Menghapus Chip", 100.0, &window)?;
        Ok(op_ok(
            "Chip berhasil dihapus (buffer RAM dipertahankan)",
            t0,
            raw,
        ))
    })
    .await
}

#[tauri::command]
pub async fn blank_check_bios(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        let t0 = Instant::now();
        let tmp = TempFile::new("bios_blank", "bin").map_err(|e| {
            diagnose_err!(
                "ERR_IO_FILE_0x401",
                "Gagal membuat temp blank check",
                e.to_string()
            )
        })?;
        let p = tmp.path_str();
        let raw = run_chip_stream(&chip, &["-r", &p], "Blank Check", 100.0, &window)?;
        let bytes = fs::read(tmp.path()).map_err(|e| {
            diagnose_err!("ERR_IO_FILE_0x401", "Gagal baca temp blank", e.to_string())
        })?;
        check_blank_bytes(&bytes)?;
        Ok(op_ok("BLANK_OK: Seluruh byte chip bernilai 0xFF", t0, raw))
    })
    .await
}

#[tauri::command]
pub async fn instant_flash(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<OpResult, DiagnosticError> {
    with_hw_chip(app, move |state, chip| {
        exec_instant_flash(&chip, &state.require_buf()?, &window)
    })
    .await
}
