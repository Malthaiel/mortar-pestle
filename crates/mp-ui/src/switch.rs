//! The on / off switch and the tick box: Material's Switch and Checkbox since Material Look
//! step 14 (his picks 2026-12-03, off a compare page: Google's plain switch, Google's
//! checkbox; before, Caelestia's `StyledSwitch.qml` and a round tick).
//!
//! The switch (`SwitchTokens`, Compose's `Switch.kt` at the Material Sheet's pinned commit):
//! a track 52 x 32, fully round, `primary` while on, `surface_container_highest` with a 2
//! `outline` line while off; the handle's middle 16 in from the end it rests on, 16 round
//! while off (`outline`), 24 while on (`on_primary`), 28 while held, sliding and growing on
//! fast-spatial (Compose's `animationSpec`); the colours change at once (Compose animates
//! none). The handle takes the tokens' hover and held colours, which Compose's code leaves
//! out (`on_surface_variant` off, `primary_container` on): the tokens win where the two
//! differ. No state layer circle round the handle (his call 2026-12-03, after seeing
//! Material's 40 one: "remove that"); the tick box keeps its. No pictures in the handle
//! (his pick: the plain one).
//!
//! Its owner keeps it, tells it what is on, hovered and pressed (`set`), and draws it
//! where it laid it out (`draw`): a strip menu's page draws itself. In an element tree
//! `toggle` is the widget round it.

use iced::advanced::image::{self as picture, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion::{self, Tween};
use crate::style::{HOVER, PRESS};

/// The track (`SwitchTokens.TrackWidth` / `TrackHeight`).
pub fn size() -> Size {
    Size::new(52.0, 32.0)
}

/// The track's line while off (`TrackOutlineWidth`).
const LINE: f32 = 2.0;
/// The handle off, on and held (`UnselectedHandleWidth`, `SelectedHandleWidth`,
/// `PressedHandleWidth`).
const OFF: f32 = 16.0;
const ON: f32 = 24.0;
const HELD: f32 = 28.0;
/// Material's state layer round a tick box (`CheckboxTokens.StateLayerSize`).
const LAYER: f32 = 40.0;

pub struct Switch {
    /// What it was last told.
    on: bool,
    lit: bool,
    /// The handle's middle from the track's left, and its side.
    middle: Tween,
    side: Tween,
}

impl Switch {
    pub fn new(on: bool) -> Self {
        Self {
            on,
            lit: false,
            middle: Tween::new(Self::middle(on), motion::SPATIAL_FAST),
            side: Tween::new(Self::side(on, false), motion::SPATIAL_FAST),
        }
    }

    /// The handle's middle: half the track's height in from the end it rests on.
    fn middle(on: bool) -> f32 {
        let s = size();
        if on { s.width - s.height / 2.0 } else { s.height / 2.0 }
    }

    fn side(on: bool, pressed: bool) -> f32 {
        if pressed {
            HELD
        } else if on {
            ON
        } else {
            OFF
        }
    }

    /// What is on, and whether the pointer is on it and holds it down.
    pub fn set(&mut self, on: bool, hovered: bool, pressed: bool, now: Instant) {
        (self.on, self.lit) = (on, hovered || pressed);
        self.middle.go(Self::middle(on), now);
        self.side.go(Self::side(on, pressed), now);
    }

    pub fn moving(&self, now: Instant) -> bool {
        [self.middle, self.side].iter().any(|t| t.moving(now))
    }

    /// The handle's box with the track's top left at `at`, on whole pixels.
    fn handle(&self, at: Point, now: Instant) -> Rectangle {
        let side = self.side.value(now).round();
        let middle = Point::new(at.x + self.middle.value(now), at.y + size().height / 2.0);
        Rectangle::new(Point::new((middle.x - side / 2.0).round(), (middle.y - side / 2.0).round()), Size::new(side, side))
    }

    /// Drawn with its top left at `at`, faded by `alpha`.
    pub fn draw(&self, renderer: &mut Renderer, at: Point, c: &Colours, alpha: f32, now: Instant) {
        let shade = |colour: Color| Color { a: colour.a * alpha, ..colour };
        let size = size();
        let round = border::rounded(size.height / 2.0);
        let track = Rectangle::new(at, size);
        let (face, line) = if self.on { (c.primary, round) } else { (c.surface_container_highest, round.width(LINE).color(shade(c.outline))) };
        renderer.fill_quad(renderer::Quad { bounds: track, border: line, ..Default::default() }, shade(face));

        let handle = self.handle(at, now);
        let colour = match (self.on, self.lit) {
            (true, false) => c.on_primary,
            (true, true) => c.primary_container,
            (false, false) => c.outline,
            (false, true) => c.on_surface_variant,
        };
        renderer.fill_quad(renderer::Quad { bounds: handle, border: border::rounded(handle.width / 2.0), ..Default::default() }, shade(colour));
    }
}

/// The state layer's circle round `middle`.
fn layer_quad(middle: Point) -> renderer::Quad {
    let bounds = Rectangle::new(middle - Vector::new(LAYER / 2.0, LAYER / 2.0), Size::new(LAYER, LAYER));
    renderer::Quad { bounds, border: border::rounded(LAYER / 2.0), ..Default::default() }
}

/// The tick box's side (`CheckboxTokens.ContainerSize`).
pub const TICK: f32 = 18.0;
/// Its corners (`CheckboxTokens.ContainerShape`).
const TICK_CORNER: f32 = 2.0;
/// Its line while not ticked (`UnselectedOutlineWidth`).
const TICK_LINE: f32 = 2.0;

/// Material's checkbox (`CheckboxTokens`, his pick 2026-12-03 over the round tick): a
/// box `TICK` square, corners 2; not ticked a 2 line, `on_surface_variant` (`on_surface`
/// pointed at or held); ticked `primary` with `check` in `on_primary` at its size. With
/// `on`, pressable as a switch (sent on a release over it) and Material's 40 state layer
/// round it while pointed at or held (the calendar's tasks); `None` only shows (Notes'
/// page). Its colour changes at once and the check shows whole: Compose eases the face and
/// draws the check in, not copied (the check is Boxicons', a picture, not a line).
pub fn tick<'a, M: Clone + 'a>(done: bool, check: &Pair, on: Option<M>, c: &Colours) -> Element<'a, M> {
    Element::new(Tick { done, check: check.tinted(TICK as u32, c.on_primary), on, colours: *c })
}

struct Tick<M> {
    done: bool,
    check: picture::Handle,
    on: Option<M>,
    colours: Colours,
}

#[derive(Default)]
struct Held {
    over: bool,
    pressed: bool,
}

impl<M> Tick<M> {
    /// The pointer within the state layer's circle (the box's press room).
    fn over(&self, bounds: Rectangle, cursor: mouse::Cursor) -> bool {
        self.on.is_some() && cursor.position().is_some_and(|p| p.distance(bounds.center()) <= LAYER / 2.0)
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
        let layer = if s.pressed { PRESS } else if s.over { HOVER } else { 0.0 };
        if layer > 0.0 {
            renderer.fill_quad(layer_quad(b.center()), Color { a: layer, ..c.on_surface });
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
    fn the_handle_rests_16_in_and_grows_on_and_held() {
        let at = Point::ORIGIN;
        let now = Instant::now();
        let mut s = Switch::new(false);
        assert_eq!(s.handle(at, now), Rectangle::new(Point::new(8.0, 8.0), Size::new(OFF, OFF)));
        s.set(true, false, false, now);
        let later = now + Duration::from_secs(2);
        assert_eq!(s.handle(at, later), Rectangle::new(Point::new(24.0, 4.0), Size::new(ON, ON)));
        s.set(true, true, true, later);
        assert_eq!(s.handle(at, later + Duration::from_secs(2)), Rectangle::new(Point::new(22.0, 2.0), Size::new(HELD, HELD)));
    }
}
