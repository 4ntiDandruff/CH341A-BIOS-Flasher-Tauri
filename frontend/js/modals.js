import { playError, playSuccess } from "./audio.js";
import { appendLog, getState, showToast } from "./store.js";
import { invokeCmd, normalizeError, openFileDialog, saveFileDialog } from "./tauri-api.js";

let lastDiagnostic = null;
let injectorOldPath = "";
let injectorNewPath = "";
let modalDialogPending = false;

function enableLightDismissFallback() {
  if ("closedBy" in HTMLDialogElement.prototype) return;
  const outside = (e, dlg) => {
    const r = dlg.getBoundingClientRect();
    return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  };
  for (const dlg of document.querySelectorAll('dialog[closedby="any"]')) {
    let downOut = false;
    dlg.addEventListener("pointerdown", (e) => { downOut = outside(e, dlg); });
    dlg.addEventListener("pointerup", (e) => {
      if (downOut && outside(e, dlg)) dlg.close();
    });
  }
}

function formatDiagnosticReport(err) {
  return [
    "=== BIOS FLASHER PROFESSIONAL v3.0 - DIAGNOSTIC LOG ===",
    `Timestamp : ${new Date().toISOString()}`,
    `Code      : ${err.code}`,
    `Message   : ${err.message}`,
    `Source    : ${err.file}:${err.line}`,
    "--- Context ---",
    err.context || "(tidak ada detail tambahan)",
  ].join("\n");
}

export function showBsod(rawErr) {
  const err = normalizeError(rawErr);
  lastDiagnostic = err;
  playError();
  appendLog(`[ERROR ${err.code}] ${err.message} (${err.file}:${err.line})`);
  const dlg = document.getElementById("dlg-bsod");
  if (!dlg) return;
  document.getElementById("bsod-code").textContent = err.code;
  document.getElementById("bsod-message").textContent = err.message;
  document.getElementById("bsod-location").textContent = `Sumber: ${err.file}:${err.line}`;
  document.getElementById("bsod-context").textContent = err.context || "(tidak ada output mentah)";
  if (!dlg.open) dlg.showModal();
}

export function openAboutModal() {
  const dlg = document.getElementById("dlg-about");
  if (dlg && !dlg.open) dlg.showModal();
}

export function openChangelogModal() {
  const dlg = document.getElementById("dlg-changelog");
  if (dlg && !dlg.open) dlg.showModal();
}

export function openInjectorModal() {
  const dlg = document.getElementById("dlg-injector");
  if (dlg && !dlg.open) dlg.showModal();
}

export function openMeCleanModal() {
  const dlg = document.getElementById("dlg-me");
  if (dlg && !dlg.open) dlg.showModal();
}

export function initModals(handlers) {
  enableLightDismissFallback();

  document.getElementById("btn-bsod-copy")?.addEventListener("click", async () => {
    if (!lastDiagnostic) return;
    try {
      await navigator.clipboard.writeText(formatDiagnosticReport(lastDiagnostic));
      showToast("Laporan diagnostik disalin", "info");
    } catch {
      showToast("Gagal menyalin laporan", "warn");
    }
  });

  document.getElementById("btn-bsod-save")?.addEventListener("click", async () => {
    if (!lastDiagnostic || modalDialogPending) return;
    modalDialogPending = true;
    try {
      const path = await saveFileDialog({
        title: "Ekspor Diagnostic Log",
        defaultPath: `bios_flasher_${lastDiagnostic.code}.log`,
        filters: [{ name: "Log File", extensions: ["log", "txt"] }],
      });
      if (!path) return;
      await invokeCmd("save_diagnostic_log", { path, content: formatDiagnosticReport(lastDiagnostic) });
      showToast("Diagnostic log berhasil disimpan", "info");
    } catch (err) {
      showToast(normalizeError(err).message, "warn");
    } finally { modalDialogPending = false; }
  });

  const btnOld = document.getElementById("btn-pick-old");
  const btnNew = document.getElementById("btn-pick-new");

  btnOld?.addEventListener("click", async () => {
    if (modalDialogPending) return;
    modalDialogPending = true;
    try {
      const p = await openFileDialog({ title: "Pilih BIOS Lama (Sumber DMI)" });
      if (p) {
        injectorOldPath = p;
        btnOld.textContent = `1. BIOS Lama: ${p.split(/[\\/]/).pop()}`;
      }
    } catch (err) { showBsod(err); } finally { modalDialogPending = false; }
  });

  btnNew?.addEventListener("click", async () => {
    if (modalDialogPending) return;
    modalDialogPending = true;
    try {
      const p = await openFileDialog({ title: "Pilih BIOS Baru (Target)" });
      if (p) {
        injectorNewPath = p;
        btnNew.textContent = `2. BIOS Baru: ${p.split(/[\\/]/).pop()}`;
      }
    } catch (err) { showBsod(err); } finally { modalDialogPending = false; }
  });

  document.getElementById("btn-run-inject")?.addEventListener("click", async () => {
    if (getState().busy) return;
    if (!injectorOldPath || !injectorNewPath) {
      showToast("Pilih BIOS Lama dan BIOS Baru terlebih dahulu", "warn");
      return;
    }
    try {
      document.getElementById("dlg-injector")?.close();
      const summary = await handlers.runTask("DMI Injector", () =>
        invokeCmd("inject_dmi_files", { oldPath: injectorOldPath, newPath: injectorNewPath }),
      );
      if (!summary) return;
      playSuccess();
      appendLog(`DMI Injector selesai -> buffer baru (${summary.size_bytes} B, MD5 ${summary.md5})`);
      showToast("DMI berhasil digabung ke buffer", "info");
      handlers.onBufferUpdated(summary);
    } catch (err) {
      showBsod(err);
    }
  });

  document.getElementById("btn-run-me-clean")?.addEventListener("click", async () => {
    if (getState().busy) return;
    const picked = document.querySelector('input[name="me-mode"]:checked');
    const mode = picked ? picked.value : "python_strip";
    try {
      document.getElementById("dlg-me")?.close();
      const summary = await handlers.runTask("Clean ME", () => invokeCmd("clean_me_region", { mode }));
      if (!summary) return;
      playSuccess();
      appendLog(`Intel ME Clean (${mode}) selesai -> MD5 baru ${summary.md5}`);
      showToast("Intel ME berhasil dibersihkan di buffer", "info");
      handlers.onBufferUpdated(summary);
    } catch (err) {
      showBsod(err);
    }
  });
}
