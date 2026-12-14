#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "==> Checking prerequisites for UltraSpeedReader (Linux)..."

missing=0
if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
  echo "  [MISSING] Rust toolchain (rustc / cargo). Install from https://rustup.rs"
  missing=1
fi

if ! command -v pkg-config >/dev/null 2>&1; then
  echo "  [MISSING] pkg-config"
  missing=1
elif ! pkg-config --exists webkit2gtk-4.1; then
  echo "  [MISSING] webkit2gtk-4.1 development package"
  missing=1
fi

if [ "$missing" -ne 0 ]; then
  echo ""
  echo "Install missing system packages using your distro's package manager:"
  echo "  Arch:          sudo pacman -S --needed webkit2gtk-4.1 base-devel openssl libappindicator-gtk3 librsvg"
  echo "  Debian/Ubuntu: sudo apt update && sudo apt install -y libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev"
  echo "  Fedora:        sudo dnf install -y webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel"
  echo ""
  echo "See dependencies/requirements.txt for full details."
  exit 1
fi

echo "==> Building UltraSpeedReader release binary..."
cargo build --release --manifest-path "$REPO_ROOT/src-tauri/Cargo.toml"

LAUNCHER="$REPO_ROOT/Launch_UltraSpeedReader.sh"
chmod +x "$LAUNCHER"

echo ""
echo "==> Done! Double-click or run:"
echo "    $LAUNCHER"
