use crate::chips::load_chip_db;
use std::path::PathBuf;

#[test]
fn fase1_chips_json_schema_and_safety() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/chips.json");
    let db = load_chip_db(&path).expect("chips.json harus valid");
    assert!(
        db.len() >= 170,
        "Minimal 170 chip SPI di chips.json, aktual: {}",
        db.len()
    );
    let jv = db.get("W25Q128JV-IM").expect("W25Q128JV-IM harus ada");
    assert_eq!(jv.voltage, "3.3V", "W25Q128JV-IM wajib 3.3V");
    let nw = db.get("W25Q512NW-IM").expect("W25Q512NW-IM harus ada");
    assert_eq!(nw.voltage, "1.8V", "W25Q512NW-IM wajib 1.8V");
    for (name, rec) in &db {
        assert!(!name.trim().is_empty(), "Nama chip kosong");
        assert!(!rec.manufacturer.trim().is_empty(), "Vendor kosong: {name}");
        assert!(rec.size_kb >= 512, "Ukuran tidak wajar: {name}");
        assert!(
            matches!(rec.voltage.as_str(), "3.3V" | "1.8V" | "1.8V-3.6V"),
            "Voltase tidak dikenal pada {name}: {}",
            rec.voltage
        );
    }
}
