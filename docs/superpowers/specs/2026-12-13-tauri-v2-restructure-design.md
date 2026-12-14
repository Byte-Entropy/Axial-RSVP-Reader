# UltraSpeedReader — Tauri v2 Restructure & Feature Design

**Date:** 2026-12-13  
**Branch:** `feat/tauri-v2-restructure`  
**Status:** Draft (pending review)

---

## 1. Intent & Why

UltraSpeedReader is currently a 4-file Python/Kivy prototype (`Python_code/main.py`, `speedread.kv`, `UserSettings.py`, `visualizer.py`) that demonstrates basic RSVP (Rapid Serial Visual Presentation) reading. While functional as an initial proof of concept, it has accumulated structural and UX issues:

- UI screens and file/JSON persistence are tightly coupled.
- Several playback bugs exist (pause button text never updates, speed slider restarts playback while paused, countdown timers leak if stopped early, empty/`0` WPM crashes division, `save_progress()` runs twice on stop).
- Kivy's default desktop UI is dated and clunky to style, and packaging Kivy for mobile app stores is fragile.

The goal is to restructure UltraSpeedReader into a clean, readable, dark-mode, low-footprint **Tauri v2** application (Rust backend + minimal vanilla HTML/CSS/JS frontend) that:
1. Feels crisp, modern, and effortless to use on desktop (Windows & Linux) with zero Electron overhead.
2. Preserves a genuine native mobile compilation path (`.aab` for Google Play and `.ipa` for Apple App Store) via Tauri v2 from the same codebase.
3. Follows a disciplined build order: **plan -> restructure -> fix bugs -> test (unit -> integration -> full app) -> implement README features -> test -> package dependencies & launchers**.
4. Keeps the repository strictly privacy-safe for public GitHub hosting (no local machine paths, usernames, or private data).

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **Clean Architecture:** Separate pure-Rust RSVP domain logic (`crates/rsvp-core`), Tauri v2 native shell (`src-tauri`), minimal vanilla frontend (`src`), and setup tooling (`dependencies`).
- **Bug-Free Baseline:** Eliminate every known bug from the Kivy prototype by design (deterministic playback state machine, strict WPM validation, safe timer cancellation, atomic persistence).
- **Dark-Mode-First UI:** High-contrast dark theme designed for eye comfort during high-WPM reading, with crisp typography, focal crosshair guides, progress indicator, and keyboard shortcuts (`Space` pause/resume, `Left`/`Right` step words, `Up`/`Down` adjust WPM, `Esc` stop).
- **3-Tier Test Pyramid:**
  - *Unit tests:* pure Rust core logic + pure JS UI helpers.
  - *Integration tests:* persistence round-trips, reader state-machine lifecycles, and IPC command handlers.
  - *Full-app tests:* end-to-end UI flow tests + full Tauri application build/smoke check.
- **README Features (implemented & tested after baseline passes):**
  - **Visual Anchoring (ORP) & Centered Lettering:** Highlight the Optimal Recognition Point (focal letter) in red and pin it to the exact horizontal center of the viewport.
  - **Soft Start:** Logarithmic ramp-up from a gentle starting speed to target WPM over the opening words.
  - **Punctuation Pacing:** Variable delay multipliers for sentence endings, clause breaks, commas, and long words.
  - **Speed Chart:** Compact live/session graph viewer plotting effective WPM across words (showing the soft-start curve and live speed adjustments).
- **Cross-Platform Dependencies & No-Terminal Launchers:** `dependencies/requirements.txt` (plain text) plus `dependencies/install_linux.sh` and `dependencies/install_windows.bat` that set up/build the app and create a portable root-folder double-click launcher that runs with no visible terminal window.

### Non-Goals
- No frontend JS frameworks or bundlers (no React, Vue, Svelte, Tailwind, Vite, or Electron).
- No cloud accounts, telemetry, or network calls.
- No actual App Store / Play Store signing or submission in this branch (only keeping the Tauri v2 project layout mobile-ready).

### Anti-Goals
- **Zero private/machine-specific data** committed to git (no home directory paths, usernames, or build caches).
- **No silent crashes** on invalid WPM, empty input, or corrupted/missing `config.json` / library `.txt` files.
- **No leftover legacy clutter** confusing the active codebase (legacy `Python_code/` is removed on this branch; git history on `main` preserves it).

---

## 3. Approaches Considered

| Approach | Summary | Trade-offs |
|---|---|---|
| **1. Python + PySide6 (Qt6)** | Keep Python, replace Kivy with Qt6, keep Python `venv` workflow. | Zero JS and great desktop dark UI, but desktop-only (no mobile App Store path) and ~150 MB `venv` footprint. |
| **2. C# + Avalonia UI (.NET)** | Compiled non-JS cross-platform rewrite with desktop + mobile support. | Strong performance and zero JS, but heavier .NET SDK toolchain for contributors. |
| **3. Tauri v2 (Rust + minimal vanilla HTML/CSS/JS)** *(Selected)* | Rust backend for all RSVP logic and persistence; tiny OS-webview frontend in vanilla HTML/CSS/JS. | Smallest native footprint (~5–15 MB binary, no Electron), Rust safety/speed, native `.aab`/`.ipa` mobile support via Tauri v2. Requires Rust + OS webview libs (e.g. `webkit2gtk-4.1` on Linux) to build from source. |

---

## 4. Proposed Repository Structure

```text
UltraSpeedReader/
├── Cargo.toml                     # Cargo workspace (rsvp-core + src-tauri)
├── package.json                   # Dev-only test script & happy-dom devDependency (not needed to build/run app)
├── .gitignore                     # Ignores target/, node_modules/, build artifacts, OS junk, local caches
├── README.md                      # Updated feature docs, architecture, setup & testing guide
├── crates/
│   └── rsvp-core/                 # Pure Rust domain logic (no GUI/webview deps)
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── tokenizer.rs       # Word splitting & punctuation classification
│           ├── orp.rs             # Optimal Recognition Point (left, focal, right)
│           ├── pacer.rs           # WPM clamping, punctuation pacing, logarithmic soft start
│           ├── session.rs         # Reader state machine & speed-sample history
│           ├── storage.rs         # Atomic config.json + content-hashed library storage
│           └── bin/
│               └── rsvp_ipc_bridge.rs # Tiny JSON-over-stdio harness exposing rsvp-core for E2E tests
├── src-tauri/                     # Tauri v2 native desktop/mobile shell
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   └── src/
│       ├── main.rs
│       ├── lib.rs                 # Mobile + desktop entry point & Tauri command registration
│       └── commands.rs            # Thin IPC wrappers over Mutex<AppState> (rsvp-core)
├── src/                           # Minimal vanilla HTML/CSS/JS dark-mode frontend (zero frameworks/bundlers)
│   ├── index.html                 # Settings/Library + Reader views
│   ├── styles/
│   │   └── main.css               # Dark-mode tokens, ORP focal layout, responsive mobile/desktop CSS
│   └── js/
│       ├── api.js                 # Tauri IPC bridge (injectable transport for E2E tests)
│       ├── reader.js              # Playback timer loop, keyboard shortcuts, ORP rendering
│       ├── chart.js               # Lightweight SVG speed chart renderer
│       └── app.js                 # Screen navigation, settings & history UI wiring
├── tests/                         # Frontend unit & full-app E2E tests (Node built-in test runner)
│   ├── unit/
│   └── e2e/
└── dependencies/
    ├── requirements.txt           # Plain-text list of required toolchains & OS packages
    ├── install_linux.sh           # Checks deps (guides if missing), builds release binary, creates root launcher
    └── install_windows.bat        # Checks deps (guides if missing), builds release binary, creates root no-terminal launcher
```

*Note on root launchers:* Because the app is a compiled Tauri binary rather than a Python `venv` script, the install scripts build the release binary (`cargo build --release` / Tauri build) and place a portable double-click launcher in the repository root using relative paths (`dirname "$0"` on Linux, `%~dp0` on Windows):
- **Linux:** `Launch_UltraSpeedReader.sh` (launches the binary detached in the background so no terminal stays open; install script can also generate an optional `.desktop` file).
- **Windows:** `Launch_UltraSpeedReader.vbs` (launches the compiled `.exe` silently with zero command-prompt flash) plus `Launch_UltraSpeedReader.bat` for CLI convenience.

---

## 5. Architecture & Technical Decisions

### 5.1 Core Domain (`crates/rsvp-core`) & IPC Architecture
Keeping 100% of the reading logic in a pure Rust crate with zero OS-webview dependencies means:
- Unit and integration tests run in milliseconds in any environment (including CI or Linux environments before `webkit2gtk-4.1` is installed).
- Both desktop and future mobile targets share identical behavior, with zero domain logic duplicated in JS.

**Runtime IPC Contract (Pull-based, Rust-owned state):**
- `src-tauri` holds `Mutex<AppState>` (wrapping `rsvp_core::ReaderSession` and `Storage`).
- Exposed commands: `load_config`, `save_preferences`, `get_history`, `load_history_text`, `delete_history_item`, `start_session`, `tick_countdown`, `next_word`, `pause_session`, `resume_session`, `stop_session`, `set_wpm`, `step_word`, `get_session_snapshot`.
- `reader.js` owns only the UI `setTimeout` scheduling and DOM/SVG rendering: each `next_word` call returns `{ left, focal, right, index, total, effective_wpm, delay_ms, state, speed_samples }` from Rust, and `reader.js` schedules the next tick after `delay_ms` (guarding with a generation token so cancelled timers never fire late). At 1500 WPM this is 25 lightweight IPC calls/sec, completely negligible on Tauri IPC.

**Bug fixes baked into the core design:**
1. **WPM Validation:** Clamped to `[50, 1500]` with default `260`. Invalid/empty input never panics or divides by zero.
2. **Deterministic State Machine (`session.rs`):** Explicit states `Idle`, `Countdown(u8)`, `Playing`, `Paused`, `Finished`.
   - Changing WPM while `Paused` or in `Countdown` updates target WPM without transitioning to `Playing`.
   - Calling `stop()` resets state cleanly and cancels any pending countdown/playback timer tokens.
   - Starting a new session always resets `Paused` state and syncs UI slider + pause button label.
3. **Decoupled Atomic Storage (`storage.rs`):**
   - Uses platform app-data directory via Tauri's `app.path().app_data_dir()` (and accepts an injectable `PathBuf` in `rsvp-core` for isolated temp-dir tests).
   - Stores `config.json` (user preferences + history metadata, max 10 items) and `library/<sha256>.txt` (deduplicated text files).
   - Trimming or deleting history items also cleans up orphaned `.txt` files.
   - Missing or malformed `config.json` gracefully falls back to defaults without crashing.
   - Progress is saved once on pause, stop, or completion (no duplicate saves).

### 5.2 Phase 2 & 3 Features (Implemented After Baseline Passes Tests)
1. **Visual Anchoring (ORP) & Centered Lettering (`orp.rs` + CSS):**
   - Computes the Optimal Recognition Point index based on word length (standard RSVP table: len 1 -> 0, len 2–5 -> 1, len 6–9 -> 2, len 10–13 -> 3, len 14+ -> 4; configurable toggle).
   - Splits word into `(left, focal, right)`.
   - Frontend renders a 3-column fixed-center grid (`1fr auto 1fr`) with `left` right-aligned, `focal` centered and colored accent-red (`#ff4d4f`), and `right` left-aligned, flanked by subtle top/bottom vertical crosshair ticks so the eye stays locked on one pixel column.
2. **Soft Start (`pacer.rs`):**
   - When enabled, ramps speed logarithmically over the first `ramp_words` (default `15`) from `start_ratio` (default `0.40` of target WPM) to `1.0` of target WPM:
     `factor(n) = start_ratio + (1.0 - start_ratio) * ln(1 + n) / ln(1 + ramp_words)` for `0 <= n < ramp_words`, and `1.0` thereafter.
   - Resumes smoothly using soft start after a pause as well (optional/default on).
3. **Punctuation Pacing (`pacer.rs` + `tokenizer.rs`):**
   - Base delay `60_000 / effective_wpm` ms multiplied by:
     - Sentence end (`.`, `!`, `?`, ellipsis): `2.0x`
     - Clause break (`;`, `:`): `1.5x`
     - Comma / dash (`,`, `—`): `1.3x`
     - Long word (>= 9 chars): `+15%` (`1.15x`)
   - Toggleable in settings.
4. **Speed Chart (`chart.js` + `session.rs`):**
   - Records `(word_index, effective_wpm)` points during reading.
   - Renders a compact, dark-themed inline SVG line/area chart below the reader controls showing the soft-start ramp and any manual WPM slider changes in real time.

### 5.3 Testing Strategy
- **Tier 1 — Unit Tests:**
  - `cargo test -p rsvp-core --lib`: tokenizer, ORP split (ASCII + Unicode/accented characters + punctuation), WPM clamping, soft-start logarithmic math, punctuation multipliers, state transitions.
  - `node --test tests/unit/*.test.js`: chart SVG path generation, DOM formatting helpers, keyboard shortcut dispatch.
- **Tier 2 — Integration Tests:**
  - `cargo test -p rsvp-core --test '*'`: full temp-dir persistence lifecycle (save, deduplicate, resume index, delete + file cleanup, corrupt JSON recovery), full session lifecycle (countdown -> play -> slider while paused -> resume -> finish).
- **Tier 3 — Full-App Tests:**
  - `node --test tests/e2e/*.test.js`: uses a dev-only `happy-dom` dependency in `package.json` (zero impact on app runtime/build) to load the real `src/index.html` and `src/js/*.js` modules, wired via `api.js` to the real compiled `rsvp-core` JSON-over-stdio bridge (`rsvp_ipc_bridge`). Verifies real end-to-end flows (paste text -> start -> countdown -> pause/resume -> live speed change -> stop -> reload from history -> ORP focal rendering & SVG speed chart) without duplicating any Rust logic in JS.
  - Native Tauri build verification: `cargo check -p ultra-speed-reader` / `cargo build --release` when OS webview libraries (`webkit2gtk-4.1` on Linux) are present.

---

## 6. Execution Phases & Git Commit Cadence

Clean, logical commits will be made at each milestone on `feat/tauri-v2-restructure`:

1. **Phase 1 — Restructure & Bug-Free Baseline:** Remove legacy `Python_code/`, scaffold Cargo workspace (`crates/rsvp-core`, `src-tauri`), build minimal dark-mode vanilla UI (`src/`), fix all legacy bugs. *(Commit: restructure & baseline)*
2. **Phase 2 — Baseline Test Pyramid:** Write and pass Unit -> Integration -> Full-App E2E tests on the baseline reader. *(Commit: baseline test suite)*
3. **Phase 3 — README Features + Tests:** Implement ORP visual anchoring & centered lettering, logarithmic soft start, punctuation pacing, and the SVG speed chart; expand all 3 test tiers to cover them. *(Commit per feature or cohesive feature set + tests)*
4. **Phase 4 — Dependencies, Install Scripts, Root Launchers & Docs:** Create `dependencies/requirements.txt`, `dependencies/install_linux.sh`, `dependencies/install_windows.bat`, root launchers, update `.gitignore` and `README.md`, and run final privacy & test verification. *(Commit: dependencies, launchers & docs)*

---

## 7. Builder's Calls (Flagged for User Confirmation)
- **Legacy `Python_code/`:** Remove on this branch (remains safely in git history on `main`).
- **History limit:** Bump max saved texts from `5` to `10` (and clean up orphaned `.txt` files when trimmed).
- **Hashing algorithm:** Upgrade text deduplication hash from MD5 to SHA-256.
- **Rust-owned state + pull IPC:** `rsvp-core` owns 100% of pacing, ORP, state machine, and storage; JS only renders and schedules `setTimeout` from Rust-computed `delay_ms`.
- **Dev-only `package.json` for E2E DOM tests:** The app itself (`src/`) uses zero JS frameworks, bundlers, or npm packages; `package.json` holds only `happy-dom` as a devDependency so `node --test` can test the real HTML/JS/SVG against the real Rust `rsvp-core` binary.
- **Install scripts check & guide (no silent `sudo`):** `dependencies/install_linux.sh` and `install_windows.bat` verify required toolchains/OS libs and print exact install commands if anything is missing; once present, they build the release binary and create the portable root no-terminal launchers (`Launch_UltraSpeedReader.sh` on Linux, `Launch_UltraSpeedReader.vbs` on Windows).
