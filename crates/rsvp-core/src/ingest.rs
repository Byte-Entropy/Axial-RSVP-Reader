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

    // Convert headings and block tags to newline/markdown markers before stripping tags
    let mut text = String::with_capacity(cleaned.len());
    let bytes = cleaned.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(end_rel) = cleaned[i..].find('>') {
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
                        "p" | "div" | "section" | "li" | "blockquote" => text.push_str("\n\n"),
                        "br" => text.push('\n'),
                        "tr" => text.push_str("\n| "),
                        _ => {}
                    }
                } else {
                    match tag_name {
                        "h1" | "h2" | "h3" | "h4" | "p" | "div" | "li" => text.push('\n'),
                        "td" | "th" => text.push_str(" | "),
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
        .collect();

    // Collapse excessive blank lines
    let mut final_lines = Vec::new();
    let mut prev_blank = true;
    for l in collapsed_lines {
        if l.is_empty() {
            if !prev_blank {
                final_lines.push(String::new());
            }
            prev_blank = true;
        } else {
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

pub fn parse_epub(bytes: &[u8]) -> Result<ParsedDocument, String> {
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

    // 2. Parse OPF manifest + spine order
    let mut opf_xml = String::new();
    archive
        .by_name(&opf_path)
        .map_err(|_| format!("EPUB missing OPF file '{opf_path}'"))?
        .read_to_string(&mut opf_xml)
        .map_err(|e| format!("Failed reading OPF: {e}"))?;

    let mut manifest: HashMap<String, String> = HashMap::new();
    let mut spine: Vec<String> = Vec::new();
    let mut title: Option<String> = None;

    let mut reader = Reader::from_str(&opf_xml);
    let mut in_title = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "title" {
                    in_title = true;
                } else if name == "item" {
                    let mut id = None;
                    let mut href = None;
                    for attr in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(attr.key.as_ref());
                        let v = attr.unescape_value().unwrap_or_default().to_string();
                        if k == "id" {
                            id = Some(v);
                        } else if k == "href" {
                            href = Some(v);
                        }
                    }
                    if let (Some(i), Some(h)) = (id, href) {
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
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "item" {
                    let mut id = None;
                    let mut href = None;
                    for attr in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(attr.key.as_ref());
                        let v = attr.unescape_value().unwrap_or_default().to_string();
                        if k == "id" {
                            id = Some(v);
                        } else if k == "href" {
                            href = Some(v);
                        }
                    }
                    if let (Some(i), Some(h)) = (id, href) {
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
                title = Some(t.unescape().unwrap_or_default().trim().to_string());
            }
            Ok(Event::End(e)) => {
                if e.local_name().as_ref() == b"title" {
                    in_title = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }

    // 3. Extract each spine XHTML chapter in order
    let mut chapters = Vec::new();
    for idref in spine {
        if let Some(href) = manifest.get(&idref) {
            let full_path = format!("{opf_dir}{href}");
            if let Ok(mut entry) = archive.by_name(&full_path) {
                let mut html = String::new();
                if entry.read_to_string(&mut html).is_ok() {
                    let parsed = parse_html(&html);
                    if !parsed.text.trim().is_empty() {
                        chapters.push(parsed.text);
                    }
                }
            }
        }
    }

    if chapters.is_empty() {
        return Err("No readable chapters found in EPUB".to_string());
    }

    Ok(ParsedDocument {
        title,
        format: "epub".to_string(),
        text: chapters.join("\n\n"),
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

pub fn parse_pdf(filename: &str, bytes: &[u8]) -> Result<ParsedDocument, String> {
    let raw = pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| format!("Failed to extract text from PDF: {e}"))?;
    let detected_arxiv_id = detect_arxiv_id_in_pdf(filename, &raw);
    let denoised = denoise_pdf_text(&raw);
    if denoised.trim().is_empty() {
        return Err("PDF contains no extractable text (it may be scanned images)".to_string());
    }
    Ok(ParsedDocument {
        title: None,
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
