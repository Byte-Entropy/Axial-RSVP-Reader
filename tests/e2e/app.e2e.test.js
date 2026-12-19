import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn, execFileSync } from "node:child_process";
import readline from "node:readline";
import { Window } from "happy-dom";

globalThis.__RSVP_TEST_MODE__ = true;

import { setTransport } from "../../src/js/api.js";
import { initApp } from "../../src/js/app.js";

const REPO_ROOT = path.resolve(import.meta.dirname, "../..");
const INDEX_HTML_PATH = path.join(REPO_ROOT, "src/index.html");

function buildBridgeBinary() {
  execFileSync("cargo", ["build", "-p", "rsvp-core", "--bin", "rsvp_ipc_bridge"], {
    cwd: REPO_ROOT,
    stdio: "pipe",
  });
  const ext = process.platform === "win32" ? ".exe" : "";
  return path.join(REPO_ROOT, "target/debug", `rsvp_ipc_bridge${ext}`);
}

function createRustBridgeTransport(binPath, dataDir) {
  const child = spawn(binPath, [], {
    env: { ...process.env, RSVP_DATA_DIR: dataDir },
    stdio: ["pipe", "pipe", "pipe"],
  });

  const rl = readline.createInterface({ input: child.stdout });
  const pending = [];

  rl.on("line", (line) => {
    const next = pending.shift();
    if (!next) return;
    try {
      const resp = JSON.parse(line);
      if (resp.ok) {
        next.resolve(resp.data);
      } else {
        next.reject(new Error(resp.error));
      }
    } catch (err) {
      next.reject(err);
    }
  });

  const invoke = (cmd, args = {}) =>
    new Promise((resolve, reject) => {
      pending.push({ resolve, reject });
      child.stdin.write(JSON.stringify({ cmd, args }) + "\n");
    });

  const close = () => {
    rl.close();
    child.stdin.end();
    child.kill();
  };

  return { invoke, close };
}

async function waitFor(predicate, timeoutMs = 2000, intervalMs = 15) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (predicate()) return;
    await new Promise((r) => setTimeout(r, intervalMs));
  }
  throw new Error("Timed out waiting for condition");
}

test("full-app E2E: dark-mode UI + real Rust rsvp-core bridge", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "rsvp-e2e-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 15 });
  await app.ready;

  try {
    const doc = win.document;
    const userInput = doc.getElementById("user-input");
    const wpmInput = doc.getElementById("wpm-input");
    const startBtn = doc.getElementById("start-btn");
    const pauseBtn = doc.getElementById("pause-btn");
    const stopBtn = doc.getElementById("stop-btn");
    const readerSlider = doc.getElementById("reader-wpm-slider");
    const readerWpmValue = doc.getElementById("reader-wpm-value");
    const settingsScreen = doc.getElementById("settings-screen");
    const readerScreen = doc.getElementById("reader-screen");
    const wordFocal = doc.getElementById("word-focal");
    const getState = () => readerScreen.getAttribute("data-state");

    // 1. Empty text shows validation error and stays on settings screen
    userInput.value = "   ";
    startBtn.click();
    assert.ok(settingsScreen.classList.contains("active"));
    assert.ok(!doc.getElementById("form-error").classList.contains("hidden"));

    // 2. Paste text, set WPM to 600 (100ms/word), start reading
    const sampleText = "Reading rapidly, smoothly; effortlessly. Every single word stays centered!";
    userInput.value = sampleText;
    wpmInput.value = "600";
    startBtn.click();

    await waitFor(() => readerScreen.classList.contains("active"));
    assert.equal(readerWpmValue.textContent, "600 WPM");

    // Wait for countdown to finish and at least one word to render with ORP anchoring
    await waitFor(() => getState() === "playing");
    await waitFor(() => doc.getElementById("word-display").classList.contains("orp-mode"));
    assert.equal(doc.getElementById("word-focal").textContent.length, 1);

    // Speed chart SVG must render polyline with soft-start sample(s)
    await waitFor(() => doc.querySelector("#speed-chart-svg polyline.speed-line") !== null);
    const liveBadge = doc.getElementById("live-wpm-badge").textContent;
    assert.ok(liveBadge.endsWith("WPM"));

    // 3. Pause updates button text to Resume (fixing legacy Kivy bug) and renders clickable preview words
    pauseBtn.click();
    await waitFor(() => getState() === "paused");
    assert.equal(pauseBtn.textContent, "Resume");
    const previewBtns = doc.querySelectorAll("#paused-sentence-preview .preview-word");
    assert.ok(previewBtns.length >= 2, "expected clickable words in paused preview");

    // Clicking a word in the paused preview jumps directly to that word with ORP active
    const targetWordBtn = previewBtns[previewBtns.length - 1];
    const targetWordText = targetWordBtn.textContent;
    targetWordBtn.click();
    await waitFor(() => {
      const cur = doc.querySelector("#paused-sentence-preview .preview-word.is-current");
      return cur && cur.textContent === targetWordText;
    });
    assert.ok(doc.getElementById("word-display").classList.contains("orp-mode"));

    const wordWhenPaused = wordFocal.textContent;

    // 4. Adjust speed slider while paused -> updates WPM readout WITHOUT resuming
    readerSlider.value = "750";
    readerSlider.dispatchEvent(new win.Event("input"));
    await waitFor(() => readerWpmValue.textContent === "750 WPM");
    await new Promise((r) => setTimeout(r, 150));
    assert.equal(getState(), "paused");
    assert.equal(wordFocal.textContent, wordWhenPaused);

    // 5. Resume updates button text back to Pause
    pauseBtn.click();
    await waitFor(() => getState() === "playing");
    assert.equal(pauseBtn.textContent, "Pause");

    // 6. Stop returns to settings and persists history entry
    stopBtn.click();
    await waitFor(() => settingsScreen.classList.contains("active"));
    await waitFor(() => doc.querySelectorAll("#history-list .history-item").length === 1);

    // 7. Clear input, click history item -> restores saved text & WPM
    userInput.value = "";
    doc.querySelector("#history-list .history-load-btn").click();
    await waitFor(() => userInput.value === sampleText);
    assert.equal(wpmInput.value, "750");
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: stepping back from Finished transitions UI to Paused and allows Resume", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "rsvp-e2e-finish-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;
    doc.getElementById("user-input").value = "Alpha beta";
    doc.getElementById("wpm-input").value = "1200";
    doc.getElementById("start-btn").click();

    await waitFor(() => doc.getElementById("reader-screen").getAttribute("data-state") === "finished", 3000);

    // Step back from Finished -> must transition UI to Paused with Resume button
    doc.getElementById("step-back-btn").click();
    await waitFor(() => doc.getElementById("reader-screen").getAttribute("data-state") === "paused");
    assert.equal(doc.getElementById("pause-btn").textContent, "Resume");

    // Clicking Resume must resume reading and finish again
    doc.getElementById("pause-btn").click();
    await waitFor(() => doc.getElementById("pause-btn").textContent === "Pause");
    await waitFor(() => doc.getElementById("reader-screen").getAttribute("data-state") === "finished", 3000);
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: stopping while pause_session is in flight does not overwrite Idle back to Paused", async () => {
  let resolvePause;
  const delayedPause = new Promise((r) => {
    resolvePause = r;
  });

  setTransport(async (cmd) => {
    if (cmd === "load_config") {
      return {
        preferences: { wpm: 300, orp_enabled: true, soft_start_enabled: false, punctuation_pacing_enabled: false, soft_start_words: 15 },
        history: [],
      };
    }
    if (cmd === "save_preferences") return {};
    if (cmd === "start_session") {
      return {
        state: { kind: "playing" },
        index: 0,
        total: 5,
        target_wpm: 300,
        effective_wpm: 300,
        current_word: "Hello",
        speed_samples: [],
      };
    }
    if (cmd === "next_word") {
      return {
        word: "Hello",
        left: "H",
        focal: "e",
        right: "llo",
        index: 0,
        total: 5,
        effective_wpm: 300,
        delay_ms: 500,
        state: { kind: "playing" },
      };
    }
    if (cmd === "pause_session") {
      await delayedPause;
      return {
        state: { kind: "paused" },
        index: 1,
        total: 5,
        target_wpm: 300,
        effective_wpm: 300,
        current_word: "world",
        speed_samples: [],
      };
    }
    if (cmd === "stop_session") {
      return {
        state: { kind: "idle" },
        index: 1,
        total: 5,
        target_wpm: 300,
        effective_wpm: 300,
        current_word: "world",
        speed_samples: [],
      };
    }
    return {};
  });

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;
    doc.getElementById("user-input").value = "Hello world test";
    doc.getElementById("start-btn").click();
    await waitFor(() => doc.getElementById("reader-screen").classList.contains("active"));

    // Click Pause (in-flight), then immediately click Stop
    doc.getElementById("pause-btn").click();
    doc.getElementById("stop-btn").click();
    await waitFor(() => doc.getElementById("settings-screen").classList.contains("active"));

    // Now the delayed pause_session resolves — reader state must NOT flip back to "paused"
    resolvePause();
    await new Promise((r) => setTimeout(r, 30));
    assert.notEqual(doc.getElementById("reader-screen").getAttribute("data-state"), "paused");
  } finally {
    app.destroy();
    win.close();
  }
});

test("E2E: theme toggle, graph hide/show, and theatre mode activation/deactivation", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "rsvp-e2e-theme-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;

    // 1. Dark theme by default; toggling switches to light and persists (crisp SVG + text label)
    assert.equal(doc.documentElement.getAttribute("data-theme"), "dark");
    assert.equal(doc.getElementById("theme-toggle-btn").textContent.trim(), "Light");
    assert.ok(doc.getElementById("theme-toggle-btn").querySelector("svg"));
    doc.getElementById("theme-toggle-btn").click();
    assert.equal(doc.documentElement.getAttribute("data-theme"), "light");
    assert.equal(doc.getElementById("theme-toggle-btn").textContent.trim(), "Dark");
    assert.ok(doc.getElementById("theme-toggle-btn").querySelector("svg"));

    // 2. Toggle graph hidden -> hides #speed-chart-body and updates aria-expanded
    const chartBtn = doc.getElementById("toggle-chart-btn");
    const chartBody = doc.getElementById("speed-chart-body");
    assert.ok(!chartBody.classList.contains("hidden"));
    chartBtn.click();
    assert.ok(chartBody.classList.contains("hidden"));
    assert.equal(chartBtn.getAttribute("aria-expanded"), "false");
    assert.equal(chartBtn.textContent, "Show Graph");

    // 3. Start reading -> theatre mode activates when live, deactivates on Pause & Stop
    assert.ok(!doc.body.classList.contains("theatre-active"));
    doc.getElementById("user-input").value = "One two three four five six seven eight";
    doc.getElementById("wpm-input").value = "500";
    doc.getElementById("start-btn").click();

    await waitFor(() => doc.getElementById("reader-screen").getAttribute("data-state") === "playing");
    assert.ok(doc.body.classList.contains("theatre-active"), "expected theatre-active while live");

    doc.getElementById("pause-btn").click();
    await waitFor(() => doc.getElementById("reader-screen").getAttribute("data-state") === "paused");
    assert.ok(!doc.body.classList.contains("theatre-active"), "expected theatre-active off when paused");

    // 4. Verify persisted theme & show_speed_chart in real Rust storage
    const cfg = await bridge.invoke("load_config");
    assert.equal(cfg.preferences.theme, "light");
    assert.equal(cfg.preferences.show_speed_chart, false);
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: per-mode WPM memory and session completion summary card", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "rsvp-e2e-summary-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;
    const wpmInput = doc.getElementById("wpm-input");
    const noiseToggle = doc.getElementById("toggle-noise-filter");

    // 1. Set Standard Mode WPM to 600
    wpmInput.value = "600";
    wpmInput.dispatchEvent(new win.Event("input"));

    // 2. Switch to Scientific Mode and set its WPM to 380
    noiseToggle.checked = true;
    noiseToggle.dispatchEvent(new win.Event("change"));
    wpmInput.value = "380";
    wpmInput.dispatchEvent(new win.Event("input"));

    // 3. Switch back to Standard Mode -> restores 600 automatically!
    noiseToggle.checked = false;
    noiseToggle.dispatchEvent(new win.Event("change"));
    assert.equal(wpmInput.value, "600");

    // 4. Switch back to Scientific Mode -> restores 380 automatically!
    noiseToggle.checked = true;
    noiseToggle.dispatchEvent(new win.Event("change"));
    assert.equal(wpmInput.value, "380");

    // 5. Complete a short session -> displays completion summary card with stats
    doc.getElementById("user-input").value = "One two three";
    doc.getElementById("countdown-select").value = "0";
    wpmInput.value = "1200";
    wpmInput.dispatchEvent(new win.Event("input"));
    doc.getElementById("start-btn").click();

    await waitFor(
      () => doc.getElementById("reader-screen").getAttribute("data-state") === "finished",
      3000
    );
    const summaryCard = doc.getElementById("summary-card");
    assert.ok(!summaryCard.classList.contains("hidden"), "expected summary card visible");
    assert.equal(doc.getElementById("stat-words").textContent, "3");
    assert.ok(Number(doc.getElementById("stat-avg-wpm").textContent) > 0);
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: reorderable reader panel layout, TOC outline (G), and quote bookmarking (B)", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "rsvp-e2e-layout-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;

    // 1. Reorder button starts hidden on Settings screen and appears once reading starts
    assert.ok(doc.getElementById("edit-layout-btn").classList.contains("hidden"));

    // 2. Start reading a multi-section document with 0s countdown
    doc.getElementById("user-input").value =
      "# 1. Intro\nFirst key sentence here.\n\n# 2. Results\nSecond key sentence follows.";
    doc.getElementById("countdown-select").value = "0";
    doc.getElementById("start-btn").click();

    await waitFor(() => doc.getElementById("reader-screen").getAttribute("data-state") === "playing");
    assert.ok(!doc.getElementById("edit-layout-btn").classList.contains("hidden"));

    // 3. Open runtime Reorder Layout modal inside Reader view, reorder "controls" above "stage", uncross "outline", toggle "chart"
    doc.getElementById("edit-layout-btn").click();
    assert.ok(!doc.getElementById("layout-modal").classList.contains("hidden"));
    const controlsRow = doc.querySelector('#layout-order-list [data-panel-id="controls"]');
    assert.ok(controlsRow, "expected controls layout row");
    controlsRow.dispatchEvent(new win.KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    // Default order is ["outline", "stage", "controls", "chart", "bookmarks"]
    // Moving controls up 1 puts it at index 1 (above stage at index 2)
    assert.equal(doc.querySelector('#reader-screen [data-panel-id="controls"]').style.order, "1");
    assert.equal(doc.querySelector('#reader-screen [data-panel-id="stage"]').style.order, "2");

    // Outline & chart start crossed out (hidden); clicking their eye toggle uncrosses & unhides them
    assert.ok(doc.getElementById("outline-card").classList.contains("panel-hidden"));
    assert.ok(doc.querySelector('#reader-screen [data-panel-id="chart"]').classList.contains("panel-hidden"));
    const outlineRow = doc.querySelector('#layout-order-list [data-panel-id="outline"]');
    assert.ok(outlineRow.classList.contains("is-crossed"));
    outlineRow.querySelector(".layout-eye-btn").click();
    assert.ok(!doc.getElementById("outline-card").classList.contains("panel-hidden"));

    const chartRow = doc.querySelector('#layout-order-list [data-panel-id="chart"]');
    assert.ok(chartRow.classList.contains("is-crossed"));
    chartRow.querySelector(".layout-eye-btn").click();
    assert.ok(!doc.querySelector('#reader-screen [data-panel-id="chart"]').classList.contains("panel-hidden"));
    doc.querySelector('#layout-order-list [data-panel-id="chart"] .layout-eye-btn').click();
    assert.ok(doc.querySelector('#reader-screen [data-panel-id="chart"]').classList.contains("panel-hidden"));
    doc.getElementById("layout-close-btn").click();
    // Progress bar renders section mark(s) for multi-section doc
    assert.ok(doc.querySelectorAll("#progress-marks .progress-section-mark").length >= 1);

    // 3. Press B to bookmark current sentence -> appears in Bookmarks panel
    doc.dispatchEvent(new win.KeyboardEvent("keydown", { key: "b", bubbles: true }));
    await waitFor(() => doc.querySelectorAll("#bookmarks-list .history-item").length === 1);

    // 4. Press G to open Section Outline TOC modal -> shows both sections
    doc.dispatchEvent(new win.KeyboardEvent("keydown", { key: "g", bubbles: true }));
    await waitFor(() => !doc.getElementById("toc-modal").classList.contains("hidden"));
    assert.equal(doc.querySelectorAll("#toc-list .toc-item-btn").length, 2);

    // 5. Verify layout order & hidden panels persisted in Rust storage
    const cfg = await bridge.invoke("load_config");
    assert.equal(cfg.preferences.reader_panel_order[1], "controls");
    assert.equal(cfg.preferences.reader_panel_order[2], "stage");
    assert.ok(cfg.preferences.hidden_reader_panels.includes("chart"));
    assert.ok(!cfg.preferences.hidden_reader_panels.includes("outline"));
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: Books view switcher (arrow, Alt+Arrow, swipe), cached chapter reading, Help & Tour", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "rsvp-e2e-books-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;
    const settingsScreen = doc.getElementById("settings-screen");
    const booksScreen = doc.getElementById("books-screen");
    const readerScreen = doc.getElementById("reader-screen");
    const arrowBtn = doc.getElementById("view-switch-arrow-btn");

    // 1. Starts on Quick Read; clicking directional arrow switches cleanly to Books
    assert.ok(settingsScreen.classList.contains("active"));
    assert.ok(!booksScreen.classList.contains("active"));
    arrowBtn.click();
    assert.ok(booksScreen.classList.contains("active"));
    assert.ok(!settingsScreen.classList.contains("active"));
    assert.equal(doc.getElementById("view-arrow-glyph").textContent, "←");

    // Alt+ArrowLeft switches back to Quick Read; Alt+ArrowRight returns to Books
    doc.dispatchEvent(new win.KeyboardEvent("keydown", { code: "ArrowLeft", altKey: true, bubbles: true }));
    assert.ok(settingsScreen.classList.contains("active"));
    doc.dispatchEvent(new win.KeyboardEvent("keydown", { code: "ArrowRight", altKey: true, bubbles: true }));
    assert.ok(booksScreen.classList.contains("active"));

    // 2. Import a multi-chapter book via base64 bridge and refresh shelf
    const bookText =
      "Chapter 1\nDon't Panic is written in large friendly letters.\n\nChapter 2\nAlways know where your towel is kept.";
    const indexed = await bridge.invoke("import_book_b64", {
      filename: "hitchhikers_guide.txt",
      bytes_b64: Buffer.from(bookText, "utf-8").toString("base64"),
    });
    assert.equal(indexed.chapters.length, 2);

    // Switch Quick Read -> Books triggers catalog refresh and displays the book card
    doc.getElementById("tab-quick-btn").click();
    doc.getElementById("tab-books-btn").click();
    await waitFor(() => doc.querySelectorAll("#books-list .book-card").length === 1);
    assert.equal(doc.getElementById("books-tab-count").textContent, "1");

    // Open Chapter Inspector and verify both chapters appear
    doc.querySelector("#books-list .book-chapters-btn").click();
    await waitFor(() => !doc.getElementById("book-detail-card").classList.contains("hidden"));
    assert.equal(doc.querySelectorAll("#book-chapters-list .chapter-item-btn").length, 2);

    // Set 0s countdown and launch Chapter 1 directly from the chapter list
    doc.getElementById("countdown-select").value = "0";
    doc.querySelectorAll("#book-chapters-list .chapter-item-btn")[0].click();
    await waitFor(() => readerScreen.classList.contains("active"));
    assert.ok(doc.getElementById("home-view-switcher").classList.contains("hidden"));
    assert.ok(!doc.getElementById("book-reader-bar").classList.contains("hidden"));
    assert.equal(doc.getElementById("book-reader-chapter-badge").textContent, "CH 1 / 2");

    // Jump to Next Chapter via reader book bar button
    doc.getElementById("book-next-ch-btn").click();
    await waitFor(() => doc.getElementById("book-reader-chapter-badge").textContent === "CH 2 / 2");

    // Stop returns directly to the Books shelf (not Quick Read) with updated chapter progress
    doc.getElementById("stop-btn").click();
    await waitFor(() => booksScreen.classList.contains("active"));
    assert.ok(!doc.getElementById("home-view-switcher").classList.contains("hidden"));

    // 3. Help modal documents Books view & chapter shortcuts, and Quick Tour includes Books step
    doc.getElementById("shortcuts-btn").click();
    const shortcutsText = doc.getElementById("shortcuts-modal").textContent;
    assert.ok(shortcutsText.includes("Quick Read ↔ Books"));
    assert.ok(shortcutsText.includes("Prev / Next book chapter"));

    doc.getElementById("start-tour-btn").click();
    assert.ok(!doc.getElementById("tour-overlay").classList.contains("hidden"));
    doc.getElementById("tour-next-btn").click();
    assert.equal(doc.getElementById("tour-title").textContent, "Books & Long Documents");
    doc.getElementById("tour-skip-btn").click();
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: full-book search jumps to chapter/word and book-wide bookmarks aggregate across chapters", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "axial-book-search-e2e-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;
    const bookText =
      "Chapter 1\nArthur Dent woke up on Thursday morning.\n\nChapter 2\nFord Prefect carried a Sub-Etha Sens-O-Matic device.";
    const indexed = await bridge.invoke("import_book_b64", {
      filename: "guide_search.txt",
      bytes_b64: Buffer.from(bookText, "utf-8").toString("base64"),
    });
    assert.equal(indexed.chapters.length, 2);

    // Open Books view and inspect the book
    doc.getElementById("tab-books-btn").click();
    await waitFor(() => doc.querySelectorAll("#books-list .book-card").length === 1);
    doc.querySelector("#books-list .book-chapters-btn").click();
    await waitFor(() => !doc.getElementById("book-detail-card").classList.contains("hidden"));

    // Run full-book search for a phrase in Chapter 2
    doc.getElementById("countdown-select").value = "0";
    doc.getElementById("book-fullsearch-input").value = "Sens-O-Matic";
    doc.getElementById("book-fullsearch-btn").click();
    await waitFor(() => doc.querySelectorAll("#book-search-results .book-search-hit-btn").length === 1);

    // Clicking the search hit opens Chapter 2 directly in the reader
    doc.querySelector("#book-search-results .book-search-hit-btn").click();
    await waitFor(() => doc.getElementById("reader-screen").classList.contains("active"));
    assert.equal(doc.getElementById("book-reader-chapter-badge").textContent, "CH 2 / 2");

    // Bookmark the current sentence in Chapter 2, then return to Books
    await waitFor(() => doc.getElementById("word-display").textContent.trim().length > 0);
    doc.getElementById("pause-btn").click();
    await waitFor(() => doc.getElementById("reader-screen").dataset.state === "paused");
    doc.getElementById("bookmark-btn").click();
    await waitFor(() => doc.getElementById("bookmarks-count").textContent.includes("1"));

    doc.getElementById("stop-btn").click();
    await waitFor(() => doc.getElementById("books-screen").classList.contains("active"));

    // Open Bookmarks tab in Book Inspector -> shows Chapter 2 bookmark
    doc.getElementById("book-tab-bookmarks").click();
    await waitFor(() => doc.querySelectorAll("#book-bookmarks-list .book-bookmark-row").length === 1);
    assert.equal(doc.getElementById("book-bookmarks-count").textContent, "1");
    assert.ok(doc.getElementById("book-bookmarks-list").textContent.includes("CH 2"));
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: Hold-to-Brake (Shift) halves speed and Smooth Chapter Auto-Roll advances to next chapter", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "axial-brake-autoroll-e2e-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10, autoRollDelayMs: 60 });
  await app.ready;

  try {
    const doc = win.document;
    // Configure fast reading + 0s countdown + Auto-Roll + Adaptive Cruise
    doc.getElementById("countdown-select").value = "0";
    doc.getElementById("wpm-input").value = "600";
    doc.getElementById("toggle-auto-roll").checked = true;
    doc.getElementById("toggle-adaptive-cruise").checked = true;
    doc.getElementById("toggle-edge-tap").checked = true;

    // 1. Test Hold-to-Brake (Shift keydown -> BRAKE at 300 WPM, keyup -> restores 600 WPM)
    doc.getElementById("user-input").value = Array.from({ length: 40 }, (_, i) => `word${i}`).join(" ");
    doc.getElementById("start-btn").click();
    await waitFor(() => doc.getElementById("reader-screen").dataset.state === "playing");
    await waitFor(() => doc.getElementById("word-display").textContent.trim().length > 0);

    doc.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Shift", bubbles: true }));
    await waitFor(() => doc.getElementById("live-wpm-badge").textContent.includes("BRAKE"));
    assert.ok(doc.getElementById("live-wpm-badge").classList.contains("is-braking"));

    doc.dispatchEvent(new win.KeyboardEvent("keyup", { key: "Shift", bubbles: true }));
    await waitFor(() => !doc.getElementById("live-wpm-badge").classList.contains("is-braking"));

    doc.getElementById("stop-btn").click();
    await waitFor(() => doc.getElementById("settings-screen").classList.contains("active"));

    // 2. Test Smooth Chapter Auto-Roll (short Chapter 1 finishes -> automatically opens Chapter 2)
    const bookText = "Chapter 1\nOne two.\n\nChapter 2\nThree four five six seven eight nine ten.";
    const indexed = await bridge.invoke("import_book_b64", {
      filename: "autoroll_demo.txt",
      bytes_b64: Buffer.from(bookText, "utf-8").toString("base64"),
    });
    assert.equal(indexed.chapters.length, 2);

    doc.getElementById("tab-books-btn").click();
    await waitFor(() => doc.querySelectorAll("#books-list .book-card").length === 1);
    doc.querySelector("#books-list .book-chapters-btn").click();
    await waitFor(() => !doc.getElementById("book-detail-card").classList.contains("hidden"));

    doc.querySelectorAll("#book-chapters-list .chapter-item-btn")[0].click();
    await waitFor(() => doc.getElementById("book-reader-chapter-badge").textContent === "CH 1 / 2");

    // Chapter 1 finishes quickly and auto-rolls into Chapter 2!
    await waitFor(
      () => doc.getElementById("book-reader-chapter-badge").textContent === "CH 2 / 2",
      3500
    );
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: Share-to-Axial intent loads shared text into Quick Read and shared files into Books", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "axial-share-intent-e2e-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  setTransport(bridge.invoke);

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  const app = initApp(win.document, win, { countdownIntervalMs: 10 });
  await app.ready;

  try {
    const doc = win.document;
    // 1. Dispatch shared plain text intent -> populates Quick Read textarea
    win.dispatchEvent(
      new win.CustomEvent("axial-shared-intent", {
        detail: { text: "Shared paragraph from Android browser." },
      })
    );
    await waitFor(
      () => doc.getElementById("user-input").value === "Shared paragraph from Android browser."
    );
    assert.ok(doc.getElementById("settings-screen").classList.contains("active"));

    // 2. Dispatch shared book file intent -> switches to Books, indexes & opens inspector
    const sharedBook = "Chapter 1\nShared book opening.\n\nChapter 2\nSecond shared chapter.";
    win.dispatchEvent(
      new win.CustomEvent("axial-shared-intent", {
        detail: {
          filename: "shared_guide.txt",
          bytes_b64: Buffer.from(sharedBook, "utf-8").toString("base64"),
        },
      })
    );
    await waitFor(() => doc.getElementById("books-screen").classList.contains("active"));
    await waitFor(() => doc.querySelectorAll("#books-list .book-card").length === 1);
    await waitFor(() => !doc.getElementById("book-detail-card").classList.contains("hidden"));
    assert.equal(doc.querySelectorAll("#book-chapters-list .chapter-item-btn").length, 2);
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});

test("E2E: Run OCR uses in-app PDF.js + Tesseract.js fallback and hydrates chapter into compressed cache", async () => {
  const binPath = buildBridgeBinary();
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "axial-tesseract-e2e-"));
  const bridge = createRustBridgeTransport(binPath, tempDir);
  // Force get_ocr_status -> unavailable so the UI exercises the cross-platform in-app Tesseract.js path
  setTransport((cmd, args) => {
    if (cmd === "get_ocr_status") {
      return Promise.resolve({ available: false, engine: "none", note: "Using bundled WASM" });
    }
    return bridge.invoke(cmd, args);
  });

  const html = fs.readFileSync(INDEX_HTML_PATH, "utf-8");
  const win = new Window({ url: "http://localhost/" });
  win.document.write(html);

  let ocrCalls = 0;
  const mockPdfOcr = {
    async loadBookSourcePdf(bookId) {
      const chunk = await bridge.invoke("read_book_source_chunk", {
        book_id: bookId,
        offset: 0,
        max_bytes: 65536,
      });
      return Buffer.from(chunk.bytes_b64, "base64");
    },
    async recoverDigitalPdfBook() {
      return []; // Simulate true scanned PDF (no selectable text layer)
    },
    async extractOrOcrChapter(bookId, startPage, endPage, onProgress) {
      ocrCalls += 1;
      onProgress?.(`Tesseract OCR p.${startPage} (100%)`);
      return "Ford Prefect knew where his towel was at all times.";
    },
    clearCachedSource() {},
  };

  const app = initApp(win.document, win, { countdownIntervalMs: 10, pdfOcr: mockPdfOcr });
  await app.ready;

  try {
    const doc = win.document;
    // Build a valid 1-page blank PDF with exact xref byte offsets so Rust indexes it as needs_ocr: true
    const objs = [
      "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n",
      "2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n",
      "3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >> endobj\n",
      "4 0 obj << /Length 0 >> stream\n\nendstream endobj\n",
    ];
    let blankPdf = "%PDF-1.4\n";
    const offsets = [0];
    for (const o of objs) {
      offsets.push(Buffer.byteLength(blankPdf, "utf-8"));
      blankPdf += o;
    }
    const xrefPos = Buffer.byteLength(blankPdf, "utf-8");
    blankPdf += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
    for (let i = 1; i <= objs.length; i++) {
      blankPdf += `${String(offsets[i]).padStart(10, "0")} 00000 n \n`;
    }
    blankPdf += `trailer << /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xrefPos}\n%%EOF\n`;

    const indexed = await bridge.invoke("import_book_b64", {
      filename: "scanned_guide.pdf",
      bytes_b64: Buffer.from(blankPdf, "utf-8").toString("base64"),
    });
    assert.equal(indexed.chapters[0].needs_ocr, true);

    doc.getElementById("tab-books-btn").click();
    await waitFor(() => doc.querySelectorAll("#books-list .book-card").length === 1);
    doc.querySelector("#books-list .book-chapters-btn").click();
    await waitFor(() => doc.querySelectorAll("#book-chapters-list .chapter-ocr-btn").length === 1);

    // Tap "Run OCR" -> runs bundled Tesseract.js path and caches recovered text cleanly
    doc.querySelector("#book-chapters-list .chapter-ocr-btn").click();
    await waitFor(() => doc.querySelectorAll("#book-chapters-list .chapter-ocr-btn").length === 0);
    assert.equal(ocrCalls, 1);
    assert.ok(doc.getElementById("book-chapters-list").textContent.includes("Ford Prefect"));
    assert.ok(doc.getElementById("books-error").classList.contains("hidden"));
  } finally {
    app.destroy();
    bridge.close();
    win.close();
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
});
