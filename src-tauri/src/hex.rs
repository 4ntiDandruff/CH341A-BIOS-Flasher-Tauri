use crate::diagnose_err;
use crate::error::DiagnosticError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const DEFAULT_HEX_LIMIT: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HexRow {
    pub offset: usize,
    pub bytes: Vec<String>,
    pub diff_mask: Vec<bool>,
    pub ascii: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HexPage {
    pub offset: usize,
    pub limit: usize,
    pub total_size: usize,
    pub rows: Vec<HexRow>,
    pub has_prev: bool,
    pub has_next: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchHit {
    pub found: bool,
    pub offset: Option<usize>,
    pub match_len: usize,
    pub mode: String,
}

pub fn buffer_stats(data: &[u8]) -> (usize, f64, Option<usize>) {
    if data.is_empty() {
        return (0, 0.0, None);
    }
    let mut non_ff = 0usize;
    let mut first = None;
    for (i, &b) in data.iter().enumerate() {
        if b != 0xFF {
            non_ff += 1;
            if first.is_none() {
                first = Some(i);
            }
        }
    }
    let pct = (non_ff as f64 / data.len() as f64) * 100.0;
    (non_ff, (pct * 100.0).round() / 100.0, first)
}

pub fn build_hex_page(
    data: &[u8],
    diff_offsets: &HashSet<usize>,
    offset: usize,
    limit: usize,
) -> Result<HexPage, DiagnosticError> {
    if data.is_empty() {
        return Err(diagnose_err!(
            "ERR_BUFFER_EMPTY_0x106",
            "Buffer BIOS kosong - Read atau Load File terlebih dahulu",
            "total_size: 0"
        ));
    }
    if offset >= data.len() {
        return Err(diagnose_err!(
            "ERR_HEX_RANGE_0x403",
            "Offset hex di luar ukuran buffer",
            format!("offset: 0x{:X}, total_size: 0x{:X}", offset, data.len())
        ));
    }

    let raw_limit = if limit == 0 { DEFAULT_HEX_LIMIT } else { limit };
    let clamped = (raw_limit.clamp(256, 16384) / 16) * 16;
    let end = (offset.saturating_add(clamped)).min(data.len());

    let mut rows = Vec::with_capacity((end - offset).div_ceil(16));
    let mut pos = offset;
    while pos < end {
        let row_end = (pos + 16).min(end);
        let slice = &data[pos..row_end];
        let mut bytes = Vec::with_capacity(slice.len());
        let mut diff_mask = Vec::with_capacity(slice.len());
        let mut ascii = String::with_capacity(slice.len());
        for (i, &b) in slice.iter().enumerate() {
            bytes.push(format!("{:02X}", b));
            diff_mask.push(diff_offsets.contains(&(pos + i)));
            ascii.push(if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                '.'
            });
        }
        rows.push(HexRow {
            offset: pos,
            bytes,
            diff_mask,
            ascii,
        });
        pos = row_end;
    }

    Ok(HexPage {
        offset,
        limit: clamped,
        total_size: data.len(),
        rows,
        has_prev: offset > 0,
        has_next: end < data.len(),
    })
}

pub fn search_buffer(
    data: &[u8],
    query: &str,
    start_offset: usize,
) -> Result<SearchHit, DiagnosticError> {
    if data.is_empty() {
        return Err(diagnose_err!(
            "ERR_BUFFER_EMPTY_0x106",
            "Buffer BIOS kosong - Read atau Load File terlebih dahulu",
            "total_size: 0"
        ));
    }
    if start_offset >= data.len() {
        return Err(diagnose_err!(
            "ERR_HEX_RANGE_0x403",
            "Start offset pencarian di luar ukuran buffer",
            format!(
                "start_offset: 0x{:X}, total_size: 0x{:X}",
                start_offset,
                data.len()
            )
        ));
    }

    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(diagnose_err!(
            "ERR_HEX_RANGE_0x403",
            "Query pencarian hex/ASCII kosong",
            "query: empty"
        ));
    }

    let (needle, mode) = parse_search_query(trimmed)?;
    if needle.is_empty() || needle.len() > data.len() - start_offset {
        return Ok(SearchHit {
            found: false,
            offset: None,
            match_len: 0,
            mode: mode.to_string(),
        });
    }

    if let Some(rel) = data[start_offset..]
        .windows(needle.len())
        .position(|w| w == needle.as_slice())
    {
        Ok(SearchHit {
            found: true,
            offset: Some(start_offset + rel),
            match_len: needle.len(),
            mode: mode.to_string(),
        })
    } else {
        Ok(SearchHit {
            found: false,
            offset: None,
            match_len: 0,
            mode: mode.to_string(),
        })
    }
}

fn parse_search_query(trimmed: &str) -> Result<(Vec<u8>, &'static str), DiagnosticError> {
    if let Some(rest) = trimmed
        .strip_prefix("hex:")
        .or_else(|| trimmed.strip_prefix("HEX:"))
    {
        return Ok((decode_hex_bytes(rest)?, "hex"));
    }
    if let Some(rest) = trimmed
        .strip_prefix("ascii:")
        .or_else(|| trimmed.strip_prefix("ASCII:"))
    {
        if rest.is_empty() {
            return Err(diagnose_err!(
                "ERR_HEX_RANGE_0x403",
                "Query ASCII kosong",
                "query: ascii:"
            ));
        }
        return Ok((rest.as_bytes().to_vec(), "ascii"));
    }
    if let Some(rest) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return Ok((decode_hex_bytes(rest)?, "hex"));
    }

    let is_hex_chars = trimmed
        .chars()
        .all(|c| c.is_ascii_hexdigit() || c.is_ascii_whitespace());
    let has_space = trimmed.chars().any(|c| c.is_ascii_whitespace());
    let has_digit = trimmed.chars().any(|c| c.is_ascii_digit());
    if is_hex_chars && (has_space || (has_digit && trimmed.len() >= 2)) {
        return Ok((decode_hex_bytes(trimmed)?, "hex"));
    }

    Ok((trimmed.as_bytes().to_vec(), "ascii"))
}

fn decode_hex_bytes(raw: &str) -> Result<Vec<u8>, DiagnosticError> {
    let compact: String = raw.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if compact.is_empty()
        || !compact.len().is_multiple_of(2)
        || !compact.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(diagnose_err!(
            "ERR_HEX_RANGE_0x403",
            "Format hex tidak valid (wajib pasangan digit 0-9 A-F)",
            format!("query: {:?}", raw)
        ));
    }
    let mut out = Vec::with_capacity(compact.len() / 2);
    for i in (0..compact.len()).step_by(2) {
        let byte = u8::from_str_radix(&compact[i..i + 2], 16).map_err(|e| {
            diagnose_err!("ERR_HEX_RANGE_0x403", "Gagal parse byte hex", e.to_string())
        })?;
        out.push(byte);
    }
    Ok(out)
}
