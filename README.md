# UltraSpeedReader

A fast, low-footprint, structure-aware **RSVP (Rapid Serial Visual Presentation)** speed reading application built with **Tauri v2** (Rust backend + minimal vanilla HTML/CSS/JS frontend — zero Electron, zero frontend frameworks).

## Features

### Reading Engine & Scientific Pacing
- **Visual Anchoring (ORP) & Centered Lettering:** Splits each word at its Optimal Recognition Point, highlights the focal letter in coral-red, and pins it to a fixed horizontal center crosshair (nudging off spaces for multi-word chunks).
- **Asymmetric Live Speed Ramping & Soft Start:** Smoothly ramps speed logarithmically from 40% to 100% on start/resume and ramps smoothly upward on live speed increases — while bumping speed **down** takes effect immediately.
- **Punctuation Pacing:** Applies natural pauses on sentence endings (`. ! ?`), clause breaks (`; :`), commas (`, —`), and long words (`9+` chars).
- **Speed-Dip Recovery:** Stepping backward automatically dips WPM by 20% and ramps smoothly back up over the next 12 words so you can re-parse dense clauses cleanly.
- **Navigation & Ambient Context:**
  - Sentence (`Ctrl+←/→` or `[` / `]`) and paragraph (`Ctrl+Shift+←/→` or `{` / `}`) rewind/skip.
  - Low-contrast section breadcrumb above the stage + faint full-sentence preview when paused.
- **Scientific & Academic Reading Mode:**
  - **Smart Citation Filtering:** Turns inline academic noise (`[14, 15]`, `(Smith et al., 2024)`, `(Fig. 2)`) into brief low-contrast pill badges (while preserving sentence-ending pauses).
  - **Multi-Word Phrase Chunking:** Groups short filler pairs (`"in the"`, `"due to"`, `"of a"`) into single frames.
  - **Compound & Hyphenated Splitting:** Splits long words (`14+` chars) at hyphen or syllable boundaries to keep them inside the central fixation span.
  - **Math, Table & Media Quarantine Cards:** Auto-pauses on display math blocks (`$$...$$`, `\[...\]`, `\begin{equation}`, Wikipedia MathML), tables, and toggleable **Image, Video & Link Embed Cards** so you can inspect figures or equations cleanly and tap Resume / press `Space` to continue.
  - **Micro-Summary Section Checkpoints:** Briefly auto-pauses at major section transitions with extracted key terms from the completed section.

### Input Formats & Fast Ingestion
- **Local Files (Import or Drag-and-Drop):** `.txt`, `.md`, `.tex` (with `\newcommand` expansion), `.html` / `.mhtml` (Readability-style layout de-noising), `.epub`, `.docx`, `.rtf`, `.pdf` (with running header/footer, page-number, and References stripping), and DRM-free `.mobi` / `.azw3`.
- **URLs, arXiv, DOI & RSS Feeds:** Paste a web URL, arXiv ID (`2401.12345`), DOI (`10.1038/...`), or RSS/Atom feed URL into the source bar (or press `Ctrl+V` anywhere on the Settings screen).
- **Browser Bookmarklet:** See `extensions/bookmarklet.js` to clip clean main-article prose from any browser tab straight to your clipboard for instant `Ctrl+V` reading.

### UI & Focus
- **Material 2 / Material 3 Neutral Dark (`#121212`) & Light Themes** with a persisted top-bar toggle.
- **Theatre Mode (Focus View):** Smoothly fades in a radial vignette and dims peripheral chrome once reading goes live; hovering controls restores them and pausing fades the vignette out.
- **Hideable Live Speed Chart:** Inline SVG speed curve showing soft-start ramps and live adjustments, with a persisted **Hide / Show Graph** toggle.
- **Smart Resume & History:** SHA-256 deduplicated atomic history (up to 10 texts) with automatic orphan cleanup.

## Keyboard Shortcuts
- `Space` — Pause / Resume (or dismiss Quarantine/Checkpoint card)
- `,` / `.` — Step back / forward 1 word
- `←` / `→` — Jump back / forward 5 seconds
- `Ctrl+←` / `Ctrl+→` or `[` / `]` — Previous / next sentence
- `Ctrl+Shift+←` / `Ctrl+Shift+→` or `{` / `}` — Previous / next paragraph
- `↑` / `↓` — Increase / decrease WPM by 20
- `G` — Open Section Outline (Table of Contents)
- `B` — Bookmark current sentence
- `?` — Toggle Keyboard Shortcuts cheat sheet
- `Esc` — Close modal or return to Setup screen

## Quick Start

1. Check prerequisites in `dependencies/requirements.txt`.
2. Build the app:
   - **Linux:** `./dependencies/install_linux.sh`
   - **Windows:** Double-click `dependencies\install_windows.bat`
3. Launch with a double-click (no terminal window):
   - **Linux:** `./Launch_UltraSpeedReader.sh`
   - **Windows:** Double-click `Launch_UltraSpeedReader.vbs`

## Running Tests

```bash
# Rust unit, integration, ingestion, scientific, quarantine, and remote resolver tests
cargo test -p rsvp-core

# Frontend unit tests + Full-App E2E tests (real src/ DOM + compiled Rust core)
npm install
npm test
```

## Mobile Builds (Android `.apk` / `.aab` & iOS `.ipa`)

```bash
# Install Tauri CLI v2 (prebuilt via cargo-binstall, or cargo install)
cargo binstall tauri-cli --version "^2" --no-confirm

# Build Android ARM64 APK and install via ADB on Linux
./dependencies/build_android_adb.sh

# Manual Android build (inside src-tauri/)
cargo tauri android init --ci
cargo tauri android build --apk --debug --target aarch64

# macOS only (iOS):
cargo tauri ios init
cargo tauri ios build
```
