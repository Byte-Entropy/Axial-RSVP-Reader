# Axial - RSVP Reader

A fast, lightweight **RSVP (Rapid Serial Visual Presentation)** speed reader built with **Tauri v2** (Rust core + vanilla HTML/CSS/JS-no Electron, no frontend frameworks). Designed for technical papers, books, and web articles on desktop and mobile with a high-contrast AMOLED dark theme and snow-white light theme.

## Download a Release

Grab the latest prebuilt binary from the **[GitHub Releases](https://github.com/Byte-Entropy/Axial-RSVP-Reader/releases)** page:

- **Linux:** `.AppImage` (works on Arch, Fedora, Debian, Ubuntu, etc.), `.deb`, or `.rpm`
- **Windows:** `-setup.exe` or `.msi`
- **macOS:** `.dmg`
- **Android:** `Axial-android-arm64.apk` (sideload directly on ARM64 devices)

## Build from Source

Prerequisites are listed in `dependencies/requirements.txt` (Rust toolchain + WebKitGTK on Linux, or MSVC Build Tools on Windows).

### Desktop
- **Linux:**
  ```bash
  ./dependencies/install_linux.sh
  ./Launch_Axial.sh
  ```
- **Windows:** Double-click `dependencies\install_windows.bat`, then launch with `Launch_Axial.vbs`.

### Android (Local ADB Build on Linux)
```bash
# Arch Linux example:
# sudo pacman -S rustup jdk17-openjdk cargo-binstall android-tools
./dependencies/build_android_adb.sh
```
This installs the Android SDK/NDK into `~/.local/share/android-sdk`, compiles a 16KB-aligned ARM64 APK, and installs it directly to a connected phone over `adb`.

## Highlights

- **Visual Anchoring (ORP):** Locks each word's focal letter in coral-red on a centered 50% vertical axis, with auto-fit scaling so long words never clip.
- **Natural Pacing:** Logarithmic soft start, smooth live ramp-up, immediate slow-down, punctuation pauses, and speed-dip recovery when rewinding.
- **Scientific & Long-Form Tools:** Citation filtering, phrase chunking, long-word splitting, inline & display LaTeX/MathML rendering, clean HTML table cards, toggleable **Image, Video & Link Embed** cards, Section Outline (`G`), infinite scrollable sentence context when paused, and Quote Bookmarks (`B`) with Markdown export.
- **Multi-Format Input:** `.txt`, `.md`, `.tex`, `.html`/`.mhtml`, `.epub`, `.docx`, `.rtf`, `.pdf` (two-column aware), DRM-free `.mobi`/`.azw3`, plus live URLs, arXiv IDs, DOIs, RSS/Atom feeds, drag-and-drop, and `Ctrl+V` clipboard paste.
- **Customizable Layout:** Reorder or hide reader panels live with **Reorder**, tune every setting from **Options**, and switch between AMOLED Dark and Snow Light themes.

## Keyboard Shortcuts

- `Space` - Pause / Resume (or dismiss Media/Math/Table card)
- `,` / `.` - Step back / forward 1 word
- `←` / `→` - Jump back / forward 5 seconds
- `[` / `]` - Previous / next sentence
- `{` / `}` - Previous / next paragraph
- `↑` / `↓` - Increase / decrease WPM by 20
- `G` - Section Outline
- `B` - Bookmark current sentence
- `?` - Shortcuts cheat sheet
- `Esc` - Close modal or return to Setup

## Running Tests

```bash
cargo test -p rsvp-core
npm ci
npm test
```
