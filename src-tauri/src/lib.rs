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
                .unwrap_or_else(|_| std::env::temp_dir().join("UltraSpeedReader"));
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
            commands::start_session,
            commands::tick_countdown,
            commands::next_word,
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
            commands::fetch_source,
            commands::bookmark_current,
            commands::get_bookmarks,
            commands::delete_bookmark,
        ])
        .run(tauri::generate_context!())
        .expect("error while running UltraSpeedReader");
}
