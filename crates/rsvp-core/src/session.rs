use serde::{Deserialize, Serialize};

use crate::orp::split_orp;
use crate::pacer::{clamp_wpm, effective_wpm, word_delay_ms, PacingConfig, DEFAULT_WPM};
use crate::tokenizer::{tokenize, Token};

pub const COUNTDOWN_SECONDS: u8 = 3;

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedSample {
    pub word_index: usize,
    pub wpm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub state: ReaderState,
    pub index: usize,
    pub total: usize,
    pub target_wpm: u32,
    pub effective_wpm: u32,
    pub current_word: Option<String>,
    pub speed_samples: Vec<SpeedSample>,
}

#[derive(Debug, Clone)]
pub struct ReaderSession {
    raw_text: String,
    tokens: Vec<Token>,
    index: usize,
    target_wpm: u32,
    effective_wpm: u32,
    state: ReaderState,
    pacing: PacingConfig,
    orp_enabled: bool,
    words_since_ramp: usize,
    speed_samples: Vec<SpeedSample>,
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
            index: 0,
            target_wpm: DEFAULT_WPM,
            effective_wpm: DEFAULT_WPM,
            state: ReaderState::Idle,
            pacing: PacingConfig::default(),
            orp_enabled: false,
            words_since_ramp: 0,
            speed_samples: Vec::new(),
        }
    }

    pub fn configure(&mut self, pacing: PacingConfig, orp_enabled: bool) {
        self.pacing = pacing;
        self.orp_enabled = orp_enabled;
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
        let tokens = tokenize(text);
        if tokens.is_empty() {
            return Err("Text cannot be empty".to_string());
        }

        let clamped_wpm = clamp_wpm(wpm);
        let safe_index = if start_index >= tokens.len() {
            0
        } else {
            start_index
        };

        self.raw_text = text.to_string();
        self.tokens = tokens;
        self.index = safe_index;
        self.target_wpm = clamped_wpm;
        self.effective_wpm = clamped_wpm;
        self.state = ReaderState::Countdown {
            remaining: COUNTDOWN_SECONDS,
        };
        self.words_since_ramp = 0;
        self.speed_samples.clear();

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

        let token = &self.tokens[self.index];
        let eff_wpm = effective_wpm(self.target_wpm, self.words_since_ramp, &self.pacing);
        let delay_ms = word_delay_ms(token, eff_wpm, &self.pacing);
        let current_idx = self.index;

        let (left, focal, right) = if self.orp_enabled {
            let parts = split_orp(&token.text);
            (parts.left, parts.focal, parts.right)
        } else {
            (String::new(), token.text.clone(), String::new())
        };

        self.effective_wpm = eff_wpm;
        self.speed_samples.push(SpeedSample {
            word_index: current_idx,
            wpm: eff_wpm,
        });
        self.index += 1;
        self.words_since_ramp += 1;

        Some(WordFrame {
            word: token.text.clone(),
            left,
            focal,
            right,
            index: current_idx,
            total: self.tokens.len(),
            effective_wpm: eff_wpm,
            delay_ms,
            state: self.state,
        })
    }

    pub fn pause(&mut self) -> SessionSnapshot {
        if matches!(self.state, ReaderState::Playing | ReaderState::Countdown { .. }) {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    pub fn resume(&mut self) -> SessionSnapshot {
        if self.state == ReaderState::Paused {
            self.state = ReaderState::Playing;
            self.words_since_ramp = 0;
        }
        self.snapshot()
    }

    pub fn stop(&mut self) -> SessionSnapshot {
        self.state = ReaderState::Idle;
        self.snapshot()
    }

    pub fn set_wpm(&mut self, wpm: u32) -> SessionSnapshot {
        let clamped = clamp_wpm(wpm);
        self.target_wpm = clamped;
        if self.state != ReaderState::Playing {
            self.effective_wpm = clamped;
        }
        self.snapshot()
    }

    pub fn step_word(&mut self, delta: isize) -> SessionSnapshot {
        if self.tokens.is_empty() {
            return self.snapshot();
        }
        let max_idx = self.tokens.len().saturating_sub(1) as isize;
        let next = (self.index as isize + delta).clamp(0, max_idx) as usize;
        self.index = next;
        if self.state == ReaderState::Finished && self.index < self.tokens.len() {
            self.state = ReaderState::Paused;
        }
        self.snapshot()
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let current_word = if self.index < self.tokens.len() {
            Some(self.tokens[self.index].text.clone())
        } else {
            self.tokens.last().map(|t| t.text.clone())
        };
        SessionSnapshot {
            state: self.state,
            index: self.index,
            total: self.tokens.len(),
            target_wpm: self.target_wpm,
            effective_wpm: self.effective_wpm,
            current_word,
            speed_samples: self.speed_samples.clone(),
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
