#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="$REPO_ROOT/target/release/ultra-speed-reader"

if [ ! -x "$BIN" ]; then
  echo "UltraSpeedReader binary not found at $BIN"
  echo "Run ./dependencies/install_linux.sh first to build the app."
  exit 1
fi

# Launch detached with no lingering terminal window
nohup "$BIN" >/dev/null 2>&1 &
disown 2>/dev/null || true
