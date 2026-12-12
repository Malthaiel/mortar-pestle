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
    /// Lexend's own (Apple Look chat 21: Hamburgefonstiv is 8.505 ems at 400, 8.644 at
    /// 500, 8.772 at 600, 8.896 at 700, 9.074 at 800, fontTools' instancer on the font
    /// file; kerned, as the advanced path draws it, 0.035 less at every weight), the same
    /// width a size at 13 as at 28 (nothing thickened, his pick 2026-12-11); and a slanted word is the same font, tilted, as
    /// wide.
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
            // Advanced shaping also kerns (Lexend's pairs here take 0.035 ems off).
            let kern = if shaping == text::Shaping::Basic { 0.0 } else { 0.035 };
            use iced::font::Weight;
            for (weight, ems) in [(Weight::Normal, 8.505), (Weight::Medium, 8.644), (Weight::Semibold, 8.772), (Weight::Bold, 8.896), (Weight::ExtraBold, 9.074)] {
                let got = w(Font { weight, ..plain }) / 28.0;
                assert!((got - (ems - kern)).abs() < 0.005, "{shaping:?}: {weight:?} is {got} ems");
            }
            let (small, big) = (at(plain, 13.0) / 13.0, w(plain) / 28.0);
            assert!((small - big).abs() < 0.01, "{shaping:?}: 13 is {small} ems, 28 {big}: small words thickened");
            let slanted = w(Font { style: iced::font::Style::Italic, ..plain });
            assert!((slanted - w(plain)).abs() < 0.01, "{shaping:?}: slanted is {slanted}, not the upright's {}", w(plain));
        }
    }

    /// The two flaws Lexend was picked to end (Apple Look chats 20-21, his photos
    /// 2026-12-11): a faint row under round letters (an o dips under the line by design;
    /// unsnapped, that paints a row of faint dots there) and an i's dot glued to its stem
    /// (Onest, Inter and Rubik drawn by the letter library's automatic snapper). Lexend,
    /// snapped by that same automatic snapper (our copy has no snap rules of its own,
    /// `assets/README.md`), keeps both away: every o on the line, and an empty row between
    /// the i's dot and stem from 12 up. Under 12 the dot and stem are less than a dot
    /// apart in Lexend's outlines, so the row between is a light grey, not empty
    /// (measured 2026-12-11: 10 at 30, 11 at 83, 11 Bold at 59, stems 220 / 255); it must
    /// stay under half the stem's ink. A font or letter-library change that brings either
    /// flaw back fails here.
    #[test]
    fn round_letters_sit_on_the_line_and_the_i_keeps_its_dot() {
        use iced::advanced::graphics::text::cosmic_text as ct;
        let mut fs = iced::advanced::graphics::text::font_system().write().expect("font system");
        fs.load_font(std::borrow::Cow::Borrowed(crate::FONT_TTF));
        let raw = fs.raw();
        let mut swash = ct::SwashCache::new();
        for (size, weight) in [(10.0, 400), (11.0, 400), (11.0, 700), (13.0, 400), (17.0, 400)] {
            let mut buffer = ct::Buffer::new(raw, ct::Metrics::new(size, size * 2.0));
            let attrs = ct::Attrs::new().family(ct::Family::Name("Lexend")).weight(ct::Weight(weight));
            buffer.set_text(raw, "oi", &attrs, ct::Shaping::Advanced, None);
            buffer.shape_until_scroll(raw, false);
            let keys: Vec<_> = buffer.layout_runs().flat_map(|r| r.glyphs.iter().map(|g| g.physical((0.0, 0.0), 1.0).cache_key).collect::<Vec<_>>()).collect();
            let o = swash.get_image_uncached(raw, keys[0]).expect("o");
            assert_eq!(o.placement.top - o.placement.height as i32, 0, "{size} {weight}: the o's foot is not on the line");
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

    /// The top bar's time: Lexend's digits and capitals are 0.7 of the size tall (fontTools
    /// on the font file: OS/2 cap height 700 of 1000), its 0 and M stand about 1 in from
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
