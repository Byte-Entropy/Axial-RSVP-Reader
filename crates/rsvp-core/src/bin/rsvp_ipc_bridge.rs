use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use rsvp_core::service::AppService;
use rsvp_core::storage::UserPreferences;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Request {
    cmd: String,
    #[serde(default)]
    args: Value,
}

fn handle(service: &mut AppService, req: Request) -> Result<Value, String> {
    match req.cmd.as_str() {
        "load_config" => Ok(serde_json::to_value(service.load_config()).unwrap()),
        "save_preferences" => {
            let prefs_val = req.args.get("prefs").cloned().unwrap_or(req.args);
            let prefs: UserPreferences = serde_json::from_value(prefs_val)
                .map_err(|e| format!("invalid preferences: {e}"))?;
            let cfg = service.save_preferences(prefs)?;
            Ok(serde_json::to_value(cfg).unwrap())
        }
        "load_history_text" => {
            let id = req.args["id"]
                .as_str()
                .ok_or_else(|| "missing id".to_string())?;
            let loaded = service.load_history_text(id)?;
            Ok(serde_json::to_value(loaded).unwrap())
        }
        "delete_history_item" => {
            let id = req.args["id"]
                .as_str()
                .ok_or_else(|| "missing id".to_string())?;
            let cfg = service.delete_history_item(id)?;
            Ok(serde_json::to_value(cfg).unwrap())
        }
        "clear_history" => {
            let cfg = service.clear_history()?;
            Ok(serde_json::to_value(cfg).unwrap())
        }
        "toggle_pin_history_item" => {
            let id = req.args["id"]
                .as_str()
                .ok_or_else(|| "missing id".to_string())?;
            let cfg = service.toggle_pin_history_item(id)?;
            Ok(serde_json::to_value(cfg).unwrap())
        }
        "export_backup_json" => {
            let json_str = service.export_backup_json()?;
            Ok(serde_json::to_value(json_str).unwrap())
        }
        "import_backup_json" => {
            let json_str = req.args["json"]
                .as_str()
                .ok_or_else(|| "missing json".to_string())?;
            let summary = service.import_backup_json(json_str)?;
            Ok(serde_json::to_value(summary).unwrap())
        }
        "start_session" => {
            let text = req.args["text"]
                .as_str()
                .ok_or_else(|| "missing text".to_string())?;
            let wpm = req.args["wpm"].as_u64().unwrap_or(260) as u32;
            let start_index = req.args["start_index"].as_u64().map(|v| v as usize);
            let snap = service.start_session(text, wpm, start_index)?;
            Ok(serde_json::to_value(snap).unwrap())
        }
        "tick_countdown" => Ok(serde_json::to_value(service.tick_countdown()).unwrap()),
        "next_word" => Ok(serde_json::to_value(service.next_word()).unwrap()),
        "next_words" => {
            let count = req.args["count"].as_u64().unwrap_or(16) as usize;
            Ok(serde_json::to_value(service.next_words(count)).unwrap())
        }
        "sync_prefetch_cursor" => {
            let displayed_index = req.args["displayed_index"].as_u64().unwrap_or(0) as usize;
            let unconsumed = req.args["unconsumed"].as_u64().unwrap_or(0) as usize;
            let unconsumed_ms = req.args["unconsumed_ms"].as_u64().unwrap_or(0);
            service.sync_prefetch_cursor(displayed_index, unconsumed, unconsumed_ms);
            Ok(serde_json::Value::Null)
        }
        "pause_session" => Ok(serde_json::to_value(service.pause_session()).unwrap()),
        "resume_session" => Ok(serde_json::to_value(service.resume_session()).unwrap()),
        "stop_session" => Ok(serde_json::to_value(service.stop_session()).unwrap()),
        "set_wpm" => {
            let wpm = req.args["wpm"].as_u64().unwrap_or(260) as u32;
            Ok(serde_json::to_value(service.set_wpm(wpm)).unwrap())
        }
        "step_word" => {
            let delta = req.args["delta"].as_i64().unwrap_or(0) as isize;
            Ok(serde_json::to_value(service.step_word(delta)).unwrap())
        }
        "step_seconds" => {
            let delta_secs = req.args["delta_secs"]
                .as_i64()
                .or_else(|| req.args["delta"].as_i64())
                .unwrap_or(0) as isize;
            Ok(serde_json::to_value(service.step_seconds(delta_secs)).unwrap())
        }
        "step_sentence" => {
            let delta = req.args["delta"].as_i64().unwrap_or(0) as isize;
            Ok(serde_json::to_value(service.step_sentence(delta)).unwrap())
        }
        "step_paragraph" => {
            let delta = req.args["delta"].as_i64().unwrap_or(0) as isize;
            Ok(serde_json::to_value(service.step_paragraph(delta)).unwrap())
        }
        "jump_to_index" => {
            let index = req.args["index"].as_u64().unwrap_or(0) as usize;
            Ok(serde_json::to_value(service.jump_to_index(index)).unwrap())
        }
        "get_snapshot" => Ok(serde_json::to_value(service.get_snapshot()).unwrap()),
        "get_sentence_range" => {
            let start_s = req.args["start_s"].as_u64().unwrap_or(0) as usize;
            let end_s = req.args["end_s"].as_u64().unwrap_or(0) as usize;
            Ok(serde_json::to_value(service.get_sentence_range(start_s, end_s)).unwrap())
        }
        "ingest_file" => {
            let filename = req.args["filename"]
                .as_str()
                .ok_or_else(|| "missing filename".to_string())?;
            let bytes: Vec<u8> = serde_json::from_value(req.args["bytes"].clone())
                .map_err(|e| format!("invalid bytes: {e}"))?;
            let doc = service.ingest_file(filename, &bytes)?;
            Ok(serde_json::to_value(doc).unwrap())
        }
        "ingest_file_b64" => {
            let filename = req.args["filename"]
                .as_str()
                .ok_or_else(|| "missing filename".to_string())?;
            let bytes_b64 = req.args["bytes_b64"]
                .as_str()
                .ok_or_else(|| "missing bytes_b64".to_string())?;
            let doc = service.ingest_file_b64(filename, bytes_b64)?;
            Ok(serde_json::to_value(doc).unwrap())
        }
        "list_books" => Ok(serde_json::to_value(service.list_books()).unwrap()),
        "get_book_index" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let index = service.get_book_index(book_id)?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "import_book" => {
            let filename = req.args["filename"]
                .as_str()
                .ok_or_else(|| "missing filename".to_string())?;
            let bytes: Vec<u8> = serde_json::from_value(req.args["bytes"].clone())
                .map_err(|e| format!("invalid bytes: {e}"))?;
            let index = service.import_book(filename, &bytes)?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "import_book_b64" => {
            let filename = req.args["filename"]
                .as_str()
                .ok_or_else(|| "missing filename".to_string())?;
            let bytes_b64 = req.args["bytes_b64"]
                .as_str()
                .ok_or_else(|| "missing bytes_b64".to_string())?;
            let index = service.import_book_b64(filename, bytes_b64)?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "begin_file_upload" => {
            let filename = req.args["filename"]
                .as_str()
                .ok_or_else(|| "missing filename".to_string())?;
            let id = service.begin_file_upload(filename)?;
            Ok(serde_json::to_value(id).unwrap())
        }
        "append_file_chunk" => {
            let upload_id = req.args["upload_id"]
                .as_str()
                .ok_or_else(|| "missing upload_id".to_string())?;
            let chunk_b64 = req.args["chunk_b64"]
                .as_str()
                .ok_or_else(|| "missing chunk_b64".to_string())?;
            let total = service.append_file_chunk(upload_id, chunk_b64)?;
            Ok(serde_json::to_value(total).unwrap())
        }
        "finish_file_upload" => {
            let upload_id = req.args["upload_id"]
                .as_str()
                .ok_or_else(|| "missing upload_id".to_string())?;
            let doc = service.finish_file_upload(upload_id)?;
            Ok(serde_json::to_value(doc).unwrap())
        }
        "finish_book_upload" => {
            let upload_id = req.args["upload_id"]
                .as_str()
                .ok_or_else(|| "missing upload_id".to_string())?;
            let index = service.finish_book_upload(upload_id)?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "cancel_file_upload" => {
            let upload_id = req.args["upload_id"]
                .as_str()
                .ok_or_else(|| "missing upload_id".to_string())?;
            service.cancel_file_upload(upload_id);
            Ok(serde_json::Value::Null)
        }
        "get_ocr_status" => Ok(serde_json::to_value(service.get_ocr_status()).unwrap()),
        "ocr_book_chapter" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let chapter_index = req.args["chapter_index"].as_u64().unwrap_or(0) as usize;
            let index = service.ocr_book_chapter(book_id, chapter_index)?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "hydrate_chapter_ocr" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let chapter_index = req.args["chapter_index"].as_u64().unwrap_or(0) as usize;
            let text = req.args["text"]
                .as_str()
                .ok_or_else(|| "missing text".to_string())?;
            let index = service.hydrate_chapter_ocr(book_id, chapter_index, text.to_string())?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "hydrate_book_chapters" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let updates: Vec<rsvp_core::books::ChapterHydrationInput> =
                serde_json::from_value(req.args["updates"].clone())
                    .map_err(|e| format!("invalid updates: {e}"))?;
            let index = service.hydrate_book_chapters(book_id, updates)?;
            Ok(serde_json::to_value(index).unwrap())
        }
        "read_book_source_chunk" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let offset = req.args["offset"].as_u64().unwrap_or(0);
            let max_bytes = req.args["max_bytes"].as_u64().unwrap_or(1_572_864) as usize;
            let chunk = service.read_book_source_chunk(book_id, offset, max_bytes)?;
            Ok(serde_json::to_value(chunk).unwrap())
        }
        "delete_book" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let catalog = service.delete_book(book_id)?;
            Ok(serde_json::to_value(catalog).unwrap())
        }
        "open_book_chapter" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let chapter_index = req.args["chapter_index"].as_u64().map(|v| v as usize);
            let start_word_index = req.args["start_word_index"].as_u64().map(|v| v as usize);
            let wpm_override = req.args["wpm"].as_u64().map(|v| v as u32);
            let started =
                service.open_book_chapter(book_id, chapter_index, start_word_index, wpm_override)?;
            Ok(serde_json::to_value(started).unwrap())
        }
        "search_book" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let query = req.args["query"]
                .as_str()
                .ok_or_else(|| "missing query".to_string())?;
            let max_hits = req.args["max_hits"].as_u64().unwrap_or(60) as usize;
            let hits = service.search_book(book_id, query, max_hits)?;
            Ok(serde_json::to_value(hits).unwrap())
        }
        "fetch_source" => {
            let input = req.args["input"]
                .as_str()
                .ok_or_else(|| "missing input".to_string())?;
            let res = service.fetch_source(input)?;
            Ok(serde_json::to_value(res).unwrap())
        }
        "bookmark_current" => {
            let list = service.bookmark_current()?;
            Ok(serde_json::to_value(list).unwrap())
        }
        "get_bookmarks" => Ok(serde_json::to_value(service.get_bookmarks()).unwrap()),
        "delete_bookmark" => {
            let id = req.args["id"]
                .as_str()
                .ok_or_else(|| "missing id".to_string())?;
            let list = service.delete_bookmark(id)?;
            Ok(serde_json::to_value(list).unwrap())
        }
        "get_book_bookmarks" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let list = service.get_book_bookmarks(book_id)?;
            Ok(serde_json::to_value(list).unwrap())
        }
        "delete_book_bookmark" => {
            let book_id = req.args["book_id"]
                .as_str()
                .ok_or_else(|| "missing book_id".to_string())?;
            let id = req.args["id"]
                .as_str()
                .ok_or_else(|| "missing id".to_string())?;
            let list = service.delete_book_bookmark(book_id, id)?;
            Ok(serde_json::to_value(list).unwrap())
        }
        other => Err(format!("unknown command: {other}")),
    }
}

fn main() {
    let data_dir = std::env::var("RSVP_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("axial-bridge"));

    let mut service = AppService::new(data_dir);
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Request>(&line) {
            Ok(req) => match handle(&mut service, req) {
                Ok(data) => json!({ "ok": true, "data": data }),
                Err(err) => json!({ "ok": false, "error": err }),
            },
            Err(err) => json!({ "ok": false, "error": format!("invalid json: {err}") }),
        };
        let _ = writeln!(stdout, "{response}");
        let _ = stdout.flush();
    }
}
