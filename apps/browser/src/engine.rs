//! The engine seam's Rust half (M&P Browser plan, step 1): the only Rust that knows the
//! engine is Chromium. With `cef/engine.c` it is the whole seam: the rest of the app
//! sees pictures (handed straight to `page`), page events ([`Event`]) and the calls
//! below. A future engine (Servo, Ladybird) rewrites these two files and nothing else,
//! plus `addons` (Chromium's ad-blocking add-ons, step 2).
mod addons;

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use iced::futures::Stream;

use crate::page;

unsafe extern "C" {
    fn engine_helper(argc: c_int, argv: *mut *mut c_char) -> c_int;
    fn engine_start(argc: c_int, argv: *mut *mut c_char, folder: *const c_char, fps: c_int, dark: c_int, argb: u32, addons: *const c_char) -> c_int;
    fn engine_open(url: *const c_char) -> c_int;
    safe fn engine_show(id: c_int);
    safe fn engine_close(id: c_int);
    safe fn engine_work();
    safe fn engine_stop();
    safe fn engine_dark(on: c_int);
    safe fn engine_measure();
    safe fn engine_scroll_to(y: f64);
    safe fn engine_resized();
    fn engine_go(url: *const c_char);
    safe fn engine_back();
    safe fn engine_forward();
    safe fn engine_reload();
    safe fn engine_focus(on: c_int);
    safe fn engine_mouse_move(x: c_int, y: c_int, mods: u32, leave: c_int);
    safe fn engine_mouse_click(x: c_int, y: c_int, mods: u32, button: c_int, up: c_int, clicks: c_int);
    safe fn engine_wheel(x: c_int, y: c_int, mods: u32, dx: c_int, dy: c_int);
    safe fn engine_key(kind: c_int, windows_code: c_int, native_code: c_int, character: u16, mods: u32);
    safe fn engine_mute(id: c_int, on: c_int);
    safe fn engine_zoom(id: c_int, bigger: c_int);
    safe fn engine_can_zoom(id: c_int, bigger: c_int) -> c_int;
    fn engine_run(id: c_int, js: *const c_char);
}

/// The engine's modifier bits (CEF's `cef_event_flags_t`).
pub const SHIFT: u32 = 1 << 1;
pub const CONTROL: u32 = 1 << 2;
pub const ALT: u32 = 1 << 3;
pub const LEFT_HELD: u32 = 1 << 4;
pub const MIDDLE_HELD: u32 = 1 << 5;
pub const RIGHT_HELD: u32 = 1 << 6;

/// A tab's page, as the engine numbers it.
pub type Id = i32;

/// What the pages told us since the last [`work`]. The pointer's shape and the scroll
/// come from the shown page only.
#[derive(Debug, Clone)]
pub enum Event {
    /// The engine can make pages now ([`open`]).
    Ready,
    Title(Id, String),
    Address(Id, String),
    /// A page asked for a new window: page `id`, opened from `from`, to show at once or not.
    Opened {
        id: Id,
        from: Id,
        shown: bool,
    },
    /// A link opened its own special way from page `from` (Ctrl+click, a middle click):
    /// a new tab at `url`, shown at once or not.
    OpenUrl {
        from: Id,
        url: String,
        shown: bool,
    },
    /// The page ended: closed by us, or it closed itself.
    Closed(Id),
    /// The page's logo, RGBA.
    Logo {
        id: Id,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    /// One of the page's frames started (`on`) or stopped playing sound.
    Sound {
        id: Id,
        frame: String,
        on: bool,
    },
    Cursor(Cursor),
    /// How far the page has loaded, 0 to 1.
    Loading {
        id: Id,
        share: f32,
    },
    /// The page's main scroll: how far down (`y`) and how long it is in all (`full`).
    Scrolled {
        y: f32,
        full: f32,
    },
    /// The ad blockers were switched on site `host` ([`flip_blocking`]): its page loads
    /// again to show it.
    Flipped(String),
}

/// The pointer shapes a page asks for, cut to what the window can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Text,
    Cross,
    Wait,
    Grab,
    Grabbing,
    NotAllowed,
    ResizeAcross,
    ResizeUpDown,
    Move,
    Hidden,
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    /// Scripts' answers ([`run`]): the page and its words, for `addons` alone.
    static RAN: RefCell<Vec<(Id, String)>> = const { RefCell::new(Vec::new()) };
    /// The page's size in the window and the screen's scale, read by the engine.
    static VIEW: Cell<(i32, i32, f32)> = const { Cell::new((1, 1, 1.0)) };
}

/// The engine's own argv: Chromium writes over it for its process titles, so it is
/// made once and kept for good.
fn argv() -> (c_int, *mut *mut c_char) {
    static ARGS: OnceLock<usize> = OnceLock::new();
    let count = std::env::args_os().count();
    let ptr = *ARGS.get_or_init(|| {
        let mut v: Vec<*mut c_char> = std::env::args_os().map(|a| CString::new(a.into_encoded_bytes()).unwrap_or_default().into_raw()).collect();
        v.push(std::ptr::null_mut());
        Box::leak(v.into_boxed_slice()).as_mut_ptr() as usize
    });
    (count as c_int, ptr as *mut *mut c_char)
}

/// First thing in `main`: a helper process (the page's, the card's) runs here and
/// returns its exit code; `None` = this is the browser.
pub fn helper() -> Option<i32> {
    let (argc, argv) = argv();
    // SAFETY: argv is our own NULL-ended copy, kept for the program's life.
    let code = unsafe { engine_helper(argc, argv) };
    (code >= 0).then_some(code)
}

/// Starts the engine: `folder` keeps the profile (log-ins stay), `fps` the screen's real
/// rate, `ground` the colour behind a page; pages come after [`Event::Ready`]. The ad
/// blockers come first (the very first start waits for their download), and look for
/// new versions after, off this thread.
pub fn start(folder: &str, fps: u32, dark: bool, ground: iced::Color) -> bool {
    let (argc, argv) = argv();
    let data = std::path::PathBuf::from(folder);
    let (Ok(folder), Ok(addons)) = (CString::new(folder), CString::new(addons::ready(&data))) else { return false };
    let [r, g, b, a] = ground.into_rgba8();
    let argb = u32::from_be_bytes([a, r, g, b]);
    // SAFETY: plain strings the C side copies; argv as in `helper`.
    let started = unsafe { engine_start(argc, argv, folder.as_ptr(), fps as c_int, dark as c_int, argb, addons.as_ptr()) != 0 };
    if started {
        // Nothing to hand back: what it fetches goes in at the next start.
        std::thread::spawn(move || addons::update(&data));
    }
    started
}

/// One turn of the engine's own loop (its pump asked for it); then what the page said.
pub fn work() -> Vec<Event> {
    engine_work();
    let mut events = EVENTS.with_borrow_mut(std::mem::take);
    addons::heard(&mut events, RAN.with_borrow_mut(std::mem::take));
    events
}

/// Whether the ad blockers work on site `host` (a web page's host, [`crate::tabs::host`]);
/// `None` before uBlock has answered, or when it did not.
pub fn blocking(host: &str) -> Option<bool> {
    addons::blocking(host)
}

/// The ad blockers off on site `host`, or on again ([`Event::Flipped`] follows).
pub fn flip_blocking(host: &str) {
    addons::flip(host);
}

/// Runs `js` in page `id`, which answers through `console.log("mp-ran ...")`.
fn run(id: Id, js: &str) {
    let Ok(js) = CString::new(js) else { return };
    // SAFETY: a plain string the C side copies.
    unsafe { engine_run(id, js.as_ptr()) };
}

pub fn stop() {
    engine_stop();
}

/// A new page at `url`, hidden till [`show`]n; `None` before [`Event::Ready`] or with
/// no room left.
pub fn open(url: &str) -> Option<Id> {
    let url = CString::new(url).ok()?;
    // SAFETY: a plain string the C side copies.
    let id = unsafe { engine_open(url.as_ptr()) };
    (id >= 0).then_some(id)
}

/// Page `id` goes in the card; the one there before is hidden. The calls below go to it.
pub fn show(id: Id) {
    engine_show(id);
}

/// Ends page `id` ([`Event::Closed`] follows).
pub fn close(id: Id) {
    engine_close(id);
}

/// The page's size in the window (logical dots) and the screen's scale.
pub fn view(width: f32, height: f32, scale: f32) {
    VIEW.set(((width.round() as i32).max(1), (height.round() as i32).max(1), scale));
    engine_resized();
}

/// Page `id`'s sound off (`on`) or back on.
pub fn mute(id: Id, on: bool) {
    engine_mute(id, on as c_int);
}

/// Page `id` a zoom step bigger or smaller (Chromium keeps it for the site).
pub fn zoom(id: Id, bigger: bool) {
    engine_zoom(id, bigger as c_int);
}

/// Page `id` can zoom that way (Chromium's ends, 25% and 500%).
pub fn can_zoom(id: Id, bigger: bool) -> bool {
    engine_can_zoom(id, bigger as c_int) != 0
}

pub fn dark(on: bool) {
    engine_dark(on as c_int);
}

/// Asks the page where its main scroll is and how long it is (answered as
/// [`Event::Scrolled`]): the bar is about to show.
pub fn measure() {
    engine_measure();
}

/// Scrolls the page's main scroll to `y` from its top (our bar dragged).
pub fn scroll_to(y: f32) {
    engine_scroll_to(y as f64);
}

pub fn go(url: &str) {
    if let Ok(url) = CString::new(url) {
        // SAFETY: a plain string the C side copies.
        unsafe { engine_go(url.as_ptr()) }
    }
}

pub fn back() {
    engine_back();
}

pub fn forward() {
    engine_forward();
}

pub fn reload() {
    engine_reload();
}

pub fn focus(on: bool) {
    engine_focus(on as c_int);
}

pub fn mouse_move(x: f32, y: f32, mods: u32, leave: bool) {
    engine_mouse_move(x as c_int, y as c_int, mods, leave as c_int);
}

/// `button`: 0 left, 1 middle, 2 right.
pub fn mouse_click(x: f32, y: f32, mods: u32, button: i32, up: bool, clicks: i32) {
    engine_mouse_click(x as c_int, y as c_int, mods, button, up as c_int, clicks);
}

/// The wheel's move at `x`, `y`, in whole dots (up and left positive).
pub fn wheel(x: f32, y: f32, mods: u32, dx: i32, dy: i32) {
    engine_wheel(x as c_int, y as c_int, mods, dx, dy);
}

/// A key went down (`up` false) or up, by its two numbers (`keys::codes`).
pub fn key(windows_code: i32, native_code: i32, up: bool, mods: u32) {
    engine_key(up as c_int, windows_code, native_code, 0, mods);
}

/// What a key typed, one UTF-16 unit at a time.
pub fn typed(text: &str, mods: u32) {
    for unit in text.encode_utf16() {
        engine_key(2, 0, 0, unit, mods);
    }
}

// ---- the pump: the engine says when it wants its next turn, from any thread ----------

fn pump_channel() -> &'static (Mutex<Sender<i64>>, Mutex<Option<Receiver<i64>>>) {
    static PUMP: OnceLock<(Mutex<Sender<i64>>, Mutex<Option<Receiver<i64>>>)> = OnceLock::new();
    PUMP.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        (Mutex::new(tx), Mutex::new(Some(rx)))
    })
}

/// One item each time the engine wants a turn ([`work`]): at the delay it asked for,
/// a newer ask replacing a waiting one, and at least once a second as a safety.
pub fn pump() -> impl Stream<Item = ()> {
    iced::stream::channel(1, async |out| {
        if let Some(rx) = pump_channel().1.lock().ok().and_then(|mut r| r.take()) {
            std::thread::spawn(move || wait(rx, out));
        }
        std::future::pending::<()>().await
    })
}

fn wait(rx: Receiver<i64>, mut out: iced::futures::channel::mpsc::Sender<()>) {
    let mut due = Some(Instant::now());
    loop {
        let left = due.map_or(Duration::from_secs(1), |d| d.saturating_duration_since(Instant::now()));
        match rx.recv_timeout(left) {
            Ok(ms) => due = Some(Instant::now() + Duration::from_millis(ms.max(0) as u64)),
            Err(RecvTimeoutError::Timeout) => {
                due = None;
                // Full = a turn is already waiting to run, which covers this one.
                if out.try_send(()).is_err() && out.is_closed() {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

// ---- called by cef/engine.c -----------------------------------------------------------

#[unsafe(no_mangle)]
extern "C" fn mp_pump(delay_ms: i64) {
    if let Ok(tx) = pump_channel().0.lock() {
        let _ = tx.send(delay_ms);
    }
}

#[unsafe(no_mangle)]
extern "C" fn mp_paint(popup: c_int, pixels: *const c_void, width: c_int, height: c_int, rects: *const page::Rect, count: usize) {
    page::paint(popup != 0, pixels, width, height, rects, count);
}

#[unsafe(no_mangle)]
extern "C" fn mp_popup(show: c_int, x: c_int, y: c_int, width: c_int, height: c_int) {
    page::popup(show != 0, x, y, width, height);
}

fn said(e: Event) {
    EVENTS.with_borrow_mut(|events| events.push(e));
}

/// A NUL-ended string from the C side, which lives through the call.
fn words(utf8: *const c_char) -> Option<String> {
    // SAFETY: as above; checked for NULL first.
    (!utf8.is_null()).then(|| unsafe { CStr::from_ptr(utf8) }.to_string_lossy().into_owned())
}

#[unsafe(no_mangle)]
extern "C" fn mp_ready() {
    said(Event::Ready);
}

#[unsafe(no_mangle)]
extern "C" fn mp_text(id: c_int, kind: c_int, utf8: *const c_char) {
    if let Some(s) = words(utf8) {
        said(if kind == 0 { Event::Title(id, s) } else { Event::Address(id, s) });
    }
}

#[unsafe(no_mangle)]
extern "C" fn mp_opened(id: c_int, from: c_int, shown: c_int) {
    said(Event::Opened { id, from, shown: shown != 0 });
}

#[unsafe(no_mangle)]
extern "C" fn mp_open(from: c_int, url: *const c_char, shown: c_int) {
    if let Some(url) = words(url) {
        said(Event::OpenUrl { from, url, shown: shown != 0 });
    }
}

#[unsafe(no_mangle)]
extern "C" fn mp_closed(id: c_int) {
    said(Event::Closed(id));
}

#[unsafe(no_mangle)]
extern "C" fn mp_logo(id: c_int, rgba: *const c_void, width: c_int, height: c_int) {
    if rgba.is_null() || width <= 0 || height <= 0 {
        return;
    }
    // SAFETY: the C side checked it holds width x height RGBA dots, alive through the call.
    let bytes = unsafe { std::slice::from_raw_parts(rgba.cast::<u8>(), width as usize * height as usize * 4) }.to_vec();
    said(Event::Logo { id, width: width as u32, height: height as u32, rgba: bytes });
}

#[unsafe(no_mangle)]
extern "C" fn mp_sound(id: c_int, frame: *const c_char, on: c_int) {
    if let Some(frame) = words(frame) {
        said(Event::Sound { id, frame, on: on != 0 });
    }
}

#[unsafe(no_mangle)]
extern "C" fn mp_ran(id: c_int, text: *const c_char) {
    if let Some(text) = words(text) {
        RAN.with_borrow_mut(|ran| ran.push((id, text)));
    }
}

#[unsafe(no_mangle)]
extern "C" fn mp_loading(id: c_int, share: f64) {
    said(Event::Loading { id, share: share as f32 });
}

#[unsafe(no_mangle)]
extern "C" fn mp_scroll(y: f64, full: f64) {
    said(Event::Scrolled { y: y as f32, full: full as f32 });
}

#[unsafe(no_mangle)]
extern "C" fn mp_cursor(shape: c_int) {
    use Cursor::*;
    let c = [Arrow, Hand, Text, Cross, Wait, Grab, Grabbing, NotAllowed, ResizeAcross, ResizeUpDown, Move, Hidden].get(shape as usize).copied().unwrap_or_default();
    said(Event::Cursor(c));
}

#[unsafe(no_mangle)]
extern "C" fn mp_view(width: *mut c_int, height: *mut c_int, scale: *mut f32) {
    let (w, h, s) = VIEW.get();
    // SAFETY: the C side passes three places of its own to fill.
    unsafe {
        *width = w;
        *height = h;
        *scale = s;
    }
}
