//! A panel card at the screen's edge (Apple Look step 11, his picks 2026-12-09: every
//! grow-out becomes a Mac card; Caelestia's melting drawers before, `blob` and its jelly):
//! the strip's music box, its left panel and its Start menu, each on the menu's card
//! (`drop::paint_card`: `surface_container`, corners 8, a 0.5 line at 6%, Apple's menu
//! shadow), lined up with the windows (`style::BAR_GAP` from the frame's room, pick 6).
//!
//! - By default, the music box: centred, `BAR_GAP` under the bar (level with the
//!   windows' tops, pick 5), sliding down from under the bar on `motion::SPATIAL` (his
//!   pick 2026-12-09 after his hand test, "everything slides"; shown at once before).
//! - `.left()`: the left panel: the room less `BAR_GAP` on its top, left and bottom,
//!   as wide as its content and `PAD`, sliding in whole from the screen's left edge on
//!   `motion::SPATIAL` (pick 1). `.full(true)`: it glides (`motion::SPATIAL`) to
//!   `left_full` and back on `.full(false)` (pick 10); the content is laid out at the size
//!   it is going to and rides the card's top; `Event::Sized` once it has got there, so the
//!   program can narrow its surface again after a shrink.
//! - `.bottom()`: the Start menu: centred, `BAR_GAP` over the room's bottom, sliding up
//!   from the screen's bottom edge the same way; its height glides (`motion::SPATIAL`,
//!   bottom held) when the content changes size (fewer matches).
//!
//! Each card takes the pointer only where it overlaps its own resting place, so an edge
//! strip it slides over keeps the pointer (the side panel's trap, `popout.rs`).
//!
//! Fast at every size (Fast Panel Motion, his pick 2026-11-26): the content and `.over`'s
//! menus are painted at rest onto a sheet of their own (`Renderer::with_sheet`) and the
//! card onto another, which niri places, so a slide paints nothing again; while the card's
//! size glides it shows as nine still pieces niri stretches (`drop::card_sheets`). A
//! motion out of nothing starts a picture late (`State::wait`), once its sheet is painted.
//!
//! The box tells where it takes the pointer (`Event::Hit`, its card, while open), so the
//! program lets the pointer through everywhere else.
//!
//! `.over(layer)`: a layer from the content's top left to the surface's far corner,
//! drawn over the content and never cut to the card, for menus taller than it (the music
//! box's main page is about 300 tall; a song's menu with your playlists runs longer).
//! Placed by the content's corner, so a menu set at a place in the content stays there
//! when the surface changes size.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay, renderer};
use iced::time::Instant;
use iced::{Element, Event as IcedEvent, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::colours::Colours;
use crate::drop::{self, card_room};
use crate::motion::{self, Tween};
use crate::shape::Frame;
use crate::style::{self, BAR_GAP, SPACE_200};

/// The gap from the card's edge to its content all round: Caelestia's dashboard's
/// `Tokens.padding.large` (his pick 2026-11-21), the bar menus' and the side panel's too.
pub const PAD: f32 = SPACE_200;

/// The music box's content width (Music Tab Redesign step 2): the shell's music box
/// lays its pages out this wide. Even, so the box sits on the same dot in a surface the
/// compositor centres and in one spanning the screen.
pub const MUSIC: f32 = 1440.0;

/// The drawer's sheets on its surface (`Renderer::with_sheet`), in the order they lie:
/// the card whole at rest, or its nine pieces while its size glides, then the content.
const CARD: u32 = 0;
const PIECES: u32 = 1;
const INSIDES: u32 = PIECES + drop::CARD_PIECES;

/// Which card it is.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    /// The music box, under the bar.
    Top,
    /// The left panel, out of the screen's left edge.
    Left,
    /// The Start menu, over the frame's bottom side.
    Bottom,
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    /// The pointer on the card or off it.
    Hover(bool),
    /// The part of the surface that should take the pointer.
    Hit(Rectangle),
    /// Shut and gone: the surface can go.
    Closed,
    /// `.full`'s glide is over: full size (true) or back in its column.
    Sized(bool),
}

pub struct Drawer<'a, Message> {
    content: Element<'a, Message>,
    /// Always there (a blank by default), so a menu coming or going never starts the
    /// content afresh (iced's `Tree::diff` by children).
    over: Element<'a, Message>,
    open: bool,
    /// The screen's size: the frame round it, and where the surface sits on it.
    screen: Size,
    colours: Colours,
    on_event: Box<dyn Fn(Event) -> Message + 'a>,
    edge: Edge,
    full: bool,
}

/// `content` on the music box's card, `open` or shutting, on a screen `screen` big.
pub fn drawer<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, open: bool, screen: Size, colours: Colours, on_event: impl Fn(Event) -> Message + 'a) -> Drawer<'a, Message> {
    Drawer { content: content.into(), over: iced::widget::space().into(), open, screen, colours, on_event: Box::new(on_event), edge: Edge::Top, full: false }
}

impl<'a, Message: 'a> Drawer<'a, Message> {
    /// A layer over the content, from its top left to the surface's far corner, not
    /// cut to the card: menus. Put a menu here, never in a `stack` over the drawer:
    /// iced's `Stack` tells a lower layer the pointer has gone while it is over an upper
    /// one, so the drawer would think the pointer left and shut (the left panel's task
    /// menu, 2026-11-22); this layer is judged with the uncovered pointer.
    pub fn over(mut self, layer: impl Into<Element<'a, Message>>) -> Self {
        self.over = layer.into();
        self
    }

    /// The left panel's card, sliding in from the screen's left edge (see the top).
    pub fn left(mut self) -> Self {
        self.edge = Edge::Left;
        self
    }

    /// The Start menu's card, over the frame's bottom side (see the top).
    pub fn bottom(mut self) -> Self {
        self.edge = Edge::Bottom;
        self
    }

    /// `.left()`'s card at full size (`left_full`), or back in its column (see the top).
    pub fn full(mut self, full: bool) -> Self {
        self.full = full;
        self
    }
}

/// The whole card round content this big: whole dots.
fn boxed(content: Size) -> Size {
    Size::new((content.width + 2.0 * PAD).ceil(), (content.height + 2.0 * PAD).ceil())
}

/// The left of a card `width` wide centred on a screen `across` wide, as the compositor
/// centres a surface (whole halves).
fn centred(across: f32, width: f32) -> f32 {
    (across / 2.0).floor() - (width / 2.0).floor()
}

/// Where the music box's card round `content` rests on a screen `width` wide: centred,
/// `BAR_GAP` under the bar.
pub fn rest(width: f32, content: Size) -> Rectangle {
    let size = boxed(content);
    Rectangle::new(Point::new(centred(width, size.width), style::BAR + BAR_GAP), size)
}

/// The surface the music box's card round `content` needs, down from the bar's edge: the
/// card and its shadow's reach, even across so the compositor centres it on whole dots.
pub fn room(content: Size) -> Size {
    let reach = card_room(rest(0.0, content));
    Size::new((reach.width / 2.0).ceil() * 2.0, (reach.y + reach.height - style::BAR).ceil())
}

/// Where the Start menu's card round `content` rests on a screen `screen` big: centred,
/// `BAR_GAP` over the room's bottom.
fn bottom_rest(screen: Size, content: Size) -> Rectangle {
    let (room, size) = (Frame::read(screen).room, boxed(content));
    Rectangle::new(Point::new(centred(screen.width, size.width), room.y + room.height - BAR_GAP - size.height), size)
}

/// The surface the Start menu's card round `content` needs on a screen `screen` big, up
/// from the screen's bottom edge: the card and its shadow's reach, even across.
pub fn bottom_room(content: Size, screen: Size) -> Size {
    let reach = card_room(bottom_rest(screen, content));
    Size::new((reach.width / 2.0).ceil() * 2.0, (screen.height - reach.y).ceil())
}

/// Where the left panel's card `width` wide rests: the room less `BAR_GAP` on its top,
/// left and bottom, lined up with the windows (the side panel's mirror, `popout`).
pub fn left_column(frame: &Frame, width: f32) -> Rectangle {
    let r = frame.room;
    Rectangle { x: r.x + BAR_GAP, y: r.y + BAR_GAP, width, height: (r.height - 2.0 * BAR_GAP).max(0.0) }
}

/// The left panel's card's width at full size: a set size, not a share of the screen
/// (his ask 2026-12-04: "on the 1080p monitor it'll take up a good portion of it, but on
/// the ultra wide, it won't take up as much"): the room of his 1920-wide screen less
/// `BAR_GAP` each side, so there it lines up with the windows (his pick 2026-12-09; 1864
/// with the old 48 gap).
const FULL_WIDTH: f32 = 1890.0;

/// Where the left panel's card rests at full size (`.full`): its column, `FULL_WIDTH`
/// across, or to `BAR_GAP` short of the room's right side on a narrower screen.
pub fn left_full(frame: &Frame) -> Rectangle {
    let column = left_column(frame, 0.0);
    Rectangle { width: (frame.room.width - 2.0 * BAR_GAP).clamp(0.0, FULL_WIDTH), ..column }
}

/// Where the left panel's content, and `.over`'s layer, start on its surface when its
/// card rests at `rest` (`left_column` or `left_full`): a menu set at the pointer is
/// placed from here.
pub fn left_corner(rest: Rectangle) -> Vector {
    Vector::new(rest.x + PAD, rest.y - style::BAR + PAD)
}

/// The surface a left card `width` wide needs, across from the screen's left edge: the
/// card and its shadow's reach, whole dots. Its height is the screen's under the bar.
pub fn left_room(width: f32, screen: Size) -> f32 {
    let reach = card_room(left_column(&Frame::read(screen), width));
    (reach.x + reach.width).ceil()
}

/// Each edge to its nearest whole dot.
fn round(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.round(), r.y.round());
    Rectangle { x, y, width: (r.x + r.width).round() - x, height: (r.y + r.height).round() - y }
}

/// Where a sheet's picture shows (`Renderer::with_sheet`'s place): of `sheet` (where its
/// insides rest), the part under `shown` once slid `slide`, on whole dots.
pub fn placed(sheet: Rectangle, shown: Rectangle, slide: Vector) -> Option<(Rectangle, Rectangle)> {
    let from = round((shown - slide).intersection(&sheet)?);
    Some((from, from + slide))
}

/// How far a card resting at `rest` moves to be out of sight on its surface `surface`
/// (both on the screen): past the surface edge it comes in from, its shadow too.
fn away(edge: Edge, rest: Rectangle, surface: Rectangle) -> Vector {
    let reach = card_room(rest);
    match edge {
        Edge::Top => Vector::new(0.0, surface.y - (reach.y + reach.height)),
        Edge::Left => Vector::new(surface.x - (reach.x + reach.width), 0.0),
        Edge::Bottom => Vector::new(0.0, surface.y + surface.height - reach.y),
    }
}

/// Out to whole dots.
fn whole(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.floor(), r.y.floor());
    Rectangle { x, y, width: (r.x + r.width).ceil() - x, height: (r.y + r.height).ceil() - y }
}

/// Where everything is this picture, on the screen.
#[derive(Clone, Copy)]
struct Look {
    /// The card; the content's move from where it was laid out (whole dots); the part of
    /// the card and its shadow shown, on the surface; the part that takes the pointer;
    /// whether anything moves, and whether the card's size glides.
    card: Rectangle,
    slide: Vector,
    shown: Option<Rectangle>,
    pointer: Option<Rectangle>,
    moving: bool,
    growing: bool,
}

struct State {
    frame: Frame,
    /// The card at rest on the screen (the music box under the bar, the left panel in its
    /// column or at full size, the Start menu over the bottom), and where the surface
    /// starts on it, across and down.
    rest: Rectangle,
    left: f32,
    top: f32,
    /// A glide of size (`.full`, the Start menu's new height): from where the card was to
    /// `rest` (0 .. 1); whether `Event::Sized` has gone for it.
    from: Rectangle,
    grow: Tween,
    full: bool,
    sized: bool,
    /// 0 gone .. 1 shown: the slide in from its edge.
    out: Tween,
    open: bool,
    look: Option<Look>,
    over: bool,
    hit: Option<Rectangle>,
    closed: bool,
    /// Pictures a motion waits before it starts: the first paints the content's sheet
    /// whole (the dearest picture), and a clock started before it would skip the
    /// motion's first steps.
    wait: u8,
}

impl State {
    /// Where the card rests this picture: on its way from `from` to `rest`.
    fn resting(&self, now: Instant) -> Rectangle {
        let t = self.grow.value(now);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let (a, b) = (self.from, self.rest);
        round(Rectangle { x: mix(a.x, b.x), y: mix(a.y, b.y), width: mix(a.width, b.width), height: mix(a.height, b.height) })
    }
}

impl<Message> Drawer<'_, Message> {
    /// The screen's size, or the surface's while it isn't known.
    fn screen_or(&self, room: Size) -> Size {
        Size::new(if self.screen.width > 0.0 { self.screen.width } else { room.width }, if self.screen.height > 0.0 { self.screen.height } else { room.height })
    }

    /// One picture: the card placed, the pointer's part sent.
    fn step(&self, s: &mut State, room: Size, now: Instant, shell: &mut Shell<'_, Message>) {
        s.wait = s.wait.saturating_sub(1);
        if self.open != s.open {
            s.open = self.open;
            if self.open && s.out.value(now) <= 0.0 && !s.out.moving(now) {
                s.wait = 1;
            }
        }
        if s.wait == 0 {
            let to = if s.open { 1.0 } else { 0.0 };
            // Every card slides (his pick 2026-12-09 after his hand test, over pick 1's
            // music box and Start menu shown at once).
            s.out.go(to, now);
            s.grow.go(1.0, now);
        }
        let out = s.out.value(now);
        let surface = Rectangle { x: s.left, y: s.top, width: room.width, height: room.height };
        let rest = s.resting(now);
        // The card slides past its surface's edge, its shadow with it.
        let away = away(self.edge, rest, surface);
        let off = Vector::new((away.x * (1.0 - out)).round(), (away.y * (1.0 - out)).round());
        let card = rest + off;
        let shown = card_room(card).intersection(&surface).filter(|_| out > 0.0);
        // A card takes the pointer only where it overlaps its resting place: the edge
        // strip it slides over keeps it (else the left panel shook in and out ~5 a second,
        // the side panel's find 2026-12-09).
        let pointer = card.intersection(&rest).filter(|_| out > 0.0);
        let (growing, moving) = (s.grow.moving(now), s.out.moving(now) || s.grow.moving(now));
        // The content, laid out where the card is going, rides its top left.
        let slide = Vector::new(off.x + rest.x - s.rest.x, off.y + rest.y - s.rest.y);
        s.look = Some(Look { card, slide, shown, pointer, moving, growing });

        // The part that takes the pointer: the card, while open.
        let zone = pointer.filter(|_| self.open).map_or(Rectangle::default(), |r| whole(r) + Vector::new(-s.left, -s.top));
        if s.hit != Some(zone) {
            s.hit = Some(zone);
            shell.publish((self.on_event)(Event::Hit(zone)));
        }

        if !s.sized && s.wait == 0 && !s.grow.moving(now) {
            s.sized = true;
            shell.publish((self.on_event)(Event::Sized(s.full)));
        }
        s.closed &= self.open;
        if !self.open && out <= 0.0 && !s.out.moving(now) && !s.closed {
            s.closed = true;
            shell.publish((self.on_event)(Event::Closed));
        }
        if moving || s.wait > 0 {
            shell.request_redraw();
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Drawer<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            frame: Frame::read(self.screen),
            rest: Rectangle::default(),
            left: 0.0,
            top: style::BAR,
            from: Rectangle::default(),
            grow: Tween::new(1.0, motion::SPATIAL),
            full: self.full,
            sized: true,
            out: Tween::new(0.0, motion::SPATIAL),
            open: false,
            look: None,
            over: false,
            hit: None,
            closed: false,
            wait: 0,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.over)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.content, &self.over]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let room = limits.max();
        let frame = tree.state.downcast_ref::<State>().frame;
        let column = left_column(&frame, 0.0);
        let full = left_full(&frame);
        let inner = match self.edge {
            Edge::Top | Edge::Bottom => Size::new(room.width - 2.0 * PAD, room.height - 2.0 * PAD),
            Edge::Left if self.full => Size::new(full.width - 2.0 * PAD, full.height - 2.0 * PAD),
            Edge::Left => Size::new(room.width - column.x - 2.0 * PAD, column.height - 2.0 * PAD),
        };
        let inner = Size::new(inner.width.max(0.0), inner.height.max(0.0));
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, inner));
        let screen = self.screen_or(room);
        let s = tree.state.downcast_mut::<State>();
        let (rest, glides) = match self.edge {
            Edge::Top => {
                s.left = centred(screen.width, room.width);
                s.top = style::BAR;
                (rest(screen.width, content.size()), false)
            }
            // A new height (fewer matches) glides there.
            Edge::Bottom => {
                s.left = centred(screen.width, room.width);
                s.top = screen.height - room.height;
                (bottom_rest(screen, content.size()), true)
            }
            // A change of size glides there.
            Edge::Left => {
                s.left = 0.0;
                s.top = style::BAR;
                let rest = if self.full { full } else { Rectangle { width: (content.size().width + 2.0 * PAD).ceil(), ..column } };
                let glides = self.full != s.full;
                s.full = self.full;
                (rest, glides)
            }
        };
        // From wherever the card is now; the first layout has nowhere to come from.
        if glides && rest != s.rest && s.rest != Rectangle::default() {
            s.from = s.resting(Instant::now());
            s.grow = Tween::new(0.0, motion::SPATIAL);
            s.wait = 2;
            s.sized = false;
        }
        s.rest = rest;
        let corner = match self.edge {
            Edge::Top | Edge::Bottom => Point::new(s.rest.x - s.left + PAD, s.rest.y - s.top + PAD),
            Edge::Left => Point::ORIGIN + left_corner(s.rest),
        };
        let rest = Size::new((room.width - corner.x).max(0.0), (room.height - corner.y).max(0.0));
        let over = self.over.as_widget_mut().layout(&mut tree.children[1], renderer, &layout::Limits::new(Size::ZERO, rest));
        layout::Node::with_children(room, vec![content.move_to(corner), over.move_to(corner)])
    }

    fn update(&mut self, tree: &mut Tree, event: &IcedEvent, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        if let IcedEvent::Window(window::Event::RedrawRequested(now)) = event {
            self.step(s, layout.bounds().size(), *now, shell);
        }
        let o = Vector::new(layout.position().x - s.left, layout.position().y - s.top);
        let over = self.open && s.look.and_then(|l| l.pointer).is_some_and(|r| cursor.is_over(r + o));
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(Event::Hover(over)));
        }

        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        // The layer over the content hears the pointer first, as a stack's top layer
        // does (iced's `Stack::update`): a press it takes stops there, and where it
        // shows something the content below is not under the pointer.
        self.over.as_widget_mut().update(&mut tree.children[1], event, over, cursor, renderer, clipboard, shell, viewport);
        if shell.is_event_captured() {
            return;
        }
        let cursor = match self.over.as_widget().mouse_interaction(&tree.children[1], over, cursor, viewport, renderer) {
            mouse::Interaction::None => cursor,
            _ => cursor.levitate(),
        };
        self.content.as_widget_mut().update(&mut tree.children[0], event, child, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let Some(look) = s.look else { return };
        // Shut and still: nothing to show or keep painted.
        if !self.open && !look.moving {
            return;
        }
        let all = layout.bounds();
        let o = Vector::new(all.x - s.left, all.y - s.top);
        // The card: painted once where it rests and placed by niri; while its size glides,
        // painted at the size it is going to and shown as nine pieces stretched to now's.
        if let Some(shown) = look.shown {
            if look.growing {
                drop::card_sheets(renderer, PIECES, s.rest + o, look.card + o, shown + o, &self.colours);
            } else {
                let rest = card_room(s.rest) + o;
                let slide = Vector::new(look.card.x - s.rest.x, look.card.y - s.rest.y);
                renderer.with_sheet(CARD, rest, placed(rest, shown + o, slide), |r| drop::paint_card(r, s.rest + o, &self.colours));
            }
        }
        // The content and the menus over it, at rest on their sheet from the content's
        // top left to the surface's far corner. niri moves it on whole dots and cuts it to
        // the card while it moves (at rest all of it, for menus past the card); while
        // nothing shows it stays painted, unseen (`State::wait`).
        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        let corner = child.bounds().position();
        let sheet = Rectangle::new(corner, Size::new((all.x + all.width - corner.x).max(0.0), (all.y + all.height - corner.y).max(0.0)));
        let place = look.shown.and_then(|shown| placed(sheet, if look.moving { look.card.intersection(&shown).unwrap_or_default() + o } else { sheet + look.slide }, look.slide));
        renderer.with_sheet(INSIDES, sheet, place, |renderer| {
            self.content.as_widget().draw(&tree.children[0], renderer, theme, style, child, cursor, &sheet);
            renderer.with_layer(sheet, |renderer| self.over.as_widget().draw(&tree.children[1], renderer, theme, style, over, cursor, &sheet));
        });
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        let on_over = self.over.as_widget().mouse_interaction(&tree.children[1], over, cursor, viewport, renderer);
        if on_over != mouse::Interaction::None {
            return on_over;
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], child, cursor, viewport, renderer)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        self.content.as_widget_mut().operate(&mut tree.children[0], child, renderer, operation);
        self.over.as_widget_mut().operate(&mut tree.children[1], over, renderer, operation);
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let child = layout.children().next().expect("content");
        self.content.as_widget_mut().overlay(&mut tree.children[0], child, renderer, viewport, translation)
    }
}

impl<'a, Message: 'a> From<Drawer<'a, Message>> for Element<'a, Message> {
    fn from(d: Drawer<'a, Message>) -> Self {
        Element::new(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        let screen = Size::new(1920.0, 1080.0);
        Frame { room: Rectangle { x: 8.0, y: style::BAR, width: screen.width - 16.0, height: screen.height - style::BAR - 8.0 }, screen }
    }

    #[test]
    fn the_left_panel_lines_up_with_the_windows() {
        let f = frame();
        let card = left_column(&f, 430.0);
        assert_eq!((card.x, card.y, card.y + card.height), (f.room.x + BAR_GAP, f.room.y + BAR_GAP, f.room.y + f.room.height - BAR_GAP));
        // At full size on his 1920-wide screen it fills the room less the windows' gap.
        let full = left_full(&f);
        assert_eq!((full.x, full.y, full.height), (card.x, card.y, card.height));
        assert_eq!(full.x + full.width, f.room.x + f.room.width - BAR_GAP);
        // On a wider one it keeps its set width.
        let wide = Frame { room: Rectangle { width: 3424.0, ..f.room }, screen: Size::new(3440.0, 1440.0) };
        assert_eq!(left_full(&wide).width, FULL_WIDTH);
    }

    #[test]
    fn the_music_box_hangs_a_windows_gap_under_the_bar() {
        let content = Size::new(MUSIC, 308.0);
        let card = rest(1920.0, content);
        assert_eq!((card.y, card.width), (style::BAR + BAR_GAP, MUSIC + 2.0 * PAD));
        assert_eq!(card.x + card.width / 2.0, 960.0);
        // Its surface holds the card and its shadow from the bar's edge down.
        let need = room(content);
        let reach = card_room(card);
        assert!(need.width >= reach.width && style::BAR + need.height >= reach.y + reach.height);
    }

    #[test]
    fn every_card_slides_out_of_sight() {
        let f = frame();
        let music = rest(1920.0, Size::new(MUSIC, 308.0));
        let start = Rectangle::new(Point::new(700.0, 400.0), Size::new(520.0, 600.0));
        let bar_down = Rectangle { y: style::BAR, height: f.screen.height - style::BAR, ..Rectangle::with_size(f.screen) };
        let cards = [(Edge::Top, music, bar_down), (Edge::Left, left_column(&f, 430.0), bar_down), (Edge::Bottom, start, Rectangle { y: 350.0, height: f.screen.height - 350.0, ..bar_down })];
        for (edge, rest, surface) in cards {
            assert!(card_room(rest + away(edge, rest, surface)).intersection(&surface).is_none());
        }
    }

    #[test]
    fn a_slide_moves_the_picture_on_whole_dots() {
        let sheet = Rectangle::new(Point::new(15.0, 55.0), Size::new(430.0, 900.0));
        let (from, to) = placed(sheet, sheet + Vector::new(-200.0, 0.0), Vector::new(-200.0, 0.0)).expect("shown");
        assert_eq!((from, to.x), (sheet, sheet.x - 200.0));
        // Half off the screen's edge: only what shows.
        let (from, to) = placed(sheet, Rectangle { x: 0.0, ..sheet }, Vector::new(-300.0, 0.0)).expect("shown");
        assert_eq!((from.x, from.width, to.x), (300.0, 145.0, 0.0));
    }
}
