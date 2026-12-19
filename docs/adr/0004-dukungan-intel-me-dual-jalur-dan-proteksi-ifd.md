# ADR 0004 - Dukung Intel ME Dual-Jalur (me_cleaner.py dan Replace Donor FREG2) dengan Proteksi IFD

- **Status**: Accepted
- **Tanggal**: 2026-12-19
- **Bukti**: `src-tauri/src/me.rs`, `src-tauri/resources/me_cleaner.py`, `frontend/js/me-panel.js`, commit `82ff588`, `34123a3`

## Konteks
Skrip `me_cleaner.py` efektif memangkas Intel ME Gen 2-8, namun tidak bisa membersihkan Intel CSME Gen 9-14+ secara penuh. Di sisi lain, versi lama memiliki mode `flag` palsu dan sebelumnya belum melindungi batas bawah `FREG2` dari nilai `0x00000000` yang dapat menimpa 4 KB Intel Flash Descriptor (IFD) pertama dan menyebabkan laptop mati total (brick).

## Keputusan
Dukungan Intel ME dibagi menjadi dua jalur transparan berbasis parser IFD dinamis (`FLVALSIG`, `FRBA`, `FREG2`, `$FPT`):
1. Jalur `me_cleaner.py` (`python_strip` dan `python_soft` `-S`) untuk Intel Gen 2-8, menghapus mode palsu `flag`.
2. Jalur `Extract ME Region` dan `Replace Donor ME Region` berbasis batas `FREG2` tervalidasi (`base >= 0x1000`, wajib donor memuat `$FPT`, penolakan file donor ber-IFD penuh, padding sisa slot `0xFF`, dan prioritas pencarian `$FPT` di dalam irisan `FREG2`).

## Alternatif yang Ditolak
- **Menulis ulang seluruh engine `me_cleaner.py` ke Rust**: ditolak karena kompleksitas partisi FPT/Huffman ME Gen 2-8 tinggi dan berisiko regresi; memanggil `python3 me_cleaner.py` sebagai resource terbundel lebih aman dan mudah diaudit.
- **Mempertahankan mode `flag` legacy**: ditolak karena tidak melakukan pembersihan nyata dan memberi rasa aman palsu pada teknisi.

## Konsekuensi
- Teknisi dapat menangani laptop Intel lama (Gen 2-8) maupun modern (CSME Gen 9-14+) dari satu antarmuka dengan proteksi keras terhadap kerusakan IFD.
- Jalur `me_cleaner.py` tetap mensyaratkan biner `python3` terpasang di OS host.

## Syarat Tinjau Ulang
Tinjau ulang jika upstream `me_cleaner` atau penggantinya menyediakan pustaka Rust stabil yang mencakup CSME Gen 12-14+.
