//! Material's linear progress indicator (`LinearProgressIndicatorTokens`, the Material
//! Sheet's Progress indicators row), flat (Expressive's wavy one is not built): the part
//! done `primary`, `GAP` (`TrackActiveSpace`), the rest `secondary_container` with the
//! `primary` stop dot `STOP` (`StopSize`) in from its end, the corners where the two parts
//! meet `slider::INSIDE`. Nothing done: the rest fills it all, round at both ends. Moved
//! here from the calendar with its second user (Scribe plan step 3, 2026-12-05): the
//! calendar's event happening now (`parts` + `draw` in its own block shape) and a running
//! Scribe job (`bar`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Renderer as _, mouse, renderer};
use iced::border::Radius;
use iced::{Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::colours::Colours;
use crate::paint;
use crate::slider::INSIDE;
use crate::style::SPACE_50;

/// `TrackThickness`: `bar`'s height.
pub const THICK: f32 = 4.0;
/// `TrackActiveSpace`, between the part done and the rest.
pub const GAP: f32 = SPACE_50;
/// `StopSize`: the stop dot, as far in from the rest's end as it is wide.
pub const STOP: f32 = 4.0;

/// A bar's faces: the part done and the rest with their corners, the stop dot.
pub struct Parts {
    pub done: Option<(Rectangle, Radius)>,
    pub rest: Option<(Rectangle, Radius)>,
    pub stop: Option<Rectangle>,
}

/// `r` with `share` (0 to 1) of it done, `radius` its outer corners. The split sits on a
/// whole dot; a part with no room left out, the other then the whole bar.
pub fn parts(r: Rectangle, radius: Radius, share: f32) -> Parts {
    let at = (r.x + r.width * share.clamp(0.0, 1.0)).round();
    let half = GAP / 2.0;
    let (done, rest) = if at - half <= r.x {
        (None, Some(r))
    } else if at + half >= r.x + r.width {
        (Some(r), None)
    } else {
        (Some(Rectangle { width: at - half - r.x, ..r }), Some(Rectangle { x: at + half, width: r.x + r.width - at - half, ..r }))
    };
    let stop = rest.filter(|t| t.width > 3.0 * STOP).map(|t| Rectangle::new(Point::new(t.x + t.width - 2.0 * STOP, (r.y + (r.height - STOP) / 2.0).round()), Size::new(STOP, STOP)));
    Parts {
        done: done.map(|d| (d, if rest.is_some() { Radius { top_right: INSIDE, bottom_right: INSIDE, ..radius } } else { radius })),
        rest: rest.map(|t| (t, if done.is_some() { Radius { top_left: INSIDE, bottom_left: INSIDE, ..radius } } else { radius })),
        stop,
    }
}

/// Paints `p`.
pub fn draw(renderer: &mut Renderer, p: &Parts, c: &Colours) {
    if let Some((r, radius)) = p.done {
        renderer.fill_quad(paint::quad(r, radius), c.primary);
    }
    if let Some((r, radius)) = p.rest {
        renderer.fill_quad(paint::quad(r, radius), c.secondary_container);
    }
    if let Some(r) = p.stop {
        renderer.fill_quad(paint::quad(r, STOP / 2.0), c.primary);
    }
}

/// A bar `THICK` tall, fully round, as wide as its room, `share` (0 to 1) of it done.
pub fn bar<'a, M: 'a>(share: f32, c: &Colours) -> Element<'a, M> {
    Element::new(Bar { share, colours: *c })
}

struct Bar {
    share: f32,
    colours: Colours,
}

impl<M> Widget<M, Theme, Renderer> for Bar {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(THICK))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fixed(THICK), Size::ZERO))
    }

    fn draw(&self, _: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        draw(renderer, &parts(layout.bounds(), Radius::from(THICK / 2.0), self.share), &self.colours);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_splits_at_its_share() {
        let r = Rectangle::new(Point::new(10.0, 0.0), Size::new(200.0, THICK));
        let round = Radius::from(THICK / 2.0);
        let half = parts(r, round, 0.5);
        let (done, rest) = (half.done.unwrap(), half.rest.unwrap());
        assert_eq!((done.0.x, done.0.width, rest.0.x, rest.0.width), (10.0, 98.0, 112.0, 98.0), "GAP between the parts");
        assert_eq!((done.1.top_left, done.1.top_right, rest.1.top_left, rest.1.top_right), (2.0, INSIDE, INSIDE, 2.0));
        assert_eq!(half.stop.map(|s| s.x + s.width), Some(210.0 - STOP));
        // Nothing done: the rest is the whole bar, round at both ends; all done: no rest.
        let none = parts(r, round, 0.0);
        assert!(none.done.is_none() && none.rest.is_some_and(|t| t.0 == r && t.1.top_left == 2.0));
        let all = parts(r, round, 1.0);
        assert!(all.rest.is_none() && all.stop.is_none() && all.done.is_some_and(|d| d.0 == r && d.1.top_right == 2.0));
    }
}
