use crate::chips::{load_chip_db, lookup_chip, validate_chip_name};
use crate::flashrom::{
    check_blank_bytes, parse_detect_output, parse_progress, parse_verify_output, parse_wp_output,
    validate_passes, verify_multipass_md5,
};
use crate::state::AppState;
use crate::tempfile::TempFile;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

#[test]
fn test_chips_db_valid_dan_heuristik_1v8() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/chips.json");
    let db = load_chip_db(&path).expect("chips.json harus valid");
    assert!(db.len() >= 170, "minimal 170 chip, aktual: {}", db.len());

    let jv = lookup_chip(&db, "W25Q128JV-IM");
    assert!(jv.found && jv.voltage == "3.3V" && jv.voltage_source == "db");

    let nw = lookup_chip(&db, "W25Q512NW-IM");
    assert!(nw.found && nw.voltage == "1.8V" && nw.voltage_source == "db");

    let h1 = lookup_chip(&db, "GD25LB256X-NEW");
    assert!(!h1.found && h1.voltage == "1.8V (Heuristik)" && h1.voltage_source == "heuristic");

    let h2 = lookup_chip(&db, "XM25QU128Z");
    assert!(!h2.found && h2.voltage == "1.8V (Heuristik)" && h2.voltage_source == "heuristic");

    let unk = lookup_chip(&db, "CUSTOMCHIP999");
    assert!(!unk.found && unk.voltage == "Unknown" && unk.voltage_source == "unknown");
}

#[test]
fn test_validate_chip_name() {
    assert!(validate_chip_name("W25Q128JV").is_ok());
    assert!(validate_chip_name("GD25Q64(B)").is_ok());
    assert!(validate_chip_name("EN25Q32(A/B)").is_ok());
    assert_eq!(
        validate_chip_name("").unwrap_err().code,
        "ERR_CHIP_EMPTY_0x105"
    );
    assert_eq!(
        validate_chip_name("-p").unwrap_err().code,
        "ERR_CHIP_EMPTY_0x105"
    );
    assert_eq!(
        validate_chip_name("W25Q64;rm").unwrap_err().code,
        "ERR_CHIP_EMPTY_0x105"
    );
}

#[test]
fn test_appstate_hardware_lock_dan_panic_recovery() {
    let state = AppState::default();
    let lock = state.acquire_hw_lock().unwrap();
    assert_eq!(
        state.acquire_hw_lock().err().unwrap().code,
        "ERR_HW_BUSY_0x100"
    );
    assert_eq!(
        state.ensure_not_busy().unwrap_err().code,
        "ERR_HW_BUSY_0x100"
    );
    drop(lock);
    assert!(state.ensure_not_busy().is_ok());

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _l = state.acquire_hw_lock().unwrap();
        panic!("simulasi panic hardware");
    }));
    assert!(res.is_err());
    assert!(
        state.ensure_not_busy().is_ok(),
        "HardwareLock wajib lepas saat panic"
    );
}

#[test]
fn test_buffer_state_machine_dan_atomic_diff_reset() {
    let state = AppState::default();
    let mut g = state.lock_inner().unwrap();
    g.replace_buffer(vec![0xAA; 256], "chip:W25Q64".to_string(), false, false);
    g.diff_offsets.insert(10);
    assert_eq!(g.summary().diff_count, 1);
    assert!(!g.summary().saved_backup && !g.summary().dirty);

    g.mutate_buffer(vec![0xBB; 256]);
    let s = g.summary();
    assert!(
        s.dirty && s.diff_count == 0,
        "mutasi wajib kosongkan diff_offsets"
    );

    g.mark_saved("backup.bin".to_string());
    let s2 = g.summary();
    assert!(s2.saved_backup && !s2.dirty && s2.source_name == "backup.bin");
}

#[test]
fn test_tempfile_mode_0600_dan_drop_cleanup() {
    let p_saved;
    {
        let tmp = TempFile::with_data("test_perm", "bin", b"SECRET_BIOS").unwrap();
        p_saved = tmp.path().to_path_buf();
        assert!(p_saved.exists());
        #[cfg(unix)]
        {
            let mode = std::fs::metadata(&p_saved).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }
    assert!(!p_saved.exists(), "TempFile wajib terhapus saat Drop");
}

#[test]
fn test_flashrom_pure_parsers() {
    assert_eq!(parse_progress("Reading flash... 42%"), Some(42.0));

    let out_single = r#"Found Winbond flash chip "W25Q128.V" (16384 kB, SPI) on ch341a_spi."#;
    assert_eq!(parse_detect_output(out_single), vec!["W25Q128.V"]);

    let out_multi =
        "Multiple flash chip definitions match the detected chip(s): \"W25Q64BV\", \"W25Q64FV\"";
    assert_eq!(parse_detect_output(out_multi), vec!["W25Q64BV", "W25Q64FV"]);

    let out_id = r#"Identified GigaDevice SPI chip "GD25Q64(B)""#;
    assert_eq!(parse_detect_output(out_id), vec!["GD25Q64(B)"]);

    assert!(parse_verify_output("Verifying flash... VERIFIED.").is_ok());
    assert_eq!(
        parse_verify_output("FAILED at 0x000010").unwrap_err().code,
        "ERR_VERIFY_MISMATCH_0x103"
    );

    assert!(check_blank_bytes(&[0xFF; 64]).is_ok());
    let blank_err = check_blank_bytes(&[0xFF, 0xFF, 0x5A, 0xFF]).unwrap_err();
    assert_eq!(blank_err.code, "ERR_BLANK_NOT_EMPTY_0x107");
    assert!(blank_err.message.contains("0x00000002") && blank_err.message.contains("0x5A"));

    let wp = parse_wp_output(
        "Protection mode: hardware\nProtection range: start=0x00000000 len=0x00800000\n",
    );
    assert!(wp.supported && wp.enabled && wp.mode == "hardware");

    let wp_off = parse_wp_output(
        "Protection mode: disabled\nProtection range: start=0x00000000 len=0x00000000\n",
    );
    assert!(wp_off.supported && !wp_off.enabled);

    assert_eq!(
        validate_passes(0).unwrap_err().code,
        "ERR_READ_INVALID_PASS_0x111"
    );
    assert_eq!(
        validate_passes(4).unwrap_err().code,
        "ERR_READ_INVALID_PASS_0x111"
    );
    assert!(verify_multipass_md5(&[vec![1, 2, 3], vec![1, 2, 3]]).is_ok());
    assert_eq!(
        verify_multipass_md5(&[vec![1, 2, 3], vec![1, 2, 4]])
            .unwrap_err()
            .code,
        "ERR_READ_UNSTABLE_0x108"
    );
}

#[test]
fn test_audit_wp_flashrom_v16_length_dan_lookup_1v8_aman() {
    let wp_v16 =
        "Protection range: start=0x00000000 length=0x00000000 (none)\nProtection mode: disabled\n";
    let parsed = parse_wp_output(wp_v16);
    assert!(
        parsed.supported && !parsed.enabled,
        "flashrom 1.6 length=0x00000000 wajib enabled=false"
    );

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/chips.json");
    let db = load_chip_db(&path).unwrap();
    let ambig = lookup_chip(&db, "W25Q128");
    assert_ne!(
        ambig.voltage, "3.3V",
        "query ambigu 1.8V/3.3V dilarang lolos sebagai 3.3V"
    );
    let low_v = lookup_chip(&db, "W25Q128JW-CUSTOM");
    assert!(
        low_v.voltage.contains("1.8V"),
        "chip 1.8V tak dikenal dilarang dipetakan ke 3.3V"
    );
}

#[test]
fn test_platform_seam_defaults_dan_usb_id() {
    use crate::platform::{flashrom_bin, new_command, python_bin, CH341A_USB_ID};

    assert_eq!(CH341A_USB_ID, "1a86:5512");
    if cfg!(target_os = "windows") {
        assert_eq!(flashrom_bin(), "flashrom.exe");
        assert_eq!(python_bin(), "python");
    } else {
        assert_eq!(flashrom_bin(), "flashrom");
        assert_eq!(python_bin(), "python3");
    }
    assert_eq!(new_command(flashrom_bin()).get_program(), flashrom_bin());
    assert_eq!(new_command(python_bin()).get_program(), python_bin());
}

#[test]
fn test_audit_detect_no_chip_ch341a_dan_verify_does_not_match() {
    let no_chip_out =
        "flashrom v1.6.0\nUsing programmer \"CH341A\"\nNo EEPROM/flash device found.\n";
    assert!(
        parse_detect_output(no_chip_out).is_empty(),
        "teks programmer CH341A saat No EEPROM found dilarang dianggap nama chip"
    );
    assert_eq!(
        parse_verify_output("VERIFIED? Content DOES NOT MATCH")
            .unwrap_err()
            .code,
        "ERR_VERIFY_MISMATCH_0x103"
    );
}
