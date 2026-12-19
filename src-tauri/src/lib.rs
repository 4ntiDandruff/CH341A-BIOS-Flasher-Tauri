pub mod chips;
mod commands_buf;
mod commands_chip;
mod commands_fw;
mod commands_hw;
pub mod diff;
pub mod dmi;
pub mod error;
pub mod flashrom;
pub mod hex;
pub mod me;
pub mod platform;
pub mod state;
pub mod tempfile;

#[cfg(test)]
mod tests;

use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands_chip::check_usb,
            commands_chip::detect_chip,
            commands_chip::select_chip,
            commands_hw::read_bios,
            commands_hw::write_bios,
            commands_hw::verify_bios,
            commands_hw::erase_bios,
            commands_hw::blank_check_bios,
            commands_hw::instant_flash,
            commands_chip::check_wp,
            commands_chip::disable_wp,
            commands_buf::load_file,
            commands_buf::backup_bios,
            commands_buf::get_buffer_summary,
            commands_buf::get_hex_page,
            commands_buf::search_hex,
            commands_buf::save_diagnostic_log,
            commands_buf::compare_file,
            commands_buf::clear_diff,
            commands_fw::overwrite_dmi_value,
            commands_fw::inject_dmi_files,
            commands_fw::clean_me_region,
            commands_fw::extract_me_region,
            commands_fw::replace_me_region,
        ])
        .run(tauri::generate_context!())
        .expect("Gagal menjalankan BIOS Flasher Professional");
}
