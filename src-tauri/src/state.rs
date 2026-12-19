use crate::chips::{load_chip_db, resolve_resource, ChipInfo, ChipRecord};
use crate::diagnose_err;
use crate::diff::md5_hex;
use crate::dmi::{extract_dmi_and_key, DmiInfo};
use crate::error::DiagnosticError;
use crate::hex::buffer_stats;
use crate::me::{analyze_me_region, MeInfo};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub const MAX_BIOS_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_LOG_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BufferSummary {
    pub loaded: bool,
    pub size_bytes: usize,
    pub non_ff_bytes: usize,
    pub used_pct: f64,
    pub first_data_offset: Option<usize>,
    pub md5: String,
    pub source_name: String,
    pub saved_backup: bool,
    pub dirty: bool,
    pub dmi: DmiInfo,
    pub me: MeInfo,
    pub diff_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupResult {
    pub path: String,
    pub md5: String,
    pub size_bytes: usize,
}

#[derive(Default)]
pub struct BufferState {
    pub data: Vec<u8>,
    pub md5: String,
    pub non_ff_bytes: usize,
    pub used_pct: f64,
    pub first_data_offset: Option<usize>,
    pub source_name: String,
    pub saved_backup: bool,
    pub dirty: bool,
    pub dmi: DmiInfo,
    pub me: MeInfo,
    pub diff_offsets: HashSet<usize>,
    pub selected_chip: Option<String>,
    pub chip_info: Option<ChipInfo>,
}

impl BufferState {
    pub fn replace_buffer(&mut self, data: Vec<u8>, source_name: String, saved_backup: bool, dirty: bool) {
        self.data = data;
        self.source_name = source_name;
        self.saved_backup = saved_backup;
        self.dirty = dirty;
        self.recompute_metadata();
    }

    pub fn mutate_buffer(&mut self, data: Vec<u8>) {
        self.data = data;
        self.dirty = true;
        self.recompute_metadata();
    }

    fn recompute_metadata(&mut self) {
        self.diff_offsets.clear();
        if self.data.is_empty() {
            self.md5.clear();
            self.non_ff_bytes = 0;
            self.used_pct = 0.0;
            self.first_data_offset = None;
            self.dmi = DmiInfo::default();
            self.me = MeInfo::default();
            return;
        }
        self.md5 = md5_hex(&self.data);
        let (non_ff, pct, first) = buffer_stats(&self.data);
        self.non_ff_bytes = non_ff;
        self.used_pct = pct;
        self.first_data_offset = first;
        self.dmi = extract_dmi_and_key(&self.data);
        self.me = analyze_me_region(&self.data);
    }

    pub fn mark_saved(&mut self, source_name: String) {
        self.saved_backup = true;
        self.dirty = false;
        self.source_name = source_name;
    }

    pub fn summary(&self) -> BufferSummary {
        BufferSummary {
            loaded: !self.data.is_empty(),
            size_bytes: self.data.len(),
            non_ff_bytes: self.non_ff_bytes,
            used_pct: self.used_pct,
            first_data_offset: self.first_data_offset,
            md5: self.md5.clone(),
            source_name: self.source_name.clone(),
            saved_backup: self.saved_backup,
            dirty: self.dirty,
            dmi: self.dmi.clone(),
            me: self.me.clone(),
            diff_count: self.diff_offsets.len(),
        }
    }
}

pub struct HardwareLock<'a> {
    busy: &'a AtomicBool,
}

impl<'a> HardwareLock<'a> {
    fn acquire(busy: &'a AtomicBool) -> Result<Self, DiagnosticError> {
        busy.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| {
                diagnose_err!(
                    "ERR_HW_BUSY_0x100",
                    "Operasi hardware lain sedang berjalan - tunggu sampai selesai",
                    "busy == true"
                )
            })?;
        Ok(Self { busy })
    }
}

impl Drop for HardwareLock<'_> {
    fn drop(&mut self) {
        self.busy.store(false, Ordering::Release);
    }
}

#[derive(Default)]
pub struct AppState {
    pub busy: AtomicBool,
    pub inner: Mutex<BufferState>,
    pub chip_db: Mutex<Option<Arc<HashMap<String, ChipRecord>>>>,
}

impl AppState {
    pub fn ensure_not_busy(&self) -> Result<(), DiagnosticError> {
        if self.busy.load(Ordering::Acquire) {
            return Err(diagnose_err!(
                "ERR_HW_BUSY_0x100",
                "Operasi hardware sedang berjalan - mutasi state diblokir",
                "busy == true"
            ));
        }
        Ok(())
    }

    pub fn acquire_hw_lock(&self) -> Result<HardwareLock<'_>, DiagnosticError> {
        HardwareLock::acquire(&self.busy)
    }

    pub fn lock_inner(&self) -> Result<MutexGuard<'_, BufferState>, DiagnosticError> {
        self.inner.lock().map_err(|e| {
            diagnose_err!("ERR_HW_BUSY_0x100", "State internal terkunci (poisoned)", e.to_string())
        })
    }

    pub fn require_buf(&self) -> Result<Vec<u8>, DiagnosticError> {
        let g = self.lock_inner()?;
        if g.data.is_empty() {
            return Err(diagnose_err!("ERR_BUFFER_EMPTY_0x106", "Buffer BIOS kosong - Read atau Load File terlebih dahulu", "buffer_len: 0"));
        }
        Ok(g.data.clone())
    }

    pub fn chip_db(&self, app: &tauri::AppHandle) -> Arc<HashMap<String, ChipRecord>> {
        if let Ok(mut guard) = self.chip_db.lock() {
            if let Some(db) = guard.as_ref() {
                return Arc::clone(db);
            }
            if let Some(path) = resolve_resource(app, "chips.json") {
                if let Ok(loaded) = load_chip_db(&path) {
                    let arc = Arc::new(loaded);
                    *guard = Some(Arc::clone(&arc));
                    return arc;
                }
            }
        }
        Arc::new(HashMap::new())
    }
}

pub fn read_bounded_file(path: &str, max_bytes: usize, empty_err_code: &str) -> Result<Vec<u8>, DiagnosticError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(diagnose_err!("ERR_IO_FILE_0x401", "Path file kosong", "path: empty"));
    }
    let meta = fs::metadata(trimmed).map_err(|e| {
        diagnose_err!("ERR_IO_FILE_0x401", "Gagal mengakses file", format!("{}: {}", trimmed, e))
    })?;
    if !meta.is_file() {
        return Err(diagnose_err!(
            "ERR_IO_FILE_0x401",
            "Target bukan berkas reguler (direktori atau perangkat khusus ditolak)",
            format!("path: {}", trimmed)
        ));
    }
    if meta.len() == 0 {
        return Err(diagnose_err!(empty_err_code, "File kosong (0 byte) tidak valid", format!("path: {}", trimmed)));
    }
    if meta.len() > max_bytes as u64 {
        return Err(diagnose_err!(
            "ERR_IO_FILE_0x401",
            format!("Ukuran file {} byte melebihi batas {} byte", meta.len(), max_bytes),
            format!("path: {}", trimmed)
        ));
    }
    let mut data = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    File::open(trimmed).and_then(|f| f.take((max_bytes as u64).saturating_add(1)).read_to_end(&mut data)).map_err(|e| {
        diagnose_err!("ERR_IO_FILE_0x401", "Gagal membaca isi file", format!("{}: {}", trimmed, e))
    })?;
    if data.is_empty() {
        return Err(diagnose_err!(empty_err_code, "File kosong (0 byte)", format!("path: {}", trimmed)));
    }
    if data.len() > max_bytes {
        return Err(diagnose_err!("ERR_IO_FILE_0x401", format!("Ukuran file melebihi batas {} byte", max_bytes), format!("path: {}", trimmed)));
    }
    Ok(data)
}

pub fn write_bounded_file(path: &str, bytes: &[u8], max_bytes: usize) -> Result<(), DiagnosticError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(diagnose_err!("ERR_IO_FILE_0x401", "Path tujuan simpan kosong", "path: empty"));
    }
    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err(diagnose_err!(
            "ERR_IO_FILE_0x401",
            format!("Ukuran data tidak valid untuk disimpan: {} byte", bytes.len()),
            format!("max_bytes: {}", max_bytes)
        ));
    }
    if fs::metadata(trimmed).is_ok_and(|m| !m.is_file()) {
        return Err(diagnose_err!("ERR_IO_FILE_0x401", "Path tujuan bukan berkas reguler (direktori/perangkat ditolak)", format!("path: {}", trimmed)));
    }
    fs::write(trimmed, bytes).map_err(|e| {
        diagnose_err!("ERR_IO_FILE_0x401", "Gagal menulis file ke disk", format!("{}: {}", trimmed, e))
    })
}

pub fn basename_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "bios.bin".to_string())
}
