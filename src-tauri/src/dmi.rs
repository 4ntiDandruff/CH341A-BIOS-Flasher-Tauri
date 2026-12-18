use crate::diagnose_err;
use crate::error::DiagnosticError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const DMI_BLOCK_SIZE: usize = 0x10000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DmiInfo {
    pub brand: String,
    pub model: String,
    pub windows_key: String,
    pub windows_key_offset: usize,
    pub serial_number: String,
    pub serial_number_offset: usize,
    pub board_id: String,
    pub board_id_offset: usize,
    pub service_tag: String,
    pub service_tag_offset: usize,
}

impl Default for DmiInfo {
    fn default() -> Self {
        Self {
            brand: "Unknown".to_string(),
            model: "Unknown".to_string(),
            windows_key: "Not Found".to_string(),
            windows_key_offset: 0,
            serial_number: "Not Found".to_string(),
            serial_number_offset: 0,
            board_id: "Not Found".to_string(),
            board_id_offset: 0,
            service_tag: "Not Found".to_string(),
            service_tag_offset: 0,
        }
    }
}

// Menjaga 1 byte input = 1 char ASCII agar offset regex tidak skew akibat U+FFFD (3 byte).
pub fn ascii_map_1to1(data: &[u8]) -> String {
    data.iter()
        .map(|&b| if (0x20..=0x7E).contains(&b) { b as char } else { '.' })
        .collect()
}

fn re_win_key() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}")
            .expect("win key regex")
    })
}

fn find_unique_offset(raw: &[u8], value: &str) -> usize {
    if value.is_empty() || value == "Not Found" || value.len() > raw.len() {
        return 0;
    }
    let needle = value.as_bytes();
    let (mut first, mut count) = (None, 0usize);
    for (i, w) in raw.windows(needle.len()).enumerate() {
        if w == needle {
            if first.is_none() {
                first = Some(i);
            }
            count += 1;
            if count > 1 {
                break;
            }
        }
    }
    match (first, count) {
        (Some(pos), 1) if pos != 0 => pos,
        _ => 0,
    }
}

pub fn extract_dmi_and_key(data: &[u8]) -> DmiInfo {
    let mut info = DmiInfo::default();
    if data.is_empty() {
        return info;
    }

    if let Some(pos) = data.windows(4).position(|w| w == b"MSDM") {
        let seg = ascii_map_1to1(&data[pos..(pos + 120).min(data.len())]);
        if let Some(mat) = re_win_key().find(&seg) {
            info.windows_key = mat.as_str().to_string();
            info.windows_key_offset = pos + mat.start();
        }
    }

    let clean = build_clean_ascii(data);
    info.brand = detect_brand(&clean.to_uppercase()).to_string();

    if let Some(m) = Regex::new(r"(?i)BID([0-9A-F]{4,6})")
        .expect("bid")
        .captures(&clean)
        .and_then(|c| c.get(1))
    {
        info.board_id = m.as_str().to_string();
        info.board_id_offset = find_unique_offset(data, &info.board_id);
    }

    if info.brand == "Dell" {
        for cap in Regex::new(r"\b([A-Z0-9]{7})\b").expect("tag").captures_iter(&clean) {
            let tag = &cap[1];
            if !tag.contains("SERVICE") && !tag.contains("VERSION") {
                info.service_tag = tag.to_string();
                info.service_tag_offset = find_unique_offset(data, &info.service_tag);
                break;
            }
        }
    }

    let re_sn = Regex::new(
        r"(?i)(?:serial\s*number|s/n|system\s*serial|serial\s*no|prodn)\s*[:=]?\s*([A-Z0-9]{8,20})",
    )
    .expect("sn");
    if let Some(m) = re_sn.captures(&clean).and_then(|c| c.get(1)) {
        info.serial_number = m.as_str().to_string();
        info.serial_number_offset = find_unique_offset(data, &info.serial_number);
    } else if info.brand == "HP" {
        if let Some(m) = Regex::new(r"\b(?:5CG|5CD|CND|CNU|5CB)[A-Z0-9]{7}\b")
            .expect("hp sn")
            .find(&clean)
        {
            info.serial_number = m.as_str().to_string();
            info.serial_number_offset = find_unique_offset(data, &info.serial_number);
        }
    }

    info.model = detect_model(&info.brand, &clean);
    info
}

fn build_clean_ascii(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().min(65536));
    let mut last_space = true;
    for &b in data {
        if (0x20..=0x7E).contains(&b) {
            if b == b' ' {
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            } else {
                out.push(b as char);
                last_space = false;
            }
        } else if matches!(b, 0x00 | 0x0A | 0x0D) && !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out
}

fn detect_brand(upper: &str) -> &'static str {
    const BRANDS: &[(&[&str], &str)] = &[
        (&["LENOVO"], "Lenovo"),
        (&["ASUSTEK", "ASUS"], "ASUS"),
        (&["HEWLETT-PACKARD", "HP ", "HP."], "HP"),
        (&["DELL"], "Dell"),
        (&["ACER"], "Acer"),
        (&["TOSHIBA"], "Toshiba"),
        (&["GIGABYTE"], "Gigabyte"),
        (&["MSI"], "MSI"),
    ];
    for (needles, name) in BRANDS {
        if needles.iter().any(|n| upper.contains(n)) {
            return name;
        }
    }
    "Unknown"
}

fn detect_model(brand: &str, clean: &str) -> String {
    let pat = match brand {
        "Lenovo" => r"(?i)(?:ThinkPad|IdeaPad|Yoga)\s+[A-Z0-9]{2,10}(?:\s+[A-Z0-9]{2,10})?",
        "ASUS" => r"\b(?:X\d{3}[A-Z]{1,2}|UX\d{3}[A-Z]{0,2}|A\d{3}[A-Z]{1,2}|K\d{3}[A-Z]{1,2}|GL\d{3}[A-Z]{0,2})\b",
        "HP" => r"(?i)(?:ProBook|EliteBook|Pavilion|Spectre|Envy|HP\s+Notebook)\s+\d{3,4}(?:\s+G\d)?",
        "Dell" => r"(?i)(?:Latitude|Inspiron|Vostro|Precision|OptiPlex|XPS)\s+\d{4}",
        _ => return "Unknown".to_string(),
    };
    Regex::new(pat)
        .ok()
        .and_then(|re| re.find(clean))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| "Unknown".to_string())
}

pub fn overwrite_dmi_in_place(
    data: &mut [u8],
    offset: usize,
    old_value: &str,
    new_value: &str,
) -> Result<(), DiagnosticError> {
    let slot_len = old_value.len();
    if slot_len == 0 || offset >= data.len() || offset.saturating_add(slot_len) > data.len() {
        return Err(diagnose_err!(
            "ERR_DMI_OFFSET_INVALID_0x203",
            "Offset DMI tidak valid atau di luar batas buffer",
            format!("offset: 0x{:X}, slot: {}, len: {}", offset, slot_len, data.len())
        ));
    }
    if &data[offset..offset + slot_len] != old_value.as_bytes() {
        return Err(diagnose_err!(
            "ERR_DMI_OFFSET_INVALID_0x203",
            "Offset field tidak cocok dengan isi buffer saat ini (offset basi)",
            format!("offset: 0x{:X}, expected: {:?}", offset, old_value)
        ));
    }
    let new_bytes = new_value.as_bytes();
    if new_bytes.len() > slot_len {
        return Err(diagnose_err!(
            "ERR_DMI_OVERFLOW_0x204",
            format!("Nilai terlalu panjang: {} byte, slot asli hanya {} byte", new_bytes.len(), slot_len),
            format!("offset: 0x{:X}, new_len: {}, slot_len: {}", offset, new_bytes.len(), slot_len)
        ));
    }
    data[offset..offset + new_bytes.len()].copy_from_slice(new_bytes);
    data[offset + new_bytes.len()..offset + slot_len].fill(0x00);
    Ok(())
}

pub fn inject_dmi_bytes(data_old: &[u8], data_new: &[u8]) -> Result<Vec<u8>, DiagnosticError> {
    if data_old.is_empty() || data_new.is_empty() {
        return Err(diagnose_err!(
            "ERR_DMI_EMPTY_0x201",
            "File BIOS lama atau baru kosong (0 byte)",
            format!("old_len: {}, new_len: {}", data_old.len(), data_new.len())
        ));
    }

    let mut output = data_new.to_vec();
    if let Some(offset) = find_validated_dmi_anchor(data_old) {
        if offset + DMI_BLOCK_SIZE <= data_old.len() && offset + DMI_BLOCK_SIZE <= output.len() {
            output[offset..offset + DMI_BLOCK_SIZE]
                .copy_from_slice(&data_old[offset..offset + DMI_BLOCK_SIZE]);
            return Ok(output);
        }
    }

    if let (Some(old_pos), Some(new_pos)) = (
        data_old.windows(4).position(|w| w == b"MSDM"),
        output.windows(4).position(|w| w == b"MSDM"),
    ) {
        let old_seg = ascii_map_1to1(&data_old[old_pos..(old_pos + 120).min(data_old.len())]);
        let new_seg = ascii_map_1to1(&output[new_pos..(new_pos + 120).min(output.len())]);
        if let (Some(om), Some(nm)) = (re_win_key().find(&old_seg), re_win_key().find(&new_seg)) {
            let (start, end) = (new_pos + nm.start(), new_pos + nm.end());
            if end <= output.len() && (end - start) == om.as_str().len() {
                output[start..end].copy_from_slice(om.as_str().as_bytes());
                return Ok(output);
            }
        }
    }

    Err(diagnose_err!(
        "ERR_DMI_ANCHOR_NOT_FOUND_0x202",
        "Tidak ditemukan anchor DMI/MSDM valid untuk injeksi aman",
        format!("old_len: {}, new_len: {}", data_old.len(), data_new.len())
    ))
}

fn find_validated_dmi_anchor(data: &[u8]) -> Option<usize> {
    if let Some(pos) = data.windows(4).position(|w| w == b"MSDM") {
        if pos + 8 <= data.len() {
            let len = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
            if (0x55..=0x1000).contains(&len) {
                return Some((pos / 0x1000) * 0x1000);
            }
        }
    }
    if let Some(pos) = data.windows(4).position(|w| w == b"_SM_") {
        if pos + 6 <= data.len() && data[pos + 5] >= 0x18 {
            return Some((pos / 0x1000) * 0x1000);
        }
    }
    if let Some(pos) = data.windows(5).position(|w| w == b"_DMI_") {
        if pos + 8 <= data.len() {
            let tbl_len = u16::from_le_bytes([data[pos + 6], data[pos + 7]]);
            if (0x20..=0x8000).contains(&tbl_len) {
                return Some((pos / 0x1000) * 0x1000);
            }
        }
    }
    None
}
