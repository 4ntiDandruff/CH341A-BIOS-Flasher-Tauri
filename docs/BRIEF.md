# BRIEF: BIOS Flasher Professional v3.0

Dokumen ringkas kondisi aktual proyek pasca-stabilisasi di produksi (`v3.0.0`). Menggantikan dokumen perencanaan awal (`blueprint.md`).

## Masalah Nyata & Pengguna
- **Pengguna**: Teknisi perangkat keras laptop dan ponsel di meja servis Megapass Intra Solusindo, Sidoarjo, yang melakukan dump, backup, perbaikan DMI/Intel ME, dan pemrograman ulang IC EEPROM/BIOS SPI di Linux.
- **Masalah fisik yang diselesaikan**:
  - Risiko membakar IC SPI 1.8V akibat tidak ada peringatan voltase yang tegas sebelum akses hardware.
  - Risiko dump korup karena klip SOIC-8 longgar (tanpa verifikasi baca ulang MD5) dan risiko menimpa chip sebelum backup asli tersimpan ke disk.
  - Keterbatasan versi usang (`v2.2.7-legacy`): ketergantungan Node.js/React/DaisyUI (`node_modules` 119 MB), berkas monolit (`App.jsx` 1.787 baris dan `lib.rs` 1.470 baris), transfer buffer mentah puluhan MB lewat JSON IPC, database 82 chip dengan kesalahan label voltase `W25Q128JV-IM`, serta belum adanya kontrol Write-Protect dan jalur Intel CSME Gen 9-14+.

## Lingkup Aktual (In Scope)
- **Hardware CH341A (`1a86:5512`) via `flashrom`**: polling USB live 3 detik (`lsusb`), deteksi chip 1-klik + pemilihan multi-kandidat, database 374 IC SPI (`src-tauri/resources/chips.json`) dengan heuristik 1.8V deterministik.
- **Operasi SPI Aman**: Read 1x dan Safe Read multi-pass (`2x`/`3x` verifikasi MD5 identik), Write, Verify, Erase, Blank Check, Instant Mode atomik (`Erase -> Write -> Verify`), serta Cek dan Buka Write-Protect (`--wp-status`, `--wp-disable`).
- **Manajemen Buffer & Hex**: buffer RAM terpusat di Rust `AppState` (`<= 64 MiB`), Virtual Hex Viewer 4 KB (`get_hex_page`), pencarian berlanjut Hex/ASCII (`Ctrl+F` / `Enter`), Compare byte-per-byte (`*XX*`) dengan MD5 fast-path.
- **DMI & Lisensi OEM**: ekstraksi Windows Key (MSDM biner), Serial Number, Board ID, dan Dell Service Tag; inline editor anti-overflow (khusus offset unik 1x + null-padding); DMI Injector 3-anchor (`MSDM`, `_SM_`, `_DMI_`).
- **Intel ME / CSME**: parser Intel Flash Descriptor (`IFD` / `FREG2` / `$FPT`) dengan proteksi `base >= 0x1000`, pembersihan via `me_cleaner.py` (Strip & Soft-Disable `-S`) untuk Gen 2-8, serta Extract dan Replace Donor ME Region untuk CSME Gen 9-14+.
- **Keselamatan & Diagnostik**: Pre-Flight Gate (voltase non-3.3V, cek ukuran dump vs kapasitas IC, Backup Guard pada Write/Erase/Instant), audio status fail-silent, dan modal BSOD diagnostik berkode error eksak dengan ekspor `.log`.

## Bukan Lingkup (Out of Scope)
- Tidak menyediakan server web/HTTP publik, autentikasi pengguna, atau database SQL.
- Tidak mendukung programmer selain `ch341a_spi`.
- Tidak menyediakan unlock password BIOS per-vendor, UEFI/FIT unpacker penuh, atau unduh/update firmware BIOS otomatis dari internet.
- Tidak memakai Node.js, npm, React, Vite, atau DaisyUI pada tahap pengembangan maupun build rilis.

## Batasan Keras
- **Zero-Node Delivery & Distribusi**: CSS dikompilasi oleh `tailwindcss` v4 Standalone CLI (`--minify`) dan aplikasi dipaketkan lewat `cargo-tauri` menjadi `.deb` (`3,8 MB`) dan `.AppImage` (`80 MB`), terbit di GitHub Release `v3.0.0` beserta `SHA256SUMS.txt`.
- **Plafon Ukuran & Memori**: batas berkas BIOS `<= 64 MiB`, log ekspor `<= 4 MiB`, IPC hex dibatasi halaman 4 KB, dan setiap berkas kode tulis-tangan dijaga `< 300` baris (dicek otomatis di `./scripts/check.sh`).
- **Keamanan File & UI**: temp file hardware/ME wajib dibuat eksklusif mode `0600` (RAII `TempFile`), menolak file spesial/direktori; UI 100% Borderless Solid Matte OLED, CSP ketat, tanpa `window.confirm()`, tanpa emoji.

## Asumsi Belum Terverifikasi
- Uji lapangan langsung pada seluruh variasi chip 1.8V non-Winbond dan laptop Intel CSME Gen 13-14+ bergantung pada unit servis fisik yang masuk ke meja kerja; logika parser dan batas IFD telah diverifikasi lewat 37 unit/adversarial tests.
- Distribusi rilis saat ini diverifikasi di Linux Debian/Ubuntu x86_64 (`.deb`); paket `.AppImage` telah dibangun dan diunggah ke GitHub Release `v3.0.0`, namun belum diuji di distro non-Debian (Fedora/Arch).

## Kriteria Hijau Manual Operator
1. Jalankan `./scripts/check.sh` dari root repo dan pastikan keluaran akhir `[+] ALL CHECKS PASSED` (`exit 0`).
2. Colok CH341A (`1a86:5512`) tanpa `sudo`, buka aplikasi `bios-flasher`, pastikan indikator header berubah hijau `CH341A Terhubung`.
3. Uji `Detect Chip` pada 1 IC 3.3V dan 1 IC 1.8V (pakai adapter 1.8V): pastikan chip 1.8V memunculkan peringatan voltase sebelum operasi hardware berjalan.
4. Uji `Safe Read (2x MD5)` -> `Backup` -> `Load File` -> `Compare` (hasil 100% identik) -> cek tab `Smart DMI` dan `Intel ME`.
5. Uji `Cek WP` pada IC fisik dan pastikan status `disabled`/`enabled` selaras dengan output `flashrom --wp-status`.
