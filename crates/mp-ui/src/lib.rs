//! What every native app draws with: the rulebook (`style`), mp-theme's colours,
//! motion, the one pop-up box, one-colour icons, covers, the sliding accent pill, hold-and-drag order, the default button bar, the in-window menu, the
//! scrolling list, the edge that sizes a side column, where a widget was laid out, the desktop's Open window, the frame's boxes
//! and the top box that holds widgets, pages that slide, the tab row, the on / off switch, text turned sideways,
//! the strip's panel cards (`drawer`), the desktop's shortcuts (`keys`) and their key boxes,
//! the typing line (`field`) and the search field, blocking work off the window's thread (`off`), a markdown page drawn
//! as Obsidian's reading view (`page`: Notes' page and the left panel's Notes tab), and the font (SF Pro).

// The raw pieces the shared parts wrap (the root clippy.toml) are used here, and only
// here: every app takes the part instead (Default Components plan).
#![allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "mp-ui is where the raw pieces are wrapped")]

pub mod ask;
pub mod badge;
pub mod bar;
pub mod bin;
pub mod bus;
pub mod card;
pub mod colours;
pub mod cover;
pub mod desktop;
pub mod drag;
pub mod drawer;
pub mod drop;
pub mod elevation;
pub mod empty;
pub mod field;
pub mod grow;
pub mod icon;
pub mod keycap;
pub mod keys;
pub mod measured;
pub mod motion;
pub mod niri;
pub mod open;
pub mod page;
pub mod paint;
pub mod parts;
pub mod pill;
pub mod portal;
pub mod press;
pub mod progress;
pub mod rail;
pub mod scroll;
pub mod seam;
pub mod search;
pub mod see;
pub mod shape;
pub mod shapes;
pub mod signals;
pub mod slide;
pub mod slider;
pub mod solid;
pub mod sort;
pub mod style;
pub mod switch;
pub mod symbol;
pub mod tabs;
pub mod tile;
pub mod time;
pub mod toolbar;
pub mod turned;
pub mod watch;
pub mod web;
pub mod words;

use iced::Font;

/// SF Pro, the one font (Apple Look chat 25, his pick 2026-12-11: SF Pro the KDE Tahoe
/// project's way, Lexend removed): Apple's static faces, SF Pro Text for small words and
/// SF Pro Display from 20 px, a file a weight and slant, each drawn as it is (no
/// thickening). Apple's files, never in git (Apple's licence): `fonts/fetch.sh` downloads
/// them, dots' install.sh links them into the shared font folder (`only_our_font`), so
/// every app maps the same copy. The name is also in `patches/iced_graphics`
/// `to_attributes`, which swaps in SF Pro Display from 20 px and adds Apple's tracking
/// for the size: rename both together.
pub const FONT: Font = Font::with_name("SF Pro Text");
/// What every text draws with until its part takes Apple's text style: Regular, no letter
/// spacing of its own, so SF Pro's tracking for its size applies, as on a Mac.
pub const REGULAR: Font = style::LABEL_LARGE.font();
pub const BOLD: Font = Font { weight: style::MENU_WEIGHT, ..REGULAR };

/// Blocking work (a picture read, the Open window waited for) on a thread of its own,
/// its answer handed back as a message, `None` if the thread died: the window's thread
/// never waits (the music box's `off`, shared here when Settings became its second
/// user, Wallpaper Changer plan; the hand copies fold in with the Default Components
/// plan's step 4).
pub fn off<T: Send + 'static, M: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl Fn(Option<T>) -> M + Send + 'static) -> iced::Task<M> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    iced::Task::perform(async move { rx.await.ok() }, done)
}

/// Words of more than one size on a line (a page's code and tags among its words): use
/// this, never `Rich::with_spans`. cosmic-text 0.15 takes a line's height only from the
/// spans that carry a size of their own (`shape.rs`, `line_height_opt`), so a line with
/// one smaller span shrank to that span's height and the boxes of two such lines
/// overlapped (M&P Notes, 2026-11-22, his find). Every span here carries one: its own
/// or the text's `size`.
pub fn rich<'a, L: Clone, M>(spans: Vec<iced::widget::text::Span<'a, L>>, size: f32) -> iced::widget::text::Rich<'a, L, M> {
    let spans: Vec<_> = spans.into_iter().map(|s| if s.size.is_some() { s } else { s.size(size) }).collect();
    iced::widget::text::Rich::with_spans(spans).size(size)
}

/// For a program that keeps the system's whole font list (the browser: its pages need it,
/// so it skips `only_our_font`): SF Pro's faces added from the shared font folder, read
/// from the drive as the folder list would, not copied in. Call before the first text.
pub fn add_our_font() {
    let dir = colours::config_dir().join("mp-shell/fonts");
    let mut fs = iced::advanced::graphics::text::font_system().write().expect("font system");
    let db = fs.raw().db_mut();
    let mut found = false;
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("SF-Pro-") {
            found |= db.load_font_file(entry.path()).is_ok();
        }
    }
    if !found {
        eprintln!("mp-ui: SF Pro is not in ~/.config/mp-shell/fonts (run crates/mp-ui/fonts/fetch.sh, then dots' install.sh)");
    }
}

/// Points the drawing kit's font lookup at `~/.config/mp-shell/fonts.conf`, which
/// names only our own folder, so the start doesn't read every font in
/// `/usr/share/fonts` (388 MB from disk, measured 2026-10-30). Call first thing
/// in `main`, before any thread starts. The shell's service sets it itself.
pub fn only_our_font() {
    let conf = colours::config_dir().join("mp-shell/fonts.conf");
    // The apps' letters live only in that folder (dots' install.sh links them from
    // `fonts/out`): without them every word falls back to DejaVu Sans, so say so.
    if !colours::config_dir().join("mp-shell/fonts/SF-Pro-Text-Regular.otf").exists() {
        eprintln!("mp-ui: SF Pro is not in ~/.config/mp-shell/fonts (run crates/mp-ui/fonts/fetch.sh, then dots' install.sh)");
    }
    if std::env::var_os("FONTCONFIG_FILE").is_none() && conf.is_file() {
        // SAFETY: called at the very start of main, while this is the only thread.
        unsafe { std::env::set_var("FONTCONFIG_FILE", conf) };
    }
}
