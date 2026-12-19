import { askDialog } from "./tauri-api.js";

export function isStandard3v3(chipInfo) {
  return Boolean(chipInfo && chipInfo.found === true && chipInfo.voltage === "3.3V");
}

export function needsBackupGuard(summary) {
  return Boolean(summary && summary.loaded && (!summary.saved_backup || summary.dirty));
}

export async function gateVoltageIfNeeded(chipInfo, actionLabel) {
  if (isStandard3v3(chipInfo)) return true;
  const chipName = chipInfo?.name || "Tidak Dikenal";
  const volt = chipInfo?.voltage || "Unknown";
  const note = volt.includes("1.8V")
    ? "Chip ini terdeteksi 1.8V! WAJIB pasang Adapter Level-Shifter 1.8V sebelum mengeksekusi operasi agar IC tidak terbakar."
    : "Voltase chip tidak terkonfirmasi 3.3V di database. Pastikan datasheet dan adapter voltase sudah sesuai.";
  return askDialog(
    `Chip: ${chipName}\nVoltase: ${volt}\nAksi: ${actionLabel}\n\n${note}\n\nLanjutkan operasi?`,
    { title: "Peringatan Voltase IC", kind: "warning", okLabel: "Ya, Voltase Aman", cancelLabel: "Batal" },
  );
}

export async function gateSizeMismatchIfNeeded(chipInfo, summary, actionLabel) {
  if (!chipInfo || !chipInfo.size_kb || !summary?.loaded) return true;
  const expected = chipInfo.size_kb * 1024;
  if (summary.size_bytes === expected) return true;
  return askDialog(
    `Ukuran buffer (${summary.size_bytes} byte) tidak sama dengan kapasitas chip ${chipInfo.name} (${expected} byte / ${chipInfo.size_kb} KB).\n\nAksi: ${actionLabel}.\nTetap lanjutkan?`,
    { title: "Ukuran Tidak Cocok", kind: "warning", okLabel: "Tetap Lanjutkan", cancelLabel: "Batal" },
  );
}

export async function gateBackupBeforeDestroy(summary, actionLabel, onSaveBackup) {
  if (!needsBackupGuard(summary)) return true;
  const reason = summary.dirty
    ? "Buffer aktif sudah dimodifikasi dan belum disimpan ke disk."
    : "Dump dari chip belum pernah di-backup ke disk.";
  const wantBackup = await askDialog(
    `${reason}\n\nAksi destruktif: ${actionLabel}.\nSimpan backup file .bin sekarang sebelum lanjut?`,
    { title: "Backup Guard", kind: "warning", okLabel: "Simpan Backup Sekarang", cancelLabel: "Lewati Backup" },
  );
  if (wantBackup) {
    const saved = await onSaveBackup();
    if (saved) return true;
  }
  return askDialog(
    `PERINGATAN AKHIR: Anda melanjutkan ${actionLabel} TANPA backup tersimpan.\nData asli chip bisa hilang permanen. Yakin lanjut?`,
    { title: "Konfirmasi Tanpa Backup", kind: "warning", okLabel: "Ya, Lanjutkan Tanpa Backup", cancelLabel: "Batal" },
  );
}

export async function gateHardwareAction(action, state, onSaveBackup) {
  const { chipInfo, summary, selectedChip } = state;
  // Biarkan backend langsung mengembalikan DiagnosticError eksak bila chip atau buffer belum siap.
  if (!selectedChip) return true;
  if (["write", "verify", "instant"].includes(action) && !summary?.loaded) return true;

  const labels = {
    read: `Read Chip (${state.readPasses}x)`,
    write: "Write BIOS ke Chip",
    verify: "Verify Chip",
    erase: "Erase Chip",
    blank: "Blank Check",
    instant: "Instant Mode (Erase -> Write -> Verify)",
    check_wp: "Cek Write-Protect",
    disable_wp: "Buka Write-Protect (--wp-disable)",
  };
  const label = labels[action] || action;

  if (!(await gateVoltageIfNeeded(chipInfo, label))) return false;
  if (["write", "verify", "instant"].includes(action)) {
    if (!(await gateSizeMismatchIfNeeded(chipInfo, summary, label))) return false;
  }
  if (["write", "erase", "instant"].includes(action)) {
    if (!(await gateBackupBeforeDestroy(summary, label, onSaveBackup))) return false;
  }

  if (action === "write") {
    return askDialog(`Tulis buffer aktif (${summary.size_bytes} byte) ke chip ${selectedChip}?`, {
      title: "Konfirmasi Write BIOS", kind: "warning", okLabel: "Tulis Sekarang", cancelLabel: "Batal",
    });
  }
  if (action === "erase") {
    const first = await askDialog(`Hapus seluruh isi chip ${selectedChip} menjadi 0xFF?`, {
      title: "Konfirmasi Erase Chip (1/2)", kind: "warning", okLabel: "Lanjut Erase", cancelLabel: "Batal",
    });
    if (!first) return false;
    return askDialog(`KONFIRMASI KEDUA: Seluruh isi fisik IC ${selectedChip} akan dihapus permanen. Lanjutkan?`, {
      title: "Konfirmasi Erase Chip (2/2)", kind: "warning", okLabel: "Ya, Hapus Chip", cancelLabel: "Batal",
    });
  }
  if (action === "instant") {
    return askDialog(
      `Jalankan Instant Mode (Erase -> Write -> Verify) pada chip ${selectedChip}?\nJangan cabut CH341A sampai selesai 100%.`,
      { title: "Konfirmasi Instant Mode", kind: "warning", okLabel: "Jalankan Instant Mode", cancelLabel: "Batal" },
    );
  }
  if (action === "disable_wp") {
    return askDialog(`Hapus bit Write-Protect pada status register chip ${selectedChip}?`, {
      title: "Konfirmasi Buka Write-Protect", kind: "warning", okLabel: "Buka Write-Protect", cancelLabel: "Batal",
    });
  }
  return true;
}
