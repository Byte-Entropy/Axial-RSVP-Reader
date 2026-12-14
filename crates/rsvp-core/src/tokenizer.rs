use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PunctuationKind {
    None,
    Comma,
    ClauseBreak,
    SentenceEnd,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub text: String,
    pub punctuation: PunctuationKind,
    pub char_len: usize,
}

/// Splits input text on Unicode whitespace and classifies trailing punctuation.
pub fn tokenize(text: &str) -> Vec<Token> {
    text.split_whitespace()
        .map(|raw| {
            let trimmed_quotes = raw.trim_end_matches(|c| matches!(c, '"' | '\'' | ')' | ']' | '»' | '”' | '’'));
            let punctuation = match trimmed_quotes.chars().last() {
                Some('.' | '!' | '?' | '…') => PunctuationKind::SentenceEnd,
                Some(';' | ':') => PunctuationKind::ClauseBreak,
                Some(',' | '—' | '–') => PunctuationKind::Comma,
                _ => PunctuationKind::None,
            };
            Token {
                text: raw.to_string(),
                punctuation,
                char_len: raw.chars().count(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_closing_quotes_after_sentence_punctuation() {
        let tokens = tokenize(r#""Hello!" she said."#);
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0].punctuation, PunctuationKind::SentenceEnd);
        assert_eq!(tokens[2].punctuation, PunctuationKind::SentenceEnd);
    }
}
