//! The shell's pop-up box, holding a `Body` (the Start menu, the notices; the bar's menu
//! and the side panel draw theirs in `popout.rs` since Caelestia Menus): a card that
//! floats `BAR_GAP` (niri's `gaps`) from the bar and the frame round the screen (niri's
//! struts, mp-wallpaper's frame: the shell places the surfaces at its inner line), so it
//! lines up with the windows (his asks 2026-11-19: at Noctalia's `floating_offset`, `GAP_2`, a
//! row of the window under it showed, "fix for the entirety", then the right side too,
//! "fix everywhere as well"), and slides in whole from behind its edge, nothing of it shown past that edge, and back
//! out, both on the rulebook's move (Caelestia's since 2026-11-21) (his asks 2026-11-09, Noctalia Look step 7:
//! "an animation where it slides into position. not a grow out", his picks "All of
//! them" and "From behind the bar"; "i also want the right side panel and start menu to
//! not be connected to the edges - but rather disconnected with gaps between"). The card
//! is `ground` with the popup shadow, its corners `ROUND_XL` (the Corner row), nothing
//! round it: the window wall and title strip it wore
//! since 2026-11-12 (Pop-up Title Strips) went in Search Look step 3 (his ask
//! 2026-11-20). It closes on a click off it, Esc, or its button. (The bar's own menu is
//! Caelestia's since Caelestia Menus step 1: `popout.rs`.)
//!
//! The Start menu
//! (`Edge::Bottom`): bottom middle, up from behind the screen's bottom edge. The notices
//! (`Edge::Corner`): top right, in from behind the right edge, as Noctalia's top-right
//! notices (`notification_toast.cpp` `FromRight`).

use std::any::Any;

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style;

const PAD: f32 = style::MENU_PAD;
/// How far a floating panel's shadow reaches past its card, as tiny-skia draws it
/// (`SHADOW_BLUR` round it, moved `SHADOW_DROP` down): its sides, above, below. The
/// surface holds the card and its shadow, as Noctalia's (`panel_surface::bleed`).
const REACH_X: f32 = style::SHADOW_BLUR;
const REACH_UP: f32 = style::SHADOW_BLUR - style::SHADOW_DROP;
const REACH_DOWN: f32 = style::SHADOW_BLUR + style::SHADOW_DROP;

/// The Start menu's surface for its tallest card: the card, its shadow's reach at the
/// sides and above, and `BAR_GAP` under it to the screen's bottom edge (the windows').
pub fn bottom_room(card: Size) -> Size {
    Size::new(card.width + 2.0 * REACH_X, card.height + REACH_UP + style::BAR_GAP)
}

/// The notices' surface for their card: its shadow's reach at its left and under it,
/// `BAR_GAP` to the screen's right edge and under the bar (the windows').
pub fn corner_room(card: Size) -> Size {
    Size::new(card.width + REACH_X + style::BAR_GAP, card.height + style::BAR_GAP + REACH_DOWN)
}

/// A box's card round content `inside` big (the notices', the Start menu's): its padding.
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
}

/// What a body did with an event.
pub enum Reply {
    None,
    /// A click it handled itself.
    Used,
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

/// Where a menu's card rests and the edge it slides in from behind.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    /// `BAR_GAP` over the screen's bottom edge in the surface's middle (the surface made
    /// for the tallest card, `bottom_room`), its height gliding with its bottom held. Up
    /// from behind the screen's bottom edge.
    Bottom,
    /// `BAR_GAP` under the bar and from the screen's right edge; the surface sized to the
    /// card by the menu (`MenuEvent::Size`, `corner_room`), since the notices change its
    /// height. In from behind the right edge.
    Corner,
}

pub struct Menu<'a, Message> {
    edge: Edge,
    /// What it holds: a place across the screen (unused here, 0; the bar's menu, `popout`,
    /// shares `Page`), and the body.
    pages: Vec<(f32, Box<dyn Page + 'a>)>,
    /// The menu showing, or the last one while the box closes.
    shown: usize,
    open: bool,
    r: f32,
    /// The card's colour (`ground`).
    ground: Color,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

impl<'a, Message> Menu<'a, Message> {
    pub fn new(pages: Vec<(f32, Box<dyn Page + 'a>)>, shown: usize, open: bool, r: f32, ground: Color, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        // A whole-pixel corner keeps every edge on the pixel grid (see `draw`).
        Self { edge: Edge::Bottom, pages, shown, open, r: r.round(), ground, on_event: Box::new(on_event) }
    }

    /// Up from behind the screen's bottom edge instead (the Start menu).
    pub fn at_bottom(self) -> Self {
        Self { edge: Edge::Bottom, ..self }
    }

    /// In from behind the right edge, under the bar, the surface sized to it (the notices).
    pub fn at_corner(self) -> Self {
        Self { edge: Edge::Corner, ..self }
    }

    /// Menu `i`'s card at rest in a surface `room` big: `BAR_GAP` from the bar and its edges.
    fn boxed(&self, s: &State, i: usize, room: Size) -> Rectangle {
        let size = s.sizes[i];
        let at = match self.edge {
            Edge::Bottom => Point::new(((room.width - size.width) / 2.0).round(), room.height - style::BAR_GAP - size.height),
            Edge::Corner => Point::new(room.width - style::BAR_GAP - size.width, style::BAR_GAP),
        };
        Rectangle::new(at, size)
    }

    /// Where the body's content starts in the surface: inside the card's padding.
    fn content_at(&self, card: Rectangle) -> Point {
        Point::new(card.x + PAD, card.y + PAD)
    }
}

struct State {
    now: Instant,
    pages: Vec<Box<dyn Any>>,
    /// Each menu's whole card, padding included.
    sizes: Vec<Size>,
    /// The menu drawn.
    shown: usize,
    /// The card's height, gliding as its content changes.
    h: Tween,
    /// 0 behind its edge .. 1 at rest.
    reveal: Tween,
    open: bool,
    over: bool,
    sent: (Option<Size>, Option<Rectangle>),
    closed: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for Menu<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let tween = |m| Tween::new(0.0, m);
        tree::State::new(State {
            now: Instant::now(),
            pages: self.pages.iter().map(|(_, page)| page.new_state()).collect(),
            sizes: Vec::new(),
            shown: self.shown,
            h: tween(motion::SPATIAL),
            reveal: tween(motion::SPATIAL),
            open: false,
            over: false,
            sent: (None, None),
            closed: false,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        let pad = PAD;
        // Whole pixels (see `draw`).
        s.sizes = self
            .pages
            .iter()
            .zip(&mut s.pages)
            .map(|((_, page), state)| {
                let inner = page.size(&mut **state);
                Size::new((inner.width + 2.0 * pad).ceil(), (inner.height + 2.0 * pad).ceil())
            })
            .collect();
        layout::Node::new(limits.max())
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        s.now = now;
        s.shown = self.shown;
        let room = layout.bounds().size();
        let target = self.boxed(s, self.shown, room);
        let from = self.content_at(target);
        if s.sent.1 != Some(target) {
            s.sent.1 = Some(target);
            shell.publish((self.on_event)(MenuEvent::Hit(vec![target])));
        }

        let open = self.open;
        if open && !s.open {
            // Opening: the card comes in at its full height.
            s.h.set(target.height);
        } else if open {
            s.h.go(target.height, now);
        }
        if open != s.open {
            // The slide, in and out on the rulebook's move.
            s.reveal.go(if open { 1.0 } else { 0.0 }, now);
        }
        s.open = open;
        s.closed &= !open;
        if self.edge == Edge::Corner {
            // The surface: grown at once, shrunk once the card's glide ends; held while
            // the card slides out (it keeps its height, its last notice gone).
            let extra = corner_room(Size::ZERO).height;
            let held = s.sent.0.map_or(0.0, |z| z.height - extra);
            let h = if s.h.moving(now) || !open { held.max(target.height) } else { target.height };
            let size = corner_room(Size::new(target.width, h));
            if s.sent.0 != Some(size) {
                s.sent.0 = Some(size);
                shell.publish((self.on_event)(MenuEvent::Size(size)));
            }
        }

        let o = layout.position();
        let on = |r: Rectangle| cursor.is_over(r + Vector::new(o.x, o.y));
        let busy = self.pages[s.shown].1.busy(&*s.pages[s.shown]);
        let over = busy || on(target);
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(MenuEvent::Hover(over)));
        }
        // The body hears it on the card (or held, wherever it is).
        let inside = busy || on(target);
        let at = cursor.position().filter(|_| inside).map(|p| Point::new(p.x - o.x - from.x, p.y - o.y - from.y));
        match self.pages[s.shown].1.update(&mut *s.pages[s.shown], event, at, now) {
            Reply::None => {}
            // A click it handled may change its size (a notice opened), and changes what
            // shows: drawn now, not at the next pointer move (iced redraws only on asking;
            // `invalidate_layout` just marks the layout stale).
            Reply::Used => {
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
            Reply::Pick(i) => {
                shell.publish((self.on_event)(MenuEvent::Pick(i)));
                shell.capture_event();
            }
            Reply::Close => {
                shell.publish((self.on_event)(MenuEvent::Dismiss));
                shell.capture_event();
            }
        }

        if !open && !s.reveal.moving(now) && !s.closed {
            s.closed = true;
            shell.publish((self.on_event)(MenuEvent::Closed));
        }
        let pages = self.pages.iter().zip(&s.pages).any(|((_, page), state)| page.moving(&**state, now));
        if pages || s.reveal.moving(now) || s.h.moving(now) {
            shell.request_redraw();
        } else if let Some(at) = self.pages[s.shown].1.wake(&*s.pages[s.shown], now).filter(|_| open) {
            shell.request_redraw_at(at);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let now = s.now;
        let reveal = s.reveal.value(now);
        if reveal <= 0.0 {
            return;
        }
        let o = Vector::new(layout.position().x, layout.position().y);
        let room = layout.bounds().size();
        // Whole pixels only: the CPU renderer redraws a drawn shape's exact bounds, so a
        // part-covered edge pixel would be left behind as a line. The card's height
        // glides as its insides change, a bottom one's bottom held.
        let full = self.boxed(s, s.shown, room);
        let h = s.h.value(now).round();
        let rest = Rectangle { y: if self.edge == Edge::Bottom { full.y + full.height - h } else { full.y }, height: h, ..full };
        // Out of sight behind its edge by its own size and the gap.
        let away = 1.0 - reveal;
        let slide = match self.edge {
            Edge::Bottom => Vector::new(0.0, (away * (h + style::BAR_GAP)).round()),
            Edge::Corner => Vector::new((away * (rest.width + style::BAR_GAP)).round(), 0.0),
        };
        let card = rest + slide;
        // The surfaces end at their edge.
        let shown = Rectangle { x: 0.0, y: 0.0, width: room.width, height: room.height } + o;
        renderer.with_layer(shown, |renderer| {
            let shadow = Shadow { color: Color { a: style::SHADOW_ALPHA, ..Color::BLACK }, offset: Vector::new(0.0, style::SHADOW_DROP), blur_radius: style::SHADOW_BLUR };
            renderer.fill_quad(renderer::Quad { bounds: card + o, border: border::rounded(self.r), shadow, ..Default::default() }, self.ground);
        });
        // The content at its full card's place, moving with the slide (a bottom card's
        // sits on its bottom edge as the card's top glides: Windows' `bottom: 0`), cut to
        // the card and to what shows: a layer of its own (an inner layer replaces the
        // outer clip rather than cutting it).
        let at = self.content_at(full + slide);
        let content = Rectangle { x: at.x, y: at.y, width: full.width - 2.0 * PAD, height: full.height - 2.0 * PAD } + o;
        let Some(clip) = shown.intersection(&(card + o)) else { return };
        renderer.with_layer(clip, |renderer| self.pages[s.shown].1.draw_in(&*s.pages[s.shown], renderer, content, clip, 1.0, now));
    }

    fn mouse_interaction(&self, tree: &Tree, _layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        if self.pages[s.shown].1.clickable(&*s.pages[s.shown]) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

impl<'a, Message: 'a> From<Menu<'a, Message>> for Element<'a, Message> {
    fn from(m: Menu<'a, Message>) -> Self {
        Element::new(m)
    }
}

/// A body as a widget of its own, for a box that holds widgets (the left panel's month,
/// `mp_ui::drawer`): as big as the body, on whole dots; the pointer from its top left
/// while over it; a pick sent as `on_pick` makes it.
pub struct Embed<'a, B, Message> {
    body: B,
    on_pick: Box<dyn Fn(usize) -> Message + 'a>,
}

pub fn embed<'a, B: Body, Message>(body: B, on_pick: impl Fn(usize) -> Message + 'a) -> Embed<'a, B, Message> {
    Embed { body, on_pick: Box::new(on_pick) }
}

/// What a panel keeps of a body's state as it shuts, read off the live surface by the
/// body's name (the side panel's page in `popout.rs`), so its next
/// open starts there: the reopen-as-shut rule for a part that draws its own state, as
/// `mp_ui::scroll::spots` is for lists. Read before the panel is dropped: a read runs
/// once the surfaces are built again, so one sent as it went finds nothing. None when
/// no body by that name and kind shows.
pub fn read<S: 'static, R: Clone + Send + 'static>(id: iced::widget::Id, keep: fn(&S) -> R) -> iced::Task<Option<R>> {
    iced::advanced::widget::operate(Read { id, keep, found: None })
}

struct Read<S, R> {
    id: iced::widget::Id,
    keep: fn(&S) -> R,
    found: Option<R>,
}

impl<S: 'static, R: Clone + Send> iced::advanced::widget::Operation<Option<R>> for Read<S, R> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Option<R>>)) {
        operate(self);
    }

    fn custom(&mut self, id: Option<&iced::widget::Id>, _: Rectangle, state: &mut dyn Any) {
        if id == Some(&self.id)
            && let Some(s) = state.downcast_ref::<S>()
        {
            self.found = Some((self.keep)(s));
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<R>> {
        iced::advanced::widget::operation::Outcome::Some(self.found.clone())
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
            Reply::None | Reply::Close => {}
        }
        if self.body.moving(&s.body, s.now) {
            shell.request_redraw();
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
        ButtonsState { hovered: None, held: None, patch: vec![Tween::new(0.0, motion::EFFECTS); n], corner: vec![Tween::new(style::ROUND_LARGER, motion::EFFECTS); n] }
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
                s.corner[over.unwrap_or_default()].go(style::ROUND_MEDIUM, now);
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => match s.held.take() {
                Some(i) => {
                    s.corner[i].go(style::ROUND_LARGER, now);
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
            renderer.fill_quad(renderer::Quad { bounds: b, border: round, ..Default::default() }, Color { a: alpha, ..self.colours.wash });
            let patch = s.patch[i].value(now).clamp(0.0, 1.0) * PATCH * alpha;
            if patch > 0.0 {
                renderer.fill_quad(renderer::Quad { bounds: b, border: round, ..Default::default() }, Color { a: patch, ..self.colours.ink });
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
