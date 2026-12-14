#!/usr/bin/env bash
set -euo pipefail

# Follow symlinks so desktop/menu shortcuts pointing to this script always find the real repo root
SCRIPT_PATH="$(readlink -f "${BASH_SOURCE[0]}" 2>/dev/null || realpath "${BASH_SOURCE[0]}" 2>/dev/null || echo "${BASH_SOURCE[0]}")"
REPO_ROOT="$(cd "$(dirname "$SCRIPT_PATH")" && pwd)"

if [ -x "$REPO_ROOT/target/release/ultra-speed-reader" ]; then
  BIN="$REPO_ROOT/target/release/ultra-speed-reader"
elif [ -x "$REPO_ROOT/src-tauri/target/release/ultra-speed-reader" ]; then
  BIN="$REPO_ROOT/src-tauri/target/release/ultra-speed-reader"
else
  echo "UltraSpeedReader binary not found under $REPO_ROOT/target/release/ultra-speed-reader"
  echo "Run $REPO_ROOT/dependencies/install_linux.sh first to build the app."
  exit 1
fi

# Launch detached with no lingering terminal window
nohup "$BIN" >/dev/null 2>&1 &
disown 2>/dev/null || true
