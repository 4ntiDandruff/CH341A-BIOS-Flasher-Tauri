function tauriRoot() {
  if (!window.__TAURI__) {
    throw {
      code: "ERR_TAURI_BRIDGE",
      message: "Bridge Tauri tidak tersedia di lingkungan browser biasa",
      file: "frontend/js/tauri-api.js",
      line: 1,
      context: "window.__TAURI__ undefined",
    };
  }
  return window.__TAURI__;
}

export async function invokeCmd(cmd, args = {}) {
  return tauriRoot().core.invoke(cmd, args);
}

export async function listenEvent(eventName, handler) {
  return tauriRoot().event.listen(eventName, (ev) => handler(ev.payload));
}

export async function askDialog(message, opts = {}) {
  return tauriRoot().dialog.ask(message, {
    title: opts.title || "Konfirmasi Keamanan",
    kind: opts.kind || "warning",
    okLabel: opts.okLabel || "Lanjutkan",
    cancelLabel: opts.cancelLabel || "Batal",
  });
}

export async function openFileDialog(opts = {}) {
  return tauriRoot().dialog.open({
    multiple: false,
    directory: false,
    title: opts.title || "Pilih File BIOS",
    filters: opts.filters || [{ name: "BIOS Binary", extensions: ["bin", "rom", "fd", "cap", "bio"] }],
  });
}

export async function saveFileDialog(opts = {}) {
  return tauriRoot().dialog.save({
    title: opts.title || "Simpan File",
    defaultPath: opts.defaultPath || "bios_backup.bin",
    filters: opts.filters || [{ name: "BIOS Binary", extensions: ["bin", "rom"] }],
  });
}

export function normalizeError(err) {
  if (err && typeof err === "object" && "code" in err && "message" in err) {
    return {
      code: String(err.code),
      message: String(err.message),
      file: String(err.file || "backend"),
      line: Number(err.line || 0),
      context: String(err.context || ""),
    };
  }
  return {
    code: "ERR_RUNTIME_UNKNOWN",
    message: typeof err === "string" ? err : (err?.message || "Terjadi kesalahan tidak dikenal"),
    file: "frontend/js/tauri-api.js",
    line: 0,
    context: String(err || ""),
  };
}
