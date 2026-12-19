use crate::chips::validate_chip_name;
use crate::dmi::{extract_dmi_and_key, inject_dmi_bytes, overwrite_dmi_in_place};
use crate::flashrom::{parse_detect_output, parse_verify_output, validate_passes};
use crate::hex::{build_hex_page, search_buffer};
use crate::me::{analyze_me_region, clean_me_with_script, extract_me_bytes, replace_me_bytes, IFD_FLVALSIG_U32};
use crate::state::{read_bounded_file, write_bounded_file, AppState, MAX_BIOS_BYTES, MAX_LOG_BYTES};
use crate::tempfile::TempFile;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::path::Path;
use std::sync::{Arc, Barrier};

#[test]
fn breakit_file_0_byte_dan_lebih_64mib_dan_path_kosong() {
    assert_eq!(read_bounded_file("", MAX_BIOS_BYTES, "ERR_IO_FILE_0x401").unwrap_err().code, "ERR_IO_FILE_0x401");
    assert_eq!(read_bounded_file("   ", MAX_BIOS_BYTES, "ERR_IO_FILE_0x401").unwrap_err().code, "ERR_IO_FILE_0x401");

    let empty = TempFile::new("breakit_zero", "bin").unwrap();
    assert_eq!(read_bounded_file(&empty.path_str(), MAX_BIOS_BYTES, "ERR_IO_FILE_0x401").unwrap_err().code, "ERR_IO_FILE_0x401");
    assert_eq!(read_bounded_file(&empty.path_str(), MAX_BIOS_BYTES, "ERR_DIFF_EMPTY_0x402").unwrap_err().code, "ERR_DIFF_EMPTY_0x402");
    assert_eq!(read_bounded_file(&empty.path_str(), MAX_BIOS_BYTES, "ERR_DMI_EMPTY_0x201").unwrap_err().code, "ERR_DMI_EMPTY_0x201");

    // Sparse file 64 MiB + 1 byte -> ditolak via metadata tanpa alokasi RAM 64 MiB
    let huge = TempFile::new("breakit_huge", "bin").unwrap();
    let f = OpenOptions::new().write(true).open(huge.path()).unwrap();
    f.set_len((MAX_BIOS_BYTES as u64) + 1).unwrap();
    drop(f);
    assert_eq!(read_bounded_file(&huge.path_str(), MAX_BIOS_BYTES, "ERR_IO_FILE_0x401").unwrap_err().code, "ERR_IO_FILE_0x401");

    let log_dst = TempFile::new("breakit_log", "log").unwrap();
    let big_log = vec![b'A'; MAX_LOG_BYTES + 1];
    assert_eq!(write_bounded_file(&log_dst.path_str(), &big_log, MAX_LOG_BYTES).unwrap_err().code, "ERR_IO_FILE_0x401");
    assert_eq!(write_bounded_file("", b"ok", MAX_LOG_BYTES).unwrap_err().code, "ERR_IO_FILE_0x401");
}

#[test]
fn breakit_dump_korup_non_utf8_dan_offset_overflow() {
    let corrupt: Vec<u8> = (0u8..=255u8).cycle().take(4096).collect();
    let dmi = extract_dmi_and_key(&corrupt);
    assert_eq!(dmi.windows_key, "Not Found");
    let me = analyze_me_region(&corrupt);
    assert_eq!(me.platform, "Non-Intel / Unknown");

    let mut buf = vec![0xFFu8; 64];
    assert_eq!(overwrite_dmi_in_place(&mut buf, usize::MAX, "AB", "CD").unwrap_err().code, "ERR_DMI_OFFSET_INVALID_0x203");
    assert_eq!(overwrite_dmi_in_place(&mut buf, 63, "AB", "CD").unwrap_err().code, "ERR_DMI_OFFSET_INVALID_0x203");
    assert_eq!(overwrite_dmi_in_place(&mut buf, 0, "", "CD").unwrap_err().code, "ERR_DMI_OFFSET_INVALID_0x203");
}

#[test]
fn breakit_nama_chip_dan_passes_berbahaya() {
    for bad in ["", "   ", "-p", "--wp-disable", "W25Q64;id", "W25Q64|cat", "W25Q64\n", "../etc/passwd", "W25Q 64"] {
        assert_eq!(validate_chip_name(bad).unwrap_err().code, "ERR_CHIP_EMPTY_0x105", "harus tolak: {bad:?}");
    }
    let too_long = "W".repeat(129);
    assert_eq!(validate_chip_name(&too_long).unwrap_err().code, "ERR_CHIP_EMPTY_0x105");

    for bad_pass in [0u8, 4, 99, 255] {
        assert_eq!(validate_passes(bad_pass).unwrap_err().code, "ERR_READ_INVALID_PASS_0x111");
    }
}

#[test]
fn breakit_donor_me_palsu_dan_mode_ilegal_dan_python_error() {
    let mut bios = vec![0xAAu8; 0x10000];
    bios[0x10..0x14].copy_from_slice(&IFD_FLVALSIG_U32.to_le_bytes());
    bios[0x14..0x18].copy_from_slice(&(0x04u32 << 16).to_le_bytes());
    bios[0x48..0x4C].copy_from_slice(&((0x05u32 << 16) | 0x02u32).to_le_bytes());

    assert_eq!(replace_me_bytes(&bios, &[]).unwrap_err().code, "ERR_ME_DONOR_INVALID_0x309");
    assert_eq!(replace_me_bytes(&bios, &bios[..0x3000]).unwrap_err().code, "ERR_ME_DONOR_INVALID_0x309");
    let mut fake_fpt_too_big = vec![0x00u8; 0x5000];
    fake_fpt_too_big[0..4].copy_from_slice(b"$FPT");
    assert_eq!(replace_me_bytes(&bios, &fake_fpt_too_big).unwrap_err().code, "ERR_ME_DONOR_INVALID_0x309");
    assert_eq!(extract_me_bytes(&[0x00u8; 32]).unwrap_err().code, "ERR_ME_NO_IFD_0x308");

    let missing_script = Path::new("/tmp/nonexistent_me_cleaner_breakit_xyz.py");
    assert_eq!(clean_me_with_script(&[1, 2], "python_strip", "python3", missing_script).unwrap_err().code, "ERR_ME_SPAWN_FAIL_0x306");
    assert_eq!(clean_me_with_script(&[1, 2], "evil_mode", "python3", missing_script).unwrap_err().code, "ERR_ME_MODE_UNSUPPORTED_0x307");

    let fail_script = TempFile::with_data("me_fail", "py", b"import sys\nsys.stderr.write('boom')\nsys.exit(2)\n").unwrap();
    let e_fail = clean_me_with_script(&[1, 2], "python_strip", "python3", fail_script.path()).unwrap_err();
    assert_eq!(e_fail.code, "ERR_ME_PYTHON_FAIL_0x305");
    assert!(e_fail.context.contains("boom"));

    let empty_out_script = TempFile::with_data("me_empty", "py", b"import sys\n").unwrap();
    let e_empty = clean_me_with_script(&[1, 2], "python_strip", "python3", empty_out_script.path()).unwrap_err();
    assert_eq!(e_empty.code, "ERR_ME_READ_OUT_0x304");
}

#[test]
fn breakit_race_paralel_hardware_lock() {
    let state = Arc::new(AppState::default());
    let threads = 8usize;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::new();
    for _ in 0..threads {
        let s = Arc::clone(&state);
        let b = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            b.wait();
            match s.acquire_hw_lock() {
                Ok(_lock) => {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                    Ok(())
                }
                Err(e) => Err(e.code),
            }
        }));
    }
    let mut wins = 0usize;
    let mut busy_errs = 0usize;
    for h in handles {
        match h.join().unwrap() {
            Ok(()) => wins += 1,
            Err(code) => {
                assert_eq!(code, "ERR_HW_BUSY_0x100");
                busy_errs += 1;
            }
        }
    }
    assert_eq!(wins, 1, "tepat 1 thread boleh pegang HardwareLock");
    assert_eq!(busy_errs, threads - 1);
    assert!(state.ensure_not_busy().is_ok());
}

#[test]
fn breakit_hex_dan_parser_edge_cases() {
    let data = vec![0x12u8; 512];
    let diffs = HashSet::new();
    let p_clamp = build_hex_page(&data, &diffs, 0, 999_999).unwrap();
    assert_eq!(p_clamp.limit, 16384);
    let p_def = build_hex_page(&data, &diffs, 0, 0).unwrap();
    assert_eq!(p_def.limit, 4096);
    assert_eq!(build_hex_page(&data, &diffs, usize::MAX, 4096).unwrap_err().code, "ERR_HEX_RANGE_0x403");
    assert_eq!(search_buffer(&data, "   ", 0).unwrap_err().code, "ERR_HEX_RANGE_0x403");
    assert_eq!(search_buffer(&data, "hex:ZZ", 0).unwrap_err().code, "ERR_HEX_RANGE_0x403");
    assert_eq!(search_buffer(&data, "ascii:", 0).unwrap_err().code, "ERR_HEX_RANGE_0x403");
    assert_eq!(search_buffer(&data, "12", 512).unwrap_err().code, "ERR_HEX_RANGE_0x403");

    assert!(parse_detect_output("No EEPROM/flash device found.").is_empty());
    assert_eq!(parse_verify_output("Verifying flash... FAILED!").unwrap_err().code, "ERR_VERIFY_MISMATCH_0x103");
    assert_eq!(inject_dmi_bytes(&[1, 2], &[]).unwrap_err().code, "ERR_DMI_EMPTY_0x201");
}

#[test]
fn breakit_tolak_direktori_dan_dev_special_file() {
    assert_eq!(read_bounded_file("/tmp", MAX_BIOS_BYTES, "ERR_IO_FILE_0x401").unwrap_err().code, "ERR_IO_FILE_0x401");
    assert_eq!(read_bounded_file("/dev/null", MAX_BIOS_BYTES, "ERR_IO_FILE_0x401").unwrap_err().code, "ERR_IO_FILE_0x401");
    assert_eq!(write_bounded_file("/tmp", b"data", MAX_LOG_BYTES).unwrap_err().code, "ERR_IO_FILE_0x401");
}

#[test]
fn breakit_tolak_write_ke_dev_null() {
    assert_eq!(write_bounded_file("/dev/null", b"bios", MAX_LOG_BYTES).unwrap_err().code, "ERR_IO_FILE_0x401");
}
