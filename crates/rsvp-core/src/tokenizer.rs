use std::collections::HashMap;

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

const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "that", "with", "from", "this", "are", "was", "were", "have", "has",
    "had", "not", "but", "into", "over", "under", "across", "their", "these", "those", "such",
    "using", "used", "also", "more", "most", "some", "each", "many", "very", "than", "then",
    "when", "where", "which", "while", "about", "after", "before", "between", "through", "they",
    "them", "been", "being", "will", "would", "could", "should", "can", "may", "might",
];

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

fn is_table_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.matches('|').count() >= 2
}

fn extract_key_terms(words: &[String], max_terms: usize) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for raw in words {
        let cleaned: String = raw
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-')
            .collect::<String>()
            .to_lowercase();
        if cleaned.chars().count() < 5 || STOP_WORDS.contains(&cleaned.as_str()) {
            continue;
        }
        *counts.entry(cleaned).or_insert(0) += 1;
    }

    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.len().cmp(&a.0.len())).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(max_terms).map(|(w, _)| w).collect()
}

fn current_section_path(stack: &[(usize, String)]) -> Option<String> {
    if stack.is_empty() {
        None
    } else {
        Some(
            stack
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join(" > "),
        )
    }
}

/// Splits input text into structure-aware tokens tracking headings (`section_path`),
/// paragraph boundaries (`paragraph_idx`), sentence indices (`sentence_idx`),
/// quarantined math/table cards, and micro-summary section checkpoints.
pub fn tokenize(text: &str) -> Vec<Token> {
    let lines: Vec<&str> = text.lines().collect();
    let mut tokens = Vec::new();
    let mut heading_stack: Vec<(usize, String)> = Vec::new();
    let mut section_words: Vec<String> = Vec::new();
    let mut paragraph_idx: usize = 0;
    let mut sentence_idx: usize = 0;
    let mut in_paragraph = false;
    let mut sentence_has_tokens = false;

    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();

        if trimmed.is_empty() {
            if in_paragraph {
                paragraph_idx += 1;
                if sentence_has_tokens {
                    sentence_idx += 1;
                    sentence_has_tokens = false;
                }
                in_paragraph = false;
            }
            i += 1;
            continue;
        }

        // 1. Display math block: $$...$$, \[...\], or \begin{equation|align}...\end{...}
        if trimmed.starts_with("$$")
            || trimmed.starts_with("\\[")
            || trimmed.starts_with("\\begin{equation")
            || trimmed.starts_with("\\begin{align")
        {
            let mut block = Vec::new();
            let single_line_dollar =
                trimmed.starts_with("$$") && trimmed.len() > 4 && trimmed.ends_with("$$");
            let single_line_bracket =
                trimmed.starts_with("\\[") && trimmed.len() > 4 && trimmed.ends_with("\\]");

            if single_line_dollar {
                let inner = trimmed.trim_start_matches("$$").trim_end_matches("$$").trim();
                block.push(inner.to_string());
                i += 1;
            } else if single_line_bracket {
                let inner = trimmed.trim_start_matches("\\[").trim_end_matches("\\]").trim();
                block.push(inner.to_string());
                i += 1;
            } else {
                let end_marker = if trimmed.starts_with("$$") {
                    "$$"
                } else if trimmed.starts_with("\\[") {
                    "\\]"
                } else {
                    "\\end{"
                };
                block.push(trimmed.to_string());
                i += 1;
                while i < lines.len() {
                    let l = lines[i].trim();
                    block.push(l.to_string());
                    i += 1;
                    if l.contains(end_marker) {
                        break;
                    }
                }
            }

            let body = block.join("\n").trim().to_string();
            if !body.is_empty() {
                tokens.push(Token {
                    text: "[Math]".to_string(),
                    punctuation: PunctuationKind::SentenceEnd,
                    char_len: 6,
                    sentence_idx,
                    paragraph_idx,
                    section_path: current_section_path(&heading_stack),
                    kind: TokenKind::MathCard,
                    card_title: Some("Math Block".to_string()),
                    card_body: Some(body),
                });
                sentence_idx += 1;
                sentence_has_tokens = false;
            }
            continue;
        }

        // 2. Markdown pipe table block (>= 2 consecutive pipe lines)
        if is_table_line(trimmed) && i + 1 < lines.len() && is_table_line(lines[i + 1]) {
            let mut rows = Vec::new();
            while i < lines.len() && is_table_line(lines[i]) {
                rows.push(lines[i].trim().to_string());
                i += 1;
            }
            tokens.push(Token {
                text: "[Table]".to_string(),
                punctuation: PunctuationKind::SentenceEnd,
                char_len: 7,
                sentence_idx,
                paragraph_idx,
                section_path: current_section_path(&heading_stack),
                kind: TokenKind::TableCard,
                card_title: Some(format!("Table ({} rows)", rows.len().saturating_sub(1))),
                card_body: Some(rows.join("\n")),
            });
            sentence_idx += 1;
            sentence_has_tokens = false;
            continue;
        }

        // 3. Markdown heading -> emit micro-summary checkpoint for prior substantial section
        if let Some((level, title)) = parse_markdown_heading(trimmed) {
            if in_paragraph {
                paragraph_idx += 1;
                if sentence_has_tokens {
                    sentence_idx += 1;
                    sentence_has_tokens = false;
                }
                in_paragraph = false;
            }

            if !heading_stack.is_empty() && section_words.len() >= 10 {
                let completed_path = current_section_path(&heading_stack).unwrap_or_default();
                let key_terms = extract_key_terms(&section_words, 5);
                let recap = if key_terms.is_empty() {
                    format!("Completed {} words.", section_words.len())
                } else {
                    format!("Key terms: {}", key_terms.join(" · "))
                };
                tokens.push(Token {
                    text: "[Checkpoint]".to_string(),
                    punctuation: PunctuationKind::SentenceEnd,
                    char_len: 12,
                    sentence_idx,
                    paragraph_idx,
                    section_path: Some(completed_path.clone()),
                    kind: TokenKind::SectionCheckpoint,
                    card_title: Some(format!("Section Complete: {completed_path}")),
                    card_body: Some(recap),
                });
                sentence_idx += 1;
                paragraph_idx += 1;
            }
            section_words.clear();

            while heading_stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
                heading_stack.pop();
            }
            heading_stack.push((level, title));
            i += 1;
            continue;
        }

        // 4. Normal prose line
        let section_path = current_section_path(&heading_stack);
        in_paragraph = true;
        for raw in trimmed.split_whitespace() {
            let punctuation = classify_punctuation(raw);
            section_words.push(raw.to_string());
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
        i += 1;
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
