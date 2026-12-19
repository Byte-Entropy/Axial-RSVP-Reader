use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedDocument {
    pub title: Option<String>,
    pub format: String,
    pub text: String,
    #[serde(default)]
    pub detected_arxiv_id: Option<String>,
}

/// Parses a local file into clean Markdown-structured prose suitable for RSVP streaming.
pub fn parse_file(filename: &str, bytes: &[u8]) -> Result<ParsedDocument, String> {
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "txt" | "" => {
            let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
            Ok(ParsedDocument {
                title: Some(filename.to_string()),
                format: "txt".to_string(),
                text,
                detected_arxiv_id: None,
            })
        }
        "md" | "markdown" => {
            let raw = String::from_utf8_lossy(bytes);
            Ok(parse_markdown(&raw))
        }
        "tex" | "latex" => {
            let raw = String::from_utf8_lossy(bytes);
            Ok(parse_latex(&raw))
        }
        "html" | "htm" => {
            let raw = String::from_utf8_lossy(bytes);
            Ok(parse_html(&raw))
        }
        "mhtml" | "mht" => {
            let raw = String::from_utf8_lossy(bytes);
            let html = extract_html_from_mhtml(&raw);
            let mut doc = parse_html(&html);
            doc.format = "mhtml".to_string();
            Ok(doc)
        }
        "epub" => parse_epub(bytes),
        "docx" => parse_docx(bytes),
        "rtf" => {
            let raw = String::from_utf8_lossy(bytes);
            Ok(parse_rtf(&raw))
        }
        "pdf" => parse_pdf(filename, bytes),
        "mobi" | "azw" | "azw3" => parse_mobi(bytes),
        other => Err(format!("Unsupported file format '.{other}'")),
    }
}

pub fn parse_markdown(raw: &str) -> ParsedDocument {
    let normalized = raw.replace("\r\n", "\n");
    let mut out = Vec::new();
    let mut title = None;
    let mut in_math = false;
    let mut in_code = false;

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if trimmed.starts_with("$$") {
            out.push(trimmed.to_string());
            if !(trimmed.len() > 4 && trimmed.ends_with("$$")) {
                in_math = !in_math;
            }
            continue;
        }
        if in_math || (trimmed.starts_with('|') && trimmed.matches('|').count() >= 2) {
            out.push(trimmed.to_string());
            continue;
        }
        if trimmed.starts_with('#') {
            if title.is_none() {
                title = Some(trimmed.trim_start_matches('#').trim().to_string());
            }
            out.push(trimmed.to_string());
            continue;
        }
        out.push(strip_markdown_inline(line));
    }

    ParsedDocument {
        title,
        format: "markdown".to_string(),
        text: out.join("\n"),
        detected_arxiv_id: None,
    }
}

fn strip_markdown_inline(line: &str) -> String {
    let mut s = line.to_string();
    // Strip images ![alt](url) -> alt and links [text](url) -> text
    while let Some(open_b) = s.find('[') {
        let is_img = open_b > 0 && s.as_bytes()[open_b - 1] == b'!';
        let rest = &s[open_b + 1..];
        if let Some(close_b) = rest.find("](") {
            let after_mid = &rest[close_b + 2..];
            if let Some(close_p) = after_mid.find(')') {
                let start = if is_img { open_b - 1 } else { open_b };
                let end = open_b + 1 + close_b + 2 + close_p + 1;
                let replacement = if is_img {
                    String::new()
                } else {
                    rest[..close_b].to_string()
                };
                s.replace_range(start..end, &replacement);
                continue;
            }
        }
        break;
    }
    s = s
        .replace("**", "")
        .replace("__", "")
        .replace('`', "");
    // Strip leading blockquote/bullet markers
    let trimmed = s.trim_start();
    if let Some(stripped) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("> "))
    {
        return stripped.to_string();
    }
    s
}

pub fn parse_latex(raw: &str) -> ParsedDocument {
    let normalized = raw.replace("\r\n", "\n");
    let title = extract_latex_arg(&normalized, "\\title");
    let macros = extract_latex_newcommands(&normalized);

    // Slice from \begin{document} to \end{document} if present
    let body_raw = if let Some(start) = normalized.find("\\begin{document}") {
        let after = &normalized[start + "\\begin{document}".len()..];
        if let Some(end) = after.find("\\end{document}") {
            &after[..end]
        } else {
            after
        }
    } else {
        normalized.as_str()
    };

    let mut body = body_raw.to_string();
    for (macro_name, expansion) in &macros {
        body = body.replace(macro_name, expansion);
    }

    let mut out = Vec::new();
    let mut in_math_env = false;

    for raw_line in body.lines() {
        // Strip unescaped % comments
        let line = strip_latex_comment(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }
        if trimmed.starts_with("\\begin{equation") || trimmed.starts_with("\\begin{align") {
            in_math_env = true;
            out.push(trimmed.to_string());
            continue;
        }
        if in_math_env {
            out.push(trimmed.to_string());
            if trimmed.starts_with("\\end{equation") || trimmed.starts_with("\\end{align") {
                in_math_env = false;
            }
            continue;
        }
        if let Some(sec) = extract_latex_arg(trimmed, "\\section") {
            out.push(format!("# {sec}"));
            continue;
        }
        if let Some(sub) = extract_latex_arg(trimmed, "\\subsection") {
            out.push(format!("## {sub}"));
            continue;
        }
        if let Some(subsub) = extract_latex_arg(trimmed, "\\subsubsection") {
            out.push(format!("### {subsub}"));
            continue;
        }
        if trimmed.starts_with("\\maketitle")
            || trimmed.starts_with("\\tableofcontents")
            || trimmed.starts_with("\\label{")
            || trimmed.starts_with("\\bibliography")
        {
            continue;
        }

        let cleaned = clean_latex_inline(trimmed);
        if !cleaned.is_empty() {
            out.push(cleaned);
        }
    }

    ParsedDocument {
        title,
        format: "latex".to_string(),
        text: out.join("\n"),
        detected_arxiv_id: None,
    }
}

fn extract_latex_newcommands(text: &str) -> Vec<(String, String)> {
    let mut macros = Vec::new();
    let mut search_from = 0;
    while let Some(rel) = text[search_from..].find("\\newcommand") {
        let pos = search_from + rel + "\\newcommand".len();
        let rest = &text[pos..];
        if let Some(open1) = rest.find('{') {
            if let Some(close1) = rest[open1 + 1..].find('}') {
                let name = rest[open1 + 1..open1 + 1 + close1].trim().to_string();
                let after_name = &rest[open1 + 1 + close1 + 1..].trim_start();
                // Only expand 0-arg macros (skip [1], [2] parameterized macros)
                if after_name.starts_with('{') {
                    let mut depth = 0usize;
                    let mut end_idx = None;
                    for (idx, ch) in after_name.char_indices() {
                        match ch {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    end_idx = Some(idx);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(end) = end_idx {
                        let expansion = after_name[1..end].to_string();
                        if name.starts_with('\\') && name.len() > 1 {
                            macros.push((name, expansion));
                        }
                    }
                }
            }
        }
        search_from = pos;
    }
    macros
}

fn strip_latex_comment(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut prev_backslash = false;
    for ch in line.chars() {
        if ch == '%' && !prev_backslash {
            break;
        }
        out.push(ch);
        prev_backslash = ch == '\\' && !prev_backslash;
    }
    out
}

fn extract_latex_arg(text: &str, cmd: &str) -> Option<String> {
    let pos = text.find(cmd)?;
    let rest = &text[pos + cmd.len()..];
    let rest = rest.strip_prefix('*').unwrap_or(rest);
    let open = rest.find('{')?;
    let after = &rest[open + 1..];
    let mut depth = 1usize;
    for (idx, ch) in after.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(after[..idx].trim().to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn clean_latex_inline(line: &str) -> String {
    let mut s = line.to_string();
    // Replace \cite{foo} -> [foo]
    for cite_cmd in ["\\citep", "\\citet", "\\cite"] {
        while let Some(pos) = s.find(cite_cmd) {
            let rest = &s[pos + cite_cmd.len()..];
            if let Some(open) = rest.find('{') {
                if let Some(close) = rest[open + 1..].find('}') {
                    let key = rest[open + 1..open + 1 + close].to_string();
                    let end = pos + cite_cmd.len() + open + 1 + close + 1;
                    s.replace_range(pos..end, &format!("[{key}]"));
                    continue;
                }
            }
            break;
        }
    }
    // Unwrap common formatting commands \textbf{x}, \emph{x}, \textit{x}, \texttt{x}
    for cmd in ["\\textbf", "\\textit", "\\emph", "\\texttt", "\\underline"] {
        while let Some(pos) = s.find(cmd) {
            let rest = &s[pos + cmd.len()..];
            if let Some(open) = rest.find('{') {
                if let Some(close) = rest[open + 1..].find('}') {
                    let inner = rest[open + 1..open + 1 + close].to_string();
                    let end = pos + cmd.len() + open + 1 + close + 1;
                    s.replace_range(pos..end, &inner);
                    continue;
                }
            }
            break;
        }
    }
    s.replace("~", " ").replace("\\&", "&").replace("\\%", "%")
}

/// Extracts main article prose from HTML using Readability-style layout de-noising:
/// prefers `<article>` / `<main>` when present and strips nav, header, footer, aside, script, style.
pub fn parse_html(raw: &str) -> ParsedDocument {
    parse_html_with_base(raw, None)
}

pub fn parse_html_with_base(raw: &str, base_url: Option<&str>) -> ParsedDocument {
    let title = extract_tag_inner_ci(raw, "title").map(|t| decode_html_entities(t.trim()));

    // Prefer <article> or <main> if present and substantial
    let focused = extract_tag_inner_ci(raw, "article")
        .filter(|s| s.len() > 40)
        .or_else(|| extract_tag_inner_ci(raw, "main").filter(|s| s.len() > 40))
        .or_else(|| extract_tag_inner_ci(raw, "body"))
        .unwrap_or_else(|| raw.to_string());

    let mut cleaned = focused;
    for noise_tag in ["script", "style", "noscript", "nav", "header", "footer", "aside", "svg"] {
        cleaned = strip_tag_blocks_ci(&cleaned, noise_tag);
    }
    cleaned = strip_wiki_html_noise(&cleaned);
    cleaned = replace_html_math_elements(&cleaned);

    // Convert headings and block tags to newline/markdown markers before stripping tags
    let mut text = String::with_capacity(cleaned.len());
    let bytes = cleaned.as_bytes();
    let mut i = 0;
    let mut table_cell_depth: usize = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(end_rel) = find_html_tag_end(&cleaned[i..]) {
                let tag_raw = &cleaned[i + 1..i + end_rel];
                let tag_lower = tag_raw.trim().to_ascii_lowercase();
                let tag_name = tag_lower
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("");
                let is_closing = tag_lower.starts_with('/');

                if !is_closing {
                    match tag_name {
                        "h1" => text.push_str("\n\n# "),
                        "h2" => text.push_str("\n\n## "),
                        "h3" => text.push_str("\n\n### "),
                        "h4" => text.push_str("\n\n#### "),
                        "p" | "div" | "section" | "li" | "blockquote" => {
                            if table_cell_depth > 0 {
                                text.push(' ');
                            } else {
                                text.push_str("\n\n");
                            }
                        }
                        "br" => {
                            if table_cell_depth > 0 {
                                text.push(' ');
                            } else {
                                text.push('\n');
                            }
                        }
                        "tr" => text.push_str("\n| "),
                        "td" | "th" => {
                            table_cell_depth = table_cell_depth.saturating_add(1);
                        }
                        "img" if table_cell_depth == 0 => {
                            if let Some(marker) = extract_img_media_marker(tag_raw, base_url) {
                                text.push_str(&format!("\n\n{marker}\n\n"));
                            }
                        }
                        "video" | "source" if table_cell_depth == 0 => {
                            if let Some(marker) = extract_video_media_marker(tag_raw, base_url) {
                                text.push_str(&format!("\n\n{marker}\n\n"));
                            }
                        }
                        "iframe" if table_cell_depth == 0 => {
                            if let Some(marker) = extract_iframe_media_marker(tag_raw, base_url) {
                                text.push_str(&format!("\n\n{marker}\n\n"));
                            }
                        }
                        _ => {}
                    }
                } else {
                    match tag_name {
                        "h1" | "h2" | "h3" | "h4" => text.push('\n'),
                        "p" | "div" | "li" => {
                            if table_cell_depth > 0 {
                                text.push(' ');
                            } else {
                                text.push('\n');
                            }
                        }
                        "td" | "th" => {
                            table_cell_depth = table_cell_depth.saturating_sub(1);
                            text.push_str(" | ");
                        }
                        "table" => {
                            table_cell_depth = 0;
                            text.push_str("\n\n");
                        }
                        _ => {}
                    }
                }
                i += end_rel + 1;
                continue;
            }
        }
        let ch = cleaned[i..].chars().next().unwrap();
        text.push(ch);
        i += ch.len_utf8();
    }

    let decoded = decode_html_entities(&text);
    let collapsed_lines: Vec<String> = decoded
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| {
            if l.is_empty() {
                return true;
            }
            // Drop bare '#' lines and orphan pipe-only lines ('|', '| |')
            if l.chars().all(|c| c == '#') {
                return false;
            }
            if l.chars().all(|c| c == '|' || c.is_whitespace()) {
                return false;
            }
            true
        })
        .collect();

    // Trim trailing Wikipedia/article bibliography sections (See also, References, External links, etc.)
    let total_non_empty = collapsed_lines.iter().filter(|l| !l.is_empty()).count();
    let mut final_lines = Vec::new();
    let mut prev_blank = true;
    let mut seen_non_empty = 0usize;
    for l in collapsed_lines {
        if l.is_empty() {
            if !prev_blank {
                final_lines.push(String::new());
            }
            prev_blank = true;
        } else {
            seen_non_empty += 1;
            if total_non_empty >= 8 && seen_non_empty * 2 >= total_non_empty && is_trailing_wiki_footer_heading(&l) {
                break;
            }
            final_lines.push(l);
            prev_blank = false;
        }
    }

    ParsedDocument {
        title,
        format: "html".to_string(),
        text: final_lines.join("\n").trim().to_string(),
        detected_arxiv_id: None,
    }
}

fn extract_tag_inner_ci(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let start_tag = lower.find(&open_pat)?;
    let after_open = lower[start_tag..].find('>')? + start_tag + 1;
    let end_tag = lower[after_open..].find(&close_pat)? + after_open;
    Some(html[after_open..end_tag].to_string())
}

/// Finds the closing `>` of an HTML tag starting at `s[0] == '<'`,
/// skipping over single-quoted and double-quoted attribute values so `>` inside
/// attributes like Wikipedia's `data-mw='...<math>...</math>...'` never breaks parsing.
fn find_html_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some(i),
                _ => {}
            },
        }
        i += 1;
    }
    None
}

/// Replaces `<math>...</math>` (MathML, as used on Wikipedia & arXiv HTML5) with clean
/// LaTeX extracted from `<annotation encoding="application/x-tex">` or `alttext="..."`.
/// Display/complex equations become `$$...$$` (MathCard); short inline math becomes `\(...\)`.
fn replace_html_math_elements(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0;

    while cursor < html.len() {
        let Some(rel) = lower[cursor..].find("<math") else {
            out.push_str(&html[cursor..]);
            break;
        };
        let start = cursor + rel;
        let after_tag = start + 5;
        if let Some(next_ch) = lower[after_tag..].chars().next() {
            if next_ch.is_alphanumeric() {
                out.push_str(&html[cursor..after_tag]);
                cursor = after_tag;
                continue;
            }
        }
        let Some(open_end_rel) = find_html_tag_end(&html[start..]) else {
            out.push_str(&html[cursor..]);
            break;
        };
        let open_end = start + open_end_rel + 1;
        let Some(close_rel) = lower[open_end..].find("</math>") else {
            out.push_str(&html[cursor..]);
            break;
        };
        let close_end = open_end + close_rel + "</math>".len();

        let open_tag = &html[start..open_end];
        let inner = &html[open_end..open_end + close_rel];

        let tex = extract_mathml_tex_annotation(inner)
            .or_else(|| extract_html_attr(open_tag, "alttext"))
            .map(|t| decode_html_entities(&t));

        out.push_str(&html[cursor..start]);
        if let Some(raw_tex) = tex {
            let trimmed = raw_tex.trim();
            let clean_tex = if trimmed.starts_with("{\\displaystyle") && trimmed.ends_with('}') {
                trimmed["{\\displaystyle".len()..trimmed.len() - 1]
                    .trim()
                    .to_string()
            } else {
                trimmed
                    .trim_start_matches("\\displaystyle")
                    .trim()
                    .to_string()
            };

            if !clean_tex.is_empty() {
                let is_block = open_tag.to_ascii_lowercase().contains("display=\"block\"")
                    || open_tag.to_ascii_lowercase().contains("display='block'")
                    || clean_tex.contains("\\frac")
                    || clean_tex.contains("\\int")
                    || clean_tex.contains("\\sum")
                    || clean_tex.contains("\\begin")
                    || clean_tex.chars().count() > 24;
                if is_block {
                    out.push_str(&format!("\n\n$${clean_tex}$$\n\n"));
                } else {
                    out.push_str(&format!(" \\({clean_tex}\\) "));
                }
            }
        }
        cursor = close_end;
    }

    out
}

fn extract_mathml_tex_annotation(inner: &str) -> Option<String> {
    let lower = inner.to_ascii_lowercase();
    let mut search = 0;
    while let Some(rel) = lower[search..].find("<annotation") {
        let start = search + rel;
        let open_end = start + find_html_tag_end(&inner[start..])? + 1;
        let close_rel = lower[open_end..].find("</annotation>")?;
        let tag_header = &lower[start..open_end];
        if tag_header.contains("tex") || !tag_header.contains("encoding") {
            return Some(inner[open_end..open_end + close_rel].to_string());
        }
        search = open_end + close_rel + "</annotation>".len();
    }
    None
}

fn extract_html_attr(tag: &str, attr_name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let pat = format!("{attr_name}=");
    let pos = lower.find(&pat)?;
    let rest = tag[pos + pat.len()..].trim_start();
    let mut chars = rest.chars();
    let quote = chars.next()?;
    if quote == '"' || quote == '\'' {
        let after = &rest[1..];
        let end = after.find(quote)?;
        return Some(after[..end].to_string());
    }
    None
}

fn resolve_media_url(raw_src: &str, base_url: Option<&str>) -> Option<String> {
    let src = decode_html_entities(raw_src.trim());
    if src.is_empty() || src.starts_with("data:") || src.starts_with("javascript:") {
        return None;
    }
    if src.starts_with("https://") || src.starts_with("http://") {
        return Some(src);
    }
    if src.starts_with("//") {
        return Some(format!("https:{src}"));
    }
    if let Some(base) = base_url {
        if let Some(scheme_end) = base.find("://") {
            let after_scheme = &base[scheme_end + 3..];
            let host_end = after_scheme.find('/').unwrap_or(after_scheme.len());
            let origin = &base[..scheme_end + 3 + host_end];
            if src.starts_with('/') {
                return Some(format!("{origin}{src}"));
            }
            let dir = base.rsplit_once('/').map(|(d, _)| d).unwrap_or(origin);
            return Some(format!("{dir}/{src}"));
        }
    }
    None
}

fn sanitize_media_caption(s: &str) -> String {
    decode_html_entities(s)
        .replace(['\n', '\r', '|'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_img_media_marker(tag_raw: &str, base_url: Option<&str>) -> Option<String> {
    let raw_src = extract_html_attr(tag_raw, "src")
        .or_else(|| extract_html_attr(tag_raw, "data-src"))?;
    let url = resolve_media_url(&raw_src, base_url)?;
    let lower_url = url.to_ascii_lowercase();
    // Skip tiny UI icons, math fallback SVGs, and tracking pixels
    if lower_url.contains("spacer.")
        || lower_url.contains("pixel.")
        || lower_url.contains("wikimedia.org/api/rest_v1/media/math")
        || lower_url.ends_with(".svg")
    {
        return None;
    }
    for dim_attr in ["width", "height"] {
        if let Some(val) = extract_html_attr(tag_raw, dim_attr) {
            if let Ok(px) = val.trim().trim_end_matches("px").parse::<u32>() {
                if px > 0 && px < 48 {
                    return None;
                }
            }
        }
    }
    let alt = extract_html_attr(tag_raw, "alt")
        .map(|a| sanitize_media_caption(&a))
        .unwrap_or_default();
    Some(format!("[[MEDIA:image|{url}|{alt}]]"))
}

fn extract_video_media_marker(tag_raw: &str, base_url: Option<&str>) -> Option<String> {
    let raw_src = extract_html_attr(tag_raw, "src")?;
    let url = resolve_media_url(&raw_src, base_url)?;
    let lower = url.to_ascii_lowercase();
    if !(lower.contains(".mp4")
        || lower.contains(".webm")
        || lower.contains(".ogv")
        || lower.contains(".ogg")
        || lower.contains("video"))
    {
        return None;
    }
    let title = extract_html_attr(tag_raw, "title")
        .map(|t| sanitize_media_caption(&t))
        .unwrap_or_default();
    Some(format!("[[MEDIA:video|{url}|{title}]]"))
}

fn extract_iframe_media_marker(tag_raw: &str, base_url: Option<&str>) -> Option<String> {
    let raw_src = extract_html_attr(tag_raw, "src")?;
    let url = resolve_media_url(&raw_src, base_url)?;
    let lower = url.to_ascii_lowercase();
    let kind = if lower.contains("youtube.com")
        || lower.contains("youtu.be")
        || lower.contains("vimeo.com")
        || lower.contains("dailymotion.com")
    {
        "video"
    } else {
        "embed"
    };
    let title = extract_html_attr(tag_raw, "title")
        .map(|t| sanitize_media_caption(&t))
        .unwrap_or_default();
    Some(format!("[[MEDIA:{kind}|{url}|{title}]]"))
}

fn is_trailing_wiki_footer_heading(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.starts_with('#') {
        return false;
    }
    let heading = trimmed.trim_start_matches('#').trim().to_ascii_lowercase();
    matches!(
        heading.as_str(),
        "see also"
            | "references"
            | "works cited"
            | "further reading"
            | "external links"
            | "notes and references"
            | "bibliography"
            | "footnotes"
    )
}

const WIKI_NOISE_CLASSES: &[&str] = &[
    "sidebar",
    "navbox",
    "vertical-navbox",
    "infobox",
    "ambox",
    "tmbox",
    "ombox",
    "mbox-",
    "metadata",
    "catlinks",
    "reflist",
    "refbegin",
    "printfooter",
    "sistersitebox",
    "portalbox",
    "mw-jump-link",
    "hatnote",
    "shortdescription",
    "mw-empty-elt",
];

fn strip_nested_blocks_by_class(html: &str, tag: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let lower = html.to_ascii_lowercase();
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}");
    let mut cursor = 0;

    while cursor < html.len() {
        let Some(rel) = lower[cursor..].find(&open_pat) else {
            out.push_str(&html[cursor..]);
            break;
        };
        let start = cursor + rel;
        let after_name = start + open_pat.len();
        if let Some(next_ch) = lower[after_name..].chars().next() {
            if next_ch.is_alphanumeric() {
                out.push_str(&html[cursor..after_name]);
                cursor = after_name;
                continue;
            }
        }
        let Some(open_end_rel) = find_html_tag_end(&html[start..]) else {
            out.push_str(&html[cursor..]);
            break;
        };
        let open_end = start + open_end_rel + 1;
        let open_tag_lower = &lower[start..open_end];
        let is_noise = WIKI_NOISE_CLASSES.iter().any(|cls| open_tag_lower.contains(cls));

        if !is_noise {
            out.push_str(&html[cursor..open_end]);
            cursor = open_end;
            continue;
        }

        // Skip entire balanced <tag>...</tag> block
        out.push_str(&html[cursor..start]);
        let mut depth = 1usize;
        let mut scan = open_end;
        while scan < html.len() && depth > 0 {
            let next_open = lower[scan..].find(&open_pat).map(|p| scan + p);
            let next_close = lower[scan..].find(&close_pat).map(|p| scan + p);
            match (next_open, next_close) {
                (Some(o), Some(c)) if o < c => {
                    let after = o + open_pat.len();
                    let exact = lower[after..]
                        .chars()
                        .next()
                        .is_none_or(|ch| !ch.is_alphanumeric());
                    if exact {
                        depth += 1;
                    }
                    scan = after;
                }
                (_, Some(c)) => {
                    let after_close = c + close_pat.len();
                    if let Some(gt) = lower[after_close..].find('>') {
                        depth -= 1;
                        scan = after_close + gt + 1;
                    } else {
                        scan = html.len();
                    }
                }
                _ => {
                    scan = html.len();
                }
            }
        }
        cursor = scan;
    }

    out
}

fn strip_wiki_html_noise(html: &str) -> String {
    let mut result = strip_nested_blocks_by_class(html, "table");
    result = strip_nested_blocks_by_class(&result, "div");

    // 1. Strip Wikipedia edit-section spans (<span class="mw-editsection">...</span>)
    loop {
        let lower = result.to_ascii_lowercase();
        let Some(pos) = lower.find("mw-editsection") else {
            break;
        };
        let Some(open_start) = lower[..pos].rfind("<span") else {
            break;
        };
        if let Some(close_rel) = lower[open_start..].find("</span>") {
            let end = open_start + close_rel + "</span>".len();
            result.replace_range(open_start..end, "");
        } else {
            break;
        }
    }

    // 2. Strip citation/reference <sup> blocks (e.g. Wikipedia [1], [23], [citation needed]),
    //    while preserving mathematical superscripts like km<sup>2</sup>.
    let mut out = String::with_capacity(result.len());
    let mut cursor = 0;
    let lower = result.to_ascii_lowercase();
    while cursor < result.len() {
        let Some(rel) = lower[cursor..].find("<sup") else {
            out.push_str(&result[cursor..]);
            break;
        };
        let start = cursor + rel;
        let after_tag = start + 4;
        if let Some(next_ch) = lower[after_tag..].chars().next() {
            if next_ch.is_alphanumeric() {
                out.push_str(&result[cursor..after_tag]);
                cursor = after_tag;
                continue;
            }
        }
        let Some(open_end_rel) = lower[start..].find('>') else {
            out.push_str(&result[cursor..]);
            break;
        };
        let open_end = start + open_end_rel + 1;
        let Some(close_rel) = lower[open_end..].find("</sup>") else {
            out.push_str(&result[cursor..]);
            break;
        };
        let close_end = open_end + close_rel + "</sup>".len();
        let open_attrs = &lower[start..open_end];
        let inner_raw = &result[open_end..open_end + close_rel];
        let inner_text = strip_inline_html_tags(inner_raw);
        let inner_trimmed = inner_text.trim();

        let is_ref_sup = open_attrs.contains("reference")
            || open_attrs.contains("noprint")
            || (inner_trimmed.starts_with('[') && inner_trimmed.ends_with(']'));

        out.push_str(&result[cursor..start]);
        if !is_ref_sup {
            out.push_str(&result[start..close_end]);
        }
        cursor = close_end;
    }

    out
}

fn strip_inline_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn strip_tag_blocks_ci(html: &str, tag: &str) -> String {
    let mut result = html.to_string();
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    loop {
        let lower = result.to_ascii_lowercase();
        let Some(start) = lower.find(&open_pat) else {
            break;
        };
        let after_start = start + open_pat.len();
        if let Some(next_ch) = lower[after_start..].chars().next() {
            if next_ch.is_alphanumeric() {
                // Not an exact tag match (e.g. <headerx>)
                break;
            }
        }
        if let Some(end_rel) = lower[start..].find(&close_pat) {
            let end = start + end_rel + close_pat.len();
            result.replace_range(start..end, " ");
        } else {
            break;
        }
    }
    result
}

pub fn decode_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…")
}

fn extract_html_from_mhtml(raw: &str) -> String {
    if let Some(pos) = raw.to_ascii_lowercase().find("<html") {
        raw[pos..].to_string()
    } else {
        raw.to_string()
    }
}

/// Decodes a standard Base64 string (ignoring ASCII whitespace) into raw bytes.
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err("Invalid base64 payload".to_string()),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

/// Encodes raw bytes into standard Base64 without line breaks.
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedEpubBook {
    pub title: Option<String>,
    pub author: Option<String>,
    pub chapters: Vec<(String, String)>,
}

fn infer_chapter_title_from_text(text: &str, fallback_idx: usize) -> String {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('#') {
            let heading = rest.trim_start_matches('#').trim();
            if !heading.is_empty() && heading.chars().count() <= 90 {
                return heading.to_string();
            }
        }
    }
    format!("Chapter {}", fallback_idx + 1)
}

fn normalize_epub_href(href: &str) -> String {
    let no_frag = href.split('#').next().unwrap_or(href);
    let trimmed = no_frag.trim().trim_start_matches("./").replace("%20", " ");
    trimmed
        .rsplit('/')
        .next()
        .unwrap_or(&trimmed)
        .to_ascii_lowercase()
}

fn parse_ncx_toc(xml: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut reader = Reader::from_str(xml);
    let mut in_nav_label = false;
    let mut in_text = false;
    let mut pending_label = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"navLabel" => {
                    in_nav_label = true;
                    pending_label.clear();
                }
                b"text" if in_nav_label => in_text = true,
                b"content" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"src" {
                            let src = attr.unescape_value().unwrap_or_default().to_string();
                            let lbl = pending_label.trim().to_string();
                            if !lbl.is_empty() {
                                map.entry(normalize_epub_href(&src)).or_insert(lbl);
                            }
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref() == b"content" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"src" {
                            let src = attr.unescape_value().unwrap_or_default().to_string();
                            let lbl = pending_label.trim().to_string();
                            if !lbl.is_empty() {
                                map.entry(normalize_epub_href(&src)).or_insert(lbl);
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(t)) if in_text => {
                pending_label.push_str(&t.unescape().unwrap_or_default());
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"text" => in_text = false,
                b"navLabel" => in_nav_label = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    map
}

fn parse_nav_xhtml_toc(html: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find("<a") {
        let start = cursor + rel;
        let Some(open_end_rel) = find_html_tag_end(&html[start..]) else {
            break;
        };
        let open_end = start + open_end_rel + 1;
        let open_tag = &html[start..open_end];
        let Some(close_rel) = lower[open_end..].find("</a>") else {
            break;
        };
        let inner = strip_inline_html_tags(&html[open_end..open_end + close_rel]);
        let label = decode_html_entities(inner.trim())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if let Some(href) = extract_html_attr(open_tag, "href") {
            if !label.is_empty() && label.chars().count() <= 100 {
                map.entry(normalize_epub_href(&href)).or_insert(label);
            }
        }
        cursor = open_end + close_rel + 4;
    }
    map
}

/// Extracts an EPUB into structured `(title, author, chapters)` in spine order so long books
/// can be chapter-indexed and lazily loaded without flattening into a single giant string.
pub fn parse_epub_chapters(bytes: &[u8]) -> Result<ExtractedEpubBook, String> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| format!("Invalid EPUB archive: {e}"))?;

    // 1. Locate OPF path from META-INF/container.xml
    let mut container_xml = String::new();
    archive
        .by_name("META-INF/container.xml")
        .map_err(|_| "EPUB missing META-INF/container.xml".to_string())?
        .read_to_string(&mut container_xml)
        .map_err(|e| format!("Failed reading container.xml: {e}"))?;

    let opf_path = extract_xml_attr(&container_xml, "rootfile", "full-path")
        .ok_or_else(|| "EPUB container.xml missing rootfile full-path".to_string())?;
    let opf_dir = opf_path
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/"))
        .unwrap_or_default();

    // 2. Parse OPF manifest + spine order + title/author + TOC manifest entries (nav/ncx)
    let mut opf_xml = String::new();
    archive
        .by_name(&opf_path)
        .map_err(|_| format!("EPUB missing OPF file '{opf_path}'"))?
        .read_to_string(&mut opf_xml)
        .map_err(|e| format!("Failed reading OPF: {e}"))?;

    let mut manifest: HashMap<String, String> = HashMap::new();
    let mut spine: Vec<String> = Vec::new();
    let mut title: Option<String> = None;
    let mut author: Option<String> = None;
    let mut nav_href: Option<String> = None;
    let mut ncx_href: Option<String> = None;

    let mut reader = Reader::from_str(&opf_xml);
    let mut in_title = false;
    let mut in_creator = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "title" {
                    in_title = true;
                } else if name == "creator" {
                    in_creator = true;
                } else if name == "item" {
                    let mut id = None;
                    let mut href = None;
                    let mut media_type = String::new();
                    let mut props = String::new();
                    for attr in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(attr.key.as_ref());
                        let v = attr.unescape_value().unwrap_or_default().to_string();
                        if k == "id" {
                            id = Some(v);
                        } else if k == "href" {
                            href = Some(v);
                        } else if k == "media-type" {
                            media_type = v.to_ascii_lowercase();
                        } else if k == "properties" {
                            props = v.to_ascii_lowercase();
                        }
                    }
                    if let (Some(i), Some(h)) = (id, href) {
                        if props.split_whitespace().any(|p| p == "nav") {
                            nav_href = Some(h.clone());
                        }
                        if media_type.contains("dtbncx") || h.to_ascii_lowercase().ends_with(".ncx") {
                            ncx_href = Some(h.clone());
                        }
                        manifest.insert(i, h);
                    }
                } else if name == "itemref" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"idref" {
                            spine.push(attr.unescape_value().unwrap_or_default().to_string());
                        }
                    }
                }
            }
            Ok(Event::Text(t)) if in_title => {
                let val = t.unescape().unwrap_or_default().trim().to_string();
                if !val.is_empty() && title.is_none() {
                    title = Some(val);
                }
            }
            Ok(Event::Text(t)) if in_creator => {
                let val = t.unescape().unwrap_or_default().trim().to_string();
                if !val.is_empty() && author.is_none() {
                    author = Some(val);
                }
            }
            Ok(Event::End(e)) => {
                let local = e.local_name();
                if local.as_ref() == b"title" {
                    in_title = false;
                } else if local.as_ref() == b"creator" {
                    in_creator = false;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    // 2b. Load EPUB 3 nav.xhtml or EPUB 2 toc.ncx chapter labels if present
    let mut toc_titles: HashMap<String, String> = HashMap::new();
    if let Some(ref href) = nav_href {
        for cand in [format!("{opf_dir}{href}"), href.clone()] {
            if let Ok(mut entry) = archive.by_name(&cand) {
                let mut nav_html = String::new();
                if entry.read_to_string(&mut nav_html).is_ok() {
                    toc_titles.extend(parse_nav_xhtml_toc(&nav_html));
                    break;
                }
            }
        }
    }
    if let Some(ref href) = ncx_href {
        for cand in [format!("{opf_dir}{href}"), href.clone()] {
            if let Ok(mut entry) = archive.by_name(&cand) {
                let mut ncx_xml = String::new();
                if entry.read_to_string(&mut ncx_xml).is_ok() {
                    for (k, v) in parse_ncx_toc(&ncx_xml) {
                        toc_titles.entry(k).or_insert(v);
                    }
                    break;
                }
            }
        }
    }

    // 3. Extract each spine XHTML chapter in order
    let mut chapters = Vec::new();
    for idref in spine {
        if let Some(href) = manifest.get(&idref) {
            let decoded_href = href.replace("%20", " ");
            let candidates = [
                format!("{opf_dir}{href}"),
                format!("{opf_dir}{decoded_href}"),
                href.clone(),
            ];
            let mut html = String::new();
            let mut found = false;
            for cand in &candidates {
                if let Ok(mut entry) = archive.by_name(cand) {
                    if entry.read_to_string(&mut html).is_ok() {
                        found = true;
                        break;
                    }
                }
            }
            if found {
                let parsed = parse_html(&html);
                if !parsed.text.trim().is_empty() {
                    let norm_href = normalize_epub_href(href);
                    let ch_title = toc_titles
                        .get(&norm_href)
                        .cloned()
                        .or_else(|| {
                            parsed
                                .title
                                .filter(|t| !t.trim().is_empty() && t.chars().count() <= 90)
                        })
                        .unwrap_or_else(|| infer_chapter_title_from_text(&parsed.text, chapters.len()));
                    chapters.push((ch_title, parsed.text));
                }
            }
        }
    }

    if chapters.is_empty() {
        return Err("No readable chapters found in EPUB".to_string());
    }

    Ok(ExtractedEpubBook {
        title,
        author,
        chapters,
    })
}

pub fn parse_epub(bytes: &[u8]) -> Result<ParsedDocument, String> {
    let epub = parse_epub_chapters(bytes)?;
    let combined = epub
        .chapters
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n\n");

    Ok(ParsedDocument {
        title: epub.title,
        format: "epub".to_string(),
        text: combined,
        detected_arxiv_id: None,
    })
}

fn extract_xml_attr(xml: &str, elem_local: &str, attr_name: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if e.local_name().as_ref() == elem_local.as_bytes() {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == attr_name.as_bytes() {
                            return Some(attr.unescape_value().unwrap_or_default().to_string());
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

pub fn parse_docx(bytes: &[u8]) -> Result<ParsedDocument, String> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| format!("Invalid DOCX archive: {e}"))?;

    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .map_err(|_| "DOCX missing word/document.xml".to_string())?
        .read_to_string(&mut xml)
        .map_err(|e| format!("Failed reading DOCX XML: {e}"))?;

    let mut reader = Reader::from_str(&xml);
    let mut paragraphs = Vec::new();
    let mut current_para = String::new();
    let mut heading_level: Option<usize> = None;
    let mut in_text = false;
    let mut title = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"p" => {
                    current_para.clear();
                    heading_level = None;
                }
                b"t" => in_text = true,
                b"pStyle" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"val" {
                            let val = attr.unescape_value().unwrap_or_default().to_lowercase();
                            if val.starts_with("heading") {
                                heading_level = val
                                    .trim_start_matches("heading")
                                    .trim()
                                    .parse::<usize>()
                                    .ok()
                                    .map(|l| l.clamp(1, 6));
                            }
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref() == b"pStyle" {
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"val" {
                            let val = attr.unescape_value().unwrap_or_default().to_lowercase();
                            if val.starts_with("heading") {
                                heading_level = val
                                    .trim_start_matches("heading")
                                    .trim()
                                    .parse::<usize>()
                                    .ok()
                                    .map(|l| l.clamp(1, 6));
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(t)) if in_text => {
                current_para.push_str(&t.unescape().unwrap_or_default());
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"t" => in_text = false,
                b"p" => {
                    let trimmed = current_para.trim();
                    if !trimmed.is_empty() {
                        if let Some(lvl) = heading_level {
                            if title.is_none() {
                                title = Some(trimmed.to_string());
                            }
                            paragraphs.push(format!("{} {trimmed}", "#".repeat(lvl)));
                        } else {
                            paragraphs.push(trimmed.to_string());
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Malformed DOCX XML: {e}")),
            _ => {}
        }
    }

    Ok(ParsedDocument {
        title,
        format: "docx".to_string(),
        text: paragraphs.join("\n\n"),
        detected_arxiv_id: None,
    })
}

pub fn parse_rtf(raw: &str) -> ParsedDocument {
    let mut out = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut skip_group_depth: Option<usize> = None;
    let mut depth: usize = 0;

    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '{' => {
                depth += 1;
                // Skip RTF metadata groups like {\fonttbl ...}, {\colortbl ...}, {\stylesheet ...}
                let lookahead: String = chars[i + 1..(i + 16).min(chars.len())].iter().collect();
                if skip_group_depth.is_none()
                    && (lookahead.starts_with("\\fonttbl")
                        || lookahead.starts_with("\\colortbl")
                        || lookahead.starts_with("\\stylesheet")
                        || lookahead.starts_with("\\info")
                        || lookahead.starts_with("\\*\\"))
                {
                    skip_group_depth = Some(depth);
                }
                i += 1;
            }
            '}' => {
                if skip_group_depth == Some(depth) {
                    skip_group_depth = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                let next = chars[i];
                if matches!(next, '\\' | '{' | '}') {
                    if skip_group_depth.is_none() {
                        out.push(next);
                    }
                    i += 1;
                } else if next == '\'' && i + 2 < chars.len() {
                    let hex_str: String = chars[i + 1..i + 3].iter().collect();
                    if skip_group_depth.is_none() {
                        if let Ok(b) = u8::from_str_radix(&hex_str, 16) {
                            out.push(b as char);
                        }
                    }
                    i += 3;
                } else if next.is_ascii_alphabetic() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word: String = chars[start..i].iter().collect();
                    // Optional numeric parameter
                    if i < chars.len() && (chars[i] == '-' || chars[i].is_ascii_digit()) {
                        i += 1;
                        while i < chars.len() && chars[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    // Consume single trailing space delimiter
                    if i < chars.len() && chars[i] == ' ' {
                        i += 1;
                    }
                    if skip_group_depth.is_none() && (word == "par" || word == "line") {
                        out.push_str("\n\n");
                    }
                } else {
                    i += 1;
                }
            }
            '\r' | '\n' => i += 1,
            other => {
                if skip_group_depth.is_none() {
                    out.push(other);
                }
                i += 1;
            }
        }
    }

    let cleaned = out
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();

    ParsedDocument {
        title: None,
        format: "rtf".to_string(),
        text: cleaned,
        detected_arxiv_id: None,
    }
}

pub fn detect_arxiv_id_in_pdf(filename: &str, raw_text: &str) -> Option<String> {
    // 1. Check filename stem (e.g. 1706.03762.pdf or 1706.03762v7.pdf)
    let stem = filename
        .rsplit('/')
        .next()
        .unwrap_or(filename)
        .rsplit('\\')
        .next()
        .unwrap_or(filename)
        .strip_suffix(".pdf")
        .or_else(|| filename.strip_suffix(".PDF"))
        .unwrap_or(filename);
    if is_bare_arxiv_id(stem) {
        return Some(stem.to_string());
    }

    // 2. Scan first ~3000 chars of extracted PDF text for `arXiv:YYMM.NNNNN[vN]`
    let prefix: String = raw_text.chars().take(3000).collect();
    let lower = prefix.to_ascii_lowercase();
    if let Some(pos) = lower.find("arxiv:") {
        let tail = &prefix[pos + "arxiv:".len()..];
        let cand: String = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.')
            .collect();
        if is_bare_arxiv_id(&cand) {
            return Some(cand);
        }
    }
    None
}

fn is_bare_arxiv_id(s: &str) -> bool {
    let core = s.split('v').next().unwrap_or(s);
    let Some((left, right)) = core.split_once('.') else {
        return false;
    };
    left.len() == 4
        && left.chars().all(|c| c.is_ascii_digit())
        && (4..=5).contains(&right.len())
        && right.chars().all(|c| c.is_ascii_digit())
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedSpan {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

fn group_spans_into_lines(mut spans: Vec<PositionedSpan>) -> Vec<String> {
    if spans.is_empty() {
        return Vec::new();
    }
    // PDF y-axis increases upward -> sort descending by y, then ascending by x
    spans.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut lines: Vec<(f32, Vec<PositionedSpan>)> = Vec::new();
    for sp in spans {
        if let Some((line_y, row)) = lines.last_mut() {
            if (*line_y - sp.y).abs() <= 3.5 {
                row.push(sp);
                continue;
            }
        }
        lines.push((sp.y, vec![sp]));
    }

    lines
        .into_iter()
        .map(|(_, mut row)| {
            row.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
            row.into_iter()
                .map(|s| s.text)
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// Detects dual-column page layouts from `(x, y)` spans and sorts left column top-to-bottom
/// before right column top-to-bottom. Single-column pages are sorted top-to-bottom.
pub fn sort_positioned_spans(spans: &[PositionedSpan], page_width: f32) -> (bool, String) {
    if spans.is_empty() {
        return (false, String::new());
    }
    let mid = page_width * 0.5;
    let left_spans: Vec<PositionedSpan> = spans
        .iter()
        .filter(|s| s.x < mid * 0.92)
        .cloned()
        .collect();
    let right_spans: Vec<PositionedSpan> = spans
        .iter()
        .filter(|s| s.x >= mid * 0.92)
        .cloned()
        .collect();

    // Dual-column heuristic: both sides have at least 4 spans and share overlapping vertical bands
    let is_two_column = if left_spans.len() >= 4 && right_spans.len() >= 4 {
        let left_min_y = left_spans.iter().map(|s| s.y).fold(f32::INFINITY, f32::min);
        let left_max_y = left_spans.iter().map(|s| s.y).fold(f32::NEG_INFINITY, f32::max);
        let right_min_y = right_spans.iter().map(|s| s.y).fold(f32::INFINITY, f32::min);
        let right_max_y = right_spans.iter().map(|s| s.y).fold(f32::NEG_INFINITY, f32::max);
        let overlap = left_max_y.min(right_max_y) - left_min_y.max(right_min_y);
        overlap > 25.0
    } else {
        false
    };

    if !is_two_column {
        return (false, group_spans_into_lines(spans.to_vec()).join("\n"));
    }

    // Separate full-width header/title spans sitting above the right column's top y
    let right_top_y = right_spans
        .iter()
        .map(|s| s.y)
        .fold(f32::NEG_INFINITY, f32::max);
    let mut header = Vec::new();
    let mut left_col = Vec::new();
    for sp in left_spans {
        if sp.y > right_top_y + 18.0 {
            header.push(sp);
        } else {
            left_col.push(sp);
        }
    }

    let mut out_lines = Vec::new();
    out_lines.extend(group_spans_into_lines(header));
    out_lines.extend(group_spans_into_lines(left_col));
    out_lines.extend(group_spans_into_lines(right_spans));
    (true, out_lines.join("\n"))
}

fn pdf_obj_to_f32(obj: &lopdf::Object) -> Option<f32> {
    match obj {
        lopdf::Object::Real(v) => Some(*v),
        lopdf::Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}

fn decode_pdf_bytes(bytes: &[u8]) -> String {
    // Handle UTF-16BE BOM (0xFE 0xFF) commonly used in PDF titles/strings
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    String::from_utf8_lossy(bytes).to_string()
}

fn extract_pdf_string_bytes(obj: &lopdf::Object) -> String {
    match obj {
        lopdf::Object::String(bytes, _) => decode_pdf_bytes(bytes),
        lopdf::Object::Array(items) => {
            let mut out = String::new();
            for item in items {
                match item {
                    lopdf::Object::String(bytes, _) => {
                        out.push_str(&decode_pdf_bytes(bytes));
                    }
                    lopdf::Object::Integer(kern) if *kern < -120 => out.push(' '),
                    lopdf::Object::Real(kern) if *kern < -120.0 => out.push(' '),
                    _ => {}
                }
            }
            out
        }
        _ => String::new(),
    }
}

fn load_lopdf_doc(bytes: &[u8]) -> Option<lopdf::Document> {
    let mut doc = lopdf::Document::load_mem(bytes).ok()?;
    if doc.is_encrypted() {
        let _ = doc.decrypt("");
    }
    Some(doc)
}

fn extract_pdf_info_string(doc: &lopdf::Document, key: &[u8]) -> Option<String> {
    let info_ref = doc.trailer.get(b"Info").ok()?.as_reference().ok()?;
    let info_dict = doc.get_dictionary(info_ref).ok()?;
    let val = info_dict.get(key).ok()?;
    let s = extract_pdf_string_bytes(val).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn is_readable_text(s: &str, min_chars: usize, min_ratio: f64) -> bool {
    let mut total = 0usize;
    let mut readable = 0usize;
    for c in s.chars() {
        total += 1;
        if c.is_alphanumeric() || c.is_whitespace() || c.is_ascii_punctuation() || matches!(c, '“' | '”' | '‘' | '’' | '—' | '–' | '…') {
            readable += 1;
        }
    }
    total >= min_chars && (readable as f64 / total as f64) >= min_ratio
}

fn extract_pdf_page_spans(
    doc: &lopdf::Document,
    page_id: lopdf::ObjectId,
) -> Option<(f32, Vec<PositionedSpan>)> {
    let content_bytes = doc.get_page_content(page_id).ok()?;
    let content = lopdf::content::Content::decode(&content_bytes).ok()?;

    // Determine page width from MediaBox (fallback 612pt US Letter)
    let page_width = doc
        .get_object(page_id)
        .ok()
        .and_then(|o| o.as_dict().ok())
        .and_then(|d| d.get(b"MediaBox").ok())
        .and_then(|mb| mb.as_array().ok())
        .and_then(|arr| arr.get(2))
        .and_then(pdf_obj_to_f32)
        .unwrap_or(612.0);

    let mut spans = Vec::new();
    let mut cur_x: f32 = 0.0;
    let mut cur_y: f32 = 0.0;
    let mut leading: f32 = 12.0;

    for op in content.operations {
        match op.operator.as_str() {
            "BT" => {
                cur_x = 0.0;
                cur_y = 0.0;
            }
            "TL" if !op.operands.is_empty() => {
                if let Some(tl) = pdf_obj_to_f32(&op.operands[0]) {
                    leading = tl;
                }
            }
            "T*" => {
                cur_y -= leading;
            }
            "Tm" if op.operands.len() >= 6 => {
                if let (Some(tx), Some(ty)) =
                    (pdf_obj_to_f32(&op.operands[4]), pdf_obj_to_f32(&op.operands[5]))
                {
                    cur_x = tx;
                    cur_y = ty;
                }
            }
            "Td" | "TD" if op.operands.len() >= 2 => {
                if let (Some(dx), Some(dy)) =
                    (pdf_obj_to_f32(&op.operands[0]), pdf_obj_to_f32(&op.operands[1]))
                {
                    cur_x += dx;
                    cur_y += dy;
                    if op.operator == "TD" {
                        leading = -dy;
                    }
                }
            }
            "Tj" | "TJ" if !op.operands.is_empty() => {
                let text = extract_pdf_string_bytes(&op.operands[0]);
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    spans.push(PositionedSpan {
                        x: cur_x,
                        y: cur_y,
                        text: trimmed.to_string(),
                    });
                }
            }
            "'" if !op.operands.is_empty() => {
                cur_y -= leading;
                let text = extract_pdf_string_bytes(&op.operands[0]);
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    spans.push(PositionedSpan {
                        x: cur_x,
                        y: cur_y,
                        text: trimmed.to_string(),
                    });
                }
            }
            "\"" if op.operands.len() >= 3 => {
                cur_y -= leading;
                let text = extract_pdf_string_bytes(&op.operands[2]);
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    spans.push(PositionedSpan {
                        x: cur_x,
                        y: cur_y,
                        text: trimmed.to_string(),
                    });
                }
            }
            _ => {}
        }
    }

    Some((page_width, spans))
}

fn resolve_dest_page_num(
    doc: &lopdf::Document,
    dest_obj: &lopdf::Object,
    page_id_to_num: &HashMap<lopdf::ObjectId, usize>,
) -> Option<usize> {
    let resolved = match dest_obj {
        lopdf::Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    if let Ok(arr) = resolved.as_array() {
        if let Some(first) = arr.first() {
            if let Ok(page_ref) = first.as_reference() {
                return page_id_to_num.get(&page_ref).copied();
            }
            if let Ok(idx) = first.as_i64() {
                if idx >= 0 {
                    return Some((idx as usize) + 1);
                }
            }
        }
    }
    None
}

fn walk_pdf_outline_node(
    doc: &lopdf::Document,
    node_id: lopdf::ObjectId,
    depth: usize,
    page_id_to_num: &HashMap<lopdf::ObjectId, usize>,
    visited: &mut std::collections::HashSet<lopdf::ObjectId>,
    out: &mut Vec<(String, usize)>,
) {
    if depth > 2 || out.len() >= 250 {
        return;
    }
    let mut cur = Some(node_id);
    while let Some(id) = cur {
        if !visited.insert(id) {
            break;
        }
        let Ok(dict) = doc.get_dictionary(id) else {
            break;
        };
        let title = dict
            .get(b"Title")
            .ok()
            .map(extract_pdf_string_bytes)
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();

        let page_num = dict
            .get(b"Dest")
            .ok()
            .and_then(|d| resolve_dest_page_num(doc, d, page_id_to_num))
            .or_else(|| {
                let act = dict.get(b"A").ok()?;
                let act_dict = match act {
                    lopdf::Object::Reference(rid) => doc.get_dictionary(*rid).ok()?,
                    lopdf::Object::Dictionary(d) => d,
                    _ => return None,
                };
                act_dict
                    .get(b"D")
                    .ok()
                    .and_then(|d| resolve_dest_page_num(doc, d, page_id_to_num))
            });

        if !title.is_empty() && title.chars().count() <= 100 {
            if let Some(pnum) = page_num {
                out.push((title, pnum));
            }
        }

        if let Ok(first_child) = dict.get(b"First").and_then(lopdf::Object::as_reference) {
            walk_pdf_outline_node(doc, first_child, depth + 1, page_id_to_num, visited, out);
        }

        cur = dict
            .get(b"Next")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }
}

fn extract_pdf_outlines(doc: &lopdf::Document) -> Vec<(String, usize)> {
    let mut page_id_to_num = HashMap::new();
    for (idx, (_pnum, pid)) in doc.get_pages().into_iter().enumerate() {
        page_id_to_num.insert(pid, idx + 1);
    }
    let Ok(root_ref) = doc.trailer.get(b"Root").and_then(lopdf::Object::as_reference) else {
        return Vec::new();
    };
    let Ok(catalog) = doc.get_dictionary(root_ref) else {
        return Vec::new();
    };
    let Ok(outlines_ref) = catalog.get(b"Outlines").and_then(lopdf::Object::as_reference) else {
        return Vec::new();
    };
    let Ok(outlines_dict) = doc.get_dictionary(outlines_ref) else {
        return Vec::new();
    };
    let Ok(first_ref) = outlines_dict.get(b"First").and_then(lopdf::Object::as_reference) else {
        return Vec::new();
    };

    let mut visited = std::collections::HashSet::new();
    let mut out = Vec::new();
    walk_pdf_outline_node(doc, first_ref, 0, &page_id_to_num, &mut visited, &mut out);
    out
}

fn detect_scanned_pages(pages: &[String]) -> Vec<usize> {
    let mut scanned = Vec::new();
    for (idx, p) in pages.iter().enumerate() {
        let alpha_count = p.chars().filter(|c| c.is_alphanumeric()).count();
        if alpha_count < 20 {
            scanned.push(idx + 1);
        }
    }
    scanned
}

#[derive(Debug, Clone)]
pub struct ExtractedPdfBook {
    pub title: Option<String>,
    pub author: Option<String>,
    pub pages: Vec<String>,
    pub outlines: Vec<(String, usize)>,
    pub scanned_pages: Vec<usize>,
}

/// Resilient multi-tier per-page PDF extractor built for 500+ page books and academic papers.
/// 1. Uses coordinate-aware two-column sorting when dual-column layout is detected.
/// 2. Falls back to panic-safe `pdf_extract` (accurate CMap/Type0 font decoding).
/// 3. Falls back to per-page `lopdf::Document::extract_text` (never aborts on one broken page).
/// 4. Final fallback uses decoded single-column content-stream spans from `lopdf`.
pub fn extract_pdf_pages(bytes: &[u8]) -> Result<ExtractedPdfBook, String> {
    extract_pdf_pages_inner(bytes, false)
}

/// Variant for the Books engine that also accepts image-only/scanned PDFs (returning empty page
/// slots with `scanned_pages` populated so lazy OCR can hydrate chapters on demand).
pub fn extract_pdf_pages_allow_scanned(bytes: &[u8]) -> Result<ExtractedPdfBook, String> {
    extract_pdf_pages_inner(bytes, true)
}

fn extract_pdf_pages_inner(bytes: &[u8], allow_scanned_only: bool) -> Result<ExtractedPdfBook, String> {
    let lopdf_doc = load_lopdf_doc(bytes);
    let title = lopdf_doc
        .as_ref()
        .and_then(|d| extract_pdf_info_string(d, b"Title"));
    let author = lopdf_doc
        .as_ref()
        .and_then(|d| extract_pdf_info_string(d, b"Author"));
    let outlines = lopdf_doc
        .as_ref()
        .map(extract_pdf_outlines)
        .unwrap_or_default();

    // Tier 1: inspect spans page-by-page (skipping malformed/image-only pages gracefully)
    let mut span_pages: Vec<String> = Vec::new();
    let mut any_two_col = false;
    if let Some(ref doc) = lopdf_doc {
        for (_page_num, page_id) in doc.get_pages() {
            if let Some((page_width, spans)) = extract_pdf_page_spans(doc, page_id) {
                let (two_col, sorted) = sort_positioned_spans(&spans, page_width);
                if two_col {
                    any_two_col = true;
                }
                span_pages.push(sorted);
            } else {
                span_pages.push(String::new());
            }
        }
        if any_two_col {
            let joined = span_pages.join("\n\n");
            if is_readable_text(&joined, 80, 0.85) {
                let scanned_pages = detect_scanned_pages(&span_pages);
                return Ok(ExtractedPdfBook {
                    title,
                    author,
                    pages: span_pages,
                    outlines,
                    scanned_pages,
                });
            }
        }
    }

    // Tier 2: panic-safe pdf_extract (handles complex CID/ToUnicode CMaps well)
    let pdf_extract_raw = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem(bytes)
    }))
    .ok()
    .and_then(|r| r.ok())
    .unwrap_or_default();

    if !pdf_extract_raw.trim().is_empty() && is_readable_text(&pdf_extract_raw, 10, 0.70) {
        let pages: Vec<String> = if pdf_extract_raw.contains('\x0C') {
            pdf_extract_raw
                .split('\x0C')
                .map(|p| p.to_string())
                .collect()
        } else {
            vec![pdf_extract_raw]
        };
        let scanned_pages = detect_scanned_pages(&pages);
        return Ok(ExtractedPdfBook {
            title,
            author,
            pages,
            outlines,
            scanned_pages,
        });
    }

    // Tier 3: per-page lopdf::Document::extract_text (resilient to individual bad pages/fonts)
    if let Some(ref doc) = lopdf_doc {
        let mut lopdf_pages = Vec::new();
        let mut non_empty = 0usize;
        for (page_num, _page_id) in doc.get_pages() {
            let page_text = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                doc.extract_text(&[page_num])
            }))
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
            if !page_text.trim().is_empty() {
                non_empty += 1;
            }
            lopdf_pages.push(page_text);
        }
        if non_empty > 0 {
            let joined = lopdf_pages.join("\n\n");
            if is_readable_text(&joined, 10, 0.65) {
                let scanned_pages = detect_scanned_pages(&lopdf_pages);
                return Ok(ExtractedPdfBook {
                    title,
                    author,
                    pages: lopdf_pages,
                    outlines,
                    scanned_pages,
                });
            }
        }
    }

    // Tier 4: single-column span fallback collected in Tier 1
    if !span_pages.is_empty() {
        let joined = span_pages.join("\n\n");
        if is_readable_text(&joined, 10, 0.70) {
            let scanned_pages = detect_scanned_pages(&span_pages);
            return Ok(ExtractedPdfBook {
                title,
                author,
                pages: span_pages,
                outlines,
                scanned_pages,
            });
        }
    }

    // Tier 5 (Books hybrid OCR mode): accept valid multi-page scanned PDF so lazy OCR can hydrate it
    if allow_scanned_only {
        if let Some(ref doc) = lopdf_doc {
            let page_count = doc.get_pages().len();
            if page_count > 0 {
                let pages = vec![String::new(); page_count];
                let scanned_pages = (1..=page_count).collect();
                return Ok(ExtractedPdfBook {
                    title,
                    author,
                    pages,
                    outlines,
                    scanned_pages,
                });
            }
        }
    }

    Err("Failed to extract text from PDF (it may be scanned images or DRM-protected)".to_string())
}

pub fn parse_pdf(filename: &str, bytes: &[u8]) -> Result<ParsedDocument, String> {
    let extracted = extract_pdf_pages(bytes)?;
    let raw = extracted.pages.join("\n\n");
    if raw.trim().is_empty() {
        return Err("Failed to extract text from PDF (it may be scanned images)".to_string());
    }
    let detected_arxiv_id = detect_arxiv_id_in_pdf(filename, &raw);
    let denoised = denoise_pdf_text(&raw);
    if denoised.trim().is_empty() {
        return Err("PDF contains no extractable text (it may be scanned images)".to_string());
    }
    Ok(ParsedDocument {
        title: extracted.title,
        format: "pdf".to_string(),
        text: denoised,
        detected_arxiv_id,
    })
}

fn is_pdf_heading_line(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || t.len() > 80 || t.ends_with('.') {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "abstract" | "introduction" | "background" | "methods" | "methodology" | "results" | "discussion" | "conclusion" | "conclusions" | "acknowledgments" | "acknowledgements"
    ) {
        return true;
    }
    // Numbered section like "1 Introduction" or "2.1 Scaled Dot-Product Attention"
    let mut parts = t.splitn(2, ' ');
    let Some(first) = parts.next() else {
        return false;
    };
    let Some(rest) = parts.next() else {
        return false;
    };
    let is_sec_num = !first.is_empty()
        && first.chars().all(|c| c.is_ascii_digit() || c == '.')
        && first.chars().any(|c| c.is_ascii_digit());
    is_sec_num && rest.chars().next().is_some_and(|c| c.is_uppercase())
}

/// Strips repeated running headers/footers (lines occurring >= 3 times),
/// standalone page numbers, arXiv/conference boilerplate, and trailing References,
/// then unwraps hard PDF line breaks and de-hyphenates wrapped words (`trans-\nformer`).
pub fn denoise_pdf_text(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().map(str::trim).collect();
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for &line in &lines {
        if !line.is_empty() && line.len() <= 100 {
            *freq.entry(line).or_insert(0) += 1;
        }
    }

    let mut filtered = Vec::new();
    let mut skipping_attribution = false;
    for &line in &lines {
        let lower = line.to_ascii_lowercase();
        if matches!(lower.as_str(), "references" | "bibliography" | "works cited") {
            break;
        }
        if lower.contains("provided proper attribution is provided") {
            skipping_attribution = true;
            continue;
        }
        if skipping_attribution {
            if lower.contains("scholarly works") || line.is_empty() {
                skipping_attribution = false;
            }
            continue;
        }
        if lower.contains("equal contribution")
            || lower.starts_with("arxiv:")
            || lower.starts_with("preprint. under review")
            || lower.starts_with("published as a conference paper at")
        {
            continue;
        }
        if !line.is_empty() && line.chars().all(|c| c.is_ascii_digit()) {
            continue; // standalone page number
        }
        if freq.get(line).copied().unwrap_or(0) >= 3 {
            continue; // repeated running header/footer
        }
        filtered.push(line);
    }

    // Line-unwrapping & de-hyphenation pass
    let mut blocks: Vec<String> = Vec::new();
    let mut current = String::new();

    for line in filtered {
        if line.is_empty() {
            if !current.is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
            continue;
        }

        if is_pdf_heading_line(line) {
            if !current.is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
            blocks.push(format!("# {line}"));
            continue;
        }

        if current.is_empty() {
            current.push_str(line);
        } else if current.ends_with('-')
            && line.chars().next().is_some_and(|c| c.is_lowercase())
        {
            // De-hyphenate wrapped word: "trans-" + "former" -> "transformer"
            current.pop();
            current.push_str(line);
        } else {
            current.push(' ');
            current.push_str(line);
        }
    }

    if !current.is_empty() {
        blocks.push(current);
    }

    blocks.join("\n\n").trim().to_string()
}

/// Lightweight DRM-free PalmDOC / MOBI extractor (supports uncompressed & PalmDOC LZ77).
pub fn parse_mobi(bytes: &[u8]) -> Result<ParsedDocument, String> {
    if bytes.len() < 86 {
        return Err("File is too small to be a valid MOBI/AZW3 e-book".to_string());
    }
    let num_records = u16::from_be_bytes([bytes[76], bytes[77]]) as usize;
    if num_records < 2 || bytes.len() < 78 + num_records * 8 {
        return Err("Invalid MOBI PalmDB record table".to_string());
    }

    let mut offsets = Vec::with_capacity(num_records);
    for r in 0..num_records {
        let base = 78 + r * 8;
        let off = u32::from_be_bytes([
            bytes[base],
            bytes[base + 1],
            bytes[base + 2],
            bytes[base + 3],
        ]) as usize;
        offsets.push(off);
    }

    let rec0_start = offsets[0];
    let rec0_end = offsets[1].min(bytes.len());
    if rec0_start + 16 > rec0_end {
        return Err("Invalid MOBI PalmDOC header".to_string());
    }
    let rec0 = &bytes[rec0_start..rec0_end];
    let compression = u16::from_be_bytes([rec0[0], rec0[1]]);
    let text_record_count = u16::from_be_bytes([rec0[8], rec0[9]]) as usize;
    let encryption = u16::from_be_bytes([rec0[12], rec0[13]]);

    if encryption != 0 {
        return Err("This MOBI/AZW3 file is DRM-encrypted and cannot be read directly".to_string());
    }
    if compression != 1 && compression != 2 {
        return Err(format!(
            "Unsupported MOBI compression mode ({compression}); convert to EPUB for best results"
        ));
    }

    let mut raw_html = Vec::new();
    let max_rec = text_record_count.min(num_records - 1);
    for r in 1..=max_rec {
        let start = offsets[r];
        let end = if r + 1 < num_records {
            offsets[r + 1]
        } else {
            bytes.len()
        }
        .min(bytes.len());
        if start >= end {
            continue;
        }
        let chunk = &bytes[start..end];
        if compression == 1 {
            raw_html.extend_from_slice(chunk);
        } else {
            palmdoc_decompress(chunk, &mut raw_html);
        }
    }

    let html = String::from_utf8_lossy(&raw_html);
    let mut doc = parse_html(&html);
    doc.format = "mobi".to_string();
    Ok(doc)
}

fn palmdoc_decompress(input: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        i += 1;
        match b {
            0x00 | 0x09..=0x7F => out.push(b),
            0x01..=0x08 => {
                let count = b as usize;
                let end = (i + count).min(input.len());
                out.extend_from_slice(&input[i..end]);
                i = end;
            }
            0x80..=0xBF => {
                if i >= input.len() {
                    break;
                }
                let next = input[i];
                i += 1;
                let pair = (((b as u16) << 8) | (next as u16)) & 0x3FFF;
                let dist = (pair >> 3) as usize;
                let len = ((pair & 0x07) + 3) as usize;
                if dist > 0 && dist <= out.len() {
                    for _ in 0..len {
                        let byte = out[out.len() - dist];
                        out.push(byte);
                    }
                }
            }
            0xC0..=0xFF => {
                out.push(b' ');
                out.push(b ^ 0x80);
            }
        }
    }
}
