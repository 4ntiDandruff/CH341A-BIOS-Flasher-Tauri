import { playSuccess } from "./audio.js";
import { appendLog, escHtml, fmtHex, getState, showToast } from "./store.js";
import { askDialog, invokeCmd, normalizeError, openFileDialog, saveFileDialog } from "./tauri-api.js";

let lastMeRenderKey = "";
let meDialogPending = false;

export function renderMePanel(state, handlers) {
  const panel = document.getElementById("panel-me");
  if (!panel) return;

  const renderKey = JSON.stringify([state.summary.loaded, state.summary.md5, state.busy]);
  if (renderKey === lastMeRenderKey) return;
  lastMeRenderKey = renderKey;

  if (!state.summary.loaded) {
    panel.innerHTML = `<div class="h-full flex flex-col items-center justify-center text-center px-6 py-12">
      <p class="text-sm font-medium text-muted m-0">Belum ada data Intel ME</p>
      <p class="text-xs text-subtle mt-1 mb-0">Muat file atau baca chip BIOS untuk menganalisis Intel Flash Descriptor (IFD/FREG2) dan partisi ME.</p>
    </div>`;
    return;
  }

  const me = state.summary.me;
  const total = state.summary.size_bytes || 1;
  const hasFreg2 = me.ifd_valid && me.freg2_base !== null && me.freg2_limit !== null;
  const rangeTxt = hasFreg2 ? `${fmtHex(me.freg2_base)} - ${fmtHex(me.freg2_limit)}` : "Tidak tersedia";
  const sizeTxt = hasFreg2 ? `${me.size_kb.toLocaleString("id-ID")} KB` : "-";
  const statusTone = me.status.includes("Clean") ? "bg-good-bg text-good-ink" : me.found ? "bg-warn-bg text-warn-ink" : "bg-surface text-subtle";
  const startPct = hasFreg2 ? Math.min(95, (me.freg2_base / total) * 100) : 0;
  const widthPct = hasFreg2 ? Math.max(2, Math.min(100 - startPct, ((me.freg2_limit - me.freg2_base + 1) / total) * 100)) : 0;

  panel.innerHTML = `<div class="flex flex-col gap-3 max-w-[820px]">
    <div class="rounded-[12px] bg-elevated p-5 flex flex-col gap-4">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p class="text-xs font-medium uppercase tracking-widest text-subtle m-0">Intel Flash Descriptor</p>
          <h2 class="text-lg font-semibold text-ink tracking-[-0.02em] mt-0.5 mb-0">${escHtml(me.platform)} · ${escHtml(me.version)}</h2>
        </div>
        <span class="px-3 py-1.5 rounded-[8px] text-xs font-semibold ${statusTone}">${escHtml(me.status)}</span>
      </div>

      ${hasFreg2 ? `<div class="flex flex-col gap-1.5">
        <div class="flex items-center justify-between text-xs font-mono text-subtle tabular-nums">
          <span>Peta Slot FREG2 dalam Firmware</span>
          <span>${Math.round(widthPct)}% dari total BIOS</span>
        </div>
        <div class="h-2.5 rounded-full bg-surface overflow-hidden">
          <svg class="w-full h-full block" viewBox="0 0 1000 10" preserveAspectRatio="none" aria-hidden="true">
            <rect x="${(startPct * 10).toFixed(1)}" y="0" width="${(widthPct * 10).toFixed(1)}" height="10" rx="5" fill="var(--bf-warn-ink)"/>
          </svg>
        </div>
      </div>` : ""}

      <div class="grid grid-cols-2 gap-x-6 gap-y-3 pt-1">
        <div>
          <p class="text-xs text-subtle m-0">Offset $FPT</p>
          <p class="text-sm font-mono text-ink mt-0.5 mb-0 tabular-nums">${escHtml(me.offset)}</p>
        </div>
        <div>
          <p class="text-xs text-subtle m-0">Ukuran Region</p>
          <p class="text-sm font-mono text-ink mt-0.5 mb-0 tabular-nums">${escHtml(sizeTxt)}</p>
        </div>
        <div class="col-span-2">
          <p class="text-xs text-subtle m-0">Rentang FREG2 (IFD)</p>
          <p class="text-sm font-mono text-ink mt-0.5 mb-0 tabular-nums">${escHtml(rangeTxt)}</p>
        </div>
      </div>
    </div>

    <div class="rounded-[12px] bg-well p-4 flex flex-col gap-3">
      <p class="text-xs text-muted m-0 leading-relaxed max-w-[64ch]">Intel Gen 2-8 gunakan Clean ME (me_cleaner.py). Laptop CSME Gen 9-14+ gunakan Extract atau Replace Donor ME pada slot FREG2.</p>
      <div class="flex flex-wrap gap-2">
        <button id="me-btn-clean" type="button" ${state.busy ? "disabled" : ""} class="min-h-[44px] px-4 rounded-[10px] bg-brand hover:bg-brand-hi text-on-brand text-xs font-semibold cursor-pointer active:scale-[0.98] transition-[background-color,transform] duration-150">Clean ME (Strip / -S)</button>
        <button id="me-btn-extract" type="button" ${!hasFreg2 || state.busy ? "disabled" : ""} class="min-h-[44px] px-4 rounded-[10px] bg-elevated hover:bg-hover text-ink text-xs font-medium cursor-pointer active:scale-[0.98] transition-[background-color,transform] duration-150">Extract ME Region (.bin)</button>
        <button id="me-btn-replace" type="button" ${!hasFreg2 || state.busy ? "disabled" : ""} class="min-h-[44px] px-4 rounded-[10px] bg-elevated hover:bg-warn-bg text-warn-ink text-xs font-medium cursor-pointer active:scale-[0.98] transition-[background-color,transform] duration-150">Replace Donor ME (FREG2)</button>
      </div>
      ${!hasFreg2 ? `<p class="text-xs text-subtle m-0">Extract &amp; Replace ME aktif hanya pada dump dengan Intel Flash Descriptor (IFD/FREG2) valid.</p>` : ""}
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
      appendLog(`ME Region diekstrak: ${res.path} (${res.size_bytes} B, MD5 ${res.md5})`);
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
        `Ganti seluruh slot FREG2 (${rangeTxt}, ${sizeTxt}) dengan file donor:\n${donorPath}\n\nByte di luar FREG2 dijaga 100% utuh, sisa slot diisi 0xFF. Lanjutkan?`,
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
