use std::sync::atomic::AtomicBool;

pub const MAX_BIOS_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub struct AppState {
    pub busy: AtomicBool,
}
