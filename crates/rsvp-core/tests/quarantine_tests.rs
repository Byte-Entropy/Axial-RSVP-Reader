use rsvp_core::session::{ReaderSession, ReaderState};
use rsvp_core::tokenizer::{tokenize, TokenKind};

#[test]
fn tokenizer_quarantines_math_blocks_tables_and_emits_section_checkpoints() {
    let doc = "\
# 1. Introduction
Neural networks learn distributed representations from structured datasets across many layers of nonlinear transformations efficiently.

$$E = mc^2 + \\sum_{i=1}^{n} x_i$$

| Model | Accuracy | Latency |
| --- | --- | --- |
| Baseline | 88.2% | 12ms |
| Ours | 94.6% | 8ms |

# 2. Conclusion
Final remarks here.";

    let tokens = tokenize(doc);

    let math_tok = tokens.iter().find(|t| t.kind == TokenKind::MathCard);
    assert!(math_tok.is_some(), "expected MathCard token");
    assert!(math_tok
        .unwrap()
        .card_body
        .as_deref()
        .unwrap()
        .contains("E = mc^2"));

    let table_tok = tokens.iter().find(|t| t.kind == TokenKind::TableCard);
    assert!(table_tok.is_some(), "expected TableCard token");
    assert!(table_tok
        .unwrap()
        .card_body
        .as_deref()
        .unwrap()
        .contains("94.6%"));

    let checkpoint = tokens
        .iter()
        .find(|t| t.kind == TokenKind::SectionCheckpoint);
    assert!(checkpoint.is_some(), "expected SectionCheckpoint token");
    let cp = checkpoint.unwrap();
    assert!(cp
        .card_title
        .as_deref()
        .unwrap()
        .contains("1. Introduction"));
    assert!(cp.card_body.as_deref().unwrap().contains("Key terms:"));
}

#[test]
fn session_auto_pauses_on_math_card_and_resumes_cleanly() {
    let mut session = ReaderSession::new();
    let doc = "Before\n\n$$a^2 + b^2 = c^2$$\n\nAfter";
    session.start(doc, 300, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();

    let f0 = session.next_word().unwrap();
    assert_eq!(f0.word, "Before");
    assert_eq!(f0.state, ReaderState::Playing);

    // Math card auto-pauses the session
    let f1 = session.next_word().unwrap();
    assert_eq!(f1.kind, TokenKind::MathCard);
    assert_eq!(f1.state, ReaderState::Paused);
    assert_eq!(session.state(), ReaderState::Paused);

    // Resuming advances cleanly to "After"
    session.resume();
    let f2 = session.next_word().unwrap();
    assert_eq!(f2.word, "After");
    assert_eq!(f2.state, ReaderState::Playing);
}
