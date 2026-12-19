mod commands;

use std::sync::Mutex;

use commands::AppState;
use rsvp_core::service::AppService;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("Axial"));
            app.manage(AppState(Mutex::new(AppService::new(data_dir))));
            #[cfg(desktop)]
            if let (Some(win), Some(icon)) = (
                app.get_webview_window("main"),
                app.default_window_icon().cloned(),
            ) {
                let _ = win.set_icon(icon);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_config,
            commands::save_preferences,
            commands::load_history_text,
            commands::delete_history_item,
            commands::clear_history,
            commands::toggle_pin_history_item,
            commands::export_backup_json,
            commands::import_backup_json,
            commands::list_books,
            commands::get_book_index,
            commands::import_book,
            commands::import_book_b64,
            commands::begin_file_upload,
            commands::append_file_chunk,
            commands::finish_file_upload,
            commands::finish_book_upload,
            commands::cancel_file_upload,
            commands::get_ocr_status,
            commands::ocr_book_chapter,
            commands::hydrate_chapter_ocr,
            commands::hydrate_book_chapters,
            commands::read_book_source_chunk,
            commands::delete_book,
            commands::open_book_chapter,
            commands::search_book,
            commands::start_session,
            commands::tick_countdown,
            commands::next_word,
            commands::next_words,
            commands::sync_prefetch_cursor,
            commands::pause_session,
            commands::resume_session,
            commands::stop_session,
            commands::set_wpm,
            commands::step_word,
            commands::step_seconds,
            commands::step_sentence,
            commands::step_paragraph,
            commands::jump_to_index,
            commands::get_snapshot,
            commands::get_sentence_range,
            commands::ingest_file,
            commands::ingest_file_b64,
            commands::fetch_source,
            commands::bookmark_current,
            commands::get_bookmarks,
            commands::delete_bookmark,
            commands::get_book_bookmarks,
            commands::delete_book_bookmark,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Axial");
}
