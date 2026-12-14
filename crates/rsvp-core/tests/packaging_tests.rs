use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn tauri_icons_exist_with_valid_rgba_png_and_ico_headers() {
    let icons_dir = repo_root().join("src-tauri/icons");
    let png_path = icons_dir.join("icon.png");
    let ico_path = icons_dir.join("icon.ico");

    let png_bytes = fs::read(&png_path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", png_path.display()));
    // PNG signature (8 bytes) + IHDR length/type (8) + width/height (8) + bit depth (1) + color type (1)
    assert!(png_bytes.len() >= 26, "icon.png too small");
    assert_eq!(&png_bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10], "invalid PNG header");
    assert_eq!(png_bytes[25], 6, "icon.png must be RGBA (color type 6) for tauri-codegen");

    let ico_bytes = fs::read(&ico_path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", ico_path.display()));
    assert!(ico_bytes.len() >= 22, "icon.ico too small");
    assert_eq!(&ico_bytes[..4], &[0, 0, 1, 0], "invalid ICO header");
}

#[test]
fn tauri_start_session_command_uses_snake_case_args() {
    let commands_rs = fs::read_to_string(repo_root().join("src-tauri/src/commands.rs")).unwrap();
    assert!(
        commands_rs.contains("#[tauri::command(rename_all = \"snake_case\")]\npub fn start_session"),
        "start_session must declare #[tauri::command(rename_all = \"snake_case\")] so start_index matches JS & bridge"
    );
}
