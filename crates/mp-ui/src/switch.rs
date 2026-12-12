//! The on / off switch and the tick box. The switch is Apple's since Apple Look step 4
//! (his pick 2026-12-09; the Apple Sheet's `Controls/Switch` rows): a track 26 x 15,
//! fully round, `primary` while on, Apple's primary fill (`colours::apple::FILL_PRIMARY`)
//! while off; a white knob 13 round, 1 in from the end it rests on, sliding on
//! `SPATIAL_FAST` (Search's settle, as Search's own switch); the kit's two knob shadows.
//! Not drawn: the track's inner shadows and the knob's 0.5 line at 2% (under a dot, unseen
//! at 1x); no hover or held look (Apple's has none). The knob stays white in dark mode as
//! macOS's do (the kit draws only light ones). Material's switch (52 x 32, Material Look
//! step 14) is in git history before this.
//!
//! The tick box is still Material's Checkbox (Material Look step 14, his pick
//! 2026-12-03; no state layer circle, his call that day): its Apple step is its own.
//!
//! Its owner keeps the switch, tells it what is on (`set`), and draws it where it laid it
//! out (`draw`): a strip menu's page draws itself. In an element tree `toggle` is the
//! widget round it.

use iced::advanced::image::{self as picture, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector, border, window};

use crate::colours::{Colours, apple};
use crate::icon::Pair;
use crate::motion::{self, Tween};
use crate::style::apple::size;

/// The track (`Controls/Switch/On`: 26 x 15).
pub fn size() -> Size {
    Size::new(26.0, 15.0)
}

/// The knob's side and its room from the track's edge (`knob` 13 at 1, 1).
const KNOB: f32 = 13.0;
const KNOB_IN: f32 = 1.0;
/// A tick box's press room, a circle round it: Material's state layer's size
/// (`CheckboxTokens.StateLayerSize`), not drawn (his call 2026-12-03).
const LAYER: f32 = 40.0;

/// Apple's knob shadows (`Controls/Switch/Off` `Knob`; the slider's has its own since step 17): the
/// offset down, the blur and black's strength, each its own.
pub(crate) const KNOB_SHADOWS: [(f32, f32, f32); 2] = [(1.0, 0.75, 0.05), (0.25, 0.25, 0.15)];

/// A white knob `b` round, with `KNOB_SHADOWS`, faded by `alpha`.
pub(crate) fn knob(renderer: &mut Renderer, b: Rectangle, alpha: f32) {
    lifted(renderer, b, b.width.min(b.height) / 2.0, Color::WHITE, alpha);
}

/// A `face` box `b` with corners `radius` and `KNOB_SHADOWS`, faded by `alpha`: drawn once
/// per shadow (a quad takes one), the face over itself (the knobs; the segmented
/// control's slip, `bar`; a self-drawn push button, `ask::paint_choice`; the strip's
/// notices' corner X). Apple's lifted plain control.
pub fn lifted(renderer: &mut Renderer, b: Rectangle, radius: f32, face: Color, alpha: f32) {
    for (y, blur, strength) in KNOB_SHADOWS {
        let shadow = Shadow { color: Color::BLACK.scale_alpha(strength * alpha), offset: Vector::new(0.0, y), blur_radius: blur };
        renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(radius), shadow, ..Default::default() }, face.scale_alpha(alpha));
    }
}

pub struct Switch {
    /// What it was last told.
    on: bool,
    /// The knob's left from the track's left.
    left: Tween,
}

impl Switch {
    pub fn new(on: bool) -> Self {
        Self { on, left: Tween::new(Self::left(on), motion::SPATIAL_FAST) }
    }

    /// The knob's left: 1 in from the end it rests on.
    fn left(on: bool) -> f32 {
        if on { size().width - KNOB_IN - KNOB } else { KNOB_IN }
    }

    /// What is on. The pointer's hover and hold change nothing (Apple's switch has no
    /// look for them); kept in the call for its callers' shape.
    pub fn set(&mut self, on: bool, _hovered: bool, _pressed: bool, now: Instant) {
        self.on = on;
        self.left.go(Self::left(on), now);
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.left.moving(now)
    }

    /// The knob's box with the track's top left at `at`, on whole pixels.
    fn knob(&self, at: Point, now: Instant) -> Rectangle {
        Rectangle::new(Point::new((at.x + self.left.value(now)).round(), (at.y + KNOB_IN).round()), Size::new(KNOB, KNOB))
    }

    /// Drawn with its top left at `at`, faded by `alpha`.
    pub fn draw(&self, renderer: &mut Renderer, at: Point, c: &Colours, alpha: f32, now: Instant) {
        let size = size();
        let face = if self.on { c.primary } else { c.grey(apple::FILL_PRIMARY) };
        renderer.fill_quad(renderer::Quad { bounds: Rectangle::new(at, size), border: border::rounded(size.height / 2.0), ..Default::default() }, face.scale_alpha(alpha));
        knob(renderer, self.knob(at, now), alpha);
    }
}

/// The tick box's side and corners: the macOS 27 kit's `Checkboxes/Width` and `Radius`
/// (Apple Look step 15; Material's 18 and 2 before), its colours still Material's.
pub const TICK: f32 = size::CHECK;
const TICK_CORNER: f32 = size::CHECK_RADIUS;
/// Its line while not ticked (`UnselectedOutlineWidth`).
const TICK_LINE: f32 = 2.0;

/// Material's checkbox (`CheckboxTokens`, his pick 2026-12-03 over the round tick): a
/// box `TICK` square, corners 2; not ticked a 2 line, `on_surface_variant` (`on_surface`
/// pointed at or held); ticked `primary` with `check` in `on_primary` at its size. With
/// `on`, pressable as a switch (sent on a release over it) anywhere in the 40 circle
/// round it, no patch drawn there (the calendar's tasks); `None` only shows (a page's
/// details). Its colour changes at once and the check shows whole: Compose eases the face
/// and draws the check in, not copied (the check is Boxicons', a picture, not a line).
pub fn tick<'a, M: Clone + 'a>(done: bool, check: &Pair, on: Option<M>, c: &Colours) -> Element<'a, M> {
    tick_room(done, check, on, c, LAYER)
}

/// `tick` pressable in a circle `room` across, where its rows stand closer than 40 and
/// the circles would meet (one press flipping two): a page's list items, 26.4 apart.
pub fn tick_room<'a, M: Clone + 'a>(done: bool, check: &Pair, on: Option<M>, c: &Colours, room: f32) -> Element<'a, M> {
    Element::new(Tick { done, check: check.tinted(TICK as u32, c.on_primary), on, colours: *c, room })
}

struct Tick<M> {
    done: bool,
    check: picture::Handle,
    on: Option<M>,
    colours: Colours,
    room: f32,
}

#[derive(Default)]
struct Held {
    over: bool,
    pressed: bool,
}

impl<M> Tick<M> {
    /// The pointer within the box's press room, a circle `room` across.
    fn over(&self, bounds: Rectangle, cursor: mouse::Cursor) -> bool {
        self.on.is_some() && cursor.position().is_some_and(|p| p.distance(bounds.center()) <= self.room / 2.0)
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Tick<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Held>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Held::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(TICK), Length::Fixed(TICK))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, TICK, TICK)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _viewport: &Rectangle) {
        let Some(on) = &self.on else { return };
        let s = tree.state.downcast_mut::<Held>();
        let over = self.over(layout.bounds(), cursor);
        let was = (s.over, s.pressed);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.pressed = true;
                shell.capture_event();
            }
            // The release is left to others (a taken one starves the widgets after).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.pressed => {
                s.pressed = false;
                if over {
                    shell.publish(on.clone());
                }
            }
            _ => {}
        }
        s.over = over;
        if (s.over, s.pressed) != was {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<Held>();
        let (b, c) = (layout.bounds(), &self.colours);
        let lit = s.over || s.pressed;
        if self.done {
            renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(TICK_CORNER), ..Default::default() }, c.primary);
            renderer.draw_image(picture::Image::new(self.check.clone()), b, b);
        } else {
            let line = if lit { c.on_surface } else { c.on_surface_variant };
            renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(TICK_CORNER).width(TICK_LINE).color(line), ..Default::default() }, Color::TRANSPARENT);
        }
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if self.over(layout.bounds(), cursor) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

/// The switch as a widget: `on` drawn, `flip` sent on a release over it after a press
/// on it (the Bluetooth box's rule).
pub fn toggle<'a, Message: Clone + 'a>(on: bool, c: &Colours, flip: Message) -> Element<'a, Message> {
    Element::new(Toggle { on, colours: *c, flip })
}

struct Toggle<Message> {
    on: bool,
    colours: Colours,
    flip: Message,
}

struct State {
    switch: Switch,
    pressed: bool,
    now: Instant,
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Toggle<Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { switch: Switch::new(self.on), pressed: false, now: Instant::now() })
    }

    fn size(&self) -> Size<Length> {
        let s = size();
        Size::new(Length::Fixed(s.width), Length::Fixed(s.height))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = size();
        layout::atomic(limits, s.width, s.height)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        s.now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.pressed = true;
                shell.capture_event();
            }
            // The release is left to others (a taken one starves the widgets after).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.pressed => {
                s.pressed = false;
                if over {
                    shell.publish(self.flip.clone());
                }
            }
            _ => {}
        }
        s.switch.set(self.on, over, s.pressed && over, s.now);
        if s.switch.moving(s.now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        s.switch.draw(renderer, layout.bounds().position(), &self.colours, 1.0, s.now);
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_knob_rests_1_in_and_slides_across() {
        let at = Point::ORIGIN;
        let now = Instant::now();
        let mut s = Switch::new(false);
        assert_eq!(s.knob(at, now), Rectangle::new(Point::new(1.0, 1.0), Size::new(KNOB, KNOB)));
        s.set(true, true, true, now);
        assert!(s.moving(now));
        assert_eq!(s.knob(at, now + Duration::from_secs(2)), Rectangle::new(Point::new(12.0, 1.0), Size::new(KNOB, KNOB)));
    }
}
