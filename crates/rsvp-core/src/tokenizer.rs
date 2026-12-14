use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PunctuationKind {
    None,
    Comma,
    ClauseBreak,
    SentenceEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    #[default]
    Word,
    CitationBadge,
    MathCard,
    TableCard,
    SectionCheckpoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub text: String,
    pub punctuation: PunctuationKind,
    pub char_len: usize,
    pub sentence_idx: usize,
    pub paragraph_idx: usize,
    pub section_path: Option<String>,
    pub kind: TokenKind,
    pub card_title: Option<String>,
    pub card_body: Option<String>,
}

pub fn classify_punctuation(raw: &str) -> PunctuationKind {
    let trimmed_quotes =
        raw.trim_end_matches(|c| matches!(c, '"' | '\'' | ')' | ']' | '»' | '”' | '’'));
    match trimmed_quotes.chars().last() {
        Some('.' | '!' | '?' | '…') => PunctuationKind::SentenceEnd,
        Some(';' | ':') => PunctuationKind::ClauseBreak,
        Some(',' | '—' | '–') => PunctuationKind::Comma,
        _ => PunctuationKind::None,
    }
}

fn parse_markdown_heading(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim();
    if !trimmed.starts_with('#') {
        return None;
    }
    let level = trimmed.chars().take_while(|&c| c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = trimmed[level..].trim();
    if rest.is_empty() {
        return None;
    }
    Some((level, rest.to_string()))
}

/// Splits input text into structure-aware tokens tracking headings (`section_path`),
/// paragraph boundaries (`paragraph_idx`), and sentence indices (`sentence_idx`).
pub fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut heading_stack: Vec<(usize, String)> = Vec::new();
    let mut paragraph_idx: usize = 0;
    let mut sentence_idx: usize = 0;
    let mut in_paragraph = false;
    let mut sentence_has_tokens = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if in_paragraph {
                paragraph_idx += 1;
                if sentence_has_tokens {
                    sentence_idx += 1;
                    sentence_has_tokens = false;
                }
                in_paragraph = false;
            }
            continue;
        }

        if let Some((level, title)) = parse_markdown_heading(trimmed) {
            if in_paragraph {
                paragraph_idx += 1;
                if sentence_has_tokens {
                    sentence_idx += 1;
                    sentence_has_tokens = false;
                }
                in_paragraph = false;
            }
            while heading_stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
                heading_stack.pop();
            }
            heading_stack.push((level, title));
            continue;
        }

        let section_path = if heading_stack.is_empty() {
            None
        } else {
            Some(
                heading_stack
                    .iter()
                    .map(|(_, t)| t.as_str())
                    .collect::<Vec<_>>()
                    .join(" > "),
            )
        };

        in_paragraph = true;
        for raw in trimmed.split_whitespace() {
            let punctuation = classify_punctuation(raw);
            tokens.push(Token {
                text: raw.to_string(),
                punctuation,
                char_len: raw.chars().count(),
                sentence_idx,
                paragraph_idx,
                section_path: section_path.clone(),
                kind: TokenKind::Word,
                card_title: None,
                card_body: None,
            });
            sentence_has_tokens = true;
            if punctuation == PunctuationKind::SentenceEnd {
                sentence_idx += 1;
                sentence_has_tokens = false;
            }
        }
    }

    tokens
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
        assert_eq!(tokens[0].sentence_idx, 0);
        assert_eq!(tokens[1].sentence_idx, 1);
    }
}
