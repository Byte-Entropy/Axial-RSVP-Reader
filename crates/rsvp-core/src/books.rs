use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ingest::{extract_pdf_pages_allow_scanned, parse_epub_chapters, parse_file};
use crate::pacer::{clamp_wpm, DEFAULT_WPM};

const CHAPTER_CACHE_CAPACITY: usize = 8;
const TARGET_CHUNK_WORDS: usize = 3200;
const MAX_CHAPTER_WORDS: usize = 4800;
const PDF_FALLBACK_PAGES_PER_SECTION: usize = 18;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterMeta {
    pub index: usize,
    pub title: String,
    pub word_count: usize,
    pub start_word_global: usize,
    pub percent: u8,
    #[serde(default)]
    pub page_start: Option<usize>,
    #[serde(default)]
    pub page_end: Option<usize>,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub needs_ocr: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookSummary {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: Option<String>,
    pub format: String,
    pub total_words: usize,
    pub total_chapters: usize,
    #[serde(default)]
    pub total_pages: Option<usize>,
    pub file_size_bytes: usize,
    pub current_chapter: usize,
    pub current_word_index: usize,
    pub global_word_offset: usize,
    pub percent: u8,
    pub wpm: u32,
    pub added_at: u64,
    pub last_opened_at: u64,
    #[serde(default)]
    pub scanned_pages_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookIndex {
    pub summary: BookSummary,
    pub chapters: Vec<ChapterMeta>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryCatalog {
    pub books: Vec<BookSummary>,
    pub total_books: usize,
    pub total_words_indexed: usize,
    pub cached_chapters_in_ram: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveBookContext {
    pub book_id: String,
    pub book_title: String,
    pub chapter_index: usize,
    pub chapter_title: String,
    pub total_chapters: usize,
    pub chapter_word_count: usize,
    pub chapter_start_word_global: usize,
    pub book_total_words: usize,
    pub has_prev_chapter: bool,
    pub has_next_chapter: bool,
    pub chapters: Vec<ChapterMeta>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookSearchHit {
    pub chapter_index: usize,
    pub chapter_title: String,
    pub word_index: usize,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterHydrationInput {
    pub chapter_index: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookSourceChunk {
    pub bytes_b64: String,
    pub total_bytes: u64,
    pub next_offset: u64,
    pub eof: bool,
}

/// Intermediate parsed book produced off the UI/mutex thread before committing to disk cache.
#[derive(Debug, Clone)]
pub struct IndexedBookPayload {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub format: String,
    pub total_pages: Option<usize>,
    pub file_size_bytes: usize,
    pub chapters: Vec<IndexedChapterData>,
    pub scanned_pages_count: usize,
    /// Retained only when a PDF has scanned/image pages so lazy OCR can hydrate chapters later.
    pub source_pdf_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct IndexedChapterData {
    pub title: String,
    pub text: String,
    pub word_count: usize,
    pub page_start: Option<usize>,
    pub page_end: Option<usize>,
    pub preview: String,
    pub needs_ocr: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CatalogFile {
    #[serde(default)]
    books: Vec<BookSummary>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hash_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn clean_filename_title(filename: &str) -> String {
    let base = filename
        .rsplit('/')
        .next()
        .unwrap_or(filename)
        .rsplit('\\')
        .next()
        .unwrap_or(filename);
    let stem = base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base);
    let cleaned = stem
        .replace(['_', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.is_empty() {
        "Untitled Book".to_string()
    } else {
        cleaned
    }
}

fn make_chapter_preview(text: &str) -> String {
    let collapsed = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("[[MEDIA:"))
        .take(5)
        .collect::<Vec<_>>()
        .join(" ");
    let normalized = collapsed.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = normalized.chars().collect();
    if chars.len() > 120 {
        let prefix: String = chars[..120].iter().collect();
        format!("{prefix}...")
    } else {
        normalized
    }
}

fn is_book_chapter_heading(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || t.len() > 90 {
        return false;
    }
    if t.starts_with('#') {
        let rest = t.trim_start_matches('#').trim();
        return !rest.is_empty() && rest.chars().count() <= 80 && !rest.ends_with('.');
    }
    if t.ends_with('.') || t.ends_with(',') || t.ends_with(';') {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "prologue"
            | "epilogue"
            | "preface"
            | "foreword"
            | "introduction"
            | "afterword"
            | "interlude"
            | "appendix"
            | "contents"
            | "table of contents"
    ) {
        return true;
    }
    for prefix in ["chapter ", "part ", "book ", "act ", "section "] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let first = rest.split_whitespace().next().unwrap_or("");
            let is_num_or_roman = !first.is_empty()
                && (first.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.')
                    || first.chars().all(|c| matches!(c, 'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm' | ':' | '.'))
                    || matches!(
                        first.trim_end_matches(':'),
                        "one" | "two" | "three" | "four" | "five" | "six" | "seven" | "eight" | "nine" | "ten"
                    ));
            if is_num_or_roman {
                return true;
            }
        }
    }
    false
}

fn normalize_heading_title(line: &str) -> String {
    line.trim().trim_start_matches('#').trim().to_string()
}

fn split_large_chapter(
    base_title: &str,
    text: &str,
    page_start: Option<usize>,
    page_end: Option<usize>,
) -> Vec<IndexedChapterData> {
    let total_words = text.split_whitespace().count();
    if total_words <= MAX_CHAPTER_WORDS {
        return vec![IndexedChapterData {
            title: base_title.to_string(),
            preview: make_chapter_preview(text),
            word_count: total_words,
            text: text.to_string(),
            page_start,
            page_end,
            needs_ocr: false,
        }];
    }

    let paragraphs: Vec<&str> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();

    let mut chunks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_words = 0usize;

    for para in paragraphs {
        let p_words = para.split_whitespace().count();
        if cur_words > 0 && cur_words + p_words > TARGET_CHUNK_WORDS {
            chunks.push(std::mem::take(&mut cur));
            cur_words = 0;
        }
        if !cur.is_empty() {
            cur.push_str("\n\n");
        }
        cur.push_str(para);
        cur_words += p_words;
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }

    let total_parts = chunks.len();
    if total_parts <= 1 {
        return vec![IndexedChapterData {
            title: base_title.to_string(),
            preview: make_chapter_preview(text),
            word_count: total_words,
            text: text.to_string(),
            page_start,
            page_end,
            needs_ocr: false,
        }];
    }

    let mut out = Vec::with_capacity(total_parts);
    for (idx, chunk) in chunks.into_iter().enumerate() {
        let wc = chunk.split_whitespace().count();
        let part_title = if base_title == "Section" {
            format!("Section {}", idx + 1)
        } else {
            format!("{base_title} (Part {}/{})", idx + 1, total_parts)
        };
        let (ps, pe) = match (page_start, page_end) {
            (Some(s), Some(e)) if e >= s => {
                let span = e - s + 1;
                let sub_s = s + (idx * span) / total_parts;
                let sub_e = (s + ((idx + 1) * span) / total_parts)
                    .saturating_sub(1)
                    .max(sub_s)
                    .min(e);
                (Some(sub_s), Some(sub_e))
            }
            other => other,
        };
        out.push(IndexedChapterData {
            title: part_title,
            preview: make_chapter_preview(&chunk),
            word_count: wc,
            text: chunk,
            page_start: ps,
            page_end: pe,
            needs_ocr: false,
        });
    }
    out
}

fn denoise_pdf_book_pages(raw_pages: &[String]) -> Vec<String> {
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for page in raw_pages {
        for line in page.lines().map(str::trim) {
            if !line.is_empty() && line.len() <= 100 {
                *freq.entry(line).or_insert(0) += 1;
            }
        }
    }
    let repeated: HashSet<&str> = freq
        .into_iter()
        .filter(|(_, count)| *count >= 3)
        .map(|(line, _)| line)
        .collect();

    let mut cleaned_pages = Vec::with_capacity(raw_pages.len());
    for page in raw_pages {
        let mut blocks: Vec<String> = Vec::new();
        let mut current = String::new();
        for raw_line in page.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                if !current.is_empty() {
                    blocks.push(std::mem::take(&mut current));
                }
                continue;
            }
            if line.chars().all(|c| c.is_ascii_digit()) {
                continue; // standalone page number
            }
            if repeated.contains(line) {
                continue; // repeated running header/footer
            }
            if is_book_chapter_heading(line) {
                if !current.is_empty() {
                    blocks.push(std::mem::take(&mut current));
                }
                let clean_h = normalize_heading_title(line);
                blocks.push(format!("# {clean_h}"));
                continue;
            }
            if current.is_empty() {
                current.push_str(line);
            } else if current.ends_with('-')
                && line.chars().next().is_some_and(|c| c.is_lowercase())
            {
                current.pop();
                current.push_str(line);
            } else {
                current.push(' ');
                current.push_str(line);
            }
        }
        if !current.is_empty() {
            blocks.push(current);
        }
        cleaned_pages.push(blocks.join("\n\n"));
    }
    cleaned_pages
}

fn segment_pdf_pages_into_chapters(
    pages: &[String],
    outlines: &[(String, usize)],
    scanned_pages: &[usize],
) -> Vec<IndexedChapterData> {
    let cleaned_pages = denoise_pdf_book_pages(pages);
    let scanned_set: HashSet<usize> = scanned_pages.iter().copied().collect();
    let total_pages = cleaned_pages.len();

    // Helper: mark chapters that contain scanned/empty pages so lazy OCR can hydrate them
    let mark_ocr_flags = |mut chapters: Vec<IndexedChapterData>| -> Vec<IndexedChapterData> {
        for ch in &mut chapters {
            if let (Some(ps), Some(pe)) = (ch.page_start, ch.page_end) {
                let has_scanned = (ps..=pe).any(|p| scanned_set.contains(&p));
                if has_scanned && (ch.word_count == 0 || (ps..=pe).filter(|p| scanned_set.contains(p)).count() * 2 >= (pe - ps + 1)) {
                    ch.needs_ocr = true;
                }
            }
        }
        chapters
    };

    // 1. Prefer real embedded PDF /Outlines bookmark boundaries when present
    if outlines.len() >= 2 && total_pages > 0 {
        let mut sorted: Vec<(String, usize)> = outlines
            .iter()
            .filter(|(_, p)| *p >= 1 && *p <= total_pages)
            .cloned()
            .collect();
        sorted.sort_by_key(|(_, p)| *p);
        sorted.dedup_by_key(|(_, p)| *p);

        if sorted.len() >= 2 {
            let mut chapters = Vec::new();
            // Include front-matter pages before the first outline bookmark if they have content
            if sorted[0].1 > 1 {
                let ps = 1;
                let pe = sorted[0].1 - 1;
                let joined = cleaned_pages[ps - 1..pe]
                    .iter()
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if !joined.trim().is_empty() {
                    chapters.extend(split_large_chapter("Front Matter", &joined, Some(ps), Some(pe)));
                }
            }
            for (idx, (title, start_p)) in sorted.iter().enumerate() {
                let end_p = if idx + 1 < sorted.len() {
                    (sorted[idx + 1].1 - 1).max(*start_p)
                } else {
                    total_pages
                };
                let joined = cleaned_pages[*start_p - 1..end_p]
                    .iter()
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if joined.trim().is_empty() {
                    chapters.push(IndexedChapterData {
                        title: title.clone(),
                        text: format!("# {title}\n\n[Scanned pages {start_p}–{end_p} — run OCR to extract text]"),
                        word_count: 0,
                        page_start: Some(*start_p),
                        page_end: Some(end_p),
                        preview: format!("Scanned pages {start_p}–{end_p} (tap Run OCR to extract)"),
                        needs_ocr: true,
                    });
                } else {
                    chapters.extend(split_large_chapter(title, &joined, Some(*start_p), Some(end_p)));
                }
            }
            if !chapters.is_empty() {
                return mark_ocr_flags(chapters);
            }
        }
    }

    // 2. Try grouping by detected chapter headings across pages
    let mut detected: Vec<(String, String, usize, usize)> = Vec::new();
    let mut cur_title = String::from("Opening");
    let mut cur_buf = String::new();
    let mut cur_start_page = 1usize;
    let mut cur_end_page = 1usize;
    let mut heading_hits = 0usize;

    for (p_idx, page_text) in cleaned_pages.iter().enumerate() {
        let page_num = p_idx + 1;
        if page_text.trim().is_empty() {
            continue;
        }
        for block in page_text.split("\n\n") {
            let trimmed = block.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("# ") {
                let heading = rest.trim();
                if !heading.is_empty() {
                    heading_hits += 1;
                    if !cur_buf.trim().is_empty() {
                        detected.push((
                            cur_title.clone(),
                            std::mem::take(&mut cur_buf),
                            cur_start_page,
                            cur_end_page,
                        ));
                    }
                    cur_title = heading.to_string();
                    cur_start_page = page_num;
                    cur_end_page = page_num;
                    cur_buf.push_str(trimmed);
                    continue;
                }
            }
            if cur_buf.is_empty() {
                cur_start_page = page_num;
            } else {
                cur_buf.push_str("\n\n");
            }
            cur_buf.push_str(trimmed);
            cur_end_page = page_num;
        }
    }
    if !cur_buf.trim().is_empty() {
        detected.push((cur_title, cur_buf, cur_start_page, cur_end_page));
    }

    if heading_hits >= 2 && detected.len() >= 2 {
        let mut chapters = Vec::new();
        for (title, text, ps, pe) in detected {
            let wc = text.split_whitespace().count();
            if wc == 0 {
                continue;
            }
            chapters.extend(split_large_chapter(&title, &text, Some(ps), Some(pe)));
        }
        if !chapters.is_empty() {
            return mark_ocr_flags(chapters);
        }
    }

    // 3. Fallback: group pages into crisp navigable page sections (e.g. Pages 1–18, 19–36)
    let mut sections: Vec<IndexedChapterData> = Vec::new();
    let mut buf = String::new();
    let mut sec_words = 0usize;
    let mut sec_start = 1usize;
    let mut sec_end = 1usize;
    let mut pages_in_sec = 0usize;

    for (p_idx, page_text) in cleaned_pages.iter().enumerate() {
        let page_num = p_idx + 1;
        let trimmed = page_text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let pw = trimmed.split_whitespace().count();
        if sec_words > 0
            && (sec_words + pw > TARGET_CHUNK_WORDS || pages_in_sec >= PDF_FALLBACK_PAGES_PER_SECTION)
        {
            let title = if sec_start == sec_end {
                format!("Page {sec_start}")
            } else {
                format!("Pages {sec_start}–{sec_end}")
            };
            sections.extend(split_large_chapter(&title, &buf, Some(sec_start), Some(sec_end)));
            buf.clear();
            sec_words = 0;
            pages_in_sec = 0;
        }
        if buf.is_empty() {
            sec_start = page_num;
        } else {
            buf.push_str("\n\n");
        }
        buf.push_str(trimmed);
        sec_end = page_num;
        sec_words += pw;
        pages_in_sec += 1;
    }

    if !buf.trim().is_empty() {
        let title = if cleaned_pages.len() == 1 {
            "Document".to_string()
        } else if sec_start == sec_end {
            format!("Page {sec_start}")
        } else {
            format!("Pages {sec_start}–{sec_end}")
        };
        sections.extend(split_large_chapter(&title, &buf, Some(sec_start), Some(sec_end)));
    }

    // 4. Scanned-only PDF fallback: build page-range OCR chapters so lazy OCR can hydrate them
    if sections.is_empty() && total_pages > 0 {
        let mut p = 1usize;
        while p <= total_pages {
            let end_p = (p + PDF_FALLBACK_PAGES_PER_SECTION - 1).min(total_pages);
            let title = if p == end_p {
                format!("Page {p} (Scanned)")
            } else {
                format!("Pages {p}–{end_p} (Scanned)")
            };
            sections.push(IndexedChapterData {
                title,
                text: format!("[Scanned pages {p}–{end_p} — tap Run OCR to extract text]"),
                word_count: 0,
                page_start: Some(p),
                page_end: Some(end_p),
                preview: format!("Scanned pages {p}–{end_p} — ready for lazy OCR"),
                needs_ocr: true,
            });
            p = end_p + 1;
        }
        return sections;
    }

    mark_ocr_flags(sections)
}

fn segment_plain_text_into_chapters(text: &str) -> Vec<IndexedChapterData> {
    let mut raw_sections: Vec<(String, String)> = Vec::new();
    let mut cur_title = String::from("Opening");
    let mut cur_lines: Vec<String> = Vec::new();
    let mut heading_hits = 0usize;

    for line in text.lines() {
        let trimmed = line.trim();
        if is_book_chapter_heading(trimmed) {
            heading_hits += 1;
            let body = cur_lines.join("\n").trim().to_string();
            if !body.is_empty() {
                raw_sections.push((cur_title.clone(), body));
            }
            cur_lines.clear();
            cur_title = normalize_heading_title(trimmed);
            cur_lines.push(if trimmed.starts_with('#') {
                trimmed.to_string()
            } else {
                format!("# {cur_title}")
            });
        } else {
            cur_lines.push(line.to_string());
        }
    }
    let tail = cur_lines.join("\n").trim().to_string();
    if !tail.is_empty() {
        raw_sections.push((cur_title, tail));
    }

    if heading_hits >= 2 && raw_sections.len() >= 2 {
        let mut out = Vec::new();
        for (title, body) in raw_sections {
            if body.split_whitespace().count() > 0 {
                out.extend(split_large_chapter(&title, &body, None, None));
            }
        }
        if !out.is_empty() {
            return out;
        }
    }

    split_large_chapter("Section", text.trim(), None, None)
}

/// Parses and segments any supported book/long-document file into an indexed chapter payload.
/// Safe to execute on a background worker thread without locking application state.
pub fn index_book_from_file(filename: &str, bytes: &[u8]) -> Result<IndexedBookPayload, String> {
    if bytes.is_empty() {
        return Err("File is empty".to_string());
    }

    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let id = hash_bytes(bytes);
    let fallback_title = clean_filename_title(filename);

    match ext.as_str() {
        "epub" => {
            let epub = parse_epub_chapters(bytes)?;
            let mut chapters = Vec::new();
            for (ch_title, ch_text) in epub.chapters {
                if ch_text.split_whitespace().count() == 0 {
                    continue;
                }
                chapters.extend(split_large_chapter(&ch_title, &ch_text, None, None));
            }
            if chapters.is_empty() {
                return Err("No readable chapters found in EPUB".to_string());
            }
            Ok(IndexedBookPayload {
                id,
                title: epub
                    .title
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or(fallback_title),
                author: epub.author,
                format: "epub".to_string(),
                total_pages: None,
                file_size_bytes: bytes.len(),
                chapters,
                scanned_pages_count: 0,
                source_pdf_bytes: None,
            })
        }
        "pdf" => {
            let extracted = extract_pdf_pages_allow_scanned(bytes)?;
            let total_pages = extracted.pages.len();
            let scanned_pages_count = extracted.scanned_pages.len();
            let chapters = segment_pdf_pages_into_chapters(
                &extracted.pages,
                &extracted.outlines,
                &extracted.scanned_pages,
            );
            if chapters.is_empty() {
                return Err("PDF contains no readable pages".to_string());
            }
            let retain_pdf = chapters.iter().any(|c| c.needs_ocr);
            Ok(IndexedBookPayload {
                id,
                title: extracted
                    .title
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or(fallback_title),
                author: extracted.author,
                format: "pdf".to_string(),
                total_pages: Some(total_pages),
                file_size_bytes: bytes.len(),
                chapters,
                scanned_pages_count,
                source_pdf_bytes: if retain_pdf { Some(bytes.to_vec()) } else { None },
            })
        }
        _ => {
            let doc = parse_file(filename, bytes)?;
            if doc.text.trim().is_empty() {
                return Err("Document contains no readable text".to_string());
            }
            let chapters = segment_plain_text_into_chapters(&doc.text);
            if chapters.is_empty() {
                return Err("Document contains no readable text".to_string());
            }
            Ok(IndexedBookPayload {
                id,
                title: doc
                    .title
                    .filter(|t| !t.trim().is_empty() && t != filename)
                    .unwrap_or(fallback_title),
                author: None,
                format: doc.format,
                total_pages: None,
                file_size_bytes: bytes.len(),
                chapters,
                scanned_pages_count: 0,
                source_pdf_bytes: None,
            })
        }
    }
}

fn write_chapter_compressed(path: &PathBuf, text: &str) -> Result<(), String> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(text.as_bytes())
        .map_err(|e| format!("Failed compressing chapter: {e}"))?;
    let compressed = enc
        .finish()
        .map_err(|e| format!("Failed finishing chapter compression: {e}"))?;
    fs::write(path, compressed).map_err(|e| format!("Failed writing compressed chapter: {e}"))
}

fn read_chapter_compressed(zlib_path: &PathBuf, legacy_txt_path: &PathBuf) -> Result<String, String> {
    if zlib_path.exists() {
        let raw = fs::read(zlib_path)
            .map_err(|e| format!("Failed reading compressed chapter: {e}"))?;
        let mut dec = ZlibDecoder::new(raw.as_slice());
        let mut text = String::new();
        dec.read_to_string(&mut text)
            .map_err(|e| format!("Failed decompressing chapter: {e}"))?;
        return Ok(text);
    }
    fs::read_to_string(legacy_txt_path)
        .map_err(|_| "Cached chapter missing from disk".to_string())
}

/// Persistent deflate-compressed chapter-indexed book cache with an in-memory LRU cache.
#[derive(Debug)]
pub struct BookStore {
    books_dir: PathBuf,
    ram_cache: VecDeque<((String, usize), String)>,
}

impl BookStore {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            books_dir: data_dir.join("books"),
            ram_cache: VecDeque::with_capacity(CHAPTER_CACHE_CAPACITY),
        }
    }

    fn catalog_path(&self) -> PathBuf {
        self.books_dir.join("catalog.json")
    }

    fn book_dir(&self, book_id: &str) -> PathBuf {
        self.books_dir.join(book_id)
    }

    fn index_path(&self, book_id: &str) -> PathBuf {
        self.book_dir(book_id).join("index.json")
    }

    pub fn source_pdf_path(&self, book_id: &str) -> PathBuf {
        self.book_dir(book_id).join("source.pdf")
    }

    fn chapters_dir(&self, book_id: &str) -> PathBuf {
        self.book_dir(book_id).join("chapters")
    }

    fn chapter_zlib_path(&self, book_id: &str, chapter_idx: usize) -> PathBuf {
        self.chapters_dir(book_id)
            .join(format!("{chapter_idx:04}.zlib"))
    }

    fn chapter_legacy_txt_path(&self, book_id: &str, chapter_idx: usize) -> PathBuf {
        self.chapters_dir(book_id)
            .join(format!("{chapter_idx:04}.txt"))
    }

    fn ensure_root(&self) -> Result<(), String> {
        fs::create_dir_all(&self.books_dir)
            .map_err(|e| format!("Failed to create books directory: {e}"))
    }

    fn load_catalog_file(&self) -> CatalogFile {
        let path = self.catalog_path();
        if !path.exists() {
            return CatalogFile::default();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<CatalogFile>(&raw).ok())
            .unwrap_or_default()
    }

    fn write_catalog_atomic(&self, cat: &CatalogFile) -> Result<(), String> {
        self.ensure_root()?;
        let json = serde_json::to_string_pretty(cat)
            .map_err(|e| format!("Failed to serialize book catalog: {e}"))?;
        let tmp = self.books_dir.join("catalog.json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("Failed to write temp catalog: {e}"))?;
        fs::rename(&tmp, self.catalog_path())
            .map_err(|e| format!("Failed to commit book catalog: {e}"))
    }

    fn write_index_atomic(&self, index: &BookIndex) -> Result<(), String> {
        let dir = self.book_dir(&index.summary.id);
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create book directory: {e}"))?;
        let json = serde_json::to_string_pretty(index)
            .map_err(|e| format!("Failed to serialize book index: {e}"))?;
        let tmp = dir.join("index.json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("Failed to write temp book index: {e}"))?;
        fs::rename(&tmp, self.index_path(&index.summary.id))
            .map_err(|e| format!("Failed to commit book index: {e}"))
    }

    pub fn list_catalog(&self) -> LibraryCatalog {
        let mut books = self.load_catalog_file().books;
        books.sort_by(|a, b| {
            b.last_opened_at
                .cmp(&a.last_opened_at)
                .then_with(|| b.added_at.cmp(&a.added_at))
        });
        let total_books = books.len();
        let total_words_indexed = books.iter().map(|b| b.total_words).sum();
        LibraryCatalog {
            books,
            total_books,
            total_words_indexed,
            cached_chapters_in_ram: self.ram_cache.len(),
        }
    }

    pub fn get_book_index(&self, book_id: &str) -> Result<BookIndex, String> {
        let path = self.index_path(book_id);
        let raw = fs::read_to_string(&path)
            .map_err(|_| format!("Book index '{book_id}' not found in local cache"))?;
        serde_json::from_str::<BookIndex>(&raw)
            .map_err(|e| format!("Corrupted book index '{book_id}': {e}"))
    }

    /// Commits a pre-indexed book payload to the compressed disk cache (or refreshes existing
    /// metadata while preserving reading progress if the same file was already imported).
    pub fn store_indexed_book(
        &mut self,
        payload: IndexedBookPayload,
        default_wpm: u32,
    ) -> Result<BookIndex, String> {
        self.ensure_root()?;
        let book_id = payload.id.clone();

        // If already cached on disk, return existing index preserving user's reading progress
        if let Ok(mut existing) = self.get_book_index(&book_id) {
            existing.summary.last_opened_at = now_secs();
            self.write_index_atomic(&existing)?;
            self.upsert_catalog_summary(existing.summary.clone())?;
            return Ok(existing);
        }

        let ch_dir = self.chapters_dir(&book_id);
        fs::create_dir_all(&ch_dir)
            .map_err(|e| format!("Failed to create chapter cache directory: {e}"))?;

        if let Some(ref pdf_bytes) = payload.source_pdf_bytes {
            let _ = fs::write(self.source_pdf_path(&book_id), pdf_bytes);
        }

        let total_words: usize = payload.chapters.iter().map(|c| c.word_count).sum();
        let mut chapter_metas = Vec::with_capacity(payload.chapters.len());
        let mut running_words = 0usize;

        for (idx, ch) in payload.chapters.into_iter().enumerate() {
            let ch_path = self.chapter_zlib_path(&book_id, idx);
            write_chapter_compressed(&ch_path, &ch.text)?;

            // Warm first chapter in RAM for instant start
            if idx == 0 {
                self.insert_ram_cache(&book_id, idx, ch.text);
            }

            let percent = ((running_words * 100) / total_words.max(1)).min(100) as u8;
            chapter_metas.push(ChapterMeta {
                index: idx,
                title: ch.title,
                word_count: ch.word_count,
                start_word_global: running_words,
                percent,
                page_start: ch.page_start,
                page_end: ch.page_end,
                preview: ch.preview,
                needs_ocr: ch.needs_ocr,
            });
            running_words += ch.word_count;
        }

        let ts = now_secs();
        let summary = BookSummary {
            id: book_id,
            title: payload.title,
            author: payload.author,
            format: payload.format,
            total_words,
            total_chapters: chapter_metas.len(),
            total_pages: payload.total_pages,
            file_size_bytes: payload.file_size_bytes,
            current_chapter: 0,
            current_word_index: 0,
            global_word_offset: 0,
            percent: 0,
            wpm: clamp_wpm(if default_wpm == 0 { DEFAULT_WPM } else { default_wpm }),
            added_at: ts,
            last_opened_at: ts,
            scanned_pages_count: payload.scanned_pages_count,
        };

        let index = BookIndex {
            summary: summary.clone(),
            chapters: chapter_metas,
        };

        self.write_index_atomic(&index)?;
        self.upsert_catalog_summary(summary)?;
        Ok(index)
    }

    /// Replaces a cached chapter's text (e.g., after lazy OCR hydrates scanned pages),
    /// recalculates chapter/book word offsets, clears `needs_ocr`, and updates RAM + disk caches.
    pub fn overwrite_chapter_text(
        &mut self,
        book_id: &str,
        chapter_idx: usize,
        new_text: String,
    ) -> Result<BookIndex, String> {
        let mut index = self.get_book_index(book_id)?;
        if chapter_idx >= index.chapters.len() {
            return Err(format!("Chapter {chapter_idx} out of range"));
        }

        let ch_path = self.chapter_zlib_path(book_id, chapter_idx);
        write_chapter_compressed(&ch_path, &new_text)?;
        self.insert_ram_cache(book_id, chapter_idx, new_text.clone());

        let wc = new_text.split_whitespace().count();
        let ch = &mut index.chapters[chapter_idx];
        ch.word_count = wc;
        ch.preview = make_chapter_preview(&new_text);
        ch.needs_ocr = false;
        if ch.title.ends_with(" (Scanned)") {
            ch.title = ch.title.trim_end_matches(" (Scanned)").to_string();
        }

        // Recalculate running word totals & percentages across chapters
        let total_words: usize = index.chapters.iter().map(|c| c.word_count).sum();
        let mut running = 0usize;
        for c in &mut index.chapters {
            c.start_word_global = running;
            c.percent = ((running * 100) / total_words.max(1)).min(100) as u8;
            running += c.word_count;
        }
        index.summary.total_words = total_words;
        let remaining_ocr_chapters = index.chapters.iter().filter(|c| c.needs_ocr).count();
        if remaining_ocr_chapters == 0 {
            index.summary.scanned_pages_count = 0;
            // Remove raw source PDF once all scanned chapters have been OCR-cached
            let _ = fs::remove_file(self.source_pdf_path(book_id));
        }

        self.write_index_atomic(&index)?;
        self.upsert_catalog_summary(index.summary.clone())?;
        Ok(index)
    }

    /// Atomically hydrates multiple chapters at once (e.g., after PDF.js recovers all chapters
    /// of a digital PDF with complex CID fonts), updating `.zlib` caches and cleaning up `source.pdf`
    /// once no chapters require OCR.
    pub fn overwrite_chapters_batch(
        &mut self,
        book_id: &str,
        updates: Vec<ChapterHydrationInput>,
    ) -> Result<BookIndex, String> {
        let mut index = self.get_book_index(book_id)?;
        let mut changed = 0usize;

        for upd in updates {
            if upd.chapter_index >= index.chapters.len() {
                continue;
            }
            let trimmed = upd.text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ch_path = self.chapter_zlib_path(book_id, upd.chapter_index);
            write_chapter_compressed(&ch_path, trimmed)?;
            if upd.chapter_index == 0 {
                self.insert_ram_cache(book_id, upd.chapter_index, trimmed.to_string());
            } else {
                // Evict stale RAM entry if present so next open loads fresh text
                let key = (book_id.to_string(), upd.chapter_index);
                if let Some(pos) = self.ram_cache.iter().position(|(k, _)| *k == key) {
                    self.ram_cache.remove(pos);
                }
            }
            let wc = trimmed.split_whitespace().count();
            let ch = &mut index.chapters[upd.chapter_index];
            ch.word_count = wc;
            ch.preview = make_chapter_preview(trimmed);
            ch.needs_ocr = false;
            if ch.title.ends_with(" (Scanned)") {
                ch.title = ch.title.trim_end_matches(" (Scanned)").to_string();
            }
            changed += 1;
        }

        if changed == 0 {
            return Ok(index);
        }

        let total_words: usize = index.chapters.iter().map(|c| c.word_count).sum();
        let mut running = 0usize;
        for c in &mut index.chapters {
            c.start_word_global = running;
            c.percent = ((running * 100) / total_words.max(1)).min(100) as u8;
            running += c.word_count;
        }
        index.summary.total_words = total_words;
        let remaining_ocr_chapters = index.chapters.iter().filter(|c| c.needs_ocr).count();
        if remaining_ocr_chapters == 0 {
            index.summary.scanned_pages_count = 0;
            let _ = fs::remove_file(self.source_pdf_path(book_id));
        }

        self.write_index_atomic(&index)?;
        self.upsert_catalog_summary(index.summary.clone())?;
        Ok(index)
    }

    /// Reads a base64-encoded chunk of the retained `source.pdf` for in-app PDF.js / Tesseract.js
    /// rendering without blowing WebView IPC memory limits.
    pub fn read_source_pdf_chunk(
        &self,
        book_id: &str,
        offset: u64,
        max_bytes: usize,
    ) -> Result<BookSourceChunk, String> {
        use std::io::{Read, Seek, SeekFrom};
        let path = self.source_pdf_path(book_id);
        if !path.exists() {
            return Err("Original source PDF is no longer cached for this book.".to_string());
        }
        let mut file =
            fs::File::open(&path).map_err(|e| format!("Failed opening source PDF: {e}"))?;
        let total_bytes = file
            .metadata()
            .map_err(|e| format!("Failed reading source PDF metadata: {e}"))?
            .len();
        if offset >= total_bytes {
            return Ok(BookSourceChunk {
                bytes_b64: String::new(),
                total_bytes,
                next_offset: total_bytes,
                eof: true,
            });
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("Failed seeking source PDF: {e}"))?;
        let cap = max_bytes.clamp(64 * 1024, 3 * 1024 * 1024);
        let remaining = (total_bytes - offset) as usize;
        let to_read = remaining.min(cap);
        let mut buf = vec![0u8; to_read];
        file.read_exact(&mut buf)
            .map_err(|e| format!("Failed reading source PDF chunk: {e}"))?;
        let next_offset = offset + to_read as u64;
        let eof = next_offset >= total_bytes;
        Ok(BookSourceChunk {
            bytes_b64: crate::ingest::encode_base64(&buf),
            total_bytes,
            next_offset,
            eof,
        })
    }

    fn upsert_catalog_summary(&self, summary: BookSummary) -> Result<(), String> {
        let mut cat = self.load_catalog_file();
        cat.books.retain(|b| b.id != summary.id);
        cat.books.insert(0, summary);
        self.write_catalog_atomic(&cat)
    }

    fn insert_ram_cache(&mut self, book_id: &str, chapter_idx: usize, text: String) {
        let key = (book_id.to_string(), chapter_idx);
        if let Some(pos) = self.ram_cache.iter().position(|(k, _)| *k == key) {
            self.ram_cache.remove(pos);
        }
        if self.ram_cache.len() >= CHAPTER_CACHE_CAPACITY {
            self.ram_cache.pop_back();
        }
        self.ram_cache.push_front((key, text));
    }

    /// Loads a single chapter from RAM LRU cache or compressed disk cache, and prefetches
    /// `chapter_idx + 1` into RAM so chapter transitions feel instantaneous.
    pub fn load_chapter_text(
        &mut self,
        book_id: &str,
        chapter_idx: usize,
        total_chapters: usize,
    ) -> Result<String, String> {
        let key = (book_id.to_string(), chapter_idx);
        let text = if let Some(pos) = self.ram_cache.iter().position(|(k, _)| *k == key) {
            let entry = self.ram_cache.remove(pos).unwrap();
            let text = entry.1.clone();
            self.ram_cache.push_front(entry);
            text
        } else {
            let loaded = read_chapter_compressed(
                &self.chapter_zlib_path(book_id, chapter_idx),
                &self.chapter_legacy_txt_path(book_id, chapter_idx),
            )?;
            self.insert_ram_cache(book_id, chapter_idx, loaded.clone());
            loaded
        };

        // Speculatively warm the next chapter in RAM if small enough
        let next_idx = chapter_idx + 1;
        if next_idx < total_chapters {
            let next_key = (book_id.to_string(), next_idx);
            let already_warm = self.ram_cache.iter().any(|(k, _)| *k == next_key);
            if !already_warm {
                let next_zlib = self.chapter_zlib_path(book_id, next_idx);
                let next_txt = self.chapter_legacy_txt_path(book_id, next_idx);
                if let Ok(next_text) = read_chapter_compressed(&next_zlib, &next_txt) {
                    if next_text.len() <= 262_144 {
                        self.insert_ram_cache(book_id, next_idx, next_text);
                    }
                }
            }
        }

        Ok(text)
    }

    /// Fast full-book search across all cached chapters (case-insensitive substring match).
    pub fn search_book(
        &self,
        book_id: &str,
        query: &str,
        max_hits: usize,
    ) -> Result<Vec<BookSearchHit>, String> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let index = self.get_book_index(book_id)?;
        let limit = max_hits.clamp(1, 100);
        let mut hits = Vec::new();

        for ch in &index.chapters {
            if hits.len() >= limit {
                break;
            }
            let text = match read_chapter_compressed(
                &self.chapter_zlib_path(book_id, ch.index),
                &self.chapter_legacy_txt_path(book_id, ch.index),
            ) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let words: Vec<&str> = text.split_whitespace().collect();
            let mut i = 0usize;
            while i < words.len() && hits.len() < limit {
                // Check single word match or multi-word phrase match starting at i
                let window_end = (i + 8).min(words.len());
                let window_lc = words[i..window_end].join(" ").to_ascii_lowercase();
                if window_lc.starts_with(&needle) || words[i].to_ascii_lowercase().contains(&needle) {
                    let snip_start = i.saturating_sub(5);
                    let snip_end = (i + 12).min(words.len());
                    let snippet = words[snip_start..snip_end].join(" ");
                    hits.push(BookSearchHit {
                        chapter_index: ch.index,
                        chapter_title: ch.title.clone(),
                        word_index: i,
                        snippet,
                    });
                    i += 8; // skip nearby duplicate match inside same snippet
                    continue;
                }
                i += 1;
            }
        }
        Ok(hits)
    }

    pub fn update_progress(
        &self,
        book_id: &str,
        chapter_idx: usize,
        word_idx: usize,
        wpm: u32,
    ) -> Result<BookSummary, String> {
        let mut index = self.get_book_index(book_id)?;
        let safe_ch = chapter_idx.min(index.chapters.len().saturating_sub(1));
        let ch_meta = index
            .chapters
            .get(safe_ch)
            .ok_or_else(|| "Book has no chapters".to_string())?;
        let clamped_words = word_idx.min(ch_meta.word_count);
        let global_offset = (ch_meta.start_word_global + clamped_words).min(index.summary.total_words);
        let percent = ((global_offset * 100) / index.summary.total_words.max(1)).min(100) as u8;

        index.summary.current_chapter = safe_ch;
        index.summary.current_word_index = word_idx;
        index.summary.global_word_offset = global_offset;
        index.summary.percent = percent;
        index.summary.wpm = clamp_wpm(wpm);
        index.summary.last_opened_at = now_secs();

        self.write_index_atomic(&index)?;
        self.upsert_catalog_summary(index.summary.clone())?;
        Ok(index.summary)
    }

    pub fn delete_book(&mut self, book_id: &str) -> Result<LibraryCatalog, String> {
        self.ram_cache.retain(|((id, _), _)| id != book_id);
        let dir = self.book_dir(book_id);
        if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
        let mut cat = self.load_catalog_file();
        cat.books.retain(|b| b.id != book_id);
        self.write_catalog_atomic(&cat)?;
        Ok(self.list_catalog())
    }
}

/// Manages chunked file uploads staged directly on disk so huge 100MB+ PDFs never exhaust WebView RAM.
#[derive(Debug)]
pub struct UploadStaging {
    staging_dir: PathBuf,
    counter: u64,
    active: HashMap<String, (String, PathBuf, usize)>,
}

impl UploadStaging {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            staging_dir: data_dir.join("tmp_uploads"),
            counter: 0,
            active: HashMap::new(),
        }
    }

    pub fn begin(&mut self, filename: &str) -> Result<String, String> {
        fs::create_dir_all(&self.staging_dir)
            .map_err(|e| format!("Failed to create upload staging dir: {e}"))?;
        self.counter += 1;
        let id = format!("up_{}_{}", now_secs(), self.counter);
        let path = self.staging_dir.join(format!("{id}.bin"));
        fs::write(&path, &[]).map_err(|e| format!("Failed to create staging file: {e}"))?;
        self.active.insert(id.clone(), (filename.to_string(), path, 0));
        Ok(id)
    }

    pub fn append(&mut self, upload_id: &str, bytes: &[u8]) -> Result<usize, String> {
        let Some((_, path, total)) = self.active.get_mut(upload_id) else {
            return Err(format!("Unknown upload session '{upload_id}'"));
        };
        let mut file = OpenOptions::new()
            .append(true)
            .open(&*path)
            .map_err(|e| format!("Failed to open staging file: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("Failed writing upload chunk: {e}"))?;
        *total += bytes.len();
        Ok(*total)
    }

    pub fn take_staged(&mut self, upload_id: &str) -> Result<(String, PathBuf), String> {
        let Some((filename, path, _)) = self.active.remove(upload_id) else {
            return Err(format!("Unknown upload session '{upload_id}'"));
        };
        Ok((filename, path))
    }

    pub fn cancel(&mut self, upload_id: &str) {
        if let Some((_, path, _)) = self.active.remove(upload_id) {
            let _ = fs::remove_file(path);
        }
    }
}
