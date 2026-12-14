use rsvp_core::scientific::{apply_scientific_transforms, ScientificConfig};
use rsvp_core::tokenizer::{tokenize, TokenKind};

#[test]
fn academic_noise_filter_tags_citations_and_figure_callouts_as_badges() {
    let cfg = ScientificConfig {
        filter_academic_noise: true,
        phrase_chunking_enabled: false,
        split_long_words_enabled: false,
        long_word_split_threshold: 14,
    };

    let tokens = tokenize("Results [14, 15] confirm (Smith et al., 2024) the trend (Fig. 2).");
    let out = apply_scientific_transforms(tokens, &cfg);

    let badges: Vec<&str> = out
        .iter()
        .filter(|t| t.kind == TokenKind::CitationBadge)
        .map(|t| t.text.as_str())
        .collect();

    assert!(badges.contains(&"[14, 15]"), "expected [14, 15] badge, got {badges:?}");
    assert!(
        badges.iter().any(|b| b.contains("et al.")),
        "expected et al. badge, got {badges:?}"
    );
    assert!(
        badges.iter().any(|b| b.contains("Fig.")),
        "expected Fig. badge, got {badges:?}"
    );
}

#[test]
fn phrase_chunking_groups_common_short_prepositional_pairs() {
    let cfg = ScientificConfig {
        filter_academic_noise: false,
        phrase_chunking_enabled: true,
        split_long_words_enabled: false,
        long_word_split_threshold: 14,
    };

    let tokens = tokenize("Signal in the brain due to noise of a sensor.");
    let out = apply_scientific_transforms(tokens, &cfg);
    let texts: Vec<&str> = out.iter().map(|t| t.text.as_str()).collect();

    assert!(texts.contains(&"in the"), "expected 'in the' chunk, got {texts:?}");
    assert!(texts.contains(&"due to"), "expected 'due to' chunk, got {texts:?}");
    assert!(texts.contains(&"of a"), "expected 'of a' chunk, got {texts:?}");
}

#[test]
fn long_scientific_and_hyphenated_words_split_within_fixation_span() {
    let cfg = ScientificConfig {
        filter_academic_noise: false,
        phrase_chunking_enabled: false,
        split_long_words_enabled: true,
        long_word_split_threshold: 14,
    };

    let tokens = tokenize("electro-encephalography immunohistochemistry");
    let out = apply_scientific_transforms(tokens, &cfg);
    let texts: Vec<&str> = out.iter().map(|t| t.text.as_str()).collect();

    assert!(texts.len() >= 4, "expected compound words to split, got {texts:?}");
    assert_eq!(texts[0], "electro-");
    for chunk in &texts {
        assert!(
            chunk.chars().count() <= 14,
            "chunk '{chunk}' exceeds fixation span"
        );
    }
}
