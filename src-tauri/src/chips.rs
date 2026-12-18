use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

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

pub fn load_chip_db(path: &Path) -> Result<HashMap<String, ChipRecord>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Gagal baca chips.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Gagal parse chips.json: {e}"))
}
