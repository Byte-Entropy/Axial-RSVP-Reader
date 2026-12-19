import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  base64ToUint8Array,
  buildChapterHydrationUpdates,
  joinPdfTextItems,
} from "../../src/js/pdf_ocr.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..");

test("joinPdfTextItems preserves paragraphs and unwraps soft hyphenated line breaks", () => {
  const items = [
    { str: "Don't", transform: [1, 0, 0, 1, 72, 700] },
    { str: "panic about improb-", transform: [1, 0, 0, 1, 110, 700], hasEOL: true },
    { str: "ability drives.", transform: [1, 0, 0, 1, 72, 686], hasEOL: true },
    { str: "Second paragraph starts here.", transform: [1, 0, 0, 1, 72, 650], hasEOL: true },
  ];
  const joined = joinPdfTextItems(items);
  assert.equal(joined, "Don't panic about improbability drives.\n\nSecond paragraph starts here.");
});

test("buildChapterHydrationUpdates maps only needs_ocr chapters with recovered page text", () => {
  const chapters = [
    { index: 0, page_start: 1, page_end: 2, needs_ocr: false },
    { index: 1, page_start: 3, page_end: 4, needs_ocr: true },
    { index: 2, page_start: 5, page_end: 5, needs_ocr: true },
  ];
  const pageMap = new Map([
    [1, "Already hydrated chapter"],
    [3, "Chapter two page three text."],
    [4, "Chapter two page four text."],
    [5, "   "],
  ]);
  const updates = buildChapterHydrationUpdates(chapters, pageMap);
  assert.equal(updates.length, 1);
  assert.equal(updates[0].chapter_index, 1);
  assert.equal(updates[0].text, "Chapter two page three text.\n\nChapter two page four text.");
});

test("base64ToUint8Array decodes binary payloads accurately", () => {
  const orig = new Uint8Array([0x25, 0x50, 0x44, 0x46, 0x2d, 0x31, 0x2e, 0x37]);
  const b64 = Buffer.from(orig).toString("base64");
  assert.deepEqual(base64ToUint8Array(b64), orig);
});

test("offline PDF.js and Tesseract.js WASM vendor assets are bundled in src/vendor", () => {
  const required = [
    "src/vendor/pdfjs/pdf.min.mjs",
    "src/vendor/pdfjs/pdf.worker.min.mjs",
    "src/vendor/tesseract/tesseract.min.js",
    "src/vendor/tesseract/worker.min.js",
    "src/vendor/tesseract/tesseract-core-lstm.wasm.js",
    "src/vendor/tesseract/eng.traineddata.gz",
  ];
  for (const rel of required) {
    const full = path.join(REPO_ROOT, rel);
    assert.ok(fs.existsSync(full), `Missing bundled vendor asset: ${rel}`);
    assert.ok(fs.statSync(full).size > 1024, `Vendor asset looks empty: ${rel}`);
  }
});
