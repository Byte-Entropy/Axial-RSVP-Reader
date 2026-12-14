use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ingest::{decode_html_entities, parse_html, parse_html_with_base, ParsedDocument};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceKind {
    Arxiv { id: String },
    Doi { doi: String },
    Url { url: String },
    RawText,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedItem {
    pub title: String,
    pub link: String,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RemoteResult {
    Document { doc: ParsedDocument },
    Feed { title: Option<String>, items: Vec<FeedItem> },
}

/// Auto-detects whether an input string is an arXiv ID/URL, a DOI, a web URL, or raw text.
pub fn detect_source(input: &str) -> SourceKind {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains(' ') {
        return SourceKind::RawText;
    }

    // 1. arXiv URL or prefix or bare ID (YYMM.NNNNN[vN])
    if let Some(id) = extract_arxiv_id(trimmed) {
        return SourceKind::Arxiv { id };
    }

    // 2. DOI (10.xxxx/... or doi:10.xxxx/... or https://doi.org/10.xxxx/...)
    if let Some(doi) = extract_doi(trimmed) {
        return SourceKind::Doi { doi };
    }

    // 3. Generic HTTP(S) URL
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return SourceKind::Url {
            url: trimmed.to_string(),
        };
    }

    SourceKind::RawText
}

fn is_valid_arxiv_id(s: &str) -> bool {
    let core = s.split('v').next().unwrap_or(s);
    let Some((left, right)) = core.split_once('.') else {
        return false;
    };
    left.len() == 4
        && left.chars().all(|c| c.is_ascii_digit())
        && (4..=5).contains(&right.len())
        && right.chars().all(|c| c.is_ascii_digit())
}

fn extract_arxiv_id(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("arxiv:") {
        let orig = &s[s.len() - rest.len()..];
        let clean = orig.trim_end_matches(".pdf");
        if is_valid_arxiv_id(clean) {
            return Some(clean.to_string());
        }
    }
    if lower.contains("arxiv.org/") {
        for marker in ["/abs/", "/pdf/", "/html/"] {
            if let Some(pos) = lower.find(marker) {
                let tail = &s[pos + marker.len()..];
                let id = tail
                    .split(|c| c == '?' || c == '#')
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(".pdf");
                if is_valid_arxiv_id(id) {
                    return Some(id.to_string());
                }
            }
        }
    }
    if is_valid_arxiv_id(s) {
        return Some(s.to_string());
    }
    None
}

fn extract_doi(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let candidate = if let Some(rest) = lower.strip_prefix("doi:") {
        &s[s.len() - rest.len()..]
    } else if let Some(pos) = lower.find("doi.org/") {
        &s[pos + "doi.org/".len()..]
    } else {
        s
    };
    if candidate.starts_with("10.") && candidate.contains('/') && candidate.len() >= 8 {
        Some(candidate.trim_end_matches('/').to_string())
    } else {
        None
    }
}

/// Parses RSS 2.0 or Atom XML into a list of readable feed items.
pub fn parse_feed_xml(xml: &str) -> Option<(Option<String>, Vec<FeedItem>)> {
    let trimmed = xml.trim_start();
    let head = &trimmed[..trimmed.len().min(300)].to_ascii_lowercase();
    if !head.contains("<rss") && !head.contains("<feed") && !head.contains("<rdf:rdf") {
        return None;
    }

    let mut reader = Reader::from_str(xml);
    let mut feed_title: Option<String> = None;
    let mut items: Vec<FeedItem> = Vec::new();
    let mut in_item = false;
    let mut current_tag = String::new();
    let mut item_title = String::new();
    let mut item_link = String::new();
    let mut item_summary = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                if name == "item" || name == "entry" {
                    in_item = true;
                    item_title.clear();
                    item_link.clear();
                    item_summary.clear();
                } else if in_item && name == "link" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"href" && item_link.is_empty() {
                            item_link = attr.unescape_value().unwrap_or_default().to_string();
                        }
                    }
                    current_tag = name;
                } else {
                    current_tag = name;
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                if in_item && name == "link" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"href" && item_link.is_empty() {
                            item_link = attr.unescape_value().unwrap_or_default().to_string();
                        }
                    }
                }
            }
            Ok(Event::Text(t)) => {
                let text = t.unescape().unwrap_or_default().to_string();
                if in_item {
                    match current_tag.as_str() {
                        "title" => item_title.push_str(&text),
                        "link" if item_link.is_empty() => item_link.push_str(text.trim()),
                        "description" | "summary" => item_summary.push_str(&text),
                        _ => {}
                    }
                } else if current_tag == "title" && feed_title.is_none() {
                    let clean = text.trim();
                    if !clean.is_empty() {
                        feed_title = Some(clean.to_string());
                    }
                }
            }
            Ok(Event::CData(c)) => {
                let text = String::from_utf8_lossy(c.as_ref()).to_string();
                if in_item {
                    match current_tag.as_str() {
                        "title" => item_title.push_str(&text),
                        "description" | "summary" => item_summary.push_str(&text),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                if name == "item" || name == "entry" {
                    let title = decode_html_entities(item_title.trim());
                    let link = item_link.trim().to_string();
                    let summary = if item_summary.trim().is_empty() {
                        None
                    } else {
                        Some(parse_html(&item_summary).text)
                    };
                    if !title.is_empty() && !link.is_empty() {
                        items.push(FeedItem {
                            title,
                            link,
                            summary,
                        });
                    }
                    in_item = false;
                }
                current_tag.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    if items.is_empty() {
        None
    } else {
        Some((feed_title, items))
    }
}

/// Parses a Crossref REST API JSON payload into a clean `ParsedDocument`.
pub fn parse_crossref_json(json_str: &str) -> Result<ParsedDocument, String> {
    let val: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid Crossref JSON: {e}"))?;
    let msg = &val["message"];
    let title = msg["title"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let abstract_raw = msg["abstract"].as_str().unwrap_or("");
    let abstract_clean = parse_html(abstract_raw).text;

    let mut sections = Vec::new();
    if let Some(ref t) = title {
        sections.push(format!("# {t}"));
    }
    if !abstract_clean.is_empty() {
        sections.push("## Abstract".to_string());
        sections.push(abstract_clean);
    } else if let Some(url) = msg["URL"].as_str() {
        sections.push(format!("No open abstract provided by Crossref. Source URL: {url}"));
    }

    let text = sections.join("\n\n");
    if text.trim().is_empty() {
        return Err("Crossref returned no readable metadata for this DOI".to_string());
    }

    Ok(ParsedDocument {
        title,
        format: "doi".to_string(),
        text,
        detected_arxiv_id: None,
    })
}

fn http_get_text(url: &str) -> Result<String, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "UltraSpeedReader/0.2 (+https://github.com)")
        .call()
        .map_err(|e| format!("Network request failed for {url}: {e}"))?;
    resp.into_string()
        .map_err(|e| format!("Failed reading response body from {url}: {e}"))
}

/// Resolves and fetches a URL, arXiv ID, DOI, or RSS/Atom feed.
pub fn fetch_source(input: &str) -> Result<RemoteResult, String> {
    match detect_source(input) {
        SourceKind::Arxiv { id } => {
            // Try clean HTML5 full text first, then ar5iv, then Atom API abstract
            for html_url in [
                format!("https://arxiv.org/html/{id}"),
                format!("https://ar5iv.labs.arxiv.org/html/{id}"),
            ] {
                if let Ok(html) = http_get_text(&html_url) {
                    let mut doc = parse_html_with_base(&html, Some(&html_url));
                    if doc.text.split_whitespace().count() >= 50 {
                        doc.format = "arxiv".to_string();
                        return Ok(RemoteResult::Document { doc });
                    }
                }
            }
            let api_url = format!("https://export.arxiv.org/api/query?id_list={id}");
            let xml = http_get_text(&api_url)?;
            if let Some((_, items)) = parse_feed_xml(&xml) {
                if let Some(first) = items.into_iter().next() {
                    let body = first.summary.unwrap_or_default();
                    let text = format!("# {}\n\n## Abstract\n\n{}", first.title, body);
                    return Ok(RemoteResult::Document {
                        doc: ParsedDocument {
                            title: Some(first.title),
                            format: "arxiv".to_string(),
                            text,
                            detected_arxiv_id: Some(id),
                        },
                    });
                }
            }
            Err(format!("Could not fetch arXiv paper '{id}'"))
        }
        SourceKind::Doi { doi } => {
            let api_url = format!("https://api.crossref.org/works/{doi}");
            let json_str = http_get_text(&api_url)?;
            let doc = parse_crossref_json(&json_str)?;
            Ok(RemoteResult::Document { doc })
        }
        SourceKind::Url { url } => {
            let body = http_get_text(&url)?;
            if let Some((title, items)) = parse_feed_xml(&body) {
                return Ok(RemoteResult::Feed { title, items });
            }
            let mut doc = parse_html_with_base(&body, Some(&url));
            doc.format = "url".to_string();
            if doc.text.trim().is_empty() {
                return Err("No readable article text found at that URL".to_string());
            }
            Ok(RemoteResult::Document { doc })
        }
        SourceKind::RawText => Err(
            "Input does not look like a URL, arXiv ID (e.g. 2401.12345), or DOI (e.g. 10.1038/...)"
                .to_string(),
        ),
    }
}
