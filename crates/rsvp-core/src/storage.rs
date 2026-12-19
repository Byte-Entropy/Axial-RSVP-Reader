use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::pacer::{clamp_wpm, DEFAULT_WPM};

pub const MAX_HISTORY: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserPreferences {
    pub wpm: u32,
    #[serde(default = "default_true")]
    pub orp_enabled: bool,
    #[serde(default = "default_true")]
    pub soft_start_enabled: bool,
    #[serde(default = "default_true")]
    pub punctuation_pacing_enabled: bool,
    #[serde(default = "default_soft_start_words")]
    pub soft_start_words: usize,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub show_speed_chart: bool,
    #[serde(default)]
    pub filter_academic_noise: bool,
    #[serde(default)]
    pub phrase_chunking_enabled: bool,
    #[serde(default)]
    pub split_long_words_enabled: bool,
    #[serde(default = "default_font_scale")]
    pub font_scale: String,
    #[serde(default = "default_countdown_seconds")]
    pub countdown_seconds: u8,
    #[serde(default)]
    pub resume_countdown_enabled: bool,
    #[serde(default = "default_true")]
    pub theatre_mode_enabled: bool,
    #[serde(default = "default_true")]
    pub show_media_cards: bool,
    #[serde(default)]
    pub has_seen_tour: bool,
    #[serde(default = "default_wpm_val")]
    pub standard_wpm: u32,
    #[serde(default = "default_wpm_val")]
    pub scientific_wpm: u32,
    #[serde(default = "default_reader_panel_order")]
    pub reader_panel_order: Vec<String>,
    #[serde(default = "default_hidden_reader_panels")]
    pub hidden_reader_panels: Vec<String>,
    #[serde(default)]
    pub edge_tap_zones_enabled: bool,
    #[serde(default)]
    pub auto_roll_chapters_enabled: bool,
    #[serde(default)]
    pub adaptive_cruise_enabled: bool,
}

fn default_true() -> bool {
    true
}

fn default_soft_start_words() -> usize {
    15
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_font_scale() -> String {
    "default".to_string()
}

fn default_countdown_seconds() -> u8 {
    3
}

fn default_wpm_val() -> u32 {
    DEFAULT_WPM
}

fn default_reader_panel_order() -> Vec<String> {
    vec![
        "outline".to_string(),
        "stage".to_string(),
        "controls".to_string(),
        "chart".to_string(),
        "bookmarks".to_string(),
    ]
}

fn default_hidden_reader_panels() -> Vec<String> {
    vec!["outline".to_string(), "chart".to_string()]
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            wpm: DEFAULT_WPM,
            orp_enabled: true,
            soft_start_enabled: true,
            punctuation_pacing_enabled: true,
            soft_start_words: 15,
            theme: default_theme(),
            show_speed_chart: true,
            filter_academic_noise: false,
            phrase_chunking_enabled: false,
            split_long_words_enabled: false,
            font_scale: default_font_scale(),
            countdown_seconds: default_countdown_seconds(),
            resume_countdown_enabled: false,
            theatre_mode_enabled: true,
            show_media_cards: true,
            has_seen_tour: false,
            standard_wpm: DEFAULT_WPM,
            scientific_wpm: DEFAULT_WPM,
            reader_panel_order: default_reader_panel_order(),
            hidden_reader_panels: default_hidden_reader_panels(),
            edge_tap_zones_enabled: false,
            auto_roll_chapters_enabled: false,
            adaptive_cruise_enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub filename: String,
    pub snippet: String,
    pub index: usize,
    pub total_words: usize,
    pub wpm: u32,
    pub timestamp: u64,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkEntry {
    pub id: String,
    pub doc_id: String,
    pub index: usize,
    pub sentence: String,
    pub section_path: Option<String>,
    pub timestamp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupHistoryItem {
    pub entry: HistoryEntry,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookProgressSnapshot {
    pub id: String,
    pub title: String,
    pub current_chapter: usize,
    pub current_word_index: usize,
    pub wpm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxialBackup {
    pub version: u32,
    pub exported_at: u64,
    pub preferences: UserPreferences,
    #[serde(default)]
    pub history: Vec<BackupHistoryItem>,
    #[serde(default)]
    pub bookmarks: Vec<BookmarkEntry>,
    #[serde(default)]
    pub books_progress: Vec<BookProgressSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupImportSummary {
    pub history_imported: usize,
    pub bookmarks_imported: usize,
    pub books_synced: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub preferences: UserPreferences,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub bookmarks: Vec<BookmarkEntry>,
}

#[derive(Debug, Clone)]
pub struct Storage {
    data_dir: PathBuf,
}

impl Storage {
    pub fn new(data_dir: PathBuf) -> Self {
        Self { data_dir }
    }

    fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    fn library_dir(&self) -> PathBuf {
        self.data_dir.join("library")
    }

    fn ensure_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(self.library_dir())
            .map_err(|e| format!("Failed to create storage directories: {e}"))
    }

    pub fn hash_text(text: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        hex::encode(hasher.finalize())
    }

    fn make_snippet(text: &str) -> String {
        // Filter out media markers and strip raw Markdown heading/bold/bullet prefixes
        let cleaned_lines: Vec<String> = text
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with("[[MEDIA:"))
            .map(|l| {
                let no_hash = l.trim_start_matches('#').trim();
                let no_bullet = no_hash
                    .strip_prefix("* ")
                    .or_else(|| no_hash.strip_prefix("- "))
                    .or_else(|| no_hash.strip_prefix("> "))
                    .unwrap_or(no_hash);
                no_bullet.replace("**", "").replace("__", "")
            })
            .filter(|l| !l.is_empty())
            .collect();

        let mut collapsed = cleaned_lines
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        // Strip common web-scraper headers like "Earth Observatory 4 min read ..."
        let lower = collapsed.to_ascii_lowercase();
        if let Some(pos) = lower.find("min read") {
            if pos < 48 {
                let after = collapsed[pos + "min read".len()..]
                    .trim_start_matches(|c: char| {
                        c.is_whitespace() || matches!(c, '#' | '·' | '|' | '-' | '–' | '—' | ':')
                    })
                    .trim();
                if !after.is_empty() {
                    collapsed = after.to_string();
                }
            }
        }

        let chars: Vec<char> = collapsed.chars().collect();
        if chars.len() > 54 {
            let prefix: String = chars[..54].iter().collect();
            format!("{prefix}...")
        } else {
            collapsed
        }
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn write_config_atomic(&self, cfg: &AppConfig) -> Result<(), String> {
        self.ensure_dirs()?;
        let json = serde_json::to_string_pretty(cfg)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let tmp_path = self.data_dir.join("config.json.tmp");
        fs::write(&tmp_path, json).map_err(|e| format!("Failed to write temp config: {e}"))?;
        fs::rename(&tmp_path, self.config_path())
            .map_err(|e| format!("Failed to commit config.json: {e}"))
    }

    pub fn load_config(&self) -> AppConfig {
        let path = self.config_path();
        if !path.exists() {
            return AppConfig::default();
        }
        match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                Ok(mut cfg) => {
                    cfg.preferences.wpm = clamp_wpm(cfg.preferences.wpm);
                    cfg
                }
                Err(_) => AppConfig::default(),
            },
            Err(_) => AppConfig::default(),
        }
    }

    pub fn save_preferences(&self, mut prefs: UserPreferences) -> Result<AppConfig, String> {
        prefs.wpm = clamp_wpm(prefs.wpm);
        let mut cfg = self.load_config();
        cfg.preferences = prefs;
        self.write_config_atomic(&cfg)?;
        Ok(cfg)
    }

    pub fn find_resume_index(&self, text: &str) -> usize {
        let id = Self::hash_text(text);
        let cfg = self.load_config();
        cfg.history
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.index)
            .unwrap_or(0)
    }

    fn sort_history_pinned_first(history: &mut [HistoryEntry]) {
        history.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.timestamp.cmp(&a.timestamp))
        });
    }

    pub fn save_to_history(
        &self,
        text: &str,
        wpm: u32,
        index: usize,
    ) -> Result<HistoryEntry, String> {
        self.ensure_dirs()?;
        let safe_wpm = clamp_wpm(wpm);
        let total_words = text.split_whitespace().count();
        let id = Self::hash_text(text);
        let filename = format!("{id}.txt");
        let file_path = self.library_dir().join(&filename);

        fs::write(&file_path, text).map_err(|e| format!("Failed to save library text: {e}"))?;

        let mut cfg = self.load_config();
        let was_pinned = cfg
            .history
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.pinned)
            .unwrap_or(false);
        cfg.history.retain(|item| item.id != id);

        let entry = HistoryEntry {
            id,
            filename,
            snippet: Self::make_snippet(text),
            index: index.min(total_words),
            total_words,
            wpm: safe_wpm,
            timestamp: Self::now_secs(),
            pinned: was_pinned,
        };
        cfg.history.insert(0, entry.clone());
        Self::sort_history_pinned_first(&mut cfg.history);

        // Enforce MAX_HISTORY only on unpinned items so pinned favorites are never evicted
        let mut unpinned_seen = 0usize;
        let mut removed_files = Vec::new();
        cfg.history.retain(|item| {
            if item.pinned {
                true
            } else {
                unpinned_seen += 1;
                if unpinned_seen <= MAX_HISTORY {
                    true
                } else {
                    removed_files.push(item.filename.clone());
                    false
                }
            }
        });
        for old_file in removed_files {
            let _ = fs::remove_file(self.library_dir().join(&old_file));
        }

        cfg.preferences.wpm = safe_wpm;
        self.write_config_atomic(&cfg)?;
        Ok(entry)
    }

    pub fn toggle_pin_history_item(&self, id: &str) -> Result<AppConfig, String> {
        let mut cfg = self.load_config();
        let Some(item) = cfg.history.iter_mut().find(|item| item.id == id) else {
            return Err(format!("History item '{id}' not found"));
        };
        item.pinned = !item.pinned;
        Self::sort_history_pinned_first(&mut cfg.history);
        self.write_config_atomic(&cfg)?;
        Ok(cfg)
    }

    pub fn load_history_text(&self, id: &str) -> Result<(HistoryEntry, String), String> {
        let cfg = self.load_config();
        let entry = cfg
            .history
            .into_iter()
            .find(|item| item.id == id)
            .ok_or_else(|| format!("History item '{id}' not found"))?;
        let file_path = self.library_dir().join(&entry.filename);
        let content = fs::read_to_string(&file_path)
            .map_err(|_| format!("Saved text file missing for history item '{id}'"))?;
        Ok((entry, content))
    }

    pub fn delete_history_item(&self, id: &str) -> Result<AppConfig, String> {
        let mut cfg = self.load_config();
        if let Some(pos) = cfg.history.iter().position(|item| item.id == id) {
            let removed = cfg.history.remove(pos);
            let _ = fs::remove_file(self.library_dir().join(&removed.filename));
            self.write_config_atomic(&cfg)?;
        }
        Ok(cfg)
    }

    /// Clears all unpinned recent history items while keeping pinned favorites intact.
    pub fn clear_history(&self) -> Result<AppConfig, String> {
        let mut cfg = self.load_config();
        let mut to_remove = Vec::new();
        cfg.history.retain(|item| {
            if item.pinned {
                true
            } else {
                to_remove.push(item.filename.clone());
                false
            }
        });
        for filename in to_remove {
            let _ = fs::remove_file(self.library_dir().join(&filename));
        }
        self.write_config_atomic(&cfg)?;
        Ok(cfg)
    }

    pub fn add_bookmark(
        &self,
        doc_id: &str,
        index: usize,
        sentence: &str,
        section_path: Option<String>,
    ) -> Result<Vec<BookmarkEntry>, String> {
        let trimmed = sentence.trim();
        if trimmed.is_empty() {
            return Err("Cannot bookmark an empty sentence".to_string());
        }
        let mut cfg = self.load_config();
        let ts = Self::now_secs();
        let bm_id = Self::hash_text(&format!("{doc_id}:{index}:{trimmed}"));
        cfg.bookmarks.retain(|b| b.id != bm_id);
        cfg.bookmarks.insert(
            0,
            BookmarkEntry {
                id: bm_id,
                doc_id: doc_id.to_string(),
                index,
                sentence: trimmed.to_string(),
                section_path,
                timestamp: ts,
            },
        );
        self.write_config_atomic(&cfg)?;
        Ok(cfg
            .bookmarks
            .into_iter()
            .filter(|b| b.doc_id == doc_id)
            .collect())
    }

    pub fn get_bookmarks(&self, doc_id: &str) -> Vec<BookmarkEntry> {
        self.load_config()
            .bookmarks
            .into_iter()
            .filter(|b| b.doc_id == doc_id)
            .collect()
    }

    pub fn get_bookmarks_by_prefix(&self, prefix: &str) -> Vec<BookmarkEntry> {
        self.load_config()
            .bookmarks
            .into_iter()
            .filter(|b| b.doc_id.starts_with(prefix))
            .collect()
    }

    pub fn delete_bookmark(&self, doc_id: &str, id: &str) -> Result<Vec<BookmarkEntry>, String> {
        let mut cfg = self.load_config();
        cfg.bookmarks.retain(|b| b.id != id);
        self.write_config_atomic(&cfg)?;
        Ok(cfg
            .bookmarks
            .into_iter()
            .filter(|b| b.doc_id == doc_id)
            .collect())
    }

    pub fn delete_bookmark_any(&self, id: &str) -> Result<(), String> {
        let mut cfg = self.load_config();
        cfg.bookmarks.retain(|b| b.id != id);
        self.write_config_atomic(&cfg)
    }

    pub fn build_backup(&self, books_progress: Vec<BookProgressSnapshot>) -> AxialBackup {
        let cfg = self.load_config();
        let mut history = Vec::new();
        for entry in cfg.history {
            let path = self.library_dir().join(&entry.filename);
            if let Ok(text) = fs::read_to_string(&path) {
                history.push(BackupHistoryItem { entry, text });
            }
        }
        AxialBackup {
            version: 1,
            exported_at: Self::now_secs(),
            preferences: cfg.preferences,
            history,
            bookmarks: cfg.bookmarks,
            books_progress,
        }
    }

    pub fn apply_backup(&self, backup: &AxialBackup) -> Result<(usize, usize), String> {
        self.ensure_dirs()?;
        let mut cfg = self.load_config();
        let mut prefs = backup.preferences.clone();
        prefs.wpm = clamp_wpm(prefs.wpm);
        cfg.preferences = prefs;

        let mut history_imported = 0usize;
        for item in &backup.history {
            if item.text.trim().is_empty() {
                continue;
            }
            let id = Self::hash_text(&item.text);
            let filename = format!("{id}.txt");
            let file_path = self.library_dir().join(&filename);
            let _ = fs::write(&file_path, &item.text);

            let already_pinned = cfg
                .history
                .iter()
                .find(|h| h.id == id)
                .map(|h| h.pinned)
                .unwrap_or(false);
            cfg.history.retain(|h| h.id != id);
            let total_words = item.text.split_whitespace().count();
            cfg.history.push(HistoryEntry {
                id,
                filename,
                snippet: Self::make_snippet(&item.text),
                index: item.entry.index.min(total_words),
                total_words,
                wpm: clamp_wpm(item.entry.wpm),
                timestamp: item.entry.timestamp,
                pinned: item.entry.pinned || already_pinned,
            });
            history_imported += 1;
        }
        Self::sort_history_pinned_first(&mut cfg.history);

        let mut bookmarks_imported = 0usize;
        for bm in &backup.bookmarks {
            if !cfg.bookmarks.iter().any(|existing| existing.id == bm.id) {
                cfg.bookmarks.push(bm.clone());
                bookmarks_imported += 1;
            }
        }
        cfg.bookmarks.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

        self.write_config_atomic(&cfg)?;
        Ok((history_imported, bookmarks_imported))
    }
}
