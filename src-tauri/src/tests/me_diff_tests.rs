use crate::diff::compute_diff;
use crate::hex::{build_hex_page, search_buffer};
use crate::me::{
    analyze_me_region, clean_me_with_script, extract_me_bytes, parse_ifd_freg2, replace_me_bytes,
    IFD_FLVALSIG_U32,
};
use crate::tempfile::TempFile;
use std::collections::HashSet;

fn make_ifd_bios(
    total_len: usize,
    ifd_pos: usize,
    frba_unit: u32,
    me_base_4k: u32,
    me_limit_4k: u32,
) -> Vec<u8> {
    let mut data = vec![0xAAu8; total_len];
    data[ifd_pos..ifd_pos + 4].copy_from_slice(&IFD_FLVALSIG_U32.to_le_bytes());
    let flmap0: u32 = frba_unit << 16;
    data[ifd_pos + 4..ifd_pos + 8].copy_from_slice(&flmap0.to_le_bytes());
    let freg2_off = (frba_unit as usize * 0x10) + 8;
    let freg2: u32 = (me_limit_4k << 16) | me_base_4k;
    data[freg2_off..freg2_off + 4].copy_from_slice(&freg2.to_le_bytes());

    let me_start = (me_base_4k as usize) * 0x1000;
    data[me_start + 0x10..me_start + 0x14].copy_from_slice(b"$FPT");
    data[me_start + 0x24..me_start + 0x28].copy_from_slice(&8u32.to_le_bytes());
    data[me_start + 0x40..me_start + 0x4B].copy_from_slice(b"14.1.65.199");
    data[me_start + 0x40..me_start + 0x4C].copy_from_slice(b"14.1.65.1990");
    data
}

#[test]
fn test_me_ifd_dynamic_frba_dan_platform() {
    let bios = make_ifd_bios(0x20000, 0x10, 0x04, 0x03, 0x0A);
    assert_eq!(parse_ifd_freg2(&bios), Some((0x3000, 0xAFFF)));
    let info = analyze_me_region(&bios);
    assert!(info.found);
    assert!(info.ifd_valid);
    assert_eq!(info.platform, "Intel IFD");
    assert_eq!(info.freg2_base, Some(0x3000));
    assert_eq!(info.freg2_limit, Some(0xAFFF));
    assert_eq!(info.size_kb, 32);
    assert_eq!(info.version, "14.1.65.1990");
    assert_eq!(info.status, "Initialized (Dirty)");

    let bios_off0 = make_ifd_bios(0x20000, 0x00, 0x05, 0x04, 0x07);
    assert_eq!(parse_ifd_freg2(&bios_off0), Some((0x4000, 0x7FFF)));

    let mut no_ifd = vec![0xFFu8; 0x8000];
    no_ifd[0x1000..0x1004].copy_from_slice(b"$FPT");
    let info_no_ifd = analyze_me_region(&no_ifd);
    assert_eq!(info_no_ifd.platform, "Intel ME (No IFD)");
    assert!(!info_no_ifd.ifd_valid);

    let non_intel = vec![0x55u8; 0x4000];
    assert_eq!(
        analyze_me_region(&non_intel).platform,
        "Non-Intel / Unknown"
    );
}

#[test]
fn test_extract_dan_replace_me_donor_aman() {
    let bios = make_ifd_bios(0x20000, 0x10, 0x04, 0x03, 0x0A);
    let extracted = extract_me_bytes(&bios).unwrap();
    assert_eq!(extracted.len(), 0x8000);
    assert_eq!(&extracted[0x10..0x14], b"$FPT");

    let mut donor = vec![0x33u8; 0x4000];
    donor[0x10..0x14].copy_from_slice(b"$FPT");
    let patched = replace_me_bytes(&bios, &donor).unwrap();
    assert_eq!(
        &patched[0..0x3000],
        &bios[0..0x3000],
        "byte sebelum FREG2 wajib utuh"
    );
    assert_eq!(
        &patched[0x3000..0x7000],
        &donor[..],
        "donor wajib tersalin tepat"
    );
    assert!(
        patched[0x7000..=0xAFFF].iter().all(|&b| b == 0xFF),
        "sisa slot wajib 0xFF"
    );
    assert_eq!(
        &patched[0xB000..],
        &bios[0xB000..],
        "byte setelah FREG2 wajib utuh"
    );

    let err_no_ifd = extract_me_bytes(&[0xFFu8; 0x4000]).unwrap_err();
    assert_eq!(err_no_ifd.code, "ERR_ME_NO_IFD_0x308");

    let err_full_bios = replace_me_bytes(&bios, &bios[..0x6000]).unwrap_err();
    assert_eq!(err_full_bios.code, "ERR_ME_DONOR_INVALID_0x309");

    let err_no_fpt = replace_me_bytes(&bios, &[0x22u8; 0x2000]).unwrap_err();
    assert_eq!(err_no_fpt.code, "ERR_ME_DONOR_INVALID_0x309");

    let mut oversized = vec![0x22u8; 0x9000];
    oversized[0..4].copy_from_slice(b"$FPT");
    let err_big = replace_me_bytes(&bios, &oversized).unwrap_err();
    assert_eq!(err_big.code, "ERR_ME_DONOR_INVALID_0x309");
}

#[test]
fn test_clean_me_modes_dan_mock_script() {
    let script = TempFile::with_data(
        "mock_me",
        "py",
        b"import sys\nargs=sys.argv[1:]\nsoft='-S' in args\nout=args[args.index('-O')+1]\nopen(out,'wb').write(b'SOFT' if soft else b'STRP')\n",
    )
    .unwrap();

    let res_strip =
        clean_me_with_script(&[1, 2, 3, 4], "python_strip", "python3", script.path()).unwrap();
    assert_eq!(res_strip, b"STRP");

    let res_soft =
        clean_me_with_script(&[1, 2, 3, 4], "python_soft", "python3", script.path()).unwrap();
    assert_eq!(res_soft, b"SOFT");

    let err_mode = clean_me_with_script(&[1, 2], "flag", "python3", script.path()).unwrap_err();
    assert_eq!(err_mode.code, "ERR_ME_MODE_UNSUPPORTED_0x307");

    let err_spawn = clean_me_with_script(
        &[1, 2],
        "python_strip",
        "nonexistent_py_bin_xyz",
        script.path(),
    )
    .unwrap_err();
    assert_eq!(err_spawn.code, "ERR_ME_SPAWN_FAIL_0x306");
}

#[test]
fn test_compare_diff_dan_cap_1000() {
    let (r_id, off_id) = compute_diff(&[0u8; 1024], &[0u8; 1024]).unwrap();
    assert!(r_id.identical && r_id.size_match && r_id.diff_count == 0 && off_id.is_empty());

    let a = vec![0u8; 256];
    let mut b = vec![0u8; 256];
    b[100] = 0xFF;
    let (r_one, off_one) = compute_diff(&a, &b).unwrap();
    assert!(!r_one.identical && r_one.diff_count == 1 && r_one.first_offset == Some(100));
    assert!(off_one.contains(&100));

    let (r_sz, _) = compute_diff(&[1u8; 100], &[1u8; 200]).unwrap();
    assert!(!r_sz.size_match && r_sz.message.contains("Size beda"));

    assert_eq!(
        compute_diff(&[], &[1]).unwrap_err().code,
        "ERR_BUFFER_EMPTY_0x106"
    );
    assert_eq!(
        compute_diff(&[1], &[]).unwrap_err().code,
        "ERR_DIFF_EMPTY_0x402"
    );

    let (r_cap, off_cap) = compute_diff(&[0u8; 5000], &[1u8; 5000]).unwrap();
    assert_eq!(r_cap.diff_count, 5000);
    assert_eq!(off_cap.len(), 1000);
    assert!(r_cap.sample_capped);
}

#[test]
fn test_hex_paging_dan_search_next() {
    let mut data = vec![0xFFu8; 8192];
    data[0x100..0x104].copy_from_slice(b"MSDM");
    data[0x1500..0x1504].copy_from_slice(b"MSDM");
    data[0x200..0x204].copy_from_slice(&[0x5A, 0xA5, 0xF0, 0x0F]);

    let mut diffs = HashSet::new();
    diffs.insert(0x100);
    let page = build_hex_page(&data, &diffs, 0, 4096).unwrap();
    assert_eq!(page.rows.len(), 256);
    assert!(!page.has_prev && page.has_next);
    assert!(page.rows[16].diff_mask[0]);

    let hit1 = search_buffer(&data, "MSDM", 0).unwrap();
    assert_eq!(hit1.offset, Some(0x100));
    assert_eq!(hit1.mode, "ascii");
    let hit2 = search_buffer(&data, "MSDM", 0x101).unwrap();
    assert_eq!(hit2.offset, Some(0x1500));

    let hit_hex = search_buffer(&data, "5A A5 F0 0F", 0).unwrap();
    assert_eq!(hit_hex.offset, Some(0x200));
    assert_eq!(hit_hex.mode, "hex");

    assert_eq!(
        search_buffer(&data, "0xABC", 0).unwrap_err().code,
        "ERR_HEX_RANGE_0x403"
    );
    assert_eq!(
        build_hex_page(&data, &diffs, 8192, 4096).unwrap_err().code,
        "ERR_HEX_RANGE_0x403"
    );
}

#[test]
fn test_freg2_tolak_base_nol_dan_prioritaskan_fpt_dalam_freg2() {
    let mut zero_freg2 = vec![0xAAu8; 0x10000];
    zero_freg2[0x10..0x14].copy_from_slice(&IFD_FLVALSIG_U32.to_le_bytes());
    zero_freg2[0x14..0x18].copy_from_slice(&(0x04u32 << 16).to_le_bytes());
    zero_freg2[0x48..0x4C].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        parse_ifd_freg2(&zero_freg2),
        None,
        "FREG2 base=0 tidak boleh menimpa IFD"
    );
    assert_eq!(
        extract_me_bytes(&zero_freg2).unwrap_err().code,
        "ERR_ME_NO_IFD_0x308"
    );

    let mut bios = make_ifd_bios(0x20000, 0x10, 0x04, 0x03, 0x0A);
    bios[0x1200..0x1204].copy_from_slice(b"$FPT"); // string palsu di luar FREG2
    let info = analyze_me_region(&bios);
    assert_eq!(info.offset, "0x00003010", "wajib pilih $FPT di dalam FREG2");
}

#[test]
fn test_me_exact_slot_donor_dan_freg2_tanpa_fpt_tidak_nyasar() {
    let bios = make_ifd_bios(0x20000, 0x10, 0x04, 0x03, 0x0A);
    let mut exact_donor = vec![0x55u8; 0x8000];
    exact_donor[0x10..0x14].copy_from_slice(b"$FPT");
    let patched =
        replace_me_bytes(&bios, &exact_donor).expect("donor tepat ukuran slot FREG2 wajib sukses");
    assert_eq!(&patched[0x3000..0xB000], &exact_donor[..]);
    assert_eq!(&patched[0xB000..], &bios[0xB000..]);

    let mut wiped_me = make_ifd_bios(0x20000, 0x10, 0x04, 0x03, 0x0A);
    wiped_me[0x3000..0xB000].fill(0xFF);
    wiped_me[0x12000..0x12004].copy_from_slice(b"$FPT");
    let info = analyze_me_region(&wiped_me);
    assert!(
        !info.found,
        "FREG2 valid yang kosong dilarang nyasar ke $FPT di luar FREG2"
    );
    assert_eq!(info.status, "IFD Valid ($FPT Tidak Ditemukan)");
}
