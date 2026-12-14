use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;

#[test]
fn ipc_bridge_handles_full_session_over_stdio() {
    let dir = TempDir::new().unwrap();
    let bin = env!("CARGO_BIN_EXE_rsvp_ipc_bridge");

    let mut child = Command::new(bin)
        .env("RSVP_DATA_DIR", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn rsvp_ipc_bridge");

    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    let mut send = |cmd: &str, args: Value| -> Value {
        let req = json!({ "cmd": cmd, "args": args });
        writeln!(stdin, "{req}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let resp: Value = serde_json::from_str(&line).expect("valid JSON response");
        assert!(resp["ok"].as_bool().unwrap_or(false), "command {cmd} failed: {resp}");
        resp["data"].clone()
    };

    let cfg = send("load_config", json!({}));
    assert_eq!(cfg["preferences"]["wpm"], 260);

    let start = send(
        "start_session",
        json!({ "text": "fast reading rocks", "wpm": 300 }),
    );
    assert_eq!(start["state"]["kind"], "countdown");
    assert_eq!(start["state"]["remaining"], 3);

    send("tick_countdown", json!({}));
    send("tick_countdown", json!({}));
    let playing = send("tick_countdown", json!({}));
    assert_eq!(playing["state"]["kind"], "playing");

    let frame = send("next_word", json!({}));
    assert_eq!(frame["word"], "fast");

    let paused = send("pause_session", json!({}));
    assert_eq!(paused["state"]["kind"], "paused");

    let still_paused = send("set_wpm", json!({ "wpm": 500 }));
    assert_eq!(still_paused["state"]["kind"], "paused");
    assert_eq!(still_paused["target_wpm"], 500);

    let stopped = send("stop_session", json!({}));
    assert_eq!(stopped["state"]["kind"], "idle");

    let updated_cfg = send("load_config", json!({}));
    assert_eq!(updated_cfg["history"].as_array().unwrap().len(), 1);
    assert_eq!(updated_cfg["history"][0]["index"], 1);

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
}
