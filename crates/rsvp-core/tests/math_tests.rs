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
    assert!(math_cards[0]
        .card_body
        .as_deref()
        .unwrap()
        .contains("\\int_0^\\infty"));
}

#[test]
fn currency_dollar_signs_are_not_misread_as_math() {
    let text = "The model cost $100 to train and $50 to fine-tune.";
    let tokens = tokenize(text);
    // Single $100 ... $50 has spaces before second $, so currency stays prose
    assert!(tokens.iter().all(|t| t.kind == TokenKind::Word));
}
