import { playSuccess } from "./audio.js";
import { renderHeader, renderTelemetry } from "./chrome.js";
import { renderDmiPanel } from "./dmi-panel.js";
import { initHexView, loadHexPage, renderHexView } from "./hex-view.js";
import { mountStaticIcons } from "./icons.js";
import { renderMePanel } from "./me-panel.js";
import { initModals, openAboutModal, openChangelogModal, openInjectorModal, openMeCleanModal, showBsod } from "./modals.js";
import { gateHardwareAction } from "./preflight.js";
import { appendLog, clearLogs, fmtSize, getState, setState, showToast, subscribe, withDialogLock } from "./store.js";
import { invokeCmd, listenEvent, normalizeError, openFileDialog, saveFileDialog } from "./tauri-api.js";

const byId = (id) => document.getElementById(id);
const onClick = (id, fn) => byId(id)?.addEventListener("click", () => Promise.resolve().then(fn).catch(showBsod));
const BUSY_IDS = [
  "btn-detect", "btn-read", "btn-write", "btn-verify", "btn-erase", "btn-blank", "btn-instant",
  "btn-wp-check", "btn-wp-disable", "btn-load", "btn-backup", "btn-compare", "btn-clear-diff", "btn-open-injector", "btn-open-me", "btn-log-save",
];
const SIMPLE_HW_OPS = [
  ["btn-write", "write", "Write BIOS", "write_bios", true],
  ["btn-verify", "verify", "Verify BIOS", "verify_bios", false],
  ["btn-erase", "erase", "Erase Chip", "erase_bios", false],
  ["btn-blank", "blank", "Blank Check", "blank_check_bios", false],
  ["btn-instant", "instant", "Instant Mode", "instant_flash", true],
];
const WP_OPS = [
  ["btn-wp-check", "check_wp", "Cek Write-Protect", "check_wp"],
  ["btn-wp-disable", "disable_wp", "Buka Write-Protect", "disable_wp"],
];

async function runTask(label, fn) {
  if (getState().busy) return null;
  setState({ busy: true, progressPercent: 0, progressStage: `${label}...` });
  try {
    const r = await fn();
    setState({ progressPercent: 100, progressStage: `${label} selesai` });
    return r;
  } catch (err) {
    setState({ progressStage: `${label} gagal` });
    throw err;
  } finally {
    setState({ busy: false });
  }
}

async function doBackupNow() {
  const st = getState();
  if (!st.summary.loaded) { showToast("Buffer kosong - belum ada data untuk di-backup", "warn"); return false; }
  const def = st.selectedChip ? `${st.selectedChip.replace(/[^A-Za-z0-9._-]/g, "_")}_backup.bin` : "bios_backup.bin";
  const path = await saveFileDialog({ title: "Simpan Backup BIOS (.bin)", defaultPath: def });
  if (!path) return false;
  const res = await invokeCmd("backup_bios", { path });
  setState({ summary: await invokeCmd("get_buffer_summary") });
  playSuccess();
  appendLog(`Backup tersimpan: ${res.path} (${res.size_bytes} B, MD5 ${res.md5})`);
  showToast(`Backup tersimpan (MD5 ${(res.md5 || "").slice(0, 10)})`, "info");
  return true;
}

async function onBufferUpdated(summary) {
  setState({ summary, compareResult: null, lastSearchQuery: "", lastSearchOffset: null, lastSearchLen: 0, hexOffset: 0 });
  await loadHexPage(0, showBsod);
}

function renderAll(st) {
  renderHeader(st);
  renderTelemetry(st);
  document.querySelectorAll(".pass-btn").forEach((b) => {
    const on = Number(b.dataset.passes) === st.readPasses;
    b.className = `pass-btn min-h-[28px] px-2 rounded-[6px] text-xs font-semibold font-mono cursor-pointer transition-colors ${on ? "bg-surface text-brand" : "bg-transparent hover:bg-hover text-subtle"}`;
  });
  byId("btn-read-label").textContent = st.readPasses === 1 ? "Read Chip (1x)" : `Safe Read (${st.readPasses}x MD5)`;
  document.querySelectorAll(".tab-btn").forEach((b) => {
    const on = b.dataset.tab === st.activeTab;
    b.dataset.active = on ? "true" : "false";
    b.className = `tab-btn tab-indicator min-h-[44px] px-3.5 bg-transparent text-[13px] font-semibold cursor-pointer transition-colors ${on ? "text-brand" : "text-subtle hover:text-ink"}`;
  });
  const hint = byId("workspace-hint");
  if (hint) {
    hint.textContent = st.activeTab === "hex" ? "Ctrl+F Cari Hex"
      : st.activeTab === "dmi" ? "Editor Offset Unik"
      : st.activeTab === "me" ? "IFD / FREG2 Inspector"
      : `${st.logs.length} baris`;
  }
  document.querySelectorAll(".tab-panel").forEach((p) => p.classList.toggle("hidden", p.id !== `panel-${st.activeTab}`));
  const locked = st.busy || st.dialogOpen;
  BUSY_IDS.forEach((id) => { const el = byId(id); if (el) el.disabled = locked; });
  document.querySelectorAll(".pass-btn").forEach((b) => { b.disabled = locked; });
  renderHexView(st);
  renderDmiPanel(st, { onBufferUpdated, onError: showBsod });
  renderMePanel(st, { onBufferUpdated, onError: showBsod, onOpenMeClean: openMeCleanModal, runTask });
  const logOut = byId("log-output");
  if (logOut) { logOut.textContent = st.logs.join("\n") || "Menunggu aktivitas..."; logOut.scrollTop = logOut.scrollHeight; }
  const toast = byId("toast");
  if (toast) {
    toast.classList.toggle("hidden", !st.toast);
    if (st.toast) {
      toast.className = `fixed bottom-16 right-6 z-50 pointer-events-none px-4 py-3 rounded-[10px] text-xs font-medium ${st.toast.tone === "warn" ? "bg-warn-bg text-warn-ink" : "bg-hover text-ink"}`;
      toast.textContent = st.toast.message;
    }
  }
}

async function execHw(action, fn) {
  await withDialogLock(async () => {
    const ok = await gateHardwareAction(action, getState(), doBackupNow);
    if (ok) await fn();
  });
}

function applyTheme(name) {
  const valid = ["light", "warm", "slate"].includes(name) ? name : "light";
  if (valid === "light") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = valid;
  try { localStorage.setItem("bf_theme", valid); } catch { /* ignore */ }
  document.querySelectorAll(".theme-btn").forEach((b) => {
    const on = b.dataset.themePick === valid;
    b.className = `theme-btn min-h-[32px] px-2.5 rounded-[7px] text-xs cursor-pointer transition-colors ${on ? "bg-surface text-brand font-semibold" : "bg-transparent text-subtle hover:text-ink font-medium"}`;
  });
}

function bindEvents() {
  document.querySelectorAll(".tab-btn").forEach((b) => b.addEventListener("click", () => setState({ activeTab: b.dataset.tab })));
  document.querySelectorAll(".theme-btn").forEach((b) => b.addEventListener("click", () => applyTheme(b.dataset.themePick)));
  document.querySelectorAll(".pass-btn").forEach((b) => b.addEventListener("click", () => setState({ readPasses: Number(b.dataset.passes) })));
  onClick("btn-about", openAboutModal);
  onClick("btn-changelog", openChangelogModal);
  onClick("btn-open-injector", () => { if (!getState().busy && !getState().dialogOpen) openInjectorModal(); });
  onClick("btn-open-me", () => { if (!getState().busy && !getState().dialogOpen) openMeCleanModal(); });
  onClick("btn-backup", () => withDialogLock(doBackupNow));
  onClick("btn-log-clear", clearLogs);
  onClick("buf-md5", async () => {
    const md5 = getState().summary.md5;
    if (!md5) return;
    try { await navigator.clipboard.writeText(md5); showToast(`MD5 disalin (${md5.slice(0, 12)})`, "info"); } catch { showToast("Gagal menyalin MD5", "warn"); }
  });
  byId("hex-container")?.addEventListener("click", (ev) => {
    const btn = ev.target.closest("[data-launch]");
    if (btn) byId(btn.dataset.launch)?.click();
  });
  byId("chip-select")?.addEventListener("change", async (e) => {
    if (!e.target.value || getState().busy || getState().dialogOpen) { e.target.value = getState().selectedChip; return; }
    try {
      const info = await invokeCmd("select_chip", { chip: e.target.value });
      setState({ selectedChip: e.target.value, chipInfo: info, wpStatus: null });
      appendLog(`Chip dipilih: ${e.target.value} (${info.voltage}, ${info.size_kb} KB)`);
    } catch (err) { e.target.value = getState().selectedChip; showBsod(err); }
  });
  onClick("btn-detect", () => withDialogLock(async () => {
    try {
      const res = await runTask("Detect Chip", () => invokeCmd("detect_chip"));
      if (!res) return;
      setState({ chips: res.chips, selectedChip: res.selected, chipInfo: res.chip_info, wpStatus: null, progressPercent: 100, progressStage: "Chip Terdeteksi" });
      playSuccess();
      appendLog(`Terdeteksi ${res.chips.length} kandidat chip. Aktif: ${res.selected} (${res.chip_info.voltage})`);
      showToast(`Chip terdeteksi: ${res.selected}`, "info");
    } catch (err) {
      if (normalizeError(err).code !== "ERR_HW_BUSY_0x100") setState({ chips: [], selectedChip: "", chipInfo: null, wpStatus: null });
      throw err;
    }
  }));
  onClick("btn-read", () => execHw("read", async () => {
    const passes = getState().readPasses;
    const summary = await runTask(`Read Chip (${passes}x)`, () => invokeCmd("read_bios", { passes }));
    if (!summary) return;
    playSuccess();
    appendLog(`Read ${passes}x selesai: ${summary.size_bytes} B, MD5 ${summary.md5}`);
    showToast(`Read ${passes}x sukses (${fmtSize(summary.size_bytes)})`, "info");
    await onBufferUpdated(summary);
  }));
  for (const [id, action, label, cmd, showDur] of SIMPLE_HW_OPS) {
    onClick(id, () => execHw(action, async () => {
      const res = await runTask(label, () => invokeCmd(cmd));
      if (!res) return;
      playSuccess();
      showToast(showDur ? `${res.message} (${(res.duration_ms / 1000).toFixed(1)}s)` : res.message, "info");
    }));
  }
  for (const [id, action, label, cmd] of WP_OPS) {
    onClick(id, () => execHw(action, async () => {
      const wp = await runTask(label, () => invokeCmd(cmd));
      if (!wp) return;
      setState({ wpStatus: wp, progressPercent: 100, progressStage: `WP: ${wp.mode}` });
      if (action === "disable_wp") playSuccess();
      appendLog(`Write-Protect: mode=${wp.mode}, range=${wp.range}`);
      showToast(`Status WP: ${wp.mode}`, wp.enabled ? "warn" : "info");
    }));
  }
  onClick("btn-load", () => withDialogLock(async () => {
    const path = await openFileDialog({ title: "Muat File BIOS (.bin / .rom)" });
    if (!path) return;
    const summary = await runTask("Muat File", () => invokeCmd("load_file", { path }));
    if (!summary) return;
    playSuccess();
    appendLog(`File dimuat: ${summary.source_name} (${summary.size_bytes} B, MD5 ${summary.md5})`);
    showToast(`File dimuat: ${summary.source_name}`, "info");
    await onBufferUpdated(summary);
  }));
  onClick("btn-compare", () => withDialogLock(async () => {
    const path = await openFileDialog({ title: "Pilih File Pembanding (.bin)" });
    if (!path) return;
    const res = await runTask("Compare", () => invokeCmd("compare_file", { path }));
    if (!res) return;
    setState({ compareResult: res });
    appendLog(`Compare: ${res.message}`);
    const toastMsg = res.identical ? "File 100% IDENTIK"
      : !res.size_match ? "Ukuran file berbeda - tidak bisa diff byte-per-byte"
      : `Ditemukan ${res.diff_count} byte beda`;
    showToast(toastMsg, res.identical ? "info" : "warn");
    await loadHexPage(res.first_offset !== null ? Math.floor(res.first_offset / 16) * 16 : 0, showBsod);
  }));
  onClick("btn-clear-diff", () => withDialogLock(async () => {
    await invokeCmd("clear_diff");
    setState({ compareResult: null });
    if (getState().summary.loaded) await loadHexPage(getState().hexOffset, showBsod);
  }));
  onClick("btn-log-save", () => withDialogLock(async () => {
    const content = getState().logs.join("\n") || "(log kosong)";
    const path = await saveFileDialog({ title: "Simpan Log Operasi", defaultPath: "bios_flasher_session.log", filters: [{ name: "Log", extensions: ["log", "txt"] }] });
    if (!path) return;
    await invokeCmd("save_diagnostic_log", { path, content });
    showToast("Log sesi tersimpan", "info");
  }));
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      if (document.querySelector("dialog[open]") || !getState().summary.loaded) return;
      e.preventDefault();
      setState({ activeTab: "hex" });
      byId("hex-search-input")?.focus();
    }
  });
}

async function pollUsb() {
  if (getState().busy) return;
  try { const ok = await invokeCmd("check_usb"); if (ok !== getState().usbConnected) setState({ usbConnected: ok }); } catch { /* outside Tauri */ }
}

function scheduleUsbPoll() {
  setTimeout(async () => {
    await pollUsb();
    scheduleUsbPoll();
  }, 3000);
}

document.addEventListener("DOMContentLoaded", async () => {
  applyTheme((() => { try { return localStorage.getItem("bf_theme") || "light"; } catch { return "light"; } })());
  mountStaticIcons();
  subscribe(renderAll);
  initHexView(showBsod);
  initModals({ onBufferUpdated, runTask });
  bindEvents();
  renderAll(getState());
  if (window.__TAURI__?.event?.listen) {
    await Promise.all([
      listenEvent("operation-progress", (p) => setState({ progressPercent: p.percent, progressStage: p.stage })),
      listenEvent("operation-log", (p) => appendLog(p.message)),
      pollUsb(),
    ]);
    scheduleUsbPoll();
  }
});
