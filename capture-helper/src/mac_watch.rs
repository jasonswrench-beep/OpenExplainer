// SPDX-License-Identifier: Apache-2.0
//! Click-by-click capture on a Mac.
//!
//! An event tap that only listens (it can never change, delay or block a click) is told about every mouse button press. For each
//! click it asks ScreenCaptureKit at once for a picture of the whole display the click is on, with OpenStage Capture's own windows
//! left out of the picture, and asks the Mac's accessibility information what is under the pointer. A third thread then saves the
//! picture and tells the app about the click, one JSON line each, exactly as on Windows (`watch_windows.rs`), so the app cannot
//! tell the two apart.
//!
//! One difference: Windows lets the helper hold a click back for a moment while it copies the screen, so the picture shows the
//! screen just before the program reacted. A Mac tap that only listens cannot hold a click, so the picture is asked for the
//! moment the click is seen and arrives a few hundredths of a second later. A program that reacts at once (a menu that opens as
//! the button goes down) may already show its reaction. `held_ms` is always 0 on a Mac, and a picture that came slowly says so in
//! the click's note.
//!
//! What this never does: it does not watch the keyboard, it writes nothing to disk except the pictures, it ignores clicks in
//! OpenStage Capture's own windows (so the Stop button is not a step), and it never reads what is typed in a box: a password box
//! is not asked for one word, and no item's value is ever read.
//!
//! Written and type-checked on Windows for the Mac target; it has not been run on a real Mac yet.

use super::{
    check_screen_permission, display_at, display_filter, main_scale, own_window_at, picture_bgra, picture_settings, programs_to_skip,
    request_picture, shareable_content, Display, Handed, PictureAnswer,
};
use crate::clicks::{self, Button, ClickRecord, Ended, RawTarget, Settings};
use crate::mac_rules;
use crate::pixels::Rect;
use crate::protocol::{code, send_line, CaptureError};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_application_services::{kAXTrustedCheckOptionPrompt, AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{kCFRunLoopCommonModes, CFDictionary, CFMachPort, CFRetained, CFRunLoop, CFString, CFType, CGPoint, CGSize};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType};
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use objc2_screen_capture_kit::{SCContentFilter, SCStreamConfiguration};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// What to tell the author when the Mac has not allowed OpenStage Capture to see what is clicked.
const ACCESS_PERMISSION: &str = "The Mac has not allowed OpenStage Capture to watch clicks, so click-by-click capture cannot start. Open System Settings, choose Privacy and Security, then Accessibility, and turn on OpenStage Capture. Then quit OpenStage Capture and open it again.";

/// How long to wait for the Mac to say what was clicked before giving up on that part (the same as on Windows).
const AX_WAIT: Duration = Duration::from_millis(2500);
/// How long the Mac may take to answer one question about an item, so a program that has stopped responding cannot hold this up.
const AX_TIMEOUT_SECONDS: f32 = 1.5;
/// How long to wait for a click's picture.
const PICTURE_WAIT: Duration = Duration::from_secs(3);
/// A picture that arrives later than this after its click is said to be late in the click's note.
const SLOW_PICTURE_MS: u64 = 250;
/// How many pictures may be waiting to be saved. More than this and the click is skipped (and counted).
const MOST_WAITING: u32 = 6;
/// How old the remembered picture settings for a display may get before they are made again (in case a program of the app's
/// started since, or a display was connected).
const FILTER_AGE: Duration = Duration::from_secs(10);
/// The double-click time when the Mac does not say.
const USUAL_DOUBLE_CLICK: Duration = Duration::from_millis(500);

struct Shared {
    stop: AtomicBool,
    done: AtomicBool,
    /// Clicks whose picture was asked for.
    taken: AtomicU32,
    /// Clicks whose picture was not taken or not saved.
    skipped: AtomicU32,
    /// Clicks that were reported to the app.
    reported: AtomicU32,
    waiting: AtomicU32,
    last_activity_ms: AtomicU64,
    started: Instant,
}

/// A session in progress. The app asks it to stop; it says it is `done` after it has sent its last line.
pub struct Watching {
    shared: Arc<Shared>,
}

impl Watching {
    pub fn request_stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }

    pub fn is_done(&self) -> bool {
        self.shared.done.load(Ordering::SeqCst)
    }
}

enum Msg {
    Click(Box<Down>),
    Double(u32),
    Stop,
}

/// A picture of a display, with the display's place on the desktop and how long after the click it arrived.
struct Picture {
    screen: Rect,
    image: PictureAnswer,
    after_ms: u64,
}

/// One click, with its picture and what was clicked still on their way.
struct Down {
    n: u32,
    button: Button,
    /// Where the pointer was, in desktop pixels.
    x: i32,
    y: i32,
    picture: Receiver<Picture>,
    ax: Receiver<Option<RawTarget>>,
    at: Instant,
}

/// A request for a picture of the display under a click.
struct Shot {
    x: i32,
    y: i32,
    at: Instant,
    reply: Sender<Picture>,
}

/// A question for the thread that asks the accessibility information: what is at this point (desktop pixels).
struct AxJob {
    x: i32,
    y: i32,
    reply: Sender<Option<RawTarget>>,
}

// ---- The event tap ----------------------------------------------------------------------------------------

/// What the tap needs. It lives on the tap's own thread, boxed, and the tap is given its address.
struct Tap {
    shared: Arc<Shared>,
    skip: HashSet<u32>,
    to_emitter: Sender<Msg>,
    to_shooter: Sender<Shot>,
    to_ax: Sender<AxJob>,
    last: Option<(u32, Button)>,
    next_n: u32,
    max_clicks: u32,
    scale: f64,
    /// The tap itself, so it can be switched on again if the Mac switches it off for being slow.
    port: Option<CFRetained<CFMachPort>>,
}

// A `Tap` is made on the starting thread with no `port`, and moved once to the tap thread, which makes the port and is the only
// thread that ever uses it.
unsafe impl Send for Tap {}

unsafe extern "C-unwind" fn tap_callback(_proxy: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, user_info: *mut c_void) -> *mut CGEvent {
    let tap = unsafe { &mut *(user_info as *mut Tap) };
    // A bug here must never reach the Mac's own code. The tap only listens, so the click goes on whatever happens.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
            if let Some(port) = &tap.port {
                CGEvent::tap_enable(port, true);
            }
            return;
        }
        let event = unsafe { event.as_ref() };
        let button = if kind == CGEventType::LeftMouseDown {
            Some(Button::Left)
        } else if kind == CGEventType::RightMouseDown {
            Some(Button::Right)
        } else if kind == CGEventType::OtherMouseDown {
            mac_rules::other_button(CGEvent::integer_value_field(Some(event), CGEventField::MouseEventButtonNumber))
        } else {
            None
        };
        if let Some(button) = button {
            let at = CGEvent::location(Some(event));
            let count = CGEvent::integer_value_field(Some(event), CGEventField::MouseEventClickState);
            tap.mouse_down(button, at, count);
        }
    }));
    event.as_ptr()
}

impl Tap {
    fn mouse_down(&mut self, button: Button, at: CGPoint, count: i64) {
        let started = Instant::now();
        if self.shared.stop.load(Ordering::Relaxed) || self.shared.taken.load(Ordering::Relaxed) >= self.max_clicks {
            return;
        }
        let (x, y) = ((at.x * self.scale).round() as i32, (at.y * self.scale).round() as i32);
        // A click in one of OpenStage Capture's own windows (the Stop button) is not a step.
        if own_window_at(x, y, &self.skip) {
            return;
        }
        // The second click of a double-click is the same step as the first. The Mac counts the clicks itself.
        if mac_rules::is_second_click(count, self.last.map(|(_, b)| b), button) {
            if let Some((n, _)) = self.last.take() {
                let _ = self.to_emitter.send(Msg::Double(n));
            }
            return;
        }
        if self.shared.waiting.load(Ordering::Relaxed) >= MOST_WAITING {
            self.shared.skipped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        // The picture first, as soon as possible, then what is there.
        let (picture_reply, picture) = mpsc::channel();
        let _ = self.to_shooter.send(Shot { x, y, at: started, reply: picture_reply });
        let (ax_reply, ax) = mpsc::channel();
        let _ = self.to_ax.send(AxJob { x, y, reply: ax_reply });
        let n = self.next_n;
        self.next_n += 1;
        self.shared.taken.fetch_add(1, Ordering::Relaxed);
        self.shared.waiting.fetch_add(1, Ordering::Relaxed);
        self.shared.last_activity_ms.store(self.shared.started.elapsed().as_millis() as u64, Ordering::Relaxed);
        let _ = self.to_emitter.send(Msg::Click(Box::new(Down { n, button, x, y, picture, ax, at: started })));
        self.last = Some((n, button));
    }
}

fn mask(kind: CGEventType) -> CGEventMask {
    1u64 << kind.0
}

/// The tap thread's run loop, to stop it from another thread.
struct LoopHandle(CFRetained<CFRunLoop>);
unsafe impl Send for LoopHandle {}

impl LoopHandle {
    fn stop(&self) {
        self.0.stop();
    }
}

/// The thread that owns the tap. A tap only works while its thread's run loop runs.
fn run_tap(tap: Tap, ready: Sender<Result<LoopHandle, String>>) {
    let mut tap = Box::new(tap);
    let events = mask(CGEventType::LeftMouseDown) | mask(CGEventType::RightMouseDown) | mask(CGEventType::OtherMouseDown);
    let user_info = &mut *tap as *mut Tap as *mut c_void;
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            events,
            Some(tap_callback),
            user_info,
        )
    };
    let Some(port) = port else {
        let _ = ready.send(Err("the Mac would not make the event tap".to_string()));
        return;
    };
    let (Some(source), Some(run_loop)) = (CFMachPort::new_run_loop_source(None, Some(&port), 0), CFRunLoop::current()) else {
        let _ = ready.send(Err("the Mac would not run the event tap".to_string()));
        return;
    };
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    CGEvent::tap_enable(&port, true);
    tap.port = Some(port.clone());
    let _ = ready.send(Ok(LoopHandle(run_loop)));
    CFRunLoop::run();
    CGEvent::tap_enable(&port, false);
    // The tap's senders are let go here, which tells the other threads nothing more will come.
    drop(tap);
}

// ---- Taking the pictures ------------------------------------------------------------------------------------

/// The settings for one display's pictures, made once and used for every click on it.
struct DisplaySettings {
    display: Display,
    filter: Retained<SCContentFilter>,
    config: Retained<SCStreamConfiguration>,
}

/// Makes the picture settings for every display: a whole display, drawn at its size in desktop pixels, with OpenStage Capture
/// and the helper left out of the content.
fn make_settings(skip: &HashSet<u32>) -> Result<HashMap<u32, DisplaySettings>, CaptureError> {
    let content = shareable_content()?;
    let mut made = HashMap::new();
    for display in super::displays() {
        if let Some(filter) = display_filter(&content, display.id, skip) {
            let config = picture_settings(display.rect.width(), display.rect.height(), None);
            made.insert(display.id, DisplaySettings { display, filter, config });
        }
    }
    if made.is_empty() {
        return Err(CaptureError::new(code::CAPTURE_FAILED, "The Mac would not capture any display, so click-by-click capture cannot start."));
    }
    Ok(made)
}

/// The thread that asks for the pictures. Each request goes out at once; the Mac answers on a thread of its own, straight to the
/// click's own channel.
fn run_shooter(jobs: Receiver<Shot>, skip: HashSet<u32>, first: Handed<HashMap<u32, DisplaySettings>>) {
    let mut settings = first.0;
    let mut made_at = Instant::now();
    for shot in jobs {
        let display = display_at(shot.x, shot.y);
        let known = display.is_some_and(|d| settings.contains_key(&d.id));
        if !known {
            if let Ok(fresh) = make_settings(&skip) {
                settings = fresh;
                made_at = Instant::now();
            }
        }
        match display.and_then(|d| settings.get(&d.id)) {
            Some(one) => {
                let (tx, rx) = mpsc::channel();
                request_picture(&one.filter, &one.config, tx);
                let (screen, at, reply) = (one.display.rect, shot.at, shot.reply);
                // Waiting for the answer is done by a short-lived thread, so the next click's picture is asked for at once.
                thread::spawn(move || {
                    let image = rx.recv_timeout(PICTURE_WAIT).unwrap_or_else(|_| Err("the Mac did not take the picture in time".to_string()));
                    let _ = reply.send(Picture { screen, image, after_ms: at.elapsed().as_millis() as u64 });
                });
            }
            None => {
                let _ = shot.reply.send(Picture {
                    screen: Rect { left: 0, top: 0, right: 0, bottom: 0 },
                    image: Err("the Mac did not know the display that was clicked".to_string()),
                    after_ms: shot.at.elapsed().as_millis() as u64,
                });
            }
        }
        // Remade now and then, after the picture was asked for, so no click waits for it.
        if made_at.elapsed() >= FILTER_AGE {
            if let Ok(fresh) = make_settings(&skip) {
                settings = fresh;
            }
            made_at = Instant::now();
        }
    }
}

// ---- Asking what was clicked -------------------------------------------------------------------------------

/// An accessibility attribute's value, owned.
fn attribute(element: &AXUIElement, name: &str) -> Option<Retained<AnyObject>> {
    let name = CFString::from_str(name);
    let mut value: *const CFType = std::ptr::null();
    let error = unsafe { element.copy_attribute_value(&name, NonNull::from(&mut value)) };
    if error != AXError::Success || value.is_null() {
        return None;
    }
    // A CF object is an Objective-C object, and the copy is ours to let go.
    unsafe { Retained::from_raw(value as *mut AnyObject) }
}

fn text(element: &AXUIElement, name: &str) -> Option<String> {
    attribute(element, name)?.downcast::<NSString>().ok().map(|s| s.to_string())
}

fn number(element: &AXUIElement, name: &str) -> Option<i64> {
    attribute(element, name)?.downcast::<NSNumber>().ok().map(|n| n.integerValue() as i64)
}

fn parent(element: &AXUIElement) -> Option<CFRetained<AXUIElement>> {
    let value = attribute(element, "AXParent")?;
    let raw = Retained::into_raw(value) as *mut AXUIElement;
    NonNull::new(raw).map(|raw| unsafe { CFRetained::from_raw(raw) })
}

/// An AXPosition or AXSize value.
fn geometry<T: Default>(element: &AXUIElement, name: &str, kind: AXValueType) -> Option<T> {
    let value = attribute(element, name)?;
    let value: &AXValue = unsafe { &*(Retained::as_ptr(&value) as *const AXValue) };
    let mut out = T::default();
    let ok = unsafe { value.value(kind, NonNull::from(&mut out).cast()) };
    ok.then_some(out)
}

/// The item's role, subrole and control type. Only the role and subrole are read here.
fn kind_of(element: &AXUIElement) -> Option<(String, String, i32)> {
    let role = text(element, "AXRole")?;
    let subrole = text(element, "AXSubrole").unwrap_or_default();
    let control = mac_rules::control_type(&role, &subrole);
    Some((role, subrole, control))
}

/// What is under the pointer, asking only for what the rules in `clicks.rs` allow. A password box is not asked about at all.
fn describe(system: &AXUIElement, x: i32, y: i32, scale: f64) -> Option<RawTarget> {
    let mut found: *const AXUIElement = std::ptr::null();
    let error = unsafe { system.copy_element_at_position((x as f64 / scale) as f32, (y as f64 / scale) as f32, NonNull::from(&mut found)) };
    if error != AXError::Success {
        return None;
    }
    let element = NonNull::new(found as *mut AXUIElement).map(|e| unsafe { CFRetained::from_raw(e) })?;
    let (role, subrole, control) = kind_of(&element)?;
    if mac_rules::is_password(&role, &subrole) {
        return Some(RawTarget { password: true, ..Default::default() });
    }
    // A click on a button's words is answered with the words (or a picture inside the button). If a button, a menu item or the
    // like is just above, the click was meant for that, so it is the one described. The rule is `clicks::climb_to`. Only the
    // parents' roles are read here, never their names.
    let mut chain = vec![control];
    let mut items = vec![element.clone()];
    if matches!(control, 50020 | 50006) {
        let mut current = element;
        for _ in 0..clicks::MOST_CLIMB {
            let Some(up) = parent(&current) else { break };
            let Some((up_role, up_subrole, up_control)) = kind_of(&up) else { break };
            if mac_rules::is_password(&up_role, &up_subrole) {
                return Some(RawTarget { password: true, ..Default::default() });
            }
            chain.push(up_control);
            items.push(up.clone());
            current = up;
        }
    }
    let pick = clicks::climb_to(&chain).min(items.len() - 1);
    let control_type = chain[pick];
    let element = items.swap_remove(pick);
    let mut raw = RawTarget { control_type, ..Default::default() };
    if clicks::details_allowed(control_type) {
        // The name a person sees: the title, else the description (a button with only a picture is named by its description).
        // Never the value, which may be what someone typed.
        raw.name = ["AXTitle", "AXDescription"].iter().filter_map(|a| text(&element, a)).find(|t| !t.trim().is_empty());
        raw.help_text = text(&element, "AXHelp");
        if let Some(key) = text(&element, "AXMenuItemCmdChar") {
            raw.accelerator_key = mac_rules::shortcut_words(&key, number(&element, "AXMenuItemCmdModifiers").unwrap_or(0));
        }
    }
    let position: Option<CGPoint> = geometry(&element, "AXPosition", AXValueType::CGPoint);
    let size: Option<CGSize> = geometry(&element, "AXSize", AXValueType::CGSize);
    if let (Some(p), Some(s)) = (position, size) {
        let left = (p.x * scale).round() as i32;
        let top = (p.y * scale).round() as i32;
        raw.bounds = Some((left, top, ((p.x + s.width) * scale).round() as i32, ((p.y + s.height) * scale).round() as i32));
    }
    Some(raw)
}

fn run_ax(jobs: Receiver<AxJob>) {
    let system = unsafe { AXUIElement::new_system_wide() };
    // A program that has stopped responding must not hold this up for long.
    let _ = unsafe { system.set_messaging_timeout(AX_TIMEOUT_SECONDS) };
    let scale = main_scale();
    for job in jobs {
        let found = catch_unwind(AssertUnwindSafe(|| describe(&system, job.x, job.y, scale))).ok().flatten();
        let _ = job.reply.send(found);
    }
}

// ---- Saving pictures and telling the app -----------------------------------------------------------------

struct Pending {
    down: Down,
    double: bool,
}

fn run_emitter(rx: Receiver<Msg>, watch: Value, folder: PathBuf, tag: u128, double_time: Duration, shared: Arc<Shared>) {
    let mut pending: Option<(Pending, Instant)> = None;
    let mut told_about_skips = 0u32;
    loop {
        let wait = match &pending {
            Some((_, deadline)) => deadline.saturating_duration_since(Instant::now()),
            None => Duration::from_millis(200),
        };
        let message = rx.recv_timeout(wait.min(Duration::from_millis(200)));
        let skipped = shared.skipped.load(Ordering::Relaxed);
        if skipped > told_about_skips {
            told_about_skips = skipped;
            send_line(
                &json!({
                    "event": "skipped",
                    "watch": watch,
                    "count": skipped,
                    "message": "A click was not captured: clicks came faster than pictures could be saved, or the Mac would not take the picture.",
                })
                .to_string(),
            );
        }
        match message {
            Ok(Msg::Click(down)) => {
                if let Some((earlier, _)) = pending.take() {
                    finish(earlier, &watch, &folder, tag, &shared, &mut told_about_skips);
                }
                // The next click may turn this into a double-click, so it is held for as long as that can happen.
                let deadline = down.at + double_time + Duration::from_millis(40);
                pending = Some((Pending { down: *down, double: false }, deadline));
            }
            Ok(Msg::Double(n)) => {
                if let Some((mut earlier, _)) = pending.take() {
                    if earlier.down.n == n {
                        earlier.double = true;
                    }
                    finish(earlier, &watch, &folder, tag, &shared, &mut told_about_skips);
                }
            }
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => {
                if let Some((earlier, _)) = pending.take() {
                    finish(earlier, &watch, &folder, tag, &shared, &mut told_about_skips);
                }
                return;
            }
            Err(RecvTimeoutError::Timeout) => {
                if matches!(&pending, Some((_, deadline)) if Instant::now() >= *deadline) {
                    if let Some((earlier, _)) = pending.take() {
                        finish(earlier, &watch, &folder, tag, &shared, &mut told_about_skips);
                    }
                }
            }
        }
    }
}

fn finish(pending: Pending, watch: &Value, folder: &std::path::Path, tag: u128, shared: &Shared, told_about_skips: &mut u32) {
    let Pending { down, double } = pending;
    shared.waiting.fetch_sub(1, Ordering::Relaxed);
    let mut notes: Vec<String> = Vec::new();
    let skip = |message: String, told: &mut u32| {
        let count = shared.skipped.fetch_add(1, Ordering::Relaxed) + 1;
        *told = count;
        send_line(&json!({ "event": "skipped", "watch": watch, "count": count, "message": message }).to_string());
    };
    let picture = down.picture.recv_timeout(PICTURE_WAIT + Duration::from_millis(500));
    let (screen, image, after_ms) = match picture {
        Ok(Picture { screen, image: Ok(image), after_ms }) => (screen, image.0, after_ms),
        Ok(Picture { image: Err(why), .. }) => {
            skip(format!("A click was not captured: the Mac would not take the picture ({why})."), told_about_skips);
            return;
        }
        Err(_) => {
            skip("A click was not captured: the Mac did not take the picture in time.".to_string(), told_about_skips);
            return;
        }
    };
    let answer = down.ax.recv_timeout(AX_WAIT.saturating_sub(down.at.elapsed()).max(Duration::from_millis(50)));
    let target = match answer {
        Ok(Some(raw)) => clicks::target_json(&raw, screen),
        Ok(None) => {
            notes.push("The Mac did not say what was clicked.".to_string());
            None
        }
        Err(_) => {
            notes.push("The Mac did not answer in time about what was clicked.".to_string());
            None
        }
    };
    if after_ms > SLOW_PICTURE_MS {
        notes.push(format!(
            "The picture was taken {after_ms} ms after the click, so it may already show what the click did."
        ));
    }
    let (width, height) = (screen.width().max(0) as u32, screen.height().max(0) as u32);
    let Some(bgra) = picture_bgra(&image, width, height) else {
        skip("A click was not captured: the Mac would not make room for the picture.".to_string(), told_about_skips);
        return;
    };
    let path = folder.join(format!("click-{tag}-{:03}.png", down.n));
    match crate::png_out::write_png(&path, &crate::pixels::bgra_to_rgb(&bgra), width, height) {
        Ok(()) => {
            let record = ClickRecord {
                n: down.n,
                button: down.button,
                double,
                x: down.x,
                y: down.y,
                screen,
                target,
                held_ms: 0,
                path: path.to_string_lossy().into_owned(),
                width,
                height,
                note: if notes.is_empty() { None } else { Some(notes.join(" ")) },
            };
            shared.reported.fetch_add(1, Ordering::Relaxed);
            send_line(&clicks::click_event(watch, &record).to_string());
        }
        Err(error) => skip(error.message, told_about_skips),
    }
}

// ---- Permission and the double-click time ----------------------------------------------------------------

/// Whether the Mac lets this program use its accessibility information. The first time it is not, the Mac is asked to show its own
/// request, which puts OpenStage Capture in the Accessibility list in System Settings, ready to be turned on.
fn accessibility_allowed() -> bool {
    if unsafe { AXIsProcessTrusted() } {
        return true;
    }
    let key: &NSString = unsafe { &*(kAXTrustedCheckOptionPrompt as *const CFString as *const NSString) };
    let yes = NSNumber::new_bool(true);
    let options = NSDictionary::<NSString, NSNumber>::from_slices(&[key], &[&*yes]);
    let options: &CFDictionary = unsafe { &*(Retained::as_ptr(&options) as *const CFDictionary) };
    unsafe { AXIsProcessTrustedWithOptions(Some(options)) }
}

/// The author's double-click time, as set in System Settings.
fn double_click_time() -> Duration {
    let Some(class) = AnyClass::get(c"NSEvent") else { return USUAL_DOUBLE_CLICK };
    let seconds: f64 = unsafe { msg_send![class, doubleClickInterval] };
    if seconds.is_finite() && seconds > 0.0 && seconds < 10.0 {
        Duration::from_secs_f64(seconds)
    } else {
        USUAL_DOUBLE_CLICK
    }
}

// ---- Starting and ending a session ---------------------------------------------------------------------------

pub fn start_watching(id: Value, settings: Settings, exclude_pids: Vec<u32>) -> Result<(Watching, Value), CaptureError> {
    check_screen_permission()?;
    if !accessibility_allowed() {
        return Err(CaptureError::new(code::NOT_ALLOWED, ACCESS_PERMISSION));
    }
    let skip = programs_to_skip(&exclude_pids);
    // Made now, so a display the Mac will not capture is said at once and the first click's picture is asked for without delay.
    let first = make_settings(&skip)?;

    let shared = Arc::new(Shared {
        stop: AtomicBool::new(false),
        done: AtomicBool::new(false),
        taken: AtomicU32::new(0),
        skipped: AtomicU32::new(0),
        reported: AtomicU32::new(0),
        waiting: AtomicU32::new(0),
        last_activity_ms: AtomicU64::new(0),
        started: Instant::now(),
    });
    let double_time = double_click_time();
    let (to_emitter, emitter_rx) = mpsc::channel::<Msg>();
    let (to_shooter, shooter_rx) = mpsc::channel::<Shot>();
    let (to_ax, ax_rx) = mpsc::channel::<AxJob>();
    let (ready_tx, ready_rx) = mpsc::channel();
    let tag = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);

    // The Mac's answers about what was clicked. Never joined: a program that hangs may keep it busy.
    thread::spawn(move || run_ax(ax_rx));
    {
        let (skip, first) = (skip.clone(), Handed(first));
        thread::spawn(move || run_shooter(shooter_rx, skip, first));
    }
    let emitter = {
        let (watch, folder, shared) = (id.clone(), settings.out_dir.clone(), shared.clone());
        thread::spawn(move || run_emitter(emitter_rx, watch, folder, tag, double_time, shared))
    };
    let tap = Tap {
        shared: shared.clone(),
        skip,
        to_emitter: to_emitter.clone(),
        to_shooter,
        to_ax,
        last: None,
        next_n: 1,
        max_clicks: settings.max_clicks,
        scale: main_scale(),
        port: None,
    };
    let tap_thread = thread::spawn(move || run_tap(tap, ready_tx));
    let run_loop = match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(run_loop)) => run_loop,
        failed => {
            let _ = to_emitter.send(Msg::Stop);
            let detail = match failed {
                Ok(Err(why)) => why,
                _ => "it did not start in time".to_string(),
            };
            return Err(CaptureError::new(code::CAPTURE_FAILED, "The Mac would not let the helper watch the mouse, so click-by-click capture cannot start.")
                .with_detail(detail));
        }
    };

    let supervisor_shared = shared.clone();
    let idle = settings.idle;
    let max_clicks = settings.max_clicks;
    let watch = id;
    thread::spawn(move || {
        let shared = supervisor_shared;
        let reason = loop {
            thread::sleep(Duration::from_millis(50));
            if shared.stop.load(Ordering::SeqCst) {
                break Ended::Stopped;
            }
            let quiet_for = shared.started.elapsed().saturating_sub(Duration::from_millis(shared.last_activity_ms.load(Ordering::Relaxed)));
            if quiet_for >= idle {
                break Ended::Idle;
            }
            if shared.taken.load(Ordering::Relaxed) >= max_clicks {
                break Ended::Limit;
            }
            if tap_thread.is_finished() {
                break Ended::HookLost;
            }
        };
        // No more pictures from here on, then take the tap down and let the last click be saved.
        shared.stop.store(true, Ordering::SeqCst);
        // Asked more than once: a stop that comes before the run loop has started running is not remembered by the Mac.
        let deadline = Instant::now() + Duration::from_secs(2);
        while !tap_thread.is_finished() && Instant::now() < deadline {
            run_loop.stop();
            thread::sleep(Duration::from_millis(20));
        }
        if tap_thread.is_finished() {
            let _ = tap_thread.join();
        }
        let _ = to_emitter.send(Msg::Stop);
        let _ = emitter.join();
        send_line(
            &json!({
                "event": "ended",
                "watch": watch,
                "ended": reason.word(),
                "clicks": shared.reported.load(Ordering::Relaxed),
                "skipped": shared.skipped.load(Ordering::Relaxed),
                // A Mac tap only listens, so a click is never held back.
                "slowest_hold_ms": 0,
            })
            .to_string(),
        );
        shared.done.store(true, Ordering::SeqCst);
    });

    let info = json!({
        "watching": true,
        "idle_seconds": settings.idle.as_secs(),
        "max_clicks": settings.max_clicks,
        "double_click_ms": double_time.as_millis() as u64,
    });
    Ok((Watching { shared }, info))
}
