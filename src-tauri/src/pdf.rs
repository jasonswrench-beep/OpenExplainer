//! Making a PDF of the book or a guide.
//!
//! Since 2026-12-06 the PDF is written by the suite's own PDF writer, `openstage-pdf` from openstage-core (`pdf_write` below), on Windows and on a Mac:
//! the TypeScript (`src/export/pdf-doc.ts`) says what each part of the book is, in reading order, and the writer lays out the pages and tags them for
//! PDF/UA-1. The older way, below it, printed an HTML page with the browser engine (WebView2) and works on Windows only; it is kept for now so the two
//! can be compared, and nothing in the app calls it.
//!
//! The page itself (its layout, its page numbers, its running header) is written in TypeScript (`src/export/pdf.ts`) as an ordinary web page. This file only
//! asks the browser engine that already shows the app (WebView2, which is Chromium) to print that page to a PDF, so the PDF has real text, real page breaks,
//! tags for a screen reader and a bookmark for each heading, which a hand-made PDF writer could not easily give. Nothing is sent anywhere: the page is a
//! folder on this PC, and the PDF is written to the place the author chose.
//!
//! The printing happens in a hidden window of its own (no access to the app's commands), on a background thread, with a time limit, so a page that never
//! finishes cannot freeze OpenExplainer. The wording the author reads lives in the TypeScript; this file reports what happened in plain words.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::mpsc;
#[cfg(windows)]
use std::time::Duration;

/// The longest the whole job may take, in seconds, from the first load to the last byte.
#[cfg(windows)]
const MOST_SECONDS: u64 = 180;
/// The folder, inside the PC's temporary folder, where pages are put together. Everything in it is cleared away afterwards.
const WORK_FOLDER: &str = "openexplainer-pdf";

/// Only one PDF is made at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Where the pages for a PDF are put together.
pub fn work_root() -> PathBuf {
    std::env::temp_dir().join(WORK_FOLDER)
}

/// Is `path` inside the work folder? Written without touching the disk, and refusing `..`, so it can be tested on its own.
pub fn inside_work_root(path: &Path, root: &Path) -> bool {
    path.starts_with(root) && !path.components().any(|c| matches!(c, std::path::Component::ParentDir))
}

/// Makes a fresh folder to put a page and its pictures in, and says where it is.
#[tauri::command]
pub fn pdf_workspace() -> Result<String, String> {
    let root = work_root();
    // Anything left by a run that was stopped is cleared out first.
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join(format!("job-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|e| format!("A folder to build the PDF in could not be made: {e}"))?;
    Ok(folder.to_string_lossy().into_owned())
}

/// Clears away a folder made by `pdf_workspace`. Nothing outside the work folder is ever touched.
#[tauri::command]
pub fn pdf_workspace_remove(path: String) -> Result<(), String> {
    let folder = PathBuf::from(path);
    if !inside_work_root(&folder, &work_root()) {
        return Err("That folder is not one of the PDF work folders.".into());
    }
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}

/// Is `name` a plain file name, with no folder in it? Only such names are read from the work folder for a picture.
pub fn plain_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

/// Writes `document` (a PDF-DOC-1 document, as JSON) as a PDF to `pdf`, inside `folder`, which must be a work folder made by `pdf_workspace`. A picture the
/// document names is read from that folder by its file name; nothing else on the PC is read. The page reads the PDF back from there and saves it where
/// the author chose, as before. The answer is `{ pages, notes }`: how many pages, and anything the author should know (such as a character the built-in
/// fonts cannot show).
#[tauri::command]
pub async fn pdf_write(folder: String, document: String, pdf: String) -> Result<Value, String> {
    let folder = PathBuf::from(folder);
    if !inside_work_root(&folder, &work_root()) || !folder.is_dir() {
        return Err("The folder to make the PDF in was not found.".into());
    }
    let pdf = PathBuf::from(pdf);
    if pdf.extension().map(|e| e.to_ascii_lowercase()) != Some("pdf".into()) {
        return Err("The PDF must be saved with the name ending in .pdf.".into());
    }
    if pdf.parent() != Some(folder.as_path()) {
        return Err("A PDF is made only in its own work folder.".into());
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("A PDF is already being made. Wait for it to finish.".into());
    }
    // Laying out a long book takes a moment, so it is done on a background thread, never the one that draws the window.
    let result = tauri::async_runtime::spawn_blocking(move || write_in(&folder, &document, &pdf)).await;
    BUSY.store(false, Ordering::SeqCst);
    result.map_err(|_| "Making the PDF stopped unexpectedly.".to_string())?
}

fn write_in(folder: &Path, document: &str, pdf: &Path) -> Result<Value, String> {
    let pictures = |src: &str| if plain_file_name(src) { std::fs::read(folder.join(src)).ok() } else { None };
    let written = openstage_pdf::write_json(document, &pictures)?;
    std::fs::write(pdf, &written.pdf).map_err(|e| format!("The PDF could not be saved: {e}"))?;
    Ok(serde_json::json!({ "pages": written.pages, "notes": written.notes }))
}

/// The older way, kept for comparison and not called by the app: prints the page at `page` (a file inside the work folder) to the PDF at `pdf`, which must be inside the work folder too: the page reads the PDF from
/// there and saves it where the author chose, through the file permissions the save dialog gave it (security review, 2026-11-13). `options` is what
/// Chromium's Page.printToPDF is asked for, as JSON.
#[tauri::command]
pub async fn print_pdf(app: tauri::AppHandle, page: String, pdf: String, options: String) -> Result<(), String> {
    let page = PathBuf::from(page);
    if !inside_work_root(&page, &work_root()) || !page.is_file() {
        return Err("The page to print was not found.".into());
    }
    let pdf = PathBuf::from(pdf);
    if pdf.extension().map(|e| e.to_ascii_lowercase()) != Some("pdf".into()) {
        return Err("The PDF must be saved with the name ending in .pdf.".into());
    }
    if !inside_work_root(&pdf, &work_root()) || pdf.parent() != page.parent() {
        return Err("A PDF is made only in the folder its page is in.".into());
    }
    let options: Value = serde_json::from_str(&options).map_err(|_| "The print options were not understood.".to_string())?;
    if !options.is_object() {
        return Err("The print options were not understood.".into());
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("A PDF is already being made. Wait for it to finish.".into());
    }
    // A background thread does the waiting, never the one that draws the window.
    let result = tauri::async_runtime::spawn_blocking(move || print(&app, &page, &pdf, &options)).await;
    BUSY.store(false, Ordering::SeqCst);
    result.map_err(|_| "Making the PDF stopped unexpectedly.".to_string())?
}

#[cfg(not(windows))]
fn print(_app: &tauri::AppHandle, _page: &Path, _pdf: &Path, _options: &Value) -> Result<(), String> {
    Err("Making a PDF needs Windows.".into())
}

#[cfg(windows)]
fn print(app: &tauri::AppHandle, page: &Path, pdf: &Path, options: &Value) -> Result<(), String> {
    use base64::Engine;
    use tauri::{webview::PageLoadEvent, Manager, WebviewUrl, WebviewWindowBuilder};

    const LABEL: &str = "pdf-maker";
    if app.get_webview_window(LABEL).is_some() {
        return Err("A PDF is already being made. Wait for it to finish.".into());
    }
    let url = tauri::Url::from_file_path(page).map_err(|_| "The page to print could not be opened.".to_string())?;
    let (loaded_tx, loaded_rx) = mpsc::channel::<()>();
    // The window is hidden, is the size of a letter page, and has no permission to use any of the app's commands (it is not in the capability list).
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title("OpenExplainer PDF")
        .visible(false)
        .inner_size(816.0, 1056.0)
        .on_page_load(move |_, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                let _ = loaded_tx.send(());
            }
        })
        .build()
        .map_err(|e| format!("The page to print could not be opened: {e}"))?;
    // Whatever happens next, the hidden window is closed again.
    struct Closer(tauri::WebviewWindow);
    impl Drop for Closer {
        fn drop(&mut self) {
            let _ = self.0.destroy();
        }
    }
    let closer = Closer(window);
    let limit = Duration::from_secs(MOST_SECONDS);
    loaded_rx.recv_timeout(limit).map_err(|_| "The page took too long to open, so no PDF was made.".to_string())?;
    // Fonts and pictures are ready before it is printed, so nothing is missing from the PDF. If this step cannot run the print is still tried.
    let _ = devtools(
        &closer.0,
        "Runtime.evaluate",
        r#"{"expression":"document.fonts.ready.then(() => Promise.all(Array.from(document.images, (i) => i.decode().catch(() => null)))).then(() => true)","awaitPromise":true,"returnByValue":true}"#,
        limit,
    );
    let reply = devtools(&closer.0, "Page.printToPDF", &options.to_string(), limit)?;
    let reply: Value = serde_json::from_str(&reply).map_err(|_| "The browser's answer was not understood.".to_string())?;
    let data = reply.get("data").and_then(Value::as_str).ok_or("The page could not be printed.")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "The browser's PDF was damaged.".to_string())?;
    std::fs::write(pdf, bytes).map_err(|e| format!("The PDF could not be saved: {e}"))?;
    Ok(())
}

/// Asks the browser engine for one thing (a Chrome DevTools protocol method) in the hidden window and waits for its answer, for at most `limit`.
#[cfg(windows)]
fn devtools(window: &tauri::WebviewWindow, method: &str, params: &str, limit: Duration) -> Result<String, String> {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;

    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let method = HSTRING::from(method);
    let params = HSTRING::from(params);
    window
        .with_webview(move |webview| {
            let tx_failed = tx.clone();
            let asked = unsafe {
                webview.controller().CoreWebView2().and_then(|core| {
                    core.CallDevToolsProtocolMethod(
                        &method,
                        &params,
                        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |error, json| {
                            let _ = tx.send(match error {
                                Ok(()) => Ok(json),
                                Err(e) => Err(format!("The browser could not do it: {e}")),
                            });
                            Ok(())
                        })),
                    )
                })
            };
            if let Err(e) = asked {
                let _ = tx_failed.send(Err(format!("The browser could not be asked: {e}")));
            }
        })
        .map_err(|e| format!("The browser could not be reached: {e}"))?;
    rx.recv_timeout(limit).map_err(|_| "Making the PDF took too long, so it was stopped.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_inside_the_work_folder_count() {
        let root = Path::new("C:\\Temp\\openexplainer-pdf");
        assert!(inside_work_root(&root.join("job-1").join("book.html"), root));
        assert!(!inside_work_root(Path::new("C:\\Temp\\other\\book.html"), root));
        assert!(!inside_work_root(Path::new("C:\\Temp\\openexplainer-pdf\\..\\other\\book.html"), root));
        assert!(!inside_work_root(Path::new("C:\\Temp\\openexplainer-pdf-extra\\book.html"), root));
    }

    #[test]
    fn a_picture_is_read_only_by_a_plain_file_name() {
        assert!(plain_file_name("step-1.png"));
        assert!(plain_file_name("abc123.jpg"));
        for name in ["", ".", "..", "../secret.png", "a/b.png", "a\\b.png", "C:x.png", "/etc/passwd"] {
            assert!(!plain_file_name(name), "{name:?} should be refused");
        }
    }

    #[test]
    fn the_writer_makes_a_pdf_from_a_document() {
        let json = r#"{"format":"PDF-DOC-1","title":"A test","lang":"en","page":{"width":612,"height":792,"margin":72},
            "blocks":[{"kind":"heading","level":1,"runs":[{"text":"Hello"}]},{"kind":"paragraph","runs":[{"text":"Words."}]}]}"#;
        let written = openstage_pdf::write_json(json, &|_: &str| None).expect("written");
        assert!(written.pdf.starts_with(b"%PDF-"));
        assert_eq!(written.pages, 1);
    }

    /// Writes the sample documents that `tests/pdf-doc.test.ts` leaves in the folder named by OE_PDF_SAMPLE (book.json, guide.json and their pictures) as
    /// book.pdf and guide.pdf beside them, so a PDF/UA checker such as veraPDF can be run on what the app really makes. `Check PDF.bat` does all of it.
    #[test]
    #[ignore]
    fn write_the_sample_documents() {
        let folder = PathBuf::from(std::env::var("OE_PDF_SAMPLE").expect("OE_PDF_SAMPLE names the folder"));
        for name in ["book", "guide"] {
            let json = std::fs::read_to_string(folder.join(format!("{name}.json"))).expect("the sample document");
            let result = write_in(&folder, &json, &folder.join(format!("{name}.pdf"))).expect("written");
            println!("{name}.pdf: {result}");
        }
    }
}
