use std::io::{Cursor, Write};

use rsvp_core::ingest::{denoise_pdf_text, parse_file};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

#[test]
fn parses_markdown_preserving_headings_math_and_tables() {
    let md = "# Overview\nRead **fast** with [links](https://example.com) and `code`.\n\n$$x = y + 1$$\n\n| A | B |\n| - | - |\n| 1 | 2 |\n";
    let doc = parse_file("notes.md", md.as_bytes()).unwrap();
    assert_eq!(doc.format, "markdown");
    assert!(doc.text.contains("# Overview"));
    assert!(doc.text.contains("Read fast with links and code."));
    assert!(doc.text.contains("$$x = y + 1$$"));
    assert!(doc.text.contains("| 1 | 2 |"));
}

#[test]
fn parses_latex_extracting_sections_and_quarantining_equations() {
    let tex = r#"
\documentclass{article}
\title{Fast Reading}
\begin{document}
% comment to ignore
\section{Methods}
We use \textbf{RSVP} \cite{smith2024} for speed.
\begin{equation}
E = mc^2
\end{equation}
\subsection{Metrics}
Accuracy improved.
\end{document}
"#;
    let doc = parse_file("paper.tex", tex.as_bytes()).unwrap();
    assert_eq!(doc.format, "latex");
    assert!(doc.text.contains("# Methods"));
    assert!(doc.text.contains("## Metrics"));
    assert!(doc.text.contains("We use RSVP [smith2024] for speed."));
    assert!(doc.text.contains("E = mc^2"));
    assert!(!doc.text.contains("documentclass"));
    assert!(!doc.text.contains("comment to ignore"));
}

#[test]
fn parses_html_stripping_nav_footer_and_extracting_article() {
    let html = r#"
<html><head><title>Web Article</title><style>body{color:red}</style></head>
<body>
  <nav>Home About Pricing</nav>
  <article>
    <h1>Deep Focus</h1>
    <p>Reading &amp; comprehension improve without clutter.</p>
  </article>
  <footer>Copyright 2026</footer>
</body></html>
"#;
    let doc = parse_file("article.html", html.as_bytes()).unwrap();
    assert_eq!(doc.format, "html");
    assert_eq!(doc.title.as_deref(), Some("Web Article"));
    assert!(doc.text.contains("# Deep Focus"));
    assert!(doc.text.contains("Reading & comprehension improve without clutter."));
    assert!(!doc.text.contains("Pricing"));
    assert!(!doc.text.contains("Copyright 2026"));
}

#[test]
fn parses_epub_zip_in_spine_order() {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        zip.start_file("META-INF/container.xml", opts).unwrap();
        zip.write_all(
            br#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#,
        )
        .unwrap();

        zip.start_file("OEBPS/content.opf", opts).unwrap();
        zip.write_all(
            br#"<package>
              <metadata><dc:title>Book Title</dc:title></metadata>
              <manifest>
                <item id="ch1" href="ch1.xhtml"/>
                <item id="ch2" href="ch2.xhtml"/>
              </manifest>
              <spine><itemref idref="ch1"/><itemref idref="ch2"/></spine>
            </package>"#,
        )
        .unwrap();

        zip.start_file("OEBPS/ch1.xhtml", opts).unwrap();
        zip.write_all(b"<html><body><h1>Chapter One</h1><p>First chapter prose.</p></body></html>")
            .unwrap();

        zip.start_file("OEBPS/ch2.xhtml", opts).unwrap();
        zip.write_all(b"<html><body><h1>Chapter Two</h1><p>Second chapter prose.</p></body></html>")
            .unwrap();

        zip.finish().unwrap();
    }

    let doc = parse_file("book.epub", &buf.into_inner()).unwrap();
    assert_eq!(doc.format, "epub");
    let ch1_pos = doc.text.find("First chapter prose.").unwrap();
    let ch2_pos = doc.text.find("Second chapter prose.").unwrap();
    assert!(ch1_pos < ch2_pos);
    assert!(doc.text.contains("# Chapter One"));
}

#[test]
fn parses_docx_zip_headings_and_paragraphs() {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(
            br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
              <w:body>
                <w:p>
                  <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
                  <w:r><w:t>Project Summary</w:t></w:r>
                </w:p>
                <w:p>
                  <w:r><w:t>Clean extraction from DOCX works.</w:t></w:r>
                </w:p>
              </w:body>
            </w:document>"#,
        )
        .unwrap();
        zip.finish().unwrap();
    }

    let doc = parse_file("report.docx", &buf.into_inner()).unwrap();
    assert_eq!(doc.format, "docx");
    assert!(doc.text.contains("# Project Summary"));
    assert!(doc.text.contains("Clean extraction from DOCX works."));
}

#[test]
fn html_parser_strips_wikipedia_reference_superscripts_and_edit_links() {
    let html = r##"<html><body><main>
      <h2>Glaciers<span class="mw-editsection">[edit]</span></h2>
      <p>Glaciers cover 10% of land<sup class="reference"><a href="#cite_note-1">[1]</a></sup> and store freshwater<sup>[2]</sup> over 10 km<sup>2</sup>.</p>
    </main></body></html>"##;

    let doc = parse_file("wiki.html", html.as_bytes()).unwrap();
    assert!(!doc.text.contains("[1]"), "should strip [1]: {}", doc.text);
    assert!(!doc.text.contains("[2]"), "should strip [2]: {}", doc.text);
    assert!(!doc.text.contains("[edit]"), "should strip [edit]: {}", doc.text);
    assert!(doc.text.contains("Glaciers cover 10% of land"), "got: {}", doc.text);
    assert!(doc.text.contains("km2."), "should preserve math sup: {}", doc.text);
}

#[test]
fn html_parser_extracts_wikipedia_mathml_without_leaking_data_mw_attributes() {
    let html = r##"<html><body><main>
      <p>The Klein-Gordon equation is:</p>
      <span class="mwe-math-element" data-mw='{"parts":[{"template":{"target":{"wt":"Equation"},"params":{"1":{"wt":"<math>\n -\\hbar^2 \\frac{\\partial^2 \\psi}{\\partial t^2} + (\\hbar c)^2 \\nabla^2 \\psi = (mc^2)^2 \\psi\n</math>"}}}}]}'>
        <math alttext="{\displaystyle -\hbar^2 \frac{\partial^2 \psi}{\partial t^2} + (\hbar c)^2 \nabla^2 \psi = (mc^2)^2 \psi}">
          <semantics>
            <mrow><mo>-</mo><mi>ħ</mi><mn>2</mn></mrow>
            <annotation encoding="application/x-tex">{\displaystyle -\hbar^2 \frac{\partial^2 \psi}{\partial t^2} + (\hbar c)^2 \nabla^2 \psi = (mc^2)^2 \psi}</annotation>
          </semantics>
        </math>
      </span>
      <p>With reduced Planck constant <math><semantics><mi>ħ</mi><annotation encoding="application/x-tex">\hbar</annotation></semantics></math>.</p>
    </main></body></html>"##;

    let doc = parse_file("quantum.html", html.as_bytes()).unwrap();
    assert!(!doc.text.contains("data-mw"), "leaked data-mw: {}", doc.text);
    assert!(!doc.text.contains("EquationRef"), "leaked json: {}", doc.text);
    assert!(!doc.text.contains("</math>"), "leaked closing math tag: {}", doc.text);
    assert!(doc.text.contains("$$"), "expected display math block: {}", doc.text);
    assert!(doc.text.contains("\\(\\hbar\\)"), "expected inline hbar: {}", doc.text);

    // Tokenizing the extracted document should quarantine Klein-Gordon as a clean Unicode MathCard
    let tokens = rsvp_core::tokenizer::tokenize(&doc.text);
    let math_card = tokens
        .iter()
        .find(|t| t.kind == rsvp_core::tokenizer::TokenKind::MathCard)
        .expect("expected Klein-Gordon MathCard");
    let body = math_card.card_body.as_deref().unwrap();
    assert!(body.contains("ħ²"), "expected ħ² in MathCard, got: {body}");
    assert!(body.contains("∂² ψ") && body.contains("∂ t²"), "expected clean fraction, got: {body}");
    assert!(body.contains("∇² ψ = (mc²)² ψ"), "got: {body}");
}

#[test]
fn html_parser_extracts_images_videos_and_embeds_and_session_respects_media_toggle() {
    use rsvp_core::ingest::parse_html_with_base;
    use rsvp_core::session::ReaderSession;
    use rsvp_core::tokenizer::TokenKind;

    let html = r##"<html><body><main>
      <p>Intro paragraph.</p>
      <img src="//upload.wikimedia.org/wikipedia/commons/glacier.jpg" alt="Alpine glacier" width="400" height="300" />
      <img src="/tiny-icon.png" width="16" height="16" alt="icon" />
      <iframe src="https://www.youtube.com/embed/dQw4w9WgXcQ" title="Demo video"></iframe>
      <p>Outro paragraph.</p>
    </main></body></html>"##;

    let doc = parse_html_with_base(html, Some("https://en.wikipedia.org/wiki/Glacier"));
    assert!(doc.text.contains("[[MEDIA:image|https://upload.wikimedia.org/wikipedia/commons/glacier.jpg|Alpine glacier]]"));
    assert!(!doc.text.contains("tiny-icon.png"), "tiny icons should be skipped");
    assert!(doc.text.contains("[[MEDIA:video|https://www.youtube.com/embed/dQw4w9WgXcQ|Demo video]]"));

    let mut session = ReaderSession::new();
    session.set_countdown_seconds(0);
    session.set_show_media_cards(true);
    let snap_on = session.start(&doc.text, 300, 0).unwrap();

    session.set_show_media_cards(false);
    let snap_off = session.start(&doc.text, 300, 0).unwrap();
    assert!(snap_on.total > snap_off.total, "media cards should be excluded when toggled off");

    let tokens = rsvp_core::tokenizer::tokenize(&doc.text);
    let media_count = tokens.iter().filter(|t| t.kind == TokenKind::MediaCard).count();
    assert_eq!(media_count, 2);
}

#[test]
fn html_parser_strips_wikipedia_sidebars_navboxes_and_trailing_references_keeping_clean_tables() {
    use rsvp_core::ingest::parse_html_with_base;

    let html = r##"<html><body><main>
      <table class="sidebar vertical-navbox">
        <tr><th>Part of a series on Physics</th></tr>
        <tr><td>Index Outline Branches Acoustics Astrophysics</td></tr>
      </table>
      <h1>Optics</h1>
      <p>Optics is the branch of physics that studies the behaviour and properties of light.</p>
      <p>Geometrical optics models light as rays that travel in straight lines.</p>
      <p>Physical optics accounts for wave effects like interference and diffraction.</p>
      <p>Quantum optics studies light as discrete photons interacting with matter.</p>
      <p>Optical instruments include lenses, mirrors, prisms, and telescopes.</p>
      <p>Refraction bends light when it crosses between media of different indices.</p>
      <p>Dispersion splits white light into its component wavelengths.</p>
      <table class="wikitable">
        <tr><th>Medium</th><th>Index</th></tr>
        <tr><td><p>Vacuum</p></td><td><p>1.00</p></td></tr>
        <tr><td><p>Water</p></td><td><p>1.33</p></td></tr>
      </table>
      <h2>See also</h2>
      <p>Photonics, Laser science</p>
      <h2>References</h2>
      <div class="reflist"><ol><li>Born and Wolf, Principles of Optics.</li></ol></div>
    </main></body></html>"##;

    let doc = parse_html_with_base(html, Some("https://en.wikipedia.org/wiki/Optics"));
    assert!(!doc.text.contains("Part of a series on Physics"), "sidebar leaked: {}", doc.text);
    assert!(!doc.text.contains("Acoustics"), "sidebar nav leaked: {}", doc.text);
    assert!(!doc.text.contains("See also"), "trailing See also leaked: {}", doc.text);
    assert!(!doc.text.contains("Born and Wolf"), "references leaked: {}", doc.text);
    assert!(doc.text.contains("| Medium | Index |"), "real wikitable missing: {}", doc.text);
    assert!(doc.text.contains("| Vacuum | 1.00 |"), "table cell broke across lines: {}", doc.text);
}

#[test]
fn parses_rtf_stripping_control_words() {
    let rtf = br"{\rtf1\ansi{\fonttbl\f0 Arial;}Hello \b bold\b0  world.\par Second paragraph.}";
    let doc = parse_file("memo.rtf", rtf).unwrap();
    assert_eq!(doc.format, "rtf");
    assert!(doc.text.contains("Hello bold world."));
    assert!(doc.text.contains("Second paragraph."));
    assert!(!doc.text.contains("Arial"));
}

#[test]
fn pdf_denoiser_strips_running_headers_page_numbers_and_references() {
    let raw = "\
Journal of Speed Reading 2026
1
First page body content here.
Journal of Speed Reading 2026
2
Second page body content here.
Journal of Speed Reading 2026
3
Third page body content here.
References
[1] Doe, J. 2020. Some cited paper.";

    let cleaned = denoise_pdf_text(raw);
    assert!(!cleaned.contains("Journal of Speed Reading 2026"));
    assert!(!cleaned.contains("Some cited paper"));
    assert!(cleaned.contains("First page body content here."));
    assert!(cleaned.contains("Third page body content here."));
}

#[test]
fn pdf_line_unwrapping_dehyphenates_and_detects_arxiv_id() {
    use rsvp_core::ingest::detect_arxiv_id_in_pdf;

    let raw = "\
Abstract
The dominant trans-
former architecture scales cleanly
across long sequences.

1 Introduction
Recurrent models are slow.";

    let cleaned = denoise_pdf_text(raw);
    assert!(cleaned.contains("# Abstract"), "expected heading promotion: {cleaned}");
    assert!(
        cleaned.contains("The dominant transformer architecture scales cleanly across long sequences."),
        "expected de-hyphenation and unwrapped lines: {cleaned}"
    );
    assert!(cleaned.contains("# 1 Introduction"));

    assert_eq!(
        detect_arxiv_id_in_pdf("1706.03762.pdf", "hello").as_deref(),
        Some("1706.03762")
    );
    assert_eq!(
        detect_arxiv_id_in_pdf("paper.pdf", "arXiv:2401.12345v2 [cs.CL]").as_deref(),
        Some("2401.12345v2")
    );
}

#[test]
fn two_column_pdf_bounding_box_sorter_reads_left_column_before_right_column() {
    use rsvp_core::ingest::{sort_positioned_spans, PositionedSpan};

    // Simulated IEEE/ACM 612pt-wide page with interleaved stream order
    let spans = vec![
        PositionedSpan { x: 180.0, y: 740.0, text: "Paper Title".into() },
        // Interleaved left & right columns sharing the same y coordinates
        PositionedSpan { x: 50.0, y: 680.0, text: "Left line 1".into() },
        PositionedSpan { x: 320.0, y: 680.0, text: "Right line 1".into() },
        PositionedSpan { x: 50.0, y: 660.0, text: "Left line 2".into() },
        PositionedSpan { x: 320.0, y: 660.0, text: "Right line 2".into() },
        PositionedSpan { x: 50.0, y: 640.0, text: "Left line 3".into() },
        PositionedSpan { x: 320.0, y: 640.0, text: "Right line 3".into() },
        PositionedSpan { x: 50.0, y: 620.0, text: "Left line 4".into() },
        PositionedSpan { x: 320.0, y: 620.0, text: "Right line 4".into() },
    ];

    let (is_two_col, text) = sort_positioned_spans(&spans, 612.0);
    assert!(is_two_col, "expected dual-column layout detected");

    let pos_title = text.find("Paper Title").unwrap();
    let pos_l1 = text.find("Left line 1").unwrap();
    let pos_l4 = text.find("Left line 4").unwrap();
    let pos_r1 = text.find("Right line 1").unwrap();
    let pos_r4 = text.find("Right line 4").unwrap();

    assert!(pos_title < pos_l1);
    assert!(pos_l1 < pos_l4);
    assert!(pos_l4 < pos_r1, "entire left column must precede right column:\n{text}");
    assert!(pos_r1 < pos_r4);
}
