# SOP MEJA SERVIS - BIOS FLASHER PROFESSIONAL v3.0
**Alat:** CH341A USB SPI (`1a86:5512`) + BIOS Flasher Professional v3.0  
**Format Cetak:** A4 portrait - tempel di meja servis Megapass Sidoarjo  
**Tujuan:** Cegah IC 1.8V terbakar, cegah dump korup karena klip goyang, dan cegah kehilangan data asli.

---

## 1. Persiapan Wajib Sebelum Colok Klip

| No | Cek Fisik | OK |
|---|---|---|
| 1 | Laptop mati total: cabut adaptor, baterai utama, dan baterai CMOS (CR2032) | [ ] |
| 2 | Tunggu 30 detik agar kapasitor rail standby kosong (0V) | [ ] |
| 3 | Bersihkan kaki IC SPI memakai IPA 99% jika bekas fluks/oksidasi | [ ] |
| 4 | Pastikan klip SOIC8 sejajar atau lepas IC dengan blower ke soket ZIF | [ ] |
| 5 | Pastikan indikator header aplikasi hijau: `CH341A Terhubung` | [ ] |
| 6 | Siapkan folder backup unit: `bios-backup/NAMA_CUSTOMER/` | [ ] |

---

## 2. Alur Kerja Standar 1 Unit

```text
1 DETECT CHIP (cek nama + badge voltase 3.3V vs 1.8V)
        |
        v
2 SAFE READ (2x / 3x MD5 verify) -> BACKUP KE DISK (WAJIB)
        |
        v
3 ANALISIS & MODIFIKASI (opsional):
  - Smart DMI: cek/salin/edit Windows Key, S/N, BID, Service Tag
  - DMI Injector: gabung DMI dari BIOS lama ke firmware clean
  - Intel ME: Clean ME (Strip / Soft-Disable -S) atau Replace Donor ME (FREG2)
        |
        v
4 CEK WRITE-PROTECT (jika gagal tulis/hapus -> Cek WP -> Buka WP)
        |
        v
5 INSTANT MODE (Erase -> Write -> Verify) atau Erase -> Write -> Verify
        |
        v
6 VERIFY 100% LOLOS -> lepas klip / solder balik -> tes POST & BIOS Setup
```

---

## 3. Aturan Voltase & Safe Read v3.0

1. **Chip 1.8V & Heuristik**:
   - Jika header menampilkan badge kuning **`PERHATIAN: 1.8V`**, **`1.8V (Heuristik)`**, atau **`Unknown`**, STOP segera.
   - Wajib pasang **Adapter Level-Shifter 1.8V** sebelum menekan Read/Write/Erase/WP.
   - Contoh IC 1.8V umum: `W25Q64FW`, `W25Q128JW`, `W25Q256JW`, `W25Q512NW-IM`, `MX25U*`, `MX77U*`, `GD25LQ*`, `GD25LB*`, `XM25QU*`.
2. **Safe Read Multi-Pass (`1x | 2x | 3x`)**:
   - Gunakan `2x` untuk unit standar dan `3x` untuk motherboard kritis atau klip in-circuit.
   - Jika muncul `ERR_READ_UNSTABLE_0x108` (MD5 antar pass berbeda), bersihkan kaki IC dengan IPA, rapatkan klip, atau lepas IC ke soket ZIF.
3. **Write-Protect Register (`Cek WP` / `Buka WP`)**:
   - Jika write/verify gagal pada laptop Lenovo/HP/Dell, klik **Cek WP**. Bila aktif, klik **Buka WP** lalu ulangi proses flash.
4. **Intel ME / CSME (Gejala Late Display 30-90 Detik / Mati 30 Menit)**:
   - Intel Gen 2-8: gunakan modal **Intel ME Clean** mode `Strip` atau `Soft Disable (-S)`.
   - Intel Gen 9-14+ (CSME 12+): buka tab **Intel ME**, cek rentang `FREG2`, lalu gunakan **Replace Donor ME (FREG2)** dengan file Clean ME murni ber-header `$FPT` sesuai versi CSME.

---

## 4. Larangan Keras Meja Servis

| Dilarang | Dampak Fisik |
|---|---|
| Write / Erase tanpa menyimpan dump asli | Data DMI, MAC, dan lisensi asli hilang permanen |
| Memberi tegangan 3.3V ke IC 1.8V tanpa adapter | Gate oksida silikon rusak permanen (chip mati) |
| Mencabut kabel USB saat proses Write/Erase/Verify | Isi flash terpotong, motherboard no-POST |
| Mengabaikan `ERR_VERIFY_MISMATCH_0x103` | Risiko pasang ulang chip korup dan bongkar dua kali |
| Memaksa flash saat laptop masih bertegangan standby | Backpowering ke rail `+3VALW` / Super I/O |

---

## 5. Penanganan Error Cepat

- **`ERR_HW_NO_USB_0x101`**: Cabut-colok CH341A, cek kabel USB data, pastikan rule `/etc/udev/rules.d/40-ch341a.rules` terpasang.
- **`ERR_HW_NO_CHIP_0x102`**: Cek pin 1 (tanda titik pada IC), bersihkan kaki IC, atau lepas IC dari papan jika terbebani rail motherboard.
- **`ERR_READ_UNSTABLE_0x108`**: Kontak klip tidak stabil. Ulangi posisi klip atau pindahkan IC ke soket ZIF.
- **`ERR_WP_OPERATION_0x110`**: Pin `#WP` chip ditarik LOW oleh papan atau proteksi permanen aktif; lepas IC ke soket ZIF.
- **Gagal Lainnya**: Klik **Ekspor .log** pada modal diagnostik BSOD untuk analisis lanjut.

**Megapass Intra Solusindo - Sidoarjo | BIOS Flasher Professional v3.0**
