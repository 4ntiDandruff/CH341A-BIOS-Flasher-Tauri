# ADR 0003 - Kunci Keamanan Hardware dengan RAII TempFile 0600, Safe Read MD5, dan Pre-Flight Gate

- **Status**: Accepted
- **Tanggal**: 2026-12-19
- **Bukti**: `src-tauri/src/tempfile.rs`, `src-tauri/src/chips.rs`, `src-tauri/src/flashrom.rs`, `frontend/js/preflight.js`, commit `82ff588`, `ab99e49`, `34123a3`

## Konteks
Operasi pemrograman SPI fisik berisiko fatal jika salah voltase (chip 1.8V diberi 3.3V), klip SOIC-8 longgar saat pembacaan, dump ditimpa tanpa backup, atau file sementara dump pelanggan (memuat Windows Key dan serial) tertinggal di `/tmp` dengan izin world-readable `0644`.

## Keputusan
Setiap akses hardware dan file sementara diikat 4 lapis pengaman wajib:
1. `TempFile` RAII eksklusif (`create_new(true)`, mode `0o600`, retry nanodetik, hapus otomatis lewat `Drop` bahkan saat panic).
2. Database 374 chip (`src-tauri/resources/chips.json`) dengan lookup prefix deterministik yang menolak pemetaan heuristik 1.8V ke entri 3.3V.
3. Safe Read multi-pass (`2x`/`3x` verifikasi MD5 identik), kontrol Write-Protect (`--wp-status`/`--wp-disable` selaras `flashrom v1.6.0`), dan Instant Mode atomik dalam satu `HardwareLock`.
4. Pre-Flight Gate native `dialog.ask()` untuk voltase non-3.3V, selisih ukuran dump vs IC, dan Backup Guard menyeluruh sebelum `Write`, `Erase`, dan `Instant Mode`.

## Alternatif yang Ditolak
- **Mengandalkan `window.confirm()` browser**: ditolak karena perilaku WebKit2GTK tidak konsisten antar OS dan mudah terlewati; telah dihapus sejak `v2.2.7` (`d765760`).
- **Pembacaan 1x saja dengan SOP manual di luar aplikasi**: ditolak karena klip SOIC-8 longgar sering menghasilkan dump korup diam-diam tanpa terdeteksi teknisi.

## Konsekuensi
- Aksi destruktif selalu melalui gerbang keselamatan eksplisit tanpa dialog palsu saat chip/buffer masih kosong (backend langsung mengembalikan kode diagnostik eksak `ERR_CHIP_EMPTY_0x105` / `ERR_BUFFER_EMPTY_0x106`).
- Penambahan chip baru di masa depan wajib menjaga akurasi kolom `voltage` di `chips.json` agar tidak menyesatkan peringatan 1.8V.

## Syarat Tinjau Ulang
Tinjau ulang jika `flashrom` mengubah format output `--wp-status` atau deteksi chip di rilis mayor mendatang.
