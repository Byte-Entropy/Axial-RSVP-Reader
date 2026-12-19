use std::io::{Cursor, Write};

use rsvp_core::ingest::decode_base64;
use rsvp_core::service::AppService;
use rsvp_core::session::ReaderSession;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn build_test_epub(title: &str, author: &str, chapters: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();

        zip.start_file("META-INF/container.xml", opts).unwrap();
        zip.write_all(
            br#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#,
        )
        .unwrap();

        let mut manifest_items = String::new();
        let mut spine_items = String::new();
        for i in 0..chapters.len() {
            manifest_items.push_str(&format!(
                r#"<item id="ch{i}" href="ch{i}.xhtml" media-type="application/xhtml+xml"/>"#
            ));
            spine_items.push_str(&format!(r#"<itemref idref="ch{i}"/>"#));
        }

        let opf = format!(
            r#"<package>
              <metadata>
                <dc:title>{title}</dc:title>
                <dc:creator>{author}</dc:creator>
              </metadata>
              <manifest>{manifest_items}</manifest>
              <spine>{spine_items}</spine>
            </package>"#
        );
        zip.start_file("OEBPS/content.opf", opts).unwrap();
        zip.write_all(opf.as_bytes()).unwrap();

        for (i, (ch_title, ch_body)) in chapters.iter().enumerate() {
            zip.start_file(format!("OEBPS/ch{i}.xhtml"), opts).unwrap();
            let xhtml = format!(
                "<html><head><title>{ch_title}</title></head><body><h1>{ch_title}</h1><p>{ch_body}</p></body></html>"
            );
            zip.write_all(xhtml.as_bytes()).unwrap();
        }

        zip.finish().unwrap();
    }
    buf.into_inner()
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[test]
fn base64_decoder_roundtrips_arbitrary_binary_payloads() {
    let payload: Vec<u8> = (0u8..=255).collect();
    let encoded = encode_base64(&payload);
    let decoded = decode_base64(&encoded).unwrap();
    assert_eq!(decoded, payload);
}

#[test]
fn epub_book_imports_into_chapter_disk_cache_and_resumes_progress() {
    let dir = TempDir::new().unwrap();
    let mut service = AppService::new(dir.path().to_path_buf());
    let mut prefs = service.load_config().preferences;
    prefs.countdown_seconds = 0;
    service.save_preferences(prefs).unwrap();

    let epub_bytes = build_test_epub(
        "The Hitchhiker's Guide to the Galaxy",
        "Douglas Adams",
        &[
            ("Chapter 1", "Far out in the uncharted backwaters of the unfashionable end of the western spiral arm."),
            ("Chapter 2", "Ford Prefect knew where his towel was at every single moment in space."),
            ("Chapter 3", "The ships hung in the sky in much the same way that bricks do not."),
        ],
    );

    let indexed = service
        .import_book_b64("thhgttg.epub", &encode_base64(&epub_bytes))
        .unwrap();

    assert_eq!(indexed.summary.title, "The Hitchhiker's Guide to the Galaxy");
    assert_eq!(indexed.summary.author.as_deref(), Some("Douglas Adams"));
    assert_eq!(indexed.summary.format, "epub");
    assert_eq!(indexed.chapters.len(), 3);
    assert_eq!(indexed.chapters[0].title, "Chapter 1");
    assert_eq!(indexed.chapters[1].title, "Chapter 2");

    // Verify catalog lists the book without loading chapter bodies
    let catalog = service.list_books();
    assert_eq!(catalog.total_books, 1);
    assert!(catalog.cached_chapters_in_ram >= 1);

    // Open Chapter 1 and read a few words, then pause -> progress persists
    let started = service
        .open_book_chapter(&indexed.summary.id, Some(0), Some(0), Some(420))
        .unwrap();
    assert_eq!(started.book.chapter_index, 0);
    assert!(started.book.has_next_chapter);
    assert!(!started.book.has_prev_chapter);

    for _ in 0..4 {
        assert!(service.next_word().is_some());
    }
    service.pause_session();

    // Opening Chapter 2 warms RAM cache and updates chapter index
    let ch2 = service
        .open_book_chapter(&indexed.summary.id, Some(1), Some(0), None)
        .unwrap();
    assert_eq!(ch2.book.chapter_index, 1);
    assert!(ch2.book.has_prev_chapter);
    assert!(ch2.book.has_next_chapter);

    for _ in 0..3 {
        assert!(service.next_word().is_some());
    }
    service.stop_session();

    // Restarting AppService reloads exact saved chapter + word progress from disk index
    let mut service2 = AppService::new(dir.path().to_path_buf());
    let reloaded = service2.get_book_index(&indexed.summary.id).unwrap();
    assert_eq!(reloaded.summary.current_chapter, 1);
    assert_eq!(reloaded.summary.current_word_index, 3);
    assert_eq!(reloaded.summary.wpm, 420);

    // Deleting the book removes it from catalog and clears disk cache
    let after_del = service2.delete_book(&indexed.summary.id).unwrap();
    assert_eq!(after_del.total_books, 0);
    assert!(service2.get_book_index(&indexed.summary.id).is_err());
}

#[test]
fn massive_unheaded_text_book_auto_segments_into_fast_cached_chunks() {
    let dir = TempDir::new().unwrap();
    let mut service = AppService::new(dir.path().to_path_buf());

    // Simulate a long ~10,000-word manuscript with no explicit chapter headings
    let para = "The Babel fish is small, yellow, leech-like, and probably the oddest thing in the Universe. ";
    let mut full = String::new();
    for i in 0..140 {
        for _ in 0..5 {
            full.push_str(para);
        }
        full.push_str(&format!("Paragraph {i}.\n\n"));
    }

    let indexed = service.import_book("giant_novel.txt", full.as_bytes()).unwrap();
    assert!(
        indexed.chapters.len() >= 3,
        "expected long document to segment into multiple cached chunks, got {}",
        indexed.chapters.len()
    );
    assert_eq!(indexed.summary.title, "giant novel");

    // Re-importing the exact same bytes deduplicates cleanly
    let reimported = service.import_book("giant_novel.txt", full.as_bytes()).unwrap();
    assert_eq!(reimported.summary.id, indexed.summary.id);
    assert_eq!(service.list_books().total_books, 1);
}

#[test]
fn indexed_session_sentence_and_paragraph_navigation_handles_long_chapters_accurately() {
    let mut text = String::new();
    for p in 0..80 {
        text.push_str(&format!(
            "Paragraph {p} first sentence ends here. Second sentence of paragraph {p} finishes now.\n\n"
        ));
    }

    let mut session = ReaderSession::new();
    session.set_countdown_seconds(0);
    let snap = session.start(&text, 400, 0).unwrap();
    assert!(snap.total > 800);

    let s1 = session.step_sentence(1);
    assert_eq!(s1.current_sentence_idx, 1);
    let p1 = session.step_paragraph(1);
    assert!(p1.current_sentence.as_deref().unwrap_or("").contains("Paragraph 1"));

    let range = session.get_sentence_range(0, 4);
    assert_eq!(range.len(), 5);
}

#[test]
fn pinned_history_survives_clear_and_eviction_and_backup_roundtrips() {
    let dir1 = TempDir::new().unwrap();
    let mut svc1 = AppService::new(dir1.path().to_path_buf());
    let mut prefs = svc1.load_config().preferences;
    prefs.countdown_seconds = 0;
    prefs.wpm = 480;
    svc1.save_preferences(prefs).unwrap();

    // Save a favorite text and pin it
    svc1.start_session("Favorite timeless prose to keep forever.", 480, Some(0)).unwrap();
    svc1.stop_session();
    let fav_id = svc1.load_config().history[0].id.clone();
    let after_pin = svc1.toggle_pin_history_item(&fav_id).unwrap();
    assert!(after_pin.history[0].pinned);

    // Add 12 unpinned items (> MAX_HISTORY=10) -> pinned item must survive eviction
    for i in 0..12 {
        svc1.start_session(&format!("Ephemeral article number {i} for testing."), 300, Some(0))
            .unwrap();
        svc1.stop_session();
    }
    let cfg = svc1.load_config();
    assert!(cfg.history.iter().any(|h| h.id == fav_id && h.pinned));
    assert_eq!(cfg.history[0].id, fav_id, "pinned item should float to top");

    // Clear history removes unpinned items only
    let after_clear = svc1.clear_history().unwrap();
    assert_eq!(after_clear.history.len(), 1);
    assert_eq!(after_clear.history[0].id, fav_id);

    // Add a bookmark and export JSON backup
    svc1.start_session("Favorite timeless prose to keep forever.", 480, Some(0)).unwrap();
    svc1.bookmark_current().unwrap();
    svc1.stop_session();

    let backup_json = svc1.export_backup_json().unwrap();
    assert!(backup_json.contains("Favorite timeless prose"));

    // Import into a brand-new device directory
    let dir2 = TempDir::new().unwrap();
    let mut svc2 = AppService::new(dir2.path().to_path_buf());
    let summary = svc2.import_backup_json(&backup_json).unwrap();
    assert_eq!(summary.history_imported, 1);
    assert_eq!(summary.bookmarks_imported, 1);
    let restored = svc2.load_config();
    assert_eq!(restored.history.len(), 1);
    assert!(restored.history[0].pinned);
    assert_eq!(restored.bookmarks.len(), 1);
}

#[test]
fn epub_toc_ncx_titles_zlib_cache_and_chunked_streaming_upload_work() {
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
              <metadata><dc:title>Guide</dc:title><dc:creator>Douglas Adams</dc:creator></metadata>
              <manifest>
                <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
                <item id="c1" href="part1.xhtml" media-type="application/xhtml+xml"/>
                <item id="c2" href="part2.xhtml" media-type="application/xhtml+xml"/>
              </manifest>
              <spine><itemref idref="c1"/><itemref idref="c2"/></spine>
            </package>"#,
        )
        .unwrap();
        zip.start_file("OEBPS/toc.ncx", opts).unwrap();
        zip.write_all(
            br#"<ncx><navMap>
              <navPoint id="n1"><navLabel><text>I. Earth Demolition</text></navLabel><content src="part1.xhtml#top"/></navPoint>
              <navPoint id="n2"><navLabel><text>II. Heart of Gold</text></navLabel><content src="part2.xhtml"/></navPoint>
            </navMap></ncx>"#,
        )
        .unwrap();
        zip.start_file("OEBPS/part1.xhtml", opts).unwrap();
        zip.write_all(b"<html><body><p>Bulldozers waited outside Arthur Dent's house.</p></body></html>")
            .unwrap();
        zip.start_file("OEBPS/part2.xhtml", opts).unwrap();
        zip.write_all(b"<html><body><p>Infinite improbability drive engaged cleanly.</p></body></html>")
            .unwrap();
        zip.finish().unwrap();
    }
    let epub_bytes = buf.into_inner();

    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());

    // Stream upload in 3 chunks
    let up_id = svc.begin_file_upload("guide.epub").unwrap();
    let third = epub_bytes.len() / 3;
    svc.append_file_chunk(&up_id, &encode_base64(&epub_bytes[..third])).unwrap();
    svc.append_file_chunk(&up_id, &encode_base64(&epub_bytes[third..third * 2])).unwrap();
    svc.append_file_chunk(&up_id, &encode_base64(&epub_bytes[third * 2..])).unwrap();

    let indexed = svc.finish_book_upload(&up_id).unwrap();
    assert_eq!(indexed.chapters.len(), 2);
    assert_eq!(indexed.chapters[0].title, "I. Earth Demolition");
    assert_eq!(indexed.chapters[1].title, "II. Heart of Gold");

    // Verify chapters are stored as deflate-compressed .zlib files on disk
    let zlib_ch0 = dir
        .path()
        .join("books")
        .join(&indexed.summary.id)
        .join("chapters")
        .join("0000.zlib");
    assert!(zlib_ch0.exists(), "expected compressed chapter cache file");

    // Search across compressed chapters finds exact match
    let hits = svc.search_book(&indexed.summary.id, "improbability", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].chapter_index, 1);
    assert_eq!(hits[0].chapter_title, "II. Heart of Gold");
}

#[test]
fn hybrid_ocr_status_and_lazy_chapter_hydration_persist_to_compressed_cache() {
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());

    let cap = svc.get_ocr_status();
    assert!(!cap.engine.is_empty());

    // Import a book and hydrate Chapter 0 via OCR text -> replaces cache & updates word count
    let indexed = svc
        .import_book("scan_demo.txt", b"Chapter 1\nPlaceholder text.\n\nChapter 2\nSecond chapter.")
        .unwrap();
    let hydrated = svc
        .hydrate_chapter_ocr(
            &indexed.summary.id,
            0,
            "Hydrated scanned text recovered cleanly by hybrid OCR engine.".to_string(),
        )
        .unwrap();
    assert!(!hydrated.chapters[0].needs_ocr);
    assert!(hydrated.chapters[0].word_count >= 8);
    assert!(hydrated.chapters[0].preview.contains("Hydrated scanned text"));

    let hits = svc.search_book(&indexed.summary.id, "recovered", 5).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].chapter_index, 0);
}

#[test]
fn batched_word_prefetch_and_cursor_rewind_preserve_exact_resume_position() {
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());
    let mut cfg = svc.load_config().preferences;
    cfg.countdown_seconds = 0;
    svc.save_preferences(cfg).unwrap();

    svc.start_session(
        "one two three four five six seven eight nine ten eleven twelve",
        300,
        Some(0),
    )
    .unwrap();

    let batch = svc.next_words(8);
    assert_eq!(batch.len(), 8);
    assert_eq!(batch[0].word, "one");
    assert_eq!(batch[2].word, "three");

    // Simulate user pausing right after rendering word index 2 ("three"), discarding 5 unconsumed frames
    let unconsumed_ms: u64 = batch[3..].iter().map(|f| f.delay_ms).sum();
    svc.sync_prefetch_cursor(2, 5, unconsumed_ms);
    let paused = svc.pause_session();
    assert_eq!(paused.current_word.as_deref(), Some("three"));
    assert_eq!(paused.stats.words_read, 3);

    // Resuming delivers word index 3 ("four") with zero skipped words
    svc.resume_session();
    let next_batch = svc.next_words(2);
    assert_eq!(next_batch[0].word, "four");
    assert_eq!(next_batch[1].word, "five");
}

#[test]
fn unified_book_wide_bookmarks_aggregate_across_chapters_and_delete() {
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());
    let mut cfg = svc.load_config().preferences;
    cfg.countdown_seconds = 0;
    svc.save_preferences(cfg).unwrap();

    let book = svc
        .import_book(
            "galaxy_notes.txt",
            b"Chapter 1\nSpace is big really big.\n\nChapter 2\nSo long and thanks for all the fish.",
        )
        .unwrap();

    svc.open_book_chapter(&book.summary.id, Some(1), Some(0), None)
        .unwrap();
    let _ = svc.next_word();
    svc.bookmark_current().unwrap();

    svc.open_book_chapter(&book.summary.id, Some(0), Some(0), None)
        .unwrap();
    let _ = svc.next_word();
    svc.bookmark_current().unwrap();

    let all = svc.get_book_bookmarks(&book.summary.id).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].chapter_index, 0);
    assert!(all[0].sentence.contains("Space"));
    assert_eq!(all[1].chapter_index, 1);
    assert!(all[1].sentence.contains("fish"));

    let remaining = svc
        .delete_book_bookmark(&book.summary.id, &all[0].id)
        .unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].chapter_index, 1);
}

#[test]
fn adaptive_cruise_gently_ramps_wpm_every_250_words_up_to_cap() {
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());
    let mut prefs = svc.load_config().preferences;
    prefs.countdown_seconds = 0;
    prefs.soft_start_enabled = false;
    prefs.adaptive_cruise_enabled = true;
    svc.save_preferences(prefs).unwrap();

    let text = vec!["focus"; 520].join(" ");
    svc.start_session(&text, 300, Some(0)).unwrap();

    for _ in 0..250 {
        assert!(svc.next_word().is_some());
    }
    assert_eq!(svc.get_snapshot().target_wpm, 305);

    for _ in 0..250 {
        assert!(svc.next_word().is_some());
    }
    assert_eq!(svc.get_snapshot().target_wpm, 310);

    // Manual WPM adjustment resets cruise baseline
    let adjusted = svc.set_wpm(280);
    assert_eq!(adjusted.target_wpm, 280);
}

#[test]
fn batch_chapter_hydration_and_chunked_source_pdf_read_work() {
    use lopdf::dictionary;
    let dir = TempDir::new().unwrap();
    let mut svc = AppService::new(dir.path().to_path_buf());

    // Build a valid minimal 2-page PDF with NO text operators (triggers scanned/OCR mode)
    let mut doc = lopdf::Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::new();
    for _ in 0..2 {
        let content_id = doc.add_object(lopdf::Stream::new(lopdf::dictionary! {}, Vec::new()));
        let page_id = doc.add_object(lopdf::dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
        });
        kids.push(lopdf::Object::Reference(page_id));
    }
    doc.objects.insert(
        pages_id,
        lopdf::Object::Dictionary(lopdf::dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => 2,
        }),
    );
    let catalog_id = doc.add_object(lopdf::dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    let mut pdf_bytes = Vec::new();
    doc.save_to(&mut pdf_bytes).unwrap();

    let indexed = svc.import_book("scanned_book.pdf", &pdf_bytes).unwrap();
    assert_eq!(indexed.summary.scanned_pages_count, 2);
    assert!(indexed.chapters[0].needs_ocr);

    // Stream source.pdf back in chunks via read_book_source_chunk and verify exact byte parity
    let mut assembled = Vec::new();
    let mut offset = 0u64;
    loop {
        let chunk = svc
            .read_book_source_chunk(&indexed.summary.id, offset, 64 * 1024)
            .unwrap();
        assembled.extend_from_slice(&rsvp_core::ingest::decode_base64(&chunk.bytes_b64).unwrap());
        offset = chunk.next_offset;
        if chunk.eof {
            break;
        }
    }
    assert_eq!(assembled, pdf_bytes);

    // Batch hydrate chapters -> clears needs_ocr, updates total_words, deletes source.pdf
    let hydrated = svc
        .hydrate_book_chapters(
            &indexed.summary.id,
            vec![rsvp_core::books::ChapterHydrationInput {
                chapter_index: 0,
                text: "Recovered text from PDF.js and Tesseract WASM pipeline.".to_string(),
            }],
        )
        .unwrap();
    assert_eq!(hydrated.summary.scanned_pages_count, 0);
    assert!(!hydrated.chapters[0].needs_ocr);
    assert!(hydrated.summary.total_words >= 8);
    assert!(
        svc.read_book_source_chunk(&indexed.summary.id, 0, 64 * 1024)
            .is_err(),
        "source.pdf should be cleaned up once all chapters are hydrated"
    );
}



