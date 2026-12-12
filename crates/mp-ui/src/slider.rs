//! The slider: Apple's since Apple Look step 4 (his pick 2026-12-09; the Apple Sheet's
//! `Slider` rows; macOS 27's since steps 15 and 17): 24 tall, a track 4 tall through its
//! middle (the kit's 6-tall `Track` frame draws its line 1 in), round-ended, Apple's label
//! grey at the kit's 10% (`_Track Unfilled`); the played part `primary` from the start to
//! the knob's middle; a white 20 x 16 capsule knob with the kit's one shadow (`_Knob`), its
//! middle running from its own half in at each end (the knob stays inside the track's
//! ends, as macOS's does). No hover or held look (Apple's has none). Material's slider (See-Through
//! Windows plan, 2026-12-03) is in git history before this.
//!
//! A press jumps the knob there; it follows the held pointer, each move sent. No keys,
//! nothing sent on letting go (add it with its first user). As wide as its room: the
//! caller sets the width.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector};

use crate::colours::{Colours, apple};
use crate::paint;
use crate::style::apple::size;

/// The slider's height and its knob: the macOS 27 kit's Medium slider (Apple Look step 15:
/// 24 tall, a 20 x 16 knob, round-ended; macOS 15's 20 and a round 20 before).
pub const TALL: f32 = size::HEIGHT;
const KNOB: f32 = size::SLIDER_KNOB_WIDE;
const KNOB_TALL: f32 = size::SLIDER_KNOB_TALL;
/// The track's height and corners (`Track Filled` 4, round-ended) and its strength over
/// Apple's label grey (`_Track Unfilled` Idle, 10%).
const TRACK: f32 = 4.0;
const TRACK_CORNER: f32 = 2.0;
const TRACK_STRENGTH: f32 = 0.10;
/// The knob's one shadow (`_Knob`, Style=Non-Ticked): down, soft, black's strength.
const KNOB_SHADOW: (f32, f32, f32) = (0.5, 6.0, 0.12);
/// Material's progress bar's inside corners (`progress`; its rows read it here, from
/// when this was Material's slider).
pub const INSIDE: f32 = 2.0;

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

/// The knob's middle's run inside `b`: half a knob in at each side.
fn run(b: Rectangle) -> (f32, f32) {
    (b.x + KNOB / 2.0, (b.width - KNOB).max(0.0))
}

/// The value under `x`.
fn value_at(b: Rectangle, x: f32) -> f32 {
    let (start, width) = run(b);
    ((x - start) / width.max(1.0)).clamp(0.0, 1.0)
}

/// What is drawn at `value` in `b`, on whole pixels: the track, the played part (none at
/// the start) and the knob.
struct Pieces {
    track: Rectangle,
    played: Option<Rectangle>,
    knob: Rectangle,
}

fn pieces(b: Rectangle, value: f32) -> Pieces {
    let (start, width) = run(b);
    let middle = (start + width * value.clamp(0.0, 1.0)).round();
    let y = (b.center_y() - TRACK / 2.0).round();
    let track = Rectangle::new(Point::new(b.x, y), Size::new(b.width, TRACK));
    let played = (middle > b.x).then(|| Rectangle::new(Point::new(b.x, y), Size::new(middle - b.x, TRACK)));
    let knob = Rectangle::new(Point::new(middle - KNOB / 2.0, (b.center_y() - KNOB_TALL / 2.0).round()), Size::new(KNOB, KNOB_TALL));
    Pieces { track, played, knob }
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

    fn draw(&self, _: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let c = &self.colours;
        let p = pieces(layout.bounds(), self.value);
        renderer.fill_quad(paint::quad(p.track, TRACK_CORNER), c.grey(apple::LABEL * TRACK_STRENGTH));
        if let Some(r) = p.played {
            renderer.fill_quad(paint::quad(r, TRACK_CORNER), c.primary);
        }
        let (down, blur, strength) = KNOB_SHADOW;
        let mut knob = paint::quad(p.knob, KNOB_TALL / 2.0);
        knob.shadow = Shadow { color: Color::BLACK.scale_alpha(strength), offset: Vector::new(0.0, down), blur_radius: blur };
        renderer.fill_quad(knob, Color::WHITE);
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
    fn the_knob_stays_inside_and_the_played_part_reaches_its_middle() {
        // The knob's middle runs 10..230; at a half it is at 120.
        let p = pieces(B, 0.5);
        assert_eq!(p.knob, Rectangle::new(Point::new(110.0, (TALL - KNOB_TALL) / 2.0), Size::new(KNOB, KNOB_TALL)));
        assert_eq!(p.track, Rectangle::new(Point::new(0.0, (TALL - TRACK) / 2.0), Size::new(240.0, TRACK)));
        assert_eq!(p.played, Some(Rectangle::new(Point::new(0.0, (TALL - TRACK) / 2.0), Size::new(120.0, TRACK))));
        assert_eq!((pieces(B, 0.0).knob.x, pieces(B, 1.0).knob.x + KNOB), (0.0, 240.0));
        assert_eq!(value_at(B, -5.0), 0.0);
        assert_eq!(value_at(B, 120.0), 0.5);
    }
}
