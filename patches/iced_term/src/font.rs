use crate::settings::FontSettings;
use iced::{Font, Size};
use iced_core::{
    alignment::Vertical,
    text::{Alignment, LineHeight, Paragraph, Shaping as TextShaping},
    Text,
};
use iced_graphics::text::paragraph;

#[derive(Debug, Clone)]
pub struct TermFont {
    pub(crate) size: f32,
    pub(crate) font_type: Font,
    pub(crate) scale_factor: f32,
    pub(crate) measure: Size<f32>,
    /// Patched by Mortar & Pestle: the font's reach over and under its baseline at this
    /// size, read off the laid-out letter, for Zed's underline and strike-through.
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
}

impl TermFont {
    pub fn new(settings: FontSettings) -> Self {
        let (measure, ascent, descent) = font_measure(
            settings.size,
            settings.scale_factor,
            settings.font_type,
        );
        Self {
            size: settings.size,
            font_type: settings.font_type,
            scale_factor: settings.scale_factor,
            measure,
            ascent,
            descent,
        }
    }

    pub fn sync(&mut self) {
        (self.measure, self.ascent, self.descent) =
            font_measure(self.size, self.scale_factor, self.font_type)
    }
}

fn font_measure(
    font_size: f32,
    scale_factor: f32,
    font_type: Font,
) -> (Size<f32>, f32, f32) {
    let paragraph = paragraph::Paragraph::with_text(Text {
        content: "m",
        font: font_type,
        size: iced_core::Pixels(font_size),
        align_y: Vertical::Center,
        align_x: Alignment::Center,
        shaping: TextShaping::Advanced,
        line_height: LineHeight::Relative(scale_factor),
        bounds: Size::INFINITE,
        wrapping: iced_core::text::Wrapping::Glyph,
    });

    let line = paragraph.buffer().lines.first().and_then(|l| l.layout_opt()).and_then(|l| l.first());
    let (ascent, descent) = line.map_or((font_size, 0.0), |l| (l.max_ascent, l.max_descent));
    (paragraph.min_bounds(), ascent, descent)
}
