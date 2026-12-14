use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrpParts {
    pub left: String,
    pub focal: String,
    pub right: String,
}

/// Computes the Optimal Recognition Point (0-based character index) for a word length.
/// Standard RSVP lookup table:
/// - len 1      -> 0
/// - len 2..=5  -> 1
/// - len 6..=9  -> 2
/// - len 10..=13 -> 3
/// - len 14+    -> 4
pub fn orp_char_index(char_len: usize) -> usize {
    match char_len {
        0 | 1 => 0,
        2..=5 => 1,
        6..=9 => 2,
        10..=13 => 3,
        _ => 4,
    }
}

/// Splits a word into `(left, focal, right)` at the ORP character boundary.
/// Safe for multi-byte Unicode strings.
pub fn split_orp(word: &str) -> OrpParts {
    let chars: Vec<char> = word.chars().collect();
    if chars.is_empty() {
        return OrpParts {
            left: String::new(),
            focal: String::new(),
            right: String::new(),
        };
    }

    let mut idx = orp_char_index(chars.len()).min(chars.len() - 1);
    // For multi-word phrase chunks (e.g. "in the"), never highlight a whitespace character
    if chars[idx].is_whitespace() {
        if idx + 1 < chars.len() && !chars[idx + 1].is_whitespace() {
            idx += 1;
        } else if idx > 0 && !chars[idx - 1].is_whitespace() {
            idx -= 1;
        }
    }
    let left: String = chars[..idx].iter().collect();
    let focal = chars[idx].to_string();
    let right: String = chars[idx + 1..].iter().collect();

    OrpParts { left, focal, right }
}
