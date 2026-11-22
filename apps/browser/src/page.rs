//! The page holder's picture (his approved new part, M&P Browser plan step 1): a thin
//! wrapper over `cef/page.c`, a Wayland surface under our window that the page shows
//! through. It knows pictures and rectangles, not the engine.
use std::ffi::{c_int, c_void};

/// A changed rectangle of the page, in its dots (the C side's `struct box`).
#[repr(C)]
pub struct Rect {
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
}

unsafe extern "C" {
    fn page_open(display: *mut c_void, parent: *mut c_void) -> c_int;
    safe fn page_place(x: c_int, y: c_int);
    fn page_paint(popup: c_int, pixels: *const c_void, width: c_int, height: c_int, rects: *const Rect, count: usize);
    safe fn page_popup(on: c_int, x: c_int, y: c_int, width: c_int, height: c_int);
}

/// Makes the surface under our window, from its Wayland display and surface.
pub fn open(display: *mut c_void, parent: *mut c_void) -> bool {
    // SAFETY: both are the live window's own Wayland objects (iced's raw handles).
    unsafe { page_open(display, parent) != 0 }
}

/// Where the card sits in the window, in dots.
pub fn place(x: f32, y: f32) {
    page_place(x.round() as c_int, y.round() as c_int);
}

/// The engine's whole picture (or a site's open list), with the rectangles that changed.
pub fn paint(popup: bool, pixels: *const c_void, width: c_int, height: c_int, rects: *const Rect, count: usize) {
    // SAFETY: the engine's buffer (width x height x 4) and rectangle list, valid through its paint call.
    unsafe { page_paint(popup as c_int, pixels, width, height, rects, count) }
}

pub fn popup(on: bool, x: c_int, y: c_int, width: c_int, height: c_int) {
    page_popup(on as c_int, x, y, width, height);
}
