//! Words measured as they are drawn (Default Components plan, step 4): one line's width,
//! a wrapped block's height, a name cut to its room. The strip's self-drawn parts (the
//! notices, the calendar, the recorder, the music box's times and lyrics) and the
//! in-window menus all measure here.

use iced::advanced::text::{self, Paragraph as _};
use iced::alignment::Vertical;
use iced::{Font, Pixels, Renderer, Size};

use crate::MEDIUM;
use crate::style::{LINE, LINE_TIGHT};

/// Words to draw or measure: `content` at `size` in Rubik Medium, `width` wide; one line
/// (`LINE_TIGHT`, centred on its spot) or wrapped (`LINE`, from its top).
pub fn text(content: &str, size: f32, width: f32, wrap: bool) -> text::Text<&str> {
    text::Text {
        content,
        bounds: Size::new(width, f32::INFINITY),
        size: Pixels(size),
        line_height: if wrap { LINE } else { LINE_TIGHT }.into(),
        font: MEDIUM,
        align_x: text::Alignment::Left,
        align_y: if wrap { Vertical::Top } else { Vertical::Center },
        shaping: text::Shaping::Basic,
        wrapping: if wrap { text::Wrapping::WordOrGlyph } else { text::Wrapping::None },
    }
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

/// One line's width at `size` in Rubik Medium.
pub fn width(s: &str, size: f32) -> f32 {
    width_in(s, size, MEDIUM)
}

/// One line's width in Rubik Medium, shaped as `shaping`: as it is drawn (a text
/// widget's `Auto`, a text box's `Advanced`: kerning made "Search" a few pixels wider
/// than `Basic` measured it, and cut its last letter). A drop menu's names, a tile's,
/// the music box's times.
pub fn shaped(s: &str, size: f32, shaping: text::Shaping) -> f32 {
    <Renderer as text::Renderer>::Paragraph::with_text(text::Text { shaping, ..text(s, size, f32::INFINITY, false) }).min_width()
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
}
