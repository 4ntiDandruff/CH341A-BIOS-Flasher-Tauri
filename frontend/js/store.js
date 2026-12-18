const initialState = {
  usbConnected: false,
  busy: false,
  activeTab: "hex",
  readPasses: 1,
  chips: [],
  selectedChip: "",
  chipInfo: null,
  wpStatus: null,
  summary: {
    loaded: false,
    size_bytes: 0,
    non_ff_bytes: 0,
    used_pct: 0,
    first_data_offset: null,
    md5: "",
    source_name: "",
    saved_backup: false,
    dirty: false,
    dmi: {
      brand: "Unknown",
      model: "Unknown",
      windows_key: "Not Found",
      windows_key_offset: 0,
      serial_number: "Not Found",
      serial_number_offset: 0,
      board_id: "Not Found",
      board_id_offset: 0,
      service_tag: "Not Found",
      service_tag_offset: 0,
    },
    me: {
      found: false,
      platform: "Non-Intel / Unknown",
      ifd_valid: false,
      freg2_base: null,
      freg2_limit: null,
      offset: "Not Found",
      size_kb: 0,
      version: "Unknown",
      status: "Unknown",
    },
    diff_count: 0,
  },
  compareResult: null,
  hexOffset: 0,
  hexLimit: 4096,
  hexPage: null,
  lastSearchQuery: "",
  lastSearchOffset: null,
  progressPercent: 0,
  progressStage: "Siap (0%)",
  logs: [],
  toast: null,
};

let state = structuredClone(initialState);
const listeners = new Set();
let toastTimer = null;

export function getState() {
  return state;
}

export function setState(patch) {
  state = { ...state, ...patch };
  for (const fn of listeners) {
    fn(state, patch);
  }
}

export function subscribe(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export function appendLog(line) {
  const ts = new Date().toLocaleTimeString("id-ID", { hour12: false });
  const next = [...state.logs, `[${ts}] ${line}`].slice(-600);
  setState({ logs: next });
}

export function clearLogs() {
  setState({ logs: [] });
}

export function showToast(message, tone = "info") {
  if (toastTimer) clearTimeout(toastTimer);
  setState({ toast: { message, tone } });
  toastTimer = setTimeout(() => {
    setState({ toast: null });
  }, 3200);
}
