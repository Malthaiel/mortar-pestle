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

    /// The text patches (`patches/iced_core`, `iced_graphics`, `cosmic-text`), measured
    /// through iced as every app's text is, on both shaping paths: a font's letter
    /// spacing widens a word by a spacing a letter (Material Look step 2); each weight is
    /// Onest drawn at its stroke-matched number (`style::WEIGHT`), at its real width
    /// (HarfBuzz on the font file, Apple Look step 2: Hamburgefonstiv is 8.058 ems at 454
    /// and 8.017 at the file's default 400, which `to_weight` must never hand on; kerned,
    /// as the advanced path draws it, 0.040 less at every weight; fontTools gives the
    /// same, and the rest, step 2b: 8.151 at 583, 8.220 at 676, 8.315 at 804, 8.386 at
    /// 900), measured at 28, where the Mac's thickening of small words adds nothing, and
    /// heavier, so wider a size, at 13 (`patches/iced_graphics` `thickened`, Apple Look chat
    /// 17); and a slanted word is the same Onest, tilted, as wide.
    #[test]
    fn letter_spacing_and_weight_reach_the_shaper() {
        iced::advanced::graphics::text::font_system().write().expect("font system").load_font(std::borrow::Cow::Borrowed(crate::FONT_TTF));
        let word = "Hamburgefonstiv";
        let letters = word.chars().count() as f32;
        let plain = Font { letter_spacing: 0.0, ..REGULAR };
        for shaping in [text::Shaping::Basic, text::Shaping::Advanced] {
            let at = |font: Font, size: f32| <Renderer as text::Renderer>::Paragraph::with_text(text::Text { font, shaping, ..text(word, size, f32::INFINITY, false) }).min_width();
            let w = |font: Font| at(font, 28.0);
            let spaced = w(Font { letter_spacing: 0.5, ..plain }) - w(plain);
            assert!((spaced - letters * 0.5).abs() < 0.01, "{shaping:?}: spacing added {spaced}");
            // Advanced shaping also kerns (Onest's pairs here take 0.040 ems off).
            let kern = if shaping == text::Shaping::Basic { 0.0 } else { 0.040 };
            use iced::font::Weight;
            for (weight, ems) in [(Weight::Normal, 8.058), (Weight::Medium, 8.151), (Weight::Semibold, 8.220), (Weight::Bold, 8.315), (Weight::ExtraBold, 8.386)] {
                let got = w(Font { weight, ..plain }) / 28.0;
                assert!((got - (ems - kern)).abs() < 0.005, "{shaping:?}: {weight:?} is {got} ems");
            }
            let (small, big) = (at(plain, 13.0) / 13.0, w(plain) / 28.0);
            assert!(small > big + 0.03, "{shaping:?}: 13 is {small} ems, 28 {big}: small words not thickened");
            let slanted = w(Font { style: iced::font::Style::Italic, ..plain });
            assert!((slanted - w(plain)).abs() < 0.01, "{shaping:?}: slanted is {slanted}, not Onest's {}", w(plain));
        }
    }

    /// The top bar's time: Onest's digits and capitals are 0.7 of the size tall (fontTools
    /// on the font file: OS/2 cap height 707 of 1000), its 0 and M stand about 1 in from
    /// their room's sides, and an empty line has no ink.
    #[test]
    fn the_blank_round_a_line_is_its_letters_side_room_and_its_room_over_and_under() {
        iced::advanced::graphics::text::font_system().write().expect("font system").load_font(std::borrow::Cow::Borrowed(crate::FONT_TTF));
        let [left, top, right, bottom] = blank("07:50PM", 14.0, 20.0, REGULAR);
        assert!((20.0 - top - bottom - 0.7 * 14.0).abs() <= 1.5, "ink {} tall", 20.0 - top - bottom);
        assert!((0.0..2.5).contains(&left) && (0.0..2.5).contains(&right), "sides {left} / {right}");
        assert_eq!(blank("", 14.0, 20.0, REGULAR), [0.0; 4]);
    }
}
