use crate::diagnose_err;
use crate::error::DiagnosticError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tauri::Manager;

#[derive(Debug, Clone, Deserialize)]
pub struct ChipRecord {
    pub manufacturer: String,
    pub size_kb: u64,
    pub voltage: String,
    pub package: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChipInfo {
    pub found: bool,
    pub name: String,
    pub manufacturer: String,
    pub size_kb: u64,
    pub voltage: String,
    pub voltage_source: String,
    pub package: String,
}

impl ChipInfo {
    pub fn unknown(name: &str) -> Self {
        Self {
            found: false,
            name: name.to_string(),
            manufacturer: "Unknown".to_string(),
            size_kb: 0,
            voltage: "Unknown".to_string(),
            voltage_source: "unknown".to_string(),
            package: "Unknown".to_string(),
        }
    }
}

fn heuristic_1v8_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:W25Q\d+(?:\.?[FJDN]W)|MX25U|MX77U|GD25L[QBRF]|XM25[QLR]U|IS25WP|MT25QU|EN25S)",
        )
        .expect("heuristic regex valid")
    })
}

fn is_heuristic_1v8(chip_name: &str) -> bool {
    heuristic_1v8_regex().is_match(chip_name)
}

pub fn validate_chip_name(raw: &str) -> Result<String, DiagnosticError> {
    if raw.bytes().any(|b| b.is_ascii_control()) {
        return Err(diagnose_err!(
            "ERR_CHIP_EMPTY_0x105",
            "Nama chip mengandung karakter kontrol terlarang",
            format!("chip: {:?}", raw)
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.starts_with('.')
        || trimmed.starts_with('/')
        || trimmed.contains("../")
        || trimmed.contains("/..")
        || trimmed.len() > 128
    {
        return Err(diagnose_err!(
            "ERR_CHIP_EMPTY_0x105",
            "Nama chip kosong atau tidak valid - lakukan Detect Chip terlebih dahulu",
            format!("chip: {:?}", raw)
        ));
    }
    let ok = trimmed.bytes().all(|b| {
        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'+' | b'-' | b'(' | b')')
    });
    if !ok {
        return Err(diagnose_err!(
            "ERR_CHIP_EMPTY_0x105",
            "Nama chip mengandung karakter terlarang",
            format!("chip: {:?}", trimmed)
        ));
    }
    Ok(trimmed.to_string())
}

pub fn load_chip_db(path: &Path) -> Result<HashMap<String, ChipRecord>, DiagnosticError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        diagnose_err!(
            "ERR_IO_FILE_0x401",
            "Gagal membaca database chips.json",
            format!("{}: {}", path.display(), e)
        )
    })?;
    serde_json::from_str(&raw).map_err(|e| {
        diagnose_err!(
            "ERR_IO_FILE_0x401",
            "Gagal parse database chips.json",
            format!("{}: {}", path.display(), e)
        )
    })
}

pub fn lookup_chip(db: &HashMap<String, ChipRecord>, chip: &str) -> ChipInfo {
    let query = chip.trim();
    if let Some(rec) = db.get(query) {
        return from_record(query, rec);
    }

    let mut keys: Vec<&String> = db.keys().collect();
    keys.sort_unstable();

    for key in &keys {
        if key.eq_ignore_ascii_case(query) {
            return from_record(key, &db[*key]);
        }
    }

    for key in &keys {
        if key.split('/').any(|part| part.eq_ignore_ascii_case(query)) {
            return from_record(key, &db[*key]);
        }
    }

    let q_up = query.to_ascii_uppercase();
    let q_is_1v8 = is_heuristic_1v8(query);
    if q_up.len() >= 6 {
        let mut best_score = 0usize;
        let mut best_matches: Vec<(&str, &ChipRecord)> = Vec::new();
        for key in &keys {
            let rec = &db[*key];
            if q_is_1v8 && rec.voltage == "3.3V" {
                continue;
            }
            for part in key.split('/') {
                let p_up = part.to_ascii_uppercase();
                if p_up.len() < 6 {
                    continue;
                }
                if q_up.starts_with(&p_up) || p_up.starts_with(&q_up) {
                    let score = q_up.len().min(p_up.len());
                    if score > best_score {
                        best_score = score;
                        best_matches.clear();
                        best_matches.push((key.as_str(), rec));
                    } else if score == best_score {
                        best_matches.push((key.as_str(), rec));
                    }
                }
            }
        }
        if let Some((first_key, first_rec)) = best_matches.first() {
            let uniform_voltage = best_matches
                .iter()
                .all(|(_, r)| r.voltage == first_rec.voltage);
            if uniform_voltage {
                return from_record(first_key, first_rec);
            }
        }
    }

    if q_is_1v8 {
        return ChipInfo {
            found: false,
            name: query.to_string(),
            manufacturer: "Unknown".to_string(),
            size_kb: 0,
            voltage: "1.8V (Heuristik)".to_string(),
            voltage_source: "heuristic".to_string(),
            package: "Unknown".to_string(),
        };
    }

    ChipInfo::unknown(query)
}

fn from_record(name: &str, rec: &ChipRecord) -> ChipInfo {
    ChipInfo {
        found: true,
        name: name.to_string(),
        manufacturer: rec.manufacturer.clone(),
        size_kb: rec.size_kb,
        voltage: rec.voltage.clone(),
        voltage_source: "db".to_string(),
        package: rec.package.clone(),
    }
}

pub fn resolve_resource(app: &tauri::AppHandle, filename: &str) -> Option<PathBuf> {
    if let Ok(res_dir) = app.path().resource_dir() {
        let p = res_dir.join("resources").join(filename);
        if p.exists() {
            return Some(p);
        }
        let flat = res_dir.join(filename);
        if flat.exists() {
            return Some(flat);
        }
    }
    if cfg!(debug_assertions) {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join(filename);
        if dev.exists() {
            return Some(dev);
        }
    }
    None
}
