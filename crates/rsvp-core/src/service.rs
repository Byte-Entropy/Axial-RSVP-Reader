use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::books::{
    index_book_from_file, ActiveBookContext, BookIndex, BookSearchHit, BookSourceChunk, BookStore,
    ChapterHydrationInput, IndexedBookPayload, LibraryCatalog, UploadStaging,
};
use crate::ingest::{decode_base64, parse_file, ParsedDocument};
use crate::pacer::PacingConfig;
use crate::remote::{fetch_source, RemoteResult};
use crate::scientific::ScientificConfig;
use crate::session::{ReaderSession, SentenceGroup, SessionSnapshot, WordFrame};
use crate::storage::{
    AppConfig, AxialBackup, BackupImportSummary, BookProgressSnapshot, BookmarkEntry, HistoryEntry,
    Storage, UserPreferences,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadedHistoryText {
    pub entry: HistoryEntry,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookSessionStart {
    pub snapshot: SessionSnapshot,
    pub book: ActiveBookContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookBookmarkEntry {
    pub id: String,
    pub book_id: String,
    pub chapter_index: usize,
    pub chapter_title: String,
    pub word_index: usize,
    pub sentence: String,
    pub section_path: Option<String>,
    pub timestamp: u64,
}

#[derive(Debug, Clone)]
struct ActiveBookState {
    book_id: String,
    chapter_index: usize,
}

/// Unified application service shared by `src-tauri` commands and `rsvp_ipc_bridge`.
pub struct AppService {
    storage: Storage,
    books: BookStore,
    uploads: UploadStaging,
    session: ReaderSession,
    active_book: Option<ActiveBookState>,
}

impl AppService {
    pub fn new(data_dir: PathBuf) -> Self {
        let storage = Storage::new(data_dir.clone());
        let books = BookStore::new(data_dir.clone());
        let uploads = UploadStaging::new(data_dir);
        let mut session = ReaderSession::new();
        let cfg = storage.load_config();
        session.configure(
            PacingConfig {
                soft_start_enabled: cfg.preferences.soft_start_enabled,
                soft_start_words: cfg.preferences.soft_start_words,
                soft_start_ratio: 0.40,
                punctuation_pacing_enabled: cfg.preferences.punctuation_pacing_enabled,
            },
            cfg.preferences.orp_enabled,
        );
        session.configure_scientific(ScientificConfig {
            filter_academic_noise: cfg.preferences.filter_academic_noise,
            phrase_chunking_enabled: cfg.preferences.phrase_chunking_enabled,
            split_long_words_enabled: cfg.preferences.split_long_words_enabled,
            long_word_split_threshold: 14,
        });
        session.set_countdown_seconds(cfg.preferences.countdown_seconds);
        session.set_resume_countdown(cfg.preferences.resume_countdown_enabled);
        session.set_show_media_cards(cfg.preferences.show_media_cards);
        session.set_adaptive_cruise(cfg.preferences.adaptive_cruise_enabled);
        Self {
            storage,
            books,
            uploads,
            session,
            active_book: None,
        }
    }

    fn persist_active_progress(&self) {
        if let Some(ref ab) = self.active_book {
            let _ = self.books.update_progress(
                &ab.book_id,
                ab.chapter_index,
                self.session.index(),
                self.session.target_wpm(),
            );
        } else if !self.session.raw_text().is_empty() {
            let _ = self.storage.save_to_history(
                self.session.raw_text(),
                self.session.target_wpm(),
                self.session.index(),
            );
        }
    }

    fn active_doc_id(&self) -> Option<String> {
        if let Some(ref ab) = self.active_book {
            return Some(format!("book:{}:ch:{}", ab.book_id, ab.chapter_index));
        }
        let raw = self.session.raw_text();
        if raw.trim().is_empty() {
            None
        } else {
            Some(Storage::hash_text(raw))
        }
    }

    pub fn load_config(&self) -> AppConfig {
        self.storage.load_config()
    }

    pub fn save_preferences(&mut self, prefs: UserPreferences) -> Result<AppConfig, String> {
        let cfg = self.storage.save_preferences(prefs)?;
        self.session.configure(
            PacingConfig {
                soft_start_enabled: cfg.preferences.soft_start_enabled,
                soft_start_words: cfg.preferences.soft_start_words,
                soft_start_ratio: 0.40,
                punctuation_pacing_enabled: cfg.preferences.punctuation_pacing_enabled,
            },
            cfg.preferences.orp_enabled,
        );
        self.session.configure_scientific(ScientificConfig {
            filter_academic_noise: cfg.preferences.filter_academic_noise,
            phrase_chunking_enabled: cfg.preferences.phrase_chunking_enabled,
            split_long_words_enabled: cfg.preferences.split_long_words_enabled,
            long_word_split_threshold: 14,
        });
        self.session.set_countdown_seconds(cfg.preferences.countdown_seconds);
        self.session
            .set_resume_countdown(cfg.preferences.resume_countdown_enabled);
        self.session
            .set_show_media_cards(cfg.preferences.show_media_cards);
        self.session
            .set_adaptive_cruise(cfg.preferences.adaptive_cruise_enabled);
        Ok(cfg)
    }

    pub fn load_history_text(&self, id: &str) -> Result<LoadedHistoryText, String> {
        let (entry, text) = self.storage.load_history_text(id)?;
        Ok(LoadedHistoryText { entry, text })
    }

    pub fn delete_history_item(&self, id: &str) -> Result<AppConfig, String> {
        self.storage.delete_history_item(id)
    }

    pub fn clear_history(&self) -> Result<AppConfig, String> {
        self.storage.clear_history()
    }

    pub fn toggle_pin_history_item(&self, id: &str) -> Result<AppConfig, String> {
        self.storage.toggle_pin_history_item(id)
    }

    pub fn export_backup_json(&self) -> Result<String, String> {
        let books_progress: Vec<BookProgressSnapshot> = self
            .books
            .list_catalog()
            .books
            .into_iter()
            .map(|b| BookProgressSnapshot {
                id: b.id,
                title: b.title,
                current_chapter: b.current_chapter,
                current_word_index: b.current_word_index,
                wpm: b.wpm,
            })
            .collect();
        let backup = self.storage.build_backup(books_progress);
        serde_json::to_string_pretty(&backup)
            .map_err(|e| format!("Failed to serialize backup JSON: {e}"))
    }

    pub fn import_backup_json(&mut self, json_str: &str) -> Result<BackupImportSummary, String> {
        let backup: AxialBackup = serde_json::from_str(json_str)
            .map_err(|e| format!("Invalid Axial backup file: {e}"))?;
        let (history_imported, bookmarks_imported) = self.storage.apply_backup(&backup)?;
        // Refresh session preferences to reflect imported settings
        let cfg = self.storage.load_config();
        let _ = self.save_preferences(cfg.preferences);

        let mut books_synced = 0usize;
        for bp in &backup.books_progress {
            if self
                .books
                .update_progress(&bp.id, bp.current_chapter, bp.current_word_index, bp.wpm)
                .is_ok()
            {
                books_synced += 1;
            }
        }

        Ok(BackupImportSummary {
            history_imported,
            bookmarks_imported,
            books_synced,
        })
    }

    pub fn list_books(&self) -> LibraryCatalog {
        self.books.list_catalog()
    }

    pub fn get_book_index(&self, book_id: &str) -> Result<BookIndex, String> {
        self.books.get_book_index(book_id)
    }

    pub fn commit_indexed_book(&mut self, payload: IndexedBookPayload) -> Result<BookIndex, String> {
        let default_wpm = self.storage.load_config().preferences.wpm;
        self.books.store_indexed_book(payload, default_wpm)
    }

    pub fn import_book(&mut self, filename: &str, bytes: &[u8]) -> Result<BookIndex, String> {
        let payload = index_book_from_file(filename, bytes)?;
        self.commit_indexed_book(payload)
    }

    pub fn import_book_b64(
        &mut self,
        filename: &str,
        bytes_b64: &str,
    ) -> Result<BookIndex, String> {
        let bytes = decode_base64(bytes_b64)?;
        self.import_book(filename, &bytes)
    }

    pub fn delete_book(&mut self, book_id: &str) -> Result<LibraryCatalog, String> {
        if self
            .active_book
            .as_ref()
            .is_some_and(|ab| ab.book_id == book_id)
        {
            self.active_book = None;
        }
        self.books.delete_book(book_id)
    }

    pub fn search_book(
        &self,
        book_id: &str,
        query: &str,
        max_hits: usize,
    ) -> Result<Vec<BookSearchHit>, String> {
        self.books.search_book(book_id, query, max_hits)
    }

    pub fn begin_file_upload(&mut self, filename: &str) -> Result<String, String> {
        self.uploads.begin(filename)
    }

    pub fn append_file_chunk(
        &mut self,
        upload_id: &str,
        chunk_b64: &str,
    ) -> Result<usize, String> {
        let bytes = decode_base64(chunk_b64)?;
        self.uploads.append(upload_id, &bytes)
    }

    pub fn take_staged_upload(&mut self, upload_id: &str) -> Result<(String, PathBuf), String> {
        self.uploads.take_staged(upload_id)
    }

    pub fn cancel_file_upload(&mut self, upload_id: &str) {
        self.uploads.cancel(upload_id);
    }

    pub fn finish_file_upload(&mut self, upload_id: &str) -> Result<ParsedDocument, String> {
        let (filename, path) = self.uploads.take_staged(upload_id)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("Failed reading staged upload: {e}"))?;
        let _ = std::fs::remove_file(&path);
        parse_file(&filename, &bytes)
    }

    pub fn finish_book_upload(&mut self, upload_id: &str) -> Result<BookIndex, String> {
        let (filename, path) = self.uploads.take_staged(upload_id)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("Failed reading staged book upload: {e}"))?;
        let _ = std::fs::remove_file(&path);
        self.import_book(&filename, &bytes)
    }

    pub fn get_ocr_status(&self) -> crate::ocr::OcrCapability {
        crate::ocr::detect_ocr_capability()
    }

    pub fn prepare_chapter_ocr(
        &self,
        book_id: &str,
        chapter_index: usize,
    ) -> Result<(PathBuf, usize, usize), String> {
        let index = self.books.get_book_index(book_id)?;
        let ch = index
            .chapters
            .get(chapter_index)
            .ok_or_else(|| format!("Chapter {chapter_index} out of range"))?;
        let start_p = ch.page_start.unwrap_or(1);
        let end_p = ch.page_end.unwrap_or(start_p);
        let pdf_path = self.books.source_pdf_path(book_id);
        Ok((pdf_path, start_p, end_p))
    }

    pub fn hydrate_chapter_ocr(
        &mut self,
        book_id: &str,
        chapter_index: usize,
        ocr_text: String,
    ) -> Result<BookIndex, String> {
        let trimmed = ocr_text.trim();
        if trimmed.is_empty() {
            return Err("OCR text cannot be empty".to_string());
        }
        self.books
            .overwrite_chapter_text(book_id, chapter_index, trimmed.to_string())
    }

    pub fn ocr_book_chapter(
        &mut self,
        book_id: &str,
        chapter_index: usize,
    ) -> Result<BookIndex, String> {
        let (pdf_path, start_p, end_p) = self.prepare_chapter_ocr(book_id, chapter_index)?;
        let extracted = crate::ocr::ocr_pdf_page_range(&pdf_path, start_p, end_p)?;
        self.hydrate_chapter_ocr(book_id, chapter_index, extracted)
    }

    pub fn hydrate_book_chapters(
        &mut self,
        book_id: &str,
        updates: Vec<ChapterHydrationInput>,
    ) -> Result<BookIndex, String> {
        self.books.overwrite_chapters_batch(book_id, updates)
    }

    pub fn read_book_source_chunk(
        &self,
        book_id: &str,
        offset: u64,
        max_bytes: usize,
    ) -> Result<BookSourceChunk, String> {
        self.books.read_source_pdf_chunk(book_id, offset, max_bytes)
    }

    pub fn open_book_chapter(
        &mut self,
        book_id: &str,
        chapter_index: Option<usize>,
        start_word_index: Option<usize>,
        wpm_override: Option<u32>,
    ) -> Result<BookSessionStart, String> {
        let index = self.books.get_book_index(book_id)?;
        if index.chapters.is_empty() {
            return Err("Book contains no indexed chapters".to_string());
        }
        let target_chapter = chapter_index
            .unwrap_or(index.summary.current_chapter)
            .min(index.chapters.len() - 1);
        let resume_word = match start_word_index {
            Some(idx) => idx,
            None if target_chapter == index.summary.current_chapter => {
                index.summary.current_word_index
            }
            None => 0,
        };
        let target_wpm = wpm_override.unwrap_or(index.summary.wpm);

        let chapter_text =
            self.books
                .load_chapter_text(book_id, target_chapter, index.chapters.len())?;

        let snap = self.session.start(&chapter_text, target_wpm, resume_word)?;
        self.active_book = Some(ActiveBookState {
            book_id: book_id.to_string(),
            chapter_index: target_chapter,
        });

        let _ = self.books.update_progress(
            book_id,
            target_chapter,
            self.session.index(),
            self.session.target_wpm(),
        );

        let ch_meta = &index.chapters[target_chapter];
        let ctx = ActiveBookContext {
            book_id: index.summary.id,
            book_title: index.summary.title,
            chapter_index: target_chapter,
            chapter_title: ch_meta.title.clone(),
            total_chapters: index.chapters.len(),
            chapter_word_count: ch_meta.word_count,
            chapter_start_word_global: ch_meta.start_word_global,
            book_total_words: index.summary.total_words,
            has_prev_chapter: target_chapter > 0,
            has_next_chapter: target_chapter + 1 < index.chapters.len(),
            chapters: index.chapters,
        };

        Ok(BookSessionStart {
            snapshot: snap,
            book: ctx,
        })
    }

    pub fn start_session(
        &mut self,
        text: &str,
        wpm: u32,
        start_index: Option<usize>,
    ) -> Result<SessionSnapshot, String> {
        self.active_book = None;
        let resume_idx = start_index.unwrap_or_else(|| self.storage.find_resume_index(text));
        let snap = self.session.start(text, wpm, resume_idx)?;
        self.persist_active_progress();
        Ok(snap)
    }

    pub fn tick_countdown(&mut self) -> SessionSnapshot {
        self.session.tick_countdown()
    }

    pub fn next_word(&mut self) -> Option<WordFrame> {
        let frame = self.session.next_word();
        if frame.is_none() {
            self.persist_active_progress();
        }
        frame
    }

    pub fn next_words(&mut self, count: usize) -> Vec<WordFrame> {
        let frames = self.session.next_words(count);
        if frames.is_empty() {
            self.persist_active_progress();
        }
        frames
    }

    pub fn sync_prefetch_cursor(
        &mut self,
        displayed_index: usize,
        unconsumed: usize,
        unconsumed_ms: u64,
    ) {
        self.session
            .rewind_unconsumed(displayed_index, unconsumed, unconsumed_ms);
    }

    pub fn pause_session(&mut self) -> SessionSnapshot {
        let snap = self.session.pause();
        self.persist_active_progress();
        snap
    }

    pub fn resume_session(&mut self) -> SessionSnapshot {
        self.session.resume()
    }

    pub fn stop_session(&mut self) -> SessionSnapshot {
        self.persist_active_progress();
        self.active_book = None;
        self.session.stop()
    }

    pub fn set_wpm(&mut self, wpm: u32) -> SessionSnapshot {
        self.session.set_wpm(wpm)
    }

    pub fn step_word(&mut self, delta: isize) -> SessionSnapshot {
        self.session.step_word(delta)
    }

    pub fn step_seconds(&mut self, delta_secs: isize) -> SessionSnapshot {
        self.session.step_seconds(delta_secs)
    }

    pub fn step_sentence(&mut self, delta: isize) -> SessionSnapshot {
        self.session.step_sentence(delta)
    }

    pub fn step_paragraph(&mut self, delta: isize) -> SessionSnapshot {
        self.session.step_paragraph(delta)
    }

    pub fn jump_to_index(&mut self, index: usize) -> SessionSnapshot {
        let snap = self.session.jump_to_index(index);
        if self.active_book.is_some() {
            self.persist_active_progress();
        }
        snap
    }

    pub fn get_snapshot(&self) -> SessionSnapshot {
        self.session.snapshot()
    }

    pub fn get_sentence_range(&self, start_s: usize, end_s: usize) -> Vec<SentenceGroup> {
        self.session.get_sentence_range(start_s, end_s)
    }

    pub fn ingest_file(&self, filename: &str, bytes: &[u8]) -> Result<ParsedDocument, String> {
        parse_file(filename, bytes)
    }

    pub fn ingest_file_b64(
        &self,
        filename: &str,
        bytes_b64: &str,
    ) -> Result<ParsedDocument, String> {
        let bytes = decode_base64(bytes_b64)?;
        parse_file(filename, &bytes)
    }

    pub fn fetch_source(&self, input: &str) -> Result<RemoteResult, String> {
        fetch_source(input)
    }

    pub fn bookmark_current(&self) -> Result<Vec<BookmarkEntry>, String> {
        let Some(doc_id) = self.active_doc_id() else {
            return Err("No active document to bookmark".to_string());
        };
        let snap = self.session.snapshot();
        let sentence = snap
            .current_sentence
            .or(snap.current_word)
            .unwrap_or_default();
        self.storage
            .add_bookmark(&doc_id, snap.index, &sentence, snap.section_path)
    }

    pub fn get_bookmarks(&self) -> Vec<BookmarkEntry> {
        let Some(doc_id) = self.active_doc_id() else {
            return Vec::new();
        };
        self.storage.get_bookmarks(&doc_id)
    }

    pub fn delete_bookmark(&self, id: &str) -> Result<Vec<BookmarkEntry>, String> {
        let Some(doc_id) = self.active_doc_id() else {
            return Ok(Vec::new());
        };
        self.storage.delete_bookmark(&doc_id, id)
    }

    pub fn get_book_bookmarks(&self, book_id: &str) -> Result<Vec<BookBookmarkEntry>, String> {
        let index = self.books.get_book_index(book_id)?;
        let prefix = format!("book:{book_id}:ch:");
        let raw = self.storage.get_bookmarks_by_prefix(&prefix);
        let mut entries: Vec<BookBookmarkEntry> = raw
            .into_iter()
            .filter_map(|bm| {
                let ch_idx = bm
                    .doc_id
                    .strip_prefix(&prefix)?
                    .parse::<usize>()
                    .ok()?;
                let chapter_title = index
                    .chapters
                    .get(ch_idx)
                    .map(|c| c.title.clone())
                    .unwrap_or_else(|| format!("Chapter {}", ch_idx + 1));
                Some(BookBookmarkEntry {
                    id: bm.id,
                    book_id: book_id.to_string(),
                    chapter_index: ch_idx,
                    chapter_title,
                    word_index: bm.index,
                    sentence: bm.sentence,
                    section_path: bm.section_path,
                    timestamp: bm.timestamp,
                })
            })
            .collect();
        entries.sort_by(|a, b| {
            a.chapter_index
                .cmp(&b.chapter_index)
                .then_with(|| a.word_index.cmp(&b.word_index))
                .then_with(|| a.timestamp.cmp(&b.timestamp))
        });
        Ok(entries)
    }

    pub fn delete_book_bookmark(
        &self,
        book_id: &str,
        id: &str,
    ) -> Result<Vec<BookBookmarkEntry>, String> {
        self.storage.delete_bookmark_any(id)?;
        self.get_book_bookmarks(book_id)
    }
}
