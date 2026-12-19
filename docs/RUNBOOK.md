# RUNBOOK: BIOS Flasher Professional v3.0

## PAGAR MERAH INSIDEN (BACA DULU SEBELUM EKSEKUSI)
1. **DILARANG keras menjalankan `Read`, `Write`, `Erase`, atau `Instant Mode` pada IC `1.8V` tanpa Adapter Level-Shifter 1.8V** - memberi suplai 3.3V langsung ke IC 1.8V merusak chip secara permanen.
2. **DILARANG menimpa atau menghapus IC (`Write` / `Erase` / `Instant Mode`) sebelum dump asli tersimpan ke disk dan MD5-nya diverifikasi** - data DMI/Windows Key/ME asli hilang permanen bila IC sudah terhapus.
3. **DILARANG mencabut kabel USB CH341A atau menjalankan `kill -9` ke proses `flashrom` saat `Erase` atau `Write` berlangsung** - memutus proses tulis di tengah jalan meninggalkan IC dalam kondisi tidak bisa boot dan berisiko membuat klip/bus macet.

---

## 1. Proses Aktif, Instalasi & Konfigurasi Runtime
- **Jenis aplikasi**: Aplikasi desktop native Linux (on-demand, bukan daemon 24/7, tanpa server HTTP, tanpa database SQL).
- **Biner terpasang**: `/usr/bin/bios-flasher` (paket dpkg `bios-flasher-professional` versi `3.0.0`).
- **Desktop entry**: `/usr/share/applications/BIOS Flasher Professional.desktop`.
- **Direktori kerja repo**: jalankan seluruh perintah build dan verifikasi dari root repositori ini (`./`).
- **Resource terbundel**: `src-tauri/resources/chips.json` (374 IC) dan `src-tauri/resources/me_cleaner.py`.
- **Konfigurasi OS wajib**:
  - Aturan USB non-root: `/etc/udev/rules.d/40-ch341a.rules` (`SUBSYSTEM=="usb", ATTR{idVendor}=="1a86", ATTR{idProduct}=="5512", MODE="0666", GROUP="plugdev"`).
  - Utilitas OS: `flashrom` (`>= 1.6.0`), `lsusb` (`usbutils`), `python3`, dan `libwebkit2gtk-4.1`.
  - Toolchain build lokal: `cargo`, `cargo-tauri` (`$HOME/.cargo/bin`), dan `tailwindcss` v4 Standalone CLI (`$HOME/.local/bin`).

## 2. Start, Build, Deploy & Rollback Cepat

### Menjalankan Aplikasi
```bash
bios-flasher
```

### Build & Deploy Paket Produksi (`.deb` + `.AppImage`)
```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
./scripts/check.sh
cargo tauri build
sudo dpkg -i "src-tauri/target/release/bundle/deb/BIOS Flasher Professional_3.0.0_amd64.deb"
```
Jika hanya perlu membangun ulang paket `.deb` yang terpasang di Debian/Ubuntu:
```bash
cargo tauri build --bundles deb
sudo dpkg -i "src-tauri/target/release/bundle/deb/BIOS Flasher Professional_3.0.0_amd64.deb"
```

### Rollback Cepat
- **Opsi A - Revert commit terbaru yang bermasalah pada `main`** (tanpa merusak riwayat git):
  ```bash
  git log -n 5 --oneline
  git revert --no-edit HEAD
  export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
  ./scripts/check.sh && cargo tauri build --bundles deb
  sudo dpkg -i "src-tauri/target/release/bundle/deb/BIOS Flasher Professional_3.0.0_amd64.deb"
  ```
- **Opsi B - Kembali darurat ke rilis stabil `v3.0.0` atau arsip `v2.2.7-legacy`** (di worktree sementara `/tmp/` agar `main` tetap aman):
  ```bash
  git worktree add /tmp/ch341a-rollback v3.0.0
  # atau untuk arsip lama (membutuhkan Node.js/npm):
  # git worktree add /tmp/ch341a-rollback v2.2.7-legacy
  ```
- **Verifikasi wajib pasca-rollback**:
  ```bash
  dpkg -l bios-flasher-professional | tail -n 1
  ./scripts/check.sh
  ```

## 3. Cek Sehat & Lokasi Log

### Cek Sehat Cepat (Exit 0 = Sehat)
```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
./scripts/check.sh
dpkg -l bios-flasher-professional | grep -q "^ii"
flashrom --version | head -n 2
```
Keluaran normal: `[+] ALL CHECKS PASSED`, status paket `ii`, dan `flashrom v1.6.0` (atau lebih baru).

### Cek Koneksi USB CH341A
```bash
lsusb -d 1a86:5512
```
Keluaran normal: `Bus ... Device ...: ID 1a86:5512 QinHeng Electronics CH341 in EPP/MEM/I2C mode, EPP/I2C adapter`.

### Cek Startup Biner di Lingkungan Headless / SSH
```bash
xvfb-run -a /usr/bin/bios-flasher >/tmp/bios_flasher_smoke.log 2>&1 &
XPID=$!; sleep 3
BPID=$(pgrep -n -x bios-flasher)
ps -p "$BPID" -o pid,rss,comm
kill "$BPID" "$XPID" 2>/dev/null || true
wait "$XPID" 2>/dev/null || true
rm -f /tmp/bios_flasher_smoke.log
```

### Lokasi Log & Berkas Sementara
- Aplikasi tidak menulis log persisten di sistem secara otomatis. Log sesi dan laporan diagnostik BSOD disimpan hanya saat teknisi menekan tombol **Simpan Log** atau **Ekspor .log** ke lokasi pilihan (batas ukuran `<= 4 MiB`).
- Berkas sementara operasi `flashrom`/`me_cleaner.py` dibuat oleh RAII `TempFile` di `/tmp/bios_flasher_*` dengan izin `0600` dan dihapus otomatis saat fungsi selesai atau panic. Cek kebersihan berkas temp bila ada crash OS mendadak:
  ```bash
  ls -la /tmp/bios_flasher_* 2>/dev/null || echo "Bersih"
  ```

## 4. Gejala Umum & Penanganan
- **Gejala**: `ERR_FLASHROM_EXEC_0x104` / `Permission denied` saat deteksi atau baca chip.
  - **Cek akar**: `ls -la /etc/udev/rules.d/40-ch341a.rules && id -nG`
  - **Pemulihan**: Pasang aturan udev dan muat ulang, lalu cabut-colok USB CH341A:
    ```bash
    echo 'SUBSYSTEM=="usb", ATTR{idVendor}=="1a86", ATTR{idProduct}=="5512", MODE="0666", GROUP="plugdev"' \
      | sudo tee /etc/udev/rules.d/40-ch341a.rules
    sudo udevadm control --reload-rules && sudo udevadm trigger
    ```
- **Gejala**: `ERR_HW_NO_CHIP_0x102` (Chip SPI tidak terdeteksi padahal USB terhubung).
  - **Cek akar**: Pastikan posisi pin 1 klip SOIC-8 tidak terbalik, kaki IC bersih dari fluks, laptop mati total (baterai utama + CMOS dicabut 30 detik), dan adapter 1.8V terpasang untuk chip 1.8V.
  - **Pemulihan**: Bersihkan kaki IC dengan IPA 99%, pasang ulang klip atau lepas IC ke soket ZIF, lalu uji ulang `flashrom -p ch341a_spi`.
- **Gejala**: `Safe Read (2x/3x MD5)` gagal karena hash antar-pass berbeda.
  - **Cek akar**: Koneksi klip SOIC-8 goyang atau ada kebocoran daya dari motherboard target.
  - **Pemulihan**: Jangan gunakan hasil dump parsial; lepas IC ke soket ZIF atau bersihkan kaki IC lalu ulangi `Safe Read (2x/3x)`.
- **Gejala**: `Write` atau `Erase` gagal pada IC laptop OEM dengan error proteksi tulis.
  - **Cek akar**: Klik **Cek WP** (atau jalankan `flashrom -p ch341a_spi -c "<NAMA_CHIP>" --wp-status`).
  - **Pemulihan**: Klik **Buka WP** (`--wp-disable`) dari aplikasi lalu ulangi `Cek WP` hingga status menunjukkan `disabled` sebelum menulis.
- **Gejala**: `ERR_ME_NO_IFD_0x308` saat Extract/Replace Donor ME.
  - **Cek akar**: Dump bukan firmware Intel ber-IFD valid (mis. AMD/EC/SPI sekunder) atau `FREG2` tidak valid (`base < 0x1000`).
  - **Pemulihan**: Verifikasi apakah IC yang dibaca adalah Main BIOS SPI (bukan EC/KBC SPI) dan cek tab `Intel ME`.
- **Gejala**: `./scripts/build-css.sh` atau `cargo tauri build` gagal dengan `tailwindcss: command not found` atau `cargo: command not found`.
  - **Cek akar**: PATH shell non-login belum memuat `$HOME/.cargo/bin` dan `$HOME/.local/bin`.
  - **Pemulihan**: Jalankan `export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"` sebelum memanggil skrip build.

## 5. Backup, Pemulihan & Cek Integritas Data
Aplikasi ini bersifat stateless (tanpa database lokal). Aset data paling kritis adalah berkas dump `.bin` milik unit pelanggan yang disimpan manual oleh teknisi (kebijakan backup on-demand, dijaga oleh Backup Guard pada `Write`/`Erase`/`Instant Mode`).
- **Standar backup wajib**: selalu baca memakai `Safe Read (2x/3x MD5)` lalu simpan salinan asli (`*_backup.bin`) sebelum menjalankan DMI Edit, DMI Injector, ME Clean, Replace ME, Write, atau Erase.
- **Cek integritas dua dump/salinan secara deterministik (`exit 0` jika identik, `exit 1` jika beda)**:
  ```bash
  test "$(md5sum dump_asli.bin | awk '{print $1}')" = "$(md5sum dump_verifikasi.bin | awk '{print $1}')"
  ```
- **Pemulihan IC pasca-flash bermasalah**: muat kembali berkas `*_backup.bin` lewat tombol **Load File**, pastikan MD5 cocok dengan catatan backup awal, lalu jalankan **Instant Mode** (`Erase -> Write -> Verify`).

## 6. Batas Sadar (Known Limits)
- **Single Programmer**: hanya mendukung `ch341a_spi` (`1a86:5512`); programmer lain (FT2232H, Bus Pirate, Dediprog) berada di luar lingkup.
- **Batas Ukuran File**: file BIOS dibatasi keras `<= 64 MiB` dan ekspor log `<= 4 MiB` untuk menjaga pemakaian RAM tetap terkendali.
- **Cakupan Intel ME**: `me_cleaner.py` (Strip / `-S`) efektif untuk Intel ME Gen 2-8; laptop modern CSME Gen 9-14+ memerlukan file donor ME bersih melalui fitur **Replace Donor ME (FREG2)**.
- **Plafon `<300` Baris vs `cargo fmt --check`**: 4 modul padat (`lib.rs`, `flashrom.rs`, `dmi.rs`, `state.rs`) dijaga di bawah 300 baris; menjalankan `rustfmt` default pada keempat berkas tersebut akan melampaui 300 baris sehingga `cargo fmt --check` belum menjadi gate otomatis di `./scripts/check.sh`.
- **Distribusi & Update**: tidak ada auto-updater online; pembaruan dilakukan manual lewat `cargo tauri build` dan `dpkg -i`. Paket `.AppImage` dibangun otomatis namun pengujian runtime utama difokuskan pada paket `.deb` Debian/Ubuntu x86_64.
- **Backup On-Demand**: penyimpanan berkas backup `.bin` ke folder customer tetap diinisiasi oleh operator (tidak ada sinkronisasi cloud otomatis).
