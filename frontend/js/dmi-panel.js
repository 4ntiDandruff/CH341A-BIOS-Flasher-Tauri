import { playSuccess } from "./audio.js";
import { svgIcon } from "./icons.js";
import { escHtml, fmtHex, getState, showToast } from "./store.js";
import { invokeCmd, normalizeError } from "./tauri-api.js";

function fmtOff(off) {
  return off > 0 ? fmtHex(off) : "Read-only";
}

let editingKey = null;
let editingDraft = null;
let savingEdit = false;
let lastBufferMd5 = "";
let lastDmiRenderKey = "";

export function renderDmiPanel(state, handlers, force = false) {
  const panel = document.getElementById("panel-dmi");
  if (!panel) return;

  if (state.summary.md5 !== lastBufferMd5) {
    lastBufferMd5 = state.summary.md5;
    editingKey = null;
    editingDraft = null;
  }

  const renderKey = JSON.stringify([state.summary.loaded, state.summary.md5, state.busy, state.dialogOpen, editingKey, savingEdit]);
  if (!force && renderKey === lastDmiRenderKey) return;
  lastDmiRenderKey = renderKey;

  if (!state.summary.loaded) {
    panel.innerHTML = `<div class="h-full flex flex-col items-center justify-center text-center px-6 py-12">
      <p class="text-sm font-medium text-muted m-0">Belum ada data DMI</p>
      <p class="text-xs text-subtle mt-1 mb-0">Muat file atau baca chip BIOS untuk mengekstrak Windows Key, Serial, dan identitas perangkat.</p>
    </div>`;
    return;
  }

  const dmi = state.summary.dmi;
  const rows = [
    { key: "win_key", label: "Windows OEM Key", sub: "MSDM", val: dmi.windows_key, off: dmi.windows_key_offset },
    { key: "serial", label: "Serial Number", sub: "SMBIOS", val: dmi.serial_number, off: dmi.serial_number_offset },
    { key: "board_id", label: "Board ID", sub: "HP / OEM", val: dmi.board_id, off: dmi.board_id_offset },
    { key: "svc_tag", label: "Dell Service Tag", sub: "Dell", val: dmi.service_tag, off: dmi.service_tag_offset },
  ];

  const rowsHtml = rows.map((r) => {
    const found = r.val && r.val !== "Not Found";
    const editable = found && r.off > 0 && !state.busy && !state.dialogOpen;
    const isEditing = editingKey === r.key && editable;

    if (isEditing) {
      return `<div class="rounded-[10px] bg-elevated px-4 py-3.5 flex flex-col gap-2.5">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-ink">${escHtml(r.label)}</span>
          <span class="text-xs font-mono text-subtle tabular-nums">${fmtOff(r.off)} · Maks ${r.val.length} byte</span>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <input id="dmi-edit-input" type="text" value="${escHtml(editingDraft !== null ? editingDraft : r.val)}" maxlength="${r.val.length}" class="flex-1 min-w-[220px] min-h-[44px] px-3.5 rounded-[8px] bg-surface text-ink font-mono text-sm">
          <button type="button" ${savingEdit ? "disabled" : ""} data-dmi-save="${r.key}" data-off="${r.off}" data-old="${escHtml(r.val)}" class="min-h-[44px] px-4 rounded-[8px] bg-brand hover:bg-brand-hi text-on-brand text-xs font-semibold cursor-pointer transition-colors">Simpan</button>
          <button type="button" ${savingEdit ? "disabled" : ""} data-dmi-cancel="1" class="min-h-[44px] px-4 rounded-[8px] bg-surface hover:bg-hover text-muted hover:text-ink text-xs font-medium cursor-pointer transition-colors">Batal</button>
        </div>
      </div>`;
    }

    if (!found) {
      return `<div class="rounded-[10px] bg-well px-4 py-2.5 flex items-center justify-between gap-4">
        <span class="text-xs text-subtle">${escHtml(r.label)}</span>
        <span class="text-xs font-mono text-dim">Tidak ditemukan</span>
      </div>`;
    }

    return `<div class="rounded-[10px] bg-elevated px-4 py-3 flex flex-wrap items-center justify-between gap-4">
      <div class="flex flex-wrap items-baseline gap-x-5 gap-y-1 min-w-0 flex-1">
        <div class="w-[168px] shrink-0">
          <p class="text-xs font-medium text-muted m-0">${escHtml(r.label)}</p>
          <p class="text-xs font-mono text-subtle mt-0.5 mb-0 tabular-nums">${fmtOff(r.off)}</p>
        </div>
        <p class="text-[15px] font-mono font-medium text-ink m-0 break-all select-text">${escHtml(r.val)}</p>
      </div>
      <div class="flex items-center gap-1.5 shrink-0">
        <button type="button" data-dmi-copy="${escHtml(r.val)}" class="min-h-[44px] px-3 rounded-[8px] bg-surface hover:bg-hover text-ink text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer transition-colors">${svgIcon("copy", "w-4 h-4")}<span>Salin</span></button>
        ${editable ? `<button type="button" data-dmi-edit="${r.key}" class="min-h-[44px] px-3 rounded-[8px] bg-surface hover:bg-hover text-ink text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer transition-colors">${svgIcon("edit", "w-4 h-4")}<span>Edit</span></button>` : ""}
      </div>
    </div>`;
  }).join("");

  panel.innerHTML = `<div class="flex flex-col gap-3 max-w-[820px]">
    <div class="rounded-[12px] bg-elevated px-5 py-4 flex flex-wrap items-center justify-between gap-4">
      <div>
        <p class="text-xs font-medium uppercase tracking-widest text-subtle m-0">${escHtml(dmi.brand)}</p>
        <h2 class="text-lg font-semibold text-ink tracking-[-0.02em] mt-0.5 mb-0">${escHtml(dmi.model)}</h2>
      </div>
      <span class="text-xs font-mono text-subtle tabular-nums">Identitas SMBIOS / ACPI</span>
    </div>
    <div class="flex flex-col gap-1.5">${rowsHtml}</div>
  </div>`;

  panel.onclick = async (ev) => {
    const copyBtn = ev.target.closest("[data-dmi-copy]");
    if (copyBtn) {
      try {
        await navigator.clipboard.writeText(copyBtn.dataset.dmiCopy || "");
        showToast("Nilai disalin ke clipboard", "info");
      } catch {
        showToast("Gagal menyalin ke clipboard", "warn");
      }
      return;
    }
    const editBtn = ev.target.closest("[data-dmi-edit]");
    if (editBtn) {
      if (getState().busy || getState().dialogOpen) return;
      editingKey = editBtn.dataset.dmiEdit;
      editingDraft = null;
      renderDmiPanel(getState(), handlers, true);
      document.getElementById("dmi-edit-input")?.focus();
      return;
    }
    if (ev.target.closest("[data-dmi-cancel]")) {
      editingKey = null;
      editingDraft = null;
      renderDmiPanel(getState(), handlers, true);
      return;
    }
    const saveBtn = ev.target.closest("[data-dmi-save]");
    if (saveBtn) {
      if (savingEdit || getState().busy || getState().dialogOpen) return;
      const inp = document.getElementById("dmi-edit-input");
      if (!inp) return;
      const newValue = inp.value;
      const oldValue = saveBtn.dataset.old || "";
      const offset = Number(saveBtn.dataset.off || 0);
      editingDraft = newValue;
      savingEdit = true;
      renderDmiPanel(getState(), handlers, true);
      try {
        const summary = await invokeCmd("overwrite_dmi_value", { offset, oldValue, newValue });
        editingKey = null;
        editingDraft = null;
        playSuccess();
        showToast("Nilai DMI diperbarui di buffer (belum ditulis ke chip)", "info");
        await handlers.onBufferUpdated(summary);
      } catch (err) {
        handlers.onError(normalizeError(err));
      } finally {
        savingEdit = false;
        renderDmiPanel(getState(), handlers, true);
      }
    }
  };
}
