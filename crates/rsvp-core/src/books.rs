use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ingest::{extract_pdf_pages, parse_epub_chapters, parse_file};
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
}

#[derive(Debug, Clone)]
pub struct IndexedChapterData {
    pub title: String,
    pub text: String,
    pub word_count: usize,
    pub page_start: Option<usize>,
    pub page_end: Option<usize>,
    pub preview: String,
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
                let sub_e = (s + ((idx + 1) * span) / total_parts).saturating_sub(1).max(sub_s).min(e);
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

fn segment_pdf_pages_into_chapters(pages: &[String]) -> Vec<IndexedChapterData> {
    let cleaned_pages = denoise_pdf_book_pages(pages);

    // First try grouping by detected chapter headings across pages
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
            return chapters;
        }
    }

    // Fallback: group pages into crisp navigable page sections (e.g. Pages 1–18, 19–36)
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

    sections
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
                title: epub.title.filter(|t| !t.trim().is_empty()).unwrap_or(fallback_title),
                author: epub.author,
                format: "epub".to_string(),
                total_pages: None,
                file_size_bytes: bytes.len(),
                chapters,
            })
        }
        "pdf" => {
            let extracted = extract_pdf_pages(bytes)?;
            let total_pages = extracted.pages.len();
            let chapters = segment_pdf_pages_into_chapters(&extracted.pages);
            if chapters.is_empty() {
                return Err("PDF contains no extractable text (it may be scanned images)".to_string());
            }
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
            })
        }
    }
}

/// Persistent chapter-indexed book cache with an in-memory LRU cache for instant chapter turns.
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

    fn chapters_dir(&self, book_id: &str) -> PathBuf {
        self.book_dir(book_id).join("chapters")
    }

    fn chapter_path(&self, book_id: &str, chapter_idx: usize) -> PathBuf {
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
        books.sort_by(|a, b| b.last_opened_at.cmp(&a.last_opened_at).then_with(|| b.added_at.cmp(&a.added_at)));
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

    /// Commits a pre-indexed book payload to the disk cache (or refreshes existing metadata
    /// while preserving reading progress if the same file was already imported).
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

        let total_words: usize = payload.chapters.iter().map(|c| c.word_count).sum();
        let mut chapter_metas = Vec::with_capacity(payload.chapters.len());
        let mut running_words = 0usize;

        for (idx, ch) in payload.chapters.into_iter().enumerate() {
            let ch_path = self.chapter_path(&book_id, idx);
            fs::write(&ch_path, &ch.text)
                .map_err(|e| format!("Failed to cache chapter {idx}: {e}"))?;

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
        };

        let index = BookIndex {
            summary: summary.clone(),
            chapters: chapter_metas,
        };

        self.write_index_atomic(&index)?;
        self.upsert_catalog_summary(summary)?;
        Ok(index)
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

    /// Loads a single chapter from RAM LRU cache or disk, and prefetches `chapter_idx + 1`
    /// into RAM so chapter transitions feel instantaneous.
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
            let path = self.chapter_path(book_id, chapter_idx);
            let loaded = fs::read_to_string(&path)
                .map_err(|_| format!("Cached chapter {chapter_idx} missing for book '{book_id}'"))?;
            self.insert_ram_cache(book_id, chapter_idx, loaded.clone());
            loaded
        };

        // Speculatively warm the next chapter in RAM if small enough (<= 256 KB)
        let next_idx = chapter_idx + 1;
        if next_idx < total_chapters {
            let next_key = (book_id.to_string(), next_idx);
            let already_warm = self.ram_cache.iter().any(|(k, _)| *k == next_key);
            if !already_warm {
                let next_path = self.chapter_path(book_id, next_idx);
                if let Ok(meta) = fs::metadata(&next_path) {
                    if meta.len() <= 262_144 {
                        if let Ok(next_text) = fs::read_to_string(&next_path) {
                            self.insert_ram_cache(book_id, next_idx, next_text);
                        }
                    }
                }
            }
        }

        Ok(text)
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
