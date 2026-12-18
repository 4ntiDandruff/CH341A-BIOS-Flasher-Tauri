# BLUEPRINT: BIOS Flasher Professional v3.0 (Tauri v2 Rust + Vanilla ESM + Tailwind v4 CLI)
**Status**: Spesifikasi Arsitektur Definitif (Terverifikasi Bebas Ambigu)
**Target Proyek**: `./` (overhaul clean-room di branch terisolasi `overhaul/v3-clean-room`)
**Operator & Orchestrator**: Cak (Hizam Nahari) & AI Orchestrator
**Skill Rujukan**: Fase 1-2: `tauri-v2-desktop-skill`, `rust-testing`; Fase 3: `dark-modern-tech-ui-skill`; Fase 4: `eeprom-flashing-skill`; Fase 5: `workbench-opsec-sanitization-skill`

## 1. Ringkasan Eksekutif & Batas Scope
Aplikasi desktop native Linux ringan untuk memprogram, membaca, memverifikasi, membandingkan, dan memodifikasi firmware BIOS/EEPROM SPI memakai programmer **CH341A USB SPI** (`1a86:5512`) dan `flashrom` di meja servis **Megapass Sidoarjo**. Versi v3.0 dibangun clean-room untuk membuang 119 MB `node_modules`, memecah file monolitik menjadi modul `<300` baris, memindahkan kepemilikan buffer 8-64 MB ke Rust `AppState`, menambah upgrade fungsional meja servis (chip modern + heuristik 1.8V, ME Soft-Disable/Extract/Replace Donor, Safe Read 2x/3x), serta merombak UI ke tema gelap 100% Borderless Solid Matte sesuai `AGENTS.md`.

- **Masuk Scope**: Deteksi USB live (`1a86:5512`), Auto-Detect + pemilih multi-chip + `chips.json` (>=170 IC modern sinkron `flashrom v1.6.0` + heuristik 1.8V), Read 1x & Safe Read 2x/3x (verifikasi MD5 identik), Backup (+MD5), Load File, Erase, Write, Verify, Blank Check, Write-Protect Status/Disable (`--wp-status`/`--wp-disable`), Instant Mode atomik (`Erase -> Write -> Verify`), Virtual Paged Hex Viewer 4 KB + Search/Next (Hex/ASCII, `Ctrl+F`), Compare/Diff (MD5 fast-path + `*XX*`), Smart DMI/MSDM Extractor + Inline Editor + DMI Injector, Intel ME Detector (IFD/`FREG2`/`$FPT`/platform) + Cleaner (`me_cleaner.py` Strip & Soft-Disable `-S`) + Extract/Replace Donor ME Region, Pre-flight Gate + Backup Guard menyeluruh, Audio Chime/Alert, BSOD Diagnostic Modal + Export `.log`, About & Catatan Rilis.
- **Non-Goals**: Tanpa server HTTP/web publik, tanpa DB SQL/ORM eksternal, tanpa programmer selain `ch341a_spi`, tanpa unlock password BIOS per-vendor, tanpa UEFI/FIT unpacker, tanpa auto-updater/download BIOS online, tanpa mode ME Cleaner palsu (`flag`), dan tanpa Node.js/npm saat dev maupun build.

## 2. Audit Legacy vs Solusi Baru
Paket produksi `bios-flasher-professional 2.2.7` (`/usr/bin/bios-flasher`, terinstal via `dpkg`) tetap online dan tidak disentuh hingga cutover Fase 5. Sebelum menulis kode Fase 1, commit terakhir `main` ditandai tag `v2.2.7-legacy`, lalu seluruh pengembangan v3.0 dikerjakan di branch `overhaul/v3-clean-room`.

- **Emas (Dipertahankan & Disempurnakan)**: 16 alur domain CH341A/BIOS, 22 unit test regresi (anti-skew `ascii_map_1to1`, anti-overflow `overwrite_dmi_value`, 3-anchor `inject_dmi`, offset DMI unik 1x), RAII `TempFile` mode `0600`, dual-stream stdout+stderr `flashrom`, Pre-flight 1.8V/unknown/size, Backup Guard, native dialog `ask()`, parser IFD FREG2 + `$FPT`, `chips.json` + `me_cleaner.py`, udev `40-ch341a.rules`.
- **Ampas (Dibuang Total)**: `node_modules/` (119 MB), React 19, Vite 7, daisyUI v5, `package.json`, `package-lock.json`, `vite.config.js`, monolit `src/App.jsx` (1.787L) & `src-tauri/src/lib.rs` (1.470L), kirim JSON `Vec<u8>` 32-100 MB antar IPC, `tauri-plugin-opener` (tidak dipakai), aset scaffold (`tauri.svg`/`vite.svg`/`react.svg`), duplikat `chips.json` & `me_cleaner.py` di root, `csp: null`, fallback path absolut di Rust, label salah `W25Q128JV-IM` (`1.8V` -> `3.3V`), serta emoji/glow/pulse/border daisyUI.

**Audit Komparatif (Akar Masalah Lama -> Solusi Bersih Baru)**:
1. `node_modules` 119 MB + Vite/React -> `cargo-tauri` + `tailwindcss` v4 Standalone CLI (`--minify`) + Vanilla ES Modules (`withGlobalTauri: true`), 0 B `node_modules`.
2. Kirim buffer 8-16 MB lewat JSON berulang antar IPC -> Rust `AppState` sebagai *single source of truth* + virtual hex paging 4 KB (`get_hex_page`), trafik IPC turun dari puluhan MB ke beberapa KB.
3. Monolit `lib.rs` & `App.jsx` -> Modul Rust & JS terpisah (`<300L`/file) + pola satu arah `setState(patch)` di `store.js` agar bebas desinkronisasi DOM.
4. Celah legacy (`handleWrite` lolos Backup Guard, judul dialog size mismatch salah, `Detect Chip` tak direct, `dirty` buffer tak tercatat, `line` error hardcode, search selalu dari 0) -> Guard terpusat di `AppState` + `DiagnosticError` seragam + search `Next` + `instant_flash` atomik di Rust.
5. Keterbatasan meja servis modern (DB 82 chip kurang IC 2020-2026 + salah voltase `W25Q128JV-IM`; `me_cleaner.py` buntu di CSME 12-16+; baca 2-3x SOP manual; Write-Protect tanpa unlock) -> DB `>=170` chip + heuristik 1.8V, ME Soft-Disable `-S` + Extract/Replace Donor ME `FREG2`, Safe Read `2x`/`3x` MD5 verify, dan `check_wp`/`disable_wp`.

## 3. Tech Stack, Resource Guard & Topologi
- **Backend & Packaging**: Rust (Edition 2021) + Tauri v2 (`tauri 2.x`, `tauri-plugin-dialog 2.x`, `serde`, `serde_json`, `md-5`, `regex`) dibuild via `cargo-tauri` menjadi `.deb` dan `.AppImage`.
- **Frontend**: Semantic HTML5 + native `<dialog>` + `<progress>` + Vanilla ES Modules (`type="module"`) via `window.__TAURI__` (`withGlobalTauri: true`) + **Tailwind CSS v4 Standalone CLI** (`--minify`) + inline SVG solid 24x24. `frontend/css/input.css` wajib memuat `@import "tailwindcss";`, `@source "../index.html";`, `@source "../js";`, dan `@theme` token matte OLED.
- **OS Runtime Dependencies**: `flashrom` (`>=1.6.0`), `lsusb`, `python3` (khusus `me_cleaner.py`), WebKit2GTK 4.1, udev `/etc/udev/rules.d/40-ch341a.rules`.
- **Alasan & Trade-Off**: Cold start `<250 ms`, RAM idle `<40 MB`, RAM aktif buffer 16 MB `<80 MB`, 0 B `node_modules`, bebas kendala parser Alpine CSP dan bebas `'unsafe-eval'`. Trade-off: DOM rendering eksplisit di Vanilla ESM; dimitigasi `store.js` (`setState(patch)` -> renderer per panel) dan modul `<300` baris.
- **Teknologi Terlarang**: Node.js/npm/pnpm/yarn sebagai dependensi proyek, `node_modules/`, `package.json`, React/Vue/Svelte/Alpine, Vite/Webpack, daisyUI, Electron, `tauri-plugin-fs`, `tauri-plugin-opener`, ORM/DB eksternal, CDN runtime.
- **Plafon Resource & Kualitas**: RAM idle `<40 MB`; RAM puncak dump 16 MB `<80 MB`; batas ukuran file dump `MAX_BIOS_BYTES = 64 MiB` (67.108.864 byte); compile CSS `<1` detik; setiap file sumber tulis-tangan (`.rs`, `.js`, `.html`, `input.css`, `.sh`) `<300` baris (mengecualikan `app.css` minify & `me_cleaner.py` upstream); `cargo clippy --all-targets -- -D warnings` nol peringatan.

```text
[ WebKitGTK Frontend: HTML5 + Vanilla ESM (setState) + Tailwind v4 CSS ]
       | window.__TAURI__.core.invoke / event.listen / dialog
       v
[ Tauri v2 IPC Gateway (Strict CSP + Minimal Capabilities) ]
       |
       +--> [ Managed AppState (Mutex<BufferState> + AtomicBool busy) ]
       |      - Buffer RAM (<=64 MiB), MD5, saved_backup, dirty, ChipInfo
       |      - Virtual Hex Page (4 KB), DMI/ME Cache, Diff HashSet
       |
       +--> [ Worker Thread (std::thread) + RAII HardwareLock + TempFile 0600 ]
              +--> flashrom (-p ch341a_spi) -> dual-stream + Safe Read 2x/3x + WP
              +--> lsusb (1a86:5512)        -> live USB poll (3s, non-locking)
              +--> python3 me_cleaner.py    -> ME Strip / Soft-Disable (-S)
```

## 4. Struktur Folder & Kontrak Antarmuka
```text
CH341A-programer/
├── blueprint.md                 # Kontrak arsitektur tunggal (<=350L)
├── LICENSE / README.md / CHANGELOG.md
├── docs/                        # SOP-MEJA-BIOS-FLASHER.md & .html
├── scripts/
│   ├── build-css.sh             # Resolve ROOT_DIR dinamis, compile Tailwind v4 CLI (--minify)
│   └── check.sh                 # Gate otomatis lengkap (lihat Bab 9)
├── frontend/                    # frontendDist Tauri v2 (zero bundler)
│   ├── index.html               # Shell 2-pane + native <dialog> modals (<300L)
│   ├── css/                     # input.css (@import/@source/@theme), app.css
│   └── js/
│       ├── tauri-api.js         # Wrapper tipis window.__TAURI__ (core/event/dialog)
│       ├── store.js             # State flat + setState(patch) -> subscribers/renderers
│       ├── icons.js             # Inline SVG solid 24x24 (fill="currentColor")
│       ├── audio.js             # Web Audio API: chime 587.33Hz sine / bass 180Hz triangle
│       ├── hex-view.js          # Renderer 4KB page, pagination, search/next, diff *XX*
│       ├── dmi-panel.js         # Smart Card DMI, copy clipboard, inline edit
│       ├── me-panel.js          # Panel status Intel ME (IFD/FREG2), Clean, Extract/Replace
│       ├── modals.js            # Kontroler <dialog> Injector, BSOD, ME Clean, About, Rilis
│       ├── preflight.js         # Gate voltase, size mismatch, Backup Guard, konfirmasi Erase/Write
│       └── app.js               # Bootstrap, sidebar 1-klik, Safe Read 1x/2x/3x, multi-chip, WP, Ctrl+F
└── src-tauri/
    ├── Cargo.toml / Cargo.lock / build.rs / tauri.conf.json
    ├── capabilities/default.json
    ├── icons/                   # Ikon aplikasi squircle B (32/128/ico/icns)
    ├── resources/
    │   ├── chips.json           # Single source DB >=170 chip SPI sinkron flashrom 1.6
    │   └── me_cleaner.py        # Single source upstream Intel ME cleaner
    └── src/
        ├── main.rs              # Entry binary (<=10L)
        ├── lib.rs               # Builder Tauri, managed AppState, 24 command registry
        ├── error.rs             # DiagnosticError + macro diagnose_err!
        ├── tempfile.rs          # RAII TempFile mode 0600 + Drop cleanup
        ├── state.rs             # AppState, BufferState, HardwareLock RAII guard
        ├── chips.rs             # Loader resources/chips.json + fuzzy lookup + heuristik 1.8V
        ├── flashrom.rs          # Runner dual-stream + parser murni + 9 aksi hardware
        ├── hex.rs               # Paging 4KB, first_non_ff, search Hex/ASCII berlanjut
        ├── diff.rs              # MD5 fast-path + byte-per-byte diff (cap 1000 offsets)
        ├── dmi.rs               # ascii_map_1to1, extractor, strict overwrite, 3-anchor injector
        ├── me.rs                # IFD FREG2 + $FPT analyzer, me_cleaner (-S/strip), Extract/Replace ME
        └── tests/               # Submodul unit & Break-It tests (<300L/file)
            ├── mod.rs
            ├── dmi_tests.rs     # Regresi DMI, MSDM, overwrite, 3-anchor injector
            ├── me_diff_tests.rs # Regresi ME IFD/$FPT/Extract/Replace, diff, hex paging/search
            ├── hw_state_tests.rs# AppState, HardwareLock, TempFile 0600, flashrom/SafeRead, chips+heuristik
            └── breakit_tests.rs # Uji adversarial: 0B, >64MiB, non-UTF8, race, path/mode/donor ilegal
```

**Konvensi IPC & Skema DTO Eksak**:
- Parameter command Rust (`snake_case`) dipanggil dari JS menggunakan `camelCase` (konvensi baku Tauri v2). Seluruh payload return JSON memakai `snake_case` seragam.
- **Tipe Error Seragam**: Seluruh command yang dapat gagal (22 dari 24 command) WAJIB mengembalikan `Result<T, DiagnosticError>` dengan bentuk `{ code: String, message: String, file: String, line: u32, context: String }`. Hanya `check_usb() -> bool` dan `clear_diff() -> ()` yang infallible.
- **DTO Return Eksak**:
  - `ChipInfo`: `{ found: bool, name: String, manufacturer: String, size_kb: u64, voltage: String, voltage_source: String, package: String }` (`voltage_source`: `"db"` | `"heuristic"` | `"unknown"`).
  - `DetectResult`: `{ detected: bool, chips: [String], selected: String, chip_info: ChipInfo, raw_output: String }`
  - `OpResult`: `{ ok: bool, message: String, duration_ms: u64, raw_output: String }`
  - `WpStatus`: `{ supported: bool, enabled: bool, mode: String, range: String, raw_output: String }`
  - `BackupResult`: `{ path: String, md5: String, size_bytes: usize }`
  - `DmiInfo`: `{ brand: String, model: String, windows_key: String, windows_key_offset: usize, serial_number: String, serial_number_offset: usize, board_id: String, board_id_offset: usize, service_tag: String, service_tag_offset: usize }`
  - `MeInfo`: `{ found: bool, platform: String, ifd_valid: bool, freg2_base: Option<usize>, freg2_limit: Option<usize>, offset: String, size_kb: usize, version: String, status: String }` (`platform`: `"Intel IFD"` | `"Intel ME (No IFD)"` | `"Non-Intel / Unknown"`).
  - `BufferSummary`: `{ loaded: bool, size_bytes: usize, non_ff_bytes: usize, used_pct: f64, first_data_offset: Option<usize>, md5: String, source_name: String, saved_backup: bool, dirty: bool, dmi: DmiInfo, me: MeInfo, diff_count: usize }`
  - `HexPage`: `{ offset: usize, limit: usize, total_size: usize, rows: [{ offset: usize, bytes: [String], diff_mask: [bool], ascii: String }], has_prev: bool, has_next: bool }` (`limit` default `4096`, di-clamp `256..=16384` dan dibulatkan kelipatan `16`).
  - `SearchHit`: `{ found: bool, offset: Option<usize>, match_len: usize, mode: String }` (`mode`: `"hex"` | `"ascii"`).
  - `CompareResult`: `{ identical: bool, size_match: bool, size_a: usize, size_b: usize, hash_a: String, hash_b: String, diff_count: usize, first_offset: Option<usize>, sample_capped: bool, message: String }` (offset diff disimpan di `AppState` `HashSet<usize>` agar `get_hex_page` menandai `diff_mask` O(1)).
- **Daftar 24 IPC Commands**:
  - Hardware (11): `check_usb()`, `detect_chip()`, `select_chip(chip)`, `read_bios(passes)`, `write_bios()`, `verify_bios()`, `erase_bios()`, `blank_check_bios()`, `instant_flash()`, `check_wp()`, `disable_wp()`.
  - File & Buffer (6): `load_file(path)`, `backup_bios(path)`, `get_buffer_summary()`, `get_hex_page(offset, limit)`, `search_hex(query, start_offset)`, `save_diagnostic_log(path, content)`.
  - Analisis & Modifikasi (7): `compare_file(path)`, `clear_diff()`, `overwrite_dmi_value(offset, old_value, new_value)`, `inject_dmi_files(old_path, new_path)`, `clean_me_region(mode)`, `extract_me_region(path)`, `replace_me_region(donor_path)`.
- **Events (`window.emit`)**: `operation-progress { percent: f64, stage: String }` dan `operation-log { message: String }`.

## 5. Aset Data & Strategi Migrasi dari Legacy
Aplikasi bersifat stateless antar sesi (tanpa SQLite/DB lokal). Migrasi aset dari `v2.2.7-legacy`:
1. **`chips.json` (Upgrade >=170 IC)**: Migrasi 82 entri lama ke `src-tauri/resources/chips.json`, perbaiki bug `W25Q128JV-IM` (`1.8V` -> `3.3V`), lalu tambah IC SPI laptop modern yang cocok persis dengan output `flashrom v1.6.0` (`GD25LB*`, `GD25B*`, `GD25R*`, `MX25U*`, `MX77U*`, `W25Q*JW`/`NW`/`DTR`, `W25Q256JV_Q/M`, `XM25QU*`, `XM25QH*`, `PY25Q*`, `ZB25VQ*`, `BY25Q*`, `XT25F*`). Hapus salinan root; validasi skema & voltase di `hw_state_tests.rs`.
2. **`me_cleaner.py`**: Salin 1:1 ke `src-tauri/resources/me_cleaner.py`; hapus salinan root; atribusi GPLv3 (Nicola Corna) di `README.md`.
3. **Bundle Resource**: `tauri.conf.json` mendaftarkan `"resources": ["resources/chips.json", "resources/me_cleaner.py"]` sehingga resolver `resource_dir().join("resources").join("<file>")` seragam.
4. **Aset OS & SOP**: Pertahankan `src-tauri/icons/*`, `LICENSE`, `docs/SOP-MEJA-BIOS-FLASHER.md`/`.html` (perbarui ke v3.0 di Fase 4), dan udev sistem `/etc/udev/rules.d/40-ch341a.rules` (`MODE="0666", GROUP="plugdev"`).

## 6. Aturan Bisnis, Ground Truth Domain & Kriteria Penerimaan
**Aturan Inti Domain**:
- **Urutan Guard Backend Hardware & Mutasi State**:
  - `check_usb()`, `get_buffer_summary()`, `get_hex_page()`, `search_hex()`, `save_diagnostic_log()` bersifat read-only / non-blocking (aman dipanggil kapan saja).
  - Seluruh command mutasi in-memory (`select_chip`, `load_file`, `overwrite_dmi_value`, `inject_dmi_files`, `clean_me_region`, `replace_me_region`) menolak jika `busy == true` -> `ERR_HW_BUSY_0x100`; `select_chip` menolak nama kosong/awalan `-`/karakter di luar `[A-Za-z0-9._/+()-]` -> `ERR_CHIP_EMPTY_0x105` tanpa butuh `lsusb`.
  - Seluruh 9 command `flashrom` (`detect_chip`, `read_bios`, `write_bios`, `verify_bios`, `erase_bios`, `blank_check_bios`, `instant_flash`, `check_wp`, `disable_wp`) mengambil RAII `HardwareLock` (`AtomicBool::compare_exchange`, `Drop` reset `false` walau panic) dengan urutan cek baku: (1) busy lock -> `ERR_HW_BUSY_0x100`; (2) `lsusb` `1a86:5512` -> `ERR_HW_NO_USB_0x101`; (3) `selected_chip` (kecuali `detect_chip`) -> `ERR_CHIP_EMPTY_0x105`; (4) buffer terisi (khusus `write_bios`, `verify_bios`, `instant_flash`) -> `ERR_BUFFER_EMPTY_0x106`. Bila `detect_chip` gagal (`ERR_HW_NO_CHIP_0x102` / `ERR_FLASHROM_EXEC_0x104`), `selected_chip` & `chip_info` di `AppState` WAJIB di-reset ke `None`.
  - Setiap command yang membutuhkan buffer aktif (`write_bios`, `verify_bios`, `instant_flash`, `backup_bios`, `get_hex_page`, `search_hex`, `compare_file`, `overwrite_dmi_value`, `clean_me_region`, `extract_me_region`, `replace_me_region`) saat buffer kosong WAJIB mengembalikan `ERR_BUFFER_EMPTY_0x106`.
- **Aturan Tunggal Voltase & Heuristik 1.8V**: Jika chip tak ditemukan di `chips.json`, `chips.rs` mengecek regex seri 1.8V (`W25Q\d+(?:FW|JW|DW|NW)|MX25U|MX77U|GD25L[QB]|XM25QU|IS25WP|MT25QU|EN25S`) -> `voltage = "1.8V (Heuristik)"`, `voltage_source = "heuristic"`; selain itu `"Unknown"`. Hanya `chip_info.found == true && chip_info.voltage == "3.3V"` yang lolos tanpa dialog voltase; selain itu WAJIB badge peringatan di header DAN konfirmasi `ask()` sebelum operasi tegangan (Read, Write, Verify, Erase, Blank Check, Instant Mode, Check/Disable WP).
- **Safe Read Multi-Pass (`read_bios(passes)`)**: `passes` wajib `1`, `2`, atau `3` (di luar itu -> `ERR_READ_INVALID_PASS_0x111`). Pada `passes >= 2`, seluruh pass dijalankan dalam 1 `HardwareLock` atomik (progress dibagi merata `0..100%`). MD5 tiap pass wajib identik dengan pass #1; jika berbeda -> `ERR_READ_UNSTABLE_0x108` dan buffer lama TIDAK ditimpa.
- **Backup Guard Menyeluruh**: Kondisi eksak: `buffer.loaded && (!buffer.saved_backup || buffer.dirty)`. Berlaku wajib pada **Write**, **Erase**, dan **Instant Mode**: tawarkan Simpan Backup via `ask()`; jika operator menolak, minta konfirmasi kedua eksplisit.
- **State Machine Buffer**:
  - `Empty | Loaded` + `read_bios(1|2|3)` sukses -> `Loaded(saved_backup=false, dirty=false, source="chip:<name>")`
  - `Empty | Loaded` + `load_file(path)` -> `Loaded(saved_backup=true, dirty=false, source=<basename>)`
  - `Empty | Loaded` + `inject_dmi_files(old, new)` -> `Loaded(saved_backup=false, dirty=true, source="merged_ready_to_flash.bin")`
  - `Loaded` + (`overwrite_dmi_value` | `clean_me_region` | `replace_me_region`) -> `Loaded(dirty=true)`
  - `Loaded` + `backup_bios(path)` -> `Loaded(saved_backup=true, dirty=false, source=<basename>)`
  - `Loaded` + `erase_bios` -> buffer RAM tetap dipertahankan (`Loaded`) untuk re-write.
  - **Sinkronisasi Atomik Buffer**: Setiap pergantian atau mutasi buffer (`read_bios`, `load_file`, `inject_dmi_files`, `overwrite_dmi_value`, `clean_me_region`, `replace_me_region`) WAJIB mengosongkan `diff_offsets` (`diff_count = 0`) dan menghitung ulang `md5`, `non_ff_bytes`, `first_data_offset`, `dmi`, dan `me`.
- **Integritas Biner DMI & Intel ME**:
  - DMI: `ascii_map_1to1` wajib; offset sah hanya jika unik 1x dan `offset != 0`; `overwrite_dmi_value` cek byte lama + `new.len() <= old.len()` + pad `0x00`; `inject_dmi_files` salin 64 KB hanya via anchor tervalidasi (`MSDM` len `0x55..=0x1000`, `_SM_` len `>=0x18`, `_DMI_` table_len `0x20..=0x8000`) atau fallback key MSDM 29-byte.
  - ME: `analyze_me_region` cari `FLVALSIG` (`0x0FF0A55A`) di offset `0x10` (fallback `0x00`), baca `FRBA` dari `FLMAP0` (`ifd_pos + 4`: `((flmap0 >> 16) & 0xFF) * 0x10`), lalu baca `FREG2` di `frba + 8` (fallback `0x48` bila di luar batas): `base = (freg2 & 0x7FFF)*0x1000`, `limit = ((freg2 >> 16) & 0x7FFF)*0x1000 + 0xFFF` (sah hanya jika `base < limit && limit < data.len()`) dan status dari `$FPT+0x14`. `clean_me_region` hanya menerima `"python_strip"` (`me_cleaner.py <in> -O <out>`) atau `"python_soft"` (`me_cleaner.py -S <in> -O <out>`). `extract_me_region` / `replace_me_region` wajib IFD + `FREG2` valid (`ERR_ME_NO_IFD_0x308`); donor `replace_me_region` wajib `1..=freg2_size` byte, TIDAK mengandung `FLVALSIG` `0x0FF0A55A` di `0x00`/`0x10` (anti salah pilih full BIOS dump), dan memuat `$FPT` di offset `0x00` atau `0x10` (`ERR_ME_DONOR_INVALID_0x309`), sisa slot `FREG2` di-pad `0xFF`, byte luar `FREG2` 100% utuh.

**Kriteria Penerimaan Bernomor (Wajib Teruji Otomatis / Runtime)**:
1. `detect_chip` mendeteksi format `Found|Detected|Identified` + multi-match dan memilih `chips[0]`; kosong -> `ERR_HW_NO_CHIP_0x102`. `select_chip` validasi nama & update `AppState`.
2. `chips.rs` memuat `>=170` entri valid (`W25Q128JV-IM` = `"3.3V"`), dan fallback heuristik menandai chip tak dikenal berpola 1.8V (mis. `GD25LB256X`, `XM25QU128Z`) sebagai `"1.8V (Heuristik)"`.
3. Urutan guard backend menolak tepat: sibuk -> `ERR_HW_BUSY_0x100`, tanpa USB -> `ERR_HW_NO_USB_0x101`, tanpa chip -> `ERR_CHIP_EMPTY_0x105`, tanpa buffer -> `ERR_BUFFER_EMPTY_0x106`.
4. `read_bios(passes)` menolak `passes` di luar `1..=3` (`ERR_READ_INVALID_PASS_0x111`); jika MD5 pass `2`/`3` berbeda -> `ERR_READ_UNSTABLE_0x108` tanpa menimpa buffer lama.
5. `flashrom` gagal spawn atau exit non-zero -> `ERR_FLASHROM_EXEC_0x104` dengan stdout+stderr lengkap di `context`.
6. `verify_bios` lulus hanya jika output mengandung verifikasi sukses eksplisit; mismatch -> `ERR_VERIFY_MISMATCH_0x103`.
7. `blank_check_bios` lulus hanya jika 100% byte == `0xFF`; non-`0xFF` -> `ERR_BLANK_NOT_EMPTY_0x107` memuat offset hex pertama dan nilai byte.
8. `check_wp` & `disable_wp` memetakan `flashrom --wp-status`/`--wp-disable`; kegagalan -> `ERR_WP_OPERATION_0x110`.
9. `instant_flash` menjalankan `Erase (0-33%) -> Write (33-66%) -> Verify (66-100%)` dalam 1 `HardwareLock` atomik (helper internal tanpa double-lock); gagal verify -> `ERR_INSTANT_VERIFY_0x109`.
10. `TempFile` untuk Read/Write/Verify/BlankCheck/ME lahir mode `0600` dan pasti terhapus via `Drop` pada jalur sukses, error, maupun panic.
11. `extract_dmi_and_key` membaca MSDM key biner tanpa skew offset dan mengembalikan offset `0` untuk field ambigu (`>1` kemunculan).
12. `overwrite_dmi_value` menolak offset stale/luar batas (`ERR_DMI_OFFSET_INVALID_0x203`), menolak `new.len() > old.len()` (`ERR_DMI_OVERFLOW_0x204`), menjaga byte tetangga ACPI utuh, dan set `dirty = true`.
13. `inject_dmi_files` menolak file 0 byte / >64 MiB (`ERR_DMI_EMPTY_0x201` / `ERR_IO_FILE_0x401`), menolak signature sampah (`ERR_DMI_ANCHOR_NOT_FOUND_0x202`), dan set `saved_backup = false, dirty = true`.
14. `clean_me_region` mendukung `"python_strip"` dan `"python_soft"` (`-S`), menolak mode lain (`ERR_ME_MODE_UNSUPPORTED_0x307`), menangani `ERR_ME_TEMP_IO_0x303` / `ERR_ME_SPAWN_FAIL_0x306` / `ERR_ME_PYTHON_FAIL_0x305` / `ERR_ME_READ_OUT_0x304`, set `dirty = true`, dan perbarui `MeInfo`.
15. `extract_me_region` & `replace_me_region` menolak dump tanpa IFD/`FREG2` (`ERR_ME_NO_IFD_0x308`); `replace_me_region` menolak donor tanpa `$FPT` di `0x00`/`0x10` atau ukuran `> freg2_size` (`ERR_ME_DONOR_INVALID_0x309`), mengisi sisa slot dengan `0xFF`, menjaga byte luar `FREG2` utuh, dan set `dirty = true`.
16. `compare_file` menolak file 0 byte (`ERR_DIFF_EMPTY_0x402`) / >64 MiB (`ERR_IO_FILE_0x401`), pakai fast-path MD5, laporkan size mismatch, dan simpan maks 1.000 offset diff di `AppState`.
17. `get_hex_page` & `search_hex` melayani dump <=64 MiB tanpa kirim array penuh ke JS, mendukung search lanjut dari `start_offset`; offset/query invalid -> `ERR_HEX_RANGE_0x403`.
18. `load_file` / `backup_bios` / `save_diagnostic_log` menolak path kosong, isi 0 byte, ukuran melebihi batas (`>64 MiB` untuk dump, `>2 MiB` untuk log), atau gagal I/O -> `ERR_IO_FILE_0x401`; sukses `backup_bios` mereset `saved_backup = true, dirty = false`.
19. Pre-flight UI memblokir aksi jika konfirmasi voltase (`voltage != "3.3V"`), size mismatch (judul `"Ukuran Tidak Cocok"`), Backup Guard (termasuk `Write`), atau double-confirm `Erase` ditolak operator; 22 command gagal mengembalikan `DiagnosticError` dengan `file`/`line` Rust aktual.
20. `./scripts/check.sh` lulus exit code `0` dengan 0 `node_modules`, semua file tulis-tangan `<300` baris, 0 warning clippy, dan 0 temuan OPSEC.

## 7. Standar UI/UX & Ergonomi Meja Servis
- **Tema Terkunci (Dark Modern Tech - 100% Borderless Solid Matte OLED)**:
  - Canvas `#000000`, panel/kartu `#15171E` (rasio luminansi `>=1.14:1`), input/elevasi `#1D2027`, hover `#262A34`, teks primer `#F5F5F7`, sekunder `#A1A1A6` (WCAG `>=4.5:1`), primer `#2F81F7`, sukses `#2EA043`, peringatan 1.8V `#D29922`, bahaya/BSOD `#DA3633`.
  - **Nol** `border`, `stroke`, `outline`, `box-shadow`, `backdrop-filter`, efek jelly `rgba()`, gradien, `animate-pulse`/`animate-bounce`, kotak ikon warna-warni, dan **nol emoji** di seluruh UI maupun judul window (`"BIOS Flasher Professional v3.0 - Megapass Sidoarjo"`).
  - **Radius Konsentris**: Panel luar `16px`, tombol/input dalam (`p-2` / `8px`) memakai `8px` (`R_dalam = R_luar - padding`).
- **Tipografi, Ikon, Audio & Kontrol**:
  - Lantai teks `12px`, isi `14px`, maks 3 level hierarki/layar; `font-mono` eksklusif untuk Hex Viewer, offset, MD5, chip ID, rentang `FREG2`, dan status log.
  - Ikon kontrol inline SVG solid 24x24 (`fill="currentColor"`, monokrom netral); target sentuh/klik `>=44x44px`; nol `transition-all`; `<progress>` native; `<dialog>` native.
  - Audio Web Audio API (fail-silent): chime sukses `587.33 Hz` sine, alert gagal `180 Hz` triangle.
  - **Zero-Friction vs Sekring Fisik**: Nol `window.confirm()`. Aksi aman (`Detect Chip` 1-klik, `Load File`, `Backup`, `Copy DMI`, `Search/Next` `Ctrl+F`, `Compare`, `Jump First Data/Diff`, `Check WP`, `Extract ME`) langsung eksekusi. Aksi tegangan/destruktif (voltase `!= 3.3V`, size mismatch, Backup Guard, `Write`, `Erase` 2x, `Instant Mode`, `Disable WP`) wajib lewat `window.__TAURI__.dialog.ask()`.

## 8. Keamanan & Kontrol Akses
- **Model Akses (Desktop Lokal Offline - R12)**: Tanpa login web/port jaringan; akses USB diatur OS via `/etc/udev/rules.d/40-ch341a.rules` (group `plugdev`, non-root `flashrom`).
- **Tauri Security Sandbox**:
  - `tauri.conf.json`: `withGlobalTauri: true`, `frontendDist: "../frontend"`, `beforeDevCommand` & `beforeBuildCommand` memakai object form `{ "script": "./scripts/build-css.sh", "cwd": ".." }` (CWD selalu root proyek relatif terhadap `src-tauri/`), CSP ketat: `"default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'"`.
  - `capabilities/default.json`: HANYA `core:default`, `core:event:default`, `dialog:default`, `dialog:allow-open`, `dialog:allow-save`, `dialog:allow-ask`, `dialog:allow-message`. Plugin `fs` dan `opener` dihapus total.
- **Proteksi Data & Subprocess**: `TempFile` mode `0600` RAII; `MAX_BIOS_BYTES = 64 MiB` dicek via `fs::metadata` sebelum baca; argumen `flashrom`/`python3` lewat array `Command::args`; resource di-resolve lewat `resource_dir().join("resources")` dengan fallback `CARGO_MANIFEST_DIR/resources` hanya di `cfg!(debug_assertions)`.

## 9. Rencana Implementasi Bertahap & Phase Exit Gate
*Hukum Gate*: DILARANG lanjut ke Fase `N+1` sebelum seluruh tes, lint, dan `./scripts/check.sh` Fase `N` keluar dengan exit code `0`.

**Spesifikasi Eksak `./scripts/check.sh` (Tanpa Dependensi Wajib Node.js)**:
1. Tolak jika `node_modules/` atau `package.json` ada di repo.
2. Jalankan `./scripts/build-css.sh` (deteksi `tailwindcss` dari `PATH` / `$HOME/.local/bin`) dan pastikan `frontend/css/app.css` non-empty.
3. Validasi JSON (`chips.json`, `tauri.conf.json`, `capabilities/default.json`) via `python3 -m json.tool` & cek sintaks `me_cleaner.py` via `python3 -m py_compile`.
4. Cek batas `<300` baris pada seluruh file tulis-tangan (`src-tauri/src/**/*.rs`, `frontend/index.html`, `frontend/css/input.css`, `frontend/js/*.js`, `scripts/*.sh`) dan `<=350` baris untuk `blueprint.md`.
5. Cek pola terlarang di `frontend/` (nol `window.confirm`, `animate-pulse`, `animate-bounce`, `backdrop-blur`, `box-shadow`, `transition-all`).
6. Jalankan `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` dan `cargo test --manifest-path src-tauri/Cargo.toml`.
7. Jalankan audit OPSEC (nol path home absolut, IP privat/Tailscale, atau token).

- **Fase 1 - Fondasi Clean-Room, Arsip Legacy & Gate Otomatis**:
  - Tag git `v2.2.7-legacy` di `main` (produksi `.deb` tetap online), buat branch `overhaul/v3-clean-room`.
  - Buang ampas Node/React/Vite/daisyUI/duplikat root di branch baru; bangun `src-tauri/` + `frontend/` + migrasi & perluas `src-tauri/resources/chips.json` (`>=170` IC, fix `W25Q128JV-IM`) + `src-tauri/resources/me_cleaner.py`, `tauri.conf.json`, `capabilities/default.json`, `scripts/build-css.sh`, `scripts/check.sh`.
  - **Exit Gate 1**: `./scripts/check.sh` exit `0`, 0 `node_modules`, paket produksi v2.2.7 di sistem tidak tersentuh.
- **Fase 2 - Keamanan, `AppState` & Kontrak Inti Backend**:
  - Tulis unit test (`src-tauri/src/tests/*.rs`) sesuai kriteria 1-18 Bab 6 dulu (red -> green), termasuk 22 tes regresi legacy + tes heuristik 1.8V, Safe Read MD5 mismatch, ME Extract/Replace Donor, serta parser murni `flashrom.rs` tanpa butuh hardware fisik.
  - Implementasi penuh `error.rs`, `tempfile.rs`, `state.rs`, `chips.rs`, `hex.rs`, `diff.rs`, `dmi.rs`, `me.rs`, `flashrom.rs`, dan 24 command di `lib.rs`.
  - **Exit Gate 2**: `cargo test` hijau 100%, `cargo clippy --all-targets -- -D warnings` bersih, `./scripts/check.sh` exit `0`.
- **Fase 3 - Antarmuka Borderless Matte & Fitur Utama**:
  - Bangun `frontend/index.html`, `frontend/css/input.css`, dan 10 modul Vanilla ESM (`store.js` `setState(patch)`, `tauri-api.js`, `icons.js`, `audio.js`, `preflight.js`, `hex-view.js`, `dmi-panel.js`, `me-panel.js`, `modals.js`, `app.js`), tiap file `<300` baris.
  - Implementasi 2-pane matte OLED, Live USB indicator, Detect 1-klik + multi-chip `<select>`, kontrol Read `1x | 2x | 3x`, Hex Viewer 4 KB + Search/Next `Ctrl+F` + Diff `*XX*`, Smart DMI Card + inline edit + copy, Panel ME (info IFD/FREG2 + platform), Pre-flight + Backup Guard (termasuk `Write`), `<dialog>` BSOD/About/Catatan Rilis.
  - **Exit Gate 3**: `./scripts/check.sh` exit `0`, smoke test render UI + mock `window.__TAURI__` nol error console & nol pelanggaran CSP.
- **Fase 4 - Fitur Lanjutan, Integrasi Hardware & SOP**:
  - Lengkapi alur end-to-end DMI Injector modal, Intel ME Clean (`Strip` vs `Soft Disable -S`) + Extract ME + Replace Donor ME (`FREG2`), `instant_flash` 3-tahap, kontrol Write-Protect (`check_wp`/`disable_wp`), export BSOD `.log`, serta sinkronisasi `README.md`, `CHANGELOG.md`, `docs/SOP-MEJA-BIOS-FLASHER.md`/`.html` ke v3.0.0.
  - **Exit Gate 4**: Seluruh 20 kriteria Bab 6 terverifikasi via `cargo test` + simulasi UI lengkap; `./scripts/check.sh` exit `0`.
- **Fase 5 - Audit Keamanan, Break-It Pass, Verifikasi Visual `/tmp/` & Cutover**:
  - Jalankan Break-It Pass (`breakit_tests.rs`): file 0 byte, >64 MiB, korup/acak, offset overflow/stale, byte non-UTF8, nama chip/path berbahaya, `passes=0`/`99`, donor ME palsu/kebesaran, race paralel saat `busy == true`, mode ME ilegal, dan simulasi `flashrom`/`python3` hilang.
  - Audit visual screenshot UI (normal, warning 1.8V/heuristik, modal BSOD, Hex Diff, Panel ME) di `/tmp/`, periksa kontras/borderless/overflow, lalu hapus seluruh file `/tmp/` segera setelah verifikasi.
  - Build `cargo tauri build` (`.deb` + `.AppImage`), ukur cold start & RAM (`ps -o rss` target `<40 MB` idle), jalankan `sanitize.py --staged`.
  - **Cutover & Rollback**: Merge `overhaul/v3-clean-room` -> `main`, tag `v3.0.0`, instal `.deb` v3.0.0 (`sudo dpkg -i`). Rollback instan via checkout tag `v2.2.7-legacy` atau reinstall `.deb` v2.2.7 bila terjadi regresi lapangan.
