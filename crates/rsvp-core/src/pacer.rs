use serde::{Deserialize, Serialize};

pub const MIN_WPM: u32 = 50;
pub const MAX_WPM: u32 = 1500;
pub const DEFAULT_WPM: u32 = 260;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_delay_is_never_zero() {
        assert!(base_delay_ms(MAX_WPM) > 0);
        assert_eq!(base_delay_ms(60), 1000);
    }
}
