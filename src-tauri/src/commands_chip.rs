use crate::chips::{lookup_chip, validate_chip_name, ChipInfo};
use crate::commands_hw::{run_blocking, run_chip_stream, with_hw_chip};
use crate::diagnose_err;
use crate::error::DiagnosticError;
use crate::flashrom::{
    check_usb_present, emit_log, ensure_usb, parse_detect_output, parse_wp_output,
    run_flashrom_raw, DetectResult, WpStatus,
};
use crate::state::AppState;
use tauri::Manager;

fn query_wp_status(chip: &str, err_msg: &str) -> Result<WpStatus, DiagnosticError> {
    let (_, raw) = run_flashrom_raw(&["-p", "ch341a_spi", "-c", chip, "--wp-status"], false)
        .map_err(|e| diagnose_err!("ERR_WP_OPERATION_0x110", err_msg, e.context))?;
    Ok(parse_wp_output(&raw))
}

#[tauri::command]
pub async fn check_usb() -> bool {
    tauri::async_runtime::spawn_blocking(check_usb_present)
        .await
        .unwrap_or(false)
}

#[tauri::command]
pub async fn detect_chip(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<DetectResult, DiagnosticError> {
    run_blocking(move || {
        let state = app.state::<AppState>();
        let _lock = state.acquire_hw_lock()?;
        let clear = || {
            if let Ok(mut g) = state.lock_inner() {
                g.selected_chip = None;
                g.chip_info = None;
            }
        };
        ensure_usb().inspect_err(|_| clear())?;
        emit_log(&window, "Mendeteksi chip SPI lewat CH341A...");
        let (_, raw) = run_flashrom_raw(&["-p", "ch341a_spi"], true).inspect_err(|_| clear())?;
        let chips = parse_detect_output(&raw);
        if chips.is_empty() {
            clear();
            let low = raw.to_lowercase();
            let code = if low.contains("permission denied") || low.contains("couldn't open") {
                "ERR_FLASHROM_EXEC_0x104"
            } else {
                "ERR_HW_NO_CHIP_0x102"
            };
            return Err(diagnose_err!(
                code,
                "Chip SPI tidak terdeteksi - cek klip/soket dan voltase",
                raw
            ));
        }
        let selected = chips[0].clone();
        let chip_info = lookup_chip(&state.chip_db(&app), &selected);
        let mut g = state.lock_inner()?;
        g.selected_chip = Some(selected.clone());
        g.chip_info = Some(chip_info.clone());
        Ok(DetectResult {
            detected: true,
            chips,
            selected,
            chip_info,
            raw_output: raw,
        })
    })
    .await
}

#[tauri::command]
pub fn select_chip(
    chip: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ChipInfo, DiagnosticError> {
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
pub async fn check_wp(app: tauri::AppHandle) -> Result<WpStatus, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        query_wp_status(&chip, "Gagal membaca status Write-Protect")
    })
    .await
}

#[tauri::command]
pub async fn disable_wp(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<WpStatus, DiagnosticError> {
    with_hw_chip(app, move |_, chip| {
        run_chip_stream(
            &chip,
            &["--wp-disable"],
            "Membuka Write-Protect",
            60.0,
            &window,
        )
        .map_err(|e| {
            diagnose_err!(
                "ERR_WP_OPERATION_0x110",
                "Gagal membuka Write-Protect chip",
                e.context
            )
        })?;
        query_wp_status(&chip, "Gagal cek ulang status Write-Protect")
    })
    .await
}
