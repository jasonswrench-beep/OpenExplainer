//! Running the capture helper from the app.
//!
//! The helper (`capture-helper/`, a separate program) does the capturing. This file starts it, waits for its one-line
//! answer for at most a set time, and stops it if that time passes or the author presses Cancel, so a program that has
//! stopped responding can never freeze OpenExplainer. All the waiting happens on a background thread, never on the thread
//! that draws the window. While a capture runs the main window is hidden (so OpenExplainer never captures itself) and a
//! small always-on-top Cancel window is shown. That window is kept out of screen copies, so it is never in a picture.
//! The wording the author reads lives in the TypeScript (`src/capture/`), not here: this file only reports what happened.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

// Click by click: a session that hides the app, shows a Stop window and collects every click.
pub mod clicks;

/// The name of the helper program. On a Mac it is carried in the app's `Contents/MacOS` folder, beside the app's own program, where `find_helper`
/// looks first (Tauri's `externalBin` puts it there under this name, without the target triple).
#[cfg(windows)]
pub const HELPER_FILE: &str = "openexplainer-capture.exe";
#[cfg(not(windows))]
pub const HELPER_FILE: &str = "openexplainer-capture";
/// The longest wait before a capture, in milliseconds. The app's own check, whatever the page asks for.
pub const MOST_WAIT_MS: u64 = 60_000;

/// Waits `duration`, looking at the Cancel flag every few milliseconds. Returns `true` if the whole wait passed and `false`
/// if the author cancelled during it, so a long wait never makes Cancel slow.
pub fn wait_or_cancel(duration: Duration, cancel: &AtomicBool) -> bool {
    let deadline = Instant::now() + duration;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(25)));
    }
}

/// The wait asked for, as a length of time: nothing unless the app is hidden (the Cancel window must be there to stop it),
/// and never more than the longest wait.
fn wait_asked_for(delay_ms: Option<u64>, hide_app: bool) -> Duration {
    if hide_app { Duration::from_millis(delay_ms.unwrap_or(0).min(MOST_WAIT_MS)) } else { Duration::ZERO }
}

/// The label of the small Cancel window.
const BAR_LABEL: &str = "capture-bar";
const BAR_WIDTH: f64 = 440.0;
const BAR_HEIGHT: f64 = 210.0;

// ---- Running the helper (no Tauri in here, so it can be tested on its own) ------------------------------

/// What happened when the helper was asked something.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The helper's one-line answer.
    Reply(String),
    /// No answer within the time limit. The helper was stopped.
    Timeout,
    /// The author pressed Cancel. The helper was stopped.
    Cancelled,
    /// The helper ended without answering (it crashed, or was closed from outside).
    Stopped,
    /// The helper could not be started at all. Holds the reason from Windows.
    CannotStart(String),
}

/// A running helper, so Cancel can stop it from another thread.
pub struct HelperRun {
    child: Mutex<Child>,
}

impl HelperRun {
    fn stop(&self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

/// Starts the helper, sends it one request line, and waits for one answer line.
/// `cancel` is checked every few milliseconds. `running` is filled in while the helper runs so `cancel_capture`
/// can stop it at once. The helper is always stopped and cleaned up before this returns.
pub fn run_helper(
    mut command: Command,
    request_line: &str,
    timeout: Duration,
    cancel: &AtomicBool,
    running: &Mutex<Option<Arc<HelperRun>>>,
) -> Outcome {
    if cancel.load(Ordering::SeqCst) {
        return Outcome::Cancelled;
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console window flashes up
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => return Outcome::CannotStart(e.to_string()),
    };
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let run = Arc::new(HelperRun { child: Mutex::new(child) });
    if let Ok(mut slot) = running.lock() {
        *slot = Some(run.clone());
    }

    let outcome = (|| {
        let (Some(mut stdin), Some(stdout)) = (stdin, stdout) else { return Outcome::Stopped };
        if writeln!(stdin, "{request_line}").and_then(|_| stdin.flush()).is_err() {
            return Outcome::Stopped;
        }
        // The answer is read on its own thread, so this thread is free to watch the clock and the Cancel flag.
        let (send, receive) = mpsc::channel::<Option<String>>();
        std::thread::spawn(move || {
            let mut line = String::new();
            let got = BufReader::new(stdout).read_line(&mut line).map(|n| n > 0).unwrap_or(false);
            let _ = send.send(if got { Some(line.trim().to_string()) } else { None });
        });
        let deadline = Instant::now() + timeout;
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Outcome::Cancelled;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Outcome::Timeout;
            }
            match receive.recv_timeout(left.min(Duration::from_millis(40))) {
                Ok(Some(line)) => return if cancel.load(Ordering::SeqCst) { Outcome::Cancelled } else { Outcome::Reply(line) },
                Ok(None) => return if cancel.load(Ordering::SeqCst) { Outcome::Cancelled } else { Outcome::Stopped },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Outcome::Stopped,
            }
        }
    })();

    // However it ended, the helper must not be left running.
    run.stop();
    if let Ok(mut child) = run.child.lock() {
        let _ = child.wait();
    }
    if let Ok(mut slot) = running.lock() {
        *slot = None;
    }
    outcome
}

/// Where the helper is: named by `OPENEXPLAINER_CAPTURE_HELPER` (for tests), next to the app, or, while the app is
/// being developed, in the capture-helper build folder above it.
pub fn find_helper(app_dir: &Path, from_env: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = from_env.filter(|p| p.is_file()) {
        return Some(path);
    }
    let beside = app_dir.join(HELPER_FILE);
    if beside.is_file() {
        return Some(beside);
    }
    app_dir
        .ancestors()
        .take(6)
        .map(|folder| folder.join("capture-helper").join("target").join("release").join(HELPER_FILE))
        .find(|candidate| candidate.is_file())
}

/// A new file name for a picture inside the capture folder in the temporary folder.
pub fn new_picture_path(counter: &AtomicU64) -> PathBuf {
    let n = counter.fetch_add(1, Ordering::SeqCst);
    capture_folder().join(format!("capture-{}-{}-{}.png", std::process::id(), std::time::UNIX_EPOCH.elapsed().map(|d| d.as_millis()).unwrap_or(0), n))
}

pub fn capture_folder() -> PathBuf {
    std::env::temp_dir().join("openexplainer-capture")
}

/// Puts the place for the pictures of a `recording-frames` request into it: the capture folder (made if it is not there yet) and a
/// name that starts `recording-` and is different every time. Whatever the page wrote for these two is replaced.
fn with_frame_place(object: &mut serde_json::Map<String, Value>, folder: &Path, n: u64) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("The folder for the pictures could not be made: {e}"))?;
    let millis = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_millis()).unwrap_or(0);
    object.insert("out_dir".into(), json!(folder.to_string_lossy()));
    object.insert("prefix".into(), json!(format!("recording-{}-{millis}-{n}", std::process::id())));
    Ok(())
}

// ---- The app's side: state, windows and commands -------------------------------------------------------

/// A rectangle as four whole numbers: left, top, width, height.
pub type Rect4 = (i32, i32, i32, i32);

#[derive(Default)]
pub struct CaptureState {
    busy: AtomicBool,
    cancel: AtomicBool,
    running: Mutex<Option<Arc<HelperRun>>>,
    counter: AtomicU64,
    /// Where the selection window sends the author's answer: a rectangle, or `None` for Cancel.
    selection: Mutex<Option<mpsc::Sender<Option<Rect4>>>>,
    /// Set by the selection window once its page has started, so the app knows it is really there.
    selection_ready: AtomicBool,
    /// Set when the author presses Stop in a click-by-click session: the clicks so far are kept.
    click_stop: AtomicBool,
    /// How many clicks the session has captured so far, for the Stop window.
    click_count: AtomicU32,
}

/// Puts the main window back, and closes the Cancel window, however the capture ended.
struct Choreography {
    app: AppHandle,
    bar: Option<WebviewWindow>,
    hid_main: bool,
}

impl Choreography {
    /// Shows the Cancel window first, so there is always a way to stop, and only then hides the main window.
    fn begin(app: &AppHandle, seconds: u64, wait_seconds: u64) -> Result<Self, String> {
        let bar = open_bar(app, seconds, wait_seconds)?;
        Ok(Self::with_bar(app, bar))
    }

    /// The same, for a small window that is already showing (the Stop window of a click-by-click session).
    fn with_bar(app: &AppHandle, bar: WebviewWindow) -> Self {
        let mut hid_main = false;
        if let Some(main) = app.get_webview_window("main") {
            // A window that is not showing (the hidden page of MCP mode) is left as it is, so it is not shown when the capture ends.
            if main.is_visible().unwrap_or(true) {
                hid_main = main.hide().is_ok();
            }
        }
        Choreography { app: app.clone(), bar: Some(bar), hid_main }
    }

    /// Closes the Cancel window but keeps the main window hidden: the snapshot is taken, and the selection window is next.
    fn end_bar(&mut self) {
        if let Some(bar) = self.bar.take() {
            let _ = bar.destroy();
        }
    }
}

impl Drop for Choreography {
    fn drop(&mut self) {
        if let Some(bar) = self.bar.take() {
            let _ = bar.destroy();
        }
        if self.hid_main {
            if let Some(main) = self.app.get_webview_window("main") {
                let _ = main.show();
                let _ = main.unminimize();
                let _ = main.set_focus();
            }
        }
    }
}

/// How far the Cancel and Stop windows sit from the corner of the screen, in logical pixels.
const BAR_MARGIN: f64 = 16.0;

/// The top right corner of a screen, as the position for a window `width` pixels wide. `at` is where the screen starts on the whole desktop and
/// `screen_width` how wide it is, both in real pixels (`at` is negative for a screen left of or above the main one), and `scale` is that screen's own
/// scale. The window system reads a position in the scale of the screen it falls on, so the answer is in that screen's scale too.
fn top_right_corner(at: (i32, i32), screen_width: u32, scale: f64, width: f64) -> (f64, f64) {
    let x = (at.0 as f64 + screen_width as f64) / scale - width - BAR_MARGIN;
    let y = at.1 as f64 / scale + BAR_MARGIN;
    (x, y)
}

/// Where the Cancel and Stop windows go: the top right corner of the screen the program's own window is on, so they appear where the author is
/// looking. The main screen is used when that cannot be told.
fn bar_corner(app: &AppHandle, width: f64) -> Option<(f64, f64)> {
    let program_screen = app.get_webview_window("main").and_then(|window| window.current_monitor().ok().flatten());
    let monitor = program_screen.or_else(|| app.primary_monitor().ok().flatten())?;
    let (at, size) = (monitor.position(), monitor.size());
    Some(top_right_corner((at.x, at.y), size.width, monitor.scale_factor(), width))
}

fn open_bar(app: &AppHandle, seconds: u64, wait_seconds: u64) -> Result<WebviewWindow, String> {
    let mut builder = WebviewWindowBuilder::new(app, BAR_LABEL, WebviewUrl::App("capture-bar.html".into()))
        .title(format!("{} is capturing", crate::config::APP_NAME))
        .inner_size(BAR_WIDTH, BAR_HEIGHT)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .always_on_top(true)
        .content_protected(true) // Windows leaves this window out of screen copies, so it is never in a picture
        // While it counts down to a capture the author is using another program, so this window must not take the keyboard from it.
        .focused(wait_seconds == 0)
        .initialization_script(format!("window.__CAPTURE_SECONDS = {seconds}; window.__CAPTURE_WAIT = {wait_seconds};"));
    // The top right corner of the screen the program is on.
    if let Some((x, y)) = bar_corner(app, BAR_WIDTH) {
        builder = builder.position(x, y);
    }
    let bar = builder.build().map_err(|e| e.to_string())?;
    // Closing the Cancel window with its own close button counts as pressing Cancel.
    let handle = app.clone();
    bar.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { .. } = event {
            cancel_now(&handle);
        }
    });
    Ok(bar)
}

fn cancel_now(app: &AppHandle) {
    let state = app.state::<CaptureState>();
    state.cancel.store(true, Ordering::SeqCst);
    let running = state.running.lock().ok().and_then(|slot| slot.clone());
    if let Some(run) = running {
        run.stop();
    }
}

fn app_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)).unwrap_or_default()
}

fn outcome_to_json(outcome: Outcome, seconds: u64) -> Value {
    match outcome {
        Outcome::Reply(line) => match serde_json::from_str::<Value>(&line) {
            Ok(reply) => json!({ "kind": "reply", "reply": reply }),
            Err(_) => json!({ "kind": "stopped" }),
        },
        Outcome::Timeout => json!({ "kind": "timeout", "seconds": seconds }),
        Outcome::Cancelled => json!({ "kind": "cancelled" }),
        Outcome::Stopped => json!({ "kind": "stopped" }),
        Outcome::CannotStart(why) => json!({ "kind": "unavailable", "reason": "cannot-start", "detail": why }),
    }
}

/// Asks the helper one thing, for at most `timeout_ms`. `request` is a helper request without its `id` or `out`: for the
/// `capture-` commands the app chooses where the picture goes. With `hide_app`, the main window is hidden and the Cancel
/// window shown for the duration.
///
/// Returns `{kind: "reply", reply}`, `{kind: "timeout", seconds}`, `{kind: "cancelled"}`, `{kind: "stopped"}`,
/// `{kind: "busy"}` or `{kind: "unavailable", reason, detail?}`. `crop-picture` also gets an `out` chosen here. The picture of a successful capture is in a temporary
/// file named in the reply's `result.path`; `take_capture_picture` hands it over and deletes it.
#[tauri::command]
pub async fn capture(app: AppHandle, request: Value, timeout_ms: u64, hide_app: bool, delay_ms: Option<u64>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || capture_blocking(app, request, timeout_ms, hide_app, delay_ms))
        .await
        .map_err(|e| e.to_string())
}

fn capture_blocking(app: AppHandle, request: Value, timeout_ms: u64, hide_app: bool, delay_ms: Option<u64>) -> Value {
    let state = app.state::<CaptureState>();
    if state.busy.swap(true, Ordering::SeqCst) {
        return json!({ "kind": "busy" });
    }
    state.cancel.store(false, Ordering::SeqCst);
    let result = capture_inner(&app, &state, request, timeout_ms, hide_app, delay_ms);
    state.busy.store(false, Ordering::SeqCst);
    result
}

fn capture_inner(app: &AppHandle, state: &CaptureState, request: Value, timeout_ms: u64, hide_app: bool, delay_ms: Option<u64>) -> Value {
    let seconds = (timeout_ms + 999) / 1000;
    let wait = wait_asked_for(delay_ms, hide_app);
    let Some(helper) = find_helper(&app_dir(), std::env::var_os("OPENEXPLAINER_CAPTURE_HELPER").map(PathBuf::from)) else {
        return json!({ "kind": "unavailable", "reason": "missing" });
    };
    let Some(mut object) = request.as_object().cloned() else {
        return json!({ "kind": "unavailable", "reason": "bad-request", "detail": "The capture request was not an object." });
    };
    let wants_picture = object.get("command").and_then(Value::as_str).map(|c| c.starts_with("capture-") || c == "crop-picture").unwrap_or(false);
    // Only a picture a capture made can be cropped, so the page cannot have the helper read any other picture on the PC (security review, 2026-11-13).
    if object.get("command").and_then(Value::as_str) == Some("crop-picture") {
        let source = object.get("source").and_then(Value::as_str).map(PathBuf::from);
        if !source.is_some_and(|s| is_capture_picture(&s, &capture_folder())) {
            return json!({ "kind": "unavailable", "reason": "bad-request", "detail": "Only a picture a capture made can be cropped." });
        }
    }
    object.insert("id".into(), json!(1));
    if wants_picture {
        let path = new_picture_path(&state.counter);
        object.insert("out".into(), json!(path.to_string_lossy()));
    }
    // The pictures cut out of a recording's video go in the capture folder too, under a name the app chooses, so the page can only
    // collect them with `take_capture_picture` and cannot have the helper write anywhere else.
    if object.get("command").and_then(Value::as_str) == Some("recording-frames") {
        if let Err(why) = with_frame_place(&mut object, &capture_folder(), state.counter.fetch_add(1, Ordering::SeqCst)) {
            return json!({ "kind": "unavailable", "reason": "bad-request", "detail": why });
        }
    }
    let line = Value::Object(object).to_string();

    // The Cancel window and the hidden main window last exactly as long as `_windows`.
    let _windows = if hide_app {
        match Choreography::begin(app, seconds, wait.as_secs()) {
            Ok(windows) => Some(windows),
            Err(why) => return json!({ "kind": "unavailable", "reason": "no-cancel-window", "detail": why }),
        }
    } else {
        None
    };
    // The wait the author asked for, so they can get the other program ready. The limit for the helper starts after it.
    if !wait.is_zero() && !wait_or_cancel(wait, &state.cancel) {
        return json!({ "kind": "cancelled" });
    }
    let outcome = run_helper(Command::new(&helper), &line, Duration::from_millis(timeout_ms), &state.cancel, &state.running);
    outcome_to_json(outcome, seconds)
}

/// Stops the capture that is running, if any. The Cancel window calls this.
#[tauri::command]
pub fn cancel_capture(app: AppHandle) -> bool {
    cancel_now(&app);
    true
}

/// Hands over the picture a capture made, as raw bytes, and deletes the temporary file. Only files the capture made in
/// its own temporary folder can be taken.
#[tauri::command]
pub fn take_capture_picture(path: String) -> Result<tauri::ipc::Response, String> {
    let bytes = take_picture_file(Path::new(&path), &capture_folder())?;
    Ok(tauri::ipc::Response::new(bytes))
}

pub fn take_picture_file(path: &Path, folder: &Path) -> Result<Vec<u8>, String> {
    read_picture_file(path, folder, true)
}

/// Is `path` a `.png` directly inside the capture folder (after following links)? The only pictures the app may read, delete or crop.
fn is_capture_picture(path: &Path, folder: &Path) -> bool {
    let (Ok(file), Ok(folder)) = (path.canonicalize(), folder.canonicalize()) else { return false };
    let is_png = file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("png"));
    is_png && file.parent() == Some(folder.as_path())
}

/// Reads a picture a capture made, optionally deleting the file. Only a `.png` directly inside the capture folder is allowed.
fn read_picture_file(path: &Path, folder: &Path, delete: bool) -> Result<Vec<u8>, String> {
    let file = path.canonicalize().map_err(|e| format!("The picture file could not be found: {e}"))?;
    let folder = folder.canonicalize().map_err(|e| format!("The capture folder could not be found: {e}"))?;
    let is_png = file.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false);
    if file.parent() != Some(folder.as_path()) || !is_png {
        return Err("That file is not a picture made by a capture.".to_string());
    }
    let bytes = std::fs::read(&file).map_err(|e| format!("The picture file could not be read: {e}"))?;
    if delete {
        let _ = std::fs::remove_file(&file);
    }
    Ok(bytes)
}

/// Hands over a picture a capture made WITHOUT deleting it. The selection window uses this to show the snapshot.
#[tauri::command]
pub fn read_capture_picture(path: String) -> Result<tauri::ipc::Response, String> {
    Ok(tauri::ipc::Response::new(read_picture_file(Path::new(&path), &capture_folder(), false)?))
}

/// Deletes a picture a capture made. Only a `.png` directly inside the capture folder can be deleted.
#[tauri::command]
pub fn discard_capture_picture(path: String) -> Result<(), String> {
    read_picture_file(Path::new(&path), &capture_folder(), true).map(|_| ())
}

/// Deletes capture pictures that are older than `older_than`, such as the leftovers of a run that was stopped. Returns how many.
pub fn sweep_old_pictures(folder: &Path, older_than: Duration) -> usize {
    let Ok(entries) = std::fs::read_dir(folder) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let ours = name.ends_with(".png") || name.ends_with(".png.partial");
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if ours && age.is_some_and(|age| age >= older_than) && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

// ---- Choosing a rectangle on a snapshot of a screen ------------------------------------------------------

/// The label of the full-screen selection window.
const SELECTION_LABEL: &str = "selection";
/// How long the selection page has to start before the app gives up on it and closes the window.
const SELECTION_START_LIMIT: Duration = Duration::from_secs(5);

fn four_numbers(value: &Value, names: [&str; 4]) -> Option<Rect4> {
    let get = |name: &str| value.get(name).and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok());
    Some((get(names[0])?, get(names[1])?, get(names[2])?, get(names[3])?))
}

/// `{left, top, width, height}` as numbers.
fn rect_from(value: &Value) -> Option<Rect4> {
    four_numbers(value, ["left", "top", "width", "height"])
}

/// `{x, y, width, height}` as numbers: a screen's place on the whole desktop.
fn screen_from(value: &Value) -> Option<Rect4> {
    four_numbers(value, ["x", "y", "width", "height"])
}

/// What the author did in the selection window.
#[derive(Debug, PartialEq)]
enum Answer {
    Rect(Rect4),
    Cancelled,
    /// The page never started, so nothing could be chosen.
    NeverStarted,
}

fn finish_selection(app: &AppHandle, answer: Option<Rect4>) {
    let state = app.state::<CaptureState>();
    let sender = state.selection.lock().ok().and_then(|slot| slot.clone());
    if let Some(sender) = sender {
        let _ = sender.send(answer);
    }
}

/// The selection page calls this once it has started and its snapshot is showing.
#[tauri::command]
pub fn selection_ready(app: AppHandle) {
    app.state::<CaptureState>().selection_ready.store(true, Ordering::SeqCst);
}

/// The selection page calls this when the author captures the rectangle (`rect`) or cancels (`rect` is null).
#[tauri::command]
pub fn selection_finish(app: AppHandle, rect: Option<Value>) {
    finish_selection(&app, rect.as_ref().and_then(rect_from));
}

/// Takes a snapshot of one screen, shows it full screen so the author can choose a rectangle on it, and reports the
/// choice. `screen` is `{x, y, width, height}` from `list-screens`; `initial` is `{left, top, width, height}` for the
/// rectangle to start with. Like `capture`, the main window hides and the Cancel window shows while the snapshot is taken.
///
/// Returns `{kind: "selected", snapshot, rect}` (the snapshot is left in the capture folder: the app cuts the rectangle
/// out of it and then discards it), `{kind: "cancelled"}` (the snapshot is already deleted), or one of the kinds
/// `capture` returns, including `{kind: "unavailable", reason: "selection-window"}` if the selection page did not start.
#[tauri::command]
pub async fn select_region(app: AppHandle, screen: Value, initial: Value, timeout_ms: u64, delay_ms: Option<u64>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || select_blocking(app, screen, initial, timeout_ms, delay_ms))
        .await
        .map_err(|e| e.to_string())
}

fn select_blocking(app: AppHandle, screen: Value, initial: Value, timeout_ms: u64, delay_ms: Option<u64>) -> Value {
    let state = app.state::<CaptureState>();
    if state.busy.swap(true, Ordering::SeqCst) {
        return json!({ "kind": "busy" });
    }
    state.cancel.store(false, Ordering::SeqCst);
    let result = select_inner(&app, &state, &screen, &initial, timeout_ms, delay_ms);
    state.busy.store(false, Ordering::SeqCst);
    result
}

fn select_inner(app: &AppHandle, state: &CaptureState, screen: &Value, initial: &Value, timeout_ms: u64, delay_ms: Option<u64>) -> Value {
    let seconds = (timeout_ms + 999) / 1000;
    let wait = wait_asked_for(delay_ms, true);
    let Some(helper) = find_helper(&app_dir(), std::env::var_os("OPENEXPLAINER_CAPTURE_HELPER").map(PathBuf::from)) else {
        return json!({ "kind": "unavailable", "reason": "missing" });
    };
    let Some(place) = screen_from(screen) else {
        return json!({ "kind": "unavailable", "reason": "bad-request", "detail": "The screen was not described with x, y, width and height." });
    };
    let (sx, sy, sw, sh) = place;
    let snapshot = new_picture_path(&state.counter);
    let request = json!({ "id": 1, "command": "capture-region", "x": sx, "y": sy, "width": sw, "height": sh, "out": snapshot.to_string_lossy() }).to_string();

    // 1. The snapshot, with the main window hidden and the Cancel window shown, exactly like a capture.
    let mut windows = match Choreography::begin(app, seconds, wait.as_secs()) {
        Ok(windows) => windows,
        Err(why) => return json!({ "kind": "unavailable", "reason": "no-cancel-window", "detail": why }),
    };
    // The wait comes before the snapshot, so a menu opened during it is in the snapshot.
    if !wait.is_zero() && !wait_or_cancel(wait, &state.cancel) {
        return json!({ "kind": "cancelled" });
    }
    let outcome = run_helper(Command::new(&helper), &request, Duration::from_millis(timeout_ms), &state.cancel, &state.running);
    windows.end_bar();
    let line = match outcome {
        Outcome::Reply(line) => line,
        other => return outcome_to_json(other, seconds),
    };
    let Ok(reply) = serde_json::from_str::<Value>(&line) else { return json!({ "kind": "stopped" }) };
    if reply.get("ok") != Some(&Value::Bool(true)) {
        return json!({ "kind": "reply", "reply": reply });
    }
    let snapshot_text = reply.pointer("/result/path").and_then(Value::as_str).unwrap_or_default().to_string();
    let discard = || {
        let _ = std::fs::remove_file(&snapshot_text);
    };

    // 2. The full-screen selection window. It is always closed, and the snapshot deleted unless a rectangle was chosen.
    let (send, receive) = mpsc::channel();
    if let Ok(mut slot) = state.selection.lock() {
        *slot = Some(send);
    }
    state.selection_ready.store(false, Ordering::SeqCst);
    let window = match open_selection(app, &snapshot_text, place, screen, initial) {
        Ok(window) => window,
        Err(why) => {
            discard();
            return json!({ "kind": "unavailable", "reason": "selection-window", "detail": why });
        }
    };
    let answer = wait_for_answer(app, state, &receive);
    if let Ok(mut slot) = state.selection.lock() {
        *slot = None;
    }
    let _ = window.destroy();
    match answer {
        Answer::Rect(rect @ (left, top, width, height)) if left >= 0 && top >= 0 && width >= 1 && height >= 1 && left + width <= sw && top + height <= sh => {
            json!({ "kind": "selected", "snapshot": snapshot_text, "rect": { "left": rect.0, "top": rect.1, "width": rect.2, "height": rect.3 } })
        }
        Answer::Rect(_) => {
            discard();
            json!({ "kind": "unavailable", "reason": "bad-request", "detail": "The rectangle that was chosen is not on the screen." })
        }
        Answer::Cancelled => {
            discard();
            json!({ "kind": "cancelled" })
        }
        Answer::NeverStarted => {
            discard();
            json!({ "kind": "unavailable", "reason": "selection-window", "detail": "The selection page did not start." })
        }
    }
}

/// Waits for the author's answer. There is no time limit on choosing, but the window must start within a few seconds, and
/// a window that has vanished counts as Cancel, so a full-screen window can never be left stuck on the screen.
fn wait_for_answer(app: &AppHandle, state: &CaptureState, receive: &mpsc::Receiver<Option<Rect4>>) -> Answer {
    let started = Instant::now();
    loop {
        match receive.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(rect)) => return Answer::Rect(rect),
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return Answer::Cancelled,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if !state.selection_ready.load(Ordering::SeqCst) && started.elapsed() > SELECTION_START_LIMIT {
                    return Answer::NeverStarted;
                }
                if app.get_webview_window(SELECTION_LABEL).is_none() {
                    return Answer::Cancelled;
                }
            }
        }
    }
}

/// Opens the selection window over one screen (given by its place on the desktop, in real pixels).
fn open_selection(app: &AppHandle, snapshot: &str, place: Rect4, screen: &Value, initial: &Value) -> Result<WebviewWindow, String> {
    let (x, y, width, height) = place;
    // A page that does not exist is how a test makes the window fail to start, to prove the fail-safe works.
    let page = std::env::var("OPENEXPLAINER_SELECTION_PAGE").unwrap_or_else(|_| "selection.html".to_string());
    let data = json!({ "snapshot": snapshot, "screen": screen, "initial": initial });
    let window = WebviewWindowBuilder::new(app, SELECTION_LABEL, WebviewUrl::App(page.into()))
        .title("Select the part of the screen to capture")
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(false) // stays in the taskbar and in Alt+Tab, so there is always a way back
        .shadow(false)
        .visible(false)
        .focused(true)
        .initialization_script(format!("window.__SELECTION = {data};"))
        .build()
        .map_err(|e| e.to_string())?;
    // Exactly over the screen, in real pixels, wherever that screen is on the desktop and whatever its display scaling.
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.set_size(PhysicalSize::new(width.max(1) as u32, height.max(1) as u32));
    window.show().map_err(|e| e.to_string())?;
    let _ = window.set_focus();
    // Closing the window any other way (Alt+F4, the taskbar) counts as Cancel.
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { .. } = event {
            finish_selection(&handle, None);
        }
    });
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("openexplainer-app-tests-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_bar_goes_in_the_top_right_corner_of_the_screen_it_is_given() {
        // The main screen, 1920 wide at 100%, a 440 wide window and the 16 pixel margin.
        assert_eq!(top_right_corner((0, 0), 1920, 1.0, 440.0), (1464.0, 16.0));
        // A screen above the main one starts at a negative y; the window stays on it and is not pulled down onto the main screen.
        assert_eq!(top_right_corner((7, -1080), 1920, 1.0, 440.0), (1471.0, -1064.0));
        // A screen left of the main one starts at a negative x.
        assert_eq!(top_right_corner((-1920, 0), 1920, 1.0, 420.0), (-436.0, 16.0));
        // At 150% the numbers are in that screen's own scale: 2880 real pixels are 1920 logical ones.
        assert_eq!(top_right_corner((0, 0), 2880, 1.5, 420.0), (1484.0, 16.0));
    }

    #[test]
    fn the_pictures_of_a_recording_go_where_the_app_says_whatever_the_page_asked() {
        let folder = fresh_folder("frames-place").join("not-made-yet");
        let mut object = json!({ "command": "recording-frames", "out_dir": "C:\\Users\\someone\\Documents", "prefix": "..\\..\\x" })
            .as_object()
            .cloned()
            .unwrap();
        with_frame_place(&mut object, &folder, 7).unwrap();
        assert!(folder.is_dir(), "the folder is made");
        assert_eq!(object["out_dir"], json!(folder.to_string_lossy()));
        let prefix = object["prefix"].as_str().unwrap();
        assert!(prefix.starts_with("recording-") && prefix.ends_with("-7") && prefix.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    }

    /// A stand-in for the helper: a short PowerShell script. It reads one line, then does `body`.
    #[cfg(windows)]
    fn fake_helper(body: &str) -> Command {
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &format!("$null = [Console]::In.ReadLine(); {body}")]);
        command
    }

    #[cfg(windows)]
    fn idle() -> (AtomicBool, Mutex<Option<Arc<HelperRun>>>) {
        (AtomicBool::new(false), Mutex::new(None))
    }

    #[cfg(windows)]
    #[test]
    fn an_answer_comes_back_as_it_was_written() {
        let (cancel, running) = idle();
        let command = fake_helper("[Console]::Out.WriteLine('{\"id\":1,\"ok\":true,\"result\":{}}')");
        let outcome = run_helper(command, "{}", Duration::from_secs(20), &cancel, &running);
        assert_eq!(outcome, Outcome::Reply("{\"id\":1,\"ok\":true,\"result\":{}}".to_string()));
        assert!(running.lock().unwrap().is_none(), "nothing is left registered");
    }

    #[cfg(windows)]
    #[test]
    fn a_helper_that_never_answers_is_stopped_at_the_time_limit() {
        let (cancel, running) = idle();
        let started = Instant::now();
        let outcome = run_helper(fake_helper("Start-Sleep -Seconds 60"), "{}", Duration::from_millis(1200), &cancel, &running);
        assert_eq!(outcome, Outcome::Timeout);
        assert!(started.elapsed() < Duration::from_secs(10), "it did not wait for the helper to finish");
        assert!(running.lock().unwrap().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn cancel_stops_the_wait_at_once() {
        let (cancel, running) = idle();
        let cancel = Arc::new(cancel);
        let running = Arc::new(running);
        let (c, r) = (cancel.clone(), running.clone());
        let canceller = std::thread::spawn(move || {
            // Wait until the helper is really running, then press "Cancel" the way the Cancel window does.
            while r.lock().unwrap().is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
            c.store(true, Ordering::SeqCst);
            if let Some(run) = r.lock().unwrap().as_ref() {
                run.stop();
            }
        });
        let started = Instant::now();
        let outcome = run_helper(fake_helper("Start-Sleep -Seconds 60"), "{}", Duration::from_secs(30), &cancel, &running);
        canceller.join().unwrap();
        assert_eq!(outcome, Outcome::Cancelled);
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[cfg(windows)]
    #[test]
    fn cancel_pressed_before_the_helper_starts_is_not_lost() {
        let (cancel, running) = idle();
        cancel.store(true, Ordering::SeqCst);
        assert_eq!(run_helper(fake_helper("exit 0"), "{}", Duration::from_secs(5), &cancel, &running), Outcome::Cancelled);
    }

    #[cfg(windows)]
    #[test]
    fn a_helper_that_ends_without_answering_is_reported() {
        let (cancel, running) = idle();
        assert_eq!(run_helper(fake_helper("exit 3"), "{}", Duration::from_secs(20), &cancel, &running), Outcome::Stopped);
    }

    #[test]
    fn a_helper_that_cannot_start_says_why() {
        let cancel = AtomicBool::new(false);
        let running = Mutex::new(None);
        let outcome = run_helper(Command::new("C:\\no\\such\\folder\\helper.exe"), "{}", Duration::from_secs(5), &cancel, &running);
        assert!(matches!(outcome, Outcome::CannotStart(why) if !why.is_empty()));
    }

    #[test]
    fn the_helper_is_found_beside_the_app_or_in_the_build_folder_above_it() {
        let root = fresh_folder("find");
        let app = root.join("src-tauri").join("target").join("debug");
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(find_helper(&app, None), None, "nothing built yet");
        let built = root.join("capture-helper").join("target").join("release");
        std::fs::create_dir_all(&built).unwrap();
        std::fs::write(built.join(HELPER_FILE), b"x").unwrap();
        assert_eq!(find_helper(&app, None), Some(built.join(HELPER_FILE)), "found by walking up");
        std::fs::write(app.join(HELPER_FILE), b"x").unwrap();
        assert_eq!(find_helper(&app, None), Some(app.join(HELPER_FILE)), "beside the app wins");
        let named = root.join("named.exe");
        std::fs::write(&named, b"x").unwrap();
        assert_eq!(find_helper(&app, Some(named.clone())), Some(named), "the environment variable wins over both");
        assert_eq!(find_helper(&app, Some(root.join("missing.exe"))), Some(app.join(HELPER_FILE)), "a missing named file is ignored");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn picture_paths_are_new_every_time_and_inside_the_capture_folder() {
        let counter = AtomicU64::new(0);
        let (a, b) = (new_picture_path(&counter), new_picture_path(&counter));
        assert_ne!(a, b);
        assert_eq!(a.parent(), Some(capture_folder().as_path()));
        assert_eq!(a.extension().and_then(|e| e.to_str()), Some("png"));
    }

    #[test]
    fn only_a_picture_in_the_capture_folder_can_be_taken_and_it_is_deleted_after() {
        let folder = fresh_folder("take");
        let picture = folder.join("a.png");
        std::fs::write(&picture, b"png bytes").unwrap();
        assert_eq!(take_picture_file(&picture, &folder).unwrap(), b"png bytes".to_vec());
        assert!(!picture.exists(), "the temporary file is gone");

        let elsewhere = fresh_folder("elsewhere").join("b.png");
        std::fs::write(&elsewhere, b"x").unwrap();
        assert!(take_picture_file(&elsewhere, &folder).is_err(), "another folder is refused");
        assert!(elsewhere.exists(), "and the file is left alone");

        let not_a_picture = folder.join("c.txt");
        std::fs::write(&not_a_picture, b"x").unwrap();
        assert!(take_picture_file(&not_a_picture, &folder).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_a_picture_a_capture_made_can_be_cropped() {
        let folder = fresh_folder("crop-source");
        let picture = folder.join("snap.png");
        std::fs::write(&picture, b"x").unwrap();
        assert!(is_capture_picture(&picture, &folder));
        let elsewhere = fresh_folder("crop-elsewhere").join("x.png");
        std::fs::write(&elsewhere, b"x").unwrap();
        assert!(!is_capture_picture(&elsewhere, &folder), "a picture in another folder");
        assert!(!is_capture_picture(&folder.join("missing.png"), &folder), "a picture that is not there");
        std::fs::write(folder.join("notes.txt"), b"x").unwrap();
        assert!(!is_capture_picture(&folder.join("notes.txt"), &folder), "a file that is not a PNG");
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(elsewhere.parent().unwrap());
    }

    #[test]
    fn a_picture_can_be_read_without_being_deleted_and_only_from_the_capture_folder() {
        let folder = fresh_folder("read");
        let picture = folder.join("snap.png");
        std::fs::write(&picture, b"pixels").unwrap();
        assert_eq!(read_picture_file(&picture, &folder, false).unwrap(), b"pixels".to_vec());
        assert!(picture.exists(), "reading does not delete");
        assert_eq!(read_picture_file(&picture, &folder, true).unwrap(), b"pixels".to_vec());
        assert!(!picture.exists(), "taking does");
        let elsewhere = fresh_folder("read-elsewhere").join("x.png");
        std::fs::write(&elsewhere, b"x").unwrap();
        assert!(read_picture_file(&elsewhere, &folder, false).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn old_pictures_are_swept_out_and_nothing_else_is_touched() {
        let folder = fresh_folder("sweep");
        std::fs::write(folder.join("a.png"), b"x").unwrap();
        std::fs::write(folder.join("b.PNG.partial"), b"x").unwrap();
        std::fs::write(folder.join("keep.txt"), b"x").unwrap();
        assert_eq!(sweep_old_pictures(&folder, Duration::from_secs(3600)), 0, "nothing is an hour old yet");
        assert!(folder.join("a.png").exists());
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(sweep_old_pictures(&folder, Duration::from_millis(10)), 2, "both pictures are older than 10 ms");
        assert!(!folder.join("a.png").exists() && !folder.join("b.PNG.partial").exists());
        assert!(folder.join("keep.txt").exists(), "a file that is not a capture picture is left alone");
        assert_eq!(sweep_old_pictures(&folder.join("missing"), Duration::ZERO), 0, "a missing folder is fine");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_wait_runs_its_full_length_when_nobody_cancels() {
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        assert!(wait_or_cancel(Duration::from_millis(300), &cancel));
        assert!(started.elapsed() >= Duration::from_millis(290), "it waited the whole time");
        assert!(wait_or_cancel(Duration::ZERO, &cancel), "no wait at all is fine");
    }

    #[test]
    fn cancel_ends_a_long_wait_at_once() {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let presser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            flag.store(true, Ordering::SeqCst);
        });
        let started = Instant::now();
        assert!(!wait_or_cancel(Duration::from_secs(30), &cancel), "cancelled, not finished");
        presser.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(2), "it did not wait out the 30 seconds");
        assert!(!wait_or_cancel(Duration::from_secs(30), &cancel), "a Cancel already pressed stops the next wait at once");
    }

    #[test]
    fn the_wait_is_only_for_captures_that_hide_the_app_and_never_longer_than_a_minute() {
        assert_eq!(wait_asked_for(Some(5000), true), Duration::from_secs(5));
        assert_eq!(wait_asked_for(Some(5000), false), Duration::ZERO, "a list needs no wait");
        assert_eq!(wait_asked_for(None, true), Duration::ZERO);
        assert_eq!(wait_asked_for(Some(999_999_999), true), Duration::from_secs(60), "the app caps it whatever the page asks for");
    }

    #[test]
    fn rectangles_and_screens_are_read_from_their_numbers() {
        assert_eq!(rect_from(&json!({ "left": 1, "top": 2, "width": 3, "height": 4 })), Some((1, 2, 3, 4)));
        assert_eq!(screen_from(&json!({ "x": 7, "y": -1080, "width": 1920, "height": 1080, "primary": false })), Some((7, -1080, 1920, 1080)));
        assert_eq!(rect_from(&json!({ "left": 1, "top": 2, "width": 3 })), None, "a missing number");
        assert_eq!(rect_from(&json!({ "left": "1", "top": 2, "width": 3, "height": 4 })), None, "text is not a number");
        assert_eq!(rect_from(&json!({ "left": 1.5, "top": 2, "width": 3, "height": 4 })), None, "a fraction is not a whole number");
        assert_eq!(rect_from(&json!({ "left": 99999999999i64, "top": 2, "width": 3, "height": 4 })), None, "too large");
    }

    #[test]
    fn outcomes_become_the_messages_the_app_expects() {
        assert_eq!(outcome_to_json(Outcome::Timeout, 20), json!({ "kind": "timeout", "seconds": 20 }));
        assert_eq!(outcome_to_json(Outcome::Cancelled, 20), json!({ "kind": "cancelled" }));
        assert_eq!(outcome_to_json(Outcome::Stopped, 20), json!({ "kind": "stopped" }));
        assert_eq!(outcome_to_json(Outcome::Reply("{\"ok\":true}".into()), 20), json!({ "kind": "reply", "reply": { "ok": true } }));
        assert_eq!(outcome_to_json(Outcome::Reply("not json".into()), 20), json!({ "kind": "stopped" }), "an unreadable answer counts as no answer");
    }
}
