use serde::{Deserialize, Serialize};

use crate::tokenizer::{classify_punctuation, PunctuationKind, Token, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScientificConfig {
    pub filter_academic_noise: bool,
    pub phrase_chunking_enabled: bool,
    pub split_long_words_enabled: bool,
    pub long_word_split_threshold: usize,
}

impl Default for ScientificConfig {
    fn default() -> Self {
        Self {
            filter_academic_noise: false,
            phrase_chunking_enabled: false,
            split_long_words_enabled: false,
            long_word_split_threshold: 14,
        }
    }
}

const PHRASE_PAIRS: &[(&str, &str)] = &[
    ("in", "the"),
    ("in", "a"),
    ("of", "the"),
    ("of", "a"),
    ("to", "the"),
    ("to", "a"),
    ("on", "the"),
    ("for", "the"),
    ("at", "the"),
    ("by", "the"),
    ("as", "a"),
    ("as", "the"),
    ("is", "a"),
    ("is", "the"),
    ("with", "the"),
    ("from", "the"),
    ("and", "the"),
    ("due", "to"),
    ("such", "as"),
    ("into", "the"),
    ("than", "the"),
];

fn is_numeric_citation_span(s: &str) -> bool {
    let trimmed = s.trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':'));
    if !(trimmed.starts_with('[') && trimmed.ends_with(']')) {
        return false;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    !inner.is_empty()
        && inner
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | '–' | ' ' | ';'))
}

fn strip_attached_bracket_citations(s: &str) -> Option<String> {
    if !s.contains('[') || !s.contains(']') {
        return None;
    }
    let mut working = s.to_string();
    let mut trailing_punct = String::new();
    while let Some(last) = working.chars().last() {
        if matches!(last, '.' | ',' | ';' | ':') {
            trailing_punct.insert(0, last);
            working.pop();
        } else {
            break;
        }
    }

    let mut stripped_any = false;
    loop {
        if !working.ends_with(']') {
            break;
        }
        let Some(open_idx) = working.rfind('[') else {
            break;
        };
        let candidate = &working[open_idx..];
        if is_numeric_citation_span(candidate) {
            working.truncate(open_idx);
            stripped_any = true;
        } else {
            break;
        }
    }

    if !stripped_any {
        return None;
    }
    working.push_str(&trailing_punct);
    Some(working)
}

fn is_academic_paren_span(s: &str) -> bool {
    let trimmed = s.trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':'));
    if !(trimmed.starts_with('(') && trimmed.ends_with(')')) {
        return false;
    }
    let lower = trimmed.to_lowercase();
    lower.contains("et al.")
        || lower.starts_with("(fig.")
        || lower.starts_with("(figure ")
        || lower.starts_with("(figs.")
        || lower.starts_with("(table ")
        || lower.starts_with("(eq.")
        || lower.starts_with("(eqs.")
}

fn merge_academic_noise(tokens: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.kind != TokenKind::Word {
            out.push(tok.clone());
            i += 1;
            continue;
        }

        // Single-token bracket citation like [14] or [1-3]
        if is_numeric_citation_span(&tok.text) {
            let mut badge = tok.clone();
            badge.kind = TokenKind::CitationBadge;
            out.push(badge);
            i += 1;
            continue;
        }

        // Attached bracket reference suffix like `glaciers[1]` or `snow.[1][2]`
        if let Some(cleaned_word) = strip_attached_bracket_citations(&tok.text) {
            if !cleaned_word.is_empty() {
                let mut updated = tok.clone();
                updated.char_len = cleaned_word.chars().count();
                updated.punctuation = classify_punctuation(&cleaned_word);
                updated.text = cleaned_word;
                out.push(updated);
                i += 1;
                continue;
            }
        }

        // Multi-token bracket span like "[14," "15]" or paren span like "(Smith" "et" "al.," "2024)"
        let open_ch = tok.text.chars().next();
        if matches!(open_ch, Some('[') | Some('(')) {
            let close_ch = if open_ch == Some('[') { ']' } else { ')' };
            let mut end = i;
            let mut combined = tok.text.clone();
            let max_lookahead = (i + 6).min(tokens.len());
            while end + 1 < max_lookahead
                && !combined
                    .trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':'))
                    .ends_with(close_ch)
            {
                if tokens[end + 1].kind != TokenKind::Word
                    || tokens[end + 1].paragraph_idx != tok.paragraph_idx
                {
                    break;
                }
                end += 1;
                combined.push(' ');
                combined.push_str(&tokens[end].text);
            }

            if is_numeric_citation_span(&combined) || is_academic_paren_span(&combined) {
                let mut badge = tok.clone();
                badge.text = combined.clone();
                badge.char_len = combined.chars().count();
                badge.punctuation = classify_punctuation(&combined);
                badge.kind = TokenKind::CitationBadge;
                out.push(badge);
                i = end + 1;
                continue;
            }
        }

        out.push(tok.clone());
        i += 1;
    }

    out
}

fn is_vowel(c: char) -> bool {
    matches!(
        c.to_ascii_lowercase(),
        'a' | 'e' | 'i' | 'o' | 'u' | 'y'
    )
}

fn is_latex_or_code_token(s: &str) -> bool {
    s.starts_with('\\')
        || s.contains('{')
        || s.contains('}')
        || s.contains('_')
        || s.contains('^')
        || s.contains('$')
}

fn split_long_segment(seg: &str, max_len: usize) -> Vec<(String, bool)> {
    let chars: Vec<char> = seg.chars().collect();
    if chars.len() <= max_len {
        return vec![(seg.to_string(), false)];
    }

    let mut chunks = Vec::new();
    let mut start = 0;
    let target = (max_len - 2).clamp(6, 10);

    while start < chars.len() {
        let remaining = chars.len() - start;
        if remaining <= max_len {
            chunks.push((chars[start..].iter().collect(), false));
            break;
        }

        // Look for a clean vowel->consonant boundary near `target`
        let search_lo = (start + 4).min(chars.len() - 2);
        let search_hi = (start + max_len - 2).min(chars.len() - 2);
        let ideal = (start + target).min(search_hi);

        let mut split_at = ideal;
        let mut best_dist = usize::MAX;
        for pos in search_lo..=search_hi {
            if is_vowel(chars[pos - 1]) && !is_vowel(chars[pos]) {
                let dist = pos.abs_diff(ideal);
                if dist < best_dist {
                    best_dist = dist;
                    split_at = pos;
                }
            }
        }

        let mut piece: String = chars[start..split_at].iter().collect();
        let added_soft_hyphen = !piece.ends_with('-');
        if added_soft_hyphen {
            piece.push('-');
        }
        chunks.push((piece, added_soft_hyphen));
        start = split_at;
    }

    chunks
}

fn split_compound_words(tokens: Vec<Token>, threshold: usize) -> Vec<Token> {
    let limit = threshold.max(10);
    let mut out = Vec::with_capacity(tokens.len());

    for tok in tokens {
        if tok.kind != TokenKind::Word
            || tok.char_len < limit
            || is_latex_or_code_token(&tok.text)
        {
            out.push(tok);
            continue;
        }

        // First split on internal hyphens
        let raw_parts: Vec<String> = if tok.text.contains('-') {
            let parts: Vec<&str> = tok.text.split('-').filter(|p| !p.is_empty()).collect();
            if parts.len() > 1 {
                parts
                    .iter()
                    .enumerate()
                    .map(|(idx, p)| {
                        if idx + 1 < parts.len() {
                            format!("{p}-")
                        } else {
                            (*p).to_string()
                        }
                    })
                    .collect()
            } else {
                vec![tok.text.clone()]
            }
        } else {
            vec![tok.text.clone()]
        };

        let mut final_parts: Vec<(String, bool)> = Vec::new();
        for part in raw_parts {
            final_parts.extend(split_long_segment(&part, limit));
        }

        let total_parts = final_parts.len();
        for (idx, (piece, soft_hyphen)) in final_parts.into_iter().enumerate() {
            let is_last = idx + 1 == total_parts;
            let mut sub = tok.clone();
            sub.text = piece;
            sub.char_len = sub.text.chars().count();
            sub.punctuation = if is_last {
                tok.punctuation
            } else {
                PunctuationKind::None
            };
            sub.joined_next = !is_last;
            sub.soft_hyphen_split = soft_hyphen;
            out.push(sub);
        }
    }

    out
}

fn chunk_phrases(tokens: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        if i + 1 < tokens.len() {
            let a = &tokens[i];
            let b = &tokens[i + 1];
            if a.kind == TokenKind::Word
                && b.kind == TokenKind::Word
                && a.punctuation == PunctuationKind::None
                && !a.joined_next
                && !is_latex_or_code_token(&a.text)
                && !is_latex_or_code_token(&b.text)
                && a.sentence_idx == b.sentence_idx
                && a.paragraph_idx == b.paragraph_idx
            {
                let a_low = a.text.to_lowercase();
                let b_clean = b
                    .text
                    .trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?'))
                    .to_lowercase();
                if PHRASE_PAIRS.iter().any(|&(p1, p2)| p1 == a_low && p2 == b_clean) {
                    let mut merged = a.clone();
                    merged.text = format!("{} {}", a.text, b.text);
                    merged.char_len = merged.text.chars().count();
                    merged.punctuation = b.punctuation;
                    out.push(merged);
                    i += 2;
                    continue;
                }
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }

    out
}

pub fn apply_scientific_transforms(mut tokens: Vec<Token>, cfg: &ScientificConfig) -> Vec<Token> {
    if cfg.filter_academic_noise {
        tokens = merge_academic_noise(tokens);
    }
    if cfg.split_long_words_enabled {
        tokens = split_compound_words(tokens, cfg.long_word_split_threshold);
    }
    if cfg.phrase_chunking_enabled {
        tokens = chunk_phrases(tokens);
    }
    tokens
}
