//! Material's slider (See-Through Windows plan step 1, his pick 2026-12-03 off a compare
//! page: "01 Google's, as Material draws it"). Numbers from `SliderTokens` (41.1.19) and
//! Compose's `Slider.kt` at the Material Sheet's pinned commit:
//!
//! - the track 16 tall (`InactiveTrackHeight`), round at its outer ends, 2 round at the ends
//!   beside the handle (`TrackInsideCornerSize`); it starts half a handle in at each side
//!   (Compose's layout: `trackOffsetX = thumbWidth / 2`);
//! - the handle 4 wide, 44 tall, fully round, `primary` (`HandleWidth` / `HandleHeight`);
//!   2 wide while held (`PressedHandleWidth`: Compose's `ThumbContent` halves it at once,
//!   no motion); unchanged under the pointer (`HoverHandleWidth`);
//! - a gap of 6 each side of the handle (`ActiveHandleLeadingSpace`): the track stops half a
//!   resting handle + 6 from its middle, held or not (Compose measures the thumb's box);
//! - the played part `primary`, the rest `secondary_container`, a dot of 4 at the rest's far
//!   end, 8 (its corner) in, `on_secondary_container` (`StopIndicatorSize` /
//!   `StopIndicatorColor`). A piece shorter than its round end is left out (Compose's
//!   thresholds).
//!
//! A press jumps the handle there; it follows the held pointer, each move sent. No value
//! bubble (Compose draws none unless asked), no keys, nothing sent on letting go (Compose's
//! `onValueChangeFinished`: add it with its first user). As wide as its room: the caller
//! sets the width.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::border::Radius;
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::colours::Colours;
use crate::paint;

/// The handle (`HandleWidth`, `HandleHeight`, `PressedHandleWidth`): also the slider's
/// height.
const HANDLE: f32 = 4.0;
pub const TALL: f32 = 44.0;
const HELD: f32 = 2.0;
/// The track's height, the gap each side of the handle, the corners beside it, the dot.
/// `INSIDE` is also the inside corners of the calendar's event-as-progress-bar (Material's
/// progress bar is fully round at 4 thick: 2).
const TRACK: f32 = 16.0;
const GAP: f32 = 6.0;
pub const INSIDE: f32 = 2.0;
const DOT: f32 = 4.0;

/// A slider showing `value` (0 to 1): `moved` with each new value while held.
pub fn slider<'a, M: 'a>(value: f32, c: &Colours, moved: impl Fn(f32) -> M + 'a) -> Element<'a, M> {
    Element::new(Slider { value, colours: *c, moved: Box::new(moved) })
}

struct Slider<'a, M> {
    value: f32,
    colours: Colours,
    moved: Box<dyn Fn(f32) -> M + 'a>,
}

/// Pressed and not yet let go.
#[derive(Default)]
struct Held(bool);

/// The track's run inside `b`: half a handle in at each side.
fn run(b: Rectangle) -> (f32, f32) {
    (b.x + HANDLE / 2.0, (b.width - HANDLE).max(0.0))
}

/// The value under `x`.
fn value_at(b: Rectangle, x: f32) -> f32 {
    let (start, width) = run(b);
    ((x - start) / width.max(1.0)).clamp(0.0, 1.0)
}

/// What is drawn at `value` in `b`, on whole pixels: the played part, the rest, the dot's
/// box and the handle.
struct Pieces {
    played: Option<Rectangle>,
    rest: Option<Rectangle>,
    dot: Option<Rectangle>,
    handle: Rectangle,
}

fn pieces(b: Rectangle, value: f32, held: bool) -> Pieces {
    let (start, width) = run(b);
    let end = start + width;
    let round = TRACK / 2.0;
    let y = (b.center_y() - TRACK / 2.0).round();
    let middle = (start + width * value.clamp(0.0, 1.0)).round();
    let gap = HANDLE / 2.0 + GAP;
    let played = (middle - gap - start > round).then(|| Rectangle::new(Point::new(start, y), Size::new(middle - gap - start, TRACK)));
    let rest = (middle < end - gap - round).then(|| Rectangle::new(Point::new(middle + gap, y), Size::new(end - middle - gap, TRACK)));
    let dot = rest.map(|_| Rectangle::new(Point::new(end - round - DOT / 2.0, (b.center_y() - DOT / 2.0).round()), Size::new(DOT, DOT)));
    let side = if held { HELD } else { HANDLE };
    let handle = Rectangle::new(Point::new(middle - side / 2.0, (b.center_y() - TALL / 2.0).round()), Size::new(side, TALL));
    Pieces { played, rest, dot, handle }
}

impl<M> Widget<M, Theme, Renderer> for Slider<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Held>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Held::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(TALL))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fixed(TALL), Size::ZERO))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let held = &mut tree.state.downcast_mut::<Held>().0;
        let b = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(b) {
                    *held = true;
                    shell.publish((self.moved)(value_at(b, p.x)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if *held => shell.publish((self.moved)(value_at(b, position.x))),
            // The release is left to others too (a taken one starves the widgets after).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if *held => {
                *held = false;
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let c = &self.colours;
        let p = pieces(layout.bounds(), self.value, tree.state.downcast_ref::<Held>().0);
        let (round, inside) = (TRACK / 2.0, INSIDE);
        if let Some(r) = p.played {
            renderer.fill_quad(paint::quad(r, Radius { top_left: round, top_right: inside, bottom_right: inside, bottom_left: round }), c.primary);
        }
        if let Some(r) = p.rest {
            renderer.fill_quad(paint::quad(r, Radius { top_left: inside, top_right: round, bottom_right: round, bottom_left: inside }), c.secondary_container);
        }
        if let Some(r) = p.dot {
            renderer.fill_quad(paint::quad(r, DOT / 2.0), c.on_secondary_container);
        }
        renderer.fill_quad(paint::quad(p.handle, p.handle.width / 2.0), c.primary);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        if tree.state.downcast_ref::<Held>().0 || cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Rectangle = Rectangle { x: 0.0, y: 0.0, width: 240.0, height: TALL };

    #[test]
    fn the_track_parts_8_from_the_handle_and_ends_round() {
        // The run is 2..238; at a half the handle's middle is at 120.
        let p = pieces(B, 0.5, false);
        assert_eq!(p.handle, Rectangle::new(Point::new(118.0, 0.0), Size::new(4.0, TALL)));
        assert_eq!(p.played, Some(Rectangle::new(Point::new(2.0, 14.0), Size::new(110.0, TRACK))));
        assert_eq!(p.rest, Some(Rectangle::new(Point::new(128.0, 14.0), Size::new(110.0, TRACK))));
        assert_eq!(p.dot, Some(Rectangle::new(Point::new(228.0, 20.0), Size::new(DOT, DOT))));
        // Held: the handle halves, the gap stays.
        let held = pieces(B, 0.5, true);
        assert_eq!((held.handle.x, held.handle.width, held.rest), (119.0, HELD, p.rest));
    }

    #[test]
    fn a_piece_shorter_than_its_round_end_goes() {
        let full = pieces(B, 1.0, false);
        assert!(full.rest.is_none() && full.dot.is_none() && full.played.is_some());
        let empty = pieces(B, 0.0, false);
        assert!(empty.played.is_none() && empty.rest.is_some());
        assert_eq!(value_at(B, -5.0), 0.0);
        assert_eq!(value_at(B, 120.0), 0.5);
    }
}
