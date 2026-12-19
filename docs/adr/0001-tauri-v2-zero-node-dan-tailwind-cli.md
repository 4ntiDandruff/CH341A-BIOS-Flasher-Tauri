# ADR 0001 - Gunakan Tauri v2 Tanpa Node.js dengan Vanilla ESM dan Tailwind v4 Standalone CLI

- **Status**: Accepted
- **Tanggal**: 2026-12-19
- **Bukti**: `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `scripts/build-css.sh`, `frontend/js/`, commit `6ca57af`, `ab99e49`, `abb5107`

## Konteks
Versi usang (`v2.2.7-legacy`) bergantung pada Node.js, Vite 7, React 19, dan DaisyUI v5 dengan `node_modules` berukuran 119 MB serta menumpuk seluruh logika antarmuka pada satu berkas monolit `App.jsx` (1.787 baris). Beban toolchain ganda (Node.js + Cargo) menyulitkan perawatan otomatis oleh agen AI dan melanggar prinsip Zero-Bloat di mesin Linux meja servis.

## Keputusan
Seluruh antarmuka dibangun memakai HTML5 semantik (`<dialog>`, `<progress>`), Vanilla ES Modules (`withGlobalTauri: true`), dan `tailwindcss` v4 Standalone CLI (`--minify`) tanpa `package.json` maupun `node_modules`. Kompilasi rilis dilakukan langsung lewat `cargo-tauri` menjadi paket `.deb` dan `.AppImage`.

## Alternatif yang Ditolak
- **Mempertahankan React 19 + Vite 7 + DaisyUI v5**: ditolak karena menambah 119 MB dependensi Node.js, memicu konflik versi toolchain JS, dan membawa komponen ber-border/shadow yang bertentangan dengan standar UI proyek.
- **Native Rust GUI (egui/iced/GTK-rs murni)**: ditolak pada fase perencanaan awal karena kurva restyling tipografi, tabel hex, dan modal diagnostik lebih lambat dibanding WebKit2GTK + CSS v4 yang sudah terpasang di ekosistem Tauri v2.

## Konsekuensi
- Ukuran paket `.deb` turun menjadi `3,8 MB` dengan 0 byte `node_modules` dan build CSS `<150 ms`.
- Frontend tidak memiliki bundling/tree-shaking otomatis atau type-checking statis TypeScript; disiplin dicek lewat `node --check`, gate `./scripts/check.sh`, dan uji E2E Playwright.

## Syarat Tinjau Ulang
Buka kembali keputusan ini hanya jika kompleksitas state UI melampaui 20 layar/panel interaktif yang sulit dikelola dengan pola `store.js` satu arah.
