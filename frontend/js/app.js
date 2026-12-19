import { playSuccess } from "./audio.js";
import { renderDmiPanel } from "./dmi-panel.js";
import { initHexView, loadHexPage, renderHexView } from "./hex-view.js";
import { mountStaticIcons } from "./icons.js";
import { renderMePanel } from "./me-panel.js";
import { initModals, openAboutModal, openChangelogModal, openInjectorModal, openMeCleanModal, showBsod } from "./modals.js";
import { gateHardwareAction, isStandard3v3 } from "./preflight.js";
import { appendLog, clearLogs, escHtml, fmtSize, getState, setState, showToast, subscribe } from "./store.js";
import { invokeCmd, listenEvent, openFileDialog, saveFileDialog } from "./tauri-api.js";

const byId = (id) => document.getElementById(id);
const onClick = (id, fn) => byId(id)?.addEventListener("click", () => Promise.resolve().then(fn).catch(showBsod));
const BUSY_IDS = [
  "btn-detect", "btn-read", "btn-write", "btn-verify", "btn-erase", "btn-blank", "btn-instant",
  "btn-wp-check", "btn-wp-disable", "btn-load", "btn-backup", "btn-compare", "btn-open-injector", "btn-open-me",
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

let lastChipsKey = "";
let dialogPending = false;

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

function renderHeader(st) {
  const usbBadge = byId("usb-badge");
  const usbDot = byId("usb-dot");
  if (usbBadge) {
    usbBadge.className = `min-h-[44px] px-3 rounded-[10px] bg-surface text-xs font-medium flex items-center gap-2 ${st.usbConnected ? "text-ink" : "text-bad-ink"}`;
    if (usbDot) usbDot.className = `w-2 h-2 rounded-full shrink-0 ${st.usbConnected ? "bg-good-ink" : "bg-bad-ink"}`;
    byId("usb-label").textContent = st.usbConnected ? "CH341A Terhubung" : "CH341A Terputus";
  }
  const sel = byId("chip-select");
  if (sel) {
    const chipsKey = `${st.chips.join("\0")}\x01${st.selectedChip}`;
    if (chipsKey !== lastChipsKey) {
      lastChipsKey = chipsKey;
      sel.innerHTML = st.chips.length === 0
        ? `<option value="">Belum terdeteksi</option>`
        : st.chips.map((c) => `<option value="${escHtml(c)}">${escHtml(c)}</option>`).join("");
      sel.value = st.selectedChip;
    }
    sel.disabled = st.busy || st.chips.length === 0;
  }
  const vBadge = byId("voltage-badge");
  if (!vBadge) return;
  const [cls, txt] = !st.chipInfo ? ["bg-elevated text-subtle", "N/A"]
    : isStandard3v3(st.chipInfo) ? ["bg-elevated text-muted", `${st.chipInfo.voltage} · ${st.chipInfo.size_kb} KB`]
    : ["bg-warn-bg text-warn-ink font-semibold", `PERHATIAN ${st.chipInfo.voltage}`];
  vBadge.className = `min-h-[36px] px-2.5 rounded-[8px] font-mono text-xs tabular-nums flex items-center ${cls}`;
  vBadge.textContent = txt;
}

function renderTelemetry(st) {
  const s = st.summary;
  byId("buf-source").textContent = s.loaded ? s.source_name : "Belum ada buffer";
  byId("buf-size").textContent = s.loaded ? `${fmtSize(s.size_bytes)} (${s.used_pct}%)` : "0 B";
  byId("buf-md5").textContent = s.loaded ? `MD5 ${s.md5}` : "MD5 -";
  const badge = byId("buf-state-badge");
  if (badge) {
    const [cls, txt] = !s.loaded ? ["bg-elevated text-subtle font-medium", "Siaga"]
      : s.dirty ? ["bg-warn-bg text-warn-ink font-semibold", "Dimodifikasi"]
      : !s.saved_backup ? ["bg-warn-bg text-warn-ink font-semibold", "Belum Backup"]
      : ["bg-good-bg text-good-ink font-medium", "Tersimpan"];
    badge.className = `px-2.5 py-1 rounded-[8px] text-xs ${cls}`;
    badge.textContent = txt;
  }
  const wpEl = byId("wp-summary");
  if (wpEl) {
    wpEl.classList.toggle("hidden", !st.wpStatus);
    if (st.wpStatus) {
      wpEl.className = `font-mono text-xs px-2.5 py-1 rounded-[8px] ${st.wpStatus.enabled ? "bg-warn-bg text-warn-ink font-semibold" : "bg-elevated text-muted"}`;
      wpEl.textContent = `WP: ${st.wpStatus.mode}`;
    }
  }
  byId("op-progress").value = st.progressPercent;
  byId("op-stage").textContent = st.progressPercent > 0 ? `${st.progressStage} (${Math.round(st.progressPercent)}%)` : st.progressStage;
  const diffBanner = byId("diff-banner");
  const btnClear = byId("btn-clear-diff");
  if (diffBanner && btnClear) {
    diffBanner.classList.toggle("hidden", !st.compareResult);
    btnClear.classList.toggle("hidden", !st.compareResult);
    if (st.compareResult) {
      diffBanner.className = `rounded-[8px] px-3 py-2 text-xs font-mono ${st.compareResult.identical ? "bg-good-bg text-good-ink" : "bg-warn-bg text-warn-ink"}`;
      diffBanner.textContent = st.compareResult.message;
    }
  }
}

function renderAll(st) {
  renderHeader(st);
  renderTelemetry(st);
  document.querySelectorAll(".pass-btn").forEach((b) => {
    const on = Number(b.dataset.passes) === st.readPasses;
    b.className = `pass-btn min-h-[36px] rounded-[6px] text-xs font-medium font-mono cursor-pointer transition-colors ${on ? "bg-hover text-ink" : "bg-transparent hover:bg-surface text-subtle"}`;
  });
  byId("btn-read-label").textContent = st.readPasses === 1 ? "Read Chip (1x)" : `Safe Read (${st.readPasses}x MD5)`;
  document.querySelectorAll(".tab-btn").forEach((b) => {
    const on = b.dataset.tab === st.activeTab;
    b.className = `tab-btn min-h-[38px] px-4 rounded-[6px] text-sm font-medium cursor-pointer transition-colors ${on ? "bg-elevated text-ink" : "bg-transparent hover:bg-surface text-subtle"}`;
  });
  document.querySelectorAll(".tab-panel").forEach((p) => p.classList.toggle("hidden", p.id !== `panel-${st.activeTab}`));
  BUSY_IDS.forEach((id) => { const el = byId(id); if (el) el.disabled = st.busy; });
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

async function runExclusive(fn) {
  if (getState().busy || dialogPending) return;
  dialogPending = true;
  try { await fn(); } finally { dialogPending = false; }
}

async function execHw(action, fn) {
  let ok = false;
  await runExclusive(async () => { ok = await gateHardwareAction(action, getState(), doBackupNow); });
  if (ok) await fn();
}

function bindEvents() {
  document.querySelectorAll(".tab-btn").forEach((b) => b.addEventListener("click", () => setState({ activeTab: b.dataset.tab })));
  document.querySelectorAll(".pass-btn").forEach((b) => b.addEventListener("click", () => setState({ readPasses: Number(b.dataset.passes) })));
  onClick("btn-about", openAboutModal);
  onClick("btn-changelog", openChangelogModal);
  onClick("btn-open-injector", () => { if (!dialogPending) openInjectorModal(); });
  onClick("btn-open-me", () => { if (!dialogPending) openMeCleanModal(); });
  onClick("btn-backup", () => runExclusive(doBackupNow));
  onClick("btn-log-clear", clearLogs);
  byId("chip-select")?.addEventListener("change", async (e) => {
    if (!e.target.value) return;
    try {
      const info = await invokeCmd("select_chip", { chip: e.target.value });
      setState({ selectedChip: e.target.value, chipInfo: info, wpStatus: null });
      appendLog(`Chip dipilih: ${e.target.value} (${info.voltage}, ${info.size_kb} KB)`);
    } catch (err) { e.target.value = getState().selectedChip; showBsod(err); }
  });
  onClick("btn-detect", async () => {
    try {
      const res = await runTask("Detect Chip", () => invokeCmd("detect_chip"));
      if (!res) return;
      setState({ chips: res.chips, selectedChip: res.selected, chipInfo: res.chip_info, wpStatus: null, progressPercent: 100, progressStage: "Chip Terdeteksi" });
      playSuccess();
      appendLog(`Terdeteksi ${res.chips.length} kandidat chip. Aktif: ${res.selected} (${res.chip_info.voltage})`);
      showToast(`Chip terdeteksi: ${res.selected}`, "info");
    } catch (err) { setState({ chips: [], selectedChip: "", chipInfo: null, wpStatus: null }); throw err; }
  });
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
  onClick("btn-load", () => runExclusive(async () => {
    const path = await openFileDialog({ title: "Muat File BIOS (.bin / .rom)" });
    if (!path) return;
    const summary = await runTask("Muat File", () => invokeCmd("load_file", { path }));
    if (!summary) return;
    playSuccess();
    appendLog(`File dimuat: ${summary.source_name} (${summary.size_bytes} B, MD5 ${summary.md5})`);
    showToast(`File dimuat: ${summary.source_name}`, "info");
    await onBufferUpdated(summary);
  }));
  onClick("btn-compare", () => runExclusive(async () => {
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
  onClick("btn-clear-diff", async () => {
    await invokeCmd("clear_diff");
    setState({ compareResult: null });
    await loadHexPage(getState().hexOffset, showBsod);
  });
  onClick("btn-log-save", () => runExclusive(async () => {
    const content = getState().logs.join("\n") || "(log kosong)";
    const path = await saveFileDialog({ title: "Simpan Log Operasi", defaultPath: "bios_flasher_session.log", filters: [{ name: "Log", extensions: ["log", "txt"] }] });
    if (!path) return;
    await invokeCmd("save_diagnostic_log", { path, content });
    showToast("Log sesi tersimpan", "info");
  }));
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      setState({ activeTab: "hex" });
      byId("hex-search-input")?.focus();
    }
  });
}

async function pollUsb() {
  try { const ok = await invokeCmd("check_usb"); if (ok !== getState().usbConnected) setState({ usbConnected: ok }); } catch { /* outside Tauri */ }
}

document.addEventListener("DOMContentLoaded", async () => {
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
    setInterval(pollUsb, 3000);
  }
});
