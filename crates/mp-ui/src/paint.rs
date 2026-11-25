//! Helpers for the parts that draw themselves (the switch; the strip's sliders, month,
//! lyrics and times): a box to fill and a colour between two (Default Components plan,
//! step 4). A colour faded is iced's own `Color::scale_alpha`.

use iced::advanced::renderer;
use iced::border::Radius;
use iced::{Border, Color, Rectangle};

/// A box at `bounds`, its corners `radius`, no line, no shadow.
pub fn quad(bounds: Rectangle, radius: impl Into<Radius>) -> renderer::Quad {
    renderer::Quad { bounds, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }
}

/// `a` turned `t` of the way to `b` (each channel, see-through too).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_each_channel() {
        let (a, b) = (Color::from_rgba(0.0, 0.2, 1.0, 0.0), Color::from_rgba(1.0, 0.4, 0.0, 1.0));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 0.5), Color::from_rgba(0.5, 0.3, 0.5, 0.5));
    }
}
