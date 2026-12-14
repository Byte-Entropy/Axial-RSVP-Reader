use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::math::{
    render_display_latex_unicode, render_inline_latex_unicode, should_quarantine_inline_math,
};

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
    MediaCard,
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
    #[serde(default)]
    pub joined_next: bool,
    #[serde(default)]
    pub soft_hyphen_split: bool,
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

const DANGLING_HEADING_ENDINGS: &[&str] = &[
    "and", "or", "but", "of", "the", "in", "to", "for", "with", "a", "an", "by", "from", "as",
    "at", "on", "into",
];

fn is_bare_hash_line(trimmed: &str) -> bool {
    !trimmed.is_empty() && trimmed.chars().all(|c| c == '#')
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
    let rest = trimmed[level..].trim().trim_matches('*').trim();
    if rest.is_empty() {
        return None;
    }
    // Reject full body sentences, overly long lines, and fragmented trailing-conjunction headers
    if rest.chars().count() > 80 {
        return None;
    }
    if matches!(rest.chars().last(), Some('.' | '!' | '?')) {
        return None;
    }
    if let Some(last_word) = rest.split_whitespace().last() {
        let lw_clean = last_word.trim_matches(|c: char| !c.is_alphabetic());
        if !lw_clean.is_empty()
            && lw_clean.chars().all(|c| c.is_ascii_lowercase())
            && DANGLING_HEADING_ENDINGS.contains(&lw_clean)
        {
            return None;
        }
    }
    Some((level, rest.to_string()))
}

fn parse_media_marker_line(trimmed: &str) -> Option<(String, String)> {
    if let Some(inner) = trimmed
        .strip_prefix("[[MEDIA:")
        .and_then(|s| s.strip_suffix("]]"))
    {
        let mut parts = inner.splitn(3, '|');
        let kind_raw = parts.next()?.trim().to_ascii_lowercase();
        let url = parts.next()?.trim();
        let caption = parts.next().unwrap_or("").trim();
        if url.is_empty() {
            return None;
        }
        let title = match kind_raw.as_str() {
            "video" => "Video",
            "embed" => "Embed",
            _ => "Image",
        };
        let body = if caption.is_empty() {
            url.to_string()
        } else {
            format!("{url}\n{caption}")
        };
        return Some((title.to_string(), body));
    }

    // Standalone Markdown image: ![alt](https://...)
    if let Some(rest) = trimmed.strip_prefix("![") {
        if let Some(close_alt) = rest.find("](") {
            let alt = rest[..close_alt].trim();
            let after = &rest[close_alt + 2..];
            if let Some(close_url) = after.find(')') {
                let url = after[..close_url].trim();
                if (url.starts_with("https://") || url.starts_with("http://"))
                    && after[close_url + 1..].trim().is_empty()
                {
                    let body = if alt.is_empty() {
                        url.to_string()
                    } else {
                        format!("{url}\n{alt}")
                    };
                    return Some(("Image".to_string(), body));
                }
            }
        }
    }

    None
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

enum InlineSegment<'a> {
    Prose(&'a str),
    MathCard(&'a str),
    InlineMath(String),
}

/// Splits a prose line around embedded `$$...$$`, `\[...\]`, `\\[...\\]`, `\(...\)`,
/// `\\(...\\)`, and inline `$...$` math spans.
/// Short inline expressions (<= 20 rendered chars) are rendered to crisp Unicode tokens;
/// long/complex inline expressions and all display blocks become MathCards.
fn split_inline_math_segments(line: &str) -> Vec<InlineSegment<'_>> {
    let mut segments = Vec::new();
    let mut rest = line;

    while !rest.is_empty() {
        let next_dd = rest.find("$$");
        let next_dbl_br = rest.find("\\\\[");
        let next_br = rest.find("\\[");
        let next_dbl_pr = rest.find("\\\\(");
        let next_pr = rest.find("\\(");
        let next_sd = find_single_dollar_open(rest);

        // Pick earliest delimiter (on tie, prefer longer delimiter like \\( over \()
        let mut earliest: Option<(usize, &str, &str, bool)> = None;
        for cand in [
            next_dd.map(|p| (p, "$$", "$$", true)),
            next_dbl_br.map(|p| (p, "\\\\[", "\\\\]", true)),
            next_br.map(|p| (p, "\\[", "\\]", true)),
            next_dbl_pr.map(|p| (p, "\\\\(", "\\\\)", false)),
            next_pr.map(|p| (p, "\\(", "\\)", false)),
            next_sd.map(|p| (p, "$", "$", false)),
        ]
        .into_iter()
        .flatten()
        {
            if earliest.is_none_or(|e| cand.0 < e.0 || (cand.0 == e.0 && cand.1.len() > e.1.len()))
            {
                earliest = Some(cand);
            }
        }

        let Some((open_pos, open_delim, close_delim, always_card)) = earliest else {
            segments.push(InlineSegment::Prose(rest));
            break;
        };

        let after_open = &rest[open_pos + open_delim.len()..];
        let close_rel = if open_delim == "$" {
            find_single_dollar_close(after_open)
        } else {
            after_open.find(close_delim)
        };

        let Some(close_rel) = close_rel else {
            segments.push(InlineSegment::Prose(rest));
            break;
        };

        let mut prose_before = &rest[..open_pos];
        let mut attached_prefix: Option<char> = None;

        let math_body = after_open[..close_rel].trim();
        let mut after_close = &after_open[close_rel + close_delim.len()..];
        let is_card = always_card || should_quarantine_inline_math(math_body);

        // Attach immediately preceding '(' or '[' to inline math (e.g. `(\(50\text{–}400\))` -> `(50–400)`)
        if !is_card && !math_body.is_empty() {
            if let Some(last_ch) = prose_before.chars().last() {
                if matches!(last_ch, '(' | '[') {
                    attached_prefix = Some(last_ch);
                    prose_before = &prose_before[..prose_before.len() - last_ch.len_utf8()];
                }
            }
        }

        if !prose_before.is_empty() {
            segments.push(InlineSegment::Prose(prose_before));
        }

        if !math_body.is_empty() {
            if is_card {
                segments.push(InlineSegment::MathCard(math_body));
            } else {
                let mut rendered = String::new();
                if let Some(prefix) = attached_prefix {
                    rendered.push(prefix);
                }
                rendered.push_str(&render_inline_latex_unicode(math_body));
                // Attach immediate trailing punctuation (e.g. `$\alpha$,` -> `α,`)
                let punct_len = after_close
                    .chars()
                    .take_while(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']'))
                    .map(char::len_utf8)
                    .sum::<usize>();
                if punct_len > 0 {
                    rendered.push_str(&after_close[..punct_len]);
                    after_close = &after_close[punct_len..];
                }
                segments.push(InlineSegment::InlineMath(rendered));
            }
        }
        rest = after_close;
    }

    segments
}

fn find_single_dollar_open(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            let prev_backslash = i > 0 && bytes[i - 1] == b'\\';
            let next_dollar = i + 1 < bytes.len() && bytes[i + 1] == b'$';
            let next_space = i + 1 < bytes.len() && bytes[i + 1].is_ascii_whitespace();
            if !prev_backslash && !next_dollar && !next_space {
                return Some(i);
            }
            if next_dollar {
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    None
}

fn find_single_dollar_close(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            let prev_backslash = i > 0 && bytes[i - 1] == b'\\';
            let prev_space = i > 0 && bytes[i - 1].is_ascii_whitespace();
            if !prev_backslash && !prev_space && i > 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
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

        if trimmed.is_empty() || is_bare_hash_line(trimmed) {
            if trimmed.is_empty() && in_paragraph {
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

        // 0. Media card marker: [[MEDIA:image|url|caption]] or standalone Markdown image ![alt](http...)
        if let Some((title, body)) = parse_media_marker_line(trimmed) {
            tokens.push(Token {
                text: format!("[{title}]"),
                punctuation: PunctuationKind::SentenceEnd,
                char_len: title.len() + 2,
                sentence_idx,
                paragraph_idx,
                section_path: current_section_path(&heading_stack),
                kind: TokenKind::MediaCard,
                card_title: Some(title),
                card_body: Some(body),
                joined_next: false,
                soft_hyphen_split: false,
            });
            sentence_has_tokens = true;
            in_paragraph = true;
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

            let body = render_display_latex_unicode(&block.join("\n"));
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
                    joined_next: false,
                    soft_hyphen_split: false,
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
                joined_next: false,
                soft_hyphen_split: false,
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
                    joined_next: false,
                    soft_hyphen_split: false,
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

        // 4. Normal prose line (strip any rejected leading #, Markdown bullet, and inline bold ** / __)
        let section_path = current_section_path(&heading_stack);
        in_paragraph = true;
        let without_hashes = trimmed.trim_start_matches('#').trim();
        let prose_line = without_hashes
            .strip_prefix("* ")
            .or_else(|| without_hashes.strip_prefix("- "))
            .or_else(|| without_hashes.strip_prefix("• "))
            .unwrap_or(without_hashes);
        for seg in split_inline_math_segments(prose_line) {
            match seg {
                InlineSegment::MathCard(math_body) => {
                    let rendered_card = render_display_latex_unicode(math_body);
                    tokens.push(Token {
                        text: "[Math]".to_string(),
                        punctuation: PunctuationKind::None,
                        char_len: 6,
                        sentence_idx,
                        paragraph_idx,
                        section_path: section_path.clone(),
                        kind: TokenKind::MathCard,
                        card_title: Some("Math Block".to_string()),
                        card_body: Some(rendered_card),
                        joined_next: false,
                        soft_hyphen_split: false,
                    });
                }
                InlineSegment::InlineMath(rendered) => {
                    let punctuation = classify_punctuation(&rendered);
                    let char_len = rendered.chars().count();
                    section_words.push(rendered.clone());
                    tokens.push(Token {
                        text: rendered,
                        punctuation,
                        char_len,
                        sentence_idx,
                        paragraph_idx,
                        section_path: section_path.clone(),
                        kind: TokenKind::Word,
                        card_title: None,
                        card_body: None,
                        joined_next: false,
                        soft_hyphen_split: false,
                    });
                    sentence_has_tokens = true;
                    if punctuation == PunctuationKind::SentenceEnd {
                        sentence_idx += 1;
                        sentence_has_tokens = false;
                    }
                }
                InlineSegment::Prose(prose) => {
                    for raw in prose.split_whitespace() {
                        let cleaned = raw.replace("**", "").replace("__", "");
                        let cleaned = cleaned.trim();
                        if cleaned.is_empty() || cleaned == "*" || cleaned == "•" {
                            continue;
                        }
                        let punctuation = classify_punctuation(cleaned);
                        section_words.push(cleaned.to_string());
                        tokens.push(Token {
                            text: cleaned.to_string(),
                            punctuation,
                            char_len: cleaned.chars().count(),
                            sentence_idx,
                            paragraph_idx,
                            section_path: section_path.clone(),
                            kind: TokenKind::Word,
                            card_title: None,
                            card_body: None,
                            joined_next: false,
                            soft_hyphen_split: false,
                        });
                        sentence_has_tokens = true;
                        if punctuation == PunctuationKind::SentenceEnd {
                            sentence_idx += 1;
                            sentence_has_tokens = false;
                        }
                    }
                }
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
