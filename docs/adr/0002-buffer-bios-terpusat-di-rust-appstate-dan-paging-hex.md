# ADR 0002 - Pusatkan Buffer BIOS di Rust AppState dan Batasi Hex Viewer ke Paging 4 KB

- **Status**: Accepted
- **Tanggal**: 2026-12-19
- **Bukti**: `src-tauri/src/state.rs`, `src-tauri/src/hex.rs`, `src-tauri/src/lib.rs`, `frontend/js/hex-view.js`, commit `82ff588`, `34123a3`

## Konteks
Pada versi usang (`v2.2.7-legacy`), firmware BIOS 8-32 MiB dikirim bolak-balik antar backend Rust dan WebView lewat JSON `Vec<u8>` (32-100 MB payload serialisasi). Pola ini boros RAM, memperlambat render Hex Viewer, dan membuat status `dirty` / `saved_backup` rawan desinkronisasi.

## Keputusan
Buffer firmware mentah (`<= 64 MiB`), MD5, metadata DMI/ME, daftar diff, dan status `saved_backup`/`dirty` disimpan tunggal di Rust `AppState` (`Mutex<BufferState>` + `AtomicBool` busy). IPC hanya mengirim ringkasan metadata (`BufferSummary`) dan halaman hex virtual 4 KB (`get_hex_page`), sementara seluruh operasi mutasi hardware/ME wajib memegang RAII `HardwareLock` dan memverifikasi ulang `ensure_not_busy()`.

## Alternatif yang Ditolak
- **Menyimpan buffer BIOS di state JavaScript/WebView**: ditolak karena menggandakan pemakaian RAM dan membebani serialisasi JSON IPC pada setiap operasi Read/Compare/Inject/ME Clean.
- **Menyimpan buffer di SQLite lokal**: ditolak karena aplikasi bersifat stateless per sesi dump; file biner utuh cukup di RAM sementara lalu disimpan eksplisit ke `.bin` oleh teknisi.

## Konsekuensi
- Lalu lintas IPC turun dari puluhan MB ke beberapa KB sehingga perpindahan tab dan pencarian Hex/ASCII berlangsung instan.
- Seluruh operasi baca/tulis/compare wajib memverifikasi kecocokan `md5` buffer agar tidak terjadi race condition TOCTOU saat buffer diganti di tengah proses.

## Syarat Tinjau Ulang
Tinjau ulang hanya jika aplikasi perlu membuka lebih dari satu buffer BIOS secara paralel (multi-tab editor) dalam satu jendela.
