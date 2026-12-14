use std::sync::Mutex;

use rsvp_core::ingest::ParsedDocument;
use rsvp_core::remote::RemoteResult;
use rsvp_core::service::{AppService, LoadedHistoryText};
use rsvp_core::session::{SessionSnapshot, WordFrame};
use rsvp_core::storage::{AppConfig, UserPreferences};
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

#[tauri::command]
pub fn step_sentence(state: State<'_, AppState>, delta: isize) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.step_sentence(delta))
}

#[tauri::command]
pub fn step_paragraph(state: State<'_, AppState>, delta: isize) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.step_paragraph(delta))
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    Ok(lock_service(&state)?.get_snapshot())
}

#[tauri::command]
pub fn ingest_file(
    state: State<'_, AppState>,
    filename: String,
    bytes: Vec<u8>,
) -> Result<ParsedDocument, String> {
    lock_service(&state)?.ingest_file(&filename, &bytes)
}

#[tauri::command]
pub fn fetch_source(state: State<'_, AppState>, input: String) -> Result<RemoteResult, String> {
    lock_service(&state)?.fetch_source(&input)
}
