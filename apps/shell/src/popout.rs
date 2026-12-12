//! The top bar's menus, the right side panel, the notices' pop-ups and the tools: one sheet
//! per screen (Apple Look step 11, his picks 2026-12-09: every grow-out menu becomes a Mac
//! menu card; Caelestia's melting blobs before). Each part is its own card on the menu's
//! card (`mp_ui::drop::paint_card`: `surface_container`, corners 8, a 0.5 line at 6%,
//! Apple's menu shadow), lined up with the windows, `style::BAR_GAP` under the bar:
//! - A bar menu (the clock, the bell, Bluetooth, the speaker, power) hangs `BAR_GAP` under
//!   the bar, its left edge on its button's (a Mac's menu bar extra: the HIG's
//!   `menu-bar-extras@2x.png`, measured), pushed back in at the room's edge less `BAR_GAP`
//!   (his pick 7); shown and shut at once, swapped at once (picks 1, 2). Its page sits on
//!   one box (`card::quad`, Apple's Group Box) `drawer::PAD` in, as before.
//! - The side panel: the room less `BAR_GAP` on its top, right and bottom, `side::WIDTH`
//!   wide (pick 6), sliding in whole from the screen's right edge on `motion::SPATIAL`
//!   (pick 1; niri moves its sheet, nothing is painted again); its insides hear the
//!   pointer only once it is out (his catch 2026-11-04: a switch resting under the pointer
//!   would light before it shows).
//! - The pop-ups: the cards alone, no box (pick 3), their right edge on the side panel's,
//!   from its top; they keep their own motion (`popups.rs`).
//! - The tools: out of the bottom-right corner, only what they hold (the camera; his ask
//!   2026-11-27), sliding up from behind the frame's bottom side.
//!
//! Cards lie on top of each other, nothing joins (pick 8): the side panel, the pop-ups, the
//! tools, the menu, then the `over` layer. A menu opens on a click and shuts on a click off
//! it (`main.rs`; a press on the sheet off the menu card here, `MenuEvent::Dismiss`).
//!
//! The sheet runs from its leftmost part to the screen's right edge (his pick 2026-11-21,
//! "Pinned right"), so it only grows or shrinks and the parts read where it starts off its
//! size every picture; a part shows once the sheet holds it (a picture or two), and the
//! sheet shrinks back once nothing moves. Each part is painted once on a sheet of its own
//! (`Renderer::with_sheet`), which niri places: the side panel's slide repaints nothing.

use std::any::Any;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::colours::Colours;
use crate::menu::{MenuEvent, Page, Reply};
use crate::motion::{self, Tween};
use crate::{side, style};
use mp_ui::drawer::{PAD, placed};
use mp_ui::drop::{card_room, paint_card};
use mp_ui::shape::Frame;

/// A page's content sits this far in from the menu card: the box's gap, then its padding.
pub(crate) const INSET: f32 = PAD + style::PANEL_PAD;
/// How far behind the frame's bottom side the tools hide when in (Caelestia's `- 5`).
const TUCK: f32 = 5.0;
/// The sheets each part is painted on, stacked in this order (pick 8).
const SIDE: u32 = 0;
const NOTICES: u32 = 1;
const TOOLS: u32 = 2;
const MENU: u32 = 3;
const OVER: u32 = 4;

pub struct Popout<'a, Message> {
    /// Each button's page: its button's left edge across the screen, and what it holds.
    pages: Vec<(f32, Box<dyn Page + 'a>)>,
    /// The page shown.
    current: usize,
    open: bool,
    /// The screen's size: the frame round it, and the sheet's right edge.
    screen: Size,
    colours: Colours,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
    side: Option<SidePart<'a, Message>>,
    notices: Option<NoticesPart<'a, Message>>,
    /// A layer over the whole sheet (`over`), and whether it holds a menu.
    over: Element<'a, Message>,
    menu: bool,
    /// The tools (`tools`): what they hold, always there (a blank by default) so they
    /// never start afresh as they come and go; open, their own events.
    tools_view: Element<'a, Message>,
    tools: Option<ToolsPart<'a, Message>>,
    /// The right panel (`side`): what it holds, always there (a blank by default), as the
    /// tools'.
    side_view: Element<'a, Message>,
}

/// The tools or the side panel on the sheet: open, their own events (hover, out, closed).
struct ToolsPart<'a, Message> {
    open: bool,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

type SidePart<'a, Message> = ToolsPart<'a, Message>;

/// The pop-ups on the sheet: the cards (`popups::Popups`), showing while any pops up;
/// their own event (closed: no card left).
struct NoticesPart<'a, Message> {
    page: Box<dyn Page + 'a>,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

impl<'a, Message: 'a> Popout<'a, Message> {
    pub fn new(pages: Vec<(f32, Box<dyn Page + 'a>)>, current: usize, open: bool, screen: Size, colours: Colours, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self {
            pages,
            current,
            open,
            screen,
            colours,
            on_event: Box::new(on_event),
            side: None,
            notices: None,
            over: iced::widget::space().into(),
            menu: false,
            tools_view: iced::widget::space().into(),
            tools: None,
            side_view: iced::widget::space().into(),
        }
    }

    /// The tools on the same sheet, out of the frame's bottom side in the right corner:
    /// `view` laid out `side::inside()` wide.
    pub fn tools(self, view: impl Into<Element<'a, Message>>, open: bool, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { tools_view: view.into(), tools: Some(ToolsPart { open, on_event: Box::new(on_event) }), ..self }
    }

    /// A layer over the whole sheet, from its top left, never cut to a part: their menus
    /// (the tools' gears', the side panel's lists, `mp_ui::drop::layer`, placed by the
    /// sheet's own layout places, as a part inside reads them with `mp_ui::measured`). A
    /// menu goes here, never in a `stack` over the sheet: iced's `Stack` tells a lower layer
    /// the pointer has gone while it is over an upper one, and the panel would shut under
    /// its menu. While it holds a menu the whole sheet takes the pointer (a menu may reach
    /// past the part it came from: a click off it closes it), and the pointer on the menu
    /// holds the tools.
    pub fn over(self, layer: impl Into<Element<'a, Message>>) -> Self {
        Self { over: layer.into(), menu: true, ..self }
    }

    /// The side panel on the same sheet: `view` laid out `side::inside()` wide and as tall
    /// as its card leaves (the right panel's tabs and page).
    pub fn side(self, view: impl Into<Element<'a, Message>>, open: bool, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { side_view: view.into(), side: Some(ToolsPart { open, on_event: Box::new(on_event) }), ..self }
    }

    /// The pop-ups on the same sheet, in the top-right corner.
    pub fn notices(self, page: Box<dyn Page + 'a>, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { notices: Some(NoticesPart { page, on_event: Box::new(on_event) }), ..self }
    }

    /// The screen under the bar: all a sheet can hold.
    fn below(&self) -> Rectangle {
        Rectangle { x: 0.0, y: style::BAR, width: self.screen.width, height: (self.screen.height - style::BAR).max(0.0) }
    }

    /// The sheet holding `r`: from its left to the screen's right edge, from the bar down.
    fn sheet(&self, r: Rectangle) -> Size {
        Size::new((self.screen.width - r.x.floor()).max(1.0), (r.y + r.height - style::BAR).ceil().max(1.0))
    }

    /// The pointer for what the side panel holds: on its card while it is open and out,
    /// moved back by its slide and the sheet's place; else none.
    fn side_cursor(&self, s: &State, layout: Layout<'_>) -> mouse::Cursor {
        let Some(l) = s.side.as_ref().and_then(|d| d.look).filter(|_| self.side.as_ref().is_some_and(|p| p.open)) else { return mouse::Cursor::Unavailable };
        let o = Vector::new(layout.position().x - s.left - l.slide, layout.position().y - style::BAR);
        s.pointer.filter(|p| l.hit.is_some_and(|h| h.contains(*p))).map_or(mouse::Cursor::Unavailable, |p| mouse::Cursor::Available(p + o))
    }
}

/// A bar menu `size` big under its button, whose left edge is at `left`: his MacBook's
/// place (its Apple menu, macOS 27.2.1, measured 2026-12-12: the menu's left edge 1 left
/// of the item's patch, its top 1 under the bar; `BAR_GAP` under the bar, level with the
/// windows' tops before), pushed back in at the room's right edge less `BAR_GAP` (his
/// pick 7; the side panel's right edge, so a right-side menu lines up with it) and kept
/// on the screen. Whole dots.
pub(crate) fn menu_card(frame: &Frame, left: f32, size: Size) -> Rectangle {
    let room = frame.room;
    let most = room.x + room.width - style::BAR_GAP - size.width;
    let x = left - style::BAR_PATCH_OUT - MENU_DOWN;
    Rectangle { x: x.min(most).max(room.x).round(), y: room.y + MENU_DOWN, width: size.width, height: size.height }
}

/// A bar menu's top under the bar, and its left edge past its item's patch: his
/// MacBook's 1 (`menu_card`).
const MENU_DOWN: f32 = 1.0;

/// The side panel's card: the room less `BAR_GAP` on its top, right and bottom, lined up
/// with the windows (pick 6), `side::WIDTH` wide.
pub(crate) fn side_card(frame: &Frame) -> Rectangle {
    let room = frame.room;
    Rectangle { x: room.x + room.width - style::BAR_GAP - side::WIDTH, y: room.y + style::BAR_GAP, width: side::WIDTH, height: (room.height - 2.0 * style::BAR_GAP).max(0.0) }
}

/// Where the pop-ups' cards hang from: their right edge on the side panel's, its top.
fn notices_at(frame: &Frame) -> Point {
    let card = side_card(frame);
    Point::new(card.x + card.width - side::inside(), card.y)
}

/// Where the pop-ups' cards may draw: from `PAD` left of them (the corner X past a card's
/// edge) to the screen's right edge (a card flies in from there), from the bar down to
/// the room's bottom.
fn notices_room(frame: &Frame) -> Rectangle {
    let x = notices_at(frame).x - PAD;
    Rectangle { x, y: style::BAR, width: frame.screen.width - x, height: (frame.room.y + frame.room.height - style::BAR).max(0.0) }
}

/// The tools' box round what they hold, `content` tall: `PAD` round it, whole dots.
fn tools_h(content: Size) -> f32 {
    (content.height + 2.0 * PAD).ceil()
}

/// The tools' box at rest, `h` tall: against the screen's right edge and its bottom, over
/// the frame's sides there.
fn tools_rest(frame: &Frame, h: f32) -> Rectangle {
    Rectangle { x: frame.screen.width - side::WIDTH, y: frame.screen.height - h, width: side::WIDTH, height: h }
}

/// How far the tools' box is slid down behind the frame's bottom side, `out` of it.
fn tools_drop(rest: Rectangle, out: f32) -> f32 {
    (rest.height + TUCK) * (1.0 - out)
}

/// Out to whole dots.
fn whole(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.floor(), r.y.floor());
    Rectangle { x, y, width: (r.x + r.width).ceil() - x, height: (r.y + r.height).ceil() - y }
}

/// The side panel's part of the state, made when it comes and dropped when it goes (each
/// open starts afresh).
struct SideState {
    /// 0 off the screen's right edge .. 1 out; the open last set going, once the sheet
    /// held it.
    out: Tween,
    target: Option<bool>,
    over: bool,
    closed: bool,
    look: Option<SideLook>,
}

/// Where the side panel is this picture: its slide, whole dots; what of its card and its
/// shadows shows on the sheet; the part of the card that takes the pointer.
#[derive(Clone, Copy)]
struct SideLook {
    slide: f32,
    shown: Option<Rectangle>,
    hit: Option<Rectangle>,
}

/// The pop-ups' part of the state, made with the sheet: the cards' height
/// (`Page::size`) and the part of the screen they take the pointer on.
struct NoticesState {
    page: Box<dyn Any>,
    cards: f32,
    closed: bool,
    shown: Option<Rectangle>,
}

/// The tools' part of the state, made when they come and dropped when they go.
struct ToolsState {
    /// 0 behind the frame .. 1 out; the open last set going, once the sheet held it.
    out: Tween,
    target: Option<bool>,
    over: bool,
    closed: bool,
    look: Option<ToolsLook>,
}

/// Where the tools are this picture: the part shown (inside the room: it takes the
/// pointer there), their slide down from rest (whole dots).
#[derive(Clone, Copy)]
struct ToolsLook {
    shown: Rectangle,
    slide: f32,
}

struct State {
    now: Instant,
    pages: Vec<Box<dyn Any>>,
    /// Each page's whole card (content, the box's padding and gap), whole dots.
    sizes: Vec<Size>,
    frame: Frame,
    /// Where the sheet starts on the screen (its right edge is the screen's), where it
    /// started before its width last changed, and the size asked for.
    left: f32,
    before: f32,
    asked: Option<Size>,
    hit: Option<Vec<Rectangle>>,
    /// The pointer on the screen, as the compositor last told it.
    pointer: Option<Point>,
    /// The menu card showing (open, and held by the sheet) and its page.
    card: Option<(Rectangle, usize)>,
    over: bool,
    closed: bool,
    side: Option<SideState>,
    notices: Option<NoticesState>,
    tools: Option<ToolsState>,
    /// What the tools hold, as last laid out.
    tools_size: Size,
}

impl<Message> Popout<'_, Message> {
    /// One picture: the sheet sized, the parts set going once it holds them, each placed.
    fn step(&self, s: &mut State, room: Size, now: Instant, shell: &mut Shell<'_, Message>) {
        if s.sizes.len() != self.pages.len() {
            return;
        }
        let was_left = s.left;
        s.left = self.screen.width - room.width;
        if s.left != was_left {
            s.before = was_left;
        }
        let below = self.below();
        let held = Rectangle { x: s.left, y: style::BAR, width: room.width, height: room.height };
        let holds = |r: Rectangle| r.intersection(&below).is_none_or(|r| r.x + 0.5 >= held.x && r.y + r.height <= held.y + held.height + 0.5);
        let frame = s.frame;

        // Where each part wants room: the menu card and its shadows while open, the side
        // panel's at rest while it shows or slides, the pop-ups' while any shows or flies,
        // the tools' while they show or slide.
        let menu = self.open.then(|| menu_card(&frame, self.pages[self.current].0, s.sizes[self.current]));
        let side_rest = side_card(&frame);
        let side_moving = self.side.as_ref().zip(s.side.as_ref()).is_some_and(|(p, d)| d.target != Some(p.open) || d.out.moving(now));
        let side_on = self.side.as_ref().zip(s.side.as_ref()).is_some_and(|(p, d)| p.open || d.out.value(now) > 0.0) || side_moving;
        let notices_moving = self.notices.as_ref().zip(s.notices.as_ref()).is_some_and(|(p, n)| p.page.moving(&*n.page, now));
        let notices_on = s.notices.as_ref().is_some_and(|n| n.cards > 0.0) || notices_moving;
        let tools_rest_now = tools_rest(&frame, tools_h(s.tools_size));
        let tools_moving = self.tools.as_ref().zip(s.tools.as_ref()).is_some_and(|(p, t)| t.target != Some(p.open) || t.out.moving(now));
        let tools_on = self.tools.as_ref().zip(s.tools.as_ref()).is_some_and(|(p, t)| p.open || t.out.value(now) > 0.0) || tools_moving;
        let notices_need = s.notices.as_ref().map(|n| {
            let r = notices_room(&frame);
            Rectangle { height: (notices_at(&frame).y + n.cards + PAD - r.y).min(r.height), ..r }
        });
        let parts = [menu.map(card_room), side_on.then(|| card_room(side_rest)), notices_need.filter(|_| notices_on), tools_on.then_some(tools_rest_now)];
        let full = parts.into_iter().flatten().filter_map(|r| r.intersection(&below)).reduce(|a, b| a.union(&b));
        let want = self.sheet(full.unwrap_or(Rectangle { x: self.screen.width - 1.0, y: style::BAR, width: 1.0, height: 1.0 }));
        // While anything moves the sheet only grows; it shrinks back once all is still.
        let still = !side_moving && !tools_moving && !notices_moving;
        let ask = match s.asked {
            Some(a) if !still => Size::new(a.width.max(want.width), a.height.max(want.height)),
            _ => want,
        };
        if s.asked != Some(ask) {
            s.asked = Some(ask);
            shell.publish((self.on_event)(MenuEvent::Size(ask)));
        }

        // The menu shows once the sheet holds it, at once (no glide), and shuts at once.
        s.card = menu.filter(|r| holds(card_room(*r))).map(|r| (r, self.current));
        s.closed &= !self.open;
        if !self.open && !s.closed {
            s.closed = true;
            shell.publish((self.on_event)(MenuEvent::Closed));
        }

        // The side panel: out once the sheet holds it, in at once; slid off the screen's
        // right edge by as much as it is in, its shadows with it.
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut()) {
            if side.target != Some(part.open) && (!part.open || holds(card_room(side_rest))) {
                side.out.go(if part.open { 1.0 } else { 0.0 }, now);
                side.target = Some(part.open);
                shell.publish((part.on_event)(MenuEvent::Out(part.open)));
            }
            let out = side.out.value(now);
            let room = card_room(side_rest);
            let slide = ((self.screen.width - room.x) * (1.0 - out)).round();
            let shown = (Rectangle { x: room.x + slide, ..room }).intersection(&below);
            // It takes the pointer only left of where its card rests: the edge strip under it
            // (`main.rs` `side_zones`, from there to the screen's edge) keeps the pointer as
            // the card slides over it. Taken from the strip under a still pointer, the strip
            // let go, the panel shut, the strip came back, and it opened: in and out ~5 times
            // a second (his film 2026-12-09, the smaller screen).
            let card = Rectangle { x: side_rest.x + slide, ..side_rest };
            let hit = card.intersection(&Rectangle { x: 0.0, y: style::BAR, width: side_rest.x + side_rest.width, height: below.height });
            side.look = Some(SideLook { slide, shown, hit });
            side.closed &= part.open;
            if !part.open && out <= 0.0 && !side.out.moving(now) && !side.closed {
                side.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
        }

        // The pop-ups: their cards from the side panel's top, taking the pointer on them
        // and the room round their top left (Apple's corner X); closed once none is left.
        let mut notices_wake = None;
        if let (Some(part), Some(n)) = (&self.notices, s.notices.as_mut()) {
            let at = notices_at(&frame);
            n.shown = (n.cards > 0.0).then(|| Rectangle { x: at.x - PAD, y: at.y - PAD, width: side::inside() + PAD, height: n.cards + PAD });
            let gone = n.cards <= 0.0 && !notices_moving;
            n.closed &= gone;
            if gone && !n.closed {
                n.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
            notices_wake = part.page.wake(&*n.page, now);
        }

        // The tools: up once the sheet holds them, down at once; shown (and taking the
        // pointer) inside the room: the corner's strip under the sheet keeps its own.
        if let (Some(part), Some(t)) = (&self.tools, s.tools.as_mut()) {
            if t.target != Some(part.open) && (!part.open || holds(tools_rest_now)) {
                t.out.go(if part.open { 1.0 } else { 0.0 }, now);
                t.target = Some(part.open);
                shell.publish((part.on_event)(MenuEvent::Out(part.open)));
            }
            let out = t.out.value(now);
            let slide = tools_drop(tools_rest_now, out);
            let top = (tools_rest_now.y + slide).max(style::BAR);
            let (room_right, room_bottom) = (frame.room.x + frame.room.width, frame.room.y + frame.room.height);
            t.look = Some(ToolsLook { shown: Rectangle { x: tools_rest_now.x, y: top, width: (room_right - tools_rest_now.x).max(0.0), height: (room_bottom - top).max(0.0) }, slide: slide.round() });
            t.closed &= part.open;
            if !part.open && out <= 0.0 && !t.out.moving(now) && !t.closed {
                t.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
        }

        // The parts that take the pointer: the menu card, the pop-ups, the side panel's
        // and the tools' while open, the whole sheet while the layer over it holds a menu
        // (a click off the menu closes it). The sheet is pinned right, so a change of
        // width moves its left edge. The region lands with the next picture, as the size
        // asked now does (our exwlshellev holds both for it), so it is laid from where that
        // picture starts.
        let left = self.screen.width - ask.width;
        let side_hit = self.side.as_ref().zip(s.side.as_ref()).filter(|(p, _)| p.open).and_then(|(_, d)| d.look).and_then(|l| l.hit);
        let tools_hit = self.tools.as_ref().zip(s.tools.as_ref()).filter(|(p, _)| p.open).and_then(|(_, t)| t.look).map(|l| l.shown);
        let whole_sheet = self.menu.then_some(Rectangle { x: left, y: style::BAR, width: ask.width, height: ask.height });
        let parts = [s.card.map(|(r, _)| r), s.notices.as_ref().and_then(|n| n.shown), side_hit, tools_hit, whole_sheet];
        let zones: Vec<Rectangle> = parts.into_iter().flatten().filter_map(|r| r.intersection(&below)).map(whole).filter(|r| r.width > 0.0 && r.height > 0.0).map(|r| r + Vector::new(-left, -style::BAR)).collect();
        if s.hit.as_ref() != Some(&zones) {
            s.hit = Some(zones.clone());
            shell.publish((self.on_event)(MenuEvent::Hit(zones)));
        }

        let pages = self.pages.iter().zip(&s.pages).any(|((_, page), state)| page.moving(&**state, now));
        if s.asked != Some(want) || side_moving || tools_moving || notices_moving || pages || (self.open && s.card.is_none()) {
            shell.request_redraw();
        } else if let Some(at) = self.pages[self.current].1.wake(&*s.pages[self.current], now).filter(|_| self.open).into_iter().chain(notices_wake).min() {
            shell.request_redraw_at(at);
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Popout<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            now: Instant::now(),
            pages: self.pages.iter().map(|(_, page)| page.new_state()).collect(),
            sizes: Vec::new(),
            frame: Frame::read(self.screen),
            left: self.screen.width,
            before: self.screen.width,
            asked: None,
            hit: None,
            pointer: None,
            card: None,
            over: false,
            closed: false,
            side: None,
            notices: None,
            tools: None,
            tools_size: Size::ZERO,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.over), Tree::new(&self.tools_view), Tree::new(&self.side_view)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.over, &self.tools_view, &self.side_view]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        s.sizes = self
            .pages
            .iter()
            .zip(&mut s.pages)
            .map(|((_, page), state)| {
                let inner = page.size(&mut **state);
                Size::new((inner.width + 2.0 * INSET).ceil(), (inner.height + 2.0 * INSET).ceil())
            })
            .collect();
        // The side panel's and the tools' state come and go with them; the pop-ups' cards
        // measure themselves (new ones set going, gone ones flying out).
        match &self.side {
            Some(_) => {
                s.side.get_or_insert_with(|| SideState { out: Tween::new(0.0, motion::SPATIAL), target: None, over: false, closed: false, look: None });
            }
            None => s.side = None,
        }
        match &self.notices {
            Some(part) => {
                let n = s.notices.get_or_insert_with(|| NoticesState { page: part.page.new_state(), cards: 0.0, closed: false, shown: None });
                n.cards = part.page.size(&mut *n.page).height;
            }
            None => s.notices = None,
        }
        match &self.tools {
            Some(_) => {
                s.tools.get_or_insert_with(|| ToolsState { out: Tween::new(0.0, motion::SPATIAL), target: None, over: false, closed: false, look: None });
            }
            None => s.tools = None,
        }
        let frame = s.frame;
        let room = limits.max();
        let left = self.screen.width - room.width;
        let card = side_card(&frame);
        let inside = Size::new(side::inside(), (card.height - 2.0 * PAD).max(0.0));
        // The layer over the sheet, from its top left (the sheet's own layout places).
        let over = self.over.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, room));
        let tools = self.tools_view.as_widget_mut().layout(&mut tree.children[1], renderer, &layout::Limits::new(Size::ZERO, inside));
        let size = tools.size();
        tree.state.downcast_mut::<State>().tools_size = size;
        let at = tools_rest(&frame, tools_h(size));
        let tools_at = Point::new(at.x + PAD - left, at.y + PAD - style::BAR);
        // The side panel's insides where they rest, `PAD` in from its card; its slide is
        // only drawn (`draw`), never laid out again.
        let side = self.side_view.as_widget_mut().layout(&mut tree.children[2], renderer, &layout::Limits::new(Size::ZERO, inside));
        let side_at = Point::new(card.x + PAD - left, card.y + PAD - style::BAR);
        layout::Node::with_children(room, vec![over, tools.move_to(tools_at), side.move_to(side_at)])
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                self.step(s, layout.bounds().size(), *now, shell);
                *now
            }
            _ => Instant::now(),
        };
        s.now = now;
        // The pointer on the screen, from the compositor's own reports only: a change of
        // width moves the sheet's left edge under a still pointer (it is pinned right), and
        // the sheet's own coordinates iced keeps from the last report would then put it
        // off what it is on. Reports already on their way still count from the left edge
        // before (seen 2026-11-21: ~5 ms of them, after the new size had gone out), so each
        // is read from both and the one nearer where the pointer last was is kept: it moves
        // a few dots a report, the two edges are as far apart as the width changed.
        if let Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered | mouse::Event::CursorLeft) = event {
            let from = |p: Point, left: f32| p + Vector::new(left - layout.position().x, style::BAR - layout.position().y);
            s.pointer = cursor.position().map(|p| match s.pointer {
                Some(last) if from(p, s.before).distance(last) < from(p, s.left).distance(last) => from(p, s.before),
                _ => from(p, s.left),
            });
        }
        // The layer over the sheet hears the pointer first, as a stack's top layer does: a
        // press it takes stops there, and where it shows something the parts below are not
        // under the pointer (they still hold their panel open).
        let over_at = layout.children().next().expect("over");
        self.over.as_widget_mut().update(&mut tree.children[0], event, over_at, cursor, renderer, clipboard, shell, viewport);
        if shell.is_event_captured() {
            return;
        }
        let covered = self.over.as_widget().mouse_interaction(&tree.children[0], over_at, cursor, viewport, renderer) != mouse::Interaction::None;
        let pointer = s.pointer;
        let on = |r: Rectangle| pointer.is_some_and(|p| r.contains(p));
        let page = self.current;
        let busy = s.card.is_some() && self.pages[page].1.busy(&*s.pages[page]);
        let on_menu = s.card.is_some_and(|(r, _)| on(r));
        let on_notices = !on_menu && s.notices.as_ref().and_then(|n| n.shown).is_some_and(on);
        let over = busy || on_menu;
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(MenuEvent::Hover(over)));
        }
        // A press on the sheet off the open menu shuts it, as one off every part of ours
        // does (`main.rs`, the pop-up grab): a Mac's menu.
        if self.open && !over && !covered && matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_))) {
            shell.publish((self.on_event)(MenuEvent::Dismiss));
        }
        // The pop-ups' cards hear it there (held, wherever it is): it holds their time.
        if let (Some(part), Some(n)) = (&self.notices, s.notices.as_mut()) {
            let at = notices_at(&s.frame);
            let busy = part.page.busy(&*n.page);
            let at = pointer.filter(|_| (busy || on_notices) && !covered).map(|p| Point::new(p.x - at.x, p.y - at.y));
            if let Reply::Used = part.page.update(&mut *n.page, event, at, now) {
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        // The side panel: the pointer on its card, not on the menu over it, or on the
        // pop-ups over it (they hold it too); what it holds hears it on its card once it is
        // out, less its slide.
        let left = s.left;
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut())
            && let Some(look) = side.look
        {
            let own = part.open && !over && look.hit.is_some_and(on);
            let on_side = own || (part.open && !over && on_notices);
            if on_side != side.over {
                side.over = on_side;
                shell.publish((part.on_event)(MenuEvent::Hover(on_side)));
            }
            let rising = part.open && side.out.moving(now);
            let at = pointer.filter(|_| own && !rising && !covered).map(|p| p + Vector::new(layout.position().x - left - look.slide, layout.position().y - style::BAR));
            let cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            let child = layout.children().nth(2).expect("side");
            self.side_view.as_widget_mut().update(&mut tree.children[2], event, child, cursor, renderer, clipboard, shell, viewport);
        }
        // The tools: the pointer on their shown part, or on a menu of theirs on the layer
        // over the sheet; what they hold hears it on their part once they are out.
        if let (Some(part), Some(t)) = (&self.tools, s.tools.as_mut())
            && let Some(l) = t.look
        {
            let own = part.open && on(l.shown);
            let on_tools = own || (self.menu && covered);
            if on_tools != t.over {
                t.over = on_tools;
                shell.publish((part.on_event)(MenuEvent::Hover(on_tools)));
            }
            let rising = part.open && t.out.moving(now);
            let at = pointer.filter(|_| own && !rising && !covered).map(|p| p + Vector::new(layout.position().x - left, layout.position().y - style::BAR));
            let cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            let child = layout.children().nth(1).expect("tools");
            self.tools_view.as_widget_mut().update(&mut tree.children[1], event, child, cursor, renderer, clipboard, shell, viewport);
        }
        // The page shown hears the pointer on its card (or held, wherever it is).
        let Some((card, _)) = s.card else { return };
        let content = card.shrink(INSET);
        let at = pointer.filter(|_| (busy || on_menu) && !covered).map(|p| Point::new(p.x - content.x, p.y - content.y));
        match self.pages[page].1.update(&mut *s.pages[page], event, at, now) {
            Reply::None => {}
            Reply::Redraw => shell.request_redraw(),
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
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let now = s.now;
        let o = Vector::new(layout.position().x - s.left, layout.position().y - style::BAR);
        let all = layout.bounds();
        // Each part on a sheet of its own, painted once where it rests (as laid out) and
        // placed by niri; stacked as drawn (pick 8).
        if let (Some(_), Some(side)) = (&self.side, &s.side)
            && let Some(l) = side.look
            && let Some(shown) = l.shown
        {
            let child = layout.children().nth(2).expect("side");
            let card = side_card(&s.frame) + o;
            let rest = card_room(side_card(&s.frame)) + o;
            let cursor = self.side_cursor(s, layout);
            renderer.with_sheet(SIDE, rest, placed(rest, shown + o, Vector::new(l.slide, 0.0)), |r| {
                paint_card(r, card, &self.colours);
                self.side_view.as_widget().draw(&tree.children[2], r, theme, style, child, cursor, &rest);
            });
        }
        // The pop-ups' cards, hanging from the side panel's top.
        if let (Some(part), Some(n)) = (&self.notices, &s.notices)
            && (n.cards > 0.0 || part.page.moving(&*n.page, now))
        {
            let at = notices_at(&s.frame);
            let rest = notices_room(&s.frame) + o;
            let content = Rectangle { x: at.x, y: at.y, width: side::inside(), height: n.cards } + o;
            if let Some(shown) = rest.intersection(&all) {
                renderer.with_sheet(NOTICES, rest, placed(rest, shown, Vector::ZERO), |r| part.page.draw_in(&*n.page, r, content, rest, 1.0, now));
            }
        }
        // The tools' insides at rest, slid down by their slide.
        if let (Some(_), Some(t)) = (&self.tools, &s.tools)
            && let Some(l) = t.look
            && l.shown.height > 0.0
        {
            let child = layout.children().nth(1).expect("tools");
            let rest = child.bounds();
            renderer.with_sheet(TOOLS, rest, placed(rest, l.shown + o, Vector::new(0.0, l.slide)), |r| self.tools_view.as_widget().draw(&tree.children[1], r, theme, style, child, cursor, &rest));
        }
        // The menu: its card, its box, its page, at rest (a bare page's are on `over`).
        if let Some((card, page)) = s.card.filter(|&(_, page)| !self.pages[page].1.bare()) {
            let rest = card_room(card) + o;
            if let Some(shown) = rest.intersection(&all) {
                let card = card + o;
                renderer.with_sheet(MENU, rest, placed(rest, shown, Vector::ZERO), |r| {
                    paint_card(r, card, &self.colours);
                    let (quad, face) = mp_ui::card::quad(card.shrink(PAD), 1.0, &self.colours);
                    r.fill_quad(quad, face);
                    self.pages[page].1.draw_in(&*s.pages[page], r, card.shrink(INSET), card, 1.0, now);
                });
            }
        }
        // The layer over everything, never cut to a part, only while it holds a menu.
        if self.menu {
            let over_at = layout.children().next().expect("over");
            renderer.with_sheet(OVER, all, placed(all, all, Vector::ZERO), |r| self.over.as_widget().draw(&tree.children[0], r, theme, style, over_at, cursor, &all));
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let on_over = self.over.as_widget().mouse_interaction(&tree.children[0], layout.children().next().expect("over"), cursor, viewport, renderer);
        if on_over != mouse::Interaction::None {
            return on_over;
        }
        let s = tree.state.downcast_ref::<State>();
        if self.tools.as_ref().is_some_and(|p| p.open) {
            let on_tools = self.tools_view.as_widget().mouse_interaction(&tree.children[1], layout.children().nth(1).expect("tools"), cursor, viewport, renderer);
            if on_tools != mouse::Interaction::None {
                return on_tools;
            }
        }
        if self.side.as_ref().is_some_and(|p| p.open) {
            let on_side = self.side_view.as_widget().mouse_interaction(&tree.children[2], layout.children().nth(2).expect("side"), self.side_cursor(s, layout), viewport, renderer);
            if on_side != mouse::Interaction::None {
                return on_side;
            }
        }
        let menu = s.card.is_some_and(|(_, page)| self.pages[page].1.clickable(&*s.pages[page]));
        let notices = self.notices.as_ref().zip(s.notices.as_ref()).is_some_and(|(part, n)| part.page.clickable(&*n.page));
        if menu || notices { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }

    /// The layer over the sheet (a long menu's scroll), the tools (their lists) and the
    /// side panel (its lists' scroll spots, read as it shuts and put back).
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        let mut children = layout.children();
        let (over, tools, side) = (children.next().expect("over"), children.next().expect("tools"), children.next().expect("side"));
        self.over.as_widget_mut().operate(&mut tree.children[0], over, renderer, operation);
        self.tools_view.as_widget_mut().operate(&mut tree.children[1], tools, renderer, operation);
        self.side_view.as_widget_mut().operate(&mut tree.children[2], side, renderer, operation);
    }
}

impl<'a, Message: 'a> From<Popout<'a, Message>> for Element<'a, Message> {
    fn from(p: Popout<'a, Message>) -> Self {
        Element::new(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        let screen = Size::new(2560.0, 1440.0);
        Frame { room: Rectangle { x: 8.0, y: style::BAR, width: screen.width - 16.0, height: screen.height - style::BAR - 8.0 }, screen }
    }

    #[test]
    fn a_menu_hangs_from_its_buttons_left_edge_kept_in_the_room() {
        let f = frame();
        let size = Size::new(300.0, 200.0);
        // His MacBook's Apple menu: 1 left of its item's patch, 1 under the bar.
        let card = menu_card(&f, 1000.4, size);
        assert_eq!((card.x, card.y, card.width), (995.0, style::BAR + 1.0, 300.0));
        // Near the right edge: pushed in till its right edge is the side panel's.
        let card = menu_card(&f, 2500.0, size);
        assert_eq!(card.x + card.width, side_card(&f).x + side_card(&f).width);
        // And at the left edge, the room's.
        assert_eq!(menu_card(&f, 0.0, size).x, f.room.x);
    }

    #[test]
    fn the_side_panel_lines_up_with_the_windows() {
        let f = frame();
        let card = side_card(&f);
        let gap = style::BAR_GAP;
        assert_eq!((card.y, card.x + card.width, card.y + card.height), (f.room.y + gap, f.room.x + f.room.width - gap, f.room.y + f.room.height - gap));
        assert_eq!(card.width, side::WIDTH);
        // The pop-ups' cards end where it ends, from its top.
        let at = notices_at(&f);
        assert_eq!((at.x + side::inside(), at.y), (card.x + card.width, card.y));
    }

    #[test]
    fn the_tools_rest_against_the_bottom_and_hide_a_tuck_under_it() {
        let f = frame();
        let rest = tools_rest(&f, tools_h(Size::new(side::inside(), 300.0)));
        assert_eq!((rest.y, rest.height, rest.x + rest.width), (1440.0 - 332.0, 332.0, 2560.0));
        assert_eq!(rest.y + tools_drop(rest, 0.0), 1440.0 + TUCK);
        assert_eq!(tools_drop(rest, 1.0), 0.0);
    }
}
