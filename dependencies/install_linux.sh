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

# Install desktop entry & hicolor icon so Wayland/X11 taskbars display the app icon
XDG_DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_DIR="$XDG_DATA/icons/hicolor/512x512/apps"
APP_DIR="$XDG_DATA/applications"
mkdir -p "$ICON_DIR" "$APP_DIR"
cp "$REPO_ROOT/src-tauri/icons/icon.png" "$ICON_DIR/ultra-speed-reader.png"
cat > "$APP_DIR/ultra-speed-reader.desktop" <<EOF
[Desktop Entry]
Name=UltraSpeedReader
Comment=Fast, structure-aware RSVP speed reader
Exec=$REPO_ROOT/target/release/ultra-speed-reader
Icon=$ICON_DIR/ultra-speed-reader.png
Terminal=false
Type=Application
Categories=Office;Education;Utility;
StartupWMClass=ultra-speed-reader
EOF
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f "$XDG_DATA/icons/hicolor" 2>/dev/null || true
command -v kbuildsycoca6 >/dev/null 2>&1 && kbuildsycoca6 --noincremental 2>/dev/null || true

echo ""
echo "==> Done! Double-click or run:"
echo "    $LAUNCHER"
