use rsvp_core::pacer::PacingConfig;
use rsvp_core::session::ReaderSession;

#[test]
fn sentence_and_paragraph_rewind_snap_cleanly_and_trigger_speed_dip_recovery() {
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

    let text = "# 1. Intro\n## Background\nFirst sentence here. Second sentence follows now.\n\nNew paragraph starts here. Final sentence ends it.";
    session.start(text, 500, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();

    // Advance into the second sentence ("First", "sentence", "here.", "Second", "sentence")
    for _ in 0..5 {
        let f = session.next_word().unwrap();
        assert_eq!(f.section_path.as_deref(), Some("1. Intro > Background"));
    }
    assert_eq!(session.snapshot().effective_wpm, 500);

    // Sentence rewind snaps back to start of second sentence ("Second") and dips speed by 20% (500 -> 400)
    let snap = session.step_sentence(-1);
    assert_eq!(snap.current_word.as_deref(), Some("Second"));
    assert_eq!(
        snap.current_sentence.as_deref(),
        Some("Second sentence follows now.")
    );

    let dipped = session.next_word().unwrap();
    assert_eq!(dipped.word, "Second");
    assert_eq!(dipped.effective_wpm, 400); // 20% dip from 500

    // Subsequent words ramp back up toward 500
    let next = session.next_word().unwrap();
    assert!(next.effective_wpm > 400 && next.effective_wpm <= 500);

    // Jump forward to next paragraph
    let para_snap = session.step_paragraph(1);
    assert_eq!(para_snap.current_word.as_deref(), Some("New"));
    assert_eq!(
        para_snap.current_sentence.as_deref(),
        Some("New paragraph starts here.")
    );

    // Jump back to previous paragraph
    let prev_para = session.step_paragraph(-1);
    assert_eq!(prev_para.current_word.as_deref(), Some("First"));
}

#[test]
fn step_word_backward_also_triggers_speed_dip_recovery() {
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

    session
        .start("one two three four five six seven eight nine ten", 400, 0)
        .unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();

    for _ in 0..6 {
        session.next_word();
    }
    assert_eq!(session.snapshot().effective_wpm, 400);

    // Step back 3 words -> dips to 80% of 400 = 320 WPM
    session.step_word(-3);
    let f = session.next_word().unwrap();
    assert_eq!(f.effective_wpm, 320);
}

#[test]
fn session_builds_table_of_contents_with_indices_and_percentages() {
    let mut session = ReaderSession::new();
    let doc = "# 1. Intro\nAlpha beta gamma delta.\n\n# 2. Methods\nEpsilon zeta eta theta.\n\n## 2.1 Details\nIota kappa.";
    let snap = session.start(doc, 300, 0).unwrap();

    assert_eq!(snap.toc.len(), 3);
    assert_eq!(snap.toc[0].section_path, "1. Intro");
    assert_eq!(snap.toc[0].index, 0);
    assert_eq!(snap.toc[1].section_path, "2. Methods");
    assert!(snap.toc[1].index > snap.toc[0].index);
    assert_eq!(snap.toc[2].section_path, "2. Methods > 2.1 Details");
    assert!(snap.toc[2].percent > snap.toc[1].percent);
}

#[test]
fn repeated_forward_sentence_and_paragraph_steps_advance_every_time() {
    let mut session = ReaderSession::new();
    let doc = "First one. Second two. Third three.\n\nPara two starts. Para two second.\n\nPara three starts.";
    session.start(doc, 300, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();
    session.pause();

    // Repeated sentence++ must advance cleanly through every sentence
    let s1 = session.step_sentence(1);
    assert_eq!(s1.current_word.as_deref(), Some("Second"));
    let s2 = session.step_sentence(1);
    assert_eq!(s2.current_word.as_deref(), Some("Third"));
    let s3 = session.step_sentence(1);
    assert_eq!(s3.current_word.as_deref(), Some("Para"));

    // Reset to start and test repeated paragraph++
    session.jump_to_index(0);
    let p1 = session.step_paragraph(1);
    assert_eq!(p1.current_word.as_deref(), Some("Para"));
    let p2 = session.step_paragraph(1);
    assert_eq!(p2.current_word.as_deref(), Some("Para"));
    assert!(p2.index > p1.index, "second para++ must advance past para 2 (p1={}, p2={})", p1.index, p2.index);
}

#[test]
fn step_seconds_jumps_proportional_to_wpm() {
    let mut session = ReaderSession::new();
    let doc = (0..100).map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ");
    // 300 WPM = 5 words/sec -> +5s = +25 words
    session.start(&doc, 300, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();
    session.pause();

    let fwd = session.step_seconds(5);
    assert_eq!(fwd.index, 25);

    let back = session.step_seconds(-5);
    assert_eq!(back.index, 0);
}

#[test]
fn snapshot_includes_prev_and_next_sentence_tokens_and_supports_resume_countdown() {
    use rsvp_core::session::ReaderState;

    let mut session = ReaderSession::new();
    session.set_countdown_seconds(2);
    session.set_resume_countdown(true);
    session
        .start("First sentence here. Second sentence middle. Third sentence end.", 300, 0)
        .unwrap();
    session.tick_countdown();
    session.tick_countdown();
    // Advance into middle sentence
    session.step_sentence(1);
    let paused = session.pause();

    let prev_words: Vec<&str> = paused.prev_sentence_tokens.iter().map(|s| s.text.as_str()).collect();
    let cur_words: Vec<&str> = paused.current_sentence_tokens.iter().map(|s| s.text.as_str()).collect();
    let next_words: Vec<&str> = paused.next_sentence_tokens.iter().map(|s| s.text.as_str()).collect();

    assert_eq!(prev_words, vec!["First", "sentence", "here."]);
    assert_eq!(cur_words, vec!["Second", "sentence", "middle."]);
    assert_eq!(next_words, vec!["Third", "sentence", "end."]);

    // Resume with resume_countdown_enabled -> enters Countdown(2) before Playing
    let resumed = session.resume();
    assert_eq!(resumed.state, ReaderState::Countdown { remaining: 2 });
    assert_eq!(session.tick_countdown().state, ReaderState::Countdown { remaining: 1 });
    assert_eq!(session.tick_countdown().state, ReaderState::Playing);
}

#[test]
fn get_sentence_range_supports_bidirectional_infinite_scrolling() {
    let mut session = ReaderSession::new();
    let doc = (0..12)
        .map(|i| format!("Sentence number {i} here."))
        .collect::<Vec<_>>()
        .join(" ");
    session.start(&doc, 300, 0).unwrap();
    session.jump_to_index(20); // inside sentence 5

    let window = session.get_sentence_range(2, 8);
    assert_eq!(window.len(), 7);
    assert_eq!(window.first().unwrap().sentence_idx, 2);
    assert_eq!(window.last().unwrap().sentence_idx, 8);
    assert!(window.iter().any(|g| g.sentence_idx == 5 && g.is_current));
}

#[test]
fn tokenizer_drops_bare_hash_lines_and_rejects_false_positive_sentence_headings() {
    let text = "\
# True Heading
##
####
####
##
## Wildfires and
## Extreme wildfire activity has more than doubled worldwide.
Body text continues cleanly here.
###";

    let mut session = ReaderSession::new();
    let snap = session.start(text, 300, 0).unwrap();

    // Only "True Heading" should appear in TOC
    assert_eq!(snap.toc.len(), 1, "expected 1 TOC entry, got: {:?}", snap.toc);
    assert_eq!(snap.toc[0].title, "True Heading");

    // No bare '#', '##', '###', '####' tokens should slip through into playback
    let tokens = rsvp_core::tokenizer::tokenize(text);
    let texts: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
    assert!(
        texts.iter().all(|t| !t.chars().all(|c| c == '#')),
        "bare hash token slipped through: {texts:?}"
    );
    assert!(texts.contains(&"Extreme"), "rejected heading sentence should still be readable prose");
}
