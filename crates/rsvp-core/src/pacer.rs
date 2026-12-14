use serde::{Deserialize, Serialize};

use crate::tokenizer::{PunctuationKind, Token, TokenKind};

pub const MIN_WPM: u32 = 50;
pub const MAX_WPM: u32 = 1500;
pub const DEFAULT_WPM: u32 = 260;

const SENTENCE_END_MULTIPLIER: f64 = 2.0;
const CLAUSE_BREAK_MULTIPLIER: f64 = 1.5;
const COMMA_MULTIPLIER: f64 = 1.3;
const LONG_WORD_THRESHOLD: usize = 9;
const LONG_WORD_MULTIPLIER: f64 = 1.15;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PacingConfig {
    pub soft_start_enabled: bool,
    pub soft_start_words: usize,
    pub soft_start_ratio: f64,
    pub punctuation_pacing_enabled: bool,
}

impl Default for PacingConfig {
    fn default() -> Self {
        Self {
            soft_start_enabled: false,
            soft_start_words: 15,
            soft_start_ratio: 0.40,
            punctuation_pacing_enabled: false,
        }
    }
}

/// Clamps WPM into the safe `[MIN_WPM, MAX_WPM]` range.
pub fn clamp_wpm(wpm: u32) -> u32 {
    wpm.clamp(MIN_WPM, MAX_WPM)
}

/// Returns base delay in milliseconds for a given WPM (after clamping).
pub fn base_delay_ms(wpm: u32) -> u64 {
    let safe_wpm = clamp_wpm(wpm) as f64;
    (60_000.0 / safe_wpm).round() as u64
}

/// Computes effective WPM using a logarithmic soft-start ramp when enabled:
/// `factor(n) = start_ratio + (1 - start_ratio) * ln(1 + n) / ln(1 + ramp_words)`
pub fn effective_wpm(target_wpm: u32, words_since_start: usize, cfg: &PacingConfig) -> u32 {
    let target = clamp_wpm(target_wpm);
    if !cfg.soft_start_enabled || cfg.soft_start_words == 0 || words_since_start >= cfg.soft_start_words {
        return target;
    }

    let ratio = cfg.soft_start_ratio.clamp(0.1, 1.0);
    let from = clamp_wpm((target as f64 * ratio).round() as u32);
    ramp_wpm(from, target, words_since_start, cfg.soft_start_words)
}

/// Computes a smooth logarithmic ramp from `from_wpm` up to `to_wpm` over `total_steps` words.
/// If `to_wpm <= from_wpm` or `total_steps == 0` or `step >= total_steps`, returns `to_wpm` immediately.
pub fn ramp_wpm(from_wpm: u32, to_wpm: u32, step: usize, total_steps: usize) -> u32 {
    let from = clamp_wpm(from_wpm);
    let to = clamp_wpm(to_wpm);
    if to <= from || total_steps == 0 || step >= total_steps {
        return to;
    }
    let progress = ((1 + step) as f64).ln() / ((1 + total_steps) as f64).ln();
    let val = from as f64 + (to as f64 - from as f64) * progress;
    clamp_wpm(val.round() as u32)
}

/// Computes total display duration in milliseconds for a token, applying
/// punctuation and long-word multipliers when `punctuation_pacing_enabled` is true.
pub fn word_delay_ms(token: &Token, eff_wpm: u32, cfg: &PacingConfig) -> u64 {
    let base = base_delay_ms(eff_wpm) as f64;
    if token.kind == TokenKind::CitationBadge {
        // Preserve sentence-ending pause if citation closes a sentence (e.g., "(Fig. 2).")
        if cfg.punctuation_pacing_enabled && token.punctuation == PunctuationKind::SentenceEnd {
            return (base * SENTENCE_END_MULTIPLIER).round() as u64;
        }
        return (base * 0.35).round().max(40.0) as u64;
    }
    if !cfg.punctuation_pacing_enabled {
        return base.round() as u64;
    }

    let punct_mult = match token.punctuation {
        PunctuationKind::SentenceEnd => SENTENCE_END_MULTIPLIER,
        PunctuationKind::ClauseBreak => CLAUSE_BREAK_MULTIPLIER,
        PunctuationKind::Comma => COMMA_MULTIPLIER,
        PunctuationKind::None => 1.0,
    };

    let length_mult = if token.char_len >= LONG_WORD_THRESHOLD {
        LONG_WORD_MULTIPLIER
    } else {
        1.0
    };

    (base * punct_mult * length_mult).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_delay_is_never_zero() {
        assert!(base_delay_ms(MAX_WPM) > 0);
        assert_eq!(base_delay_ms(60), 1000);
    }
}
