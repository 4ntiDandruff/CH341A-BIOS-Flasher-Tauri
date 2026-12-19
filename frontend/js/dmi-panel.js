import { playSuccess } from "./audio.js";
import { svgIcon } from "./icons.js";
import { getState, showToast } from "./store.js";
import { invokeCmd, normalizeError } from "./tauri-api.js";

function esc(s) {
  return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

function fmtOff(off) {
  return off > 0 ? `0x${off.toString(16).toUpperCase().padStart(8, "0")}` : "Ambigu / Read-only";
}

let editingKey = null;
let savingEdit = false;
let lastBufferMd5 = "";
let lastDmiRenderKey = "";

export function renderDmiPanel(state, handlers, force = false) {
  const panel = document.getElementById("panel-dmi");
  if (!panel) return;

  if (state.summary.md5 !== lastBufferMd5) {
    lastBufferMd5 = state.summary.md5;
    editingKey = null;
  }

  const renderKey = JSON.stringify([state.summary.loaded, state.summary.md5, state.busy, editingKey, savingEdit]);
  if (!force && renderKey === lastDmiRenderKey) return;
  lastDmiRenderKey = renderKey;

  if (!state.summary.loaded) {
    panel.innerHTML = `<p class="text-sm text-subtle">Muat file atau baca chip BIOS untuk mengekstrak informasi DMI &amp; Windows Key.</p>`;
    return;
  }

  const dmi = state.summary.dmi;
  const rows = [
    { key: "win_key", label: "Windows OEM Key (MSDM)", val: dmi.windows_key, off: dmi.windows_key_offset },
    { key: "serial", label: "Serial Number", val: dmi.serial_number, off: dmi.serial_number_offset },
    { key: "board_id", label: "Board ID", val: dmi.board_id, off: dmi.board_id_offset },
    { key: "svc_tag", label: "Dell Service Tag", val: dmi.service_tag, off: dmi.service_tag_offset },
  ];

  const rowsHtml = rows.map((r) => {
    const found = r.val && r.val !== "Not Found";
    const editable = found && r.off > 0 && !state.busy;
    const isEditing = editingKey === r.key && editable;

    if (isEditing) {
      return `<div class="rounded-[12px] bg-elevated p-3 flex flex-col gap-2">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted">${esc(r.label)}</span>
          <span class="text-xs font-mono text-subtle">Offset ${fmtOff(r.off)} | Maks ${r.val.length} byte</span>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <input id="dmi-edit-input" type="text" value="${esc(r.val)}" maxlength="${r.val.length}" class="flex-1 min-w-[220px] min-h-[44px] px-3 rounded-[8px] bg-canvas text-ink font-mono text-sm">
          <button type="button" ${savingEdit ? "disabled" : ""} data-dmi-save="${r.key}" data-off="${r.off}" data-old="${esc(r.val)}" class="min-h-[44px] px-4 rounded-[8px] bg-accent hover:bg-accent-hi text-ink text-xs font-semibold cursor-pointer transition-colors disabled:opacity-40">Simpan</button>
          <button type="button" ${savingEdit ? "disabled" : ""} data-dmi-cancel="1" class="min-h-[44px] px-4 rounded-[8px] bg-surface hover:bg-hover text-muted text-xs font-medium cursor-pointer transition-colors">Batal</button>
        </div>
      </div>`;
    }

    return `<div class="rounded-[12px] bg-elevated p-3 flex flex-wrap items-center justify-between gap-3">
      <div class="min-w-0">
        <p class="text-xs text-muted m-0">${esc(r.label)}</p>
        <p class="text-sm font-mono text-ink mt-0.5 mb-0 break-all">${esc(r.val)}</p>
        <p class="text-xs font-mono text-subtle mt-0.5 mb-0">${fmtOff(r.off)}</p>
      </div>
      <div class="flex items-center gap-2 shrink-0">
        ${found ? `<button type="button" data-dmi-copy="${esc(r.val)}" class="min-h-[44px] px-3 rounded-[8px] bg-surface hover:bg-hover text-ink text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer transition-colors">${svgIcon("copy", "w-4 h-4")}<span>Salin</span></button>` : ""}
        ${editable ? `<button type="button" data-dmi-edit="${r.key}" class="min-h-[44px] px-3 rounded-[8px] bg-surface hover:bg-hover text-ink text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer transition-colors">${svgIcon("edit", "w-4 h-4")}<span>Edit</span></button>` : ""}
      </div>
    </div>`;
  }).join("");

  panel.innerHTML = `<div class="flex flex-col gap-3 max-w-[840px]">
    <div class="grid grid-cols-2 gap-3">
      <div class="rounded-[12px] bg-elevated p-3">
        <p class="text-xs text-subtle m-0">Merek Perangkat</p>
        <p class="text-base font-semibold text-ink mt-1 mb-0">${esc(dmi.brand)}</p>
      </div>
      <div class="rounded-[12px] bg-elevated p-3">
        <p class="text-xs text-subtle m-0">Model / Seri</p>
        <p class="text-base font-semibold text-ink mt-1 mb-0">${esc(dmi.model)}</p>
      </div>
    </div>
    <div class="flex flex-col gap-2">${rowsHtml}</div>
  </div>`;

  panel.onclick = async (ev) => {
    const copyBtn = ev.target.closest("[data-dmi-copy]");
    if (copyBtn) {
      try {
        await navigator.clipboard.writeText(copyBtn.dataset.dmiCopy);
        showToast("Nilai DMI disalin ke clipboard", "info");
      } catch {
        showToast("Gagal menyalin ke clipboard", "warn");
      }
      return;
    }

    const editBtn = ev.target.closest("[data-dmi-edit]");
    if (editBtn) {
      editingKey = editBtn.dataset.dmiEdit;
      renderDmiPanel(getState(), handlers, true);
      document.getElementById("dmi-edit-input")?.focus();
      return;
    }

    if (ev.target.closest("[data-dmi-cancel]")) {
      editingKey = null;
      renderDmiPanel(getState(), handlers, true);
      return;
    }

    const saveBtn = ev.target.closest("[data-dmi-save]");
    if (saveBtn && !savingEdit) {
      savingEdit = true;
      const inp = document.getElementById("dmi-edit-input");
      const newValue = inp ? inp.value : "";
      const oldValue = saveBtn.dataset.old || "";
      const offset = Number(saveBtn.dataset.off || 0);
      try {
        const summary = await invokeCmd("overwrite_dmi_value", { offset, oldValue, newValue });
        editingKey = null;
        playSuccess();
        showToast("Nilai DMI diperbarui di buffer (belum ditulis ke chip)", "info");
        handlers.onBufferUpdated(summary);
      } catch (err) {
        handlers.onError(normalizeError(err));
      } finally {
        savingEdit = false;
        renderDmiPanel(getState(), handlers, true);
      }
    }
  };
}
