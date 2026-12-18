#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.local/bin:$PATH"

if ! command -v tailwindcss >/dev/null 2>&1; then
  echo "[!] tailwindcss standalone CLI tidak ditemukan di PATH atau \$HOME/.local/bin" >&2
  exit 1
fi

tailwindcss \
  -i "$ROOT_DIR/frontend/css/input.css" \
  -o "$ROOT_DIR/frontend/css/app.css" \
  --minify

if [ ! -s "$ROOT_DIR/frontend/css/app.css" ]; then
  echo "[!] frontend/css/app.css kosong atau gagal dibentuk" >&2
  exit 1
fi

echo "[+] CSS terkompilasi: $(wc -c < "$ROOT_DIR/frontend/css/app.css") bytes"
