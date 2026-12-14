use rsvp_core::ingest::denoise_pdf_text;
use rsvp_core::scientific::{apply_scientific_transforms, ScientificConfig};
use rsvp_core::session::{ReaderSession, ReaderState};
use rsvp_core::tokenizer::{tokenize, TokenKind};

#[test]
fn inline_display_math_mid_sentence_is_quarantined_without_losing_surrounding_prose() {
    let text = "These equations yield $$\\Delta T_c = \\int_0^\\infty f(\\omega) d\\omega$$, which remains invariant.";
    let tokens = tokenize(text);

    let math_idx = tokens
        .iter()
        .position(|t| t.kind == TokenKind::MathCard)
        .expect("expected inline $$...$$ to produce a MathCard");
    assert!(tokens[math_idx]
        .card_body
        .as_deref()
        .unwrap()
        .contains("\\int_0^\\infty"));

    // Surrounding prose before and after must remain normal Word tokens
    let before: Vec<&str> = tokens[..math_idx].iter().map(|t| t.text.as_str()).collect();
    let after: Vec<&str> = tokens[math_idx + 1..].iter().map(|t| t.text.as_str()).collect();
    assert_eq!(before, vec!["These", "equations", "yield"]);
    assert!(after.contains(&"which") && after.contains(&"invariant."));
}

#[test]
fn scientific_transforms_skip_latex_and_code_tokens() {
    let cfg = ScientificConfig {
        filter_academic_noise: true,
        phrase_chunking_enabled: true,
        split_long_words_enabled: true,
        long_word_split_threshold: 14,
    };

    let tokens = tokenize("\\omega^2 \\sinh(x) \\Delta_{eff}^{2} in \\theta_1");
    let out = apply_scientific_transforms(tokens, &cfg);
    let texts: Vec<&str> = out.iter().map(|t| t.text.as_str()).collect();

    assert!(texts.contains(&"\\omega^2"), "LaTeX token was corrupted: {texts:?}");
    assert!(texts.contains(&"\\sinh(x)"), "LaTeX token was corrupted: {texts:?}");
    assert!(
        texts.contains(&"\\Delta_{eff}^{2}"),
        "Long LaTeX token must not be split: {texts:?}"
    );
}

#[test]
fn sentence_preview_rejoins_soft_split_and_hyphenated_words_without_spaces() {
    let mut session = ReaderSession::new();
    session.configure_scientific(ScientificConfig {
        filter_academic_noise: false,
        phrase_chunking_enabled: false,
        split_long_words_enabled: true,
        long_word_split_threshold: 14,
    });

    session
        .start("Quantum renormalization and electro-encephalography work.", 300, 0)
        .unwrap();

    let snap = session.snapshot();
    let preview = snap.current_sentence.unwrap();
    assert!(
        preview.contains("renormalization"),
        "expected 'renormalization' rejoined cleanly, got: {preview}"
    );
    assert!(
        preview.contains("electro-encephalography"),
        "expected 'electro-encephalography' without space after hyphen, got: {preview}"
    );
    assert!(
        !preview.contains("- "),
        "preview must not contain space after hyphen: {preview}"
    );
}

#[test]
fn paused_snapshot_freezes_exact_displayed_word_with_orp_split() {
    let mut session = ReaderSession::new();
    session.configure(Default::default(), true);
    session.start("Reading smoothly works.", 300, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();

    // Word 0 ("Reading") is currently on screen
    let f0 = session.next_word().unwrap();
    assert_eq!(f0.word, "Reading");

    // Pausing freezes the EXACT word on screen ("Reading"), NOT the next word ("smoothly")
    let paused = session.pause();
    assert_eq!(paused.state, ReaderState::Paused);
    assert_eq!(paused.current_word.as_deref(), Some("Reading"));
    assert_eq!(paused.current_left, "Re");
    assert_eq!(paused.current_focal, "a");
    assert_eq!(paused.current_right, "ding");

    // Resuming continues cleanly at "smoothly" without repeating "Reading"
    session.resume();
    let f1 = session.next_word().unwrap();
    assert_eq!(f1.word, "smoothly");
}

#[test]
fn tauri_ingest_and_fetch_commands_are_async_spawn_blocking() {
    let commands_rs = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("src-tauri/src/commands.rs"),
    )
    .unwrap();
    assert!(commands_rs.contains("pub async fn ingest_file"));
    assert!(commands_rs.contains("pub async fn fetch_source"));
    assert!(commands_rs.contains("spawn_blocking"));
}

#[test]
fn pdf_denoiser_strips_arxiv_google_attribution_and_equal_contribution_boilerplate() {
    let raw = "\
Provided proper attribution is provided, Google hereby grants permission to
reproduce the tables and figures in this paper solely for use in journalistic or
scholarly works.
Attention Is All You Need
∗Equal contribution. Listing order is random.
arXiv:1706.03762v7 [cs.CL] 2 Aug 2023
Abstract
The dominant sequence transduction models are based on complex recurrent networks.";

    let cleaned = denoise_pdf_text(raw);
    assert!(!cleaned.contains("Provided proper attribution"));
    assert!(!cleaned.contains("Equal contribution"));
    assert!(!cleaned.contains("arXiv:1706.03762"));
    assert!(cleaned.contains("Attention Is All You Need"));
    assert!(cleaned.contains("The dominant sequence transduction models"));
}
