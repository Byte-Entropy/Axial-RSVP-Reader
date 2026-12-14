# UltraSpeedReader Tauri v2 Restructure Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restructure UltraSpeedReader from a 4-file Python/Kivy prototype into a clean, dark-mode, tested Tauri v2 (Rust + minimal vanilla HTML/CSS/JS) speed reader with all legacy bugs fixed, README features implemented (ORP visual anchoring, centered lettering, logarithmic soft start, punctuation pacing, SVG speed chart), and cross-platform install/launcher scripts.

**Architecture:** Pure-Rust domain crate `crates/rsvp-core` owns 100% of tokenization, ORP calculation, pacing math, playback state machine, and atomic JSON/library storage with zero GUI dependencies. `src-tauri` is a thin Tauri v2 desktop/mobile shell delegating IPC commands to `rsvp-core::AppService`, while `src/` is a zero-framework vanilla HTML/CSS/JS dark-mode frontend. Tier 3 E2E tests drive the real `src/` DOM (`happy-dom`) directly against a compiled `rsvp_ipc_bridge` stdio binary from `rsvp-core`.

**Tech Stack:** Rust (`serde`, `serde_json`, `sha2`, `hex`), Tauri v2 (`tauri`), Vanilla HTML5 / CSS3 / ES Modules, Node.js built-in test runner (`node --test`) + dev-only `happy-dom`, Bash & Windows Batch/VBScript launchers.

**Spec:** `docs/superpowers/specs/2026-12-13-tauri-v2-restructure-design.md`

## Global Constraints
- Zero frontend JS frameworks, bundlers, or Electron (`src/` is pure vanilla HTML/CSS/JS).
- Zero private/machine-specific paths, usernames, or personal data committed anywhere in the repo.
- Dark mode by default; responsive layout supporting desktop and future Tauri v2 mobile targets (`.aab`/`.ipa`).
- WPM clamped to `[50, 1500]`, default `260`.
- History capped at `10` entries, deduplicated by SHA-256, with orphan `.txt` cleanup.
- Clean incremental git commits on branch `feat/tauri-v2-restructure` after each task.

## Review Focus
1. **Unicode & multi-byte characters in ORP splitting** (e.g., `"café"`, `"naïve"`, `"—hello"`): indexing by byte offset would panic; `split_orp` must index by `char` count and preserve exact substrings. (Pinned in Task 5.)
2. **Stale `setTimeout` firing after Pause or Stop** in `reader.js`: rapid Stop/Restart or Pause during an in-flight IPC call must never overwrite `"Paused"` or leak a second timer loop. (Pinned in Task 4.)
3. **Corrupt or empty `config.json` and missing library `.txt` files**: loading settings or clicking a history item whose `.txt` was deleted externally must recover gracefully without crashing. (Pinned in Task 2.)
4. **Whitespace-only / empty / single-word texts**: starting with `""` or `"   "` must be rejected cleanly; a 1-word text must display that word and transition cleanly to `Finished`. (Pinned in Task 2.)
5. **Changing WPM slider while Paused or during Countdown**: must update `target_wpm` and UI label without transitioning state into `Playing`. (Pinned in Task 2 & Task 4.)

---

### Task 1: Workspace Restructure & Legacy Cleanup

**Files:**
- Delete: `Python_code/` (all legacy Kivy files; preserved in git history on `main`)
- Modify: `.gitignore`
- Create: `Cargo.toml`
- Create: `crates/rsvp-core/Cargo.toml`, `crates/rsvp-core/src/lib.rs`
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`
- Create: `package.json`

**Interfaces:**
- Produces: Cargo workspace with members `crates/rsvp-core` and `src-tauri`; Node dev-only test script `npm test` backed by `happy-dom`.

- [ ] **Step 1: Remove `Python_code/` and update `.gitignore`**
  Ignore `target/`, `node_modules/`, `dist/`, `__pycache__/`, `.venv/`, `*.log`, `.DS_Store`, `Thumbs.db`.
- [ ] **Step 2: Scaffold Cargo workspace (`Cargo.toml`, `crates/rsvp-core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, minimal stub `lib.rs`/`main.rs`)**
  Configure `rsvp-core` dependencies (`serde`, `serde_json`, `sha2`, `hex`) and `src-tauri` Tauri v2 config pointing `frontendDist` to `../src` with dark background `#0d0f12` and mobile-ready `lib` + `bin` entry points.
- [ ] **Step 3: Create dev-only `package.json` (`happy-dom` devDependency, `"test": "node --test tests/unit/*.test.js tests/e2e/*.test.js"`) and install dev dependency**
  Run: `npm install --no-audit --no-fund && cargo metadata --no-deps --format-version 1 > /dev/null`
  Expected: Exit code 0.
- [ ] **Step 4: Commit**
  ```bash
  git add -A
  git commit -m "chore: restructure repo into Tauri v2 workspace and remove legacy Kivy prototype"
  ```

---

### Task 2: Baseline Rust Core (`rsvp-core`) + Unit & Integration Tests

**Files:**
- Create: `crates/rsvp-core/src/tokenizer.rs`
- Create: `crates/rsvp-core/src/pacer.rs`
- Create: `crates/rsvp-core/src/session.rs`
- Create: `crates/rsvp-core/src/storage.rs`
- Create: `crates/rsvp-core/src/service.rs`
- Modify: `crates/rsvp-core/src/lib.rs`
- Test: `crates/rsvp-core/tests/integration_tests.rs`

**Interfaces:**
- Produces:
  - `tokenizer::tokenize(text: &str) -> Vec<Token>` (`Token { text: String, punctuation: PunctuationKind, char_len: usize }`)
  - `pacer::clamp_wpm(wpm: u32) -> u32`, `pacer::base_delay_ms(wpm: u32) -> u64`, `PacingConfig`
  - `session::ReaderState` (`Idle`, `Countdown { remaining: u8 }`, `Playing`, `Paused`, `Finished`)
  - `session::WordFrame { word, left, focal, right, index, total, effective_wpm, delay_ms, state }`
  - `session::SpeedSample { word_index: usize, wpm: u32 }`
  - `session::ReaderSession` (`start`, `tick_countdown`, `next_word`, `pause`, `resume`, `stop`, `set_wpm`, `step_word`, `snapshot`)
  - `storage::Storage::new(data_dir: PathBuf)` (`load_config`, `save_preferences`, `save_to_history`, `load_history_text`, `delete_history_item`)
  - `service::AppService::new(data_dir: PathBuf)` (single facade used by both `src-tauri` and `rsvp_ipc_bridge`)

- [ ] **Step 1: Write failing unit tests in `tokenizer.rs`, `pacer.rs`, `session.rs`, `storage.rs`**
  Cover: whitespace/empty/single-word tokenization, WPM clamping (`0 -> 50`, `2000 -> 1500`, `260 -> 260`), countdown -> playing -> pause -> `set_wpm` while paused (must stay `Paused`!) -> resume -> stop during countdown -> finished, corrupt `config.json` fallback, missing library `.txt` recovery, SHA-256 deduplication, history trim > 10 deletes orphan `.txt`.
- [ ] **Step 2: Run tests to verify failure**
  Run: `cargo test -p rsvp-core`
  Expected: FAIL (unimplemented modules).
- [ ] **Step 3: Implement `tokenizer.rs`, `pacer.rs`, `session.rs`, `storage.rs`, `service.rs`, and `lib.rs`**
  Use atomic temp-file + rename writes in `storage.rs` so `config.json` is never half-written. Ensure `stop_session` saves progress exactly once.
- [ ] **Step 4: Write Tier 2 integration tests in `crates/rsvp-core/tests/integration_tests.rs`**
  Test full `AppService` persistence + reading lifecycle in an isolated temp directory (start -> advance -> pause -> resume -> adjust WPM while paused -> stop -> reload from history at exact saved index -> finish -> delete history item).
- [ ] **Step 5: Run unit + integration tests**
  Run: `cargo test -p rsvp-core`
  Expected: All unit and integration tests PASS.
- [ ] **Step 6: Commit**
  ```bash
  git add crates/rsvp-core
  git commit -m "feat(core): implement baseline rsvp-core domain, storage, and bug-free state machine"
  ```

---

### Task 3: Thin Tauri v2 Shell (`src-tauri`) & Stdio E2E Bridge (`rsvp_ipc_bridge`)

**Files:**
- Create: `crates/rsvp-core/src/bin/rsvp_ipc_bridge.rs`
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`
- Test: `crates/rsvp-core/tests/bridge_tests.rs`

**Interfaces:**
- Consumes: `rsvp_core::AppService`
- Produces:
  - IPC command set (identical JSON payloads in both Tauri commands and `rsvp_ipc_bridge`): `load_config`, `save_preferences`, `load_history_text`, `delete_history_item`, `start_session`, `tick_countdown`, `next_word`, `pause_session`, `resume_session`, `stop_session`, `set_wpm`, `step_word`, `get_snapshot`.

- [ ] **Step 1: Write failing integration test for `rsvp_ipc_bridge` in `crates/rsvp-core/tests/bridge_tests.rs`**
  Spawn the compiled binary with a temp `RSVP_DATA_DIR`, send JSON-line commands (`load_config`, `start_session`, `tick_countdown`, `next_word`, `pause_session`, `set_wpm`, `stop_session`), assert valid JSON responses and persisted history.
- [ ] **Step 2: Implement `rsvp_ipc_bridge.rs` and `src-tauri/src/commands.rs` + `src-tauri/src/lib.rs`**
  Register all commands in `tauri::Builder::default().manage(AppState(Mutex::new(AppService::new(app_data_dir))))`.
- [ ] **Step 3: Run bridge & core tests**
  Run: `cargo test -p rsvp-core`
  Expected: All tests PASS.
- [ ] **Step 4: Commit**
  ```bash
  git add crates/rsvp-core src-tauri
  git commit -m "feat(tauri): add Tauri v2 command layer and rsvp_ipc_bridge for E2E testing"
  ```

---

### Task 4: Baseline Dark-Mode Vanilla Frontend (`src/`) + Baseline Full-App E2E Tests

**Files:**
- Create: `src/index.html`
- Create: `src/styles/main.css`
- Create: `src/js/api.js`
- Create: `src/js/reader.js`
- Create: `src/js/app.js`
- Test: `tests/unit/reader_helpers.test.js`
- Test: `tests/e2e/app.e2e.test.js`

**Interfaces:**
- Consumes: IPC commands from Task 3 via `api.js` (`invoke(cmd, args)`).
- Produces: Complete dark-mode Settings/Library screen and Reader screen with synced Pause/Resume button, synced WPM slider, generation-token timer cancellation, progress bar, and keyboard shortcuts (`Space`, `ArrowLeft`, `ArrowRight`, `ArrowUp`, `ArrowDown`, `Escape`).

- [ ] **Step 1: Write Tier 1 JS unit tests (`tests/unit/reader_helpers.test.js`)**
  Test WPM input sanitization, progress percentage formatting, and timer generation-token guard (verifying a stale tick after pause/stop is ignored).
- [ ] **Step 2: Implement `src/index.html`, `src/styles/main.css`, `src/js/api.js`, `src/js/reader.js`, `src/js/app.js`**
  OLED dark theme (`#0d0f12` canvas, `#161a20` surfaces, `#e6edf3` text, `#3b82f6` primary accent, `#ff4d4f` focal/danger accent), responsive layout for desktop and mobile viewports.
- [ ] **Step 3: Write Tier 3 Full-App E2E test (`tests/e2e/app.e2e.test.js`)**
  Load real `src/index.html` in `happy-dom`, inject a transport talking to the real compiled `rsvp_ipc_bridge` binary in a temp dir, and verify: paste text -> start -> countdown -> words advance -> pause updates button text to `"Resume"` -> moving slider while paused updates WPM label without resuming -> resume -> stop saves progress -> history item appears and reloads saved text & index.
- [ ] **Step 4: Run all 3 test tiers**
  Run: `cargo test -p rsvp-core && npm test`
  Expected: All Rust unit/integration + JS unit + Full-App E2E tests PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add src tests
  git commit -m "feat(ui): build dark-mode vanilla frontend and full-app E2E test suite"
  ```

---

### Task 5: README Features in Rust Core (ORP Anchoring, Logarithmic Soft Start, Punctuation Pacing) + Tests

**Files:**
- Create: `crates/rsvp-core/src/orp.rs`
- Modify: `crates/rsvp-core/src/pacer.rs`
- Modify: `crates/rsvp-core/src/session.rs`
- Modify: `crates/rsvp-core/src/storage.rs`
- Modify: `crates/rsvp-core/src/lib.rs`
- Test: `crates/rsvp-core/tests/integration_tests.rs`

**Interfaces:**
- Produces:
  - `orp::split_orp(word: &str) -> OrpParts { left: String, focal: String, right: String }` (Unicode char-safe; index table: len 1 -> 0, 2..=5 -> 1, 6..=9 -> 2, 10..=13 -> 3, 14+ -> 4).
  - `pacer::effective_wpm(target_wpm: u32, words_since_start: usize, cfg: &PacingConfig) -> u32` (logarithmic ramp `start_ratio + (1 - start_ratio) * ln(1 + n) / ln(1 + ramp_words)`, defaults `start_ratio = 0.40`, `ramp_words = 15`).
  - `pacer::word_delay_ms(token: &Token, effective_wpm: u32, cfg: &PacingConfig) -> u64` (`.!?` -> `2.0x`, `;:` -> `1.5x`, `,—` -> `1.3x`, `char_len >= 9` -> `1.15x`).
  - `UserPreferences { wpm, orp_enabled, soft_start_enabled, punctuation_pacing_enabled, soft_start_words }`.

- [ ] **Step 1: Write failing unit & integration tests for ORP (ASCII + Unicode `"café"`/`"naïve"`), logarithmic soft start (monotonic ramp from 40% to 100%, resets gently on resume), punctuation pacing multipliers, and speed-sample recording**
- [ ] **Step 2: Run tests to verify failure**
  Run: `cargo test -p rsvp-core`
  Expected: FAIL.
- [ ] **Step 3: Implement `orp.rs`, extend `pacer.rs`, `session.rs`, `storage.rs`, and wire preferences through `service.rs` & `commands.rs`**
- [ ] **Step 4: Run Rust unit + integration tests**
  Run: `cargo test -p rsvp-core`
  Expected: All tests PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/rsvp-core src-tauri
  git commit -m "feat(core): add ORP visual anchoring, logarithmic soft start, and punctuation pacing"
  ```

---

### Task 6: Frontend ORP Centered Lettering, Feature Toggles & SVG Speed Chart + E2E Tests

**Files:**
- Create: `src/js/chart.js`
- Modify: `src/index.html`
- Modify: `src/styles/main.css`
- Modify: `src/js/reader.js`
- Modify: `src/js/app.js`
- Test: `tests/unit/chart.test.js`
- Test: `tests/e2e/app.e2e.test.js`

**Interfaces:**
- Produces:
  - `chart::renderSpeedChart(svgElement, samples, targetWpm)` — renders dark-mode inline SVG polyline + area fill + target WPM guide line.
  - Fixed-center 3-column ORP reader display (`grid-template-columns: 1fr auto 1fr`) with red focal letter (`#ff4d4f`) and top/bottom vertical alignment ticks.
  - Settings toggles for ORP Anchoring, Soft Start, and Punctuation Pacing (persisted in `config.json`).

- [ ] **Step 1: Write failing unit test `tests/unit/chart.test.js`**
  Verify SVG path/polyline coordinates for empty, single-point, and soft-start ramp samples.
- [ ] **Step 2: Implement `src/js/chart.js`, update `src/index.html`, `src/styles/main.css`, `src/js/reader.js`, and `src/js/app.js`**
- [ ] **Step 3: Expand `tests/e2e/app.e2e.test.js`**
  Verify ORP renders distinct `left` / red `focal` / `right` spans, soft start ramps effective WPM upward across opening words, punctuation words yield longer delays, and the SVG speed chart renders data points.
- [ ] **Step 4: Run full 3-tier test suite**
  Run: `cargo test -p rsvp-core && npm test`
  Expected: All Rust unit/integration + JS unit + Full-App E2E tests PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add src tests
  git commit -m "feat(ui): add centered ORP focal display, feature toggles, and live SVG speed chart"
  ```

---

### Task 7: Dependencies Directory, Install Scripts, Root Launchers, Docs & Final Verification

**Files:**
- Create: `dependencies/requirements.txt`
- Create: `dependencies/install_linux.sh`
- Create: `dependencies/install_windows.bat`
- Create: `Launch_UltraSpeedReader.sh` (portable relative-path Linux launcher, no lingering terminal)
- Create: `Launch_UltraSpeedReader.vbs` (portable relative-path Windows no-terminal launcher)
- Modify: `README.md`

**Interfaces:**
- Produces:
  - Plain-text `dependencies/requirements.txt` documenting Rust, Cargo, and OS webview packages (Linux Arch/Debian/Fedora + Windows WebView2/MSVC).
  - `dependencies/install_linux.sh` & `dependencies/install_windows.bat` that check prerequisites (printing exact install commands if missing), build the release binary, and ensure the root no-terminal launchers exist and are executable.

- [ ] **Step 1: Create `dependencies/requirements.txt`, `dependencies/install_linux.sh` (`chmod +x`), `dependencies/install_windows.bat`, and portable root launchers (`Launch_UltraSpeedReader.sh`, `Launch_UltraSpeedReader.vbs`)**
  Verify bash syntax with `bash -n dependencies/install_linux.sh Launch_UltraSpeedReader.sh`.
- [ ] **Step 2: Update `README.md`**
  Document features, architecture, keyboard shortcuts, setup via `dependencies/`, testing commands, and mobile `.aab`/`.ipa` build notes.
- [ ] **Step 3: Run privacy audit & full verification**
  Check `git grep` for any local paths/usernames, run `cargo test -p rsvp-core && npm test`, and check native `src-tauri` build status.
- [ ] **Step 4: Commit**
  ```bash
  git add dependencies Launch_UltraSpeedReader.sh Launch_UltraSpeedReader.vbs README.md
  git commit -m "docs(setup): add dependencies, cross-platform install scripts, root launchers, and updated README"
  ```
