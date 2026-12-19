import { soicChipSvg } from "./icons.js";
import { isStandard3v3 } from "./preflight.js";
import { escHtml, fmtSize } from "./store.js";

const byId = (id) => document.getElementById(id);
let lastChipsKey = "";
let lastDeviceArtColor = "";
let lastFwMapKey = "";

export function renderHeader(st) {
  const usbBadge = byId("usb-badge");
  const usbDot = byId("usb-dot");
  if (usbBadge) {
    usbBadge.className = `min-h-[36px] px-2.5 rounded-[8px] text-xs font-medium flex items-center gap-2 ${st.usbConnected ? "bg-good-bg text-good-ink" : "bg-bad-bg text-bad-ink"}`;
    if (usbDot) usbDot.className = `w-2 h-2 rounded-full shrink-0 ${st.usbConnected ? "bg-good-ink" : "bg-bad-ink"}`;
    byId("usb-label").textContent = st.usbConnected ? "CH341A" : "Terputus";
  }
  const sel = byId("chip-select");
  if (sel) {
    const chipsKey = `${st.chips.join("\0")}\x01${st.selectedChip}`;
    if (chipsKey !== lastChipsKey) {
      lastChipsKey = chipsKey;
      sel.innerHTML = st.chips.length === 0
        ? `<option value="">Belum ada chip</option>`
        : st.chips.map((c) => `<option value="${escHtml(c)}">${escHtml(c)}</option>`).join("");
      sel.value = st.selectedChip;
    }
    sel.disabled = st.busy || st.dialogOpen || st.chips.length === 0;
  }
  const vBadge = byId("voltage-badge");
  const warnVolt = Boolean(st.chipInfo && !isStandard3v3(st.chipInfo));
  if (vBadge) {
    const [cls, txt] = !st.chipInfo ? ["bg-elevated text-subtle", "N/A"]
      : !warnVolt ? ["bg-elevated text-muted", `${st.chipInfo.voltage} · ${st.chipInfo.size_kb} KB`]
      : ["bg-warn-bg text-warn-ink font-semibold", `PERHATIAN ${st.chipInfo.voltage}`];
    vBadge.className = `min-h-[36px] px-2.5 rounded-[8px] font-mono text-xs tabular-nums flex items-center ${cls}`;
    vBadge.textContent = txt;
  }
  const rName = byId("rail-chip-name");
  const rMeta = byId("rail-chip-meta");
  if (rName && rMeta) {
    rName.textContent = st.selectedChip || "CH341A SPI";
    rMeta.textContent = st.chipInfo ? `${st.chipInfo.voltage} · ${st.chipInfo.size_kb} KB` : (st.usbConnected ? "Siap deteksi IC" : "Hubungkan USB");
  }
  const artColor = warnVolt ? "text-warn-ink" : st.chipInfo ? "text-good-ink" : st.usbConnected ? "text-brand" : "text-bad-ink";
  if (artColor !== lastDeviceArtColor) {
    lastDeviceArtColor = artColor;
    const art = byId("device-chip-art");
    if (art) art.innerHTML = soicChipSvg("w-9 h-9", artColor);
  }
}

export function renderTelemetry(st) {
  const s = st.summary;
  byId("buf-source").textContent = s.loaded ? s.source_name : "Belum ada buffer";
  byId("buf-size").textContent = s.loaded ? `${fmtSize(s.size_bytes)} · ${s.used_pct}% terisi` : "0 B";
  const md5Btn = byId("buf-md5");
  if (md5Btn) { md5Btn.textContent = s.loaded ? `MD5 ${s.md5.slice(0, 16)}...` : "MD5 -"; md5Btn.disabled = !s.loaded; }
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
  const showMap = s.loaded && !st.busy;
  byId("fw-map-wrap")?.classList.toggle("hidden", !showMap);
  byId("op-progress-wrap")?.classList.toggle("hidden", showMap);
  if (showMap) {
    const hasFreg2 = Boolean(s.me?.ifd_valid && s.me?.freg2_base !== null && s.me?.freg2_limit !== null && s.size_bytes > 0);
    const mePct = hasFreg2 ? Math.min(80, Math.round((s.me.size_kb * 1024 * 100) / s.size_bytes)) : 0;
    const mapKey = `${mePct}:${s.used_pct}`;
    if (mapKey !== lastFwMapKey) {
      lastFwMapKey = mapKey;
      const dataPct = Math.max(0, Math.min(100 - mePct, Math.round(s.used_pct - mePct * 0.5)));
      const meW = mePct * 10;
      const gap = meW > 0 && dataPct > 0 ? 6 : 0;
      const dataW = Math.max(0, dataPct * 10 - gap);
      byId("fw-map-bar").innerHTML = `<svg class="w-full h-full block" viewBox="0 0 1000 10" preserveAspectRatio="none" aria-hidden="true">${meW > 0 ? `<rect x="0" y="0" width="${meW}" height="10" rx="5" fill="var(--bf-warn-ink)"/>` : ""}${dataW > 0 ? `<rect x="${meW + gap}" y="0" width="${dataW}" height="10" rx="5" fill="var(--bf-brand)"/>` : ""}</svg>`;
      byId("fw-map-legend").textContent = mePct > 0 ? `ME ${mePct}% · Data ${s.used_pct}%` : `Data ${s.used_pct}%`;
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
