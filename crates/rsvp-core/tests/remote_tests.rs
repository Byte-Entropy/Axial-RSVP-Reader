use rsvp_core::remote::{detect_source, parse_crossref_json, parse_feed_xml, SourceKind};

#[test]
fn detects_arxiv_doi_url_and_raw_text() {
    assert_eq!(
        detect_source("2401.12345"),
        SourceKind::Arxiv {
            id: "2401.12345".into()
        }
    );
    assert_eq!(
        detect_source("arXiv:2401.12345v2"),
        SourceKind::Arxiv {
            id: "2401.12345v2".into()
        }
    );
    assert_eq!(
        detect_source("https://arxiv.org/abs/2305.10601"),
        SourceKind::Arxiv {
            id: "2305.10601".into()
        }
    );
    assert_eq!(
        detect_source("10.1038/s41586-021-03819-2"),
        SourceKind::Doi {
            doi: "10.1038/s41586-021-03819-2".into()
        }
    );
    assert_eq!(
        detect_source("https://doi.org/10.1145/1234567"),
        SourceKind::Doi {
            doi: "10.1145/1234567".into()
        }
    );
    assert_eq!(
        detect_source("https://example.com/blog/post"),
        SourceKind::Url {
            url: "https://example.com/blog/post".into()
        }
    );
    assert_eq!(detect_source("Just some regular text to read"), SourceKind::RawText);
}

#[test]
fn parses_rss_and_atom_feeds() {
    let rss = r#"<?xml version="1.0"?>
    <rss version="2.0"><channel>
      <title>Tech Reading</title>
      <item>
        <title>First Article</title>
        <link>https://example.com/1</link>
        <description>&lt;p&gt;Summary one.&lt;/p&gt;</description>
      </item>
      <item>
        <title>Second Article</title>
        <link>https://example.com/2</link>
      </item>
    </channel></rss>"#;

    let (title, items) = parse_feed_xml(rss).unwrap();
    assert_eq!(title.as_deref(), Some("Tech Reading"));
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title, "First Article");
    assert_eq!(items[0].link, "https://example.com/1");
    assert_eq!(items[0].summary.as_deref(), Some("Summary one."));

    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom">
      <title>Atom Feed</title>
      <entry>
        <title>Paper Title</title>
        <link href="https://arxiv.org/abs/2401.12345"/>
        <summary>Abstract text here.</summary>
      </entry>
    </feed>"#;

    let (atitle, aitems) = parse_feed_xml(atom).unwrap();
    assert_eq!(atitle.as_deref(), Some("Atom Feed"));
    assert_eq!(aitems.len(), 1);
    assert_eq!(aitems[0].link, "https://arxiv.org/abs/2401.12345");
}

#[test]
fn parses_crossref_doi_json() {
    let json = r#"{
      "message": {
        "title": ["Attention Is All You Need"],
        "abstract": "<jats:p>We propose a new simple network architecture.</jats:p>"
      }
    }"#;
    let doc = parse_crossref_json(json).unwrap();
    assert_eq!(doc.format, "doi");
    assert_eq!(doc.title.as_deref(), Some("Attention Is All You Need"));
    assert!(doc.text.contains("We propose a new simple network architecture."));
}
