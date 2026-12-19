import { invoke } from "./api.js";
import { renderSpeedChart } from "./chart.js";
import { createPdfOcrPipeline } from "./pdf_ocr.js";
import { createTimerGuard, formatProgress, sanitizeWpm } from "./reader.js";

export function initApp(doc = document, win = window, options = {}) {
  const countdownIntervalMs = options.countdownIntervalMs ?? 1000;
  const autoRollDelayMs = options.autoRollDelayMs ?? 2000;
  const pdfOcr = options.pdfOcr || createPdfOcrPipeline({ invoke, win, doc });
  const timerGuard = createTimerGuard(
    options.setTimeout ?? win.setTimeout.bind(win),
    options.clearTimeout ?? win.clearTimeout.bind(win)
  );

  const els = {
    shortcutsBtn: doc.getElementById("shortcuts-btn"),
    editLayoutBtn: doc.getElementById("edit-layout-btn"),
    optionsModalBtn: doc.getElementById("options-modal-btn"),
    setupOptionsBtn: doc.getElementById("setup-options-btn"),
    optionsModal: doc.getElementById("options-modal"),
    optionsCloseBtn: doc.getElementById("options-close-btn"),
    exportBackupBtn: doc.getElementById("export-backup-btn"),
    importBackupInput: doc.getElementById("import-backup-input"),
    backupStatus: doc.getElementById("backup-status"),
    themeToggleBtn: doc.getElementById("theme-toggle-btn"),
    homeViewSwitcher: doc.getElementById("home-view-switcher"),
    tabQuickBtn: doc.getElementById("tab-quick-btn"),
    tabBooksBtn: doc.getElementById("tab-books-btn"),
    booksTabCount: doc.getElementById("books-tab-count"),
    viewSwitchArrowBtn: doc.getElementById("view-switch-arrow-btn"),
    viewArrowLabel: doc.getElementById("view-arrow-label"),
    viewArrowGlyph: doc.getElementById("view-arrow-glyph"),
    settingsScreen: doc.getElementById("settings-screen"),
    booksScreen: doc.getElementById("books-screen"),
    booksDropZone: doc.getElementById("books-drop-zone"),
    booksCacheMeta: doc.getElementById("books-cache-meta"),
    bookFileInput: doc.getElementById("book-file-input"),
    bookIndexingBanner: doc.getElementById("book-indexing-banner"),
    bookIndexingText: doc.getElementById("book-indexing-text"),
    booksError: doc.getElementById("books-error"),
    bookSearchInput: doc.getElementById("book-search-input"),
    bookDetailCard: doc.getElementById("book-detail-card"),
    bookDetailTitle: doc.getElementById("book-detail-title"),
    bookDetailFormat: doc.getElementById("book-detail-format"),
    bookDetailMeta: doc.getElementById("book-detail-meta"),
    bookDetailCloseBtn: doc.getElementById("book-detail-close-btn"),
    bookDetailContinueBtn: doc.getElementById("book-detail-continue-btn"),
    chapterSearchInput: doc.getElementById("chapter-search-input"),
    bookDetailDeleteBtn: doc.getElementById("book-detail-delete-btn"),
    bookFullsearchInput: doc.getElementById("book-fullsearch-input"),
    bookFullsearchBtn: doc.getElementById("book-fullsearch-btn"),
    bookFullsearchClearBtn: doc.getElementById("book-fullsearch-clear-btn"),
    bookSearchResults: doc.getElementById("book-search-results"),
    bookTabChapters: doc.getElementById("book-tab-chapters"),
    bookTabBookmarks: doc.getElementById("book-tab-bookmarks"),
    bookBookmarksCount: doc.getElementById("book-bookmarks-count"),
    bookChaptersList: doc.getElementById("book-chapters-list"),
    bookBookmarksPanel: doc.getElementById("book-bookmarks-panel"),
    bookBookmarksList: doc.getElementById("book-bookmarks-list"),
    bookBookmarksEmpty: doc.getElementById("book-bookmarks-empty"),
    bookBookmarksExportBtn: doc.getElementById("book-bookmarks-export-btn"),
    booksShelfCount: doc.getElementById("books-shelf-count"),
    booksList: doc.getElementById("books-list"),
    booksEmpty: doc.getElementById("books-empty"),
    readerScreen: doc.getElementById("reader-screen"),
    bookReaderBar: doc.getElementById("book-reader-bar"),
    bookReaderChapterBadge: doc.getElementById("book-reader-chapter-badge"),
    bookReaderTitle: doc.getElementById("book-reader-title"),
    bookReaderOverall: doc.getElementById("book-reader-overall"),
    bookPrevChBtn: doc.getElementById("book-prev-ch-btn"),
    bookChaptersModalBtn: doc.getElementById("book-chapters-modal-btn"),
    bookNextChBtn: doc.getElementById("book-next-ch-btn"),
    dropZoneCard: doc.getElementById("drop-zone-card"),
    sourceUrlInput: doc.getElementById("source-url-input"),
    fetchSourceBtn: doc.getElementById("fetch-source-btn"),
    feedQueue: doc.getElementById("feed-queue"),
    feedTitle: doc.getElementById("feed-title"),
    feedList: doc.getElementById("feed-list"),
    closeFeedBtn: doc.getElementById("close-feed-btn"),
    arxivBanner: doc.getElementById("arxiv-banner"),
    arxivBannerText: doc.getElementById("arxiv-banner-text"),
    arxivFetchBtn: doc.getElementById("arxiv-fetch-btn"),
    arxivDismissBtn: doc.getElementById("arxiv-dismiss-btn"),
    userInput: doc.getElementById("user-input"),
    fileInput: doc.getElementById("file-input"),
    clearTextBtn: doc.getElementById("clear-text-btn"),
    formError: doc.getElementById("form-error"),
    wpmInput: doc.getElementById("wpm-input"),
    settingsWpmSlider: doc.getElementById("settings-wpm-slider"),
    startBtn: doc.getElementById("start-btn"),
    toggleOrp: doc.getElementById("toggle-orp"),
    toggleSoftStart: doc.getElementById("toggle-soft-start"),
    togglePunctuation: doc.getElementById("toggle-punctuation"),
    toggleNoiseFilter: doc.getElementById("toggle-noise-filter"),
    togglePhraseChunk: doc.getElementById("toggle-phrase-chunk"),
    toggleSplitLong: doc.getElementById("toggle-split-long"),
    fontScaleSelect: doc.getElementById("font-scale-select"),
    countdownSelect: doc.getElementById("countdown-select"),
    toggleResumeCountdown: doc.getElementById("toggle-resume-countdown"),
    toggleTheatreMode: doc.getElementById("toggle-theatre-mode"),
    toggleMediaCards: doc.getElementById("toggle-media-cards"),
    toggleEdgeTap: doc.getElementById("toggle-edge-tap"),
    toggleAutoRoll: doc.getElementById("toggle-auto-roll"),
    toggleAdaptiveCruise: doc.getElementById("toggle-adaptive-cruise"),
    layoutOrderList: doc.getElementById("layout-order-list"),
    resetLayoutBtn: doc.getElementById("reset-layout-btn"),
    historyList: doc.getElementById("history-list"),
    historyCount: doc.getElementById("history-count"),
    historyEmpty: doc.getElementById("history-empty"),
    clearHistoryBtn: doc.getElementById("clear-history-btn"),
    progressLabel: doc.getElementById("progress-label"),
    progressTrack: doc.getElementById("progress-track"),
    progressBar: doc.getElementById("progress-bar"),
    progressMarks: doc.getElementById("progress-marks"),
    outlineTrayCount: doc.getElementById("outline-tray-count"),
    outlineTrayList: doc.getElementById("outline-tray-list"),
    outlineExpandBtn: doc.getElementById("outline-expand-btn"),
    touchTooltip: doc.getElementById("touch-tooltip"),
    exitToast: doc.getElementById("exit-toast"),
    liveWpmBadge: doc.getElementById("live-wpm-badge"),
    wordDisplay: doc.getElementById("word-display"),
    wordLeft: doc.getElementById("word-left"),
    wordFocal: doc.getElementById("word-focal"),
    wordRight: doc.getElementById("word-right"),
    quarantineCard: doc.getElementById("quarantine-card"),
    quarantineTitle: doc.getElementById("quarantine-title"),
    quarantineMedia: doc.getElementById("quarantine-media"),
    quarantineBody: doc.getElementById("quarantine-body"),
    summaryCard: doc.getElementById("summary-card"),
    summaryTitle: doc.getElementById("summary-title"),
    statWords: doc.getElementById("stat-words"),
    statAvgWpm: doc.getElementById("stat-avg-wpm"),
    statElapsed: doc.getElementById("stat-elapsed"),
    summaryAutorollRow: doc.getElementById("summary-autoroll-row"),
    summaryAutorollText: doc.getElementById("summary-autoroll-text"),
    summaryAutorollCancelBtn: doc.getElementById("summary-autoroll-cancel-btn"),
    summaryNextChapterBtn: doc.getElementById("summary-next-chapter-btn"),
    summaryRestartBtn: doc.getElementById("summary-restart-btn"),
    summaryLibraryBtn: doc.getElementById("summary-library-btn"),
    sectionBreadcrumb: doc.getElementById("section-breadcrumb"),
    bookmarkBtn: doc.getElementById("bookmark-btn"),
    pausedSentencePreview: doc.getElementById("paused-sentence-preview"),
    previewStack: doc.querySelector(".preview-sentences-stack"),
    previewPrevSentence: doc.getElementById("preview-prev-sentence"),
    previewCurSentence: doc.getElementById("preview-cur-sentence"),
    previewNextSentence: doc.getElementById("preview-next-sentence"),
    toggleContextEyeBtn: doc.getElementById("toggle-context-eye-btn"),
    bookmarksCard: doc.getElementById("bookmarks-card"),
    bookmarksCount: doc.getElementById("bookmarks-count"),
    bookmarksBody: doc.getElementById("bookmarks-body"),
    bookmarksList: doc.getElementById("bookmarks-list"),
    bookmarksEmpty: doc.getElementById("bookmarks-empty"),
    copyBookmarksMdBtn: doc.getElementById("copy-bookmarks-md-btn"),
    toggleBookmarksBtn: doc.getElementById("toggle-bookmarks-btn"),
    tocModal: doc.getElementById("toc-modal"),
    tocList: doc.getElementById("toc-list"),
    tocEmpty: doc.getElementById("toc-empty"),
    tocCloseBtn: doc.getElementById("toc-close-btn"),
    layoutModal: doc.getElementById("layout-modal"),
    layoutCloseBtn: doc.getElementById("layout-close-btn"),
    startTourBtn: doc.getElementById("start-tour-btn"),
    tourOverlay: doc.getElementById("tour-overlay"),
    tourSpotlight: doc.getElementById("tour-spotlight"),
    tourCard: doc.getElementById("tour-card"),
    tourStepBadge: doc.getElementById("tour-step-badge"),
    tourTitle: doc.getElementById("tour-title"),
    tourBody: doc.getElementById("tour-body"),
    tourSkipBtn: doc.getElementById("tour-skip-btn"),
    tourPrevBtn: doc.getElementById("tour-prev-btn"),
    tourNextBtn: doc.getElementById("tour-next-btn"),
    shortcutsModal: doc.getElementById("shortcuts-modal"),
    shortcutsCloseBtn: doc.getElementById("shortcuts-close-btn"),
    stepParaBackBtn: doc.getElementById("step-para-back-btn"),
    stepSentBackBtn: doc.getElementById("step-sent-back-btn"),
    stepPrev1Btn: doc.getElementById("step-prev1-btn"),
    stepBackBtn: doc.getElementById("step-back-btn"),
    pauseBtn: doc.getElementById("pause-btn"),
    stepFwdBtn: doc.getElementById("step-fwd-btn"),
    stepNext1Btn: doc.getElementById("step-next1-btn"),
    stepSentFwdBtn: doc.getElementById("step-sent-fwd-btn"),
    stepParaFwdBtn: doc.getElementById("step-para-fwd-btn"),
    stopBtn: doc.getElementById("stop-btn"),
    readerWpmSlider: doc.getElementById("reader-wpm-slider"),
    readerWpmValue: doc.getElementById("reader-wpm-value"),
    toggleChartBtn: doc.getElementById("toggle-chart-btn"),
    speedChartBody: doc.getElementById("speed-chart-body"),
    speedChartSvg: doc.getElementById("speed-chart-svg"),
    chartMeta: doc.getElementById("chart-meta"),
  };

  let currentStateKind = "idle";
  let currentTotalTokens = 0;
  let currentTargetWpm = 260;
  let standardWpm = 260;
  let scientificWpm = 260;
  let hasSeenTour = false;
  let tourStepIdx = -1;
  let activeHomeView = "settings";
  let booksCatalog = { books: [], total_books: 0, total_words_indexed: 0, cached_chapters_in_ram: 0 };
  let inspectedBookIndex = null;
  let inspectedBookTab = "chapters";
  let inspectedBookBookmarks = [];
  let activeBookContext = null;
  let isIndexingBook = false;
  let prefetchedFrames = [];
  let lastDisplayedWordIndex = 0;
  let batchPrefetchSupported = true;
  const PREFETCH_BATCH_SIZE = 16;
  let autoRollTimer = null;
  let isBraking = false;
  let preBrakeWpm = null;
  let touchBrakeTimer = null;
  let currentSectionPath = null;
  let currentToc = [];
  let currentBookmarks = [];
  let expandedSentenceContext = false;
  let outlineTrayExpanded = false;
  let wakeLockSentinel = null;
  let currentSentenceIdx = 0;
  let loadedMinSentence = 0;
  let loadedMaxSentence = 0;
  let reachedSentenceEnd = false;
  let isLoadingSentenceBatch = false;
  let lastPreviewState = { current: null, prev: [], next: [], fallbackText: "" };
  const DEFAULT_PANEL_ORDER = ["outline", "stage", "controls", "chart", "bookmarks"];
  const DEFAULT_HIDDEN_PANELS = ["outline", "chart"];
  const PANEL_LABELS = {
    outline: "Section Outline Tray",
    stage: "RSVP Stage",
    controls: "Controls & Speed",
    chart: "Speed Curve",
    bookmarks: "Bookmarks & Notes",
  };
  const MAX_PROGRESS_MARKS = 24;
  let readerPanelOrder = [...DEFAULT_PANEL_ORDER];
  let hiddenReaderPanels = new Set(DEFAULT_HIDDEN_PANELS);
  let showBookmarksBody = true;
  let orpEnabled = true;
  let currentTheme = "dark";
  let showSpeedChart = true;
  let softStartWords = 15;
  let speedSamples = [];

  const ICON_SUN_SVG = `<svg class="ui-icon" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32 1.41-1.41"/></svg>`;
  const ICON_MOON_SVG = `<svg class="ui-icon" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z"/></svg>`;
  const ICON_EYE_OPEN_SVG = `<svg class="ui-icon" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 12s3.8-7 10-7 10 7 10 7-3.8 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>`;
  const ICON_EYE_CLOSED_SVG = `<svg class="ui-icon" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 10.5c2.5 3.6 6 5.5 10 5.5s7.5-1.9 10-5.5"/><path d="M6 14l-1.5 2.6"/><path d="M10 15.8 9.2 18.8"/><path d="M14 15.8l.8 3"/><path d="M18 14l1.5 2.6"/></svg>`;
  const ICON_GRIP_SVG = `<svg class="ui-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="9" cy="6" r="1" fill="currentColor"/><circle cx="15" cy="6" r="1" fill="currentColor"/><circle cx="9" cy="12" r="1" fill="currentColor"/><circle cx="15" cy="12" r="1" fill="currentColor"/><circle cx="9" cy="18" r="1" fill="currentColor"/><circle cx="15" cy="18" r="1" fill="currentColor"/></svg>`;

  function applyTheme(theme) {
    currentTheme = theme === "light" ? "light" : "dark";
    doc.documentElement.setAttribute("data-theme", currentTheme);
    if (els.themeToggleBtn) {
      els.themeToggleBtn.innerHTML =
        currentTheme === "dark"
          ? `${ICON_SUN_SVG}<span>Light</span>`
          : `${ICON_MOON_SVG}<span>Dark</span>`;
    }
  }

  function applyChartVisibility(visible) {
    showSpeedChart = Boolean(visible);
    if (els.speedChartBody) {
      els.speedChartBody.classList.toggle("hidden", !showSpeedChart);
    }
    if (els.toggleChartBtn) {
      els.toggleChartBtn.textContent = showSpeedChart ? "Hide Graph" : "Show Graph";
      els.toggleChartBtn.setAttribute("aria-expanded", String(showSpeedChart));
    }
  }

  function normalizePanelOrder(order) {
    const valid = Array.isArray(order)
      ? order.filter((id) => DEFAULT_PANEL_ORDER.includes(id))
      : [];
    const seen = new Set(valid);
    for (const id of DEFAULT_PANEL_ORDER) {
      if (!seen.has(id)) valid.push(id);
    }
    return valid;
  }

  function applyPanelLayout(order, hiddenList) {
    readerPanelOrder = normalizePanelOrder(order);
    const hiddenSet = new Set(
      (Array.isArray(hiddenList) ? hiddenList : []).filter(
        (id) => DEFAULT_PANEL_ORDER.includes(id) && id !== "stage"
      )
    );
    hiddenReaderPanels = hiddenSet;

    readerPanelOrder.forEach((id, idx) => {
      const panel = els.readerScreen?.querySelector(`[data-panel-id="${id}"]`);
      if (panel) {
        panel.style.order = String(idx);
        panel.classList.toggle("panel-hidden", hiddenReaderPanels.has(id));
      }
    });
    renderLayoutOrderList();
  }

  function movePanel(id, delta) {
    const idx = readerPanelOrder.indexOf(id);
    const nextIdx = idx + delta;
    if (idx < 0 || nextIdx < 0 || nextIdx >= readerPanelOrder.length) return;
    const updated = [...readerPanelOrder];
    [updated[idx], updated[nextIdx]] = [updated[nextIdx], updated[idx]];
    applyPanelLayout(updated, Array.from(hiddenReaderPanels));
    void persistPreferences();
  }

  function togglePanelVisibility(id, visible) {
    if (id === "stage") return;
    if (visible) {
      hiddenReaderPanels.delete(id);
    } else {
      hiddenReaderPanels.add(id);
    }
    applyPanelLayout(readerPanelOrder, Array.from(hiddenReaderPanels));
    void persistPreferences();
  }

  let draggedPanelId = null;

  function reorderPanelBefore(sourceId, targetId) {
    if (!sourceId || !targetId || sourceId === targetId) return;
    const fromIdx = readerPanelOrder.indexOf(sourceId);
    const toIdx = readerPanelOrder.indexOf(targetId);
    if (fromIdx < 0 || toIdx < 0) return;
    const updated = [...readerPanelOrder];
    const [moved] = updated.splice(fromIdx, 1);
    updated.splice(toIdx, 0, moved);
    applyPanelLayout(updated, Array.from(hiddenReaderPanels));
    void persistPreferences();
  }

  function renderLayoutOrderList() {
    if (!els.layoutOrderList) return;
    els.layoutOrderList.innerHTML = "";
    readerPanelOrder.forEach((id) => {
      const isHidden = hiddenReaderPanels.has(id);
      const isLocked = id === "stage";

      const li = doc.createElement("li");
      li.className = isHidden ? "layout-drag-item is-crossed" : "layout-drag-item";
      li.dataset.panelId = id;
      li.tabIndex = 0;

      const left = doc.createElement("div");
      left.className = "layout-drag-left";

      const handle = doc.createElement("span");
      handle.className = "drag-handle";
      handle.innerHTML = ICON_GRIP_SVG;
      handle.setAttribute("aria-hidden", "true");

      const title = doc.createElement("span");
      title.className = "layout-item-title";
      title.textContent = PANEL_LABELS[id] || id;

      left.appendChild(handle);
      left.appendChild(title);
      li.appendChild(left);

      if (isLocked) {
        const pill = doc.createElement("span");
        pill.className = "layout-state-pill";
        pill.textContent = "Always on";
        li.appendChild(pill);
      } else {
        const eyeBtn = doc.createElement("button");
        eyeBtn.type = "button";
        eyeBtn.className = "layout-eye-btn";
        eyeBtn.innerHTML = isHidden ? ICON_EYE_CLOSED_SVG : ICON_EYE_OPEN_SVG;
        eyeBtn.setAttribute("aria-pressed", String(!isHidden));
        eyeBtn.setAttribute(
          "aria-label",
          `${isHidden ? "Show" : "Hide"} ${PANEL_LABELS[id] || id}`
        );
        eyeBtn.title = isHidden ? "Show section" : "Hide section";
        eyeBtn.addEventListener("pointerdown", (e) => e.stopPropagation());
        eyeBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          togglePanelVisibility(id, hiddenReaderPanels.has(id));
        });
        li.appendChild(eyeBtn);
      }

      // Live floating FLIP drag-and-drop reordering (iOS-style live preview on touch & mouse)
      let pointerDragActive = false;
      let dragOriginY = 0;
      let orderChangedDuringDrag = false;

      const animateSiblingFlip = (el, oldTop) => {
        const newTop = el.getBoundingClientRect().top;
        const delta = oldTop - newTop;
        if (Math.abs(delta) < 1) return;
        el.style.transition = "none";
        el.style.transform = `translate3d(0, ${delta}px, 0)`;
        void el.offsetHeight;
        el.style.transition = "transform 190ms cubic-bezier(0.22, 1, 0.36, 1)";
        el.style.transform = "";
        win.setTimeout(() => {
          el.style.transition = "";
        }, 210);
      };

      const syncOrderFromDom = () => {
        const nextOrder = Array.from(
          els.layoutOrderList.querySelectorAll(".layout-drag-item")
        ).map((el) => el.dataset.panelId);
        readerPanelOrder = normalizePanelOrder(nextOrder);
        readerPanelOrder.forEach((panelId, idx) => {
          const panel = els.readerScreen?.querySelector(`[data-panel-id="${panelId}"]`);
          if (panel) panel.style.order = String(idx);
        });
      };

      li.addEventListener("pointerdown", (event) => {
        if (event.button !== undefined && event.button !== 0) return;
        if (event.target?.closest?.(".layout-eye-btn")) return;
        pointerDragActive = true;
        orderChangedDuringDrag = false;
        dragOriginY = event.clientY;
        li.classList.add("is-floating");
        li.style.transition = "none";
        li.style.transform = "translate3d(0, 0, 0) scale(1.03)";
        try {
          li.setPointerCapture?.(event.pointerId);
        } catch {
          // Ignore
        }
      });

      li.addEventListener("pointermove", (event) => {
        if (!pointerDragActive) return;
        let dy = event.clientY - dragOriginY;
        li.style.transform = `translate3d(0, ${dy}px, 0) scale(1.03)`;

        const liRect = li.getBoundingClientRect();
        const centerY = liRect.top + liRect.height / 2;

        const prev = li.previousElementSibling;
        if (prev && prev.classList.contains("layout-drag-item")) {
          const prevRect = prev.getBoundingClientRect();
          if (centerY < prevRect.top + prevRect.height / 2) {
            const oldPrevTop = prevRect.top;
            const oldLiTop = liRect.top;
            els.layoutOrderList.insertBefore(li, prev);
            const newLiTop = li.getBoundingClientRect().top;
            dragOriginY += newLiTop - oldLiTop;
            dy = event.clientY - dragOriginY;
            li.style.transform = `translate3d(0, ${dy}px, 0) scale(1.03)`;
            animateSiblingFlip(prev, oldPrevTop);
            orderChangedDuringDrag = true;
            syncOrderFromDom();
            return;
          }
        }

        const next = li.nextElementSibling;
        if (next && next.classList.contains("layout-drag-item")) {
          const nextRect = next.getBoundingClientRect();
          if (centerY > nextRect.top + nextRect.height / 2) {
            const oldNextTop = nextRect.top;
            const oldLiTop = liRect.top;
            els.layoutOrderList.insertBefore(next, li);
            const newLiTop = li.getBoundingClientRect().top;
            dragOriginY += newLiTop - oldLiTop;
            dy = event.clientY - dragOriginY;
            li.style.transform = `translate3d(0, ${dy}px, 0) scale(1.03)`;
            animateSiblingFlip(next, oldNextTop);
            orderChangedDuringDrag = true;
            syncOrderFromDom();
          }
        }
      });

      const finishPointerDrag = (event) => {
        if (!pointerDragActive) return;
        pointerDragActive = false;
        try {
          li.releasePointerCapture?.(event.pointerId);
        } catch {
          // Ignore
        }
        li.style.transition = "transform 180ms cubic-bezier(0.22, 1, 0.36, 1)";
        li.style.transform = "";
        li.classList.remove("is-floating");
        win.setTimeout(() => {
          li.style.transition = "";
        }, 200);
        if (orderChangedDuringDrag) {
          void persistPreferences();
        }
      };

      li.addEventListener("pointerup", finishPointerDrag);
      li.addEventListener("pointercancel", finishPointerDrag);

      // Keyboard accessibility: Enter/Space toggles visibility, ArrowUp/Down reorders
      li.addEventListener("keydown", (event) => {
        if (event.key === "ArrowUp") {
          event.preventDefault();
          movePanel(id, -1);
        } else if (event.key === "ArrowDown") {
          event.preventDefault();
          movePanel(id, 1);
        } else if ((event.key === "Enter" || event.code === "Space") && !isLocked) {
          event.preventDefault();
          togglePanelVisibility(id, hiddenReaderPanels.has(id));
        }
      });

      els.layoutOrderList.appendChild(li);
    });
  }

  function renderProgressSectionMarks() {
    if (!els.progressMarks) return;
    els.progressMarks.innerHTML = "";
    if (currentToc.length <= 1 || currentToc.length > MAX_PROGRESS_MARKS) {
      return;
    }
    for (const entry of currentToc) {
      if (entry.percent <= 0 || entry.percent >= 100) continue;
      const mark = doc.createElement("span");
      mark.className = "progress-section-mark";
      mark.style.left = `${entry.percent}%`;
      mark.title = entry.section_path;
      els.progressMarks.appendChild(mark);
    }
  }

  function renderOutlineTray() {
    if (!els.outlineTrayList) return;
    els.outlineTrayList.innerHTML = "";
    if (els.outlineTrayCount) {
      els.outlineTrayCount.textContent = `${currentToc.length} sections`;
    }
    const needsClamp = currentToc.length > 6;
    els.outlineTrayList.classList.toggle("is-clamped", needsClamp && !outlineTrayExpanded);
    if (els.outlineExpandBtn) {
      els.outlineExpandBtn.classList.toggle("hidden", !needsClamp);
      els.outlineExpandBtn.textContent = outlineTrayExpanded
        ? "Show less"
        : `Show all (${currentToc.length})`;
      els.outlineExpandBtn.setAttribute("aria-expanded", String(outlineTrayExpanded));
    }
    if (currentToc.length === 0) {
      const empty = doc.createElement("span");
      empty.className = "muted";
      empty.textContent = "No section headings in this document.";
      els.outlineTrayList.appendChild(empty);
      return;
    }
    for (const entry of currentToc) {
      const btn = doc.createElement("button");
      btn.type = "button";
      btn.className =
        entry.section_path === currentSectionPath
          ? "outline-tray-pill is-active"
          : "outline-tray-pill";
      btn.textContent = `${entry.title} (${entry.percent}%)`;
      btn.title = entry.section_path;
      btn.addEventListener("click", () => void handleJumpToIndex(entry.index));
      els.outlineTrayList.appendChild(btn);
    }
  }

  function applyFontScale(scale) {
    const safe = ["compact", "default", "large", "xlarge"].includes(scale) ? scale : "default";
    doc.documentElement.setAttribute("data-font-scale", safe);
    if (els.fontScaleSelect) els.fontScaleSelect.value = safe;
  }

  function setTheatreMode(active) {
    const dimEnabled = Boolean(els.toggleTheatreMode?.checked ?? true);
    doc.body.classList.toggle("theatre-active", Boolean(active) && dimEnabled);
    void updateWakeLock(Boolean(active));
  }

  async function updateWakeLock(shouldKeepAwake) {
    const wl = win.navigator?.wakeLock;
    if (!wl) return;
    try {
      if (shouldKeepAwake && !wakeLockSentinel) {
        wakeLockSentinel = await wl.request("screen");
        wakeLockSentinel.addEventListener?.("release", () => {
          wakeLockSentinel = null;
        });
      } else if (!shouldKeepAwake && wakeLockSentinel) {
        await wakeLockSentinel.release();
        wakeLockSentinel = null;
      }
    } catch {
      // Wake Lock not permitted or unsupported in this environment
    }
  }

  function setReaderState(kind) {
    currentStateKind = kind;
    els.readerScreen.setAttribute("data-state", kind);
  }

  function renderWordSpanRow(container, tokens) {
    if (!container) return;
    container.innerHTML = "";
    if (!Array.isArray(tokens) || tokens.length === 0) return;
    for (const tok of tokens) {
      const btn = doc.createElement("button");
      btn.type = "button";
      const classes = ["preview-word"];
      if (tok.is_current) classes.push("is-current");
      if (tok.is_math) classes.push("is-math");
      btn.className = classes.join(" ");
      btn.dataset.index = String(tok.index);
      btn.textContent = tok.text;
      btn.addEventListener("click", () => void handleJumpToIndex(tok.index));
      container.appendChild(btn);
    }
  }

  function createSentenceRowElement(group) {
    const row = doc.createElement("div");
    row.className = group.is_current
      ? "preview-sentence-row preview-current-row"
      : "preview-sentence-row preview-neighbor";
    row.dataset.sentenceIdx = String(group.sentence_idx);
    renderWordSpanRow(row, group.tokens);
    return row;
  }

  async function loadExpandedSentenceWindow(centerIdx) {
    if (!els.previewStack) return;
    isLoadingSentenceBatch = true;
    try {
      const startS = Math.max(0, centerIdx - 5);
      const endS = centerIdx + 5;
      const groups = await invoke("get_sentence_range", { start_s: startS, end_s: endS });
      if (!expandedSentenceContext || !Array.isArray(groups) || groups.length === 0) return;
      loadedMinSentence = groups[0].sentence_idx;
      loadedMaxSentence = groups[groups.length - 1].sentence_idx;
      reachedSentenceEnd = loadedMaxSentence < endS;

      els.previewStack.innerHTML = "";
      let activeRow = null;
      for (const g of groups) {
        const row = createSentenceRowElement(g);
        if (g.is_current) activeRow = row;
        els.previewStack.appendChild(row);
      }
      if (activeRow && typeof activeRow.scrollIntoView === "function") {
        activeRow.scrollIntoView({ block: "center", behavior: "instant" });
      }
    } catch {
      // Fall back silently if bridge doesn't support get_sentence_range
    } finally {
      isLoadingSentenceBatch = false;
    }
  }

  async function loadMoreSentencesUp() {
    if (isLoadingSentenceBatch || loadedMinSentence <= 0 || !els.previewStack) return;
    isLoadingSentenceBatch = true;
    try {
      const endS = loadedMinSentence - 1;
      const startS = Math.max(0, loadedMinSentence - 6);
      const groups = await invoke("get_sentence_range", { start_s: startS, end_s: endS });
      if (!Array.isArray(groups) || groups.length === 0) return;
      const prevHeight = els.previewStack.scrollHeight;
      const firstChild = els.previewStack.firstChild;
      for (const g of groups) {
        els.previewStack.insertBefore(createSentenceRowElement(g), firstChild);
      }
      loadedMinSentence = groups[0].sentence_idx;
      const deltaHeight = els.previewStack.scrollHeight - prevHeight;
      if (deltaHeight > 0) {
        els.previewStack.scrollTop += deltaHeight;
      }
    } finally {
      isLoadingSentenceBatch = false;
    }
  }

  async function loadMoreSentencesDown() {
    if (isLoadingSentenceBatch || reachedSentenceEnd || !els.previewStack) return;
    isLoadingSentenceBatch = true;
    try {
      const startS = loadedMaxSentence + 1;
      const endS = startS + 5;
      const groups = await invoke("get_sentence_range", { start_s: startS, end_s: endS });
      if (!Array.isArray(groups) || groups.length === 0) {
        reachedSentenceEnd = true;
        return;
      }
      for (const g of groups) {
        els.previewStack.appendChild(createSentenceRowElement(g));
      }
      loadedMaxSentence = groups[groups.length - 1].sentence_idx;
      if (loadedMaxSentence < endS) {
        reachedSentenceEnd = true;
      }
    } finally {
      isLoadingSentenceBatch = false;
    }
  }

  function updateAmbientContext(
    sectionPath,
    currentSentence,
    showSentencePreview,
    sentenceTokens = null,
    prevTokens = null,
    nextTokens = null,
    sentenceIdx = null
  ) {
    currentSectionPath = sectionPath || null;
    if (typeof sentenceIdx === "number") {
      currentSentenceIdx = sentenceIdx;
    }
    if (els.sectionBreadcrumb) {
      if (sectionPath) {
        els.sectionBreadcrumb.textContent = sectionPath;
        els.sectionBreadcrumb.classList.remove("hidden");
      } else {
        els.sectionBreadcrumb.textContent = "";
        els.sectionBreadcrumb.classList.add("hidden");
      }
    }
    if (els.pausedSentencePreview) {
      lastPreviewState = {
        current: sentenceTokens,
        prev: prevTokens || [],
        next: nextTokens || [],
        fallbackText: currentSentence || "",
      };
      const hasCurTokens = Array.isArray(sentenceTokens) && sentenceTokens.length > 0;
      if (showSentencePreview && (hasCurTokens || currentSentence)) {
        els.previewStack?.classList.toggle("is-expanded", expandedSentenceContext);
        els.toggleContextEyeBtn?.setAttribute("aria-pressed", String(expandedSentenceContext));
        els.pausedSentencePreview.classList.remove("hidden");

        if (expandedSentenceContext) {
          void loadExpandedSentenceWindow(currentSentenceIdx);
        } else {
          // Restore compact single-sentence stack
          if (els.previewStack && !els.previewStack.contains(els.previewCurSentence)) {
            els.previewStack.innerHTML = "";
            if (els.previewPrevSentence) els.previewStack.appendChild(els.previewPrevSentence);
            if (els.previewCurSentence) els.previewStack.appendChild(els.previewCurSentence);
            if (els.previewNextSentence) els.previewStack.appendChild(els.previewNextSentence);
          }
          if (hasCurTokens) {
            renderWordSpanRow(els.previewCurSentence, sentenceTokens);
          } else if (els.previewCurSentence) {
            els.previewCurSentence.textContent = currentSentence;
          }
          els.previewPrevSentence?.classList.add("hidden");
          els.previewNextSentence?.classList.add("hidden");
        }
      } else {
        els.pausedSentencePreview.classList.add("hidden");
      }
    }
  }

  function showError(msg) {
    if (!msg) {
      els.formError.textContent = "";
      els.formError.classList.add("hidden");
      return;
    }
    els.formError.textContent = msg;
    els.formError.classList.remove("hidden");
  }

  function showBooksError(msg) {
    if (!els.booksError) return;
    if (!msg) {
      els.booksError.textContent = "";
      els.booksError.classList.add("hidden");
      return;
    }
    els.booksError.textContent = msg;
    els.booksError.classList.remove("hidden");
  }

  function setBookIndexing(active, message = "") {
    isIndexingBook = Boolean(active);
    if (!els.bookIndexingBanner) return;
    if (isIndexingBook) {
      if (els.bookIndexingText) {
        els.bookIndexingText.textContent = message || "Indexing book into cached chapters…";
      }
      els.bookIndexingBanner.classList.remove("hidden");
    } else {
      els.bookIndexingBanner.classList.add("hidden");
    }
  }

  function arrayBufferToBase64(buf) {
    const bytes = new Uint8Array(buf);
    if (typeof Buffer !== "undefined") {
      return Buffer.from(bytes).toString("base64");
    }
    const chunkSize = 0x8000;
    const parts = [];
    for (let i = 0; i < bytes.length; i += chunkSize) {
      parts.push(String.fromCharCode(...bytes.subarray(i, i + chunkSize)));
    }
    return win.btoa(parts.join(""));
  }

  function formatWordCount(words) {
    const n = Number(words) || 0;
    if (n >= 100000) return `${(n / 1000).toFixed(0)}k words`;
    if (n >= 10000) return `${(n / 1000).toFixed(1)}k words`;
    return `${n.toLocaleString("en-US")} words`;
  }

  function formatReadingEta(remainingWords, wpm) {
    const speed = Math.max(50, Number(wpm) || 260);
    const totalMins = Math.max(1, Math.round(Math.max(0, remainingWords) / speed));
    const hrs = Math.floor(totalMins / 60);
    const mins = totalMins % 60;
    return hrs > 0 ? `~${hrs}h ${mins}m left` : `~${mins}m left`;
  }

  function syncHomeViewSwitcherUi() {
    const isBooks = activeHomeView === "books";
    els.tabQuickBtn?.classList.toggle("is-active", !isBooks);
    els.tabQuickBtn?.setAttribute("aria-selected", String(!isBooks));
    els.tabBooksBtn?.classList.toggle("is-active", isBooks);
    els.tabBooksBtn?.setAttribute("aria-selected", String(isBooks));
    if (els.viewArrowLabel) {
      els.viewArrowLabel.textContent = isBooks ? "Quick Read" : "Books";
    }
    if (els.viewArrowGlyph) {
      els.viewArrowGlyph.textContent = isBooks ? "←" : "→";
    }
    if (els.viewSwitchArrowBtn) {
      els.viewSwitchArrowBtn.setAttribute(
        "aria-label",
        isBooks ? "Switch to Quick Read view" : "Switch to Books view"
      );
    }
  }

  function showScreen(name, direction = null) {
    const isReader = name === "reader";
    const isBooks = name === "books";
    const isSettings = !isReader && !isBooks;

    if (!isReader) {
      activeHomeView = isBooks ? "books" : "settings";
    }

    for (const sc of [els.settingsScreen, els.booksScreen, els.readerScreen]) {
      sc?.classList.remove("slide-from-left", "slide-from-right");
    }

    els.settingsScreen?.classList.toggle("active", isSettings);
    els.booksScreen?.classList.toggle("active", isBooks);
    els.readerScreen?.classList.toggle("active", isReader);
    els.homeViewSwitcher?.classList.toggle("hidden", isReader);
    els.editLayoutBtn?.classList.toggle("hidden", !isReader);

    if (direction === "left" || direction === "right") {
      const target = isBooks ? els.booksScreen : isSettings ? els.settingsScreen : null;
      if (target) {
        void target.offsetWidth;
        target.classList.add(direction === "right" ? "slide-from-right" : "slide-from-left");
      }
    }

    syncHomeViewSwitcherUi();
  }

  function switchHomeView(targetView) {
    if (els.readerScreen?.classList.contains("active")) return;
    const next = targetView === "books" ? "books" : "settings";
    if (next === activeHomeView) return;
    const dir = next === "books" ? "right" : "left";
    showScreen(next, dir);
    if (next === "books") {
      void refreshBooksCatalog();
    }
  }

  function syncBookReaderUi(currentWordInChapter = 0) {
    if (!els.bookReaderBar) return;
    if (!activeBookContext) {
      els.bookReaderBar.classList.add("hidden");
      return;
    }
    els.bookReaderBar.classList.remove("hidden");
    const chNum = activeBookContext.chapter_index + 1;
    if (els.bookReaderChapterBadge) {
      els.bookReaderChapterBadge.textContent = `CH ${chNum} / ${activeBookContext.total_chapters}`;
    }
    if (els.bookReaderTitle) {
      els.bookReaderTitle.textContent = `${activeBookContext.book_title} · ${activeBookContext.chapter_title}`;
    }
    if (els.bookReaderOverall) {
      const globalPos =
        activeBookContext.chapter_start_word_global +
        Math.min(currentWordInChapter, activeBookContext.chapter_word_count);
      const bookPct =
        activeBookContext.book_total_words > 0
          ? Math.min(100, Math.round((globalPos / activeBookContext.book_total_words) * 100))
          : 0;
      els.bookReaderOverall.textContent = `${bookPct}% book`;
    }
    if (els.bookPrevChBtn) els.bookPrevChBtn.disabled = !activeBookContext.has_prev_chapter;
    if (els.bookNextChBtn) els.bookNextChBtn.disabled = !activeBookContext.has_next_chapter;
  }

  function renderBookDetail() {
    if (!els.bookDetailCard || !els.bookChaptersList) return;
    if (!inspectedBookIndex) {
      els.bookDetailCard.classList.add("hidden");
      return;
    }
    const { summary, chapters } = inspectedBookIndex;
    els.bookDetailCard.classList.remove("hidden");
    if (els.bookDetailTitle) els.bookDetailTitle.textContent = summary.title;
    if (els.bookDetailFormat) els.bookDetailFormat.textContent = (summary.format || "book").toUpperCase();
    const parts = [];
    if (summary.author) parts.push(summary.author);
    parts.push(`${summary.total_chapters} chapters`);
    if (summary.total_pages) parts.push(`${summary.total_pages} pages`);
    parts.push(formatWordCount(summary.total_words));
    parts.push(`${summary.percent}% read`);
    parts.push(formatReadingEta(summary.total_words - summary.global_word_offset, summary.wpm));
    if (els.bookDetailMeta) els.bookDetailMeta.textContent = parts.join(" · ");
    if (els.bookDetailContinueBtn) {
      els.bookDetailContinueBtn.textContent =
        summary.global_word_offset > 0
          ? `Continue Ch ${summary.current_chapter + 1}`
          : "Start Chapter 1";
    }

    const filter = (els.chapterSearchInput?.value || "").trim().toLowerCase();
    els.bookChaptersList.innerHTML = "";
    const filtered = chapters.filter((ch) => {
      if (!filter) return true;
      const pageTxt = ch.page_start ? `p.${ch.page_start} ${ch.page_end || ""}` : "";
      return (
        ch.title.toLowerCase().includes(filter) ||
        String(ch.index + 1).includes(filter) ||
        pageTxt.includes(filter) ||
        (ch.preview || "").toLowerCase().includes(filter)
      );
    });

    for (const ch of filtered) {
      const li = doc.createElement("li");
      const btn = doc.createElement("button");
      btn.type = "button";
      btn.className =
        ch.index === summary.current_chapter
          ? "chapter-item-btn is-active"
          : "chapter-item-btn";

      const top = doc.createElement("div");
      top.className = "chapter-item-top";

      const left = doc.createElement("div");
      left.className = "chapter-item-left";
      const num = doc.createElement("span");
      num.className = "chapter-num";
      num.textContent = String(ch.index + 1).padStart(2, "0");
      const title = doc.createElement("span");
      title.className = "chapter-title";
      title.textContent = ch.title;
      left.appendChild(num);
      left.appendChild(title);

      const stats = doc.createElement("span");
      stats.className = "chapter-stats";
      const pageLabel =
        ch.page_start && ch.page_end && ch.page_start !== ch.page_end
          ? `p.${ch.page_start}–${ch.page_end} · `
          : ch.page_start
            ? `p.${ch.page_start} · `
            : "";
      stats.textContent = `${pageLabel}${ch.word_count.toLocaleString("en-US")}w · ${ch.percent}%`;

      top.appendChild(left);
      top.appendChild(stats);
      btn.appendChild(top);

      if (ch.preview) {
        const prev = doc.createElement("span");
        prev.className = "chapter-preview";
        prev.textContent = ch.preview;
        btn.appendChild(prev);
      }

      btn.addEventListener("click", () => {
        const startWord = ch.index === summary.current_chapter ? null : 0;
        void openBookChapter(summary.id, ch.index, startWord);
      });

      if (ch.needs_ocr) {
        const rowWrap = doc.createElement("div");
        rowWrap.className = "chapter-ocr-row";
        rowWrap.appendChild(btn);
        const ocrBtn = doc.createElement("button");
        ocrBtn.type = "button";
        ocrBtn.className = "btn btn-tonal btn-sm chapter-ocr-btn";
        ocrBtn.textContent = "Run OCR";
        ocrBtn.title = "Extract text from scanned pages in this chapter and cache locally";
        ocrBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          void runChapterOcr(summary.id, ch.index, ocrBtn);
        });
        rowWrap.appendChild(ocrBtn);
        li.appendChild(rowWrap);
      } else {
        li.appendChild(btn);
      }
      els.bookChaptersList.appendChild(li);
    }
  }

  async function runChapterOcr(bookId, chapterIdx, triggerBtn = null) {
    try {
      showBooksError("");
      if (triggerBtn) {
        triggerBtn.disabled = true;
        triggerBtn.textContent = "OCR…";
      }
      const chMeta = inspectedBookIndex?.chapters?.find((c) => c.index === chapterIdx);
      const startPage = chMeta?.page_start ?? 1;
      const endPage = chMeta?.page_end ?? startPage;

      // 1. If the book still has multiple chapters flagged needs_ocr, probe once with bundled PDF.js
      //    (<200 ms) so digital PDFs with complex CID fonts recover ALL chapters immediately!
      const pendingCount = (inspectedBookIndex?.chapters || []).filter((c) => c.needs_ocr).length;
      if (pendingCount >= 2 && typeof pdfOcr.loadBookSourcePdf === "function") {
        try {
          setBookIndexing(true, `Checking PDF text layer with PDF.js…`);
          const srcBytes = await pdfOcr.loadBookSourcePdf(bookId, (msg) =>
            setBookIndexing(true, msg)
          );
          const bulkUpdates = await pdfOcr.recoverDigitalPdfBook(
            srcBytes,
            inspectedBookIndex,
            (msg) => setBookIndexing(true, msg)
          );
          if (bulkUpdates.length > 0) {
            setBookIndexing(
              true,
              `Caching ${bulkUpdates.length} recovered chapter${bulkUpdates.length === 1 ? "" : "s"}…`
            );
            const updatedAll = await invoke("hydrate_book_chapters", {
              book_id: bookId,
              updates: bulkUpdates,
            });
            inspectedBookIndex = updatedAll;
            if (!updatedAll.chapters.some((c) => c.needs_ocr)) {
              pdfOcr.clearCachedSource?.(bookId);
            }
            await refreshBooksCatalog();
            renderBookDetail();
            return;
          }
        } catch {
          // Fall through to single-chapter OCR below
        }
      }

      // 2. Try fast desktop native Tesseract CLI if available on host OS
      let nativeSucceeded = false;
      try {
        const cap = await invoke("get_ocr_status");
        if (cap?.available) {
          setBookIndexing(true, `Running native Tesseract OCR on Chapter ${chapterIdx + 1}…`);
          const updated = await invoke("ocr_book_chapter", {
            book_id: bookId,
            chapter_index: chapterIdx,
          });
          inspectedBookIndex = updated;
          nativeSucceeded = true;
        }
      } catch {
        // Fall back seamlessly to bundled on-device PDF.js + Tesseract.js WASM
      }

      // 3. Universal out-of-the-box fallback: bundled PDF.js + Tesseract.js WASM (all 5 platforms!)
      if (!nativeSucceeded) {
        setBookIndexing(
          true,
          `Running on-device Tesseract OCR on Chapter ${chapterIdx + 1}…`
        );
        const extractedText = await pdfOcr.extractOrOcrChapter(
          bookId,
          startPage,
          endPage,
          (msg) => setBookIndexing(true, msg)
        );
        const updated = await invoke("hydrate_chapter_ocr", {
          book_id: bookId,
          chapter_index: chapterIdx,
          text: extractedText,
        });
        inspectedBookIndex = updated;
      }

      if (inspectedBookIndex && !inspectedBookIndex.chapters.some((c) => c.needs_ocr)) {
        pdfOcr.clearCachedSource?.(bookId);
      }
      await refreshBooksCatalog();
      renderBookDetail();
    } catch (err) {
      showBooksError(String(err));
    } finally {
      setBookIndexing(false);
      if (triggerBtn) {
        triggerBtn.disabled = false;
        triggerBtn.textContent = "Run OCR";
      }
    }
  }

  function setBookDetailTab(tab) {
    inspectedBookTab = tab === "bookmarks" ? "bookmarks" : "chapters";
    const showBookmarks = inspectedBookTab === "bookmarks";
    els.bookTabChapters?.classList.toggle("is-active", !showBookmarks);
    els.bookTabChapters?.setAttribute("aria-selected", String(!showBookmarks));
    els.bookTabBookmarks?.classList.toggle("is-active", showBookmarks);
    els.bookTabBookmarks?.setAttribute("aria-selected", String(showBookmarks));
    els.bookChaptersList?.classList.toggle("hidden", showBookmarks);
    els.bookBookmarksPanel?.classList.toggle("hidden", !showBookmarks);
    if (showBookmarks && inspectedBookIndex?.summary?.id) {
      void refreshInspectedBookBookmarks(inspectedBookIndex.summary.id);
    }
  }

  function renderBookBookmarks(entries) {
    inspectedBookBookmarks = Array.isArray(entries) ? entries : [];
    if (els.bookBookmarksCount) {
      els.bookBookmarksCount.textContent = String(inspectedBookBookmarks.length);
    }
    if (!els.bookBookmarksList || !els.bookBookmarksEmpty) return;
    els.bookBookmarksList.innerHTML = "";
    const hasItems = inspectedBookBookmarks.length > 0;
    els.bookBookmarksEmpty.classList.toggle("hidden", hasItems);
    if (els.bookBookmarksExportBtn) {
      els.bookBookmarksExportBtn.disabled = !hasItems;
    }
    const bookId = inspectedBookIndex?.summary?.id;
    for (const bm of inspectedBookBookmarks) {
      const li = doc.createElement("li");
      li.className = "book-bookmark-row";

      const jumpBtn = doc.createElement("button");
      jumpBtn.type = "button";
      jumpBtn.className = "book-bookmark-jump";

      const meta = doc.createElement("span");
      meta.className = "book-bookmark-meta";
      meta.textContent = `CH ${bm.chapter_index + 1} · ${bm.chapter_title} · word ${bm.word_index + 1}`;
      jumpBtn.appendChild(meta);

      const quote = doc.createElement("span");
      quote.className = "book-bookmark-quote";
      quote.textContent = `“${bm.sentence}”`;
      jumpBtn.appendChild(quote);

      jumpBtn.addEventListener("click", () => {
        if (bookId) {
          void openBookChapter(bookId, bm.chapter_index, bm.word_index);
        }
      });

      const delBtn = doc.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-ghost btn-sm";
      delBtn.textContent = "×";
      delBtn.title = "Delete bookmark";
      delBtn.setAttribute("aria-label", "Delete book bookmark");
      delBtn.addEventListener("click", async () => {
        if (!bookId) return;
        try {
          const updated = await invoke("delete_book_bookmark", { book_id: bookId, id: bm.id });
          renderBookBookmarks(updated);
        } catch (err) {
          showBooksError(String(err));
        }
      });

      li.appendChild(jumpBtn);
      li.appendChild(delBtn);
      els.bookBookmarksList.appendChild(li);
    }
  }

  async function refreshInspectedBookBookmarks(bookId) {
    if (!bookId) {
      renderBookBookmarks([]);
      return;
    }
    try {
      const list = await invoke("get_book_bookmarks", { book_id: bookId });
      renderBookBookmarks(list);
    } catch {
      renderBookBookmarks([]);
    }
  }

  async function exportBookBookmarksMarkdown() {
    if (!inspectedBookBookmarks.length || !inspectedBookIndex?.summary) return;
    const title = inspectedBookIndex.summary.title || "Book";
    const lines = [`# ${title} — Bookmarks`, ""];
    let lastChapter = -1;
    for (const bm of inspectedBookBookmarks) {
      if (bm.chapter_index !== lastChapter) {
        lastChapter = bm.chapter_index;
        lines.push(`## Chapter ${bm.chapter_index + 1}: ${bm.chapter_title}`);
      }
      lines.push(`- > "${bm.sentence}" *(word ${bm.word_index + 1})*`);
    }
    const md = lines.join("\n");
    try {
      await win.navigator?.clipboard?.writeText(md);
      if (els.bookBookmarksExportBtn) {
        els.bookBookmarksExportBtn.textContent = "Copied!";
        win.setTimeout(() => {
          if (els.bookBookmarksExportBtn) els.bookBookmarksExportBtn.textContent = "Copy Markdown";
        }, 1200);
      }
    } catch {
      showBooksError("Clipboard unavailable — unable to copy Markdown.");
    }
  }

  function clearBookFullSearch() {
    if (els.bookFullsearchInput) els.bookFullsearchInput.value = "";
    if (els.bookSearchResults) {
      els.bookSearchResults.innerHTML = "";
      els.bookSearchResults.classList.add("hidden");
    }
    els.bookFullsearchClearBtn?.classList.add("hidden");
  }

  async function runBookFullSearch() {
    const bookId = inspectedBookIndex?.summary?.id;
    const query = (els.bookFullsearchInput?.value || "").trim();
    if (!bookId || !query) {
      clearBookFullSearch();
      return;
    }
    if (!els.bookSearchResults) return;
    try {
      showBooksError("");
      els.bookFullsearchClearBtn?.classList.remove("hidden");
      const hits = await invoke("search_book", {
        book_id: bookId,
        query,
        max_hits: 60,
      });
      els.bookSearchResults.innerHTML = "";
      els.bookSearchResults.classList.remove("hidden");

      const summaryEl = doc.createElement("div");
      summaryEl.className = "book-search-summary";
      summaryEl.textContent =
        hits.length > 0
          ? `${hits.length} match${hits.length === 1 ? "" : "es"} for “${query}”`
          : `No matches for “${query}” across indexed chapters.`;
      els.bookSearchResults.appendChild(summaryEl);

      for (const hit of hits) {
        const btn = doc.createElement("button");
        btn.type = "button";
        btn.className = "book-search-hit-btn";

        const meta = doc.createElement("div");
        meta.className = "book-search-hit-meta";
        const chSpan = doc.createElement("span");
        chSpan.textContent = `CH ${hit.chapter_index + 1} · ${hit.chapter_title}`;
        const wordSpan = doc.createElement("span");
        wordSpan.textContent = `word ${hit.word_index + 1}`;
        meta.appendChild(chSpan);
        meta.appendChild(wordSpan);

        const snippet = doc.createElement("div");
        snippet.className = "book-search-hit-snippet";
        snippet.textContent = hit.snippet;

        btn.appendChild(meta);
        btn.appendChild(snippet);
        btn.addEventListener("click", () => {
          void openBookChapter(bookId, hit.chapter_index, hit.word_index);
        });
        els.bookSearchResults.appendChild(btn);
      }
    } catch (err) {
      showBooksError(String(err));
    }
  }

  // Subscribe to Tauri progressive book-index-progress events when running in Tauri runtime
  try {
    const tauriListen = win.__TAURI__?.event?.listen;
    if (typeof tauriListen === "function") {
      void tauriListen("book-index-progress", (evt) => {
        const p = evt?.payload || {};
        if (!isIndexingBook) return;
        const name = p.filename ? `"${p.filename}"` : "book";
        if (p.stage === "decoding") {
          setBookIndexing(true, `Decoding ${name}…`);
        } else if (p.stage === "extracting") {
          setBookIndexing(true, `Extracting pages & chapters from ${name}…`);
        } else if (p.stage === "caching") {
          const chCount = p.chapters ? ` (${p.chapters} chapters)` : "";
          setBookIndexing(true, `Compressing & caching ${name}${chCount}…`);
        }
      });
    }
  } catch {
    // Ignore outside Tauri runtime
  }

  function renderBooksShelf() {
    const books = Array.isArray(booksCatalog?.books) ? booksCatalog.books : [];
    const totalBooks = booksCatalog?.total_books ?? books.length;
    const totalWords = booksCatalog?.total_words_indexed ?? 0;
    const ramCached = booksCatalog?.cached_chapters_in_ram ?? 0;

    if (els.booksTabCount) els.booksTabCount.textContent = String(totalBooks);
    if (els.booksShelfCount) els.booksShelfCount.textContent = `${totalBooks} indexed`;
    if (els.booksCacheMeta) {
      els.booksCacheMeta.textContent =
        totalBooks > 0
          ? `${totalBooks} book${totalBooks === 1 ? "" : "s"} · ${formatWordCount(totalWords)} · ${ramCached} ch warm in RAM`
          : "0 books · local chapter cache";
    }

    if (!els.booksList) return;
    const query = (els.bookSearchInput?.value || "").trim().toLowerCase();
    const visible = books.filter((b) => {
      if (!query) return true;
      return (
        (b.title || "").toLowerCase().includes(query) ||
        (b.author || "").toLowerCase().includes(query) ||
        (b.format || "").toLowerCase().includes(query)
      );
    });

    els.booksList.innerHTML = "";
    els.booksEmpty?.classList.toggle("hidden", books.length > 0);

    for (const book of visible) {
      const li = doc.createElement("li");
      li.className = "book-card";
      li.dataset.bookId = book.id;

      const top = doc.createElement("div");
      top.className = "book-card-top";

      const info = doc.createElement("div");
      info.className = "book-card-info";

      const titleRow = doc.createElement("div");
      titleRow.className = "book-title-row";
      const titleEl = doc.createElement("h3");
      titleEl.className = "book-title";
      titleEl.textContent = book.title;
      const fmtTag = doc.createElement("span");
      fmtTag.className = "format-tag";
      fmtTag.textContent = (book.format || "book").toUpperCase();
      titleRow.appendChild(titleEl);
      titleRow.appendChild(fmtTag);

      const metaRow = doc.createElement("div");
      metaRow.className = "book-meta-row";
      const metaParts = [];
      if (book.author) metaParts.push(book.author);
      metaParts.push(`Ch ${book.current_chapter + 1}/${book.total_chapters}`);
      if (book.total_pages) metaParts.push(`${book.total_pages} pp`);
      metaParts.push(formatWordCount(book.total_words));
      metaParts.push(`${book.percent}%`);
      metaParts.push(formatReadingEta(book.total_words - book.global_word_offset, book.wpm));
      metaRow.textContent = metaParts.join(" · ");

      info.appendChild(titleRow);
      info.appendChild(metaRow);

      const actions = doc.createElement("div");
      actions.className = "book-card-actions";

      const readBtn = doc.createElement("button");
      readBtn.type = "button";
      readBtn.className = "btn btn-primary btn-sm book-open-btn";
      readBtn.textContent = book.global_word_offset > 0 ? "Continue" : "Read";
      readBtn.addEventListener("click", () => {
        void openBookChapter(book.id, book.current_chapter, null);
      });

      const chaptersBtn = doc.createElement("button");
      chaptersBtn.type = "button";
      chaptersBtn.className = "btn btn-tonal btn-sm book-chapters-btn";
      chaptersBtn.textContent = "Chapters";
      chaptersBtn.addEventListener("click", () => {
        void inspectBook(book.id);
      });

      const delBtn = doc.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-ghost btn-sm book-delete-btn";
      delBtn.textContent = "Delete";
      delBtn.addEventListener("click", async () => {
        try {
          showBooksError("");
          const updated = await invoke("delete_book", { book_id: book.id });
          if (inspectedBookIndex?.summary?.id === book.id) {
            inspectedBookIndex = null;
            renderBookDetail();
          }
          booksCatalog = updated;
          renderBooksShelf();
        } catch (err) {
          showBooksError(String(err));
        }
      });

      actions.appendChild(readBtn);
      actions.appendChild(chaptersBtn);
      actions.appendChild(delBtn);

      top.appendChild(info);
      top.appendChild(actions);

      const track = doc.createElement("div");
      track.className = "book-progress-track";
      const fill = doc.createElement("div");
      fill.className = "book-progress-fill";
      fill.style.width = `${Math.min(100, Math.max(0, book.percent || 0))}%`;
      track.appendChild(fill);

      li.appendChild(top);
      li.appendChild(track);
      els.booksList.appendChild(li);
    }
  }

  async function refreshBooksCatalog() {
    try {
      booksCatalog = await invoke("list_books");
      renderBooksShelf();
      if (inspectedBookIndex?.summary?.id) {
        try {
          inspectedBookIndex = await invoke("get_book_index", {
            book_id: inspectedBookIndex.summary.id,
          });
          renderBookDetail();
        } catch {
          inspectedBookIndex = null;
          renderBookDetail();
        }
      }
    } catch {
      // Ignore if test transport doesn't implement list_books
    }
  }

  async function inspectBook(bookId) {
    try {
      showBooksError("");
      inspectedBookIndex = await invoke("get_book_index", { book_id: bookId });
      if (els.chapterSearchInput) els.chapterSearchInput.value = "";
      clearBookFullSearch();
      setBookDetailTab("chapters");
      renderBookDetail();
      void refreshInspectedBookBookmarks(bookId);
      try {
        els.bookDetailCard?.scrollIntoView?.({ behavior: "smooth", block: "nearest" });
      } catch {}
    } catch (err) {
      showBooksError(String(err));
    }
  }

  const STREAM_CHUNK_BYTES = 1536 * 1024; // 1.5 MB per chunk to keep WebView RAM tiny

  async function streamFileChunks(file, onProgress = null) {
    const uploadId = await invoke("begin_file_upload", { filename: file.name });
    try {
      const total = file.size || 0;
      let offset = 0;
      while (offset < total) {
        const end = Math.min(total, offset + STREAM_CHUNK_BYTES);
        const sliceBuf = await file.slice(offset, end).arrayBuffer();
        const chunk_b64 = arrayBufferToBase64(sliceBuf);
        await invoke("append_file_chunk", { upload_id: uploadId, chunk_b64 });
        offset = end;
        if (onProgress && total > 0) {
          onProgress(Math.min(100, Math.round((offset / total) * 100)));
        }
      }
      return uploadId;
    } catch (err) {
      try {
        await invoke("cancel_file_upload", { upload_id: uploadId });
      } catch {}
      throw err;
    }
  }

  async function importBookFile(file) {
    if (!file || isIndexingBook) return;
    try {
      showBooksError("");
      setBookIndexing(true, `Preparing "${file.name}"…`);
      let indexed;
      let rawPdfBuf = null;
      const isPdf = /\.pdf$/i.test(file.name || "");
      if ((file.size || 0) > STREAM_CHUNK_BYTES && typeof file.slice === "function") {
        const uploadId = await streamFileChunks(file, (pct) => {
          setBookIndexing(true, `Streaming "${file.name}" (${pct}%)…`);
        });
        setBookIndexing(true, `Indexing "${file.name}" into compressed chapters…`);
        indexed = await invoke("finish_book_upload", { upload_id: uploadId });
      } else {
        setBookIndexing(true, `Indexing "${file.name}" into compressed chapters…`);
        rawPdfBuf = await file.arrayBuffer();
        const bytes_b64 = arrayBufferToBase64(rawPdfBuf);
        indexed = await invoke("import_book_b64", {
          filename: file.name,
          bytes_b64,
        });
      }

      // If Rust detected 0-word/CIDFont pages on a PDF, immediately probe with bundled PDF.js
      // (<200 ms for scanned books; extracts full selectable text for complex digital eBook PDFs!)
      if (isPdf && (indexed?.summary?.scanned_pages_count || 0) > 0) {
        try {
          setBookIndexing(true, `Checking PDF text layer with PDF.js…`);
          const pdfBytes = rawPdfBuf
            ? new Uint8Array(rawPdfBuf)
            : new Uint8Array(await file.arrayBuffer());
          const updates = await pdfOcr.recoverDigitalPdfBook(pdfBytes, indexed, (msg) =>
            setBookIndexing(true, msg)
          );
          if (updates.length > 0) {
            setBookIndexing(
              true,
              `Compressing & caching ${updates.length} chapter${updates.length === 1 ? "" : "s"}…`
            );
            indexed = await invoke("hydrate_book_chapters", {
              book_id: indexed.summary.id,
              updates,
            });
          }
        } catch {
          // Keep indexed chapters with needs_ocr so user can run per-chapter Tesseract OCR
        }
      }

      inspectedBookIndex = indexed;
      if (els.chapterSearchInput) els.chapterSearchInput.value = "";
      clearBookFullSearch();
      setBookDetailTab("chapters");
      await refreshBooksCatalog();
      renderBookDetail();
      void refreshInspectedBookBookmarks(indexed.summary.id);
    } catch (err) {
      showBooksError(String(err));
    } finally {
      setBookIndexing(false);
    }
  }

  async function openBookChapter(bookId, chapterIndex = null, startWordIndex = null) {
    try {
      showBooksError("");
      cancelChapterAutoRoll();
      if (isBraking) {
        isBraking = false;
        preBrakeWpm = null;
        els.liveWpmBadge?.classList.remove("is-braking");
      }
      await flushPrefetchQueue(false);
      await persistPreferences();
      const token = timerGuard.nextToken();
      const args = { book_id: bookId };
      if (chapterIndex !== null && chapterIndex !== undefined) {
        args.chapter_index = chapterIndex;
      }
      if (startWordIndex !== null && startWordIndex !== undefined) {
        args.start_word_index = startWordIndex;
      }
      const started = await invoke("open_book_chapter", args);
      if (!timerGuard.isCurrent(token)) return;
      activeBookContext = started.book || null;
      lastDisplayedWordIndex = started.snapshot.index ?? 0;
      showScreen("reader");
      applySnapshot(started.snapshot);
      syncBookReaderUi(started.snapshot.index);
      focusReaderStageSmooth();
      void refreshBookmarks();
      if (started.snapshot.state?.kind === "countdown") {
        scheduleCountdown(token);
      } else if (started.snapshot.state?.kind === "playing") {
        void runPlaybackLoop(token);
      }
    } catch (err) {
      showBooksError(String(err));
    }
  }

  function isScientificModeActive() {
    return Boolean(
      els.toggleNoiseFilter?.checked ||
        els.togglePhraseChunk?.checked ||
        els.toggleSplitLong?.checked
    );
  }

  function formatElapsed(ms) {
    const totalSecs = Math.max(0, Math.round((ms || 0) / 1000));
    const mins = Math.floor(totalSecs / 60);
    const secs = totalSecs % 60;
    return mins > 0 ? `${mins}m ${secs}s` : `${secs}s`;
  }

  function setWordText(left, focal, right, useOrpLayout = false, isCitationBadge = false) {
    if (els.quarantineCard) els.quarantineCard.classList.add("hidden");
    if (els.summaryCard) els.summaryCard.classList.add("hidden");
    els.wordDisplay.classList.remove("hidden");
    const isOrp = Boolean(useOrpLayout) && !isCitationBadge;
    els.wordDisplay.classList.toggle("orp-mode", isOrp);
    els.wordDisplay.classList.toggle("citation-badge", Boolean(isCitationBadge));
    els.wordLeft.textContent = left;
    els.wordFocal.textContent = focal;
    els.wordRight.textContent = right;

    // Auto-fit font size around true 50% center on narrow viewports or long words so text never clips
    const stageWidth = els.wordDisplay.parentElement?.clientWidth || 0;
    if (stageWidth > 0 && !isCitationBadge) {
      const usableW = Math.max(120, stageWidth - 36);
      const ratio = 0.5;
      const charFactor = 0.64;
      const totalChars = Math.max(1, left.length + focal.length + right.length);
      let maxFitPx = usableW / (totalChars * charFactor);
      if (isOrp) {
        const maxLeftPx = (usableW * ratio) / (Math.max(1, left.length + 0.6) * charFactor);
        const maxRightPx = (usableW * (1 - ratio)) / (Math.max(1, right.length + 0.6) * charFactor);
        maxFitPx = Math.min(maxFitPx, maxLeftPx, maxRightPx);
      }
      const clampedPx = Math.max(15, Math.floor(maxFitPx));
      els.wordDisplay.style.fontSize = `min(var(--reader-font-size, clamp(2.1rem, 6vw, 3.8rem)), ${clampedPx}px)`;
    } else {
      els.wordDisplay.style.fontSize = "";
    }
  }

  function showQuarantineCard(title, body, kind = "") {
    if (!els.quarantineCard) return;
    if (els.summaryCard) els.summaryCard.classList.add("hidden");
    els.wordDisplay.classList.add("hidden");
    els.quarantineTitle.textContent = title || "Paused";

    if (kind === "media_card" && els.quarantineMedia) {
      els.quarantineBody.classList.add("hidden");
      els.quarantineMedia.classList.remove("hidden");
      els.quarantineMedia.innerHTML = "";

      const lines = String(body || "").split("\n");
      const url = (lines[0] || "").trim();
      const caption = lines.slice(1).join(" ").trim();
      const lowerUrl = url.toLowerCase();

      if (title === "Image" && url) {
        const img = doc.createElement("img");
        img.className = "quarantine-media-img";
        img.src = url;
        img.alt = caption || "Article image";
        img.loading = "lazy";
        img.referrerPolicy = "no-referrer";
        els.quarantineMedia.appendChild(img);
      } else if (title === "Video" && url) {
        const isDirectVideo = /\.(mp4|webm|ogg|ogv)(\?|$)/i.test(lowerUrl);
        if (isDirectVideo) {
          const video = doc.createElement("video");
          video.className = "quarantine-media-video";
          video.src = url;
          video.controls = true;
          video.playsInline = true;
          els.quarantineMedia.appendChild(video);
        } else {
          const iframe = doc.createElement("iframe");
          iframe.className = "quarantine-media-iframe";
          iframe.src = url;
          iframe.loading = "lazy";
          iframe.referrerPolicy = "no-referrer";
          iframe.allowFullscreen = true;
          iframe.title = caption || "Embedded video";
          els.quarantineMedia.appendChild(iframe);
        }
      }

      if (caption) {
        const cap = doc.createElement("p");
        cap.className = "quarantine-media-caption";
        cap.textContent = caption;
        els.quarantineMedia.appendChild(cap);
      }

      if (url) {
        const link = doc.createElement("a");
        link.className = "quarantine-media-link";
        link.href = url;
        link.target = "_blank";
        link.rel = "noopener noreferrer";
        link.textContent =
          title === "Image"
            ? "Open original image ↗"
            : title === "Video"
              ? "Open video link ↗"
              : `Open embed (${url}) ↗`;
        els.quarantineMedia.appendChild(link);
      }
    } else if (kind === "table_card" && els.quarantineMedia) {
      els.quarantineBody.classList.add("hidden");
      els.quarantineMedia.classList.remove("hidden");
      els.quarantineMedia.innerHTML = "";

      const rawRows = String(body || "")
        .split("\n")
        .map((line) =>
          line
            .trim()
            .replace(/^\|/, "")
            .replace(/\|$/, "")
            .split("|")
            .map((cell) => cell.trim())
        )
        .filter((cells) => {
          // Drop markdown separator lines like |---|---| and empty rows
          if (cells.length === 0 || cells.every((c) => !c)) return false;
          return !cells.every((c) => /^[:\-\s]+$/.test(c));
        });

      if (rawRows.length > 0) {
        const wrap = doc.createElement("div");
        wrap.className = "quarantine-table-wrap";
        const table = doc.createElement("table");
        table.className = "quarantine-table";

        const thead = doc.createElement("thead");
        const headTr = doc.createElement("tr");
        for (const cell of rawRows[0]) {
          const th = doc.createElement("th");
          th.textContent = cell;
          headTr.appendChild(th);
        }
        thead.appendChild(headTr);
        table.appendChild(thead);

        if (rawRows.length > 1) {
          const tbody = doc.createElement("tbody");
          for (const row of rawRows.slice(1)) {
            const tr = doc.createElement("tr");
            for (const cell of row) {
              const td = doc.createElement("td");
              td.textContent = cell;
              tr.appendChild(td);
            }
            tbody.appendChild(tr);
          }
          table.appendChild(tbody);
        }

        wrap.appendChild(table);
        els.quarantineMedia.appendChild(wrap);
      } else {
        els.quarantineMedia.classList.add("hidden");
        els.quarantineBody.classList.remove("hidden");
        els.quarantineBody.textContent = body || "";
      }
    } else {
      if (els.quarantineMedia) {
        els.quarantineMedia.classList.add("hidden");
        els.quarantineMedia.innerHTML = "";
      }
      els.quarantineBody.classList.remove("hidden");
      els.quarantineBody.textContent = body || "";
    }

    els.quarantineCard.classList.remove("hidden");
  }

  function cancelChapterAutoRoll() {
    if (autoRollTimer !== null) {
      win.clearTimeout(autoRollTimer);
      autoRollTimer = null;
    }
    els.summaryAutorollRow?.classList.add("hidden");
  }

  function showSummaryCard(stats) {
    if (!els.summaryCard) return;
    cancelChapterAutoRoll();
    if (els.quarantineCard) els.quarantineCard.classList.add("hidden");
    els.wordDisplay.classList.add("hidden");
    if (els.statWords) els.statWords.textContent = String(stats?.words_read ?? 0);
    if (els.statAvgWpm) els.statAvgWpm.textContent = String(stats?.average_wpm ?? currentTargetWpm);
    if (els.statElapsed) els.statElapsed.textContent = formatElapsed(stats?.elapsed_ms ?? 0);
    if (activeBookContext) {
      const chNum = activeBookContext.chapter_index + 1;
      if (els.summaryTitle) {
        els.summaryTitle.textContent = activeBookContext.has_next_chapter
          ? `Chapter ${chNum} Complete`
          : "Book Complete";
      }
      if (els.summaryNextChapterBtn) {
        els.summaryNextChapterBtn.classList.toggle("hidden", !activeBookContext.has_next_chapter);
      }
      if (els.summaryRestartBtn) {
        els.summaryRestartBtn.classList.toggle("btn-primary", !activeBookContext.has_next_chapter);
        els.summaryRestartBtn.classList.toggle("btn-tonal", activeBookContext.has_next_chapter);
      }
      if (els.summaryLibraryBtn) els.summaryLibraryBtn.textContent = "Back to Books";

      const shouldAutoRoll =
        activeBookContext.has_next_chapter && Boolean(els.toggleAutoRoll?.checked ?? true);
      if (shouldAutoRoll && autoRollDelayMs > 0) {
        const nextBookId = activeBookContext.book_id;
        const nextChIdx = activeBookContext.chapter_index + 1;
        const secs = Math.max(1, Math.round(autoRollDelayMs / 1000));
        if (els.summaryAutorollText) {
          els.summaryAutorollText.textContent = `Auto-rolling to Chapter ${nextChIdx + 1} in ${secs}s…`;
        }
        els.summaryAutorollRow?.classList.remove("hidden");
        autoRollTimer = win.setTimeout(() => {
          autoRollTimer = null;
          els.summaryAutorollRow?.classList.add("hidden");
          if (
            currentStateKind === "finished" &&
            activeBookContext &&
            activeBookContext.book_id === nextBookId &&
            activeBookContext.chapter_index + 1 === nextChIdx
          ) {
            void openBookChapter(nextBookId, nextChIdx, 0);
          }
        }, autoRollDelayMs);
      }
    } else {
      if (els.summaryTitle) els.summaryTitle.textContent = "Session Complete";
      els.summaryNextChapterBtn?.classList.add("hidden");
      if (els.summaryRestartBtn) {
        els.summaryRestartBtn.classList.add("btn-primary");
        els.summaryRestartBtn.classList.remove("btn-tonal");
      }
      if (els.summaryLibraryBtn) els.summaryLibraryBtn.textContent = "Back to Library";
    }
    els.summaryCard.classList.remove("hidden");
  }

  function updateChart() {
    renderSpeedChart(els.speedChartSvg, speedSamples, currentTargetWpm);
    if (els.chartMeta) {
      if (speedSamples.length === 0) {
        els.chartMeta.textContent = "0 samples";
      } else {
        const wpms = speedSamples.map((s) => s.wpm);
        const minW = Math.min(...wpms);
        const avgW = Math.round(wpms.reduce((a, b) => a + b, 0) / wpms.length);
        els.chartMeta.textContent = `MIN ${minW} · AVG ${avgW} · TGT ${currentTargetWpm}`;
      }
    }
  }

  function updateProgress(index, total) {
    currentTotalTokens = total || 0;
    const { percent, label } = formatProgress(index, total);
    const usesFrames = Boolean(
      els.togglePhraseChunk?.checked || els.toggleSplitLong?.checked
    );
    els.progressLabel.textContent = usesFrames
      ? label.replace(" (", " frames (")
      : label;
    els.progressBar.style.width = `${percent}%`;
    els.progressTrack?.setAttribute("aria-valuenow", String(percent));
    if (activeBookContext) {
      syncBookReaderUi(index);
    }
  }

  function syncWpmUi(targetWpm, effectiveWpm = targetWpm) {
    currentTargetWpm = targetWpm;
    els.wpmInput.value = String(targetWpm);
    els.settingsWpmSlider.value = String(targetWpm);
    els.readerWpmSlider.value = String(targetWpm);
    els.readerWpmValue.textContent = `${targetWpm} WPM`;
    els.liveWpmBadge.textContent = `${effectiveWpm} WPM`;
  }

  function renderBookmarks(list) {
    currentBookmarks = Array.isArray(list) ? list : [];
    if (!els.bookmarksList) return;
    els.bookmarksList.innerHTML = "";
    if (els.bookmarksCount) {
      els.bookmarksCount.textContent = `${currentBookmarks.length} saved`;
    }
    els.bookmarksEmpty?.classList.toggle("hidden", currentBookmarks.length > 0);
    for (const bm of currentBookmarks) {
      const li = doc.createElement("li");
      li.className = "history-item";
      const btn = doc.createElement("button");
      btn.type = "button";
      btn.className = "history-load-btn";
      const quote = doc.createElement("span");
      quote.className = "history-snippet";
      quote.textContent = `"${bm.sentence}"`;
      const meta = doc.createElement("span");
      meta.className = "history-meta";
      meta.textContent = bm.section_path
        ? `${bm.section_path} · Word ${bm.index}`
        : `Word ${bm.index}`;
      btn.appendChild(quote);
      btn.appendChild(meta);
      btn.addEventListener("click", () => void handleJumpToIndex(bm.index));

      const delBtn = doc.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-ghost btn-sm";
      delBtn.textContent = "Delete";
      delBtn.addEventListener("click", async () => {
        const updated = await invoke("delete_bookmark", { id: bm.id });
        renderBookmarks(updated);
      });

      li.appendChild(btn);
      li.appendChild(delBtn);
      els.bookmarksList.appendChild(li);
    }
  }

  async function refreshBookmarks() {
    try {
      const list = await invoke("get_bookmarks");
      renderBookmarks(list);
    } catch {
      renderBookmarks([]);
    }
  }

  async function handleBookmarkCurrent() {
    try {
      await flushPrefetchQueue(true);
      const list = await invoke("bookmark_current");
      renderBookmarks(list);
      if (activeBookContext?.book_id && inspectedBookIndex?.summary?.id === activeBookContext.book_id) {
        void refreshInspectedBookBookmarks(activeBookContext.book_id);
      }
      if (els.bookmarkBtn) {
        els.bookmarkBtn.textContent = "★ Saved";
        win.setTimeout(() => {
          if (els.bookmarkBtn) els.bookmarkBtn.textContent = "☆ Bookmark";
        }, 900);
      }
    } catch {
      // Ignore if no active sentence
    }
  }

  async function handleCopyBookmarksMarkdown() {
    if (!currentBookmarks.length) return;
    const md = currentBookmarks
      .map((bm) => {
        const prefix = bm.section_path ? `**[${bm.section_path}]** ` : "";
        return `- ${prefix}"${bm.sentence}" *(word ${bm.index})*`;
      })
      .join("\n");
    try {
      await win.navigator?.clipboard?.writeText(md);
      if (els.copyBookmarksMdBtn) {
        els.copyBookmarksMdBtn.textContent = "Copied!";
        win.setTimeout(() => {
          if (els.copyBookmarksMdBtn) els.copyBookmarksMdBtn.textContent = "Copy Markdown";
        }, 1200);
      }
    } catch {
      // Clipboard API unavailable in headless test env
    }
  }

  function openTocModal() {
    if (!els.tocModal || !els.tocList) return;
    els.tocList.innerHTML = "";

    if (activeBookContext && Array.isArray(activeBookContext.chapters) && activeBookContext.chapters.length > 0) {
      els.tocEmpty?.classList.add("hidden");
      for (const ch of activeBookContext.chapters) {
        const li = doc.createElement("li");
        const btn = doc.createElement("button");
        btn.type = "button";
        btn.className =
          ch.index === activeBookContext.chapter_index
            ? "toc-item-btn is-active"
            : "toc-item-btn";
        const label = doc.createElement("span");
        label.textContent = `${String(ch.index + 1).padStart(2, "0")}. ${ch.title}`;
        const pct = doc.createElement("span");
        pct.className = "toc-percent";
        pct.textContent = `${ch.percent}%`;
        btn.appendChild(label);
        btn.appendChild(pct);
        btn.addEventListener("click", () => {
          closeTocModal();
          void openBookChapter(activeBookContext.book_id, ch.index, 0);
        });
        li.appendChild(btn);
        els.tocList.appendChild(li);
      }
      els.tocModal.classList.remove("hidden");
      return;
    }

    const hasItems = currentToc.length > 0;
    els.tocEmpty?.classList.toggle("hidden", hasItems);
    for (const entry of currentToc) {
      const li = doc.createElement("li");
      const btn = doc.createElement("button");
      btn.type = "button";
      btn.className =
        entry.section_path === currentSectionPath
          ? "toc-item-btn is-active"
          : "toc-item-btn";
      const label = doc.createElement("span");
      label.textContent = entry.section_path;
      const pct = doc.createElement("span");
      pct.className = "toc-percent";
      pct.textContent = `${entry.percent}%`;
      btn.appendChild(label);
      btn.appendChild(pct);
      btn.addEventListener("click", () => {
        closeTocModal();
        void handleJumpToIndex(entry.index);
      });
      li.appendChild(btn);
      els.tocList.appendChild(li);
    }
    els.tocModal.classList.remove("hidden");
  }

  function closeTocModal() {
    els.tocModal?.classList.add("hidden");
  }

  function applySnapshot(snap) {
    if (Array.isArray(snap.toc)) {
      currentToc = snap.toc;
      renderProgressSectionMarks();
    }
    setReaderState(snap.state?.kind ?? "idle");
    updateProgress(snap.index, snap.total);
    syncWpmUi(snap.target_wpm, snap.effective_wpm);
    setTheatreMode(currentStateKind === "playing" || currentStateKind === "countdown");
    updateAmbientContext(
      snap.section_path,
      snap.current_sentence,
      currentStateKind === "paused",
      snap.current_sentence_tokens,
      snap.prev_sentence_tokens,
      snap.next_sentence_tokens,
      snap.current_sentence_idx
    );
    renderOutlineTray();
    if (Array.isArray(snap.speed_samples)) {
      speedSamples = snap.speed_samples;
      updateChart();
    }

    if (currentStateKind === "countdown") {
      els.pauseBtn.textContent = "Pause";
      setWordText("", `Starting in ${snap.state.remaining}...`, "", false);
    } else if (currentStateKind === "playing") {
      els.pauseBtn.textContent = "Pause";
    } else if (currentStateKind === "paused") {
      els.pauseBtn.textContent = "Resume";
      if (snap.current_word) {
        const left = snap.current_left ?? "";
        const focal = snap.current_focal || snap.current_word;
        const right = snap.current_right ?? "";
        setWordText(left, focal, right, orpEnabled);
      } else {
        setWordText("", "Paused", "", false);
      }
    } else if (currentStateKind === "finished") {
      els.pauseBtn.textContent = "Pause";
      showSummaryCard(snap.stats);
    } else {
      els.pauseBtn.textContent = "Pause";
    }
  }

  function readPreferencesFromUi() {
    const wpm = sanitizeWpm(els.wpmInput.value);
    if (isScientificModeActive()) {
      scientificWpm = wpm;
    } else {
      standardWpm = wpm;
    }
    return {
      wpm,
      orp_enabled: Boolean(els.toggleOrp?.checked ?? true),
      soft_start_enabled: Boolean(els.toggleSoftStart?.checked ?? true),
      punctuation_pacing_enabled: Boolean(els.togglePunctuation?.checked ?? true),
      soft_start_words: softStartWords,
      theme: currentTheme,
      show_speed_chart: showSpeedChart,
      filter_academic_noise: Boolean(els.toggleNoiseFilter?.checked ?? false),
      phrase_chunking_enabled: Boolean(els.togglePhraseChunk?.checked ?? false),
      split_long_words_enabled: Boolean(els.toggleSplitLong?.checked ?? false),
      font_scale: els.fontScaleSelect?.value ?? "default",
      countdown_seconds: Number.parseInt(els.countdownSelect?.value ?? "3", 10) || 0,
      resume_countdown_enabled: Boolean(els.toggleResumeCountdown?.checked ?? false),
      theatre_mode_enabled: Boolean(els.toggleTheatreMode?.checked ?? true),
      show_media_cards: Boolean(els.toggleMediaCards?.checked ?? true),
      edge_tap_zones_enabled: Boolean(els.toggleEdgeTap?.checked ?? true),
      auto_roll_chapters_enabled: Boolean(els.toggleAutoRoll?.checked ?? true),
      adaptive_cruise_enabled: Boolean(els.toggleAdaptiveCruise?.checked ?? false),
      has_seen_tour: hasSeenTour,
      standard_wpm: standardWpm,
      scientific_wpm: scientificWpm,
      reader_panel_order: readerPanelOrder,
      hidden_reader_panels: Array.from(hiddenReaderPanels),
    };
  }

  async function persistPreferences() {
    const prefs = readPreferencesFromUi();
    orpEnabled = prefs.orp_enabled;
    await invoke("save_preferences", { prefs });
  }

  async function refreshConfig() {
    const cfg = await invoke("load_config");
    const prefs = cfg?.preferences ?? {};
    const wpm = sanitizeWpm(prefs.wpm ?? 260);
    standardWpm = sanitizeWpm(prefs.standard_wpm ?? wpm);
    scientificWpm = sanitizeWpm(prefs.scientific_wpm ?? wpm);
    orpEnabled = prefs.orp_enabled ?? true;
    softStartWords = prefs.soft_start_words ?? 15;
    applyTheme(prefs.theme ?? "dark");
    applyChartVisibility(prefs.show_speed_chart ?? true);
    if (els.toggleOrp) els.toggleOrp.checked = orpEnabled;
    if (els.toggleSoftStart) els.toggleSoftStart.checked = prefs.soft_start_enabled ?? true;
    if (els.togglePunctuation) els.togglePunctuation.checked = prefs.punctuation_pacing_enabled ?? true;
    if (els.toggleNoiseFilter) els.toggleNoiseFilter.checked = prefs.filter_academic_noise ?? false;
    if (els.togglePhraseChunk) els.togglePhraseChunk.checked = prefs.phrase_chunking_enabled ?? false;
    if (els.toggleSplitLong) els.toggleSplitLong.checked = prefs.split_long_words_enabled ?? false;
    applyFontScale(prefs.font_scale ?? "default");
    applyPanelLayout(
      prefs.reader_panel_order ?? DEFAULT_PANEL_ORDER,
      prefs.hidden_reader_panels ?? DEFAULT_HIDDEN_PANELS
    );
    if (els.countdownSelect) {
      els.countdownSelect.value = String(prefs.countdown_seconds ?? 3);
    }
    if (els.toggleResumeCountdown) {
      els.toggleResumeCountdown.checked = Boolean(prefs.resume_countdown_enabled ?? false);
    }
    if (els.toggleTheatreMode) {
      els.toggleTheatreMode.checked = Boolean(prefs.theatre_mode_enabled ?? true);
    }
    if (els.toggleMediaCards) {
      els.toggleMediaCards.checked = Boolean(prefs.show_media_cards ?? true);
    }
    if (els.toggleEdgeTap) {
      els.toggleEdgeTap.checked = Boolean(prefs.edge_tap_zones_enabled ?? true);
    }
    if (els.toggleAutoRoll) {
      els.toggleAutoRoll.checked = Boolean(prefs.auto_roll_chapters_enabled ?? true);
    }
    if (els.toggleAdaptiveCruise) {
      els.toggleAdaptiveCruise.checked = Boolean(prefs.adaptive_cruise_enabled ?? false);
    }
    hasSeenTour = Boolean(prefs.has_seen_tour ?? false);
    syncWpmUi(wpm);
    renderHistory(cfg?.history ?? []);
    return cfg;
  }

  function renderHistory(history) {
    els.historyList.innerHTML = "";
    const pinnedCount = history.filter((i) => i.pinned).length;
    const unpinnedCount = history.length - pinnedCount;
    els.historyCount.textContent =
      pinnedCount > 0 ? `${history.length} saved (${pinnedCount} pinned)` : `${history.length} saved`;
    els.historyEmpty.classList.toggle("hidden", history.length > 0);
    if (els.clearHistoryBtn) {
      els.clearHistoryBtn.classList.toggle("hidden", unpinnedCount === 0);
      els.clearHistoryBtn.textContent = pinnedCount > 0 ? "Clear Unpinned" : "Delete All";
    }

    for (const item of history) {
      const li = doc.createElement("li");
      li.className = item.pinned ? "history-item is-pinned" : "history-item";
      li.dataset.id = item.id;

      const pinBtn = doc.createElement("button");
      pinBtn.type = "button";
      pinBtn.className = item.pinned
        ? "btn btn-sm history-pin-btn is-pinned"
        : "btn btn-ghost btn-sm history-pin-btn";
      pinBtn.textContent = item.pinned ? "★" : "☆";
      pinBtn.setAttribute("aria-pressed", String(Boolean(item.pinned)));
      pinBtn.setAttribute("aria-label", item.pinned ? "Unpin favorite" : "Pin favorite");
      pinBtn.title = item.pinned
        ? "Pinned favorite (kept when clearing history)"
        : "Pin favorite so it is never auto-cleared";
      pinBtn.addEventListener("click", async () => {
        try {
          const updatedCfg = await invoke("toggle_pin_history_item", { id: item.id });
          renderHistory(updatedCfg.history ?? []);
        } catch (err) {
          showError(String(err));
        }
      });

      const loadBtn = doc.createElement("button");
      loadBtn.type = "button";
      loadBtn.className = "history-load-btn";
      const pct = item.total_words > 0 ? Math.round((item.index / item.total_words) * 100) : 0;
      const snippetRow = doc.createElement("span");
      snippetRow.className = "history-snippet-row";
      const snippetSpan = doc.createElement("span");
      snippetSpan.className = "history-snippet";
      snippetSpan.textContent = item.snippet;
      snippetRow.appendChild(snippetSpan);
      if (item.pinned) {
        const tag = doc.createElement("span");
        tag.className = "format-tag";
        tag.textContent = "PINNED";
        snippetRow.appendChild(tag);
      }
      const metaSpan = doc.createElement("span");
      metaSpan.className = "history-meta";
      metaSpan.textContent = `Word ${item.index}/${item.total_words} (${pct}%) · ${item.wpm} WPM`;
      loadBtn.appendChild(snippetRow);
      loadBtn.appendChild(metaSpan);

      loadBtn.addEventListener("click", async () => {
        try {
          showError("");
          const loaded = await invoke("load_history_text", { id: item.id });
          els.userInput.value = loaded.text;
          syncWpmUi(sanitizeWpm(loaded.entry.wpm));
        } catch (err) {
          showError(String(err));
        }
      });

      const delBtn = doc.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-ghost btn-sm history-delete-btn";
      delBtn.textContent = "Delete";
      delBtn.addEventListener("click", async () => {
        try {
          const updatedCfg = await invoke("delete_history_item", { id: item.id });
          renderHistory(updatedCfg.history ?? []);
        } catch (err) {
          showError(String(err));
        }
      });

      li.appendChild(pinBtn);
      li.appendChild(loadBtn);
      li.appendChild(delBtn);
      els.historyList.appendChild(li);
    }
  }

  async function flushPrefetchQueue(syncCursor = true) {
    if (!prefetchedFrames.length) return;
    const unconsumed = prefetchedFrames.length;
    let unconsumedMs = 0;
    for (const f of prefetchedFrames) {
      unconsumedMs += Number(f.delay_ms) || 0;
    }
    prefetchedFrames = [];
    if (syncCursor && batchPrefetchSupported) {
      try {
        await invoke("sync_prefetch_cursor", {
          displayed_index: lastDisplayedWordIndex,
          unconsumed,
          unconsumed_ms: unconsumedMs,
        });
      } catch {
        // Ignore on minimal mock transports without sync_prefetch_cursor
      }
    }
  }

  async function pullNextFrame() {
    if (prefetchedFrames.length > 0) {
      return prefetchedFrames.shift();
    }
    if (batchPrefetchSupported) {
      try {
        const batch = await invoke("next_words", { count: PREFETCH_BATCH_SIZE });
        if (Array.isArray(batch)) {
          if (batch.length === 0) return null;
          prefetchedFrames = batch.slice(1);
          return batch[0];
        }
      } catch {
        batchPrefetchSupported = false;
      }
    }
    return invoke("next_word");
  }

  async function engageBrake() {
    if (isBraking || currentStateKind !== "playing") return;
    isBraking = true;
    preBrakeWpm = currentTargetWpm;
    const brakeWpm = sanitizeWpm(Math.round(preBrakeWpm * 0.5));
    els.liveWpmBadge?.classList.add("is-braking");
    if (els.liveWpmBadge) els.liveWpmBadge.textContent = `${brakeWpm} WPM · BRAKE`;
    try {
      await flushPrefetchQueue(true);
      if (!isBraking) return;
      await invoke("set_wpm", { wpm: brakeWpm });
    } catch {
      // Ignore if session stopped concurrently
    }
  }

  async function releaseBrake(restoreWpm = true) {
    if (!isBraking) return;
    const target = preBrakeWpm ?? currentTargetWpm;
    isBraking = false;
    preBrakeWpm = null;
    els.liveWpmBadge?.classList.remove("is-braking");
    if (els.liveWpmBadge) els.liveWpmBadge.textContent = `${target} WPM`;
    if (!restoreWpm) return;
    try {
      await flushPrefetchQueue(true);
      const snap = await invoke("set_wpm", { wpm: target });
      syncWpmUi(snap.target_wpm, snap.effective_wpm);
    } catch {
      // Ignore if session stopped concurrently
    }
  }

  async function runPlaybackLoop(token) {
    if (!timerGuard.isCurrent(token)) return;
    const frame = await pullNextFrame();
    if (!timerGuard.isCurrent(token)) return;

    if (!frame) {
      if (isBraking) {
        await releaseBrake(false);
      }
      const snap = await invoke("get_snapshot");
      if (!timerGuard.isCurrent(token)) return;
      applySnapshot(snap);
      return;
    }

    lastDisplayedWordIndex = frame.index;
    setReaderState(frame.state?.kind ?? "playing");
    setTheatreMode(currentStateKind === "playing");
    updateAmbientContext(frame.section_path, frame.current_sentence, currentStateKind === "paused");
    updateProgress(frame.index + 1, frame.total);
    els.liveWpmBadge.textContent = isBraking
      ? `${frame.effective_wpm} WPM · BRAKE`
      : `${frame.effective_wpm} WPM`;
    if (speedSamples.length >= 200) {
      speedSamples.shift();
    }
    speedSamples.push({ word_index: frame.index, wpm: frame.effective_wpm });
    updateChart();

    const isCard =
      frame.kind === "math_card" ||
      frame.kind === "table_card" ||
      frame.kind === "media_card" ||
      frame.kind === "section_checkpoint";

    if (isCard && currentStateKind === "paused") {
      prefetchedFrames = [];
      if (isBraking) await releaseBrake(true);
      timerGuard.cancel();
      els.pauseBtn.textContent = "Resume";
      showQuarantineCard(frame.card_title, frame.card_body, frame.kind);
      return;
    }

    const isBadge = frame.kind === "citation_badge";
    setWordText(frame.left, frame.focal, frame.right, orpEnabled && !isBadge, isBadge);

    timerGuard.schedule(token, frame.delay_ms, () => {
      void runPlaybackLoop(token);
    });
  }

  function scheduleCountdown(token) {
    timerGuard.schedule(token, countdownIntervalMs, async () => {
      if (!timerGuard.isCurrent(token)) return;
      const snap = await invoke("tick_countdown");
      if (!timerGuard.isCurrent(token)) return;
      applySnapshot(snap);
      if (snap.state?.kind === "countdown") {
        scheduleCountdown(token);
      } else if (snap.state?.kind === "playing") {
        void runPlaybackLoop(token);
      }
    });
  }

  function focusReaderStageSmooth() {
    const stage = els.readerScreen?.querySelector(".reader-stage");
    if (!stage) return;
    stage.classList.remove("is-refocusing", "is-pause-settling");
    void stage.offsetWidth;
    stage.classList.add("is-refocusing");
    try {
      stage.scrollIntoView?.({ behavior: "smooth", block: "center" });
    } catch {
      // Ignore in non-scrolling DOM test harnesses
    }
    win.setTimeout(() => stage.classList.remove("is-refocusing"), 740);
  }

  function animatePauseSettle() {
    const stage = els.readerScreen?.querySelector(".reader-stage");
    if (!stage) return;
    stage.classList.remove("is-refocusing", "is-pause-settling");
    void stage.offsetWidth;
    stage.classList.add("is-pause-settling");
    win.setTimeout(() => stage.classList.remove("is-pause-settling"), 680);
  }

  async function handleStart(forceStartIndex = null) {
    const text = els.userInput.value;
    if (!text.trim()) {
      showError("Please paste or import some text before starting.");
      return;
    }
    showError("");
    cancelChapterAutoRoll();
    if (isBraking) {
      isBraking = false;
      preBrakeWpm = null;
      els.liveWpmBadge?.classList.remove("is-braking");
    }
    const wpm = sanitizeWpm(els.wpmInput.value);
    syncWpmUi(wpm);

    try {
      await flushPrefetchQueue(false);
      await persistPreferences();
      const token = timerGuard.nextToken();
      const args = forceStartIndex === null ? { text, wpm } : { text, wpm, start_index: forceStartIndex };
      const snap = await invoke("start_session", args);
      if (!timerGuard.isCurrent(token)) return;
      activeBookContext = null;
      lastDisplayedWordIndex = snap.index ?? 0;
      syncBookReaderUi(0);
      showScreen("reader");
      applySnapshot(snap);
      focusReaderStageSmooth();
      void refreshBookmarks();
      if (snap.state?.kind === "countdown") {
        scheduleCountdown(token);
      } else if (snap.state?.kind === "playing") {
        void runPlaybackLoop(token);
      }
    } catch (err) {
      showError(String(err));
    }
  }

  async function handlePauseToggle() {
    cancelChapterAutoRoll();
    if (currentStateKind === "playing" || currentStateKind === "countdown") {
      const viewport = els.readerScreen?.querySelector(".rsvp-viewport");
      const prevTop = viewport?.getBoundingClientRect?.().top ?? null;
      const token = timerGuard.nextToken();
      if (isBraking) {
        await releaseBrake(true);
        if (!timerGuard.isCurrent(token)) return;
      }
      await flushPrefetchQueue(true);
      if (!timerGuard.isCurrent(token)) return;
      const snap = await invoke("pause_session");
      if (!timerGuard.isCurrent(token)) return;
      applySnapshot(snap);
      animatePauseSettle();
      // Keep the reading stage anchored at the exact same vertical spot on screen when pausing
      if (prevTop !== null && viewport?.getBoundingClientRect) {
        const nextTop = viewport.getBoundingClientRect().top;
        const deltaY = nextTop - prevTop;
        if (Math.abs(deltaY) > 1) {
          win.scrollBy?.(0, deltaY);
        }
      }
    } else if (currentStateKind === "paused") {
      const token = timerGuard.nextToken();
      prefetchedFrames = [];
      const snap = await invoke("resume_session");
      if (!timerGuard.isCurrent(token)) return;
      applySnapshot(snap);
      focusReaderStageSmooth();
      if (snap.state?.kind === "countdown") {
        scheduleCountdown(token);
      } else if (snap.state?.kind === "playing") {
        void runPlaybackLoop(token);
      }
    }
  }

  async function handleStop() {
    const returnToBooks = activeBookContext !== null;
    cancelChapterAutoRoll();
    if (isBraking) {
      isBraking = false;
      preBrakeWpm = null;
      els.liveWpmBadge?.classList.remove("is-braking");
    }
    timerGuard.cancel();
    setTheatreMode(false);
    await flushPrefetchQueue(true);
    await invoke("stop_session");
    activeBookContext = null;
    syncBookReaderUi(0);
    setReaderState("idle");
    if (returnToBooks) {
      showScreen("books");
      await refreshBooksCatalog();
    } else {
      showScreen("settings");
      await refreshConfig();
    }
  }

  async function handleLiveWpmChange(rawWpm) {
    const wpm = sanitizeWpm(rawWpm);
    if (isScientificModeActive()) {
      scientificWpm = wpm;
    } else {
      standardWpm = wpm;
    }
    await flushPrefetchQueue(true);
    const snap = await invoke("set_wpm", { wpm });
    // Keep current UI state strictly in sync without altering playing/paused state
    syncWpmUi(snap.target_wpm, snap.effective_wpm);
    updateChart();
  }

  async function handleJumpToIndex(targetIndex) {
    await flushPrefetchQueue(true);
    const snap = await invoke("jump_to_index", { index: targetIndex });
    lastDisplayedWordIndex = snap.index ?? targetIndex;
    if (snap.state?.kind && snap.state.kind !== currentStateKind) {
      applySnapshot(snap);
      return;
    }
    updateProgress(snap.index, snap.total);
    updateAmbientContext(
      snap.section_path,
      snap.current_sentence,
      snap.state?.kind === "paused",
      snap.current_sentence_tokens,
      snap.prev_sentence_tokens,
      snap.next_sentence_tokens,
      snap.current_sentence_idx
    );
    if (snap.state?.kind === "paused") {
      const isCard =
        snap.current_kind === "math_card" ||
        snap.current_kind === "table_card" ||
        snap.current_kind === "media_card" ||
        snap.current_kind === "section_checkpoint";
      if (isCard) {
        showQuarantineCard(snap.current_card_title, snap.current_card_body, snap.current_kind);
      } else if (snap.current_word) {
        const left = snap.current_left ?? "";
        const focal = snap.current_focal || snap.current_word;
        const right = snap.current_right ?? "";
        setWordText(left, focal, right, orpEnabled);
      }
    }
  }

  async function handleStep(delta, mode = "word") {
    await flushPrefetchQueue(true);
    const cmd =
      mode === "sentence"
        ? "step_sentence"
        : mode === "paragraph"
          ? "step_paragraph"
          : mode === "seconds"
            ? "step_seconds"
            : "step_word";
    const args = mode === "seconds" ? { delta_secs: delta } : { delta };
    const snap = await invoke(cmd, args);
    lastDisplayedWordIndex = snap.index ?? lastDisplayedWordIndex;
    if (snap.state?.kind && snap.state.kind !== currentStateKind) {
      applySnapshot(snap);
      return;
    }
    updateProgress(snap.index, snap.total);
    updateAmbientContext(
      snap.section_path,
      snap.current_sentence,
      snap.state?.kind === "paused",
      snap.current_sentence_tokens,
      snap.prev_sentence_tokens,
      snap.next_sentence_tokens,
      snap.current_sentence_idx
    );
    if (snap.state?.kind === "paused") {
      const isCard =
        snap.current_kind === "math_card" ||
        snap.current_kind === "table_card" ||
        snap.current_kind === "media_card" ||
        snap.current_kind === "section_checkpoint";
      if (isCard) {
        showQuarantineCard(snap.current_card_title, snap.current_card_body, snap.current_kind);
      } else if (snap.current_word) {
        const left = snap.current_left ?? "";
        const focal = snap.current_focal || snap.current_word;
        const right = snap.current_right ?? "";
        setWordText(left, focal, right, orpEnabled);
      }
    }
  }

  // Event wiring
  els.wpmInput.addEventListener("input", () => {
    const wpm = sanitizeWpm(els.wpmInput.value);
    els.settingsWpmSlider.value = String(wpm);
    if (isScientificModeActive()) {
      scientificWpm = wpm;
    } else {
      standardWpm = wpm;
    }
  });

  els.settingsWpmSlider.addEventListener("input", () => {
    const wpm = sanitizeWpm(els.settingsWpmSlider.value);
    els.wpmInput.value = String(wpm);
    if (isScientificModeActive()) {
      scientificWpm = wpm;
    } else {
      standardWpm = wpm;
    }
  });

  els.clearHistoryBtn?.addEventListener("click", async () => {
    const items = Array.from(
      els.historyList?.querySelectorAll(".history-item:not(.is-pinned)") || []
    );
    if (items.length > 0) {
      items.forEach((li, idx) => {
        li.style.maxHeight = `${li.scrollHeight || 64}px`;
        win.setTimeout(() => {
          li.classList.add("is-collapsing");
        }, idx * 28);
      });
      await new Promise((resolve) =>
        win.setTimeout(resolve, Math.min(480, 260 + items.length * 28))
      );
    }
    const cfg = await invoke("clear_history");
    renderHistory(cfg?.history ?? []);
  });

  els.exportBackupBtn?.addEventListener("click", async () => {
    try {
      const jsonStr = await invoke("export_backup_json");
      let downloaded = false;
      try {
        if (typeof win.Blob === "function" && typeof win.URL?.createObjectURL === "function") {
          const blob = new win.Blob([jsonStr], { type: "application/json" });
          const url = win.URL.createObjectURL(blob);
          const a = doc.createElement("a");
          a.href = url;
          a.download = `axial-backup-${new Date().toISOString().slice(0, 10)}.json`;
          doc.body.appendChild(a);
          a.click();
          a.remove();
          win.setTimeout(() => win.URL.revokeObjectURL(url), 1000);
          downloaded = true;
        }
      } catch {
        // Fallback to clipboard below
      }
      if (!downloaded) {
        try {
          await win.navigator?.clipboard?.writeText(jsonStr);
        } catch {}
      }
      if (els.backupStatus) {
        els.backupStatus.textContent = downloaded
          ? "Backup exported as JSON file."
          : "Backup JSON copied to clipboard.";
      }
    } catch (err) {
      if (els.backupStatus) els.backupStatus.textContent = `Export failed: ${err}`;
    }
  });

  els.importBackupInput?.addEventListener("change", async () => {
    const file = els.importBackupInput.files?.[0];
    if (!file) return;
    try {
      const jsonText = await file.text();
      const summary = await invoke("import_backup_json", { json: jsonText });
      await refreshConfig();
      await refreshBooksCatalog();
      if (els.backupStatus) {
        els.backupStatus.textContent = `Imported ${summary.history_imported} texts, ${summary.bookmarks_imported} bookmarks, ${summary.books_synced} book positions.`;
      }
    } catch (err) {
      if (els.backupStatus) els.backupStatus.textContent = `Import failed: ${err}`;
    } finally {
      els.importBackupInput.value = "";
    }
  });

  els.clearTextBtn.addEventListener("click", () => {
    els.userInput.value = "";
    if (els.sourceUrlInput) els.sourceUrlInput.value = "";
    pendingArxivId = null;
    els.arxivBanner?.classList.add("hidden");
    showError("");
  });

  let pendingArxivId = null;

  function showArxivBanner(arxivId) {
    pendingArxivId = arxivId || null;
    if (!els.arxivBanner) return;
    if (!pendingArxivId) {
      els.arxivBanner.classList.add("hidden");
      return;
    }
    els.arxivBannerText.textContent = `arXiv paper ${pendingArxivId} detected — load clean HTML5 version instead?`;
    els.arxivBanner.classList.remove("hidden");
  }

  async function ingestUploadedFile(file) {
    if (!file) return;
    const isPdf = /\.pdf$/i.test(file.name || "");
    let rawBuf = null;
    try {
      showError("");
      showArxivBanner(null);
      let docResult;
      if ((file.size || 0) > STREAM_CHUNK_BYTES && typeof file.slice === "function") {
        const uploadId = await streamFileChunks(file);
        docResult = await invoke("finish_file_upload", { upload_id: uploadId });
      } else {
        rawBuf = await file.arrayBuffer();
        const bytes_b64 = arrayBufferToBase64(rawBuf);
        try {
          docResult = await invoke("ingest_file_b64", {
            filename: file.name,
            bytes_b64,
          });
        } catch (err) {
          if (String(err).includes("unknown command")) {
            const bytes = Array.from(new Uint8Array(rawBuf));
            docResult = await invoke("ingest_file", {
              filename: file.name,
              bytes,
            });
          } else {
            throw err;
          }
        }
      }
      els.userInput.value = docResult.text;
      if (docResult.detected_arxiv_id) {
        showArxivBanner(docResult.detected_arxiv_id);
      }
    } catch (err) {
      if (isPdf && typeof pdfOcr.extractQuickReadPdf === "function") {
        try {
          const pdfBytes = rawBuf
            ? new Uint8Array(rawBuf)
            : new Uint8Array(await file.arrayBuffer());
          const recovered = await pdfOcr.extractQuickReadPdf(pdfBytes);
          els.userInput.value = recovered;
          showError("");
          return;
        } catch (pdfErr) {
          showError(String(pdfErr?.message || pdfErr));
          return;
        }
      }
      showError(String(err));
    }
  }

  els.arxivFetchBtn?.addEventListener("click", () => {
    if (!pendingArxivId) return;
    const id = pendingArxivId;
    showArxivBanner(null);
    if (els.sourceUrlInput) els.sourceUrlInput.value = id;
    void handleFetchSource(id);
  });

  els.arxivDismissBtn?.addEventListener("click", () => showArxivBanner(null));

  async function handleFetchSource(rawSource) {
    const query = (rawSource ?? els.sourceUrlInput?.value ?? "").trim();
    if (!query) return;
    try {
      showError("");
      if (els.fetchSourceBtn) els.fetchSourceBtn.disabled = true;
      const result = await invoke("fetch_source", { input: query });
      if (result.kind === "document" && result.doc) {
        els.userInput.value = result.doc.text;
        els.feedQueue?.classList.add("hidden");
      } else if (result.kind === "feed" && Array.isArray(result.items)) {
        renderFeedQueue(result.title, result.items);
      }
    } catch (err) {
      showError(String(err));
    } finally {
      if (els.fetchSourceBtn) els.fetchSourceBtn.disabled = false;
    }
  }

  function renderFeedQueue(title, items) {
    if (!els.feedQueue || !els.feedList) return;
    els.feedTitle.textContent = title ? `Feed: ${title}` : `Feed Queue (${items.length})`;
    els.feedList.innerHTML = "";
    for (const item of items.slice(0, 20)) {
      const li = doc.createElement("li");
      li.className = "history-item";
      const btn = doc.createElement("button");
      btn.type = "button";
      btn.className = "history-load-btn";
      const tSpan = doc.createElement("span");
      tSpan.className = "history-snippet";
      tSpan.textContent = item.title;
      const mSpan = doc.createElement("span");
      mSpan.className = "history-meta";
      mSpan.textContent = item.link;
      btn.appendChild(tSpan);
      btn.appendChild(mSpan);
      btn.addEventListener("click", () => void handleFetchSource(item.link));
      li.appendChild(btn);
      els.feedList.appendChild(li);
    }
    els.feedQueue.classList.remove("hidden");
  }

  els.fetchSourceBtn?.addEventListener("click", () => void handleFetchSource());
  els.sourceUrlInput?.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      void handleFetchSource();
    }
  });
  els.closeFeedBtn?.addEventListener("click", () => {
    els.feedQueue?.classList.add("hidden");
  });

  // Drag-and-drop file ingestion onto Settings screen
  const dropTarget = els.dropZoneCard || els.settingsScreen;
  dropTarget.addEventListener("dragover", (event) => {
    event.preventDefault();
    els.dropZoneCard?.classList.add("drag-over");
  });
  dropTarget.addEventListener("dragleave", () => {
    els.dropZoneCard?.classList.remove("drag-over");
  });
  dropTarget.addEventListener("drop", async (event) => {
    event.preventDefault();
    els.dropZoneCard?.classList.remove("drag-over");
    const file = event.dataTransfer?.files?.[0];
    if (file) {
      await ingestUploadedFile(file);
    }
  });

  // Global Ctrl+V paste on Settings screen (auto-detects URL / arXiv / DOI vs raw text)
  doc.addEventListener("paste", (event) => {
    if (!els.settingsScreen.classList.contains("active")) return;
    const tag = doc.activeElement?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA") return;
    const text = event.clipboardData?.getData("text/plain")?.trim();
    if (!text) return;
    event.preventDefault();
    const looksRemote =
      /^https?:\/\/\S+$/i.test(text) ||
      /^(arxiv:)?\d{4}\.\d{4,5}(v\d+)?$/i.test(text) ||
      /^(doi:)?10\.\d{4,9}\/\S+$/i.test(text);
    if (looksRemote && els.sourceUrlInput) {
      els.sourceUrlInput.value = text;
      void handleFetchSource(text);
    } else {
      els.userInput.value = text;
    }
  });

  els.fileInput.addEventListener("change", async () => {
    const file = els.fileInput.files?.[0];
    if (!file) return;
    await ingestUploadedFile(file);
    els.fileInput.value = "";
  });

  els.themeToggleBtn?.addEventListener("click", () => {
    applyTheme(currentTheme === "dark" ? "light" : "dark");
    void persistPreferences();
  });

  els.toggleChartBtn?.addEventListener("click", () => {
    applyChartVisibility(!showSpeedChart);
    void persistPreferences();
  });

  els.startBtn.addEventListener("click", () => void handleStart());
  els.pauseBtn.addEventListener("click", () => void handlePauseToggle());
  els.stopBtn.addEventListener("click", () => void handleStop());
  function attachPointerCaptureRange(rangeEl, onValueChange) {
    if (!rangeEl) return;
    let dragging = false;
    const updateFromClientX = (clientX) => {
      const rect = rangeEl.getBoundingClientRect();
      if (!rect || rect.width <= 0) return;
      const min = Number(rangeEl.min || 50);
      const max = Number(rangeEl.max || 1500);
      const step = Number(rangeEl.step || 10);
      const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
      const raw = min + ratio * (max - min);
      const snapped = Math.min(max, Math.max(min, Math.round(raw / step) * step));
      if (String(snapped) !== String(rangeEl.value)) {
        rangeEl.value = String(snapped);
        onValueChange(snapped);
      }
    };
    rangeEl.addEventListener("pointerdown", (event) => {
      if (event.button !== undefined && event.button !== 0) return;
      dragging = true;
      try {
        rangeEl.setPointerCapture?.(event.pointerId);
      } catch {
        // Ignore
      }
      updateFromClientX(event.clientX);
    });
    rangeEl.addEventListener("pointermove", (event) => {
      if (!dragging) return;
      updateFromClientX(event.clientX);
    });
    const endDrag = (event) => {
      if (!dragging) return;
      dragging = false;
      try {
        rangeEl.releasePointerCapture?.(event.pointerId);
      } catch {
        // Ignore
      }
    };
    rangeEl.addEventListener("pointerup", endDrag);
    rangeEl.addEventListener("pointercancel", endDrag);
  }

  let progressDragging = false;
  let lastScrubbedIdx = -1;
  const seekProgressFromClientX = (clientX) => {
    if (currentTotalTokens <= 1 || !els.progressTrack) return;
    const rect = els.progressTrack.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    const targetIdx = Math.round(ratio * (currentTotalTokens - 1));
    if (targetIdx !== lastScrubbedIdx) {
      lastScrubbedIdx = targetIdx;
      updateProgress(targetIdx, currentTotalTokens);
      void handleJumpToIndex(targetIdx);
    }
  };
  els.progressTrack?.addEventListener("pointerdown", (event) => {
    if (event.button !== undefined && event.button !== 0) return;
    if (currentTotalTokens <= 1) return;
    progressDragging = true;
    lastScrubbedIdx = -1;
    try {
      els.progressTrack.setPointerCapture?.(event.pointerId);
    } catch {
      // Ignore
    }
    seekProgressFromClientX(event.clientX);
  });
  els.progressTrack?.addEventListener("pointermove", (event) => {
    if (!progressDragging) return;
    seekProgressFromClientX(event.clientX);
  });
  const endProgressDrag = (event) => {
    if (!progressDragging) return;
    progressDragging = false;
    lastScrubbedIdx = -1;
    try {
      els.progressTrack?.releasePointerCapture?.(event.pointerId);
    } catch {
      // Ignore
    }
  };
  els.progressTrack?.addEventListener("pointerup", endProgressDrag);
  els.progressTrack?.addEventListener("pointercancel", endProgressDrag);
  els.progressTrack?.addEventListener("click", (event) => {
    if (progressDragging || currentTotalTokens <= 1) return;
    const rect = els.progressTrack.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const targetIdx = Math.round(ratio * (currentTotalTokens - 1));
    void handleJumpToIndex(targetIdx);
  });

  attachPointerCaptureRange(els.wpmSlider, (val) => {
    syncWpmUi(val);
    void persistPreferences();
  });
  attachPointerCaptureRange(els.readerWpmSlider, (val) => {
    void handleLiveWpmChange(val);
  });

  els.stepParaBackBtn?.addEventListener("click", () => void handleStep(-1, "paragraph"));
  els.stepSentBackBtn?.addEventListener("click", () => void handleStep(-1, "sentence"));
  els.stepPrev1Btn?.addEventListener("click", () => void handleStep(-1, "word"));
  els.stepBackBtn.addEventListener("click", () => void handleStep(-5, "seconds"));
  els.stepFwdBtn.addEventListener("click", () => void handleStep(5, "seconds"));
  els.stepNext1Btn?.addEventListener("click", () => void handleStep(1, "word"));
  els.stepSentFwdBtn?.addEventListener("click", () => void handleStep(1, "sentence"));
  els.stepParaFwdBtn?.addEventListener("click", () => void handleStep(1, "paragraph"));

  // Mobile & desktop gestures on RSVP viewport:
  // - Edge Tap Zones (when enabled): left 25% = -5s, center 50% = pause/resume, right 25% = +5s
  // - Hold-to-Brake ("Clutch"): press & hold >=220ms while playing halves WPM until release
  // - Horizontal swipe (>48px) steps ±1 word
  const rsvpViewport = doc.querySelector(".rsvp-viewport");
  let touchStartX = null;
  let touchStartY = null;
  let lastTouchHandledAt = 0;

  function clearTouchBrakeTimer() {
    if (touchBrakeTimer !== null) {
      win.clearTimeout(touchBrakeTimer);
      touchBrakeTimer = null;
    }
  }

  function handleViewportTapAt(clientX, target) {
    if (target?.closest?.("#summary-card, #quarantine-card, button, a, input")) {
      return;
    }
    const edgeEnabled = Boolean(els.toggleEdgeTap?.checked ?? true);
    if (edgeEnabled && rsvpViewport?.getBoundingClientRect) {
      const rect = rsvpViewport.getBoundingClientRect();
      if (rect && rect.width > 0) {
        const rel = (clientX - rect.left) / rect.width;
        if (rel < 0.25) {
          void handleStep(-5, "seconds");
          return;
        }
        if (rel > 0.75) {
          void handleStep(5, "seconds");
          return;
        }
      }
    }
    void handlePauseToggle();
  }

  rsvpViewport?.addEventListener("touchstart", (event) => {
    const t = event.changedTouches?.[0];
    if (!t) return;
    if (event.target?.closest?.("#summary-card, #quarantine-card, button, a, input")) return;
    touchStartX = t.clientX;
    touchStartY = t.clientY;
    clearTouchBrakeTimer();
    if (currentStateKind === "playing") {
      touchBrakeTimer = win.setTimeout(() => {
        touchBrakeTimer = null;
        void engageBrake();
      }, 220);
    }
  }, { passive: true });
  rsvpViewport?.addEventListener("touchmove", (event) => {
    const t = event.changedTouches?.[0];
    if (!t || touchStartX === null || touchStartY === null) return;
    if (Math.abs(t.clientX - touchStartX) > 14 || Math.abs(t.clientY - touchStartY) > 14) {
      clearTouchBrakeTimer();
    }
  }, { passive: true });
  rsvpViewport?.addEventListener("touchend", (event) => {
    clearTouchBrakeTimer();
    lastTouchHandledAt = Date.now();
    if (isBraking) {
      touchStartX = null;
      touchStartY = null;
      void releaseBrake(true);
      return;
    }
    const t = event.changedTouches?.[0];
    if (!t || touchStartX === null || touchStartY === null) return;
    const dx = t.clientX - touchStartX;
    const dy = t.clientY - touchStartY;
    touchStartX = null;
    touchStartY = null;
    if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.5) {
      void handleStep(dx > 0 ? -1 : 1, "word");
    } else if (Math.abs(dx) < 12 && Math.abs(dy) < 12) {
      handleViewportTapAt(t.clientX, event.target);
    }
  }, { passive: true });
  rsvpViewport?.addEventListener("touchcancel", () => {
    clearTouchBrakeTimer();
    touchStartX = null;
    touchStartY = null;
    if (isBraking) void releaseBrake(true);
  }, { passive: true });
  rsvpViewport?.addEventListener("click", (event) => {
    if (Date.now() - lastTouchHandledAt < 450) return;
    if (currentStateKind !== "playing" && currentStateKind !== "paused") return;
    handleViewportTapAt(event.clientX, event.target);
  });
  els.readerWpmSlider.addEventListener("input", () => {
    void handleLiveWpmChange(els.readerWpmSlider.value);
  });
  els.toggleOrp?.addEventListener("change", () => void persistPreferences());
  els.toggleSoftStart?.addEventListener("change", () => void persistPreferences());
  els.togglePunctuation?.addEventListener("change", () => void persistPreferences());
  function handleModeToggleChange() {
    // Restore remembered WPM for the newly selected mode (Standard vs. Scientific)
    const targetModeWpm = isScientificModeActive() ? scientificWpm : standardWpm;
    syncWpmUi(targetModeWpm);
    void persistPreferences();
  }

  els.toggleNoiseFilter?.addEventListener("change", handleModeToggleChange);
  els.togglePhraseChunk?.addEventListener("change", handleModeToggleChange);
  els.toggleSplitLong?.addEventListener("change", handleModeToggleChange);
  els.bookmarkBtn?.addEventListener("click", () => void handleBookmarkCurrent());
  els.copyBookmarksMdBtn?.addEventListener("click", () => void handleCopyBookmarksMarkdown());
  els.toggleBookmarksBtn?.addEventListener("click", () => {
    showBookmarksBody = !showBookmarksBody;
    els.bookmarksBody?.classList.toggle("hidden", !showBookmarksBody);
    els.toggleBookmarksBtn.textContent = showBookmarksBody ? "Hide" : "Show";
    els.toggleBookmarksBtn.setAttribute("aria-expanded", String(showBookmarksBody));
  });

  els.sectionBreadcrumb?.addEventListener("click", openTocModal);
  els.tocCloseBtn?.addEventListener("click", closeTocModal);
  els.tocModal?.addEventListener("click", (event) => {
    if (event.target === els.tocModal) closeTocModal();
  });

  els.summaryAutorollCancelBtn?.addEventListener("click", () => cancelChapterAutoRoll());
  els.summaryNextChapterBtn?.addEventListener("click", () => {
    cancelChapterAutoRoll();
    if (activeBookContext?.has_next_chapter) {
      void openBookChapter(
        activeBookContext.book_id,
        activeBookContext.chapter_index + 1,
        0
      );
    }
  });
  els.summaryRestartBtn?.addEventListener("click", () => {
    if (activeBookContext) {
      void openBookChapter(activeBookContext.book_id, activeBookContext.chapter_index, 0);
    } else {
      void handleStart(0);
    }
  });
  els.summaryLibraryBtn?.addEventListener("click", () => void handleStop());

  // Home view switcher (Quick Read <-> Books) + directional arrow + touch swipe
  els.tabQuickBtn?.addEventListener("click", () => switchHomeView("settings"));
  els.tabBooksBtn?.addEventListener("click", () => switchHomeView("books"));
  els.viewSwitchArrowBtn?.addEventListener("click", () => {
    switchHomeView(activeHomeView === "books" ? "settings" : "books");
  });

  // Books file import, drag-and-drop, search, and chapter inspector controls
  els.bookFileInput?.addEventListener("change", async () => {
    const file = els.bookFileInput.files?.[0];
    if (!file) return;
    await importBookFile(file);
    els.bookFileInput.value = "";
  });

  const booksDropTarget = els.booksDropZone || els.booksScreen;
  booksDropTarget?.addEventListener("dragover", (event) => {
    event.preventDefault();
    els.booksDropZone?.classList.add("drag-over");
  });
  booksDropTarget?.addEventListener("dragleave", () => {
    els.booksDropZone?.classList.remove("drag-over");
  });
  booksDropTarget?.addEventListener("drop", async (event) => {
    event.preventDefault();
    els.booksDropZone?.classList.remove("drag-over");
    const file = event.dataTransfer?.files?.[0];
    if (file) {
      await importBookFile(file);
    }
  });

  els.bookSearchInput?.addEventListener("input", () => renderBooksShelf());
  els.chapterSearchInput?.addEventListener("input", () => renderBookDetail());
  els.bookFullsearchBtn?.addEventListener("click", () => {
    void runBookFullSearch();
  });
  els.bookFullsearchClearBtn?.addEventListener("click", () => clearBookFullSearch());
  els.bookFullsearchInput?.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      void runBookFullSearch();
    } else if (event.key === "Escape") {
      clearBookFullSearch();
    }
  });
  els.bookTabChapters?.addEventListener("click", () => setBookDetailTab("chapters"));
  els.bookTabBookmarks?.addEventListener("click", () => setBookDetailTab("bookmarks"));
  els.bookBookmarksExportBtn?.addEventListener("click", () => {
    void exportBookBookmarksMarkdown();
  });
  els.bookDetailCloseBtn?.addEventListener("click", () => {
    inspectedBookIndex = null;
    clearBookFullSearch();
    renderBookDetail();
  });
  els.bookDetailContinueBtn?.addEventListener("click", () => {
    if (!inspectedBookIndex?.summary) return;
    void openBookChapter(
      inspectedBookIndex.summary.id,
      inspectedBookIndex.summary.current_chapter,
      null
    );
  });
  els.bookDetailDeleteBtn?.addEventListener("click", async () => {
    if (!inspectedBookIndex?.summary?.id) return;
    try {
      showBooksError("");
      const updated = await invoke("delete_book", { book_id: inspectedBookIndex.summary.id });
      inspectedBookIndex = null;
      renderBookDetail();
      booksCatalog = updated;
      renderBooksShelf();
    } catch (err) {
      showBooksError(String(err));
    }
  });

  els.bookPrevChBtn?.addEventListener("click", () => {
    if (activeBookContext?.has_prev_chapter) {
      void openBookChapter(activeBookContext.book_id, activeBookContext.chapter_index - 1, 0);
    }
  });
  els.bookNextChBtn?.addEventListener("click", () => {
    if (activeBookContext?.has_next_chapter) {
      void openBookChapter(activeBookContext.book_id, activeBookContext.chapter_index + 1, 0);
    }
  });
  els.bookChaptersModalBtn?.addEventListener("click", openTocModal);

  // Horizontal touch swipe on Home screens switches cleanly between Quick Read and Books
  const appShell = doc.getElementById("app");
  let homeSwipeStartX = null;
  let homeSwipeStartY = null;
  let homeSwipeBlocked = false;
  appShell?.addEventListener("touchstart", (event) => {
    if (els.readerScreen?.classList.contains("active")) {
      homeSwipeStartX = null;
      return;
    }
    const target = event.target;
    homeSwipeBlocked = Boolean(
      target?.closest?.('input, textarea, select, .modal-backdrop, .tour-overlay')
    );
    const t = event.changedTouches?.[0];
    if (!t || homeSwipeBlocked) {
      homeSwipeStartX = null;
      return;
    }
    homeSwipeStartX = t.clientX;
    homeSwipeStartY = t.clientY;
  }, { passive: true });
  appShell?.addEventListener("touchend", (event) => {
    if (homeSwipeStartX === null || homeSwipeStartY === null || homeSwipeBlocked) return;
    if (els.readerScreen?.classList.contains("active")) return;
    const t = event.changedTouches?.[0];
    if (!t) return;
    const dx = t.clientX - homeSwipeStartX;
    const dy = t.clientY - homeSwipeStartY;
    homeSwipeStartX = null;
    homeSwipeStartY = null;
    if (Math.abs(dx) > 56 && Math.abs(dx) > Math.abs(dy) * 1.6) {
      if (dx < 0 && activeHomeView === "settings") {
        switchHomeView("books");
      } else if (dx > 0 && activeHomeView === "books") {
        switchHomeView("settings");
      }
    }
  }, { passive: true });

  els.fontScaleSelect?.addEventListener("change", () => {
    applyFontScale(els.fontScaleSelect.value);
    void persistPreferences();
  });
  els.countdownSelect?.addEventListener("change", () => void persistPreferences());
  els.toggleResumeCountdown?.addEventListener("change", () => void persistPreferences());
  els.toggleTheatreMode?.addEventListener("change", () => {
    void persistPreferences();
    if (!els.toggleTheatreMode.checked) {
      doc.body.classList.remove("theatre-active");
    }
  });
  els.toggleMediaCards?.addEventListener("change", () => void persistPreferences());
  els.toggleEdgeTap?.addEventListener("change", () => void persistPreferences());
  els.toggleAutoRoll?.addEventListener("change", () => void persistPreferences());
  els.toggleAdaptiveCruise?.addEventListener("change", () => void persistPreferences());
  els.outlineExpandBtn?.addEventListener("click", () => {
    outlineTrayExpanded = !outlineTrayExpanded;
    renderOutlineTray();
  });

  // Infinite bidirectional sentence loading when expanded (no smooth-scroll fight)
  els.previewStack?.addEventListener("scroll", () => {
    if (!expandedSentenceContext) return;
    if (els.previewStack.scrollTop < 48) {
      void loadMoreSentencesUp();
    }
    const distBottom =
      els.previewStack.scrollHeight -
      els.previewStack.scrollTop -
      els.previewStack.clientHeight;
    if (distBottom < 48) {
      void loadMoreSentencesDown();
    }
  }, { passive: true });

  // Tactile color-inversion feedback on all interactive buttons/chips/pills (noticeable even on quick touch taps)
  const INVERT_SELECTOR = ".btn, .toggle-chip, .outline-tray-pill, .toc-item-btn, .preview-word, .preview-eye-btn, .layout-eye-btn, .view-tab-btn, .chapter-item-btn";
  const pressedTimestamps = new WeakMap();
  doc.addEventListener("pointerdown", (event) => {
    const target = event.target?.closest?.(INVERT_SELECTOR);
    if (!target) return;
    target.classList.add("is-pressed");
    pressedTimestamps.set(target, Date.now());
  }, { passive: true });
  const releasePressed = (event) => {
    const target = event.target?.closest?.(INVERT_SELECTOR);
    if (!target || !target.classList.contains("is-pressed")) return;
    const elapsed = Date.now() - (pressedTimestamps.get(target) || 0);
    const remaining = Math.max(0, 170 - elapsed);
    win.setTimeout(() => target.classList.remove("is-pressed"), remaining);
  };
  doc.addEventListener("pointerup", releasePressed, { passive: true });
  doc.addEventListener("pointercancel", releasePressed, { passive: true });

  // Clean up tooltips on phone/iPad orientation changes or resize
  win.addEventListener("resize", hideTouchTooltip, { passive: true });
  win.addEventListener("orientationchange", hideTouchTooltip, { passive: true });

  // Hardware Back button support (Android/mobile):
  // closes open modals -> returns from Reader -> closes Book detail / Books tab -> double-back to exit
  let lastBackMenuPress = 0;
  let exitToastTimer = null;
  try {
    win.history?.replaceState?.({ view: "settings" }, "");
    win.history?.pushState?.({ view: "guard" }, "");
  } catch {
    // Ignore history API restrictions in non-HTTP environments
  }
  win.addEventListener("popstate", () => {
    if (els.tourOverlay && !els.tourOverlay.classList.contains("hidden")) {
      finishTour();
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    if (els.optionsModal && !els.optionsModal.classList.contains("hidden")) {
      els.optionsModal.classList.add("hidden");
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    if (els.layoutModal && !els.layoutModal.classList.contains("hidden")) {
      els.layoutModal.classList.add("hidden");
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    if (els.shortcutsModal && !els.shortcutsModal.classList.contains("hidden")) {
      els.shortcutsModal.classList.add("hidden");
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    if (els.tocModal && !els.tocModal.classList.contains("hidden")) {
      closeTocModal();
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    if (els.readerScreen.classList.contains("active")) {
      void handleStop();
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    if (els.booksScreen?.classList.contains("active")) {
      if (inspectedBookIndex) {
        inspectedBookIndex = null;
        renderBookDetail();
      } else {
        switchHomeView("settings");
      }
      try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
      return;
    }
    // On Settings menu: require double-back within 2 seconds to exit
    const now = Date.now();
    if (now - lastBackMenuPress < 2000) {
      return; // Allow OS/WebView to exit naturally
    }
    lastBackMenuPress = now;
    try { win.history?.pushState?.({ view: "guard" }, ""); } catch {}
    if (els.exitToast) {
      els.exitToast.classList.remove("hidden");
      if (exitToastTimer !== null) win.clearTimeout(exitToastTimer);
      exitToastTimer = win.setTimeout(() => {
        els.exitToast?.classList.add("hidden");
        exitToastTimer = null;
      }, 2000);
    }
  });

  // Long-press touch tooltips (acts like hover on PC for any button with a title attribute)
  let tooltipPressTimer = null;
  let tooltipHideTimer = null;
  function hideTouchTooltip() {
    if (tooltipHideTimer !== null) {
      win.clearTimeout(tooltipHideTimer);
      tooltipHideTimer = null;
    }
    els.touchTooltip?.classList.add("hidden");
  }
  function showTouchTooltip(target) {
    if (!els.touchTooltip || !target) return;
    const text = target.getAttribute("title");
    if (!text) return;
    const rect = target.getBoundingClientRect();
    els.touchTooltip.textContent = text;
    els.touchTooltip.style.left = `${Math.round(rect.left + rect.width / 2)}px`;
    els.touchTooltip.style.top = `${Math.max(44, Math.round(rect.top - 8))}px`;
    els.touchTooltip.classList.remove("hidden");
    if (tooltipHideTimer !== null) win.clearTimeout(tooltipHideTimer);
    tooltipHideTimer = win.setTimeout(hideTouchTooltip, 1800);
  }
  doc.addEventListener("touchstart", (event) => {
    hideTouchTooltip();
    const btn = event.target?.closest?.("button[title]");
    if (!btn || btn.closest("#layout-order-list")) return;
    tooltipPressTimer = win.setTimeout(() => {
      showTouchTooltip(btn);
      tooltipPressTimer = null;
    }, 450);
  }, { passive: true });
  const cancelTooltipPress = () => {
    if (tooltipPressTimer !== null) {
      win.clearTimeout(tooltipPressTimer);
      tooltipPressTimer = null;
    }
  };
  doc.addEventListener("touchend", cancelTooltipPress, { passive: true });
  doc.addEventListener("touchmove", cancelTooltipPress, { passive: true });
  doc.addEventListener("touchcancel", cancelTooltipPress, { passive: true });

  els.toggleContextEyeBtn?.addEventListener("click", () => {
    expandedSentenceContext = !expandedSentenceContext;
    updateAmbientContext(
      currentSectionPath,
      lastPreviewState.fallbackText,
      currentStateKind === "paused",
      lastPreviewState.current,
      lastPreviewState.prev,
      lastPreviewState.next
    );
  });
  els.resetLayoutBtn?.addEventListener("click", () => {
    applyPanelLayout(DEFAULT_PANEL_ORDER, DEFAULT_HIDDEN_PANELS);
    void persistPreferences();
  });

  const TOUR_STEPS = [
    {
      selector: "#drop-zone-card",
      title: "Load Anything to Read",
      body: "Paste text, drop a PDF, EPUB, DOCX, or Markdown file, or fetch any URL, arXiv ID, DOI, or RSS feed. Pin favorite texts so Clear History keeps them.",
    },
    {
      selector: "#home-view-switcher",
      title: "Books & Long Documents",
      body: "Tap Books →, swipe left on mobile, or press Alt+→ on PC for 500+ page books—compressed chapter cache, full-book search, lazy OCR, and book-wide bookmarks.",
    },
    {
      selector: ".controls-main",
      title: "Target Speed & Start",
      body: "Dial your speed in WPM. Hold Shift (or press & hold on touch) anytime while reading to brake to 50% speed, then release to ramp smoothly back up.",
    },
    {
      selector: "#options-modal-btn",
      title: "Reader Options",
      body: "Toggle ORP centering, Edge Tap Zones, Auto-Roll Chapters, Adaptive Cruise speed training, Theatre Mode, and JSON Backup/Sync anytime.",
    },
    {
      selector: "#theme-toggle-btn",
      title: "AMOLED Dark & Snow Light",
      body: "Switch themes with one tap. Selected controls invert cleanly for crisp, instant feedback.",
    },
    {
      selector: "#shortcuts-btn",
      title: "Help & Gestures Anytime",
      body: "Tap stage edges (±5s) or center (pause), swipe to step words, press Alt+[/] for book chapters, and open Help anytime to replay this tour.",
    },
  ];

  function positionTourStep(idx) {
    if (!els.tourOverlay || !els.tourSpotlight || !els.tourCard) return;
    const step = TOUR_STEPS[idx];
    if (!step) return;

    const target = doc.querySelector(step.selector);
    const pad = 6;
    const vw = win.innerWidth || 920;
    const vh = win.innerHeight || 680;
    let rect = target?.getBoundingClientRect?.();
    if (!rect || (rect.width === 0 && rect.height === 0)) {
      rect = { top: vh * 0.25, left: vw * 0.15, width: vw * 0.7, height: 120, bottom: vh * 0.25 + 120 };
    } else {
      try {
        target.scrollIntoView?.({ behavior: "smooth", block: "nearest" });
      } catch {}
      rect = target.getBoundingClientRect();
    }

    const spotTop = Math.max(8, rect.top - pad);
    const spotLeft = Math.max(8, rect.left - pad);
    const spotWidth = Math.min(vw - 16, rect.width + pad * 2);
    const spotHeight = Math.min(vh - 16, rect.height + pad * 2);

    els.tourSpotlight.style.top = `${spotTop}px`;
    els.tourSpotlight.style.left = `${spotLeft}px`;
    els.tourSpotlight.style.width = `${spotWidth}px`;
    els.tourSpotlight.style.height = `${spotHeight}px`;

    els.tourStepBadge.textContent = `${String(idx + 1).padStart(2, "0")} / ${String(TOUR_STEPS.length).padStart(2, "0")}`;
    els.tourTitle.textContent = step.title;
    els.tourBody.textContent = step.body;
    els.tourPrevBtn.disabled = idx === 0;
    els.tourNextBtn.textContent = idx === TOUR_STEPS.length - 1 ? "Done" : "Next";

    const cardW = Math.min(340, vw - 24);
    const cardH = 178;
    let cardTop = spotTop + spotHeight + 12;
    if (cardTop + cardH > vh - 12) {
      cardTop = Math.max(12, spotTop - cardH - 12);
    }
    const cardLeft = Math.min(vw - cardW - 12, Math.max(12, spotLeft + (spotWidth - cardW) / 2));
    els.tourCard.style.top = `${cardTop}px`;
    els.tourCard.style.left = `${cardLeft}px`;
  }

  function startTour() {
    if (!els.tourOverlay) return;
    els.shortcutsModal?.classList.add("hidden");
    els.optionsModal?.classList.add("hidden");
    els.layoutModal?.classList.add("hidden");
    if (!els.settingsScreen.classList.contains("active")) {
      showScreen("settings");
    }
    tourStepIdx = 0;
    els.tourOverlay.classList.remove("hidden");
    positionTourStep(0);
  }

  function finishTour() {
    if (!els.tourOverlay) return;
    tourStepIdx = -1;
    els.tourOverlay.classList.add("hidden");
    if (!hasSeenTour) {
      hasSeenTour = true;
      void persistPreferences();
    }
  }

  els.startTourBtn?.addEventListener("click", startTour);
  els.tourSkipBtn?.addEventListener("click", finishTour);
  els.tourPrevBtn?.addEventListener("click", () => {
    if (tourStepIdx > 0) {
      tourStepIdx -= 1;
      positionTourStep(tourStepIdx);
    }
  });
  els.tourNextBtn?.addEventListener("click", () => {
    if (tourStepIdx >= TOUR_STEPS.length - 1) {
      finishTour();
    } else {
      tourStepIdx += 1;
      positionTourStep(tourStepIdx);
    }
  });
  els.tourOverlay?.addEventListener("click", (event) => {
    if (event.target === els.tourOverlay) finishTour();
  });
  win.addEventListener("resize", () => {
    if (tourStepIdx >= 0) positionTourStep(tourStepIdx);
  }, { passive: true });

  const openOptionsModal = () => {
    els.optionsModal?.classList.remove("hidden");
  };
  els.optionsModalBtn?.addEventListener("click", openOptionsModal);
  els.setupOptionsBtn?.addEventListener("click", openOptionsModal);
  els.optionsCloseBtn?.addEventListener("click", () => {
    els.optionsModal?.classList.add("hidden");
  });
  els.optionsModal?.addEventListener("click", (event) => {
    if (event.target === els.optionsModal) els.optionsModal.classList.add("hidden");
  });

  els.editLayoutBtn?.addEventListener("click", () => {
    renderLayoutOrderList();
    els.layoutModal?.classList.remove("hidden");
  });
  els.layoutCloseBtn?.addEventListener("click", () => {
    els.layoutModal?.classList.add("hidden");
  });
  els.layoutModal?.addEventListener("click", (event) => {
    if (event.target === els.layoutModal) els.layoutModal.classList.add("hidden");
  });

  els.shortcutsBtn?.addEventListener("click", () => {
    els.shortcutsModal?.classList.toggle("hidden");
  });
  els.shortcutsCloseBtn?.addEventListener("click", () => {
    els.shortcutsModal?.classList.add("hidden");
  });
  els.shortcutsModal?.addEventListener("click", (event) => {
    if (event.target === els.shortcutsModal) els.shortcutsModal.classList.add("hidden");
  });

  doc.addEventListener("keydown", (event) => {
    const isReaderActive = els.readerScreen.classList.contains("active");

    // Seamless Home view navigation on PC (Quick Read <-> Books) + ? help shortcut
    if (!isReaderActive) {
      const activeTag = doc.activeElement?.tagName;
      const inEditable = activeTag === "INPUT" || activeTag === "TEXTAREA" || activeTag === "SELECT";
      if (event.altKey && event.code === "ArrowRight") {
        event.preventDefault();
        switchHomeView("books");
        return;
      }
      if (event.altKey && event.code === "ArrowLeft") {
        event.preventDefault();
        switchHomeView("settings");
        return;
      }
      if (event.code === "Escape") {
        if (els.optionsModal && !els.optionsModal.classList.contains("hidden")) {
          els.optionsModal.classList.add("hidden");
        } else if (els.shortcutsModal && !els.shortcutsModal.classList.contains("hidden")) {
          els.shortcutsModal.classList.add("hidden");
        } else if (inspectedBookIndex) {
          inspectedBookIndex = null;
          renderBookDetail();
        }
        return;
      }
      if (!inEditable && event.key === "?") {
        event.preventDefault();
        els.shortcutsModal?.classList.toggle("hidden");
      }
      return;
    }

    if (event.code === "Space") {
      if (event.repeat) return;
      event.preventDefault();
      void handlePauseToggle();
    } else if (event.code === "Escape") {
      event.preventDefault();
      if (els.optionsModal && !els.optionsModal.classList.contains("hidden")) {
        els.optionsModal.classList.add("hidden");
      } else if (els.layoutModal && !els.layoutModal.classList.contains("hidden")) {
        els.layoutModal.classList.add("hidden");
      } else if (els.shortcutsModal && !els.shortcutsModal.classList.contains("hidden")) {
        els.shortcutsModal.classList.add("hidden");
      } else if (els.tocModal && !els.tocModal.classList.contains("hidden")) {
        closeTocModal();
      } else {
        void handleStop();
      }
    } else if (event.key === "?") {
      event.preventDefault();
      els.shortcutsModal?.classList.toggle("hidden");
    } else if (event.key === "b" || event.key === "B") {
      event.preventDefault();
      void handleBookmarkCurrent();
    } else if (event.key === "g" || event.key === "G") {
      event.preventDefault();
      if (els.tocModal && !els.tocModal.classList.contains("hidden")) {
        closeTocModal();
      } else {
        openTocModal();
      }
    } else if (event.altKey && event.key === "[") {
      if (activeBookContext?.has_prev_chapter) {
        event.preventDefault();
        void openBookChapter(activeBookContext.book_id, activeBookContext.chapter_index - 1, 0);
      }
    } else if (event.altKey && event.key === "]") {
      if (activeBookContext?.has_next_chapter) {
        event.preventDefault();
        void openBookChapter(activeBookContext.book_id, activeBookContext.chapter_index + 1, 0);
      }
    } else if (event.code === "ArrowLeft") {
      event.preventDefault();
      if (event.ctrlKey && event.shiftKey) {
        void handleStep(-1, "paragraph");
      } else if (event.ctrlKey) {
        void handleStep(-1, "sentence");
      } else {
        void handleStep(-5, "seconds");
      }
    } else if (event.code === "ArrowRight") {
      event.preventDefault();
      if (event.ctrlKey && event.shiftKey) {
        void handleStep(1, "paragraph");
      } else if (event.ctrlKey) {
        void handleStep(1, "sentence");
      } else {
        void handleStep(5, "seconds");
      }
    } else if (event.key === ",") {
      event.preventDefault();
      void handleStep(-1, "word");
    } else if (event.key === ".") {
      event.preventDefault();
      void handleStep(1, "word");
    } else if (event.key === "[") {
      event.preventDefault();
      void handleStep(-1, "sentence");
    } else if (event.key === "]") {
      event.preventDefault();
      void handleStep(1, "sentence");
    } else if (event.key === "{") {
      event.preventDefault();
      void handleStep(-1, "paragraph");
    } else if (event.key === "}") {
      event.preventDefault();
      void handleStep(1, "paragraph");
    } else if (event.code === "ArrowUp") {
      event.preventDefault();
      const next = sanitizeWpm(Number(els.readerWpmSlider.value) + 20);
      void handleLiveWpmChange(next);
    } else if (event.code === "ArrowDown") {
      event.preventDefault();
      const next = sanitizeWpm(Number(els.readerWpmSlider.value) - 20);
      void handleLiveWpmChange(next);
    } else if (event.key === "Shift" && !event.repeat && !event.ctrlKey && !event.altKey && !event.metaKey) {
      if (currentStateKind === "playing") {
        void engageBrake();
      }
    }
  });

  doc.addEventListener("keyup", (event) => {
    if (event.key === "Shift" && isBraking) {
      void releaseBrake(true);
    }
  });

  win.addEventListener("blur", () => {
    if (isBraking) void releaseBrake(true);
  });

  // Android / native Share-to-Axial intent receiver (URL, arXiv/DOI, plain text, or shared PDF/EPUB file)
  let lastShareSignature = "";
  async function handleIncomingSharePayload(raw) {
    if (!raw) return;
    const payload = typeof raw === "string" ? { text: raw } : raw;
    const sig = payload.bytes_b64
      ? `file:${payload.filename}:${payload.bytes_b64.length}:${payload.bytes_b64.slice(0, 32)}`
      : `text:${(payload.url || payload.text || "").trim()}`;
    if (!sig || sig === "text:" || sig === lastShareSignature) return;
    lastShareSignature = sig;
    if (win.__AXIAL_PENDING_SHARE__) {
      delete win.__AXIAL_PENDING_SHARE__;
    }

    // If currently reading, stop cleanly so the newly shared item is immediately visible
    if (els.readerScreen?.classList.contains("active")) {
      await handleStop();
    }

    if (payload.filename && payload.bytes_b64) {
      switchHomeView("books");
      try {
        showBooksError("");
        setBookIndexing(true, `Indexing shared "${payload.filename}"…`);
        const indexed = await invoke("import_book_b64", {
          filename: payload.filename,
          bytes_b64: payload.bytes_b64,
        });
        inspectedBookIndex = indexed;
        clearBookFullSearch();
        setBookDetailTab("chapters");
        await refreshBooksCatalog();
        renderBookDetail();
        void refreshInspectedBookBookmarks(indexed.summary.id);
      } catch (err) {
        showBooksError(String(err));
      } finally {
        setBookIndexing(false);
      }
      return;
    }

    const sharedText = String(payload.url || payload.text || "").trim();
    if (!sharedText) return;
    switchHomeView("settings");
    const looksLikeSource =
      /^https?:\/\/\S+$/i.test(sharedText) ||
      /^arxiv:\s*\d{4}\.\d{4,5}(v\d+)?$/i.test(sharedText) ||
      /^\d{4}\.\d{4,5}(v\d+)?$/.test(sharedText) ||
      /^10\.\d{4,9}\/\S+$/.test(sharedText);
    if (looksLikeSource && els.sourceUrlInput) {
      els.sourceUrlInput.value = sharedText;
      void handleFetchSource();
    } else if (els.userInput) {
      els.userInput.value = sharedText;
    }
  }

  const onSharedIntent = (event) => {
    void handleIncomingSharePayload(event?.detail);
  };
  win.addEventListener("axial-shared-intent", onSharedIntent);

  const ready = refreshConfig().then(async (cfg) => {
    await refreshBooksCatalog();
    // Consume any Share-to-Axial payload queued before DOM ready or passed via ?share=
    if (win.__AXIAL_PENDING_SHARE__) {
      await handleIncomingSharePayload(win.__AXIAL_PENDING_SHARE__);
    } else if (win.location?.search) {
      try {
        const params = new URLSearchParams(win.location.search);
        const sharedParam = params.get("share");
        if (sharedParam) {
          await handleIncomingSharePayload({ text: sharedParam });
        }
      } catch {}
    }
    // Launch the quick spotlight tour automatically on first run (outside headless test harnesses)
    const isRealViewport = (win.innerWidth || 0) > 0 && !options.disableAutoTour && !win.__AXIAL_DISABLE_AUTO_TOUR__;
    if (!hasSeenTour && isRealViewport && els.tourOverlay) {
      win.setTimeout(() => {
        if (!hasSeenTour && els.settingsScreen.classList.contains("active")) {
          startTour();
        }
      }, 320);
    }
    return cfg;
  });

  return {
    ready,
    destroy() {
      win.removeEventListener("axial-shared-intent", onSharedIntent);
      cancelChapterAutoRoll();
      clearTouchBrakeTimer();
      timerGuard.cancel();
    },
  };
}

// Auto-boot in browser / Tauri webview (skipped during Node test imports)
if (typeof document !== "undefined" && !globalThis.__RSVP_TEST_MODE__) {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initApp(document, window));
  } else {
    initApp(document, window);
  }
}
