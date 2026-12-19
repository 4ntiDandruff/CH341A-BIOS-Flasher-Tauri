use crate::dmi::{ascii_map_1to1, extract_dmi_and_key, inject_dmi_bytes, overwrite_dmi_in_place};

#[test]
fn test_ascii_map_panjang_1to1() {
    let data = vec![0x41, 0xB3, 0x00, 0x7E, 0xFF, 0x20];
    let s = ascii_map_1to1(&data);
    assert_eq!(s.len(), data.len());
    assert_eq!(s, "A..~. ");
}

#[test]
fn test_extract_key_dari_msdm_biner() {
    let mut bios = vec![0xFFu8; 8192];
    let pos = 1000;
    bios[pos..pos + 4].copy_from_slice(b"MSDM");
    bios[pos + 4..pos + 8].copy_from_slice(&0x55u32.to_le_bytes());
    bios[pos + 9] = 0xB3;
    let key = b"VK7JG-NPHTM-C97JM-9MPGT-3V66T";
    bios[pos + 56..pos + 56 + key.len()].copy_from_slice(key);

    let info = extract_dmi_and_key(&bios);
    assert_eq!(info.windows_key, "VK7JG-NPHTM-C97JM-9MPGT-3V66T");
}

#[test]
fn test_key_offset_akurat_walau_byte_biner() {
    let mut bios = vec![0xFFu8; 8192];
    let pos = 1000;
    bios[pos..pos + 4].copy_from_slice(b"MSDM");
    bios[pos + 4..pos + 8].copy_from_slice(&0x55u32.to_le_bytes());
    bios[pos + 9] = 0xB3;
    bios[pos + 10] = 0xE4;
    bios[pos + 11] = 0x91;
    let key = b"VK7JG-NPHTM-C97JM-9MPGT-3V66T";
    let true_off = pos + 56;
    bios[true_off..true_off + key.len()].copy_from_slice(key);

    let info = extract_dmi_and_key(&bios);
    assert_eq!(info.windows_key_offset, true_off);
    assert_eq!(
        &bios[info.windows_key_offset..info.windows_key_offset + 5],
        b"VK7JG"
    );
}

#[test]
fn test_find_offset_ambigu_ditolak() {
    let mut bios = vec![0xFFu8; 8192];
    let dell = b"DELL INC.";
    bios[100..100 + dell.len()].copy_from_slice(dell);
    let tag = b"ABC1234";
    bios[499] = 0x20;
    bios[500..507].copy_from_slice(tag);
    bios[507] = 0x20;
    bios[2999] = 0x20;
    bios[3000..3007].copy_from_slice(tag);
    bios[3007] = 0x20;

    let info = extract_dmi_and_key(&bios);
    assert_eq!(info.service_tag_offset, 0);
}

#[test]
fn test_find_offset_unik_akurat() {
    let mut bios = vec![0xFFu8; 8192];
    let dell = b"DELL INC.";
    bios[100..100 + dell.len()].copy_from_slice(dell);
    let tag = b"XYZ9876";
    let off = 2500;
    bios[off - 1] = 0x20;
    bios[off..off + 7].copy_from_slice(tag);
    bios[off + 7] = 0x20;

    let info = extract_dmi_and_key(&bios);
    assert_eq!(info.service_tag_offset, off);
    assert_eq!(&bios[off..off + 7], tag);
}

#[test]
fn test_overwrite_shorter_with_null_padding() {
    let mut data = vec![65, 66, 67, 68, 0, 17, 34];
    overwrite_dmi_in_place(&mut data, 0, "ABCD", "XY").unwrap();
    assert_eq!(data, vec![88, 89, 0, 0, 0, 17, 34]);
}

#[test]
fn test_overwrite_selalu_null_pad() {
    let mut data = vec![65, 66, 67, 68, 17];
    overwrite_dmi_in_place(&mut data, 0, "ABCD", "XYZ").unwrap();
    assert_eq!(data, vec![88, 89, 90, 0, 17]);
}

#[test]
fn test_overwrite_pas_slot_diterima_tetangga_utuh() {
    let mut data = vec![65, 66, 0, 17];
    overwrite_dmi_in_place(&mut data, 0, "AB", "XY").unwrap();
    assert_eq!(data, vec![88, 89, 0, 17]);
    assert_eq!(data[3], 17);
}

#[test]
fn test_overwrite_lebih_panjang_dari_slot_ditolak() {
    let mut data = vec![65, 66, 0, 17];
    let err = overwrite_dmi_in_place(&mut data, 0, "AB", "XYZAB").unwrap_err();
    assert_eq!(err.code, "ERR_DMI_OVERFLOW_0x204");
}

#[test]
fn test_overwrite_tidak_rusak_tetangga() {
    let mut data = vec![b'A', b'B', b'C', 0x00, 0xDE, 0xAD, 0xBE, 0xEF];
    let err = overwrite_dmi_in_place(&mut data, 0, "ABC", "ABCDEFGH").unwrap_err();
    assert_eq!(err.code, "ERR_DMI_OVERFLOW_0x204");
    assert_eq!(&data[4..], &[0xDE, 0xAD, 0xBE, 0xEF]);
}

#[test]
fn test_overwrite_bug11_field_nempel_tabel_acpi() {
    let mut data = vec![0x11u8; 40];
    let old = "VK7JG-NPHTM-C97JM-9MPGT-3V66T";
    data[0..29].copy_from_slice(old.as_bytes());
    data[29..33].copy_from_slice(b"SSDT");
    overwrite_dmi_in_place(&mut data, 0, old, "NEWKY-NPHTM-C97JM-9MPGT-3V66T").unwrap();
    assert_eq!(&data[0..29], b"NEWKY-NPHTM-C97JM-9MPGT-3V66T");
    assert_eq!(&data[29..33], b"SSDT");
}

#[test]
fn test_overwrite_offset_basi_ditolak() {
    let mut data = vec![b'Z', b'Z', b'Z', 0x00];
    let err = overwrite_dmi_in_place(&mut data, 0, "AB", "XY").unwrap_err();
    assert_eq!(err.code, "ERR_DMI_OFFSET_INVALID_0x203");
}

#[test]
fn test_inject_dmi_tolak_empty_dan_signature_sampah() {
    let err_empty = inject_dmi_bytes(&[], &[1, 2, 3]).unwrap_err();
    assert_eq!(err_empty.code, "ERR_DMI_EMPTY_0x201");

    let mut old = vec![0x00u8; 0x40000];
    let junk = b"AMI BIOS SETUP UTILITY - DMI EDIT TOOL v2.1";
    old[0x2000..0x2000 + junk.len()].copy_from_slice(junk);
    let new = vec![0x11u8; 0x40000];
    let err = inject_dmi_bytes(&old, &new).unwrap_err();
    assert_eq!(err.code, "ERR_DMI_ANCHOR_NOT_FOUND_0x202");
}

#[test]
fn test_inject_dmi_terima_msdm_valid() {
    let mut old = vec![0x00u8; 0x40000];
    let pos = 0x10000;
    old[pos..pos + 4].copy_from_slice(b"MSDM");
    old[pos + 4..pos + 8].copy_from_slice(&0x55u32.to_le_bytes());
    old[pos + 9] = 0xB3;
    old[pos + 20] = 0xAB;
    let new = vec![0x11u8; 0x40000];
    let out = inject_dmi_bytes(&old, &new).expect("MSDM valid harus diterima");
    assert_eq!(out[pos + 20], 0xAB);
}

#[test]
fn test_inject_dmi_anchor3_sampah_vs_valid() {
    let mut old_bad = vec![0x00u8; 0x40000];
    old_bad[0x2000..0x2005].copy_from_slice(b"_DMI_");
    let new = vec![0x11u8; 0x40000];
    let err = inject_dmi_bytes(&old_bad, &new).unwrap_err();
    assert_eq!(err.code, "ERR_DMI_ANCHOR_NOT_FOUND_0x202");

    let mut old_ok = vec![0x00u8; 0x40000];
    let pos = 0x10000;
    old_ok[pos..pos + 5].copy_from_slice(b"_DMI_");
    old_ok[pos + 6..pos + 8].copy_from_slice(&0x0400u16.to_le_bytes());
    old_ok[pos + 20] = 0xCD;
    let out = inject_dmi_bytes(&old_ok, &new).expect("_DMI_ valid harus diterima");
    assert_eq!(out[pos + 20], 0xCD);
}

#[test]
fn test_inject_dmi_fallback_msdm_key_only() {
    let mut old = vec![0x00u8; 0x4000];
    let mut new = vec![0x11u8; 0x4000];
    old[0x200..0x204].copy_from_slice(b"MSDM");
    old[0x210..0x22D].copy_from_slice(b"AAAAA-BBBBB-CCCCC-DDDDD-EEEEE");
    new[0x500..0x504].copy_from_slice(b"MSDM");
    new[0x510..0x52D].copy_from_slice(b"11111-22222-33333-44444-55555");
    let out = inject_dmi_bytes(&old, &new).expect("fallback MSDM key harus sukses");
    assert_eq!(&out[0x510..0x52D], b"AAAAA-BBBBB-CCCCC-DDDDD-EEEEE");
}

#[test]
fn test_msdm_kedua_ditemukan_jika_msdm_pertama_sampah() {
    let mut bios = vec![0xFFu8; 0x30000];
    bios[0x100..0x114].copy_from_slice(b"ACPI MSDM not loaded");
    let pos = 0x10000;
    bios[pos..pos + 4].copy_from_slice(b"MSDM");
    bios[pos + 4..pos + 8].copy_from_slice(&0x55u32.to_le_bytes());
    let key = b"VK7JG-NPHTM-C97JM-9MPGT-3V66T";
    bios[pos + 56..pos + 56 + key.len()].copy_from_slice(key);

    let info = extract_dmi_and_key(&bios);
    assert_eq!(info.windows_key, "VK7JG-NPHTM-C97JM-9MPGT-3V66T");
    assert_eq!(info.windows_key_offset, pos + 56);

    let target = vec![0x11u8; 0x30000];
    let merged = inject_dmi_bytes(&bios, &target).expect("anchor MSDM kedua wajib ditemukan");
    assert_eq!(&merged[pos + 56..pos + 56 + key.len()], key);
}

#[test]
fn test_overwrite_tolak_kosong_dan_non_ascii() {
    let mut data = vec![b'A', b'B', b'C', b'D', 0x00];
    assert_eq!(
        overwrite_dmi_in_place(&mut data, 0, "ABCD", "")
            .unwrap_err()
            .code,
        "ERR_DMI_OVERFLOW_0x204"
    );
    assert_eq!(
        overwrite_dmi_in_place(&mut data, 0, "ABCD", "   ")
            .unwrap_err()
            .code,
        "ERR_DMI_OVERFLOW_0x204"
    );
    assert_eq!(
        overwrite_dmi_in_place(&mut data, 0, "ABCD", "A\nB")
            .unwrap_err()
            .code,
        "ERR_DMI_OVERFLOW_0x204"
    );
    assert_eq!(
        overwrite_dmi_in_place(&mut data, 0, "ABCD", "é")
            .unwrap_err()
            .code,
        "ERR_DMI_OVERFLOW_0x204"
    );
    assert_eq!(
        &data[0..4],
        b"ABCD",
        "buffer wajib tetap utuh saat validasi gagal"
    );
}
