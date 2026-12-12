//! The shell's menu bodies: what a hand-drawn box holds (`Body`), drawn by the bar's
//! menu, the side panel and the notices (`popout.rs`, each on the menu's card since
//! Apple Look step 11) or set among widgets (`Embed`: the left panel's month, and since
//! Caelestia Menus step 5 the Start menu inside `mp_ui::drawer`'s box out of the frame's
//! bottom). The floating card that slid in from behind the screen's bottom edge (the
//! Start menu's till 2026-12-07) is gone with its last user.

use std::any::Any;

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style;

const PAD: f32 = style::MENU_PAD;
/// A card round content `inside` big (the Start menu's, on its grow-out box): its padding.
pub fn card(inside: Size) -> Size {
    Size::new(inside.width + 2.0 * PAD, inside.height + 2.0 * PAD)
}

/// What a menu holds. It sizes itself, answers the pointer and draws inside the
/// card; the menu slides and clips it.
pub trait Body {
    type State: 'static;
    fn state(&self) -> Self::State;
    /// The content's size, inside the box's padding.
    fn size(&self, state: &mut Self::State) -> Size;
    /// Told the height it has, before `size` and each picture (the side panel's column,
    /// as tall as the room it is in); a body that sizes itself ignores it.
    fn fit(&self, _state: &mut Self::State, _height: f32) {}
    /// `at`: the pointer from the content's top left, while it is over the box.
    fn update(&self, state: &mut Self::State, event: &Event, at: Option<Point>, now: Instant) -> Reply;
    fn draw(&self, state: &Self::State, renderer: &mut Renderer, content: Rectangle, alpha: f32, now: Instant);
    /// `draw`, told the box's shown part (the layer the menu clips to): a body that
    /// clips parts of its own (a notice card) cuts them to it, since an inner layer
    /// replaces the outer clip rather than cutting it.
    fn draw_in(&self, state: &Self::State, renderer: &mut Renderer, content: Rectangle, _clip: Rectangle, alpha: f32, now: Instant) {
        self.draw(state, renderer, content, alpha, now)
    }
    fn moving(&self, state: &Self::State, now: Instant) -> bool;
    /// Whether the pointer is on something that takes a click.
    fn clickable(&self, state: &Self::State) -> bool;
    /// Held (a slider dragged): the box stays open and keeps the pointer, wherever
    /// it goes (Windows' `busy()` close check).
    fn busy(&self, _state: &Self::State) -> bool {
        false
    }
    /// When it next needs drawing though nothing moves (a song's clock ticking).
    fn wake(&self, _state: &Self::State, _now: Instant) -> Option<Instant> {
        None
    }
    /// Drawn by someone else: the sheet paints no card or box for it (`Bare`).
    fn bare(&self) -> bool {
        false
    }
}

/// A page of a size only, its card and rows `mp_ui::drop::layer`'s on the sheet's top
/// layer (`Popout::over`): the bar's window menu (Apple Look step 19), `drop`'s real rows
/// in a bar menu's place, the size the card `drop` paints less the sheet's inset, so the
/// sheet's room, hit region and click-off match it.
pub struct Bare(pub Size);

impl Body for Bare {
    type State = ();
    fn state(&self) {}
    fn size(&self, _: &mut ()) -> Size {
        self.0
    }
    fn update(&self, _: &mut (), _: &Event, _: Option<Point>, _: Instant) -> Reply {
        Reply::None
    }
    fn draw(&self, _: &(), _: &mut Renderer, _: Rectangle, _: f32, _: Instant) {}
    fn moving(&self, _: &(), _: Instant) -> bool {
        false
    }
    fn clickable(&self, _: &()) -> bool {
        false
    }
    fn bare(&self) -> bool {
        true
    }
}

/// What a body did with an event.
pub enum Reply {
    None,
    /// A click it handled itself.
    Used,
    /// Nothing taken, but its look changed without moving (a hover patch at once): iced
    /// draws only on asking, so `None` would leave it unseen until the next picture.
    Redraw,
    /// Row `n` picked.
    Pick(usize),
    /// Asked to close (Esc).
    Close,
}

/// A `Body` with its state boxed, so one menu holds bodies of different kinds.
pub trait Page {
    fn new_state(&self) -> Box<dyn Any>;
    fn size(&self, state: &mut dyn Any) -> Size;
    fn fit(&self, state: &mut dyn Any, height: f32);
    fn update(&self, state: &mut dyn Any, event: &Event, at: Option<Point>, now: Instant) -> Reply;
    fn draw_in(&self, state: &dyn Any, renderer: &mut Renderer, content: Rectangle, clip: Rectangle, alpha: f32, now: Instant);
    fn moving(&self, state: &dyn Any, now: Instant) -> bool;
    fn clickable(&self, state: &dyn Any) -> bool;
    fn busy(&self, state: &dyn Any) -> bool;
    fn wake(&self, state: &dyn Any, now: Instant) -> Option<Instant>;
    fn bare(&self) -> bool;
}

impl<B: Body> Page for B {
    fn new_state(&self) -> Box<dyn Any> {
        Box::new(self.state())
    }
    fn size(&self, s: &mut dyn Any) -> Size {
        Body::size(self, s.downcast_mut().unwrap())
    }
    fn fit(&self, s: &mut dyn Any, height: f32) {
        Body::fit(self, s.downcast_mut().unwrap(), height)
    }
    fn update(&self, s: &mut dyn Any, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        Body::update(self, s.downcast_mut().unwrap(), event, at, now)
    }
    fn draw_in(&self, s: &dyn Any, renderer: &mut Renderer, content: Rectangle, clip: Rectangle, alpha: f32, now: Instant) {
        Body::draw_in(self, s.downcast_ref().unwrap(), renderer, content, clip, alpha, now)
    }
    fn moving(&self, s: &dyn Any, now: Instant) -> bool {
        Body::moving(self, s.downcast_ref().unwrap(), now)
    }
    fn clickable(&self, s: &dyn Any) -> bool {
        Body::clickable(self, s.downcast_ref().unwrap())
    }
    fn busy(&self, s: &dyn Any) -> bool {
        Body::busy(self, s.downcast_ref().unwrap())
    }
    fn wake(&self, s: &dyn Any, now: Instant) -> Option<Instant> {
        Body::wake(self, s.downcast_ref().unwrap(), now)
    }
    fn bare(&self) -> bool {
        Body::bare(self)
    }
}

#[derive(Debug, Clone)]
pub enum MenuEvent {
    Hover(bool),
    Pick(usize),
    /// The body asked to close (`Reply::Close`).
    Dismiss,
    /// The surface size the menu needs.
    Size(Size),
    /// The parts of the surface that take the mouse: each shown menu's box (the bar's
    /// menu and the side panel share one, `popout.rs`).
    Hit(Vec<Rectangle>),
    /// The side panel set off out of the frame (true) or back into it (false), read from
    /// its own slide (`popout.rs`): the bar and its menu hold it out, never bring it back.
    Out(bool),
    Closed,
}

/// A body as a widget of its own, for a box that holds widgets (the left panel's month,
/// `mp_ui::drawer`): as big as the body, on whole dots; the pointer from its top left
/// while over it; a pick sent as `on_pick` makes it, and its asking to close (Esc) as
/// `.closes`'s message.
pub struct Embed<'a, B, Message> {
    body: B,
    on_pick: Box<dyn Fn(usize) -> Message + 'a>,
    on_close: Option<Box<dyn Fn() -> Message + 'a>>,
}

pub fn embed<'a, B: Body, Message>(body: B, on_pick: impl Fn(usize) -> Message + 'a) -> Embed<'a, B, Message> {
    Embed { body, on_pick: Box::new(on_pick), on_close: None }
}

impl<'a, B, Message> Embed<'a, B, Message> {
    /// The body's `Reply::Close` (Esc, the keyboard gone elsewhere) sent as this.
    pub fn closes(mut self, message: impl Fn() -> Message + 'a) -> Self {
        self.on_close = Some(Box::new(message));
        self
    }
}

/// The body's state and the time of the last picture.
struct Held<S> {
    body: S,
    now: Instant,
}

impl<B: Body, Message> Widget<Message, Theme, Renderer> for Embed<'_, B, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Held<B::State>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Held { body: self.body.state(), now: Instant::now() })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(self.body.size(&mut tree.state.downcast_mut::<Held<B::State>>().body))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<Held<B::State>>();
        s.now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let b = layout.bounds();
        let at = cursor.position().filter(|p| b.contains(*p)).map(|p| Point::new(p.x - b.x.round(), p.y - b.y.round()));
        match self.body.update(&mut s.body, event, at, s.now) {
            Reply::Used => {
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
            Reply::Pick(i) => {
                shell.publish((self.on_pick)(i));
                shell.capture_event();
            }
            Reply::Redraw => shell.request_redraw(),
            Reply::Close => {
                if let Some(close) = &self.on_close {
                    shell.publish(close());
                    shell.capture_event();
                }
            }
            Reply::None => {}
        }
        if self.body.moving(&s.body, s.now) {
            shell.request_redraw();
        } else if let Some(at) = self.body.wake(&s.body, s.now) {
            shell.request_redraw_at(at);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<Held<B::State>>();
        let b = layout.bounds();
        self.body.draw(&s.body, renderer, Rectangle { x: b.x.round(), y: b.y.round(), ..b }, 1.0, s.now);
    }

    fn mouse_interaction(&self, tree: &Tree, _layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if self.body.clickable(&tree.state.downcast_ref::<Held<B::State>>().body) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

impl<'a, B: Body + 'a, Message: 'a> From<Embed<'a, B, Message>> for Element<'a, Message> {
    fn from(e: Embed<'a, B, Message>) -> Self {
        Element::new(e)
    }
}

/// The power menu's buttons (his ask 2026-11-21): Caelestia's session buttons
/// (caelestia-dots/shell @0e6da61 `modules/session/Content.qml` `SessionButton`, a
/// column of 80 squares there) side by side, pictures only (`style::ICON_XL`, drawn 33
/// across as Caelestia's), filling the bar menu's width so the menu lines up with the
/// side panel. On the menu's `ground` card, so each is a `wash` square (his pick: card
/// kept; Caelestia's are `ground` straight on the panel), `PANEL_PAD` apart, the card's
/// own padding, so every gap runs even (and the squares fall on whole dots). Corners 20
/// (`largeIncreased`), 12 while held (`medium`), easing on DefaultEffects (`ButtonBase`'s
/// `radiusAnim`); under the pointer a faint patch of the picture's colour (`StateLayer`:
/// `onSurface` at 8%, his pick over its focused look); a button acts once let go over
/// it, so dragging off lets it be (`onClicked`).
pub struct Buttons {
    pub pictures: Vec<image::Handle>,
    pub colours: Colours,
}

/// Caelestia's `StateLayer` under the pointer.
const PATCH: f32 = 0.08;

pub struct ButtonsState {
    hovered: Option<usize>,
    held: Option<usize>,
    /// Each button's patch (0..1) and corner.
    patch: Vec<Tween>,
    corner: Vec<Tween>,
}

impl Buttons {
    /// A button's side: the width shared out, gaps taken off.
    fn side(&self) -> f32 {
        let n = self.pictures.len() as f32;
        ((crate::audio::WIDTH - (n - 1.0) * style::PANEL_PAD) / n).floor()
    }

    /// Button `i`, from the content's top left.
    fn button(&self, i: usize) -> Rectangle {
        let side = self.side();
        Rectangle { x: i as f32 * (side + style::PANEL_PAD), y: 0.0, width: side, height: side }
    }
}

impl Body for Buttons {
    type State = ButtonsState;

    fn state(&self) -> ButtonsState {
        let n = self.pictures.len();
        ButtonsState { hovered: None, held: None, patch: vec![Tween::new(0.0, motion::EFFECTS); n], corner: vec![Tween::new(style::CORNER_LARGE_INCREASED, motion::EFFECTS); n] }
    }

    fn size(&self, _: &mut ButtonsState) -> Size {
        let n = self.pictures.len() as f32;
        Size::new(n * self.side() + (n - 1.0) * style::PANEL_PAD, self.side())
    }

    fn update(&self, s: &mut ButtonsState, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        let over = at.and_then(|p| (0..self.pictures.len()).find(|&i| self.button(i).contains(p)));
        if over != s.hovered {
            if let Some(i) = s.hovered {
                s.patch[i].go(0.0, now);
            }
            if let Some(i) = over {
                s.patch[i].go(1.0, now);
            }
            s.hovered = over;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over.is_some() => {
                s.held = over;
                s.corner[over.unwrap_or_default()].go(style::CORNER_MEDIUM, now);
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => match s.held.take() {
                Some(i) => {
                    s.corner[i].go(style::CORNER_LARGE_INCREASED, now);
                    if over == Some(i) { Reply::Pick(i) } else { Reply::Used }
                }
                None => Reply::None,
            },
            _ => Reply::None,
        }
    }

    fn draw(&self, s: &ButtonsState, renderer: &mut Renderer, c: Rectangle, alpha: f32, now: Instant) {
        let full = Rectangle { x: c.x - PAD, y: c.y - PAD, width: c.width + 2.0 * PAD, height: c.height + 2.0 * PAD };
        let side = style::ICON_XL as f32;
        for (i, picture) in self.pictures.iter().enumerate() {
            let b = self.button(i) + Vector::new(c.x, c.y);
            let round = border::rounded(s.corner[i].value(now).max(0.0));
            renderer.fill_quad(renderer::Quad { bounds: b, border: round, ..Default::default() }, Color { a: alpha, ..self.colours.secondary_container });
            let patch = s.patch[i].value(now).clamp(0.0, 1.0) * PATCH * alpha;
            if patch > 0.0 {
                renderer.fill_quad(renderer::Quad { bounds: b, border: round, ..Default::default() }, Color { a: patch, ..self.colours.on_surface });
            }
            let spot = Rectangle { x: (b.center_x() - side / 2.0).round(), y: (b.center_y() - side / 2.0).round(), width: side, height: side };
            renderer.draw_image(image::Image { opacity: alpha, ..image::Image::new(picture.clone()) }, spot, full);
        }
    }

    fn moving(&self, s: &ButtonsState, now: Instant) -> bool {
        s.patch.iter().chain(&s.corner).any(|t| t.moving(now))
    }

    fn clickable(&self, s: &ButtonsState) -> bool {
        s.hovered.is_some()
    }

    /// Held: the menu stays and keeps the pointer till let go.
    fn busy(&self, s: &ButtonsState) -> bool {
        s.held.is_some()
    }
}
