// SPDX-License-Identifier: Apache-2.0
//! Everything that talks to the Mac. Only built on macOS (Apple silicon, macOS 14 or later).
//!
//! Pictures come from Apple's ScreenCaptureKit, the service the Mac's own screenshot tool uses: `SCScreenshotManager` takes one
//! picture of one window (drawn by the Mac itself, so windows in front of it do not matter) or of a display with this program and
//! OpenStage Capture left out of the content. That last part is what keeps the app out of its own pictures on a Mac: its windows
//! are never drawn into the picture, wherever they are. The window list comes from the window server (`CGWindowListCopyWindowInfo`).
//!
//! Positions are pixels on one desktop, as on Windows and as the shared core counts them on a Mac: a point (the Mac's unit)
//! times the main display's scale (2 on a Retina screen). So the app's rectangle arithmetic is the same on both systems.
//!
//! The Mac asks the author's permission for two things. Screen Recording (System Settings, Privacy and Security, Screen and System
//! Audio Recording) for every picture and for the windows' titles; Accessibility for click-by-click capture, to see what was clicked.
//! Without them the helper says so in plain words, never a silent blank picture.
//!
//! Written and type-checked on Windows for the Mac target; it has not been run on a real Mac yet.

use crate::pixels::Rect;
use crate::protocol::{code, CaptureError, ScreenInfo, WindowInfo};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, AllocAnyThread};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowIsOnscreen, kCGWindowLayer, kCGWindowName, kCGWindowNumber,
    kCGWindowOwnerName, kCGWindowOwnerPID, CGBitmapContextCreate, CGColorSpace, CGColorSpaceModel, CGContext, CGDirectDisplayID, CGDisplayBounds,
    CGDisplayCopyDisplayMode, CGDisplayMode, CGGetActiveDisplayList, CGGetDisplaysWithPoint, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, CGMainDisplayID, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess, CGWindowListCopyWindowInfo,
    CGWindowListOption,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSString};
use objc2_screen_capture_kit::{SCContentFilter, SCRunningApplication, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

// Click-by-click capture lives in its own file, but is a child of this one so it can use the picture functions here.
#[path = "mac_watch.rs"]
mod watch;
pub use watch::{start_watching, Watching};

// AppKit is where `NSRunningApplication` (bringing a program to the front) and `NSEvent` (the double-click time) live. They are
// reached by name, so the framework is linked here to be sure it is loaded.
#[link(name = "AppKit", kind = "framework")]
extern "C" {}

/// What to tell the author when the Mac has not allowed OpenStage Capture to record the screen.
pub(crate) const SCREEN_PERMISSION: &str = "The Mac has not allowed OpenStage Capture to record the screen, so nothing was captured. Open System Settings, choose Privacy and Security, then Screen and System Audio Recording, and turn on OpenStage Capture. Then quit OpenStage Capture and open it again.";

/// How long to wait for the Mac to say what can be captured.
const ASK_WAIT: Duration = Duration::from_secs(5);
/// How long the Mac may take to draw a picture before the helper gives up, the same as Windows gets to draw a window.
pub(crate) const DRAW_WAIT: Duration = Duration::from_secs(5);

/// Gets the window server connection ready before anything else asks it a question.
pub fn prepare() {
    let _ = CGMainDisplayID();
}

/// Something made by Apple's frameworks handed from the thread it was made on to the one waiting for it. Each object passed this
/// way is only used by one thread at a time.
pub(crate) struct Handed<T>(pub T);
unsafe impl<T> Send for Handed<T> {}

// ---- Permission ---------------------------------------------------------------------------------------------

/// The oldest macOS the helper works on: the one-picture service (`SCScreenshotManager`) came with macOS 14.
const OLDEST_MACOS: isize = 14;

/// Refuses in plain words when the Mac is too old for the helper's pictures, or has not allowed screen recording. The first
/// time it is not allowed, it also asks the Mac to show its own request, which puts OpenStage Capture in the list in System
/// Settings, ready to be turned on.
pub(crate) fn check_screen_permission() -> Result<(), CaptureError> {
    let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
    if version.majorVersion < OLDEST_MACOS {
        return Err(CaptureError::new(
            code::NOT_SUPPORTED,
            format!("OpenStage Capture needs macOS {OLDEST_MACOS} or later to capture the screen. This Mac has macOS {}.{}.", version.majorVersion, version.minorVersion),
        ));
    }
    if CGPreflightScreenCaptureAccess() {
        return Ok(());
    }
    let _ = CGRequestScreenCaptureAccess();
    Err(CaptureError::new(code::NOT_ALLOWED, SCREEN_PERMISSION))
}

// ---- Which programs are never captured --------------------------------------------------------------------

/// The programs whose windows the helper must never list or capture: itself, the program that started it (OpenStage Capture),
/// and anything else the app names.
pub(crate) fn programs_to_skip(extra: &[u32]) -> HashSet<u32> {
    let mut skip: HashSet<u32> = extra.iter().copied().collect();
    skip.insert(std::process::id());
    let parent = unsafe { libc::getppid() };
    if parent > 1 {
        skip.insert(parent as u32);
    }
    skip
}

// ---- Displays ---------------------------------------------------------------------------------------------

/// How many pixels there are to a point on a display (2 on a Retina screen, 1 otherwise): its backing scale.
fn scale_of(display: CGDirectDisplayID) -> f64 {
    let bounds = CGDisplayBounds(display);
    let pixels = CGDisplayCopyDisplayMode(display).map(|mode| CGDisplayMode::pixel_width(Some(&mode)) as f64).unwrap_or(0.0);
    if bounds.size.width > 0.0 && pixels > 0.0 {
        (pixels / bounds.size.width).max(1.0)
    } else {
        1.0
    }
}

/// The main display's scale. Every position the helper gives is a point times this.
pub(crate) fn main_scale() -> f64 {
    scale_of(CGMainDisplayID())
}

/// A rectangle in points as desktop pixels.
pub(crate) fn to_pixels(r: CGRect, scale: f64) -> Rect {
    Rect {
        left: (r.origin.x * scale).round() as i32,
        top: (r.origin.y * scale).round() as i32,
        right: ((r.origin.x + r.size.width) * scale).round() as i32,
        bottom: ((r.origin.y + r.size.height) * scale).round() as i32,
    }
}

/// A rectangle in desktop pixels as points.
pub(crate) fn to_points(r: Rect, scale: f64) -> CGRect {
    CGRect::new(
        CGPoint::new(r.left as f64 / scale, r.top as f64 / scale),
        CGSize::new(r.width() as f64 / scale, r.height() as f64 / scale),
    )
}

/// One display: the Mac's number for it, where it is in desktop pixels, its own scale in percent, and whether it is the main one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Display {
    pub id: CGDirectDisplayID,
    pub rect: Rect,
    pub scale_percent: u32,
    pub main: bool,
}

pub(crate) fn displays() -> Vec<Display> {
    let mut ids = [0 as CGDirectDisplayID; 32];
    let mut count = 0u32;
    let status = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if status.0 != 0 {
        return Vec::new();
    }
    let main = CGMainDisplayID();
    let scale = main_scale();
    ids[..(count as usize).min(ids.len())]
        .iter()
        .map(|&id| Display {
            id,
            rect: to_pixels(CGDisplayBounds(id), scale),
            scale_percent: (scale_of(id) * 100.0).round() as u32,
            main: id == main,
        })
        .collect()
}

/// The display a point (in desktop pixels) is on, or the nearest one if it is on none.
pub(crate) fn display_at(x: i32, y: i32) -> Option<Display> {
    let all = displays();
    let scale = main_scale();
    let mut id: CGDirectDisplayID = 0;
    let mut count = 0u32;
    let point = CGPoint::new(x as f64 / scale, y as f64 / scale);
    let found = unsafe { CGGetDisplaysWithPoint(point, 1, &mut id, &mut count) };
    if found.0 == 0 && count > 0 {
        if let Some(d) = all.iter().find(|d| d.id == id) {
            return Some(*d);
        }
    }
    all.iter().copied().find(|d| d.main).or_else(|| all.first().copied())
}

/// The screens, the main one first. Positions are on the whole desktop, so a display above or to the left of the main one has
/// negative numbers. `scale_percent` is the display's own scale: 200 on a Retina screen.
pub fn list_screens() -> Result<Vec<ScreenInfo>, CaptureError> {
    let found: Vec<ScreenInfo> = displays()
        .into_iter()
        .map(|d| ScreenInfo {
            number: 0,
            x: d.rect.left,
            y: d.rect.top,
            width: d.rect.width().max(0) as u32,
            height: d.rect.height().max(0) as u32,
            primary: d.main,
            scale_percent: d.scale_percent,
        })
        .collect();
    if found.is_empty() {
        return Err(CaptureError::new(code::CAPTURE_FAILED, "The Mac would not list the displays."));
    }
    Ok(crate::pixels::number_screens(found))
}

fn screen_rects() -> Vec<Rect> {
    displays().into_iter().map(|d| d.rect).collect()
}

/// The display scale of the display that holds most of a rectangle (its centre), in percent.
fn scale_percent_at(r: Rect) -> u32 {
    display_at(r.left + r.width() / 2, r.top + r.height() / 2).map(|d| d.scale_percent).unwrap_or(100)
}

// ---- The window server's list of windows ------------------------------------------------------------------

/// One window as the window server lists it.
#[derive(Debug, Clone)]
pub(crate) struct Shown {
    pub id: u32,
    pub pid: u32,
    pub layer: i32,
    pub alpha: f64,
    pub on_screen: bool,
    pub title: String,
    pub owner: String,
    /// Where it is, in desktop pixels.
    pub rect: Rect,
}

/// The windows on the screen, front one first, every level (the menu bar and the Dock too). Titles are only given to a program the
/// author has allowed to record the screen.
pub(crate) fn shown_windows() -> Vec<Shown> {
    let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    CGWindowListCopyWindowInfo(options, kCGNullWindowID).map(|list| read_window_list(&list)).unwrap_or_default()
}

/// One window by its number, on the screen or not. `None` when it no longer exists.
pub(crate) fn window_by_id(id: u32) -> Option<Shown> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, id)?;
    read_window_list(&list).into_iter().find(|w| w.id == id)
}

fn read_window_list(list: &CFRetained<CFArray>) -> Vec<Shown> {
    // A CFArray of CFDictionary is the same object as an NSArray of NSDictionary, and a CFString key the same as an NSString.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> =
        unsafe { &*(CFRetained::as_ptr(list).as_ptr() as *const NSArray<NSDictionary<NSString, AnyObject>>) };
    let key = |k: &'static CFString| -> &'static NSString { unsafe { &*(k as *const CFString as *const NSString) } };
    let scale = main_scale();
    let mut found = Vec::new();
    for info in list.iter() {
        let number = |k: &'static CFString| info.objectForKey(key(k)).and_then(|v| v.downcast::<NSNumber>().ok());
        let text = |k: &'static CFString| {
            info.objectForKey(key(k)).and_then(|v| v.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default()
        };
        let Some(id) = number(unsafe { kCGWindowNumber }).map(|n| n.unsignedIntValue()) else { continue };
        let bounds: Option<Retained<NSDictionary<NSString, AnyObject>>> = info
            .objectForKey(key(unsafe { kCGWindowBounds }))
            .and_then(|v| v.downcast::<NSDictionary>().ok())
            .map(|d| unsafe { Retained::cast_unchecked::<NSDictionary<NSString, AnyObject>>(d) });
        let side = |name: &str| -> f64 {
            bounds
                .as_ref()
                .and_then(|b| b.objectForKey(&NSString::from_str(name)))
                .and_then(|v| v.downcast::<NSNumber>().ok())
                .map(|n| n.doubleValue())
                .unwrap_or(0.0)
        };
        let frame = CGRect::new(CGPoint::new(side("X"), side("Y")), CGSize::new(side("Width"), side("Height")));
        found.push(Shown {
            id,
            pid: number(unsafe { kCGWindowOwnerPID }).map(|n| n.intValue().max(0) as u32).unwrap_or(0),
            layer: number(unsafe { kCGWindowLayer }).map(|n| n.intValue()).unwrap_or(0),
            alpha: number(unsafe { kCGWindowAlpha }).map(|n| n.doubleValue()).unwrap_or(1.0),
            on_screen: number(unsafe { kCGWindowIsOnscreen }).map(|n| n.boolValue()).unwrap_or(false),
            title: text(unsafe { kCGWindowName }),
            owner: text(unsafe { kCGWindowOwnerName }),
            rect: to_pixels(frame, scale),
        });
    }
    found
}

/// Whether a window is one a person would call an open window: at the normal level (not the menu bar, the Dock or a floating
/// panel), on the screen, not fully see-through, with some size, and with a title or at least a program name to call it by.
fn listed(w: &Shown) -> bool {
    w.layer == 0 && w.on_screen && w.alpha > 0.0 && w.rect.width() >= 8 && w.rect.height() >= 8 && !(w.title.trim().is_empty() && w.owner.trim().is_empty())
}

fn window_info(w: &Shown) -> WindowInfo {
    let title = if w.title.trim().is_empty() { w.owner.clone() } else { w.title.clone() };
    WindowInfo {
        id: w.id as i64,
        title,
        process: if w.owner.is_empty() { "an unknown program".to_string() } else { w.owner.clone() },
        pid: w.pid,
        x: w.rect.left,
        y: w.rect.top,
        width: w.rect.width().max(0) as u32,
        height: w.rect.height().max(0) as u32,
        // Only windows on the screen are listed: a minimized window is not, and the Mac has no "not responding" flag to read.
        minimized: false,
        not_responding: false,
        scale_percent: scale_percent_at(w.rect),
    }
}

/// The open windows, the one in front first, without OpenStage Capture's own, the helper's and any the app names.
pub fn list_windows(exclude_pids: &[u32]) -> Result<Vec<WindowInfo>, CaptureError> {
    check_screen_permission()?;
    let skip = programs_to_skip(exclude_pids);
    Ok(shown_windows().iter().filter(|w| listed(w) && !skip.contains(&w.pid)).map(window_info).collect())
}

/// The program whose window is under a point (desktop pixels), as far as a click there would go to it: the front window there
/// that is not fully see-through. A window of a program in `skip` counts wherever it is in front; another program's window above
/// the normal level (a floating panel or an overlay, which may let clicks through) is looked past, and the first normal window
/// ends the search. So a click on the Stop window is known as OpenStage Capture's own, even under another program's overlay.
pub(crate) fn own_window_at(x: i32, y: i32, skip: &HashSet<u32>) -> bool {
    for w in shown_windows() {
        let inside = x >= w.rect.left && x < w.rect.right && y >= w.rect.top && y < w.rect.bottom;
        if !inside || w.alpha <= 0.0 {
            continue;
        }
        if skip.contains(&w.pid) {
            return true;
        }
        if w.layer == 0 {
            return false;
        }
    }
    false
}

// ---- Asking ScreenCaptureKit -------------------------------------------------------------------------------

fn error_words(error: *mut NSError) -> Option<String> {
    let error = unsafe { error.as_ref() }?;
    Some(error.localizedDescription().to_string())
}

/// What can be captured right now, as ScreenCaptureKit says.
pub(crate) fn shareable_content() -> Result<Retained<SCShareableContent>, CaptureError> {
    let (tx, rx) = mpsc::channel::<Result<Handed<Retained<SCShareableContent>>, String>>();
    let handler = RcBlock::new(move |content: *mut SCShareableContent, error: *mut NSError| {
        let answer = match unsafe { Retained::retain(content) } {
            Some(content) => Ok(Handed(content)),
            None => Err(error_words(error).unwrap_or_else(|| "the Mac gave no answer".to_string())),
        };
        let _ = tx.send(answer);
    });
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&handler) };
    match rx.recv_timeout(ASK_WAIT) {
        Ok(Ok(content)) => Ok(content.0),
        Ok(Err(words)) => {
            check_screen_permission()?;
            Err(CaptureError::new(code::CAPTURE_FAILED, "The Mac would not say what can be captured.").with_detail(words))
        }
        Err(_) => Err(CaptureError::new(code::CAPTURE_FAILED, "The Mac did not say in time what can be captured. Try again.")),
    }
}

/// The running programs to leave out of a picture: every one in `skip` that ScreenCaptureKit knows.
pub(crate) fn apps_to_leave_out(content: &SCShareableContent, skip: &HashSet<u32>) -> Retained<NSArray<SCRunningApplication>> {
    let apps: Vec<Retained<SCRunningApplication>> = unsafe { content.applications() }
        .iter()
        .filter(|app| {
            let pid = unsafe { app.processID() };
            pid > 0 && skip.contains(&(pid as u32))
        })
        .collect();
    NSArray::from_retained_slice(&apps)
}

/// A filter for a whole display with the programs in `skip` left out of its content: their windows are not drawn into the
/// picture at all, wherever they are, and what is behind them shows instead. `None` if ScreenCaptureKit does not know the display.
pub(crate) fn display_filter(content: &SCShareableContent, display: CGDirectDisplayID, skip: &HashSet<u32>) -> Option<Retained<SCContentFilter>> {
    let displays = unsafe { content.displays() };
    let sc_display = displays.iter().find(|d| unsafe { d.displayID() } == display)?;
    let leave_out = apps_to_leave_out(content, skip);
    let no_windows: Retained<NSArray<SCWindow>> = NSArray::new();
    Some(unsafe {
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(SCContentFilter::alloc(), &sc_display, &leave_out, &no_windows)
    })
}

/// Settings for one picture: its size in pixels, part of the display (`source`, in the display's own points) if not all of it, and
/// no mouse pointer, as on Windows.
pub(crate) fn picture_settings(width: i32, height: i32, source: Option<CGRect>) -> Retained<SCStreamConfiguration> {
    let config = unsafe { SCStreamConfiguration::new() };
    unsafe {
        config.setWidth(width.max(1) as usize);
        config.setHeight(height.max(1) as usize);
        config.setShowsCursor(false);
        if let Some(source) = source {
            config.setSourceRect(source);
        }
    }
    config
}

/// The answer to one picture request: the picture, or why there is none.
pub(crate) type PictureAnswer = Result<Handed<CFRetained<CGImage>>, String>;

/// Asks ScreenCaptureKit for one picture. It answers on a thread of its own, through `reply`; this returns at once.
pub(crate) fn request_picture(filter: &SCContentFilter, config: &SCStreamConfiguration, reply: Sender<PictureAnswer>) {
    let handler = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        let answer = match NonNull::new(image) {
            Some(image) => Ok(Handed(unsafe { CFRetained::retain(image) })),
            None => Err(error_words(error).unwrap_or_else(|| "the Mac gave no picture".to_string())),
        };
        let _ = reply.send(answer);
    });
    unsafe { SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(filter, config, Some(&handler)) };
}

/// Takes one picture and waits for it, at most `wait`.
fn take_picture(filter: &SCContentFilter, config: &SCStreamConfiguration, wait: Duration) -> Result<CFRetained<CGImage>, CaptureError> {
    let (tx, rx) = mpsc::channel();
    request_picture(filter, config, tx);
    match rx.recv_timeout(wait) {
        Ok(Ok(image)) => Ok(image.0),
        Ok(Err(words)) => {
            check_screen_permission()?;
            Err(CaptureError::new(code::CAPTURE_FAILED, "The Mac would not take the picture.").with_detail(words))
        }
        Err(_) => Err(CaptureError::new(
            code::CAPTURE_FAILED,
            format!("The Mac did not take the picture within {} seconds. Try again.", wait.as_secs()),
        )),
    }
}

/// A picture's pixels as blue, green, red, spare bytes, top row first, drawn at `width` by `height` (scaled if the picture is
/// another size). Anything see-through in the picture (a window's rounded corners) comes out white. `None` if the Mac would not
/// make room for it.
pub(crate) fn picture_bgra(image: &CGImage, width: u32, height: u32) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    // Drawn in the picture's own colour space, so its colours are copied as they are and not converted.
    let space = CGImage::color_space(Some(image))
        .filter(|s| CGColorSpace::model(Some(s)) == CGColorSpaceModel::RGB)
        .or_else(CGColorSpace::new_device_rgb)?;
    // Premultiplied alpha first, 32-bit little-endian: the bytes in memory are blue, green, red, alpha.
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    {
        let context = unsafe {
            CGBitmapContextCreate(pixels.as_mut_ptr().cast(), width as usize, height as usize, 8, width as usize * 4, Some(&space), info)
        }?;
        let whole = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width as f64, height as f64));
        CGContext::set_rgb_fill_color(Some(&context), 1.0, 1.0, 1.0, 1.0);
        CGContext::fill_rect(Some(&context), whole);
        CGContext::draw_image(Some(&context), whole, Some(image));
        // The context is let go here, before the pixels are handed on.
    }
    Some(pixels)
}

/// A picture's own size in pixels.
fn picture_size(image: &CGImage) -> (u32, u32) {
    (CGImage::width(Some(image)) as u32, CGImage::height(Some(image)) as u32)
}

fn save_picture(out: &Path, bgra: &[u8], width: u32, height: u32) -> Result<(), CaptureError> {
    crate::png_out::write_png(out, &crate::pixels::bgra_to_rgb(bgra), width, height)
}

// ---- Capturing one window -------------------------------------------------------------------------------

/// Takes a picture of one window and saves it as a PNG. ScreenCaptureKit draws the window by itself (a "desktop independent
/// window" filter), so windows in front of it, and the app's own windows, do not matter, and its shadow is left out.
pub fn capture_window(id: i64, out: &Path, exclude_pids: &[u32], activate: bool) -> Result<Value, CaptureError> {
    let started = Instant::now();
    check_screen_permission()?;
    let number = u32::try_from(id).map_err(|_| gone())?;
    let shown = window_by_id(number).ok_or_else(gone)?;
    if programs_to_skip(exclude_pids).contains(&shown.pid) {
        return Err(CaptureError::new(
            code::OWN_WINDOW,
            "That is a window of OpenStage Capture itself, or of the program running this test. The helper never captures the program that started it.",
        ));
    }
    if !shown.on_screen {
        return Err(CaptureError::new(
            code::MINIMIZED,
            "That window is not on the screen: it may be minimized, hidden, or on another desktop (Space). Show it on the screen, then try again.",
        ));
    }
    if shown.rect.is_empty() {
        return Err(CaptureError::new(code::HIDDEN, "That window has no size on the screen, so there is nothing to capture."));
    }
    if i64::from(shown.rect.width()) * i64::from(shown.rect.height()) > crate::pixels::MOST_PIXELS {
        return Err(CaptureError::new(code::TOO_LARGE, "That window is far bigger than any screen. Nothing was captured."));
    }
    let info = window_info(&shown);

    // Asked for: bring the window's program to the front first, so the window is drawn as the active one.
    let activated: Option<bool> = if activate { Some(bring_to_front(shown.pid)) } else { None };
    let suffix = if activated == Some(false) {
        " The window could not be brought to the front first, so its title bar may look inactive."
    } else {
        ""
    };

    let content = shareable_content()?;
    let windows = unsafe { content.windows() };
    let sc_window = windows.iter().find(|w| unsafe { w.windowID() } == number).ok_or_else(gone)?;
    let filter = unsafe { SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &sc_window) };
    // The window's own size in real pixels, as the Mac says for this filter (macOS 14 and later).
    let shown_info = unsafe { SCShareableContent::infoForFilter(&filter) };
    let (points, scale) = unsafe { (shown_info.contentRect(), shown_info.pointPixelScale() as f64) };
    let width = (points.size.width * scale).round().max(1.0) as i32;
    let height = (points.size.height * scale).round().max(1.0) as i32;
    let config = picture_settings(width, height, None);
    unsafe { config.setIgnoreShadowsSingleWindow(true) };
    let image = take_picture(&filter, &config, DRAW_WAIT)?;
    let (width, height) = picture_size(&image);
    let bgra = picture_bgra(&image, width, height)
        .ok_or_else(|| CaptureError::new(code::CAPTURE_FAILED, "The Mac would not make room for the picture."))?;
    if crate::pixels::looks_blank(&bgra) {
        return Err(CaptureError::new(
            code::BLANK,
            "The Mac gave back a blank picture of that window. Some programs block screen capture on purpose.",
        ));
    }
    save_picture(out, &bgra, width, height)?;
    let mut result = json!({
        "path": out.to_string_lossy(),
        "width": width,
        "height": height,
        "method": "screen-capture-kit",
        "note": format!("The Mac drew the window itself, so anything in front of it does not matter.{suffix}"),
        "scale_percent": info.scale_percent,
        "elapsed_ms": started.elapsed().as_millis() as u64,
        "window": info,
    });
    if let (Some(done), Some(object)) = (activated, result.as_object_mut()) {
        object.insert("activated".to_string(), json!(done));
    }
    Ok(result)
}

fn gone() -> CaptureError {
    CaptureError::new(code::WINDOW_GONE, "That window has closed or is no longer there. Make a new list of windows and choose again.")
}

/// Asks the window's program to come to the front (`NSRunningApplication.activate`), then waits a moment for it to be the active
/// program and to draw itself that way. Returns whether it became active. Since macOS 14 a program can only hand the front to
/// another, so this may not work every time.
fn bring_to_front(pid: u32) -> bool {
    let Some(class) = AnyClass::get(c"NSRunningApplication") else { return false };
    let app: Option<Retained<AnyObject>> = unsafe { msg_send![class, runningApplicationWithProcessIdentifier: pid as libc::pid_t] };
    let Some(app) = app else { return false };
    let _: bool = unsafe { msg_send![&*app, activate] };
    let deadline = Instant::now() + Duration::from_millis(600);
    loop {
        let active: bool = unsafe { msg_send![&*app, isActive] };
        if active {
            break;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(150));
    true
}

// ---- Capturing a rectangle --------------------------------------------------------------------------------

/// Takes a picture of a rectangle of the screens and saves it as a PNG: what is on the screen there, with every window in front,
/// but never a window of OpenStage Capture or of the helper (or of a program in `exclude_pids`): those are left out of the content,
/// and what is behind them shows. A rectangle across two displays is put together from both. Before anything it checks that the
/// whole rectangle is on the displays.
pub fn capture_region(region: Rect, out: &Path, exclude_pids: &[u32]) -> Result<Value, CaptureError> {
    let started = Instant::now();
    if !crate::pixels::covered_by(region, &screen_rects()) {
        return Err(CaptureError::new(
            code::OFF_SCREEN,
            "Part of that rectangle is not on any screen. It may be off the edge, or in the gap between two screens. Choose a rectangle that is fully on your screens.",
        ));
    }
    check_screen_permission()?;
    let skip = programs_to_skip(exclude_pids);
    let content = shareable_content()?;
    let scale = main_scale();
    let (width, height) = (region.width(), region.height());
    let mut canvas = vec![0u8; width as usize * height as usize * 4];
    for display in displays() {
        let part = crate::pixels::intersect(display.rect, region);
        if part.is_empty() {
            continue;
        }
        let filter = display_filter(&content, display.id, &skip).ok_or_else(|| {
            CaptureError::new(code::CAPTURE_FAILED, "The Mac would not capture one of the displays. If a display was just connected or disconnected, try again.")
        })?;
        // The part of this display, in the display's own points, drawn at the size it has in desktop pixels.
        let local = Rect { left: part.left - display.rect.left, top: part.top - display.rect.top, right: part.right - display.rect.left, bottom: part.bottom - display.rect.top };
        let config = picture_settings(part.width(), part.height(), Some(to_points(local, scale)));
        let image = take_picture(&filter, &config, DRAW_WAIT)?;
        let piece = picture_bgra(&image, part.width() as u32, part.height() as u32)
            .ok_or_else(|| CaptureError::new(code::CAPTURE_FAILED, "The Mac would not make room for the picture."))?;
        paste(&mut canvas, width, &piece, part.width(), part.left - region.left, part.top - region.top);
    }
    save_picture(out, &canvas, width as u32, height as u32)?;
    Ok(json!({
        "path": out.to_string_lossy(),
        "width": width,
        "height": height,
        "method": "screen-capture-kit",
        "note": "A copy of what is on the screen in that rectangle, with every window in front of it, except OpenStage Capture's own windows, which the Mac leaves out. The mouse pointer is not included.",
        "scale_percent": scale_percent_at(region),
        "elapsed_ms": started.elapsed().as_millis() as u64,
        "region": { "x": region.left, "y": region.top, "width": width, "height": height },
    }))
}

/// Copies a picture of `piece_width` pixels across into a bigger one at (`left`, `top`). Both are 4 bytes a pixel.
fn paste(canvas: &mut [u8], canvas_width: i32, piece: &[u8], piece_width: i32, left: i32, top: i32) {
    let row = piece_width as usize * 4;
    if row == 0 {
        return;
    }
    for (y, line) in piece.chunks_exact(row).enumerate() {
        let start = ((top as usize + y) * canvas_width as usize + left as usize) * 4;
        if let Some(target) = canvas.get_mut(start..start + row) {
            target.copy_from_slice(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_pasted_in_its_place() {
        let mut canvas = vec![0u8; 4 * 3 * 4];
        let piece = vec![9u8; 2 * 2 * 4];
        paste(&mut canvas, 4, &piece, 2, 1, 1);
        let at = |x: usize, y: usize| canvas[(y * 4 + x) * 4];
        assert_eq!((at(0, 0), at(1, 1), at(2, 2), at(3, 2), at(1, 0)), (0, 9, 9, 0, 0));
    }

    #[test]
    fn points_and_pixels_go_both_ways() {
        let r = to_pixels(CGRect::new(CGPoint::new(-10.0, 5.0), CGSize::new(100.0, 50.0)), 2.0);
        assert_eq!(r, Rect { left: -20, top: 10, right: 180, bottom: 110 });
        let back = to_points(r, 2.0);
        assert_eq!((back.origin.x, back.origin.y, back.size.width, back.size.height), (-10.0, 5.0, 100.0, 50.0));
    }
}
