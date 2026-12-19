import { soicChipSvg, svgIcon } from "./icons.js";
import { escHtml, fmtHex, getState, setState, showToast } from "./store.js";
import { invokeCmd, normalizeError } from "./tauri-api.js";

const HEX_HEADER = `<div class="sticky top-0 bg-well pb-2 mb-1 px-1 whitespace-pre text-dim select-none">OFFSET      00 01 02 03 04 05 06 07   08 09 0A 0B 0C 0D 0E 0F   ASCII</div>`;
let lastHexRenderKey = "";
let lastHexPageRef = null;
let hexReqSeq = 0;

export async function loadHexPage(offset = 0, onError = null) {
  const seq = ++hexReqSeq;
  const st = getState();
  if (!st.summary.loaded) {
    setState({ hexPage: null, hexOffset: 0 });
    return;
  }
  const safeOffset = Math.max(0, Math.min(offset, Math.max(0, st.summary.size_bytes - 1)));
  try {
    const page = await invokeCmd("get_hex_page", { offset: safeOffset, limit: st.hexLimit });
    if (seq !== hexReqSeq) return;
    setState({ hexOffset: page.offset, hexPage: page });
  } catch (err) {
    if (seq !== hexReqSeq) return;
    if (onError) onError(normalizeError(err));
  }
}

export function renderHexView(state) {
  const container = document.getElementById("hex-container");
  const toolbar = document.getElementById("hex-toolbar");
  const footer = document.getElementById("hex-footer");
  const rangeInfo = document.getElementById("hex-range-info");
  const btnPrev = document.getElementById("btn-hex-prev");
  const btnNext = document.getElementById("btn-hex-next-page");
  const btnJumpDiff = document.getElementById("btn-jump-diff");
  if (!container) return;

  if (btnJumpDiff) {
    const hasDiff = Boolean(state.compareResult && state.compareResult.first_offset !== null);
    btnJumpDiff.classList.toggle("hidden", !hasDiff);
  }
  if (toolbar) toolbar.classList.toggle("hidden", !state.summary.loaded);
  if (footer) footer.classList.toggle("hidden", !state.summary.loaded);

  const page = state.hexPage;
  const renderKey = JSON.stringify([
    state.summary.loaded,
    state.summary.md5,
    state.usbConnected,
    state.selectedChip,
    page?.offset ?? null,
    page?.rows?.length ?? 0,
    state.compareResult?.diff_count ?? -1,
    state.lastSearchOffset,
    state.lastSearchLen,
  ]);
  if (renderKey === lastHexRenderKey && page === lastHexPageRef) return;
  lastHexRenderKey = renderKey;
  lastHexPageRef = page;

  if (!state.summary.loaded || !page) {
    const pinColor = state.selectedChip ? "text-good-ink" : state.usbConnected ? "text-brand" : "text-bad-ink";
    container.innerHTML = `<div class="h-full flex flex-col items-center justify-center px-6 py-8 font-sans">
      ${soicChipSvg("w-16 h-16", pinColor)}
      <h2 class="text-base font-semibold text-ink tracking-[-0.02em] mt-4 mb-1">Siap Memprogram SPI</h2>
      <p class="text-xs text-subtle m-0 mb-6 text-center max-w-[44ch]">Pilih langkah awal di bawah untuk membaca chip fisik atau memeriksa berkas firmware biner.</p>
      <div class="grid grid-cols-3 gap-2.5 w-full max-w-[540px]">
        <button type="button" data-launch="btn-detect" class="min-h-[84px] p-3.5 rounded-[12px] bg-surface hover:bg-elevated text-left flex flex-col justify-between cursor-pointer active:scale-[0.98] transition-[background-color,transform] duration-150">
          <span class="text-brand">${svgIcon("chip", "w-5 h-5")}</span>
          <span><strong class="block text-[13px] font-medium text-ink">1. Detect Chip</strong><span class="text-xs text-subtle">${state.selectedChip ? escHtml(state.selectedChip) : "Identifikasi IC"}</span></span>
        </button>
        <button type="button" data-launch="btn-read" class="min-h-[84px] p-3.5 rounded-[12px] bg-surface hover:bg-elevated text-left flex flex-col justify-between cursor-pointer active:scale-[0.98] transition-[background-color,transform] duration-150">
          <span class="text-ink">${svgIcon("read", "w-5 h-5")}</span>
          <span><strong class="block text-[13px] font-medium text-ink">2. Safe Read</strong><span class="text-xs text-subtle">Dump &amp; cek MD5</span></span>
        </button>
        <button type="button" data-launch="btn-load" class="min-h-[84px] p-3.5 rounded-[12px] bg-surface hover:bg-elevated text-left flex flex-col justify-between cursor-pointer active:scale-[0.98] transition-[background-color,transform] duration-150">
          <span class="text-muted">${svgIcon("folder", "w-5 h-5")}</span>
          <span><strong class="block text-[13px] font-medium text-ink">3. Load File</strong><span class="text-xs text-subtle">Buka .bin / .rom</span></span>
        </button>
      </div>
    </div>`;
    if (rangeInfo) rangeInfo.textContent = "Offset: -";
    if (btnPrev) btnPrev.disabled = true;
    if (btnNext) btnNext.disabled = true;
    return;
  }

  const endOff = Math.min(page.total_size, page.offset + page.limit) - 1;
  if (rangeInfo) {
    rangeInfo.textContent = `${fmtHex(page.offset)} - ${fmtHex(endOff)}  ·  ${page.total_size.toLocaleString("id-ID")} B`;
  }
  if (btnPrev) btnPrev.disabled = !page.has_prev;
  if (btnNext) btnNext.disabled = !page.has_next;

  const hitStart = state.lastSearchOffset;
  const hitLen = state.lastSearchLen || 0;
  const lines = page.rows.map((row) => {
    const addr = row.offset.toString(16).toUpperCase().padStart(8, "0");
    const cells = [];
    for (let i = 0; i < 16; i += 1) {
      if (i < row.bytes.length) {
        const b = row.bytes[i];
        const absOff = row.offset + i;
        const isHit = hitStart !== null && absOff >= hitStart && absOff < hitStart + hitLen;
        const isDiff = Boolean(row.diff_mask[i]);
        const cls = isHit ? "bg-brand text-on-brand font-semibold rounded-[3px]"
          : isDiff ? "bg-warn-bg text-warn-ink font-semibold rounded-[3px]"
          : (b === "00" || b === "FF") ? "text-dim"
          : "text-ink";
        cells.push(`<span class="hex-cell ${cls}">${b}</span>`);
      } else {
        cells.push(`<span class="hex-cell">  </span>`);
      }
    }
    const left = cells.slice(0, 8).join(" ");
    const right = cells.slice(8, 16).join(" ");
    return `<div class="whitespace-pre px-1 rounded-[4px] hover:bg-elevated"><span class="text-subtle">${addr}</span>    ${left}   ${right}   <span class="text-muted">${escHtml(row.ascii)}</span></div>`;
  });
  container.innerHTML = HEX_HEADER + lines.join("");
}

export function initHexView(onError) {
  const input = document.getElementById("hex-search-input");
  const btnSearch = document.getElementById("btn-hex-search");
  const btnNext = document.getElementById("btn-hex-next");
  const btnJumpData = document.getElementById("btn-jump-data");
  const btnJumpDiff = document.getElementById("btn-jump-diff");
  const btnPrevPage = document.getElementById("btn-hex-prev");
  const btnNextPage = document.getElementById("btn-hex-next-page");

  async function doSearch(continueNext) {
    const st = getState();
    const query = (input?.value || "").trim();
    if (!query) { showToast("Masukkan pola Hex atau ASCII untuk dicari", "warn"); return; }
    if (!st.summary.loaded) { showToast("Muat atau baca buffer BIOS terlebih dahulu", "warn"); return; }
    const startOffset =
      continueNext && st.lastSearchQuery === query && st.lastSearchOffset !== null
        ? st.lastSearchOffset + 1
        : 0;
    if (startOffset >= st.summary.size_bytes) { showToast("Pencarian mencapai akhir buffer", "info"); return; }
    try {
      const hit = await invokeCmd("search_hex", { query, startOffset });
      if (!hit.found || hit.offset === null) {
        showToast(continueNext ? "Tidak ada kecocokan berikutnya" : "Pola tidak ditemukan di buffer", "warn");
        return;
      }
      setState({ lastSearchQuery: query, lastSearchOffset: hit.offset, lastSearchLen: hit.match_len });
      await loadHexPage(Math.floor(hit.offset / 16) * 16, onError);
      showToast(`Ditemukan (${hit.mode.toUpperCase()}) pada ${fmtHex(hit.offset)}`, "info");
    } catch (err) {
      onError(normalizeError(err));
    }
  }

  btnSearch?.addEventListener("click", () => doSearch(false));
  btnNext?.addEventListener("click", () => doSearch(true));
  input?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      const st = getState();
      const q = (input.value || "").trim();
      doSearch(st.lastSearchQuery === q && st.lastSearchOffset !== null);
    }
  });
  btnJumpData?.addEventListener("click", () => {
    const off = getState().summary.first_data_offset;
    if (off === null || off === undefined) { showToast("Seluruh buffer bernilai 0xFF (kosong)", "warn"); return; }
    loadHexPage(Math.floor(off / 16) * 16, onError);
  });
  btnJumpDiff?.addEventListener("click", () => {
    const off = getState().compareResult?.first_offset;
    if (off !== null && off !== undefined) loadHexPage(Math.floor(off / 16) * 16, onError);
  });
  btnPrevPage?.addEventListener("click", () => {
    const st = getState();
    loadHexPage(Math.max(0, st.hexOffset - st.hexLimit), onError);
  });
  btnNextPage?.addEventListener("click", () => {
    const st = getState();
    loadHexPage(st.hexOffset + st.hexLimit, onError);
  });
}
