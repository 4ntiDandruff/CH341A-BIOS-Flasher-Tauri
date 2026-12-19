#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
cd "$ROOT_DIR"

echo "[*] 1/7 Cek larangan Node.js / node_modules"
if [ -d "node_modules" ] || [ -f "package.json" ] || [ -f "package-lock.json" ]; then
  echo "[!] GAGAL: node_modules atau package*.json ditemukan di repo" >&2
  exit 1
fi

echo "[*] 2/7 Kompilasi Tailwind CSS v4 Standalone CLI"
./scripts/build-css.sh

echo "[*] 3/7 Validasi JSON & sintaks Python resource"
python3 -m json.tool src-tauri/resources/chips.json >/dev/null
python3 -m json.tool src-tauri/tauri.conf.json >/dev/null
python3 -m json.tool src-tauri/capabilities/default.json >/dev/null
python3 -m py_compile src-tauri/resources/me_cleaner.py
rm -rf src-tauri/resources/__pycache__

echo "[*] 4/7 Cek batas ukuran baris (<300 baris sumber, <=150 BRIEF)"
python3 - <<'PY'
import glob, os, sys

patterns = [
    "src-tauri/src/*.rs",
    "src-tauri/src/*/*.rs",
    "frontend/index.html",
    "frontend/css/input.css",
    "frontend/js/*.js",
    "scripts/*.sh",
]
failed = False
for pat in patterns:
    for path in sorted(glob.glob(pat)):
        with open(path, "r", encoding="utf-8") as f:
            lines = sum(1 for _ in f)
        if lines >= 300:
            print(f"[!] GAGAL batas baris (<300): {path} = {lines} baris", file=sys.stderr)
            failed = True

brief_lines = 0
if os.path.exists("docs/BRIEF.md"):
    with open("docs/BRIEF.md", "r", encoding="utf-8") as f:
        brief_lines = sum(1 for _ in f)
    if brief_lines > 150:
        print(f"[!] GAGAL batas baris (<=150): docs/BRIEF.md = {brief_lines} baris", file=sys.stderr)
        failed = True

if failed:
    sys.exit(1)
print(f"[+] Batas baris lolos (docs/BRIEF.md: {brief_lines} baris)")
PY

echo "[*] 5/7 Cek pola UI terlarang di frontend/"
python3 - <<'PY'
import glob, re, sys

banned = [
    "window.confirm",
    "animate-pulse",
    "animate-bounce",
    "backdrop-blur",
    "backdrop-filter",
    "box-shadow",
    "transition-all",
]
emoji_re = re.compile("[\U0001F300-\U0001FAFF\u2600-\u27BF]")
files = ["frontend/index.html", "frontend/css/input.css"] + sorted(glob.glob("frontend/js/*.js"))
failed = False
for path in files:
    with open(path, "r", encoding="utf-8") as f:
        text = f.read()
    for pat in banned:
        if pat in text:
            print(f"[!] GAGAL pola terlarang '{pat}' di {path}", file=sys.stderr)
            failed = True
    if emoji_re.search(text):
        print(f"[!] GAGAL emoji ditemukan di {path}", file=sys.stderr)
        failed = True
if failed:
    sys.exit(1)
print("[+] Standar UI Borderless Matte lolos")
PY

echo "[*] 6/7 Rust Clippy (-D warnings) & Cargo Test"
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml

echo "[*] 7/7 Audit OPSEC (nol path home absolut, IP privat/Tailscale, token)"
python3 - <<'PY'
import os, re, sys

skip_dirs = {".git", "target", "__pycache__"}
skip_files = {
    "src-tauri/Cargo.lock",
    "src-tauri/resources/me_cleaner.py",
    "frontend/css/app.css",
    "scripts/check.sh",
}
rules = [
    ("abs_home_linux", re.compile(r"/" + r"home/[a-zA-Z0-9._-]+")),
    ("abs_home_mac", re.compile(r"/" + r"Users/[a-zA-Z0-9._-]+")),
    ("tailscale_ip", re.compile(r"\b100\.(?:6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.\d{1,3}\.\d{1,3}\b")),
    ("lan_ip", re.compile(r"\b192\.168\.\d{1,3}\.\d{1,3}\b")),
    ("token_leak", re.compile(r"\b(?:ghp_|glpat-|sk-proj-|AKIA)[A-Za-z0-9_-]{12,}\b")),
    ("private_key", re.compile(r"BEGIN (?:RSA |OPENSSH |EC )?PRIVATE KEY")),
]
leaks = []
for root, dirs, files in os.walk("."):
    dirs[:] = [d for d in dirs if d not in skip_dirs]
    for fn in files:
        rel = os.path.normpath(os.path.join(root, fn))
        if rel in skip_files:
            continue
        if any(rel.endswith(ext) for ext in (".png", ".ico", ".icns", ".jpg", ".webp", ".bin", ".rom")):
            continue
        try:
            with open(rel, "r", encoding="utf-8") as f:
                for idx, line in enumerate(f, 1):
                    for name, rx in rules:
                        if rx.search(line):
                            leaks.append(f"{rel}:{idx} [{name}]")
        except UnicodeDecodeError:
            continue

if leaks:
    for item in leaks:
        print(f"[!] OPSEC LEAK: {item}", file=sys.stderr)
    sys.exit(1)
print("[+] Audit OPSEC bersih (0 temuan)")
PY

echo "[+] ALL CHECKS PASSED"
