use serde::{Deserialize, Serialize};

use crate::orp::split_orp;
use crate::pacer::{clamp_wpm, effective_wpm, ramp_wpm, word_delay_ms, PacingConfig, DEFAULT_WPM};
use crate::scientific::{apply_scientific_transforms, ScientificConfig};
use crate::tokenizer::{tokenize, Token, TokenKind};

pub const COUNTDOWN_SECONDS: u8 = 3;
pub const LIVE_RAMP_WORDS: usize = 10;
pub const SPEED_DIP_RATIO: f64 = 0.80;
pub const SPEED_DIP_RAMP_WORDS: usize = 12;
pub const MAX_SPEED_SAMPLES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReaderState {
    Idle,
    Countdown { remaining: u8 },
    Playing,
    Paused,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordFrame {
    pub word: String,
    pub left: String,
    pub focal: String,
    pub right: String,
    pub index: usize,
    pub total: usize,
    pub effective_wpm: u32,
    pub delay_ms: u64,
    pub state: ReaderState,
    pub section_path: Option<String>,
    pub current_sentence: Option<String>,
    pub kind: TokenKind,
    pub card_title: Option<String>,
    pub card_body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedSample {
    pub word_index: usize,
    pub wpm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentenceWordSpan {
    pub index: usize,
    pub text: String,
    pub is_current: bool,
    #[serde(default)]
    pub is_math: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionStats {
    pub words_read: usize,
    pub average_wpm: u32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentenceGroup {
    pub sentence_idx: usize,
    pub is_current: bool,
    pub tokens: Vec<SentenceWordSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TocEntry {
    pub title: String,
    pub section_path: String,
    pub index: usize,
    pub percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub state: ReaderState,
    pub index: usize,
    pub total: usize,
    pub target_wpm: u32,
    pub effective_wpm: u32,
    pub current_word: Option<String>,
    pub current_left: String,
    pub current_focal: String,
    pub current_right: String,
    pub current_kind: TokenKind,
    pub current_card_title: Option<String>,
    pub current_card_body: Option<String>,
    pub section_path: Option<String>,
    pub current_sentence_idx: usize,
    pub current_sentence: Option<String>,
    pub current_sentence_tokens: Vec<SentenceWordSpan>,
    pub prev_sentence_tokens: Vec<SentenceWordSpan>,
    pub next_sentence_tokens: Vec<SentenceWordSpan>,
    pub toc: Vec<TocEntry>,
    pub speed_samples: Vec<SpeedSample>,
    pub stats: SessionStats,
}

#[derive(Debug, Clone)]
pub struct ReaderSession {
    raw_text: String,
    tokens: Vec<Token>,
    sentence_starts: Vec<usize>,
    paragraph_starts: Vec<usize>,
    index: usize,
    displayed_index: Option<usize>,
    target_wpm: u32,
    effective_wpm: u32,
    state: ReaderState,
    pacing: PacingConfig,
    scientific: ScientificConfig,
    orp_enabled: bool,
    countdown_seconds: u8,
    resume_countdown_enabled: bool,
    show_media_cards: bool,
    adaptive_cruise_enabled: bool,
    cruise_ceiling_wpm: u32,
    cruise_words_since_bump: usize,
    ramp_from_wpm: u32,
    ramp_step: usize,
    ramp_total_steps: usize,
    speed_samples: Vec<SpeedSample>,
    toc: Vec<TocEntry>,
    words_read: usize,
    elapsed_ms: u64,
}

impl Default for ReaderSession {
    fn default() -> Self {
        Self::new()
    }
}

impl ReaderSession {
    pub fn new() -> Self {
        Self {
            raw_text: String::new(),
            tokens: Vec::new(),
            sentence_starts: Vec::new(),
            paragraph_starts: Vec::new(),
            index: 0,
            displayed_index: None,
            target_wpm: DEFAULT_WPM,
            effective_wpm: DEFAULT_WPM,
            state: ReaderState::Idle,
            pacing: PacingConfig::default(),
            scientific: ScientificConfig::default(),
            orp_enabled: false,
            countdown_seconds: COUNTDOWN_SECONDS,
            resume_countdown_enabled: false,
            show_media_cards: true,
            adaptive_cruise_enabled: false,
            cruise_ceiling_wpm: clamp_wpm(DEFAULT_WPM + 150),
            cruise_words_since_bump: 0,
            ramp_from_wpm: DEFAULT_WPM,
            ramp_step: 0,
            ramp_total_steps: 0,
            speed_samples: Vec::new(),
            toc: Vec::new(),
            words_read: 0,
            elapsed_ms: 0,
        }
    }

    fn build_structure_indices(tokens: &[Token]) -> (Vec<usize>, Vec<usize>) {
        let mut sentence_starts: Vec<usize> = Vec::new();
        let mut paragraph_starts: Vec<usize> = Vec::new();
        for (idx, tok) in tokens.iter().enumerate() {
            while sentence_starts.len() <= tok.sentence_idx {
                sentence_starts.push(idx);
            }
            while paragraph_starts.len() <= tok.paragraph_idx {
                paragraph_starts.push(idx);
            }
        }
        (sentence_starts, paragraph_starts)
    }

    fn trigger_speed_dip_recovery(&mut self) {
        let dipped = clamp_wpm((self.target_wpm as f64 * SPEED_DIP_RATIO).round() as u32);
        self.effective_wpm = dipped;
        self.ramp_from_wpm = dipped;
        self.ramp_step = 0;
        self.ramp_total_steps = SPEED_DIP_RAMP_WORDS;
    }

    fn sentence_word_spans_for_sentence(
        &self,
        s_idx: usize,
        active_token_idx: Option<usize>,
    ) -> Vec<SentenceWordSpan> {
        let Some(&start_i) = self.sentence_starts.get(s_idx) else {
            return Vec::new();
        };
        let mut spans: Vec<SentenceWordSpan> = Vec::new();
        let mut i = start_i;

        while i < self.tokens.len() && self.tokens[i].sentence_idx <= s_idx {
            let t = &self.tokens[i];
            if t.sentence_idx != s_idx
                || !matches!(
                    t.kind,
                    TokenKind::Word
                        | TokenKind::CitationBadge
                        | TokenKind::MathCard
                        | TokenKind::TableCard
                        | TokenKind::MediaCard
                )
            {
                i += 1;
                continue;
            }
            if matches!(
                t.kind,
                TokenKind::MathCard | TokenKind::TableCard | TokenKind::MediaCard
            ) {
                spans.push(SentenceWordSpan {
                    index: i,
                    text: t.text.clone(),
                    is_current: active_token_idx == Some(i),
                    is_math: true,
                });
                i += 1;
                continue;
            }
            let start_idx = i;
            let mut combined = String::new();
            let mut is_current = false;

            loop {
                let cur = &self.tokens[i];
                if active_token_idx == Some(i) {
                    is_current = true;
                }
                if cur.joined_next && cur.soft_hyphen_split {
                    combined.push_str(cur.text.trim_end_matches('-'));
                } else {
                    combined.push_str(&cur.text);
                }
                let keep_joining = cur.joined_next
                    && i + 1 < self.tokens.len()
                    && self.tokens[i + 1].sentence_idx == s_idx;
                i += 1;
                if !keep_joining {
                    break;
                }
            }

            spans.push(SentenceWordSpan {
                index: start_idx,
                text: combined,
                is_current,
                is_math: false,
            });
        }
        spans
    }

    fn sentence_word_spans_at(&self, token_idx: usize) -> Vec<SentenceWordSpan> {
        let Some(tok) = self.tokens.get(token_idx) else {
            return Vec::new();
        };
        self.sentence_word_spans_for_sentence(tok.sentence_idx, Some(token_idx))
    }

    fn sentence_text_at(&self, token_idx: usize) -> Option<String> {
        let spans = self.sentence_word_spans_at(token_idx);
        if spans.is_empty() {
            None
        } else {
            Some(
                spans
                    .into_iter()
                    .map(|s| s.text)
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }
    }
    fn init_soft_start_ramp(&mut self) {
        if self.pacing.soft_start_enabled && self.pacing.soft_start_words > 0 {
            self.ramp_from_wpm = effective_wpm(self.target_wpm, 0, &self.pacing);
            self.ramp_step = 0;
            self.ramp_total_steps = self.pacing.soft_start_words;
        } else {
            self.ramp_from_wpm = self.target_wpm;
            self.ramp_step = 0;
            self.ramp_total_steps = 0;
        }
    }

    pub fn configure(&mut self, pacing: PacingConfig, orp_enabled: bool) {
        self.pacing = pacing;
        self.orp_enabled = orp_enabled;
    }

    pub fn configure_scientific(&mut self, scientific: ScientificConfig) {
        self.scientific = scientific;
    }

    pub fn set_countdown_seconds(&mut self, secs: u8) {
        self.countdown_seconds = secs.min(5);
    }

    pub fn set_resume_countdown(&mut self, enabled: bool) {
        self.resume_countdown_enabled = enabled;
    }

    pub fn set_show_media_cards(&mut self, enabled: bool) {
        self.show_media_cards = enabled;
    }

    pub fn set_adaptive_cruise(&mut self, enabled: bool) {
        self.adaptive_cruise_enabled = enabled;
        self.cruise_ceiling_wpm = clamp_wpm(self.target_wpm.saturating_add(150));
        self.cruise_words_since_bump = 0;
    }

    pub fn raw_text(&self) -> &str {
        &self.raw_text
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn target_wpm(&self) -> u32 {
        self.target_wpm
    }

    pub fn state(&self) -> ReaderState {
        self.state
    }

    pub fn start(&mut self, text: &str, wpm: u32, start_index: usize) -> Result<SessionSnapshot, String> {
        let raw_tokens = tokenize(text);
        let mut tokens = apply_scientific_transforms(raw_tokens, &self.scientific);
        if !self.show_media_cards {
            tokens.retain(|t| t.kind != TokenKind::MediaCard);
        }
        if tokens.is_empty() {
            return Err("Text cannot be empty".to_string());
        }

        let clamped_wpm = clamp_wpm(wpm);
        let safe_index = if start_index >= tokens.len() {
            0
        } else {
            start_index
        };

        let total = tokens.len();
        let mut toc = Vec::new();
        let mut last_path: Option<String> = None;
        for (idx, tok) in tokens.iter().enumerate() {
            if tok.kind == TokenKind::SectionCheckpoint {
                continue;
            }
            if let Some(ref path) = tok.section_path {
                if last_path.as_deref() != Some(path.as_str()) {
                    let title = path
                        .rsplit(" > ")
                        .next()
                        .unwrap_or(path)
                        .to_string();
                    let percent = ((idx * 100) / total.max(1)).min(100) as u8;
                    toc.push(TocEntry {
                        title,
                        section_path: path.clone(),
                        index: idx,
                        percent,
                    });
                    last_path = Some(path.clone());
                }
            }
        }

        let (sentence_starts, paragraph_starts) = Self::build_structure_indices(&tokens);
        self.raw_text = text.to_string();
        self.tokens = tokens;
        self.sentence_starts = sentence_starts;
        self.paragraph_starts = paragraph_starts;
        self.toc = toc;
        self.index = safe_index;
        self.displayed_index = None;
        self.target_wpm = clamped_wpm;
        self.effective_wpm = clamped_wpm;
        self.cruise_ceiling_wpm = clamp_wpm(clamped_wpm.saturating_add(150));
        self.cruise_words_since_bump = 0;
        self.state = if self.countdown_seconds == 0 {
            ReaderState::Playing
        } else {
            ReaderState::Countdown {
                remaining: self.countdown_seconds,
            }
        };
        self.init_soft_start_ramp();
        self.speed_samples.clear();
        self.words_read = 0;
        self.elapsed_ms = 0;

        Ok(self.snapshot())
    }

    pub fn tick_countdown(&mut self) -> SessionSnapshot {
        if let ReaderState::Countdown { remaining } = self.state {
            if remaining <= 1 {
                self.state = ReaderState::Playing;
            } else {
                self.state = ReaderState::Countdown {
                    remaining: remaining - 1,
                };
            }
        }
        self.snapshot()
    }

    pub fn next_word(&mut self) -> Option<WordFrame> {
        if self.state != ReaderState::Playing {
            return None;
        }
        if self.index >= self.tokens.len() {
            self.state = ReaderState::Finished;
            return None;
        }

        let token = self.tokens[self.index].clone();
        let eff_wpm = if self.ramp_total_steps > 0 && self.ramp_step < self.ramp_total_steps {
            let val = ramp_wpm(
                self.ramp_from_wpm,
                self.target_wpm,
                self.ramp_step,
                self.ramp_total_steps,
            );
            self.ramp_step += 1;
            if self.ramp_step >= self.ramp_total_steps {
                self.ramp_total_steps = 0;
            }
            val
        } else {
            self.target_wpm
        };
        let delay_ms = word_delay_ms(&token, eff_wpm, &self.pacing);
        let current_idx = self.index;
        let current_sentence = self.sentence_text_at(current_idx);

        let (left, focal, right) = if self.orp_enabled && token.kind == TokenKind::Word {
            let parts = split_orp(&token.text);
            (parts.left, parts.focal, parts.right)
        } else {
            (String::new(), token.text.clone(), String::new())
        };

        self.effective_wpm = eff_wpm;
        if self.speed_samples.len() >= MAX_SPEED_SAMPLES {
            self.speed_samples.remove(0);
        }
        self.speed_samples.push(SpeedSample {
            word_index: current_idx,
            wpm: eff_wpm,
        });
        self.displayed_index = Some(current_idx);
        self.words_read += 1;
        self.elapsed_ms += delay_ms;
        self.index += 1;

        if self.adaptive_cruise_enabled
            && matches!(token.kind, TokenKind::Word | TokenKind::CitationBadge)
            && self.target_wpm < self.cruise_ceiling_wpm
        {
            self.cruise_words_since_bump += 1;
            if self.cruise_words_since_bump >= 250 {
                self.cruise_words_since_bump = 0;
                self.target_wpm =
                    clamp_wpm(self.target_wpm.saturating_add(5)).min(self.cruise_ceiling_wpm);
            }
        }

        // Auto-pause on MathCard, TableCard, MediaCard, or SectionCheckpoint so the user can inspect at their own pace
        if matches!(
            token.kind,
            TokenKind::MathCard
                | TokenKind::TableCard
                | TokenKind::MediaCard
                | TokenKind::SectionCheckpoint
        ) {
            self.state = ReaderState::Paused;
        }

        Some(WordFrame {
            word: token.text,
            left,
            focal,
            right,
            index: current_idx,
            total: self.tokens.len(),
            effective_wpm: eff_wpm,
            delay_ms,
            state: self.state,
            section_path: token.section_path,
            current_sentence,
            kind: token.kind,
            card_title: token.card_title,
            card_body: token.card_body,
        })
    }

    /// Prefetch up to `count` frames in a single IPC round-trip (capped at 32).
    /// Stops immediately if the session auto-pauses on a card/checkpoint or finishes.
    pub fn next_words(&mut self, count: usize) -> Vec<WordFrame> {
        let limit = count.clamp(1, 32);
        let mut frames = Vec::with_capacity(limit);
        for _ in 0..limit {
            if self.state != ReaderState::Playing {
                break;
            }
            match self.next_word() {
                Some(frame) => {
                    let stopped = frame.state != ReaderState::Playing;
                    frames.push(frame);
                    if stopped {
                        break;
                    }
                }
                None => break,
            }
        }
        frames
    }

    /// Rewind unconsumed prefetched frames when the user pauses, seeks, bookmarks, or changes WPM mid-batch.
    pub fn rewind_unconsumed(
        &mut self,
        displayed_index: usize,
        unconsumed: usize,
        unconsumed_ms: u64,
    ) {
        if self.tokens.is_empty() || unconsumed == 0 {
            return;
        }
        let clamped_disp = displayed_index.min(self.tokens.len() - 1);
        self.displayed_index = Some(clamped_disp);
        self.index = (clamped_disp + 1).min(self.tokens.len());
        self.words_read = self.words_read.saturating_sub(unconsumed);
        self.cruise_words_since_bump = self.cruise_words_since_bump.saturating_sub(unconsumed);
        self.elapsed_ms = self.elapsed_ms.saturating_sub(unconsumed_ms);
        for _ in 0..unconsumed {
            self.speed_samples.pop();
        }
        if let Some(last) = self.speed_samples.last() {
            self.effective_wpm = last.wpm;
        }
        if self.state == ReaderState::Finished && self.index < self.tokens.len() {
            self.state = ReaderState::Playing;
        }
    }

    pub fn pause(&mut self) -> SessionSnapshot {
        if matches!(self.state, ReaderState::Playing | ReaderState::Countdown { .. }) {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    pub fn resume(&mut self) -> SessionSnapshot {
        if self.state == ReaderState::Paused {
            self.init_soft_start_ramp();
            if self.resume_countdown_enabled && self.countdown_seconds > 0 {
                self.state = ReaderState::Countdown {
                    remaining: self.countdown_seconds,
                };
            } else {
                self.state = ReaderState::Playing;
            }
        }
        self.snapshot()
    }

    pub fn stop(&mut self) -> SessionSnapshot {
        self.state = ReaderState::Idle;
        self.ramp_total_steps = 0;
        self.snapshot()
    }

    pub fn set_wpm(&mut self, wpm: u32) -> SessionSnapshot {
        let clamped = clamp_wpm(wpm);
        self.target_wpm = clamped;
        self.cruise_ceiling_wpm = clamp_wpm(clamped.saturating_add(150));
        self.cruise_words_since_bump = 0;
        if self.state == ReaderState::Playing {
            if clamped > self.effective_wpm {
                // Ramp up smoothly from current effective speed to the new target speed
                self.ramp_from_wpm = self.effective_wpm;
                self.ramp_step = 1;
                self.ramp_total_steps = LIVE_RAMP_WORDS;
            } else {
                // Bumping down is immediate
                self.effective_wpm = clamped;
                self.ramp_from_wpm = clamped;
                self.ramp_step = 0;
                self.ramp_total_steps = 0;
            }
        } else {
            self.effective_wpm = clamped;
            if matches!(self.state, ReaderState::Countdown { .. }) {
                self.init_soft_start_ramp();
            } else {
                self.ramp_total_steps = 0;
            }
        }
        self.snapshot()
    }

    pub fn jump_to_index(&mut self, target: usize) -> SessionSnapshot {
        if self.tokens.is_empty() {
            return self.snapshot();
        }
        let clamped = target.min(self.tokens.len() - 1);
        let moved_backward = clamped < self.displayed_index.unwrap_or(self.index);
        self.index = clamped;
        self.displayed_index = Some(clamped);
        if moved_backward {
            self.trigger_speed_dip_recovery();
        }
        if self.state == ReaderState::Finished {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    pub fn step_word(&mut self, delta: isize) -> SessionSnapshot {
        if self.tokens.is_empty() {
            return self.snapshot();
        }
        let max_idx = self.tokens.len().saturating_sub(1) as isize;
        let base = self.displayed_index.unwrap_or(self.index).min(self.tokens.len() - 1);
        let next = (base as isize + delta).clamp(0, max_idx) as usize;
        self.index = next;
        self.displayed_index = Some(next);
        if delta < 0 {
            self.trigger_speed_dip_recovery();
        }
        if self.state == ReaderState::Finished && self.index < self.tokens.len() {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    /// Steps backward or forward by approximately `delta_secs` seconds at the current target WPM.
    pub fn step_seconds(&mut self, delta_secs: isize) -> SessionSnapshot {
        if delta_secs == 0 {
            return self.snapshot();
        }
        let words_per_sec = self.target_wpm as f64 / 60.0;
        let magnitude = (delta_secs.unsigned_abs() as f64 * words_per_sec)
            .round()
            .max(1.0) as isize;
        let word_delta = if delta_secs < 0 { -magnitude } else { magnitude };
        self.step_word(word_delta)
    }

    pub fn step_sentence(&mut self, delta: isize) -> SessionSnapshot {
        if self.tokens.is_empty() {
            return self.snapshot();
        }
        let anchor = self.displayed_index.unwrap_or(self.index).min(self.tokens.len() - 1);
        let cur_sentence = self.tokens[anchor].sentence_idx;
        let cur_sentence_start = self
            .sentence_starts
            .get(cur_sentence)
            .copied()
            .unwrap_or(0);

        let target_idx = if delta < 0 {
            if anchor > cur_sentence_start {
                cur_sentence_start
            } else {
                let target_s = cur_sentence.saturating_sub(delta.unsigned_abs());
                self.sentence_starts.get(target_s).copied().unwrap_or(0)
            }
        } else if delta > 0 {
            let target_s = cur_sentence + delta as usize;
            self.sentence_starts
                .get(target_s)
                .copied()
                .unwrap_or(self.tokens.len() - 1)
        } else {
            anchor
        };

        self.index = target_idx;
        self.displayed_index = Some(target_idx);
        if delta < 0 {
            self.trigger_speed_dip_recovery();
        }
        if self.state == ReaderState::Finished && self.index < self.tokens.len() {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    pub fn step_paragraph(&mut self, delta: isize) -> SessionSnapshot {
        if self.tokens.is_empty() {
            return self.snapshot();
        }
        let anchor = self.displayed_index.unwrap_or(self.index).min(self.tokens.len() - 1);
        let cur_para = self.tokens[anchor].paragraph_idx;
        let cur_para_start = self
            .paragraph_starts
            .get(cur_para)
            .copied()
            .unwrap_or(0);

        let target_idx = if delta < 0 {
            if anchor > cur_para_start {
                cur_para_start
            } else {
                let target_p = cur_para.saturating_sub(delta.unsigned_abs());
                self.paragraph_starts.get(target_p).copied().unwrap_or(0)
            }
        } else if delta > 0 {
            let target_p = cur_para + delta as usize;
            self.paragraph_starts
                .get(target_p)
                .copied()
                .unwrap_or(self.tokens.len() - 1)
        } else {
            anchor
        };

        self.index = target_idx;
        self.displayed_index = Some(target_idx);
        if delta < 0 {
            self.trigger_speed_dip_recovery();
        }
        if self.state == ReaderState::Finished && self.index < self.tokens.len() {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    pub fn get_sentence_range(&self, start_s: usize, end_s: usize) -> Vec<SentenceGroup> {
        if self.tokens.is_empty() || start_s > end_s {
            return Vec::new();
        }
        let lookup_idx = if let Some(disp) = self.displayed_index {
            disp.min(self.tokens.len() - 1)
        } else if self.index < self.tokens.len() {
            self.index
        } else {
            self.tokens.len() - 1
        };
        let cur_s = self.tokens[lookup_idx].sentence_idx;
        let max_s = self.tokens.last().map(|t| t.sentence_idx).unwrap_or(0);
        let clamped_end = end_s.min(max_s);

        let mut groups = Vec::new();
        for s_idx in start_s..=clamped_end {
            let active_tok = if s_idx == cur_s { Some(lookup_idx) } else { None };
            let tokens = self.sentence_word_spans_for_sentence(s_idx, active_tok);
            if !tokens.is_empty() {
                groups.push(SentenceGroup {
                    sentence_idx: s_idx,
                    is_current: s_idx == cur_s,
                    tokens,
                });
            }
        }
        groups
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let lookup_idx = if self.tokens.is_empty() {
            0
        } else if let Some(disp) = self.displayed_index {
            disp.min(self.tokens.len() - 1)
        } else if self.index < self.tokens.len() {
            self.index
        } else {
            self.tokens.len() - 1
        };
        let current_tok = self.tokens.get(lookup_idx);
        let current_word = current_tok.map(|t| t.text.clone());
        let (current_left, current_focal, current_right) = match current_tok {
            Some(tok) if self.orp_enabled && tok.kind == TokenKind::Word => {
                let parts = split_orp(&tok.text);
                (parts.left, parts.focal, parts.right)
            }
            Some(tok) => (String::new(), tok.text.clone(), String::new()),
            None => (String::new(), String::new(), String::new()),
        };
        let section_path = current_tok.and_then(|t| t.section_path.clone());
        let current_sentence_tokens = if self.tokens.is_empty() {
            Vec::new()
        } else {
            self.sentence_word_spans_at(lookup_idx)
        };
        let (prev_sentence_tokens, next_sentence_tokens) = match current_tok {
            Some(tok) => {
                let prev = tok
                    .sentence_idx
                    .checked_sub(1)
                    .map(|s| self.sentence_word_spans_for_sentence(s, None))
                    .unwrap_or_default();
                let next = self.sentence_word_spans_for_sentence(tok.sentence_idx + 1, None);
                (prev, next)
            }
            None => (Vec::new(), Vec::new()),
        };
        let current_sentence = if current_sentence_tokens.is_empty() {
            None
        } else {
            Some(
                current_sentence_tokens
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        let average_wpm = if self.elapsed_ms > 0 && self.words_read > 0 {
            ((self.words_read as f64 * 60_000.0) / self.elapsed_ms as f64).round() as u32
        } else {
            self.effective_wpm
        };
        SessionSnapshot {
            state: self.state,
            index: self.index,
            total: self.tokens.len(),
            target_wpm: self.target_wpm,
            effective_wpm: self.effective_wpm,
            current_word,
            current_left,
            current_focal,
            current_right,
            current_kind: current_tok.map(|t| t.kind).unwrap_or(TokenKind::Word),
            current_card_title: current_tok.and_then(|t| t.card_title.clone()),
            current_card_body: current_tok.and_then(|t| t.card_body.clone()),
            section_path,
            current_sentence_idx: current_tok.map(|t| t.sentence_idx).unwrap_or(0),
            current_sentence,
            current_sentence_tokens,
            prev_sentence_tokens,
            next_sentence_tokens,
            toc: self.toc.clone(),
            speed_samples: self.speed_samples.clone(),
            stats: SessionStats {
                words_read: self.words_read,
                average_wpm,
                elapsed_ms: self.elapsed_ms,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_word_clamps_within_bounds() {
        let mut s = ReaderSession::new();
        s.start("a b c", 260, 0).unwrap();
        assert_eq!(s.step_word(-10).index, 0);
        assert_eq!(s.step_word(10).index, 2);
    }
}
