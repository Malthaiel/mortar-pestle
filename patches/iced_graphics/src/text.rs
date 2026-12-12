//! Draw text.
pub mod cache;
pub mod editor;
pub mod paragraph;

pub use cache::Cache;
pub use editor::Editor;
pub use paragraph::Paragraph;

pub use cosmic_text;

use crate::core::alignment;
use crate::core::font::{self, Font};
use crate::core::text::{Alignment, Shaping, Wrapping};
use crate::core::{Color, Pixels, Point, Rectangle, Size, Transformation};

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock, RwLock, Weak};

/// A text primitive.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    /// A paragraph.
    #[allow(missing_docs)]
    Paragraph {
        paragraph: paragraph::Weak,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    },
    /// An editor.
    #[allow(missing_docs)]
    Editor {
        editor: editor::Weak,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    },
    /// Some cached text.
    Cached {
        /// The contents of the text.
        content: String,
        /// The bounds of the text.
        bounds: Rectangle,
        /// The color of the text.
        color: Color,
        /// The size of the text in logical pixels.
        size: Pixels,
        /// The line height of the text.
        line_height: Pixels,
        /// The font of the text.
        font: Font,
        /// The horizontal alignment of the text.
        align_x: Alignment,
        /// The vertical alignment of the text.
        align_y: alignment::Vertical,
        /// The shaping strategy of the text.
        shaping: Shaping,
        /// The clip bounds of the text.
        clip_bounds: Rectangle,
    },
    /// Some raw text.
    #[allow(missing_docs)]
    Raw {
        raw: Raw,
        transformation: Transformation,
    },
}

impl Text {
    /// Returns the visible bounds of the [`Text`].
    pub fn visible_bounds(&self) -> Option<Rectangle> {
        match self {
            Text::Paragraph {
                position,
                paragraph,
                clip_bounds,
                transformation,
                ..
            } => Rectangle::new(*position, paragraph.min_bounds)
                .intersection(clip_bounds)
                .map(|bounds| bounds * *transformation),
            Text::Editor {
                editor,
                position,
                clip_bounds,
                transformation,
                ..
            } => Rectangle::new(*position, editor.bounds)
                .intersection(clip_bounds)
                .map(|bounds| bounds * *transformation),
            Text::Cached {
                bounds,
                clip_bounds,
                ..
            } => bounds.intersection(clip_bounds),
            Text::Raw { raw, .. } => Some(raw.clip_bounds),
        }
    }
}

/// The regular variant of the [Fira Sans] font.
///
/// It is loaded as part of the default fonts when the `fira-sans`
/// feature is enabled.
///
/// [Fira Sans]: https://mozilla.github.io/Fira/
#[cfg(feature = "fira-sans")]
pub const FIRA_SANS_REGULAR: &[u8] =
    include_bytes!("../fonts/FiraSans-Regular.ttf").as_slice();

/// Returns the global [`FontSystem`].
pub fn font_system() -> &'static RwLock<FontSystem> {
    static FONT_SYSTEM: OnceLock<RwLock<FontSystem>> = OnceLock::new();

    FONT_SYSTEM.get_or_init(|| {
        RwLock::new(FontSystem {
            raw: cosmic_text::FontSystem::new_with_fonts([
                cosmic_text::fontdb::Source::Binary(Arc::new(
                    include_bytes!("../fonts/Iced-Icons.ttf").as_slice(),
                )),
                #[cfg(feature = "fira-sans")]
                cosmic_text::fontdb::Source::Binary(Arc::new(
                    include_bytes!("../fonts/FiraSans-Regular.ttf").as_slice(),
                )),
            ]),
            loaded_fonts: HashSet::new(),
            version: Version::default(),
        })
    })
}

/// A set of system fonts.
pub struct FontSystem {
    raw: cosmic_text::FontSystem,
    loaded_fonts: HashSet<usize>,
    version: Version,
}

impl FontSystem {
    /// Returns the raw [`cosmic_text::FontSystem`].
    pub fn raw(&mut self) -> &mut cosmic_text::FontSystem {
        &mut self.raw
    }

    /// Loads a font from its bytes.
    pub fn load_font(&mut self, bytes: Cow<'static, [u8]>) {
        if let Cow::Borrowed(bytes) = bytes {
            let address = bytes.as_ptr() as usize;

            if !self.loaded_fonts.insert(address) {
                return;
            }
        }

        let _ = self.raw.db_mut().load_font_source(
            cosmic_text::fontdb::Source::Binary(Arc::new(bytes.into_owned())),
        );

        self.version = Version(self.version.0 + 1);
    }

    /// Returns the current [`Version`] of the [`FontSystem`].
    ///
    /// Loading a font will increase the version of a [`FontSystem`].
    pub fn version(&self) -> Version {
        self.version
    }
}

/// A version number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Version(u32);

/// A weak reference to a [`cosmic_text::Buffer`] that can be drawn.
#[derive(Debug, Clone)]
pub struct Raw {
    /// A weak reference to a [`cosmic_text::Buffer`].
    pub buffer: Weak<cosmic_text::Buffer>,
    /// The position of the text.
    pub position: Point,
    /// The color of the text.
    pub color: Color,
    /// The clip bounds of the text.
    pub clip_bounds: Rectangle,
}

impl PartialEq for Raw {
    fn eq(&self, _other: &Self) -> bool {
        // TODO: There is no proper way to compare raw buffers
        // For now, no two instances of `Raw` text will be equal.
        // This should be fine, but could trigger unnecessary redraws
        // in the future.
        false
    }
}

/// Measures the dimensions of the given [`cosmic_text::Buffer`].
pub fn measure(buffer: &cosmic_text::Buffer) -> (Size, bool) {
    let (width, height, has_rtl) = buffer.layout_runs().fold(
        (0.0, 0.0, false),
        |(width, height, has_rtl), run| {
            (
                run.line_w.max(width),
                height + run.line_height,
                has_rtl || run.rtl,
            )
        },
    );

    (Size::new(width, height), has_rtl)
}

/// Aligns the given [`cosmic_text::Buffer`] with the given [`Alignment`]
/// and returns its minimum [`Size`].
pub fn align(
    buffer: &mut cosmic_text::Buffer,
    font_system: &mut cosmic_text::FontSystem,
    alignment: Alignment,
) -> Size {
    let (min_bounds, has_rtl) = measure(buffer);
    let mut needs_relayout = has_rtl;

    if let Some(align) = to_align(alignment) {
        let has_multiple_lines = buffer.lines.len() > 1
            || buffer.lines.first().is_some_and(|line| {
                line.layout_opt().is_some_and(|layout| layout.len() > 1)
            });

        if has_multiple_lines {
            for line in &mut buffer.lines {
                let _ = line.set_align(Some(align));
            }

            needs_relayout = true;
        } else if let Some(line) = buffer.lines.first_mut() {
            needs_relayout = line.set_align(None);
        }
    }

    // TODO: Avoid relayout with some changes to `cosmic-text` (?)
    if needs_relayout {
        log::trace!("Relayouting paragraph...");

        buffer.set_size(
            font_system,
            Some(min_bounds.width),
            Some(min_bounds.height),
        );
    }

    min_bounds
}

/// Returns the attributes of the given [`Font`] at the given size.
///
/// Patched by Mortar & Pestle: the font's letter spacing (logical pixels) goes to
/// cosmic-text, which counts it in ems. The apps' font, Apple's static SF Pro (Apple Look
/// chat 26, his pick 2026-12-11: SF Pro the KDE Tahoe project's way), is drawn as a Mac
/// draws it: SF Pro Text under 20 px and SF Pro Display from 20 (Apple's switch point),
/// each face's own weights and slanted faces (iced's own `to_weight` / `to_style`: the
/// files name 100 to 900 and flag their italics), and, for a text with no spacing of its
/// own, the drawn face's own tracking for its size (`tracking`). Lexend's tilt, Onest's
/// Apple-matched weights and the Mac's thickening of small words before, in git.
pub fn to_attributes(font: Font, size: f32) -> cosmic_text::Attrs<'static> {
    let (family, track) = match font.family {
        font::Family::Name(SF_PRO_TEXT) if size >= DISPLAY_FROM => (font::Family::Name(SF_PRO_DISPLAY), Some(&DISPLAY_TRACKING)),
        font::Family::Name(SF_PRO_TEXT) => (font.family, Some(&TEXT_TRACKING)),
        family => (family, None),
    };
    let attrs = cosmic_text::Attrs::new()
        .family(to_family(family))
        .weight(to_weight(font.weight))
        .stretch(to_stretch(font.stretch))
        .style(to_style(font.style));
    if size <= 0.0 {
        return attrs;
    }
    let spacing = if font.letter_spacing != 0.0 { font.letter_spacing / size } else { track.map_or(0.0, |t| tracking(t, size)) };
    if spacing != 0.0 { attrs.letter_spacing(spacing) } else { attrs }
}

/// `mp_ui::FONT`'s name (rename both together), and its face from `DISPLAY_FROM` px.
const SF_PRO_TEXT: &str = "SF Pro Text";
const SF_PRO_DISPLAY: &str = "SF Pro Display";
const DISPLAY_FROM: f32 = 20.0;

/// Each face's own tracking, its `trak` table's normal track (point size, font units of
/// 2048 added after every letter), as CoreText spaces SF Pro at every size; copied from
/// Apple's files (test `tracking_is_each_faces_own`). Ours to add: cosmic-text shapes once
/// for every size, and these static files have no `STAT` table, so the shaper (harfrust)
/// applies none. The variable font's table (the HIG's tracking) is not used: these faces
/// are spaced differently (at 22, the variable font -24 units, SF Pro Display +32).
const TEXT_TRACKING: [(f32, i16); 20] = [
    (6.0, 82), (9.0, 38), (10.0, 24), (11.0, 12), (12.0, 0), (13.0, -12), (14.0, -22), (15.0, -32), (16.0, -40), (17.0, -47),
    (20.0, -55), (22.0, -60), (28.0, -66), (32.0, -68), (36.0, -70), (50.0, -78), (64.0, -86), (80.0, -92), (100.0, -92), (138.0, -92),
];
const DISPLAY_TRACKING: [(f32, i16); 20] = [
    (6.0, 174), (9.0, 130), (10.0, 116), (11.0, 104), (12.0, 92), (13.0, 80), (14.0, 70), (15.0, 60), (16.0, 52), (17.0, 45),
    (20.0, 37), (22.0, 32), (28.0, 26), (32.0, 24), (36.0, 22), (50.0, 14), (64.0, 6), (80.0, 0), (100.0, 0), (138.0, 0),
];

/// A tracking table at `size`, in ems: straight lines between its sizes, flat past its
/// ends (CoreText's way).
fn tracking(table: &[(f32, i16)], size: f32) -> f32 {
    let at = |i: usize| (table[i].0, f32::from(table[i].1));
    let units = match table.iter().position(|&(s, _)| size <= s) {
        None => at(table.len() - 1).1,
        Some(0) => at(0).1,
        Some(i) => {
            let ((s0, v0), (s1, v1)) = (at(i - 1), at(i));
            v0 + (v1 - v0) * (size - s0) / (s1 - s0)
        }
    };
    units / 2048.0
}

fn to_family(family: font::Family) -> cosmic_text::Family<'static> {
    match family {
        font::Family::Name(name) => cosmic_text::Family::Name(name),
        font::Family::SansSerif => cosmic_text::Family::SansSerif,
        font::Family::Serif => cosmic_text::Family::Serif,
        font::Family::Cursive => cosmic_text::Family::Cursive,
        font::Family::Fantasy => cosmic_text::Family::Fantasy,
        font::Family::Monospace => cosmic_text::Family::Monospace,
    }
}

fn to_weight(weight: font::Weight) -> cosmic_text::Weight {
    match weight {
        font::Weight::Thin => cosmic_text::Weight::THIN,
        font::Weight::ExtraLight => cosmic_text::Weight::EXTRA_LIGHT,
        font::Weight::Light => cosmic_text::Weight::LIGHT,
        font::Weight::Normal => cosmic_text::Weight::NORMAL,
        font::Weight::Medium => cosmic_text::Weight::MEDIUM,
        font::Weight::Semibold => cosmic_text::Weight::SEMIBOLD,
        font::Weight::Bold => cosmic_text::Weight::BOLD,
        font::Weight::ExtraBold => cosmic_text::Weight::EXTRA_BOLD,
        font::Weight::Black => cosmic_text::Weight::BLACK,
    }
}

fn to_stretch(stretch: font::Stretch) -> cosmic_text::Stretch {
    match stretch {
        font::Stretch::UltraCondensed => cosmic_text::Stretch::UltraCondensed,
        font::Stretch::ExtraCondensed => cosmic_text::Stretch::ExtraCondensed,
        font::Stretch::Condensed => cosmic_text::Stretch::Condensed,
        font::Stretch::SemiCondensed => cosmic_text::Stretch::SemiCondensed,
        font::Stretch::Normal => cosmic_text::Stretch::Normal,
        font::Stretch::SemiExpanded => cosmic_text::Stretch::SemiExpanded,
        font::Stretch::Expanded => cosmic_text::Stretch::Expanded,
        font::Stretch::ExtraExpanded => cosmic_text::Stretch::ExtraExpanded,
        font::Stretch::UltraExpanded => cosmic_text::Stretch::UltraExpanded,
    }
}

fn to_style(style: font::Style) -> cosmic_text::Style {
    match style {
        font::Style::Normal => cosmic_text::Style::Normal,
        font::Style::Italic => cosmic_text::Style::Italic,
        font::Style::Oblique => cosmic_text::Style::Oblique,
    }
}

fn to_align(alignment: Alignment) -> Option<cosmic_text::Align> {
    match alignment {
        Alignment::Default => None,
        Alignment::Left => Some(cosmic_text::Align::Left),
        Alignment::Center => Some(cosmic_text::Align::Center),
        Alignment::Right => Some(cosmic_text::Align::Right),
        Alignment::Justified => Some(cosmic_text::Align::Justified),
    }
}

/// Converts some [`Shaping`] strategy to a [`cosmic_text::Shaping`] strategy.
pub fn to_shaping(shaping: Shaping, text: &str) -> cosmic_text::Shaping {
    match shaping {
        Shaping::Auto => {
            if text.is_ascii() {
                cosmic_text::Shaping::Basic
            } else {
                cosmic_text::Shaping::Advanced
            }
        }
        Shaping::Basic => cosmic_text::Shaping::Basic,
        Shaping::Advanced => cosmic_text::Shaping::Advanced,
    }
}

/// Converts some [`Wrapping`] strategy to a [`cosmic_text::Wrap`] strategy.
pub fn to_wrap(wrapping: Wrapping) -> cosmic_text::Wrap {
    match wrapping {
        Wrapping::None => cosmic_text::Wrap::None,
        Wrapping::Word => cosmic_text::Wrap::Word,
        Wrapping::Glyph => cosmic_text::Wrap::Glyph,
        Wrapping::WordOrGlyph => cosmic_text::Wrap::WordOrGlyph,
    }
}

/// Converts some [`Color`] to a [`cosmic_text::Color`].
pub fn to_color(color: Color) -> cosmic_text::Color {
    let [r, g, b, a] = color.into_rgba8();

    cosmic_text::Color::rgba(r, g, b, a)
}

/// A text renderer coupled to `iced_graphics`.
pub trait Renderer {
    /// Draws the given [`Raw`] text.
    fn fill_raw(&mut self, raw: Raw);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The normal track of a file's `trak` table, read off its bytes (Apple's AAT layout:
    /// header, the across data, its sizes and each track's values).
    fn trak(file: &str) -> Vec<(f32, i16)> {
        let data = std::fs::read(format!("{}/../../crates/mp-ui/fonts/out/{file}", env!("CARGO_MANIFEST_DIR")))
            .expect("SF Pro: run crates/mp-ui/fonts/fetch.sh");
        let u16_at = |at: usize| u16::from_be_bytes([data[at], data[at + 1]]);
        let u32_at = |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        let table = (0..usize::from(u16_at(4))).map(|i| 12 + 16 * i).find(|&r| &data[r..r + 4] == b"trak").map(|r| u32_at(r + 8) as usize).expect("a trak table");
        let across = table + usize::from(u16_at(table + 6));
        let (tracks, sizes, size_table) = (usize::from(u16_at(across)), usize::from(u16_at(across + 2)), table + u32_at(across + 4) as usize);
        let normal = (0..tracks).map(|i| across + 8 + 8 * i).find(|&e| u32_at(e) == 0).expect("the normal track");
        let values = table + usize::from(u16_at(normal + 6));
        (0..sizes).map(|i| (u32_at(size_table + 4 * i) as f32 / 65536.0, u16_at(values + 2 * i) as i16)).collect()
    }

    #[test]
    fn tracking_is_each_faces_own() {
        assert_eq!(trak("SF-Pro-Text-Regular.otf"), TEXT_TRACKING.to_vec());
        assert_eq!(trak("SF-Pro-Display-Regular.otf"), DISPLAY_TRACKING.to_vec());
        // Every weight and slant of a family shares it.
        assert_eq!(trak("SF-Pro-Text-BoldItalic.otf"), TEXT_TRACKING.to_vec());
        let units = |table: &[(f32, i16)], size: f32| tracking(table, size) * 2048.0;
        assert!((units(&TEXT_TRACKING, 13.0) + 12.0).abs() < 1e-3);
        assert!((units(&TEXT_TRACKING, 18.5) + 51.0).abs() < 1e-3, "17 -47, 20 -55: a straight line between");
        assert_eq!((units(&TEXT_TRACKING, 4.0), units(&DISPLAY_TRACKING, 200.0)), (82.0, 0.0));
    }

    #[test]
    fn sf_pro_takes_display_from_20_and_a_texts_own_spacing_wins() {
        let at = |size: f32, spacing: f32| to_attributes(Font { letter_spacing: spacing, ..Font::with_name(SF_PRO_TEXT) }, size);
        assert_eq!(at(19.5, 0.0).family, cosmic_text::Family::Name(SF_PRO_TEXT));
        assert_eq!(at(20.0, 0.0).family, cosmic_text::Family::Name(SF_PRO_DISPLAY));
        let ems = |a: cosmic_text::Attrs<'static>| a.letter_spacing_opt.map(|s| s.0);
        assert_eq!(ems(at(13.0, 0.0)), Some(-12.0 / 2048.0));
        assert_eq!(ems(at(22.0, 0.0)), Some(32.0 / 2048.0));
        assert_eq!(ems(at(13.0, -0.2)), Some(-0.2 / 13.0));
        // Any other font: its own spacing only.
        assert_eq!(ems(to_attributes(Font::with_name("Lilex"), 13.0)), None);
        assert_eq!(at(12.0, 0.0).letter_spacing_opt, None, "SF Pro Text's 12 is 0");
    }
}
