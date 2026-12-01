//! Helpers for the parts that draw themselves (the switch; the strip's sliders, month,
//! lyrics and times): a box to fill and a colour between two (Default Components plan,
//! step 4), and whether a point is on a round-cornered box as drawn. A colour faded is
//! iced's own `Color::scale_alpha`.

use iced::advanced::renderer;
use iced::border::Radius;
use iced::{Border, Color, Point, Rectangle};

/// A box at `bounds`, its corners `radius`, no line, no shadow.
pub fn quad(bounds: Rectangle, radius: impl Into<Radius>) -> renderer::Quad {
    renderer::Quad { bounds, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }
}

/// `a` turned `t` of the way to `b` (each channel, see-through too).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

/// Whether `p` is on the box at `bounds` with corners `radius` (top left, top right,
/// bottom right, bottom left) as drawn: the cut-away of a round corner is off it. The
/// pointer tests of parts whose look shows hover (`press`, `elevation::raised_hover`): a
/// menu opens with its corner at the pointer, and a square test lit what the pointer
/// had only nudged next to (his reports 2026-12-01).
pub fn on(p: Point, bounds: Rectangle, radius: [f32; 4]) -> bool {
    let [tl, tr, br, bl] = radius;
    let c = bounds.center();
    crate::blob::sd_rounded_box4(p.x - c.x, p.y - c.y, bounds.width / 2.0, bounds.height / 2.0, [tr, br, bl, tl]) < 0.0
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
