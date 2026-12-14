# UltraSpeedReader

A fast, low-footprint, dark-mode **RSVP (Rapid Serial Visual Presentation)** speed reading application built with **Tauri v2** (Rust backend + minimal vanilla HTML/CSS/JS frontend — zero Electron, zero frontend frameworks).

## Features

- **Dark-Mode-First UI:** High-contrast OLED-friendly palette built for comfortable high-WPM reading on desktop and mobile screens.
- **Visual Anchoring (ORP) & Centered Lettering:** Splits each word at its Optimal Recognition Point, highlights the focal letter in red, and pins it to a fixed horizontal center crosshair so your eyes never move.
- **Logarithmic Soft Start:** Smoothly ramps reading speed logarithmically from 40% to 100% of your target WPM over the opening words (and gently re-ramps after resuming from a pause).
- **Punctuation Pacing:** Applies natural reading pauses on sentence endings (`. ! ?`), clause breaks (`; :`), commas (`, —`), and long words (`9+` chars).
- **Live Speed Chart:** Real-time inline SVG graph displaying your effective WPM curve (soft-start ramp and live slider adjustments).
- **Smart Resume & History:** Deduplicates texts via SHA-256, saves reading progress atomically on pause/stop/finish, keeps up to 10 recent texts, and cleans up orphaned files automatically.
- **Keyboard Shortcuts:**
  - `Space` — Pause / Resume
  - `←` / `→` — Step back / forward 5 words
  - `↑` / `↓` — Increase / decrease WPM by 20
  - `Esc` — Stop and return to Settings

## Architecture

```text
UltraSpeedReader/
├── crates/rsvp-core/      # Pure-Rust RSVP engine (tokenizer, ORP, pacer, state machine, storage)
├── src-tauri/             # Thin Tauri v2 desktop & mobile native shell
├── src/                   # Zero-framework vanilla HTML/CSS/JS dark-mode frontend
├── tests/                 # Frontend unit tests & full-app E2E tests (wired to real Rust core)
├── dependencies/          # requirements.txt + Linux & Windows build/setup scripts
├── Launch_UltraSpeedReader.sh   # Portable Linux no-terminal launcher
└── Launch_UltraSpeedReader.vbs  # Portable Windows no-terminal launcher
```

## Quick Start

1. Check prerequisites in `dependencies/requirements.txt`.
2. Build the app:
   - **Linux:** `./dependencies/install_linux.sh`
   - **Windows:** Double-click `dependencies\install_windows.bat`
3. Launch with a double-click (no terminal window):
   - **Linux:** `./Launch_UltraSpeedReader.sh`
   - **Windows:** Double-click `Launch_UltraSpeedReader.vbs`

## Running Tests

UltraSpeedReader uses a 3-tier test pyramid:

```bash
# Tier 1 & 2: Rust unit tests + storage/session/IPC-bridge integration tests
cargo test -p rsvp-core

# Tier 1 & 3: Frontend unit tests + Full-App E2E tests (real src/ DOM + compiled Rust core)
npm install
npm test
```

## Mobile Builds (Android `.aab` / iOS `.ipa`)

Because UltraSpeedReader uses Tauri v2 with a mobile-ready entry point (`src-tauri/src/lib.rs`), native mobile packages can be compiled from the same codebase once the Tauri v2 CLI and mobile SDKs are installed:

```bash
cargo install tauri-cli --version "^2"
cargo tauri android init && cargo tauri android build
# macOS only:
cargo tauri ios init && cargo tauri ios build
```
