use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrCapability {
    pub available: bool,
    pub engine: String,
    pub note: String,
}

fn has_cli_tool(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Detects zero-bloat local OCR capabilities available on the host OS.
pub fn detect_ocr_capability() -> OcrCapability {
    let has_tesseract = has_cli_tool("tesseract");
    let has_pdftoppm = has_cli_tool("pdftoppm");
    if has_tesseract && has_pdftoppm {
        OcrCapability {
            available: true,
            engine: "tesseract+pdftoppm".to_string(),
            note: "Local hybrid OCR ready (renders scanned pages lazily and caches results on disk).".to_string(),
        }
    } else if has_tesseract {
        OcrCapability {
            available: true,
            engine: "tesseract-embedded-images".to_string(),
            note: "Local Tesseract OCR ready for scanned JPEG PDF pages (install poppler-utils/pdftoppm for full page rasterization).".to_string(),
        }
    } else {
        OcrCapability {
            available: false,
            engine: "none".to_string(),
            note: "Local OCR engine not found. Install tesseract-ocr on desktop, or use Android on-device OCR / paste extracted text to hydrate scanned chapters.".to_string(),
        }
    }
}

fn run_tesseract_on_file(img_path: &Path) -> Result<String, String> {
    let output = Command::new("tesseract")
        .arg(img_path)
        .arg("stdout")
        .arg("--psm")
        .arg("1")
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed launching tesseract: {e}"))?;
    if !output.status.success() {
        return Err("Tesseract OCR exited with an error".to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn run_tesseract_on_bytes(img_bytes: &[u8]) -> Result<String, String> {
    let mut child = Command::new("tesseract")
        .arg("stdin")
        .arg("stdout")
        .arg("--psm")
        .arg("1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed launching tesseract: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(img_bytes)
            .map_err(|e| format!("Failed piping image to tesseract: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed waiting for tesseract: {e}"))?;
    if !output.status.success() {
        return Err("Tesseract OCR exited with an error".to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Extracts raw JPEG (`/DCTDecode`) image streams embedded on specific 1-based PDF pages.
/// Covers the vast majority of scanned book PDFs without needing external PDF rasterizers.
pub fn extract_embedded_jpegs_for_pages(
    pdf_bytes: &[u8],
    start_page: usize,
    end_page: usize,
) -> Vec<(usize, Vec<u8>)> {
    let Ok(mut doc) = lopdf::Document::load_mem(pdf_bytes) else {
        return Vec::new();
    };
    if doc.is_encrypted() {
        let _ = doc.decrypt("");
    }

    let mut out = Vec::new();
    for (idx, (_pnum, page_id)) in doc.get_pages().into_iter().enumerate() {
        let page_1 = idx + 1;
        if page_1 < start_page || page_1 > end_page {
            continue;
        }
        let Ok(page_dict) = doc.get_dictionary(page_id) else {
            continue;
        };
        let Ok(resources_obj) = page_dict.get(b"Resources") else {
            continue;
        };
        let res_dict = match resources_obj {
            lopdf::Object::Reference(rid) => match doc.get_dictionary(*rid) {
                Ok(d) => d,
                Err(_) => continue,
            },
            lopdf::Object::Dictionary(d) => d,
            _ => continue,
        };
        let Ok(xobj_entry) = res_dict.get(b"XObject") else {
            continue;
        };
        let xobj_dict = match xobj_entry {
            lopdf::Object::Reference(rid) => match doc.get_dictionary(*rid) {
                Ok(d) => d,
                Err(_) => continue,
            },
            lopdf::Object::Dictionary(d) => d,
            _ => continue,
        };
        for (_name, obj_val) in xobj_dict.iter() {
            let Ok(obj_ref) = obj_val.as_reference() else {
                continue;
            };
            let Ok(lopdf::Object::Stream(stream)) = doc.get_object(obj_ref) else {
                continue;
            };
            let is_image = stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name_str().ok())
                .is_some_and(|n| n == "Image");
            let is_jpeg = stream
                .dict
                .get(b"Filter")
                .ok()
                .and_then(|o| o.as_name_str().ok())
                .is_some_and(|n| n == "DCTDecode");
            if is_image && is_jpeg && !stream.content.is_empty() {
                out.push((page_1, stream.content.clone()));
            }
        }
    }
    out
}

/// Runs lazy OCR on a 1-based page range `[start_page..=end_page]` of a cached PDF.
pub fn ocr_pdf_page_range(
    pdf_path: &Path,
    start_page: usize,
    end_page: usize,
) -> Result<String, String> {
    if !pdf_path.exists() {
        return Err("Source PDF is not cached for OCR".to_string());
    }
    let cap = detect_ocr_capability();
    if !cap.available {
        return Err(cap.note);
    }

    // Tier A: pdftoppm + tesseract (full page rendering)
    if cap.engine == "tesseract+pdftoppm" {
        let tmp_dir = std::env::temp_dir().join(format!(
            "axial-ocr-{}-{}-{}",
            std::process::id(),
            start_page,
            end_page
        ));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir)
            .map_err(|e| format!("Failed creating OCR temp directory: {e}"))?;
        let prefix = tmp_dir.join("page");
        let status = Command::new("pdftoppm")
            .arg("-png")
            .arg("-r")
            .arg("200")
            .arg("-f")
            .arg(start_page.to_string())
            .arg("-l")
            .arg(end_page.to_string())
            .arg(pdf_path)
            .arg(&prefix)
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("Failed running pdftoppm: {e}"))?;

        if status.success() {
            let mut pngs: Vec<_> = fs::read_dir(&tmp_dir)
                .map_err(|e| format!("Failed reading OCR temp dir: {e}"))?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
                .collect();
            pngs.sort();

            let mut texts = Vec::new();
            for img in pngs {
                if let Ok(t) = run_tesseract_on_file(&img) {
                    if !t.is_empty() {
                        texts.push(t);
                    }
                }
            }
            let _ = fs::remove_dir_all(&tmp_dir);
            if !texts.is_empty() {
                return Ok(texts.join("\n\n"));
            }
        } else {
            let _ = fs::remove_dir_all(&tmp_dir);
        }
    }

    // Tier B: embedded JPEG extraction + tesseract stdin
    let pdf_bytes =
        fs::read(pdf_path).map_err(|e| format!("Failed reading cached PDF for OCR: {e}"))?;
    let jpegs = extract_embedded_jpegs_for_pages(&pdf_bytes, start_page, end_page);
    if jpegs.is_empty() {
        return Err(
            "No OCR-compatible raster pages found (install poppler-utils/pdftoppm alongside tesseract for full scanned PDF OCR)."
                .to_string(),
        );
    }
    let mut texts = Vec::new();
    for (_p, bytes) in jpegs {
        if let Ok(t) = run_tesseract_on_bytes(&bytes) {
            if !t.is_empty() {
                texts.push(t);
            }
        }
    }
    if texts.is_empty() {
        return Err("OCR completed but detected no readable text on these pages".to_string());
    }
    Ok(texts.join("\n\n"))
}
