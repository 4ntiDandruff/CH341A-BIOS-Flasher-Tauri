# BIOS Flasher Professional v3.0

Aplikasi desktop native Linux untuk membaca, memverifikasi, membandingkan, dan memprogram IC BIOS/EEPROM SPI memakai CH341A (`1a86:5512`) dan `flashrom` di meja servis Megapass Intra Solusindo, Sidoarjo.

Versi 3.0 dibangun ulang tanpa Node.js (`0 B node_modules`), memusatkan buffer firmware (`<= 64 MiB`) di Rust, dan menghasilkan paket `.deb` berukuran `2,5 MB` dengan 374 database chip serta 37 tes otomatis.

## Topologi Sistem

```text
[ WebKit2GTK Frontend: HTML5 + Vanilla ESM + Tailwind v4 CSS ]
       | window.__TAURI__.core.invoke / event.listen / dialog
       v
[ Tauri v2 IPC Gateway (Strict CSP + Minimal Capabilities) ]
       |
       +--> [ Managed AppState (Mutex<BufferState> + AtomicBool busy) ]
       |      - Buffer RAM (<= 64 MiB), MD5, saved_backup, dirty, ChipInfo
       |      - Virtual Hex Page (4 KB), Cache DMI/ME, Diff HashSet
       |
       +--> [ Worker Thread + RAII HardwareLock + TempFile 0600 ]
              +--> flashrom (-p ch341a_spi) -> dual-stream + Safe Read + WP
              +--> lsusb (1a86:5512)        -> live USB poll (3 detik)
              +--> python3 me_cleaner.py    -> ME Strip / Soft-Disable (-S)
```

## Fitur Inti

- **Deteksi USB & 374 Chip SPI**: polling `lsusb` (`1a86:5512`), parser `flashrom v1.6.0` multi-chip, koreksi `W25Q128JV-IM` (`3.3V`), dan heuristik 1.8V deterministik.
- **Safe Read (`1x | 2x | 3x`) & Write-Protect**: verifikasi MD5 identik antar-pass untuk mencegah dump klip goyang, plus `Cek WP` (`--wp-status`) dan `Buka WP` (`--wp-disable`).
- **Instant Mode Atomik**: jalankan `Erase -> Write -> Verify` dalam satu kunci hardware dengan progress real-time.
- **Virtual Hex Viewer 4 KB & Diff**: paging 4 KB dari Rust, pencarian berlanjut Hex/ASCII (`Ctrl+F`), lompat ke data non-FF pertama, dan diff byte-per-byte (`*XX*`).
- **Smart DMI & Injector**: ekstrak Windows OEM Key (MSDM), Serial Number, Board ID, dan Dell Service Tag; edit inline anti-overflow; DMI Injector 3-anchor (`MSDM`, `_SM_`, `_DMI_`).
- **Intel ME / CSME Workbench**: `me_cleaner.py` (Strip & Soft-Disable `-S`) untuk Gen 2-8, serta parser IFD (`FREG2`/`$FPT`) + Extract/Replace Donor ME untuk CSME Gen 9-14+ dengan proteksi IFD (`base >= 0x1000`).
- **Pre-Flight Gate & Diagnostik**: konfirmasi voltase non-3.3V, cek ukuran dump vs IC, Backup Guard menyeluruh, dan modal BSOD dengan ekspor `.log`.

## Tech Stack

- **Backend**: Rust (Edition 2021), Tauri v2 (`tauri`, `tauri-plugin-dialog`), `serde`, `serde_json`, `md-5`, `regex`.
- **Frontend**: HTML5 native (`<dialog>`, `<progress>`), Vanilla ES Modules (`withGlobalTauri: true`), Tailwind CSS v4 Standalone CLI (`--minify`), inline SVG solid 24x24, tema gelap Borderless Solid Matte OLED.
- **Dependensi OS**: `flashrom` (`>= 1.6.0`), `lsusb`, `python3`, WebKit2GTK 4.1, dan aturan udev `/etc/udev/rules.d/40-ch341a.rules`.

## Struktur Proyek

```text
CH341A-programer/
├── LICENSE / README.md / CHANGELOG.md
├── docs/
│   ├── BRIEF.md
│   ├── RUNBOOK.md
│   ├── adr/ (0001..0005)
│   ├── SOP-MEJA-BIOS-FLASHER.md
│   └── SOP-MEJA-BIOS-FLASHER.html
├── scripts/
│   ├── build-css.sh
│   └── check.sh
├── frontend/
│   ├── index.html
│   ├── css/ (input.css, app.css)
│   └── js/  (10 modul Vanilla ESM)
└── src-tauri/
    ├── Cargo.toml / Cargo.lock / tauri.conf.json
    ├── capabilities/default.json
    ├── resources/ (chips.json, me_cleaner.py)
    └── src/ (11 berkas Rust + tests/)
```

## Instalasi & Smoke Test

Unduh paket `.deb` atau `.AppImage` siap pakai beserta `SHA256SUMS.txt` dari [GitHub Release v3.0.1](https://github.com/4ntiDandruff/CH341A-BIOS-Flasher-Tauri/releases/tag/v3.0.1):

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
sudo dpkg -i BIOS-Flasher-Professional_3.0.1_amd64.deb
```

Untuk build lokal dan verifikasi penuh dari source (tanpa Node.js):

```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
./scripts/check.sh
cargo tauri build
```

## Dokumentasi Kerja

- Ringkasan & kriteria hijau: [docs/BRIEF.md](docs/BRIEF.md)
- SOP operasional, udev, rollback & insiden: [docs/RUNBOOK.md](docs/RUNBOOK.md)
- Keputusan arsitektur (ADR 0001-0005): [docs/adr/](docs/adr/)
- Panduan cetak meja servis A4: [SOP Meja BIOS Flasher](docs/SOP-MEJA-BIOS-FLASHER.md)

## Lisensi & Atribusi

- Dilindungi **MIT License** (c) Hizam Nahari / Megapass Intra Solusindo. Lihat [LICENSE](LICENSE).
- **Atribusi Pihak Ketiga**:
  - `src-tauri/resources/me_cleaner.py`: proyek upstream **me_cleaner** oleh Nicola Corna (GPL-3.0).
  - **flashrom**: utilitas pemrograman flash open-source (GPL-2.0), dipanggil sebagai proses eksternal OS.
- **Klausul Nominative Fair Use**: Nama merek perangkat dan chip (Intel, Winbond, GigaDevice, Macronix, Dell, HP, Lenovo, ASUS, Windows, dll.) disebutkan murni untuk identifikasi kompatibilitas perangkat keras tanpa afiliasi atau dukungan resmi dari pemegang merek terkait.
