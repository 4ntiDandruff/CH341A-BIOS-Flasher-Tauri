import { playSuccess } from "./audio.js";
import { appendLog, getState, showToast } from "./store.js";
import { askDialog, invokeCmd, normalizeError, openFileDialog, saveFileDialog } from "./tauri-api.js";

function esc(s) {
  return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function fmtHex(n) {
  return n === null || n === undefined ? "-" : `0x${Number(n).toString(16).toUpperCase().padStart(8, "0")}`;
}

let lastMeRenderKey = "";
let meDialogPending = false;

export function renderMePanel(state, handlers) {
  const panel = document.getElementById("panel-me");
  if (!panel) return;

  const renderKey = JSON.stringify([state.summary.loaded, state.summary.md5, state.busy]);
  if (renderKey === lastMeRenderKey) return;
  lastMeRenderKey = renderKey;

  if (!state.summary.loaded) {
    panel.innerHTML = `<p class="text-sm text-subtle">Muat file atau baca chip BIOS untuk menganalisis Intel Flash Descriptor (IFD/FREG2) dan Intel ME.</p>`;
    return;
  }

  const me = state.summary.me;
  const hasFreg2 = me.ifd_valid && me.freg2_base !== null && me.freg2_limit !== null;
  const rangeTxt = hasFreg2 ? `${fmtHex(me.freg2_base)} - ${fmtHex(me.freg2_limit)} (${me.size_kb} KB)` : "Tidak tersedia";
  const statusTone = me.status.includes("Clean") ? "bg-good-bg text-good-ink" : me.found ? "bg-warn-bg text-warn-ink" : "bg-elevated text-muted";

  panel.innerHTML = `<div class="flex flex-col gap-3 max-w-[840px]">
    <div class="grid grid-cols-2 md:grid-cols-3 gap-3">
      <div class="rounded-[12px] bg-elevated p-3">
        <p class="text-xs text-subtle m-0">Platform Deteksi</p>
        <p class="text-sm font-semibold text-ink mt-1 mb-0">${esc(me.platform)}</p>
      </div>
      <div class="rounded-[12px] bg-elevated p-3">
        <p class="text-xs text-subtle m-0">Versi ME / CSME</p>
        <p class="text-sm font-mono text-ink mt-1 mb-0">${esc(me.version)}</p>
      </div>
      <div class="rounded-[12px] ${statusTone} p-3">
        <p class="text-xs opacity-80 m-0">Status Partisi</p>
        <p class="text-sm font-semibold mt-1 mb-0">${esc(me.status)}</p>
      </div>
      <div class="rounded-[12px] bg-elevated p-3">
        <p class="text-xs text-subtle m-0">Offset $FPT</p>
        <p class="text-sm font-mono text-ink mt-1 mb-0">${esc(me.offset)}</p>
      </div>
      <div class="rounded-[12px] bg-elevated p-3 col-span-2">
        <p class="text-xs text-subtle m-0">Rentang FREG2 (IFD)</p>
        <p class="text-sm font-mono text-ink mt-1 mb-0 tabular-nums">${esc(rangeTxt)}</p>
      </div>
    </div>

    <div class="rounded-[12px] bg-elevated p-3 flex flex-col gap-3">
      <p class="text-xs text-muted m-0">Gunakan me_cleaner.py (Strip atau Soft Disable -S) untuk Intel Gen 2-8, atau Extract / Replace Donor ME Region untuk CSME Gen 9-14+.</p>
      <div class="flex flex-wrap gap-2">
        <button id="me-btn-clean" type="button" ${state.busy ? "disabled" : ""} class="min-h-[44px] px-4 rounded-[8px] bg-accent hover:bg-accent-hi text-ink text-xs font-semibold cursor-pointer transition-colors disabled:opacity-40">Clean ME (Strip / -S)</button>
        <button id="me-btn-extract" type="button" ${!hasFreg2 || state.busy ? "disabled" : ""} class="min-h-[44px] px-4 rounded-[8px] bg-surface hover:bg-hover text-ink text-xs font-medium cursor-pointer transition-colors disabled:opacity-40">Extract ME Region (.bin)</button>
        <button id="me-btn-replace" type="button" ${!hasFreg2 || state.busy ? "disabled" : ""} class="min-h-[44px] px-4 rounded-[8px] bg-warn-bg hover:bg-warn text-warn-ink hover:text-canvas text-xs font-semibold cursor-pointer transition-colors disabled:opacity-40">Replace Donor ME (FREG2)</button>
      </div>
      ${!hasFreg2 ? `<p class="text-xs text-subtle m-0">Extract &amp; Replace ME hanya aktif pada dump yang memiliki Intel Flash Descriptor (IFD/FREG2) valid.</p>` : ""}
    </div>
  </div>`;

  document.getElementById("me-btn-clean")?.addEventListener("click", () => handlers.onOpenMeClean());

  document.getElementById("me-btn-extract")?.addEventListener("click", async () => {
    if (getState().busy || meDialogPending) return;
    meDialogPending = true;
    try {
      const path = await saveFileDialog({ title: "Simpan Ekstrak ME Region", defaultPath: "me_region_extract.bin" });
      if (!path) return;
      const res = await handlers.runTask("Extract ME", () => invokeCmd("extract_me_region", { path }));
      if (!res) return;
      playSuccess();
      appendLog(`ME Region diekstrak ke ${res.path} (${res.size_bytes} B, MD5 ${res.md5})`);
      showToast(`ME Region tersimpan (${Math.round(res.size_bytes / 1024)} KB)`, "info");
    } catch (err) {
      handlers.onError(normalizeError(err));
    } finally { meDialogPending = false; }
  });

  document.getElementById("me-btn-replace")?.addEventListener("click", async () => {
    if (getState().busy || meDialogPending) return;
    meDialogPending = true;
    try {
      const donorPath = await openFileDialog({ title: "Pilih File Donor Clean ME (.bin)" });
      if (!donorPath) return;
      const ok = await askDialog(
        `Ganti seluruh slot FREG2 (${rangeTxt}) dengan file donor:\n${donorPath}\n\nByte di luar FREG2 dijaga 100% utuh, sisa slot diisi 0xFF. Lanjutkan?`,
        { title: "Konfirmasi Replace Donor ME", kind: "warning", okLabel: "Ganti ME Region", cancelLabel: "Batal" },
      );
      if (!ok) return;
      const summary = await handlers.runTask("Replace ME", () => invokeCmd("replace_me_region", { donorPath }));
      if (!summary) return;
      playSuccess();
      appendLog(`ME Region diganti dari donor ${donorPath} (MD5 baru ${summary.md5})`);
      showToast("Donor ME berhasil dipasang ke buffer", "info");
      handlers.onBufferUpdated(summary);
    } catch (err) {
      handlers.onError(normalizeError(err));
    } finally { meDialogPending = false; }
  });
}
