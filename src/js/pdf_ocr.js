/**
 * Cross-platform, 100% offline PDF.js text recovery + Tesseract.js WASM OCR pipeline.
 * Runs identically in Android WebView, iOS/macOS WKWebView, Windows WebView2, and Linux WebKitGTK.
 */

let pdfJsPromise = null;
let tesseractGlobalPromise = null;
let sharedOcrWorkerPromise = null;
let activeProgressCallback = null;

export function base64ToUint8Array(b64) {
  if (!b64) return new Uint8Array(0);
  if (typeof Buffer !== "undefined") {
    return new Uint8Array(Buffer.from(b64, "base64"));
  }
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

/**
 * Joins PDF.js `getTextContent().items` into clean reading prose, preserving paragraph breaks
 * and de-hyphenating soft line-end breaks.
 */
export function joinPdfTextItems(items) {
  if (!Array.isArray(items) || items.length === 0) return "";
  const lines = [];
  let current = "";
  let lastY = null;

  for (const item of items) {
    const str = typeof item?.str === "string" ? item.str : "";
    const y = Array.isArray(item?.transform) ? item.transform[5] : null;

    if (lastY !== null && y !== null && Math.abs(y - lastY) > 6) {
      if (current.trim()) lines.push(current.trim());
      if (Math.abs(y - lastY) > 18) lines.push(""); // paragraph gap
      current = "";
    }

    if (str) {
      if (current && !current.endsWith(" ") && !str.startsWith(" ")) {
        current += " ";
      }
      current += str;
    }

    if (item?.hasEOL) {
      if (current.trim()) lines.push(current.trim());
      current = "";
    }

    if (y !== null) lastY = y;
  }
  if (current.trim()) lines.push(current.trim());

  // Unwrap soft hyphenated line breaks and collapse excess blank lines
  const paragraphs = [];
  let buf = "";
  for (const line of lines) {
    if (!line) {
      if (buf.trim()) {
        paragraphs.push(buf.trim());
        buf = "";
      }
      continue;
    }
    if (!buf) {
      buf = line;
    } else if (buf.endsWith("-") && !buf.endsWith("--") && /^[a-z]/.test(line)) {
      buf = buf.slice(0, -1) + line;
    } else {
      buf += " " + line;
    }
  }
  if (buf.trim()) paragraphs.push(buf.trim());
  return paragraphs.join("\n\n").trim();
}

/**
 * Maps extracted per-page strings (1-based index -> text) onto book chapters that need hydration.
 */
export function buildChapterHydrationUpdates(chapters, pageTextMap) {
  const updates = [];
  if (!Array.isArray(chapters)) return updates;
  for (const ch of chapters) {
    if (!ch?.needs_ocr) continue;
    const start = Math.max(1, ch.page_start || 1);
    const end = Math.max(start, ch.page_end || start);
    const parts = [];
    for (let p = start; p <= end; p++) {
      const txt = pageTextMap.get(p);
      if (txt && txt.trim()) parts.push(txt.trim());
    }
    const joined = parts.join("\n\n").trim();
    if (joined.length >= 4) {
      updates.push({ chapter_index: ch.index, text: joined });
    }
  }
  return updates;
}

async function loadPdfJs() {
  if (!pdfJsPromise) {
    pdfJsPromise = (async () => {
      const mod = await import("../vendor/pdfjs/pdf.min.mjs");
      const pdfjs = mod?.default?.getDocument ? mod.default : mod;
      if (pdfjs?.GlobalWorkerOptions && !pdfjs.GlobalWorkerOptions.workerSrc) {
        pdfjs.GlobalWorkerOptions.workerSrc = new URL(
          "../vendor/pdfjs/pdf.worker.min.mjs",
          import.meta.url
        ).href;
      }
      return pdfjs;
    })().catch((err) => {
      pdfJsPromise = null;
      throw new Error(`Failed loading bundled PDF.js engine: ${err?.message || err}`);
    });
  }
  return pdfJsPromise;
}

async function loadTesseractGlobal(win = window, doc = document) {
  if (win.Tesseract && typeof win.Tesseract.createWorker === "function") {
    return win.Tesseract;
  }
  if (!tesseractGlobalPromise) {
    tesseractGlobalPromise = new Promise((resolve, reject) => {
      const script = doc.createElement("script");
      script.src = new URL("../vendor/tesseract/tesseract.min.js", import.meta.url).href;
      script.async = true;
      script.onload = () => {
        if (win.Tesseract && typeof win.Tesseract.createWorker === "function") {
          resolve(win.Tesseract);
        } else {
          tesseractGlobalPromise = null;
          reject(new Error("Bundled Tesseract.js loaded without global Tesseract API."));
        }
      };
      script.onerror = () => {
        tesseractGlobalPromise = null;
        reject(new Error("Failed loading bundled Tesseract.js script."));
      };
      doc.head.appendChild(script);
    });
  }
  return tesseractGlobalPromise;
}

async function getOcrWorker(win = window, doc = document) {
  if (!sharedOcrWorkerPromise) {
    sharedOcrWorkerPromise = (async () => {
      const Tesseract = await loadTesseractGlobal(win, doc);
      const workerPath = new URL("../vendor/tesseract/worker.min.js", import.meta.url).href;
      const corePath = new URL(
        "../vendor/tesseract/tesseract-core-lstm.wasm.js",
        import.meta.url
      ).href;
      const langPath = new URL("../vendor/tesseract", import.meta.url).href;
      // OEM 1 = LSTM neural engine matching bundled eng.traineddata.gz (4.0.0_best_int)
      return Tesseract.createWorker("eng", 1, {
        workerPath,
        corePath,
        langPath,
        workerBlobURL: false,
        gzip: true,
        logger: (msg) => {
          if (activeProgressCallback && msg?.status) {
            const pct =
              typeof msg.progress === "number" ? Math.round(msg.progress * 100) : null;
            activeProgressCallback({ status: msg.status, progress: pct });
          }
        },
      });
    })().catch((err) => {
      sharedOcrWorkerPromise = null;
      throw new Error(`Failed initializing on-device Tesseract OCR: ${err?.message || err}`);
    });
  }
  return sharedOcrWorkerPromise;
}

async function openPdfDocument(pdfBytes) {
  const pdfjs = await loadPdfJs();
  const data = pdfBytes instanceof Uint8Array ? pdfBytes : new Uint8Array(pdfBytes);
  const loadingTask = pdfjs.getDocument({
    data,
    useSystemFonts: true,
    isEvalSupported: false,
    disableFontFace: true,
  });
  return loadingTask.promise;
}

async function renderPdfPageToCanvas(page, doc = document) {
  const baseViewport = page.getViewport({ scale: 1 });
  const maxDim = Math.max(baseViewport.width || 612, baseViewport.height || 792);
  // Target crisp ~2.0x scale while capping max edge at 2000px to keep mobile RAM safe
  const scale = Math.min(2.0, Math.max(1.25, 2000 / maxDim));
  const viewport = page.getViewport({ scale });
  const canvas = doc.createElement("canvas");
  canvas.width = Math.max(1, Math.round(viewport.width));
  canvas.height = Math.max(1, Math.round(viewport.height));
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) {
    throw new Error("2D canvas context unavailable for PDF OCR rendering.");
  }
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  await page.render({ canvasContext: ctx, viewport }).promise;
  return canvas;
}

export function createPdfOcrPipeline({ invoke, win = window, doc = document }) {
  // Keep a small single-book source PDF buffer cache in memory so sequential chapter OCR is instant
  let cachedSourceBookId = null;
  let cachedSourceBytes = null;

  async function loadBookSourcePdf(bookId, onProgress = null) {
    if (cachedSourceBookId === bookId && cachedSourceBytes) {
      return cachedSourceBytes;
    }
    const chunks = [];
    let offset = 0;
    let totalBytes = 0;
    const chunkSize = 1536 * 1024;
    while (true) {
      const res = await invoke("read_book_source_chunk", {
        book_id: bookId,
        offset,
        max_bytes: chunkSize,
      });
      totalBytes = res.total_bytes || totalBytes;
      if (res.bytes_b64) {
        chunks.push(base64ToUint8Array(res.bytes_b64));
      }
      offset = res.next_offset ?? offset;
      if (onProgress && totalBytes > 0) {
        onProgress(`Loading PDF (${Math.min(100, Math.round((offset / totalBytes) * 100))}%)…`);
      }
      if (res.eof || !res.bytes_b64) break;
    }
    let len = 0;
    for (const c of chunks) len += c.length;
    const merged = new Uint8Array(len);
    let pos = 0;
    for (const c of chunks) {
      merged.set(c, pos);
      pos += c.length;
    }
    cachedSourceBookId = bookId;
    cachedSourceBytes = merged;
    return merged;
  }

  function clearCachedSource(bookId = null) {
    if (!bookId || cachedSourceBookId === bookId) {
      cachedSourceBookId = null;
      cachedSourceBytes = null;
    }
  }

  /**
   * Fast digital-PDF text recovery via bundled PDF.js (handles CIDFont/Identity-H/Form XObjects
   * that pure-Rust PDF extractors miss). Probes 5 spread pages first so true scanned books
   * exit in <200 ms without scanning hundreds of image pages.
   */
  async function recoverDigitalPdfBook(pdfBytes, bookIndex, onProgress = null) {
    const chapters = bookIndex?.chapters || [];
    const pendingChapters = chapters.filter((c) => c.needs_ocr);
    if (!pendingChapters.length) return [];

    const pdfDoc = await openPdfDocument(pdfBytes);
    try {
      const totalPages = pdfDoc.numPages || 0;
      if (totalPages === 0) return [];

      // Collect unique 1-based page numbers belonging to pending chapters
      const neededPagesSet = new Set();
      for (const ch of pendingChapters) {
        const s = Math.max(1, Math.min(totalPages, ch.page_start || 1));
        const e = Math.max(s, Math.min(totalPages, ch.page_end || s));
        for (let p = s; p <= e; p++) neededPagesSet.add(p);
      }
      const neededPages = Array.from(neededPagesSet).sort((a, b) => a - b);
      if (!neededPages.length) return [];

      // Probe 5 pages spread across the book to confirm whether selectable text exists
      const sampleCount = Math.min(5, neededPages.length);
      let foundSelectableText = false;
      const pageTextMap = new Map();
      for (let i = 0; i < sampleCount; i++) {
        const idx =
          sampleCount === 1
            ? 0
            : Math.min(
                neededPages.length - 1,
                Math.round((i * (neededPages.length - 1)) / (sampleCount - 1))
              );
        const pNum = neededPages[idx];
        const page = await pdfDoc.getPage(pNum);
        const content = await page.getTextContent();
        const text = joinPdfTextItems(content.items);
        pageTextMap.set(pNum, text);
        if (text.replace(/\s+/g, "").length >= 20) {
          foundSelectableText = true;
        }
      }

      if (!foundSelectableText) {
        return [];
      }

      // Digital PDF confirmed! Extract all remaining pending pages cleanly with progress updates
      let done = pageTextMap.size;
      for (const pNum of neededPages) {
        if (pageTextMap.has(pNum)) continue;
        const page = await pdfDoc.getPage(pNum);
        const content = await page.getTextContent();
        pageTextMap.set(pNum, joinPdfTextItems(content.items));
        done += 1;
        if (onProgress && (done % 10 === 0 || done === neededPages.length)) {
          onProgress(`Extracting PDF text (${done} / ${neededPages.length} pages)…`);
        }
      }

      return buildChapterHydrationUpdates(chapters, pageTextMap);
    } finally {
      await pdfDoc.destroy?.();
    }
  }

  /**
   * Runs hybrid PDF.js text check + on-device Tesseract.js WASM OCR for a single chapter's
   * page range (`startPage..=endPage`) and returns the extracted prose.
   */
  async function extractOrOcrChapter(bookId, startPage, endPage, onProgress = null) {
    const pdfBytes = await loadBookSourcePdf(bookId, onProgress);
    const pdfDoc = await openPdfDocument(pdfBytes);
    try {
      const totalPages = pdfDoc.numPages || 0;
      const s = Math.max(1, Math.min(totalPages, startPage || 1));
      const e = Math.max(s, Math.min(totalPages, endPage || s));
      const spanLen = e - s + 1;
      const pageResults = [];
      let ocrWorker = null;

      for (let p = s; p <= e; p++) {
        const localIdx = p - s + 1;
        if (onProgress) {
          onProgress(`Inspecting page ${p} (${localIdx}/${spanLen})…`);
        }
        const page = await pdfDoc.getPage(p);
        // 1. Check PDF.js text layer first (instant if digital font)
        const content = await page.getTextContent();
        const directText = joinPdfTextItems(content.items);
        if (directText.replace(/\s+/g, "").length >= 16) {
          pageResults.push(directText);
          continue;
        }

        // 2. True scanned image page -> render to offscreen canvas & run bundled Tesseract.js WASM
        if (onProgress) {
          onProgress(`Rendering scanned page ${p} (${localIdx}/${spanLen})…`);
        }
        const canvas = await renderPdfPageToCanvas(page, doc);
        try {
          if (!ocrWorker) {
            if (onProgress) onProgress(`Loading on-device Tesseract OCR engine…`);
            activeProgressCallback = ({ status, progress }) => {
              if (!onProgress) return;
              const pctStr = progress !== null ? ` (${progress}%)` : "";
              onProgress(`Tesseract OCR p.${p} (${localIdx}/${spanLen}): ${status}${pctStr}`);
            };
            ocrWorker = await getOcrWorker(win, doc);
          }
          activeProgressCallback = ({ status, progress }) => {
            if (!onProgress) return;
            const pctStr = progress !== null ? ` (${progress}%)` : "";
            onProgress(`Tesseract OCR p.${p} (${localIdx}/${spanLen}): ${status}${pctStr}`);
          };
          const { data } = await ocrWorker.recognize(canvas);
          const cleaned = String(data?.text || "").trim();
          if (cleaned) {
            pageResults.push(cleaned);
          }
        } finally {
          activeProgressCallback = null;
          canvas.width = 0;
          canvas.height = 0;
        }
      }

      const combined = pageResults.join("\n\n").trim();
      if (!combined) {
        throw new Error(`No readable text detected on pages ${s}–${e}.`);
      }
      return combined;
    } finally {
      activeProgressCallback = null;
      await pdfDoc.destroy?.();
    }
  }

  /**
   * Quick Read fallback when Rust PDF extraction fails: tries PDF.js text extraction first,
   * then Tesseract.js WASM OCR on short scanned PDFs (up to 6 pages; longer scanned books
   * are directed to the Books tab for lazy per-chapter OCR).
   */
  async function extractQuickReadPdf(pdfBytes, onProgress = null) {
    const pdfDoc = await openPdfDocument(pdfBytes);
    try {
      const totalPages = pdfDoc.numPages || 0;
      if (totalPages === 0) {
        throw new Error("PDF contains no pages.");
      }
      const pagesToRead = Math.min(totalPages, 80);
      const textParts = [];
      for (let p = 1; p <= pagesToRead; p++) {
        const page = await pdfDoc.getPage(p);
        const content = await page.getTextContent();
        const txt = joinPdfTextItems(content.items);
        if (txt) textParts.push(txt);
        if (onProgress && (p % 10 === 0 || p === pagesToRead)) {
          onProgress(`Extracting PDF text (${p}/${pagesToRead} pages)…`);
        }
      }
      const combinedText = textParts.join("\n\n").trim();
      if (combinedText.replace(/\s+/g, "").length >= 20) {
        return combinedText;
      }

      // Scanned PDF in Quick Read -> OCR up to 6 pages directly, or guide user to Books tab
      if (totalPages > 6) {
        throw new Error(
          `This ${totalPages}-page PDF appears to be scanned images. Open the Books tab to index it and run lazy per-chapter Tesseract OCR.`
        );
      }

      const ocrParts = [];
      const worker = await getOcrWorker(win, doc);
      for (let p = 1; p <= totalPages; p++) {
        const page = await pdfDoc.getPage(p);
        const canvas = await renderPdfPageToCanvas(page, doc);
        try {
          activeProgressCallback = ({ status, progress }) => {
            if (!onProgress) return;
            const pctStr = progress !== null ? ` (${progress}%)` : "";
            onProgress(`Tesseract OCR page ${p}/${totalPages}: ${status}${pctStr}`);
          };
          const { data } = await worker.recognize(canvas);
          const cleaned = String(data?.text || "").trim();
          if (cleaned) ocrParts.push(cleaned);
        } finally {
          activeProgressCallback = null;
          canvas.width = 0;
          canvas.height = 0;
        }
      }
      const ocrCombined = ocrParts.join("\n\n").trim();
      if (!ocrCombined) {
        throw new Error("No readable text found after Tesseract OCR.");
      }
      return ocrCombined;
    } finally {
      activeProgressCallback = null;
      await pdfDoc.destroy?.();
    }
  }

  return {
    loadBookSourcePdf,
    recoverDigitalPdfBook,
    extractOrOcrChapter,
    extractQuickReadPdf,
    clearCachedSource,
  };
}
