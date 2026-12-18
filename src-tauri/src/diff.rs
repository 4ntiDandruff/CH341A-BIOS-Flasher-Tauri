use crate::diagnose_err;
use crate::error::DiagnosticError;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_DIFF_OFFSETS: usize = 1000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompareResult {
    pub identical: bool,
    pub size_match: bool,
    pub size_a: usize,
    pub size_b: usize,
    pub hash_a: String,
    pub hash_b: String,
    pub diff_count: usize,
    pub first_offset: Option<usize>,
    pub sample_capped: bool,
    pub message: String,
}

pub fn md5_hex(data: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

pub fn compute_diff(
    data_a: &[u8],
    data_b: &[u8],
) -> Result<(CompareResult, HashSet<usize>), DiagnosticError> {
    if data_a.is_empty() {
        return Err(diagnose_err!(
            "ERR_BUFFER_EMPTY_0x106",
            "Buffer BIOS aktif kosong - Read atau Load File terlebih dahulu",
            "size_a: 0"
        ));
    }
    if data_b.is_empty() {
        return Err(diagnose_err!(
            "ERR_DIFF_EMPTY_0x402",
            "File pembanding kosong (0 byte) - pilih file .bin yang valid",
            "size_b: 0"
        ));
    }

    let size_a = data_a.len();
    let size_b = data_b.len();
    let hash_a = md5_hex(data_a);
    let hash_b = md5_hex(data_b);

    if size_a != size_b {
        let msg = format!(
            "Size beda: {:.2}MB vs {:.2}MB - tidak bisa dibanding byte-per-byte.",
            size_a as f64 / 1_048_576.0,
            size_b as f64 / 1_048_576.0
        );
        return Ok((
            CompareResult {
                identical: false,
                size_match: false,
                size_a,
                size_b,
                hash_a,
                hash_b,
                diff_count: 0,
                first_offset: None,
                sample_capped: false,
                message: msg,
            },
            HashSet::new(),
        ));
    }

    if hash_a == hash_b {
        let msg = format!(
            "IDENTIK - {} bytes ({:.2}MB), MD5 {}",
            size_a,
            size_a as f64 / 1_048_576.0,
            hash_a
        );
        return Ok((
            CompareResult {
                identical: true,
                size_match: true,
                size_a,
                size_b,
                hash_a,
                hash_b,
                diff_count: 0,
                first_offset: None,
                sample_capped: false,
                message: msg,
            },
            HashSet::new(),
        ));
    }

    let mut offsets = HashSet::new();
    let mut diff_count = 0usize;
    let mut first_offset = None;

    for (i, (&a, &b)) in data_a.iter().zip(data_b.iter()).enumerate() {
        if a != b {
            if first_offset.is_none() {
                first_offset = Some(i);
            }
            diff_count += 1;
            if offsets.len() < MAX_DIFF_OFFSETS {
                offsets.insert(i);
            }
        }
    }

    let sample_capped = diff_count > MAX_DIFF_OFFSETS;
    let pct = (diff_count as f64 / size_a as f64) * 100.0;
    let first_txt = first_offset
        .map(|o| format!("0x{:08X}", o))
        .unwrap_or_else(|| "-".to_string());
    let cap_note = if sample_capped {
        format!(" | hex menandai {} offset pertama", MAX_DIFF_OFFSETS)
    } else {
        String::new()
    };
    let msg = format!(
        "BEDA - {} byte beda ({:.4}%) | size {:.2}MB | offset pertama {} | MD5 A {} | MD5 B {}{}",
        diff_count,
        pct,
        size_a as f64 / 1_048_576.0,
        first_txt,
        hash_a,
        hash_b,
        cap_note
    );

    Ok((
        CompareResult {
            identical: false,
            size_match: true,
            size_a,
            size_b,
            hash_a,
            hash_b,
            diff_count,
            first_offset,
            sample_capped,
            message: msg,
        },
        offsets,
    ))
}
