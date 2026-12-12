//! Words measured as they are drawn (Default Components plan, step 4): one line's width,
//! a wrapped block's height, a name cut to its room. The strip's self-drawn parts (the
//! notices, the calendar, the recorder, the music box's times and lyrics) and the
//! in-window menus all measure here.

use iced::advanced::text::{self, Paragraph as _};
use iced::alignment::Vertical;
use iced::{Font, Pixels, Renderer, Size};

use crate::REGULAR;
use crate::style::{LINE, LINE_TIGHT, Role};

/// Words to draw or measure: `content` at `size` in `REGULAR`, `width` wide; one line
/// (`LINE_TIGHT`, centred on its spot) or wrapped (`LINE`, from its top).
pub fn text(content: &str, size: f32, width: f32, wrap: bool) -> text::Text<&str> {
    text::Text {
        content,
        bounds: Size::new(width, f32::INFINITY),
        size: Pixels(size),
        line_height: if wrap { LINE } else { LINE_TIGHT }.into(),
        font: REGULAR,
        align_x: text::Alignment::Left,
        align_y: if wrap { Vertical::Top } else { Vertical::Center },
        shaping: text::Shaping::Basic,
        wrapping: if wrap { text::Wrapping::WordOrGlyph } else { text::Wrapping::None },
    }
}

/// `text` in a type role (`style::Role`: Apple's text styles, `style::apple`): its font
/// (weight, letter spacing), size and whole line height. A self-drawn part's Apple words
/// (the strip's notices).
pub fn styled(content: &str, role: Role, width: f32, wrap: bool) -> text::Text<&str> {
    text::Text { font: role.font(), line_height: text::LineHeight::Absolute(Pixels(role.line)), ..text(content, role.size, width, wrap) }
}

/// `tall` in a type role.
pub fn tall_in(s: &str, role: Role, w: f32) -> f32 {
    if s.is_empty() { 0.0 } else { bounds(styled(s, role, w, true)).height.ceil() }
}

/// `s` in a type role, `w` wide, cut with an ellipsis to at most `lines` lines (a
/// notice's body: Apple's two).
pub fn cut_in(s: &str, role: Role, w: f32, lines: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if lines <= 1 { fit(&s, w, |s| width_in(s, role.size, role.font())) } else { fit(&s, lines as f32 * role.line, |s| tall_in(s, role, w)) }
}

/// What `t` takes as drawn (a part that builds its own `Text` to draw: the lyrics).
pub fn bounds(t: text::Text<&str>) -> Size {
    <Renderer as text::Renderer>::Paragraph::with_text(t).min_bounds()
}

/// One line's width at `size` in `font` (`Basic` shaping; a line's height and placing
/// change no width).
pub fn width_in(s: &str, size: f32, font: Font) -> f32 {
    <Renderer as text::Renderer>::Paragraph::with_text(text::Text { font, ..text(s, size, f32::INFINITY, false) }).min_width()
}

/// One line's width at `size` in `REGULAR`.
pub fn width(s: &str, size: f32) -> f32 {
    width_in(s, size, REGULAR)
}

/// One line's width in `REGULAR`, shaped as `shaping`: as it is drawn (a text
/// widget's `Auto`, a text box's `Advanced`: kerning made "Search" a few pixels wider
/// than `Basic` measured it, and cut its last letter). A drop menu's names, a tile's,
/// the music box's times.
pub fn shaped(s: &str, size: f32, shaping: text::Shaping) -> f32 {
    shaped_in(s, size, REGULAR, shaping)
}

/// `shaped` in `font` (a type role's: `style::Role::font`).
pub fn shaped_in(s: &str, size: f32, font: Font, shaping: text::Shaping) -> f32 {
    <Renderer as text::Renderer>::Paragraph::with_text(text::Text { font, shaping, ..text(s, size, f32::INFINITY, false) }).min_width()
}

/// The blank round one line of `s` as it is drawn at `size` in `font`, its line `line`
/// pixels tall (never `style::LINE` / `LINE_TIGHT` themselves: those are multipliers of
/// the size, and a 1.2 line read the capitals many times too tall: the watch face's words
/// came out tiny, 2026-12-08): `[left, top, right, bottom]` from its laid-out box's edges to the first dot of
/// ink (the letters' own side room, the line's room over and under them), as
/// `icon::side_blank` reads a picture's: a patch even round words (the top bar's clock).
/// Kept per line, so a part may ask it every draw.
pub fn blank(s: &str, size: f32, line: f32, font: Font) -> [f32; 4] {
    type Kept = Vec<(String, [f32; 2], Font, [f32; 4])>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let mut kept = KEPT.lock().expect("kept blanks");
    if let Some(k) = kept.iter().find(|k| k.0 == s && k.1 == [size, line] && k.2 == font) {
        return k.3;
    }
    let found = crate::turned::ink(s, size, line, font);
    if kept.len() >= 64 {
        kept.clear();
    }
    kept.push((s.to_string(), [size, line], font, found));
    found
}

/// Wrapped `w` wide, its height on whole pixels (none: 0).
pub fn tall(s: &str, size: f32, w: f32) -> f32 {
    if s.is_empty() { 0.0 } else { bounds(text(s, size, w, true)).height.ceil() }
}

/// `s` on one line, cut with an ellipsis to `w` (Caelestia's `ElideRight`).
pub fn cut(s: &str, size: f32, w: f32) -> String {
    fit(&s.split_whitespace().collect::<Vec<_>>().join(" "), w, |s| width(s, size))
}

/// `name` as it fits `room` by `width`'s measure: whole, or as many letters as fit
/// before the "…".
pub fn fit(name: &str, room: f32, mut width: impl FnMut(&str) -> f32) -> String {
    if width(name) <= room {
        return name.into();
    }
    let shown = |keep: usize| format!("{}\u{2026}", name.chars().take(keep).collect::<String>().trim_end());
    let (mut lo, mut hi) = (0, name.chars().count());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width(&shown(mid)) <= room { lo = mid } else { hi = mid - 1 }
    }
    shown(lo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_or_cuts() {
        // One wide a letter.
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(fit("Speakers", 8.0, w), "Speakers");
        assert_eq!(fit("Speakers", 5.0, w), "Spea\u{2026}");
        // No blank is left before the dots.
        assert_eq!(fit("HDMI 2 out", 6.0, w), "HDMI\u{2026}");
        assert_eq!(fit("Speakers", 0.0, w), "\u{2026}");
    }

    /// SF Pro from `fonts/out` into the font system, as the shared font folder gives it
    /// to the apps (Apple Look chat 26): the faces these tests draw.
    fn sf_pro() {
        let mut fs = iced::advanced::graphics::text::font_system().write().expect("font system");
        for face in ["Text-Regular", "Text-Medium", "Text-Semibold", "Text-Bold", "Text-Heavy", "Text-RegularItalic", "Display-Regular"] {
            let file = std::fs::read(format!("{}/fonts/out/SF-Pro-{face}.otf", env!("CARGO_MANIFEST_DIR"))).expect("SF Pro: run crates/mp-ui/fonts/fetch.sh");
            fs.load_font(std::borrow::Cow::Owned(file));
        }
    }

    /// The text patches (`patches/iced_core`, `iced_graphics`, `cosmic-text`), measured
    /// through iced as every app's text is: "Hamburgefonstiv" unkerned is the drawn face's
    /// own advances (fontTools on Apple's files, Apple Look chat 26: SF Pro Text 8.1353 ems
    /// Regular, 8.3628 Medium, 8.5376 Semibold, 8.770 Bold, 9.1016 Heavy, 8.1401 Regular
    /// Italic; SF Pro Display Regular 7.271) plus that face's own tracking for the size a
    /// letter (`to_attributes`: SF Pro Text -12 units of 2048 at 13; SF Pro Display, from 20,
    /// +26 at 28); a text's own letter spacing replaces the tracking, on both shaping paths.
    #[test]
    fn letter_spacing_and_weight_reach_the_shaper() {
        sf_pro();
        let word = "Hamburgefonstiv";
        let letters = word.chars().count() as f32;
        let (text_13, display_28) = (-12.0 / 2048.0, 26.0 / 2048.0);
        let at = |font: Font, size: f32, shaping| <Renderer as text::Renderer>::Paragraph::with_text(text::Text { font, shaping, ..text(word, size, f32::INFINITY, false) }).min_width() / size;
        for shaping in [text::Shaping::Basic, text::Shaping::Advanced] {
            let spaced = (at(Font { letter_spacing: 0.5, ..REGULAR }, 13.0, shaping) - at(REGULAR, 13.0, shaping)) * 13.0;
            let own = letters * (0.5 - text_13 * 13.0);
            assert!((spaced - own).abs() < 0.01, "{shaping:?}: spacing added {spaced}, not {own}");
        }
        let basic = |font: Font, size: f32| at(font, size, text::Shaping::Basic);
        use iced::font::{Style, Weight};
        for (weight, ems) in [(Weight::Normal, 8.1353), (Weight::Medium, 8.3628), (Weight::Semibold, 8.5376), (Weight::Bold, 8.770), (Weight::ExtraBold, 9.1016)] {
            let (got, want) = (basic(Font { weight, ..REGULAR }, 13.0), ems + letters * text_13);
            assert!((got - want).abs() < 0.005, "{weight:?} at 13: {got} ems, not {want}");
        }
        let (got, want) = (basic(REGULAR, 28.0), 7.271 + letters * display_28);
        assert!((got - want).abs() < 0.005, "28 (SF Pro Display): {got} ems, not {want}");
        let (got, want) = (basic(Font { style: Style::Italic, ..REGULAR }, 13.0), 8.1401 + letters * text_13);
        assert!((got - want).abs() < 0.005, "slanted (its own face): {got} ems, not {want}");
    }

    /// The two flaws his font picks fought (Apple Look chats 18-21, his photos 2026-12-11):
    /// a faint row under round letters (an o dips under the line by design; unsnapped, that
    /// paints a row of faint dots there) and an i's dot glued to its stem. SF Pro's static
    /// files (CFF outlines with Apple's own hints, which our letter library follows as
    /// FreeType does) keep the i's dot clear of its stem: an empty row between from 12 up,
    /// under half the stem's ink below 12. Their o dips one row under the line and that row
    /// stays a faint grey, at most 25 of 255 (measured 2026-12-11: 7 at 10, 13 at 11, 21 at
    /// 11 Bold, 15 at 13, 20 at 17; Onest's unsnapped row was about four times darker). A
    /// font or letter-library change that darkens either fails here.
    #[test]
    fn round_letters_sit_on_the_line_and_the_i_keeps_its_dot() {
        use iced::advanced::graphics::text::cosmic_text as ct;
        sf_pro();
        let mut fs = iced::advanced::graphics::text::font_system().write().expect("font system");
        let raw = fs.raw();
        let mut swash = ct::SwashCache::new();
        for (size, weight) in [(10.0, 400), (11.0, 400), (11.0, 700), (13.0, 400), (17.0, 400)] {
            let mut buffer = ct::Buffer::new(raw, ct::Metrics::new(size, size * 2.0));
            let attrs = ct::Attrs::new().family(ct::Family::Name("SF Pro Text")).weight(ct::Weight(weight));
            buffer.set_text(raw, "oi", &attrs, ct::Shaping::Advanced, None);
            buffer.shape_until_scroll(raw, false);
            let keys: Vec<_> = buffer.layout_runs().flat_map(|r| r.glyphs.iter().map(|g| g.physical((0.0, 0.0), 1.0).cache_key).collect::<Vec<_>>()).collect();
            let o = swash.get_image_uncached(raw, keys[0]).expect("o");
            let foot = o.placement.top - o.placement.height as i32;
            let under = o.data.chunks(o.placement.width as usize).rev().take(usize::try_from(-foot).unwrap_or(0)).flatten().copied().max().unwrap_or(0);
            assert!(foot >= -1 && under <= 25, "{size} {weight}: the o's row under the line is {under} of 255 (foot {foot})");
            let i = swash.get_image_uncached(raw, keys[1]).expect("i");
            // Each row's darkest dot, top down: the dot, the row between, the stem's even rows.
            let ink: Vec<u8> = i.data.chunks(i.placement.width as usize).map(|r| r.iter().copied().max().unwrap_or(0)).collect();
            let stem = *ink.last().expect("an i");
            let between = ink.iter().rposition(|&a| a < stem / 2);
            let most = if size < 12.0 { stem / 2 } else { 16 };
            let clear = between.is_some_and(|row| row > 0 && ink[row] <= most && ink[..row].iter().any(|&a| a > 16));
            assert!(clear, "{size} {weight}: the i's dot touches its stem (each row's darkest dot, top down: {ink:?})");
        }
    }

    /// The top bar's time: SF Pro Text's digits and capitals are 0.7 of the size tall
    /// (fontTools on the file: OS/2 cap height 1443 of 2048), its 0 and M stand about 1 in
    /// from their room's sides, and an empty line has no ink.
    #[test]
    fn the_blank_round_a_line_is_its_letters_side_room_and_its_room_over_and_under() {
        sf_pro();
        let [left, top, right, bottom] = blank("07:50PM", 14.0, 20.0, REGULAR);
        assert!((20.0 - top - bottom - 0.7 * 14.0).abs() <= 1.5, "ink {} tall", 20.0 - top - bottom);
        assert!((0.0..2.5).contains(&left) && (0.0..2.5).contains(&right), "sides {left} / {right}");
        assert_eq!(blank("", 14.0, 20.0, REGULAR), [0.0; 4]);
    }
}
