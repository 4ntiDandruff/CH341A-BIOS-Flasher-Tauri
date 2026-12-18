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

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state::AppState::default())
        .run(tauri::generate_context!())
        .expect("Gagal menjalankan BIOS Flasher Professional");
}
