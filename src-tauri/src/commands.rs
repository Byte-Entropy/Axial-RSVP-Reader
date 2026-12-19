use std::sync::Mutex;

use rsvp_core::books::{
    BookIndex, BookSearchHit, BookSourceChunk, ChapterHydrationInput, LibraryCatalog,
};
use rsvp_core::ingest::ParsedDocument;
use rsvp_core::remote::RemoteResult;
use rsvp_core::service::{AppService, BookBookmarkEntry, BookSessionStart, LoadedHistoryText};
use rsvp_core::session::{SentenceGroup, SessionSnapshot, WordFrame};
use rsvp_core::storage::{AppConfig, BackupImportSummary, BookmarkEntry, UserPreferences};
use tauri::State;

pub struct AppState(pub Mutex<AppService>);

fn lock_service<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, AppService>, String> {
    state
        .0
        .lock()
        .map_err(|_| "Application state lock poisoned".to_string())
}

#[tauri::command]
pub fn load_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    Ok(lock_service(&state)?.load_config())
}

#[tauri::command]
pub fn save_preferences(
    state: State<'_, AppState>,
    prefs: UserPreferences,
) -> Result<AppConfig, String> {
    lock_service(&state)?.save_preferences(prefs)
}

#[tauri::command]
pub fn load_history_text(
    state: State<'_, AppState>,
    id: String,
) -> Result<LoadedHistoryText, String> {
    lock_service(&state)?.load_history_text(&id)
}

#[tauri::command]
pub fn delete_history_item(
    state: State<'_, AppState>,
    id: String,
) -> Result<AppConfig, String> {
    lock_service(&state)?.delete_history_item(&id)
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<AppConfig, String> {
    lock_service(&state)?.clear_history()
}

#[tauri::command]
pub fn toggle_pin_history_item(
    state: State<'_, AppState>,
    id: String,
) -> Result<AppConfig, String> {
    lock_service(&state)?.toggle_pin_history_item(&id)
}

#[tauri::command]
pub fn export_backup_json(state: State<'_, AppState>) -> Result<String, String> {
    lock_service(&state)?.export_backup_json()
}

#[tauri::command]
pub fn import_backup_json(
    state: State<'_, AppState>,
    json: String,
) -> Result<BackupImportSummary, String> {
    lock_service(&state)?.import_backup_json(&json)
}

#[tauri::command]
pub fn list_books(state: State<'_, AppState>) -> Result<LibraryCatalog, String> {
    Ok(lock_service(&state)?.list_books())
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_book_index(state: State<'_, AppState>, book_id: String) -> Result<BookIndex, String> {
    lock_service(&state)?.get_book_index(&book_id)
}

#[tauri::command]
pub async fn import_book(
    state: State<'_, AppState>,
    filename: String,
    bytes: Vec<u8>,
) -> Result<BookIndex, String> {
    let payload = tauri::async_runtime::spawn_blocking(move || {
        rsvp_core::books::index_book_from_file(&filename, &bytes)
    })
    .await
    .map_err(|e| format!("Background book indexing failed: {e}"))??;
    lock_service(&state)?.commit_indexed_book(payload)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn import_book_b64(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    filename: String,
    bytes_b64: String,
) -> Result<BookIndex, String> {
    use tauri::Emitter;
    let _ = app.emit("book-index-progress", serde_json::json!({ "stage": "decoding", "filename": &filename }));
    let fname_bg = filename.clone();
    let app_bg = app.clone();
    let payload = tauri::async_runtime::spawn_blocking(move || {
        let bytes = rsvp_core::ingest::decode_base64(&bytes_b64)?;
        let _ = app_bg.emit("book-index-progress", serde_json::json!({ "stage": "extracting", "filename": &fname_bg }));
        let indexed = rsvp_core::books::index_book_from_file(&fname_bg, &bytes)?;
        let _ = app_bg.emit("book-index-progress", serde_json::json!({ "stage": "caching", "chapters": indexed.chapters.len(), "filename": &fname_bg }));
        Ok::<_, String>(indexed)
    })
    .await
    .map_err(|e| format!("Background book indexing failed: {e}"))??;
    let committed = lock_service(&state)?.commit_indexed_book(payload)?;
    let _ = app.emit("book-index-progress", serde_json::json!({ "stage": "ready", "chapters": committed.chapters.len(), "filename": &filename }));
    Ok(committed)
}

#[tauri::command]
pub fn begin_file_upload(state: State<'_, AppState>, filename: String) -> Result<String, String> {
    lock_service(&state)?.begin_file_upload(&filename)
}

#[tauri::command(rename_all = "snake_case")]
pub fn append_file_chunk(
    state: State<'_, AppState>,
    upload_id: String,
    chunk_b64: String,
) -> Result<usize, String> {
    lock_service(&state)?.append_file_chunk(&upload_id, &chunk_b64)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn finish_file_upload(
    state: State<'_, AppState>,
    upload_id: String,
) -> Result<ParsedDocument, String> {
    let (filename, path) = lock_service(&state)?.take_staged_upload(&upload_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("Failed reading staged upload: {e}"))?;
        let _ = std::fs::remove_file(&path);
        rsvp_core::ingest::parse_file(&filename, &bytes)
    })
    .await
    .map_err(|e| format!("Background file parsing failed: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn finish_book_upload(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    upload_id: String,
) -> Result<BookIndex, String> {
    use tauri::Emitter;
    let (filename, path) = lock_service(&state)?.take_staged_upload(&upload_id)?;
    let _ = app.emit("book-index-progress", serde_json::json!({ "stage": "extracting", "filename": &filename }));
    let fname_bg = filename.clone();
    let app_bg = app.clone();
    let payload = tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("Failed reading staged book upload: {e}"))?;
        let _ = std::fs::remove_file(&path);
        let indexed = rsvp_core::books::index_book_from_file(&fname_bg, &bytes)?;
        let _ = app_bg.emit("book-index-progress", serde_json::json!({ "stage": "caching", "chapters": indexed.chapters.len(), "filename": &fname_bg }));
        Ok::<_, String>(indexed)
    })
    .await
    .map_err(|e| format!("Background book indexing failed: {e}"))??;
    let committed = lock_service(&state)?.commit_indexed_book(payload)?;
    let _ = app.emit("book-index-progress", serde_json::json!({ "stage": "ready", "chapters": committed.chapters.len(), "filename": &filename }));
    Ok(committed)
}

#[tauri::command(rename_all = "snake_case")]
pub fn cancel_file_upload(state: State<'_, AppState>, upload_id: String) -> Result<(), String> {
    lock_service(&state)?.cancel_file_upload(&upload_id);
    Ok(())
}

#[tauri::command]
pub fn get_ocr_status(state: State<'_, AppState>) -> Result<rsvp_core::ocr::OcrCapability, String> {
    Ok(lock_service(&state)?.get_ocr_status())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ocr_book_chapter(
    state: State<'_, AppState>,
    book_id: String,
    chapter_index: usize,
) -> Result<BookIndex, String> {
    let (pdf_path, start_p, end_p) =
        lock_service(&state)?.prepare_chapter_ocr(&book_id, chapter_index)?;
    let extracted = tauri::async_runtime::spawn_blocking(move || {
        rsvp_core::ocr::ocr_pdf_page_range(&pdf_path, start_p, end_p)
    })
    .await
    .map_err(|e| format!("Background OCR failed: {e}"))??;
    lock_service(&state)?.hydrate_chapter_ocr(&book_id, chapter_index, extracted)
}

#[tauri::command(rename_all = "snake_case")]
pub fn hydrate_chapter_ocr(
    state: State<'_, AppState>,
    book_id: String,
    chapter_index: usize,
    text: String,
) -> Result<BookIndex, String> {
    lock_service(&state)?.hydrate_chapter_ocr(&book_id, chapter_index, text)
}

#[tauri::command(rename_all = "snake_case")]
pub fn hydrate_book_chapters(
    state: State<'_, AppState>,
    book_id: String,
    updates: Vec<ChapterHydrationInput>,
) -> Result<BookIndex, String> {
    lock_service(&state)?.hydrate_book_chapters(&book_id, updates)
}

#[tauri::command(rename_all = "snake_case")]
pub fn read_book_source_chunk(
    state: State<'_, AppState>,
    book_id: String,
    offset: u64,
    max_bytes: Option<usize>,
) -> Result<BookSourceChunk, String> {
    lock_service(&state)?.read_book_source_chunk(
        &book_id,
        offset,
        max_bytes.unwrap_or(1_572_864),
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_book(
    state: State<'_, AppState>,
    book_id: String,
) -> Result<LibraryCatalog, String> {
    lock_service(&state)?.delete_book(&book_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_book_chapter(
    state: State<'_, AppState>,
    book_id: String,
    chapter_index: Option<usize>,
    start_word_index: Option<usize>,
    wpm: Option<u32>,
) -> Result<BookSessionStart, String> {
    lock_service(&state)?.open_book_chapter(&book_id, chapter_index, start_word_index, wpm)
}

#[tauri::command(rename_all = "snake_case")]
pub fn search_book(
    state: State<'_, AppState>,
    book_id: String,
    query: String,
    max_hits: Option<usize>,
) -> Result<Vec<BookSearchHit>, String> {
    lock_service(&state)?.search_book(&book_id, &query, max_hits.unwrap_or(60))
}

#[tauri::command(rename_all = "snake_case")]
pub fn start_session(
    state: State<'_, AppState>,
    text: String,
    wpm: u32,
    start_index: Option<usize>,
) -> Result<SessionSnapshot, String> {
    lock_service(&state)?.start_session(&text, wpm, start_index)
}

#[tauri::command]
pub fn tick_countdown(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.tick_countdown())
}

#[tauri::command]
pub fn next_word(state: State<'_, AppState>) -> Result<Option<WordFrame>, String> {
    Ok(lock_service(&state)?.next_word())
}

#[tauri::command]
pub fn next_words(state: State<'_, AppState>, count: Option<usize>) -> Result<Vec<WordFrame>, String> {
    Ok(lock_service(&state)?.next_words(count.unwrap_or(16)))
}

#[tauri::command(rename_all = "snake_case")]
pub fn sync_prefetch_cursor(
    state: State<'_, AppState>,
    displayed_index: usize,
    unconsumed: usize,
    unconsumed_ms: u64,
) -> Result<(), String> {
    lock_service(&state)?.sync_prefetch_cursor(displayed_index, unconsumed, unconsumed_ms);
    Ok(())
}

#[tauri::command]
pub fn pause_session(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.pause_session())
}

#[tauri::command]
pub fn resume_session(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.resume_session())
}

#[tauri::command]
pub fn stop_session(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.stop_session())
}

#[tauri::command]
pub fn set_wpm(state: State<'_, AppState>, wpm: u32) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.set_wpm(wpm))
}

#[tauri::command]
pub fn step_word(state: State<'_, AppState>, delta: isize) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.step_word(delta))
}

#[tauri::command(rename_all = "snake_case")]
pub fn step_seconds(
    state: State<'_, AppState>,
    delta_secs: isize,
) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.step_seconds(delta_secs))
}

#[tauri::command]
pub fn step_sentence(state: State<'_, AppState>, delta: isize) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.step_sentence(delta))
}

#[tauri::command]
pub fn step_paragraph(state: State<'_, AppState>, delta: isize) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.step_paragraph(delta))
}

#[tauri::command]
pub fn jump_to_index(state: State<'_, AppState>, index: usize) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.jump_to_index(index))
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.get_snapshot())
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_sentence_range(
    state: State<'_, AppState>,
    start_s: usize,
    end_s: usize,
) -> Result<Vec<SentenceGroup>, String> {
    Ok(lock_service(&state)?.get_sentence_range(start_s, end_s))
}

#[tauri::command]
pub async fn ingest_file(
    filename: String,
    bytes: Vec<u8>,
) -> Result<ParsedDocument, String> {
    tauri::async_runtime::spawn_blocking(move || rsvp_core::ingest::parse_file(&filename, &bytes))
        .await
        .map_err(|e| format!("Background file parsing failed: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ingest_file_b64(
    filename: String,
    bytes_b64: String,
) -> Result<ParsedDocument, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = rsvp_core::ingest::decode_base64(&bytes_b64)?;
        rsvp_core::ingest::parse_file(&filename, &bytes)
    })
    .await
    .map_err(|e| format!("Background file parsing failed: {e}"))?
}

#[tauri::command]
pub async fn fetch_source(input: String) -> Result<RemoteResult, String> {
    tauri::async_runtime::spawn_blocking(move || rsvp_core::remote::fetch_source(&input))
        .await
        .map_err(|e| format!("Background network fetch failed: {e}"))?
}

#[tauri::command]
pub fn bookmark_current(state: State<'_, AppState>) -> Result<Vec<BookmarkEntry>, String> {
    lock_service(&state)?.bookmark_current()
}

#[tauri::command]
pub fn get_bookmarks(state: State<'_, AppState>) -> Result<Vec<BookmarkEntry>, String> {
    Ok(lock_service(&state)?.get_bookmarks())
}

#[tauri::command]
pub fn delete_bookmark(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<BookmarkEntry>, String> {
    lock_service(&state)?.delete_bookmark(&id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_book_bookmarks(
    state: State<'_, AppState>,
    book_id: String,
) -> Result<Vec<BookBookmarkEntry>, String> {
    lock_service(&state)?.get_book_bookmarks(&book_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_book_bookmark(
    state: State<'_, AppState>,
    book_id: String,
    id: String,
) -> Result<Vec<BookBookmarkEntry>, String> {
    lock_service(&state)?.delete_book_bookmark(&book_id, &id)
}
