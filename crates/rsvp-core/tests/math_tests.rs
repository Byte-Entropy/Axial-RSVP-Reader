use rsvp_core::math::render_inline_latex_unicode;
use rsvp_core::tokenizer::{tokenize, TokenKind};

#[test]
fn short_inline_latex_renders_clean_unicode_symbols() {
    assert_eq!(render_inline_latex_unicode("\\alpha"), "α");
    assert_eq!(render_inline_latex_unicode("O(n^2)"), "O(n²)");
    assert_eq!(render_inline_latex_unicode("x_i + y_j"), "xᵢ + yⱼ");
    assert_eq!(render_inline_latex_unicode("d_{model}"), "d_model");
    assert_eq!(render_inline_latex_unicode("\\omega \\to \\infty"), "ω → ∞");
}

#[test]
fn tokenizer_renders_short_inline_math_and_quarantines_long_inline_math() {
    let text = "With rate $\\alpha$, complexity $O(n^2)$ and $\\Delta T_c = \\int_0^\\infty \\alpha^2 F(\\omega) d\\omega$ holds.";
    let tokens = tokenize(text);

    let texts: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
    assert!(texts.contains(&"α,"), "expected 'α,', got {texts:?}");
    assert!(texts.contains(&"O(n²)"), "expected 'O(n²)', got {texts:?}");

    let math_cards: Vec<_> = tokens
        .iter()
        .filter(|t| t.kind == TokenKind::MathCard)
        .collect();
    assert_eq!(math_cards.len(), 1, "expected long inline math quarantined");
    let body = math_cards[0].card_body.as_deref().unwrap();
    assert!(body.contains("Δ") && body.contains("∫₀"), "expected rendered Unicode math, got: {body}");
}

#[test]
fn display_math_card_renders_unicode_and_appears_as_pill_in_sentence_preview() {
    use rsvp_core::session::ReaderSession;

    let mut session = ReaderSession::new();
    session
        .start(
            "These equations yield $$\\Delta T_c = \\frac{\\alpha}{2} \\int_0^\\infty \\sinh(\\omega) d\\omega$$, which remains invariant.",
            300,
            0,
        )
        .unwrap();

    let snap = session.snapshot();
    let preview = snap.current_sentence.unwrap();
    assert!(preview.contains("[Math]"), "expected [Math] pill in preview: {preview}");
    let math_span = snap
        .current_sentence_tokens
        .iter()
        .find(|s| s.is_math)
        .expect("expected clickable math span");
    assert_eq!(math_span.text, "[Math]");

    let jumped = session.jump_to_index(math_span.index);
    let body = jumped.current_card_body.unwrap();
    assert!(body.contains("Δ"), "got: {body}");
    assert!(body.contains("(α) / (2)"), "got: {body}");
    assert!(body.contains("∫₀"), "got: {body}");
    assert!(body.contains("sinh(ω)"), "got: {body}");
}

#[test]
fn currency_dollar_signs_are_not_misread_as_math() {
    let text = "The model cost $100 to train and $50 to fine-tune.";
    let tokens = tokenize(text);
    // Single $100 ... $50 has spaces before second $, so currency stays prose
    assert!(tokens.iter().all(|t| t.kind == TokenKind::Word));
}

#[test]
fn paren_latex_inline_delimiters_and_double_escaped_render_cleanly() {
    let text = "\
#### **1. Formation of Glacial Ice & Glacier Types**
* Snow (\\\\(50\\text{–}400\\text{ kg/m}^3\\\\)): Low density.
* Firn (\\(400\\text{–}830\\text{ kg/m}^3\\)): Forms after 1 year.
* Alpine glaciers (10s of \\(\\text{km}^2\\)): Mountain valley.";

    let tokens = tokenize(text);
    let texts: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
    assert!(
        texts.contains(&"(50–400 kg/m³):"),
        "expected rendered double-escaped inline math, got {texts:?}"
    );
    assert!(
        texts.contains(&"(400–830 kg/m³):"),
        "expected rendered single-escaped inline math, got {texts:?}"
    );
    assert!(
        texts.contains(&"km²):"),
        "expected rendered km², got {texts:?}"
    );
    // Heading should strip surrounding ** markers
    assert_eq!(
        tokens[0].section_path.as_deref(),
        Some("1. Formation of Glacial Ice & Glacier Types")
    );
    // Bullet prefixes and inline ** bold markers should be stripped
    assert!(!texts.contains(&"*"), "bullet '*' should be stripped: {texts:?}");
    assert!(
        texts.iter().all(|t| !t.contains("**")),
        "inline '**' markers should be stripped: {texts:?}"
    );
}
