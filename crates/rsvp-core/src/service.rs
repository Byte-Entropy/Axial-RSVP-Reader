use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::ingest::{parse_file, ParsedDocument};
use crate::pacer::PacingConfig;
use crate::remote::{fetch_source, RemoteResult};
use crate::scientific::ScientificConfig;
use crate::session::{ReaderSession, SentenceGroup, SessionSnapshot, WordFrame};
use crate::storage::{AppConfig, BookmarkEntry, HistoryEntry, Storage, UserPreferences};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadedHistoryText {
    pub entry: HistoryEntry,
    pub text: String,
}

/// Unified application service shared by `src-tauri` commands and `rsvp_ipc_bridge`.
pub struct AppService {
    storage: Storage,
    session: ReaderSession,
}

impl AppService {
    pub fn new(data_dir: PathBuf) -> Self {
        let storage = Storage::new(data_dir);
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
        Self { storage, session }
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

    pub fn start_session(
        &mut self,
        text: &str,
        wpm: u32,
        start_index: Option<usize>,
    ) -> Result<SessionSnapshot, String> {
        let resume_idx = start_index.unwrap_or_else(|| self.storage.find_resume_index(text));
        let snap = self.session.start(text, wpm, resume_idx)?;
        let _ = self
            .storage
            .save_to_history(self.session.raw_text(), self.session.target_wpm(), self.session.index());
        Ok(snap)
    }

    pub fn tick_countdown(&mut self) -> SessionSnapshot {
        self.session.tick_countdown()
    }

    pub fn next_word(&mut self) -> Option<WordFrame> {
        let frame = self.session.next_word();
        if frame.is_none() && !self.session.raw_text().is_empty() {
            let _ = self.storage.save_to_history(
                self.session.raw_text(),
                self.session.target_wpm(),
                self.session.index(),
            );
        }
        frame
    }

    pub fn pause_session(&mut self) -> SessionSnapshot {
        let snap = self.session.pause();
        if !self.session.raw_text().is_empty() {
            let _ = self.storage.save_to_history(
                self.session.raw_text(),
                self.session.target_wpm(),
                self.session.index(),
            );
        }
        snap
    }

    pub fn resume_session(&mut self) -> SessionSnapshot {
        self.session.resume()
    }

    pub fn stop_session(&mut self) -> SessionSnapshot {
        if !self.session.raw_text().is_empty() {
            let _ = self.storage.save_to_history(
                self.session.raw_text(),
                self.session.target_wpm(),
                self.session.index(),
            );
        }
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
        self.session.jump_to_index(index)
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

    pub fn fetch_source(&self, input: &str) -> Result<RemoteResult, String> {
        fetch_source(input)
    }

    pub fn bookmark_current(&self) -> Result<Vec<BookmarkEntry>, String> {
        let raw = self.session.raw_text();
        if raw.trim().is_empty() {
            return Err("No active document to bookmark".to_string());
        }
        let doc_id = Storage::hash_text(raw);
        let snap = self.session.snapshot();
        let sentence = snap
            .current_sentence
            .or(snap.current_word)
            .unwrap_or_default();
        self.storage
            .add_bookmark(&doc_id, snap.index, &sentence, snap.section_path)
    }

    pub fn get_bookmarks(&self) -> Vec<BookmarkEntry> {
        let raw = self.session.raw_text();
        if raw.trim().is_empty() {
            return Vec::new();
        }
        let doc_id = Storage::hash_text(raw);
        self.storage.get_bookmarks(&doc_id)
    }

    pub fn delete_bookmark(&self, id: &str) -> Result<Vec<BookmarkEntry>, String> {
        let doc_id = Storage::hash_text(self.session.raw_text());
        self.storage.delete_bookmark(&doc_id, id)
    }
}
