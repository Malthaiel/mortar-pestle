//! Material's badge (`BadgeTokens`, the Material Sheet's Badges row): the small one, a
//! `SMALL` round dot in `error` on a picture or a face that holds something. First user:
//! the left panel's month, a busy day's mark (Calendar Timer plan pick 17, his pick
//! 2026-12-08 off seven drawn ideas: the dot under the number had no room on the small
//! squares). Placed on a rounded face's top-right corner by `corner`.

use iced::advanced::renderer;
use iced::{Color, Point, Rectangle};

use crate::colours::Colours;

/// `BadgeTokens.Size`, full round (`Shape`).
pub const SMALL: f32 = 6.0;

/// The small badge with its middle at `centre`: the box to fill and its colour.
pub fn small(centre: Point, c: &Colours) -> (renderer::Quad, Color) {
    let at = Rectangle { x: centre.x - SMALL / 2.0, y: centre.y - SMALL / 2.0, width: SMALL, height: SMALL };
    (crate::paint::quad(at, SMALL / 2.0), c.error)
}

/// Where a badge's middle sits on `face`'s top-right corner, rounded `round`: on the
/// corner's curve half way round it (as far in from the top as from the right, so every
/// badge sits the same on faces on whole dots; his ask 2026-12-08, "sit perfectly in the
/// box corner"), then `out` further up and right (his ask: "a bit further up and right
/// (evenly)", away from the face's words).
pub fn corner(face: Rectangle, round: f32, out: f32) -> Point {
    let curve = round * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
    Point::new(face.x + face.width - curve + out, face.y + curve - out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_badge_sits_on_the_curve_at_45_degrees() {
        // The month's 18 square, corners 6: the curve's middle 1.76 in from top and right.
        let p = corner(Rectangle { x: 10.0, y: 20.0, width: 18.0, height: 18.0 }, 6.0, 0.0);
        let arc = Point::new(10.0 + 18.0 - 6.0, 20.0 + 6.0);
        assert!(((p.x - arc.x).hypot(p.y - arc.y) - 6.0).abs() < 1e-4);
        assert!(((p.x - 10.0 - 18.0) + (p.y - 20.0)).abs() < 1e-4, "as far from the right as from the top");
    }
}
