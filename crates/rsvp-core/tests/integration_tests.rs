use rsvp_core::pacer::{base_delay_ms, clamp_wpm};
use rsvp_core::service::AppService;
use rsvp_core::session::{ReaderSession, ReaderState};
use rsvp_core::storage::{Storage, MAX_HISTORY};
use rsvp_core::tokenizer::{tokenize, PunctuationKind};
use tempfile::TempDir;

#[test]
fn tokenizer_handles_empty_whitespace_and_punctuation() {
    assert!(tokenize("").is_empty());
    assert!(tokenize("   \n\t  ").is_empty());

    let single = tokenize("Hello");
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].text, "Hello");
    assert_eq!(single[0].punctuation, PunctuationKind::None);

    let tokens = tokenize("Wait, stop! Ready; go: café.");
    assert_eq!(tokens.len(), 5);
    assert_eq!(tokens[0].punctuation, PunctuationKind::Comma);
    assert_eq!(tokens[1].punctuation, PunctuationKind::SentenceEnd);
    assert_eq!(tokens[2].punctuation, PunctuationKind::ClauseBreak);
    assert_eq!(tokens[3].punctuation, PunctuationKind::ClauseBreak);
    assert_eq!(tokens[4].punctuation, PunctuationKind::SentenceEnd);
    assert_eq!(tokens[4].char_len, 5); // c, a, f, é, .
}

#[test]
fn pacer_clamps_wpm_and_computes_base_delay() {
    assert_eq!(clamp_wpm(0), 50);
    assert_eq!(clamp_wpm(10), 50);
    assert_eq!(clamp_wpm(260), 260);
    assert_eq!(clamp_wpm(5000), 1500);
    assert_eq!(base_delay_ms(600), 100);
    assert_eq!(base_delay_ms(0), 1200); // clamped to 50 WPM -> 60_000 / 50
}

#[test]
fn session_fixes_all_legacy_playback_bugs() {
    let mut session = ReaderSession::new();

    // Empty / whitespace-only text must be rejected
    assert!(session.start("   ", 260, 0).is_err());

    // Start enters 3-second countdown
    let snap = session.start("one two three", 300, 0).unwrap();
    assert_eq!(snap.state, ReaderState::Countdown { remaining: 3 });

    // Adjusting WPM during countdown does NOT jump to Playing
    let snap = session.set_wpm(400);
    assert_eq!(snap.state, ReaderState::Countdown { remaining: 3 });
    assert_eq!(snap.target_wpm, 400);

    // Stopping during countdown cleanly returns to Idle
    let snap = session.stop();
    assert_eq!(snap.state, ReaderState::Idle);

    // Restarting resets any prior state cleanly
    session.start("alpha beta gamma", 300, 0).unwrap();
    assert_eq!(session.tick_countdown().state, ReaderState::Countdown { remaining: 2 });
    assert_eq!(session.tick_countdown().state, ReaderState::Countdown { remaining: 1 });
    assert_eq!(session.tick_countdown().state, ReaderState::Playing);

    // Advance one word
    let frame1 = session.next_word().unwrap();
    assert_eq!(frame1.word, "alpha");
    assert_eq!(frame1.index, 0);

    // Pause
    let paused = session.pause();
    assert_eq!(paused.state, ReaderState::Paused);

    // Legacy bug: moving speed slider while paused MUST NOT resume playback!
    let still_paused = session.set_wpm(600);
    assert_eq!(still_paused.state, ReaderState::Paused);
    assert_eq!(still_paused.target_wpm, 600);
    assert!(session.next_word().is_none());

    // Resume and finish
    let resumed = session.resume();
    assert_eq!(resumed.state, ReaderState::Playing);
    assert_eq!(session.next_word().unwrap().word, "beta");
    assert_eq!(session.next_word().unwrap().word, "gamma");
    assert!(session.next_word().is_none());
    assert_eq!(session.snapshot().state, ReaderState::Finished);
}

#[test]
fn session_handles_single_word_text_cleanly() {
    let mut session = ReaderSession::new();
    session.start("Solo", 260, 0).unwrap();
    session.tick_countdown();
    session.tick_countdown();
    session.tick_countdown();
    let frame = session.next_word().unwrap();
    assert_eq!(frame.word, "Solo");
    assert_eq!(frame.total, 1);
    assert!(session.next_word().is_none());
    assert_eq!(session.snapshot().state, ReaderState::Finished);
}

#[test]
fn storage_handles_corrupt_json_missing_files_dedup_and_orphan_cleanup() {
    let dir = TempDir::new().unwrap();
    let storage = Storage::new(dir.path().to_path_buf());

    // Corrupt config.json recovers gracefully
    std::fs::write(dir.path().join("config.json"), "{broken json!!!").unwrap();
    let cfg = storage.load_config();
    assert_eq!(cfg.preferences.wpm, 260);
    assert!(cfg.history.is_empty());

    // Save more than MAX_HISTORY unique items -> oldest orphan .txt must be deleted
    let mut ids = Vec::new();
    for i in 0..(MAX_HISTORY + 3) {
        let entry = storage
            .save_to_history(&format!("Unique document number {i} for testing"), 300, i)
            .unwrap();
        ids.push(entry.id);
    }
    let cfg = storage.load_config();
    assert_eq!(cfg.history.len(), MAX_HISTORY);

    // Oldest item's file was removed
    let oldest_file = dir.path().join("library").join(format!("{}.txt", ids[0]));
    assert!(!oldest_file.exists());

    // Missing file recovery
    let newest = &cfg.history[0];
    std::fs::remove_file(dir.path().join("library").join(&newest.filename)).unwrap();
    assert!(storage.load_history_text(&newest.id).is_err());

    // Delete removes metadata cleanly even if file already gone
    storage.delete_history_item(&newest.id).unwrap();
    assert_eq!(storage.load_config().history.len(), MAX_HISTORY - 1);
}

#[test]
fn app_service_end_to_end_persistence_and_resume_flow() {
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());

    let text = "The quick brown fox jumps over the lazy dog";
    svc.start_session(text, 320, None).unwrap();
    svc.tick_countdown();
    svc.tick_countdown();
    svc.tick_countdown();

    assert_eq!(svc.next_word().unwrap().word, "The");
    assert_eq!(svc.next_word().unwrap().word, "quick");
    assert_eq!(svc.next_word().unwrap().word, "brown");

    // Pause saves progress at index 3
    svc.pause_session();
    let cfg = svc.load_config();
    assert_eq!(cfg.history.len(), 1);
    assert_eq!(cfg.history[0].index, 3);
    assert_eq!(cfg.history[0].wpm, 320);

    // Stop and restart same text -> resumes automatically at index 3
    svc.stop_session();
    svc.start_session(text, 350, None).unwrap();
    svc.tick_countdown();
    svc.tick_countdown();
    svc.tick_countdown();
    let resumed_frame = svc.next_word().unwrap();
    assert_eq!(resumed_frame.word, "fox");
    assert_eq!(resumed_frame.index, 3);
}

#[test]
fn app_service_persists_lists_and_deletes_quote_bookmarks() {
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());

    let text = "# Intro\nFirst important insight here. Second sentence follows.";
    svc.start_session(text, 300, Some(0)).unwrap();
    svc.tick_countdown();
    svc.tick_countdown();
    svc.tick_countdown();
    svc.next_word();

    let saved = svc.bookmark_current().unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].sentence, "First important insight here.");
    assert_eq!(saved[0].section_path.as_deref(), Some("Intro"));

    let listed = svc.get_bookmarks();
    assert_eq!(listed.len(), 1);

    let after_del = svc.delete_bookmark(&listed[0].id).unwrap();
    assert!(after_del.is_empty());
}

#[test]
fn storage_sanitizes_markdown_and_reading_time_headers_in_history_snippets() {
    let dir = tempfile::tempdir().unwrap();
    let storage = Storage::new(dir.path().to_path_buf());

    let e1 = storage
        .save_to_history(
            "### **Topic 7A: Foundations of Glacier Science**\n* **Ice fields** cover broad terrain.",
            300,
            0,
        )
        .unwrap();
    assert!(!e1.snippet.contains("###"), "got: {}", e1.snippet);
    assert!(!e1.snippet.contains("**"), "got: {}", e1.snippet);
    assert!(e1.snippet.starts_with("Topic 7A: Foundations"), "got: {}", e1.snippet);

    let e2 = storage
        .save_to_history(
            "Earth Observatory 4 min read\n# Climate Change Pushes Fires to Higher Ground",
            300,
            0,
        )
        .unwrap();
    assert!(!e2.snippet.contains("min read"), "got: {}", e2.snippet);
    assert!(!e2.snippet.contains('#'), "got: {}", e2.snippet);
    assert!(
        e2.snippet.starts_with("Climate Change Pushes Fires"),
        "got: {}",
        e2.snippet
    );

    let cleared = storage.clear_history().unwrap();
    assert!(cleared.history.is_empty(), "clear_history should remove all entries");
}
