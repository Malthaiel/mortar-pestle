//! Apple's progress bar (the Apple Sheet's `Linear - Determinate`, Size=Medium; Apple Look
//! step 12, his pick 2026-12-09: every user at once; macOS 27's at step 17): the track, the
//! whole bar, in Apple's label grey at the kit's 10% (`_Tracks - Unfilled`: 8.5%, see-through,
//! so it takes the tint of what it sits on), the part done `primary` over its start, both
//! round as given, and a 0.5 line just inside the whole bar over both (`Track - Stroke`:
//! white 4% dark, black 7% light). Material's linear bar (a gap between the parts, a stop dot)
//! is in git history before this. Moved here from the calendar with its second user
//! (Scribe plan step 3, 2026-12-05): the calendar's event happening now (`parts` + `draw`
//! in its own block shape), a running Scribe job and Files' copies (`bar`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Renderer as _, mouse, renderer};
use iced::border::Radius;
use iced::{Element, Length, Rectangle, Renderer, Size, Theme};

use crate::colours::{Colours, apple};
use crate::paint;

/// `bar`'s height: the macOS 27 kit's bar at Medium, 10 (Apple Look step 15; macOS 15's 6 before).
pub const THICK: f32 = 10.0;

/// A bar's faces with their corners: the whole track, the part done over its start, and
/// the part not yet done (uncovered track: where words on the bar take the track's ink).
pub struct Parts {
    pub track: (Rectangle, Radius),
    pub done: Option<(Rectangle, Radius)>,
    pub rest: Option<(Rectangle, Radius)>,
}

/// `r` with `share` (0 to 1) of it done, `radius` its corners (the painter keeps a corner
/// to half a narrow part's width). The split sits on a whole dot; a part with no room left
/// out.
pub fn parts(r: Rectangle, radius: Radius, share: f32) -> Parts {
    let at = (r.x + r.width * share.clamp(0.0, 1.0)).round().clamp(r.x, r.x + r.width);
    let done = (at > r.x).then(|| (Rectangle { width: at - r.x, ..r }, radius));
    let rest = (at < r.x + r.width).then(|| (Rectangle { x: at, width: r.x + r.width - at, ..r }, radius));
    Parts { track: (r, radius), done, rest }
}

/// The track's strength over Apple's label grey (the kit's `_Tracks - Unfilled` at 10%).
const TRACK: f32 = 0.10;
/// The line inside the bar: its width and strength (`Track - Stroke`), light and dark.
const STROKE: f32 = 0.5;
const STROKE_LIGHT: f32 = 0.07;
const STROKE_DARK: f32 = 0.04;

/// Paints `p`: the track, the part done over it, then the line round the whole bar.
pub fn draw(renderer: &mut Renderer, p: &Parts, c: &Colours) {
    renderer.fill_quad(paint::quad(p.track.0, p.track.1), c.grey(apple::LABEL * TRACK));
    if let Some((r, radius)) = p.done {
        renderer.fill_quad(paint::quad(r, radius), c.primary);
    }
    let ink = c.grey(if c.dark { STROKE_DARK } else { STROKE_LIGHT });
    let mut line = paint::quad(p.track.0, p.track.1);
    line.border = line.border.width(STROKE).color(ink);
    renderer.fill_quad(line, iced::Color::TRANSPARENT);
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
    use iced::Point;

    #[test]
    fn a_bar_splits_at_its_share() {
        let r = Rectangle::new(Point::new(10.0, 0.0), Size::new(200.0, THICK));
        let round = Radius::from(THICK / 2.0);
        let half = parts(r, round, 0.5);
        let (done, rest) = (half.done.unwrap(), half.rest.unwrap());
        // The parts meet with no gap; the track is the whole bar under both.
        assert_eq!((done.0.x, done.0.width, rest.0.x, rest.0.width), (10.0, 100.0, 110.0, 100.0));
        assert_eq!(half.track.0, r);
        assert_eq!((done.1.top_left, done.1.top_right), (THICK / 2.0, THICK / 2.0), "the part done is round at its end");
        // Nothing done: no done part, the rest the whole bar; all done: no rest.
        let none = parts(r, round, 0.0);
        assert!(none.done.is_none() && none.rest.is_some_and(|t| t.0 == r));
        let all = parts(r, round, 1.0);
        assert!(all.rest.is_none() && all.done.is_some_and(|d| d.0 == r));
        // Past either end stays on the bar.
        assert!(parts(r, round, 2.0).done.is_some_and(|d| d.0 == r));
    }
}
