# ADR 0005 - Terapkan Standar UI Borderless Solid Matte OLED dan Penjaga Kualitas Otomatis

- **Status**: Accepted
- **Tanggal**: 2026-12-19
- **Bukti**: `frontend/css/input.css`, `frontend/index.html`, `frontend/js/icons.js`, `scripts/check.sh`, commit `ab99e49`, `34123a3`

## Konteks
Antarmuka versi lama berbasis DaisyUI penuh garis border, shadow, efek blur/pulse, dan emoji teks yang membuat layar meja servis melelahkan dibaca dalam sesi panjang serta rentan masalah render ikon antar distro Linux.

## Keputusan
Antarmuka dikunci ke tema gelap **100% Borderless Solid Matte OLED** (kanvas `#000000`, hierarki permukaan `#0D0F14` -> `#15171E` -> `#1D2027` -> `#262A34`, nol border/shadow/blur/pulse/emoji), ikon SVG solid 24x24 terpusat (`icons.js`), target klik `>=44x44px`, CSP ketat, serta memoized rendering pada panel Hex/DMI/ME agar ketikan pengguna tidak terhapus oleh pembaruan state latar belakang. Pelanggaran pola UI terlarang dan batas `<300` baris diblokir otomatis oleh `./scripts/check.sh`.

## Alternatif yang Ditolak
- **Menggunakan komponen DaisyUI atau tema kaca transparan (glassmorphism)**: ditolak karena menambah ketergantungan eksternal dan melanggar aturan visual Borderless Solid Matte di `AGENTS.md`.

## Konsekuensi
- Tampilan kontras tinggi, bebas FOUC, ringan di GPU/CPU lawas, dan standar visual terjaga otomatis di setiap commit lewat `./scripts/check.sh`.
- Setiap fitur UI baru wajib mematuhi token warna flat matte di `frontend/css/input.css` dan tidak boleh menambahkan class `border-*`, `shadow-*`, `backdrop-blur`, `animate-pulse`, atau `transition-all`.

## Syarat Tinjau Ulang
Tinjau ulang hanya jika operator secara eksplisit meminta penambahan mode terang (*light theme*) di masa depan.
