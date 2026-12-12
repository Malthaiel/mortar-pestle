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
/// cosmic-text, which counts it in ems; the apps' font (Onest, and the general families
/// that stand for it) takes Apple's weights and its slant tilted (`to_weight`,
/// `to_style`), Onest itself drawn heavier the smaller it is, as a Mac draws its words
/// (`thickened`); a font named for itself (the terminal's Lilex, the picture fonts) draws
/// its own faces at the weights asked, as its maker made them (M&P Terminal, 2026-12-11).
pub fn to_attributes(font: Font, size: f32) -> cosmic_text::Attrs<'static> {
    // `mp_ui::FONT`'s name: the one font the weight and slant matching below is for.
    let ours = !matches!(font.family, font::Family::Name(name) if name != "Onest");
    let (style, flags) = if ours { to_style(font.style) } else { (own_style(font.style), cosmic_text::CacheKeyFlags::empty()) };
    let weight = if !ours {
        own_weight(font.weight)
    } else if matches!(font.family, font::Family::Name("Onest")) {
        thickened(to_weight(font.weight), size)
    } else {
        to_weight(font.weight)
    };
    let attrs = cosmic_text::Attrs::new()
        .family(to_family(font.family))
        .weight(weight)
        .stretch(to_stretch(font.stretch))
        .style(style)
        .cache_key_flags(flags);

    if font.letter_spacing != 0.0 && size > 0.0 {
        attrs.letter_spacing(font.letter_spacing / size)
    } else {
        attrs
    }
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

/// Patched by Mortar & Pestle: Apple's weights drawn as the weights of Onest whose
/// strokes match them (Apple Look, `mp_ui::style::WEIGHT`): `Normal` at 454, Apple's
/// Regular; `Medium`, `Semibold` and `Bold` each as much thicker than 454 as Apple's are
/// than its Regular; `ExtraBold` (Apple's Heavy) at Onest's heaviest, 900, as thick as it
/// goes. Nothing lighter than Regular: the apps use none. A Mac's own thickening of small
/// words comes on top (`thickened`; his call 2026-12-11: "copy mac exactly"; every word
/// at least 583 from 2026-12-09 until then).
fn to_weight(weight: font::Weight) -> cosmic_text::Weight {
    match weight {
        font::Weight::Thin | font::Weight::ExtraLight | font::Weight::Light | font::Weight::Normal => cosmic_text::Weight(454),
        font::Weight::Medium => cosmic_text::Weight(583),
        font::Weight::Semibold => cosmic_text::Weight(676),
        font::Weight::Bold => cosmic_text::Weight(804),
        font::Weight::ExtraBold => cosmic_text::Weight(900),
        font::Weight::Black => cosmic_text::Weight::BLACK,
    }
}

/// Onest's upright stroke as a share of the size at a weight: a straight line through the
/// strokes measured on its outlines (Apple Look chat 4: 454 9.71%, 583 12.13%, 676 13.89%,
/// 804 16.29%, 900 18.09%; each within 0.02 points of the line).
fn stroke(weight: f32) -> f32 {
    0.0971 + STROKE_PER_WEIGHT * (weight - 454.0)
}

const STROKE_PER_WEIGHT: f32 = 0.000_187_8;

/// The Mac's thickening of small words (its font smoothing dilates every glyph; Apple
/// publishes no amounts, and Firefox's Mac code says the same), drawn as Adobe's stem
/// darkening, which FreeType documents as the Mac's and Adobe's way (its default
/// `darkening-parameters`): the ink added to a stroke this many dots wide, both in dots,
/// flat past either end. Not copied: the Mac thickens light words a little less than dark
/// ones (Firefox's note), by an amount nobody outside Apple knows.
const DARKENING: [(f32, f32); 4] = [(0.5, 0.4), (1.0, 0.275), (1.667, 0.275), (2.333, 0.0)];

fn darkening(stroke: f32) -> f32 {
    if stroke <= DARKENING[0].0 {
        return DARKENING[0].1;
    }
    DARKENING.windows(2).find(|p| stroke <= p[1].0).map_or(0.0, |p| {
        p[0].1 + (p[1].1 - p[0].1) * (stroke - p[0].0) / (p[1].0 - p[0].0)
    })
}

/// Patched by Mortar & Pestle (Apple Look chat 17, his call 2026-12-11): Onest at `size`
/// drawn at the weight whose stroke is its own plus the Mac's thickening (`DARKENING`):
/// small words heavier, 24 and up at their own weight (Regular 13 at 564, 11 at 584).
/// Onest's own heavier letters, not a smeared outline, so its letters keep their open
/// shapes; they stand a hair wider, and shaping and drawing read the same weight. Steps of
/// 10, as cosmic-text keeps one copy of the font a weight (`FontSystem::get_font`); at
/// most 900, Onest's heaviest.
///
/// shortcut: reads the size in logical dots, right only at scale 1 (both screens here);
/// on a 2x screen, move it to `cosmic-text`'s `swash.rs`, which sees the drawn size.
fn thickened(weight: cosmic_text::Weight, size: f32) -> cosmic_text::Weight {
    let own = f32::from(weight.0);
    if size <= 0.0 || own >= 900.0 {
        return weight;
    }
    let added = darkening(stroke(own) * size) / size / STROKE_PER_WEIGHT;
    cosmic_text::Weight((own + (added / 10.0).round() * 10.0).min(900.0) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_words_thicken_as_a_macs_do() {
        let w = |weight: u16, size: f32| thickened(cosmic_text::Weight(weight), size).0;
        // Regular at Apple's text sizes (the compare page rounded them to 590 / 570 / 540 / 470).
        assert_eq!([w(454, 11.0), w(454, 13.0), w(454, 17.0), w(454, 22.0)], [584, 564, 544, 474]);
        // 24 and up untouched, every weight; never past Onest's 900.
        for weight in [454, 583, 676, 804, 900] {
            assert_eq!(w(weight, 26.0), weight, "{weight} at 26");
            assert!(w(weight, 4.0) <= 900);
        }
        // Smaller is never lighter.
        for weight in [454, 583, 804] {
            let sizes: Vec<u16> = (16..=80).map(|half| w(weight, half as f32 / 2.0)).collect();
            assert!(sizes.windows(2).all(|p| p[0] >= p[1]), "{weight}: {sizes:?}");
        }
        assert_eq!((darkening(0.2), darkening(3.0)), (0.4, 0.0));
        assert!((darkening(0.75) - 0.3375).abs() < 1e-6);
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

/// Patched by Mortar & Pestle: the apps' font (Onest) has no slanted face, and a face
/// is matched only in its own style, so a slanted font is the upright face tilted
/// (cosmic-text's fake italic, 14 degrees), as a browser does for a font without one.
/// A font named for itself gets its own slanted faces (`own_style`).
fn to_style(style: font::Style) -> (cosmic_text::Style, cosmic_text::CacheKeyFlags) {
    match style {
        font::Style::Normal => (cosmic_text::Style::Normal, cosmic_text::CacheKeyFlags::empty()),
        font::Style::Italic | font::Style::Oblique => (cosmic_text::Style::Normal, cosmic_text::CacheKeyFlags::FAKE_ITALIC),
    }
}

/// A font's own weights, as iced's own `to_weight` hands them on.
fn own_weight(weight: font::Weight) -> cosmic_text::Weight {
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

/// A font's own style, as iced's own `to_style` hands it on.
fn own_style(style: font::Style) -> cosmic_text::Style {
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
