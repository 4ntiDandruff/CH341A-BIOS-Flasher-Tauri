# BIOS Flasher Professional v3.0

Aplikasi desktop native Linux untuk membaca, memverifikasi, membandingkan, memodifikasi, dan memprogram chip BIOS/EEPROM SPI memakai programmer CH341A USB SPI (`1a86:5512`) dan `flashrom` di meja servis Megapass Intra Solusindo, Sidoarjo.

Versi 3.0 dibangun ulang dari nol tanpa Node.js atau `node_modules` untuk memangkas ukuran dependensi, menjaga RAM idle tetap ringan, dan memusatkan buffer firmware di memori Rust.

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

## Fitur Inti v3.0

- **Deteksi USB & Chip 1-Klik**: Polling live `lsusb` (`1a86:5512`), parser `flashrom` multi-match, database 374 IC SPI sinkron `flashrom v1.6.0`, perbaikan label `W25Q128JV-IM` (`3.3V`), serta heuristik otomatis seri `1.8V`.
- **Safe Read Multi-Pass (`1x | 2x | 3x`)**: Pembacaan chip berulang dalam satu `HardwareLock` atomik dengan verifikasi MD5 identik agar pembacaan klip goyang langsung ditolak sebelum menimpa buffer.
- **Write-Protect Control**: Pemeriksaan (`--wp-status`) dan pembukaan (`--wp-disable`) register status SPI untuk chip laptop OEM yang terkunci tulis.
- **Instant Mode Atomik**: Pipeline `Erase -> Write -> Verify` dalam satu kunci hardware dengan progress real-time dual-stream `stdout` + `stderr`.
- **Virtual Hex Viewer 4 KB & Diff**: Paging 4 KB dari Rust (tanpa kirim array penuh ke JS), pencarian Hex/ASCII berlanjut (`Ctrl+F`), lompat ke data non-FF pertama, serta pembanding biner byte-per-byte (`*XX*`).
- **Smart DMI & Injector**: Ekstraksi Windows OEM Key (MSDM biner anti-skew), Serial Number, Board ID, Dell Service Tag, editor inline anti-overflow (hanya aktif jika offset unik 1x), dan 3-anchor DMI Injector.
- **Intel ME / CSME Workbench**: Parser IFD dinamis (`FLVALSIG`, `FRBA`, `FREG2`, `$FPT`), pembersihan via `me_cleaner.py` mode Strip dan Soft-Disable (`-S`), serta Extract dan Replace Donor ME Region untuk CSME modern.
- **Pre-Flight Gate & Backup Guard**: Konfirmasi voltase non-3.3V, cek ukuran dump vs kapasitas chip, Backup Guard menyeluruh (Write, Erase, Instant Mode), dan modal diagnostik BSOD dengan ekspor `.log`.

## Tech Stack

- **Backend & Packaging**: Rust (Edition 2021), Tauri v2 (`tauri`, `tauri-plugin-dialog`), `serde`, `serde_json`, `md-5`, `regex`. Build via `cargo-tauri` ke `.deb` dan `.AppImage`.
- **Frontend**: Semantic HTML5, `<dialog>`, `<progress>`, Vanilla ES Modules (`withGlobalTauri: true`), Tailwind CSS v4 Standalone CLI (`--minify`), inline SVG solid 24x24, tema gelap 100% Borderless Solid Matte OLED.
- **Dependensi OS Linux**: `flashrom` (`>= 1.6.0`), `lsusb`, `python3` (untuk `me_cleaner.py`), WebKit2GTK 4.1, dan aturan udev `/etc/udev/rules.d/40-ch341a.rules`.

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
    └── src/ (10 modul Rust + tests/)
```

## Setup Akses USB Non-Root (Linux)

```bash
echo 'SUBSYSTEM=="usb", ATTR{idVendor}=="1a86", ATTR{idProduct}=="5512", MODE="0666", GROUP="plugdev"' \
  | sudo tee /etc/udev/rules.d/40-ch341a.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

## Verifikasi & Build (Zero Node.js)

```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

# Jalankan gate otomatis (Tailwind CLI, JSON/Python check, batas baris, Clippy, Cargo Test, OPSEC)
./scripts/check.sh

# Build paket produksi (.deb dan .AppImage)
cargo tauri build
```

Dokumentasi kerja & operasional:
- Ringkasan proyek: [docs/BRIEF.md](docs/BRIEF.md)
- Runbook operasional & insiden: [docs/RUNBOOK.md](docs/RUNBOOK.md)
- Keputusan arsitektur (ADR): [docs/adr/](docs/adr/)
- Panduan cetak meja servis: [SOP Meja BIOS Flasher](docs/SOP-MEJA-BIOS-FLASHER.md)

## Lisensi & Atribusi

- Kode aplikasi ini dilisensikan di bawah **MIT License** (c) Hizam Nahari / Megapass Intra Solusindo. Lihat [LICENSE](LICENSE).
- **Atribusi Pihak Ketiga**:
  - `src-tauri/resources/me_cleaner.py`: proyek upstream **me_cleaner** oleh Nicola Corna (GPL-3.0).
  - **flashrom**: utilitas pemrograman flash open-source (GPL-2.0), dipanggil sebagai proses eksternal OS.
- **Klausul Nominative Fair Use**: Nama merek perangkat dan chip (Intel, Winbond, GigaDevice, Macronix, Dell, HP, Lenovo, ASUS, Windows, dll.) disebutkan murni untuk identifikasi kompatibilitas perangkat keras tanpa afiliasi atau dukungan resmi dari pemegang merek terkait.
