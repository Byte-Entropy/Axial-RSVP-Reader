use rsvp_core::orp::{split_orp, OrpParts};
use rsvp_core::pacer::{base_delay_ms, effective_wpm, word_delay_ms, PacingConfig};
use rsvp_core::session::ReaderSession;
use rsvp_core::tokenizer::tokenize;

#[test]
fn orp_splits_ascii_and_unicode_words_safely() {
    assert_eq!(
        split_orp(""),
        OrpParts {
            left: "".into(),
            focal: "".into(),
            right: "".into()
        }
    );
    // len 1 -> idx 0
    assert_eq!(
        split_orp("I"),
        OrpParts {
            left: "".into(),
            focal: "I".into(),
            right: "".into()
        }
    );
    // len 2..=5 -> idx 1
    assert_eq!(
        split_orp("fast"),
        OrpParts {
            left: "f".into(),
            focal: "a".into(),
            right: "st".into()
        }
    );
    // len 6..=9 -> idx 2
    assert_eq!(
        split_orp("reading"),
        OrpParts {
            left: "re".into(),
            focal: "a".into(),
            right: "ding".into()
        }
    );
    // len 10..=13 -> idx 3
    assert_eq!(
        split_orp("comprehend"),
        OrpParts {
            left: "com".into(),
            focal: "p".into(),
            right: "rehend".into()
        }
    );
    // len 14+ -> idx 4
    assert_eq!(
        split_orp("internationalization"),
        OrpParts {
            left: "inte".into(),
            focal: "r".into(),
            right: "nationalization".into()
        }
    );
    // Unicode multi-byte chars (Review Focus #1)
    assert_eq!(
        split_orp("café"),
        OrpParts {
            left: "c".into(),
            focal: "a".into(),
            right: "fé".into()
        }
    );
    assert_eq!(
        split_orp("naïve"),
        OrpParts {
            left: "n".into(),
            focal: "a".into(),
            right: "ïve".into()
        }
    );
    assert_eq!(
        split_orp("—hello"),
        OrpParts {
            left: "—h".into(),
            focal: "e".into(),
            right: "llo".into()
        }
    );
}

#[test]
fn soft_start_ramps_logarithmically_and_monotonically() {
    let cfg = PacingConfig {
        soft_start_enabled: true,
        soft_start_words: 15,
        soft_start_ratio: 0.40,
        punctuation_pacing_enabled: false,
    };

    let target = 500;
    let first = effective_wpm(target, 0, &cfg);
    assert_eq!(first, 200); // 40% of 500

    let mut prev = first;
    for step in 1..15 {
        let cur = effective_wpm(target, step, &cfg);
        assert!(cur >= prev, "step {step}: {cur} < {prev}");
        prev = cur;
    }

    // At ramp_words and beyond -> reaches exact target WPM
    assert_eq!(effective_wpm(target, 15, &cfg), target);
    assert_eq!(effective_wpm(target, 40, &cfg), target);

    // Disabled -> immediate target WPM
    let disabled = PacingConfig {
        soft_start_enabled: false,
        ..cfg
    };
    assert_eq!(effective_wpm(target, 0, &disabled), target);
}

#[test]
fn punctuation_pacing_applies_expected_multipliers() {
    let cfg = PacingConfig {
        soft_start_enabled: false,
        soft_start_words: 15,
        soft_start_ratio: 0.40,
        punctuation_pacing_enabled: true,
    };
    let wpm = 600; // base = 100ms
    assert_eq!(base_delay_ms(wpm), 100);

    let tokens = tokenize("hi wait, pause; done. extraordinarily");
    assert_eq!(word_delay_ms(&tokens[0], wpm, &cfg), 100); // plain
    assert_eq!(word_delay_ms(&tokens[1], wpm, &cfg), 130); // comma 1.3x
    assert_eq!(word_delay_ms(&tokens[2], wpm, &cfg), 150); // clause 1.5x
    assert_eq!(word_delay_ms(&tokens[3], wpm, &cfg), 200); // sentence end 2.0x
    assert_eq!(word_delay_ms(&tokens[4], wpm, &cfg), 115); // long word >= 9 chars 1.15x

    // Disabled -> flat base delay
    let flat = PacingConfig {
        punctuation_pacing_enabled: false,
        ..cfg
    };
    assert_eq!(word_delay_ms(&tokens[3], wpm, &flat), 100);
}

#[test]
fn session_wires_orp_soft_start_punctuation_and_speed_samples() {
    let mut session = ReaderSession::new();
    session.configure(
        PacingConfig {
            soft_start_enabled: true,
            soft_start_words: 5,
            soft_start_ratio: 0.40,
            punctuation_pacing_enabled: true,
        },
        true,
    );

    session
        .start("Reading fast, works; brilliantly. Every single word counts!", 500, 0)
        .unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();

    let f0 = session.next_word().unwrap();
    assert_eq!(f0.left, "Re");
    assert_eq!(f0.focal, "a");
    assert_eq!(f0.right, "ding");
    assert_eq!(f0.effective_wpm, 200); // 40% of 500

    let f1 = session.next_word().unwrap();
    assert!(f1.effective_wpm > f0.effective_wpm);
    // "fast," has comma multiplier -> longer than plain base delay at f1.effective_wpm
    assert!(f1.delay_ms > base_delay_ms(f1.effective_wpm));

    let _f2 = session.next_word().unwrap();
    let f3 = session.next_word().unwrap();
    assert!(f3.delay_ms >= base_delay_ms(f3.effective_wpm) * 2 - 2);

    // Pause + Resume restarts soft-start ramp gently
    session.pause();
    session.resume();
    let f4 = session.next_word().unwrap();
    assert_eq!(f4.effective_wpm, 200);

    let snap = session.snapshot();
    assert_eq!(snap.speed_samples.len(), 5);
    assert_eq!(snap.speed_samples[0].wpm, 200);
    assert_eq!(snap.speed_samples[4].wpm, 200);
}

#[test]
fn live_speed_bump_up_ramps_smoothly_while_bump_down_is_immediate() {
    let mut session = ReaderSession::new();
    session.configure(
        PacingConfig {
            soft_start_enabled: false,
            soft_start_words: 10,
            soft_start_ratio: 0.40,
            punctuation_pacing_enabled: false,
        },
        false,
    );

    let words = (0..30).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
    session.start(&words, 300, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();

    // First word plays at 300 WPM
    let f0 = session.next_word().unwrap();
    assert_eq!(f0.effective_wpm, 300);

    // Live bump UP: 300 -> 600 must NOT jump immediately to 600; it must ramp smoothly
    session.set_wpm(600);
    let mut ramped = Vec::new();
    for _ in 0..12 {
        ramped.push(session.next_word().unwrap().effective_wpm);
    }
    assert!(
        ramped[0] < 600,
        "expected gradual ramp-up on first word after bump, got {}",
        ramped[0]
    );
    assert!(ramped[0] >= 300);
    // Monotonically non-decreasing and reaches 600 by end of ramp
    for pair in ramped.windows(2) {
        assert!(pair[1] >= pair[0], "ramp must be monotonic: {ramped:?}");
    }
    assert_eq!(*ramped.last().unwrap(), 600);

    // Live bump DOWN: 600 -> 250 must take effect IMMEDIATELY on the very next word
    session.set_wpm(250);
    let down = session.next_word().unwrap();
    assert_eq!(down.effective_wpm, 250);
}

#[test]
fn user_preferences_persist_theme_and_show_speed_chart_with_defaults() {
    use rsvp_core::storage::{Storage, UserPreferences};
    use tempfile::TempDir;

    let dir = TempDir::new().unwrap();
    let storage = Storage::new(dir.path().to_path_buf());

    // Default config has dark theme and speed chart visible
    let cfg = storage.load_config();
    assert_eq!(cfg.preferences.theme, "dark");
    assert!(cfg.preferences.show_speed_chart);

    // Saving light theme + hidden chart persists cleanly
    let prefs = UserPreferences {
        theme: "light".to_string(),
        show_speed_chart: false,
        ..cfg.preferences
    };
    storage.save_preferences(prefs).unwrap();

    let reloaded = storage.load_config();
    assert_eq!(reloaded.preferences.theme, "light");
    assert!(!reloaded.preferences.show_speed_chart);
}
