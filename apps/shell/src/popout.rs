//! The top bar's menu (Caelestia Menus step 1 piece 6, his picks 2026-11-21): one per
//! screen, Caelestia's bar pop-out (caelestia-dots/shell @0e6da61,
//! `modules/bar/popouts/{Wrapper,ClipWrapper,Content}.qml`, `bar/Bar.qml` `checkPopout`,
//! `drawers/ContentWindow.qml` `popoutBg`) turned to our bar along the top: it grows
//! down out of the bar while the pointer rests on the clock, power, Bluetooth or the
//! speaker, glides along the bar from button to button, its old insides fading out as the
//! new fade in, and slides back into the bar once the pointer leaves bar and menu
//! (`main.rs` decides; Esc too). Its body is the frame's colour melted into the bar
//! (`mp_ui::blob`), its insides on a `ground` card `drawer::PAD` (16) in, its corners
//! `mp_ui::style::SECTION_CORNER` (12) so the gap round them stays even, as the side panel's
//! boxes and the music box's sections (his ask 2026-11-22, every bar menu; `MENU_PAD`'s 8
//! before, his pick 7), the jelly on both.
//!
//! Caelestia's numbers, its left bar turned to our top one (its x is our y):
//! - `out` (1 - its `offsetScale`) slides it out on DefaultSpatial and back on the same;
//!   the insides ride with it from behind the bar, `(-h - 5) x offsetScale` (ClipWrapper),
//!   cut at the bar's edge.
//! - Its size is the shown page's: the height (out from the bar) always glides, the width
//!   and the place along the bar only while some of it shows (Wrapper's and ClipWrapper's
//!   `Behavior`s, `enabled: offsetScale < 1`), so a menu opening starts at its button.
//! - Its place: centred on the button, kept inside the frame's room (ClipWrapper `y`).
//! - The melting body reaches a fifth of its height more up into the bar (`extraWidth`
//!   0.2), so the jelly never lifts it off.
//! - The insides fade in on DefaultEffects as it opens and out as it closes (Wrapper's
//!   `Comp`), a page in on SlowEffects and out on DefaultEffects (Content's `Popout`);
//!   faded out on closing they are gone, so the next open fades its page in anew.
//! - The jelly: `deformAmount` 0.15 open, 0.1 closing, fed the body's centre; the insides
//!   take the same matrix about the point half the body's size from their top left
//!   (Caelestia's centred `deformMatrix`, made for the body, laid on the Wrapper).
//!
//! Ours: the sheet it is drawn on runs from the menu to the screen's right edge (his pick
//! 2026-11-21, "Pinned right"), so it only ever grows or shrinks and the menu reads where
//! the sheet starts off its size every picture: no picture lands in the wrong spot. A new
//! place or size waits for the sheet to hold it, room for any jelly included, before the
//! menu moves (a picture or two); the sheet shrinks back once all is still. Each open
//! starts at its page's size (Caelestia's grows from the size its last menu closed at, or
//! from nothing on its first open).
//!
//! The side panel shares the sheet (Caelestia Menus step 3, his pick 2026-11-21: one blob
//! with the menu, as Caelestia's): its sidebar (`modules/sidebar/Wrapper.qml`,
//! `drawers/ContentWindow.qml` `sidebarBg`), a column `side::WIDTH` wide against the
//! frame's right side, from the bar to the frame's bottom side:
//! - `out` on DefaultSpatial both ways, slid `(w + 5) x (1 - out)` behind the frame
//!   (`rightMargin`), its insides `drawer::PAD` in, fading with `out` (`opacity`), cut at
//!   the frame; they hear the pointer only once it is out (his catch 2026-11-04: a switch
//!   resting under the pointer would light before it shows).
//! - Its body as tall as the column over the jelly's squeeze, plus 2 (`implicitHeight:
//!   panel.height / m22 + 2`), so the jelly never lifts it off the bar or the frame; ours
//!   about the column's middle.
//! - The jelly: `deformAmount` 0.03, the insides on the same matrix about the body's
//!   middle.
//! - Under a menu that reaches over its column (the right-side ones: our bar is on top,
//!   Caelestia's on the left, where its menus never meet its sidebar) its top goes down
//!   under the menu, as Caelestia stacks its notices over its sidebar
//!   (`drawers/Panels.qml`, the sidebar's `anchors.top: notifications.bottom`): as far
//!   as the share of the menu's width over the column, so it follows the menu along the
//!   bar (his pick 2026-11-21). Ours: up into the menu's body (`JOIN`), so its first box
//!   sits 12 under the menu's card as its own boxes do, one panel (his ask 2026-11-22;
//!   Caelestia's sit 5 apart), its top read from where the menu is each picture, so the
//!   two stay one shape (his ask 2026-11-22: on a glide of its own it parted from a menu
//!   shutting with it, filmed), and the menu moves smooth (SlowEffects, no jelly; his
//!   pick 2026-11-21 "no bounce/wobble, just smoothly slide") while the side panel is out
//!   or not yet all the way back.
//! - Opened from all the way in while such a menu is out over its column, it grows down
//!   out of the menu instead, top first, its insides riding down from behind it, as the
//!   menu's out of the bar (his ask 2026-11-21); it goes back the way it came. Both ways
//!   smooth too (SlowEffects, no jelly: the same pick).
//! - Both let go at once (whichever came first), the two leave right into the frame as
//!   one panel on the side panel's slide, no jelly; the menu stays out, moved as far as
//!   the side panel is (his ask 2026-11-22; Caelestia's menu would go back into its bar).
//! - Menu and side are painted as one blob under one shadow (`blob::paint` of both, each
//!   dot once: `blob::less`); each takes the pointer on its own shown part, and tells
//!   its own hover, picks and close (`.side`'s events), the sheet its size and input.

use std::any::Any;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::menu::{MenuEvent, Page, Reply};
use crate::motion::{self, Tween};
use crate::{side, style};
use mp_ui::blob::{self, Frame, Jelly, Panel, Picture, Shadow};
use mp_ui::drawer::PAD;

/// A page's content sits this far in from the body: the card's gap, then its padding.
pub(crate) const INSET: f32 = PAD + style::PANEL_PAD;
/// The body reaches this share of its height more up into the bar (`extraWidth`).
const EXTRA: f32 = 0.2;
/// How far behind the bar's edge it hides when shut (ClipWrapper's `- 5`).
const TUCK: f32 = 5.0;
/// How far the side panel's top reaches up into a menu over it: its first box then sits
/// `mp_ui::style::SECTION_GAP` under the menu's card, as its own boxes sit apart, one panel (his
/// ask 2026-11-22: the menu's padding and the side panel's stacked read as a gap too big).
const JOIN: f32 = TUCK + PAD + PAD - mp_ui::style::SECTION_GAP;
/// Caelestia's `deformAmount` for the bar's menu, open and closing.
const JELLY_OPEN: f32 = 0.15;
const JELLY_CLOSING: f32 = 0.1;
/// The side panel's (`sidebarBg`).
const JELLY_SIDE: f32 = 0.03;

pub struct Popout<'a, Message> {
    /// Each button's page: its button's middle across the screen, and what it holds.
    pages: Vec<(f32, Box<dyn Page + 'a>)>,
    /// The page shown, or shown last while it closes.
    current: usize,
    open: bool,
    /// The screen's size: the frame round it, and the sheet's right edge.
    screen: Size,
    colours: Colours,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
    side: Option<SidePart<'a, Message>>,
}

/// The side panel on the menu's sheet: what it holds, whether it is open, its own events
/// (hover, picks, Esc, closed).
struct SidePart<'a, Message> {
    page: Box<dyn Page + 'a>,
    open: bool,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

impl<'a, Message> Popout<'a, Message> {
    pub fn new(pages: Vec<(f32, Box<dyn Page + 'a>)>, current: usize, open: bool, screen: Size, colours: Colours, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { pages, current, open, screen, colours, on_event: Box::new(on_event), side: None }
    }

    /// The side panel on the same sheet, out of the frame's right side.
    pub fn side(self, page: Box<dyn Page + 'a>, open: bool, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { side: Some(SidePart { page, open, on_event: Box::new(on_event) }), ..self }
    }

    /// Where a menu `w` wide rests: centred on its button, kept on the screen (ClipWrapper's
    /// `y`). Ours: kept in, it is flush with the screen's edge, over the frame's side there
    /// (the same grey, so its card's gap is measured to what shows: his ask 2026-11-22, the
    /// frame's 8 had read as more room on that side), and on whole dots (Caelestia's floors
    /// only its far end, so a button whose middle fell on half a dot left the speaker's
    /// menu half a dot off the side panel under it, a step where they meet: photographed
    /// 2026-11-22).
    fn place(&self, frame: &Frame, w: f32) -> f32 {
        (self.pages[self.current].0 - w / 2.0).min(frame.screen.width - w).max(0.0)
    }

    /// The screen under the bar: all a sheet can hold.
    fn below(&self) -> Rectangle {
        Rectangle { x: 0.0, y: style::BAR, width: self.screen.width, height: (self.screen.height - style::BAR).max(0.0) }
    }

    /// The part of the screen a body changes, its jelly as it is or, while it moves, any.
    fn need(&self, body: Rectangle, jelly: [f32; 3], any: bool, shadow: &Shadow) -> Option<Rectangle> {
        let panel = Panel { bounds: body, radius: style::ROUND_XL, jelly };
        let reach = if any { panel.reach_any(shadow) } else { panel.reach(shadow) };
        reach.intersection(&self.below())
    }

    /// The sheet holding `r`: from its left to the screen's right edge, from the bar down.
    fn sheet(&self, r: Rectangle) -> Size {
        Size::new((self.screen.width - r.x.floor()).max(1.0), (r.y + r.height - style::BAR).ceil().max(1.0))
    }
}

/// The insides' box and the body's, a menu `w` by `h` at `x`, `out` of the bar.
fn boxes(x: f32, w: f32, h: f32, out: f32) -> (Rectangle, Rectangle) {
    let content = Rectangle { x, y: style::BAR_HANG + (-h - TUCK) * (1.0 - out), width: w, height: h };
    (content, Rectangle { y: content.y - EXTRA * h, height: (1.0 + EXTRA) * h, ..content })
}

/// The side panel's column: against the screen's right edge and down to its bottom, over
/// the frame's sides there (the same grey: its boxes' gaps are measured to what shows, his
/// ask 2026-11-22), from under the bar's boxes (`style::BAR_HANG`) down. It takes the pointer only
/// inside the room (`look`).
pub(crate) fn column(frame: &Frame) -> Rectangle {
    let y = style::BAR_HANG.min(frame.room.y);
    Rectangle { x: frame.screen.width - side::WIDTH, y, width: side::WIDTH, height: (frame.screen.height - y).max(0.0) }
}

/// The side panel's column under a menu `w` wide at `x`, `h` tall, `out` of the bar: its
/// top lowered into the menu's body, so its first box sits `JOIN` under the menu's card,
/// times the share of the narrower of the two the menu covers across.
fn under(column: Rectangle, x: f32, w: f32, h: f32, out: f32) -> Rectangle {
    let across = (x + w).min(column.x + column.width) - x.max(column.x);
    let share = (across / w.min(column.width).max(1.0)).clamp(0.0, 1.0);
    // The menu's bottom past its tuck (`boxes`' content bottom + 5, less the bar's edge),
    // less `JOIN`.
    let drop = (share * ((h + TUCK) * out - JOIN)).clamp(0.0, column.height);
    Rectangle { y: column.y + drop, height: column.height - drop, ..column }
}

/// The side panel's body `out` of the frame (`grow`: out of the menu over it, top down),
/// the jelly squeezing it `m11` up and down: as tall as the column over the squeeze plus
/// 2, about its middle.
fn side_body(column: Rectangle, out: f32, m11: f32, grow: bool) -> Rectangle {
    let h = column.height / m11.max(0.01) + 2.0;
    let rest = Rectangle { x: column.x, y: column.center_y() - h / 2.0, width: column.width, height: h };
    if grow { Rectangle { height: h * out.max(0.0), ..rest } } else { Rectangle { x: column.x + (side::WIDTH + TUCK) * (1.0 - out), ..rest } }
}

/// Out to whole dots.
fn whole(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.floor(), r.y.floor());
    Rectangle { x, y, width: (r.x + r.width).ceil() - x, height: (r.y + r.height).ceil() - y }
}

/// A page's content inside the card, centred, on whole dots.
fn page_at(card: Rectangle, size: Size) -> Rectangle {
    let (w, h) = (size.width - 2.0 * INSET, size.height - 2.0 * INSET);
    Rectangle { x: (card.center_x() - w / 2.0).round(), y: (card.center_y() - h / 2.0).round(), width: w, height: h }
}

/// Where everything is this picture, on the screen.
#[derive(Clone, Copy)]
struct Look {
    /// The card, its part shown (from the bar's edge down), the part taking the pointer
    /// (down to the side panel under it), the insides' jelly pivot.
    card: Rectangle,
    shown: Rectangle,
    hit: Rectangle,
    /// Open, or shut but still showing: the pointer on it brings it back.
    takes: bool,
    pivot: Point,
    matrix: [f32; 3],
}

/// The side panel's part of the state, made when it comes and dropped when it goes (each
/// open starts afresh, as its own surface did).
struct SideState {
    page: Box<dyn Any>,
    /// 0 behind the frame .. 1 out.
    out: Tween,
    /// The open last set going, once the sheet held it; growing out of the menu over it
    /// (opened under one), not sliding out of the frame.
    target: Option<bool>,
    grow: bool,
    jelly: Jelly,
    /// The content's height, told to the page (`Body::fit`).
    height: f32,
    over: bool,
    closed: bool,
    look: Option<SideLook>,
}

/// Where the side panel is this picture, on the screen.
#[derive(Clone, Copy)]
struct SideLook {
    /// Its part shown (from its left to the frame), its content, the jelly's pivot.
    shown: Rectangle,
    content: Rectangle,
    pivot: Point,
    matrix: [f32; 3],
}

struct State {
    now: Instant,
    pages: Vec<Box<dyn Any>>,
    /// Each page's whole body (content, padding, card gap), whole dots.
    sizes: Vec<Size>,
    frame: Frame,
    /// The targets last set: place, size, open, page.
    target: Option<(f32, Size, bool, usize)>,
    /// 0 in the bar .. 1 out (1 - `offsetScale`).
    out: Tween,
    x: Tween,
    w: Tween,
    h: Tween,
    /// The insides as a whole (Wrapper's `Comp`), and each page (Content's `Popout`).
    alpha: Tween,
    fades: Vec<Tween>,
    /// The page faded to; whether the insides are there at all (faded out on closing,
    /// they go); nothing placed yet.
    current: usize,
    alive: bool,
    fresh: bool,
    jelly: Jelly,
    /// Where the sheet starts on the screen (its right edge is the screen's), where it
    /// started before its width last changed, and the size asked for.
    left: f32,
    before: f32,
    asked: Option<Size>,
    hit: Option<Vec<Rectangle>>,
    /// The pointer on the screen, as the compositor last told it.
    pointer: Option<Point>,
    over: bool,
    closed: bool,
    /// Shut with the side panel under it: leaving to the right with it, as one.
    leaving: bool,
    look: Option<Look>,
    picture: Option<Picture>,
    side: Option<SideState>,
}

impl<Message> Popout<'_, Message> {
    /// One picture: the sheet sized, the targets set once it holds them, the jelly fed,
    /// the body painted.
    fn step(&self, s: &mut State, room: Size, now: Instant, shell: &mut Shell<'_, Message>) {
        if s.sizes.len() != self.pages.len() {
            return;
        }
        let shadow = Shadow::of(&self.colours);
        let was_left = s.left;
        s.left = self.screen.width - room.width;
        if s.left != was_left {
            s.before = was_left;
        }
        let holds = |want: Size| room.width + 0.5 >= want.width && room.height + 0.5 >= want.height;
        let size = s.sizes[self.current];
        let wanted = (self.place(&s.frame, size.width), size, self.open, self.current);
        let pending = s.target != Some(wanted);
        let moving = |s: &State| [s.out, s.x, s.w, s.h, s.alpha].iter().chain(&s.fades).any(|t| t.moving(now)) || s.jelly.moving();
        // Leaving with the side panel (below): over once the side panel is all the way in
        // or gone, the menu all the way in with it, unseen behind the frame; the menu
        // opening again takes over from where it is.
        if s.leaving {
            match s.side.as_ref().map(|d| (d.out.value(now), d.out.moving(now))) {
                Some((out, moving)) if !self.open && (out > 0.0 || moving) => {}
                Some((out, _)) if self.open => {
                    s.x.set(s.x.value(now) + (side::WIDTH + TUCK) * (1.0 - out));
                    s.leaving = false;
                }
                _ => {
                    s.out.set(0.0);
                    s.alpha.set(0.0);
                    s.leaving = false;
                }
            }
        }
        let hidden = s.fresh || (s.out.value(now) <= 0.0 && !s.out.moving(now));

        // The side panel where it is now: its body, jelly, open, and whether it is still;
        // its column under the menu, its top read from where the menu is this picture,
        // never a glide of its own toward where the menu is going: the two stay one shape
        // (his ask 2026-11-22; a top on its own curve parted from a menu shutting with it,
        // filmed). Moving, the menu is smooth while the side panel is out (`smooth`).
        let column = column(&s.frame);
        let live = under(column, s.x.value(now), s.w.value(now), s.h.value(now), s.out.value(now));
        let side_now = self.side.as_ref().zip(s.side.as_ref()).map(|(part, side)| {
            let m = side.jelly.matrix();
            let still = side.target == Some(part.open) && !side.out.moving(now) && !side.jelly.moving();
            (side_body(live, side.out.value(now), m[2], side.grow), m, part.open, still)
        });

        // The sheet: what the body needs now (where it would start, while hidden) and,
        // with a target waiting, there too, room for any jelly while anything moves; the
        // side panel's the same, and while open where it rests at its tallest (no menu
        // over it).
        let still = !pending && !moving(s) && side_now.is_none_or(|(.., still)| still);
        // All the way in and staying there, the menu needs none (the side panel may hold
        // the sheet alone).
        let gone = hidden && !self.open;
        let (x, w) = if hidden { (wanted.0, size.width) } else { (s.x.value(now), s.w.value(now)) };
        let (_, body) = boxes(x, w, s.h.value(now), s.out.value(now));
        let now_need = (!gone).then(|| self.need(body, s.jelly.matrix(), !still, &shadow)).flatten();
        let goal = (pending && !gone).then(|| self.need(boxes(wanted.0, size.width, size.height, if self.open { 1.0 } else { 0.0 }).1, blob::REST, true, &shadow)).flatten();
        let side_need = side_now.map(|(body, m, open, still)| {
            let rest = open.then(|| self.need(side_body(column, 1.0, 1.0, false), blob::REST, true, &shadow)).flatten();
            [self.need(body, m, !still, &shadow), rest]
        });
        let full = [now_need, goal].into_iter().chain(side_need.into_iter().flatten()).flatten().reduce(|a, b| a.union(&b));
        let want = self.sheet(full.unwrap_or(Rectangle { x: self.screen.width - 1.0, y: style::BAR, width: 1.0, height: 1.0 }));
        let ask = match s.asked {
            Some(a) if !still => Size::new(a.width.max(want.width), a.height.max(want.height)),
            _ => want,
        };
        if s.asked != Some(ask) {
            s.asked = Some(ask);
            shell.publish((self.on_event)(MenuEvent::Size(ask)));
        }

        // The targets, once the sheet holds them: placed at once while hidden.
        // While the side panel is out, or not yet all the way back, the menu moves smooth,
        // no jelly (his picks 2026-11-21: the one coming second slides, no bounce or
        // wobble; 2026-11-22: the two shut as one).
        let smooth = self.side.as_ref().is_some_and(|p| p.open) || s.side.as_ref().is_some_and(|d| d.out.value(now) > 0.0 || d.out.moving(now));
        let glide = if smooth { motion::EFFECTS_SLOW } else { motion::SPATIAL };
        if pending && holds(want) {
            let (place, size, open, page) = wanted;
            if hidden {
                s.x.set(place);
                s.w.set(size.width);
                s.jelly = Jelly::default();
            } else {
                s.x.go_with(place, now, glide);
                s.w.go_with(size.width, now, glide);
            }
            if s.fresh {
                s.h.set(size.height);
                s.fresh = false;
            } else {
                s.h.go_with(size.height, now, glide);
            }
            let to = if open { 1.0 } else { 0.0 };
            // Shut at once with the side panel under it (all the way out), whichever came
            // first, the two leave right into the frame as one panel, on the side panel's
            // slide (his ask 2026-11-22): the menu stays out, its insides with it.
            let with_side = !open
                && live.y > column.y + 0.5
                && self.side.as_ref().is_some_and(|p| !p.open)
                && s.side.as_ref().is_some_and(|d| d.target == Some(true) && (!d.grow || d.out.value(now) >= 0.99));
            if with_side {
                s.leaving = true;
            } else {
                s.out.go_with(to, now, glide);
                s.alpha.go(to, now);
            }
            if open && !s.alive {
                s.alive = true;
                s.fades[page].go_with(1.0, now, motion::EFFECTS_SLOW);
            } else if s.alive && page != s.current {
                s.fades[s.current].go_with(0.0, now, motion::EFFECTS);
                s.fades[page].go_with(1.0, now, motion::EFFECTS_SLOW);
            }
            s.current = page;
            s.target = Some(wanted);
        }
        // The side panel's the same (closing needs no room).
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut())
            && side.target != Some(part.open)
            && (!part.open || holds(want))
        {
            // Let go while the menu over it is still on its way into the bar (it shut a
            // picture or more before, filmed 2026-11-22): the menu stops where it is and
            // leaves right with it, one panel (his ask: both shut go right together).
            if !part.open && !side.grow && !self.open && !s.leaving && s.out.value(now) > 0.0 && live.y > column.y + 0.5 {
                s.leaving = true;
                s.out.set(s.out.value(now));
                s.alpha.set(s.alpha.value(now));
            }
            // Leaving with the menu: out of the frame's way, not back up into the menu.
            if s.leaving {
                side.grow = false;
            }
            if part.open && side.out.value(now) <= 0.0 {
                side.grow = live.y > column.y + 0.5;
                // Fed afresh from here, all the way in where nothing shows: while it waited
                // for the sheet it heard where a slide out of the frame starts, 435 off a
                // panel growing out of a menu, and that one jump kicked it ~2 dots wide
                // (filmed 2026-11-22).
                side.jelly = Jelly::default();
            }
            // Grown out of a menu it slides smooth, out and back (his pick 2026-11-21).
            side.out.go_with(if part.open { 1.0 } else { 0.0 }, now, if side.grow { motion::EFFECTS_SLOW } else { motion::SPATIAL });
            side.target = Some(part.open);
            shell.publish((part.on_event)(MenuEvent::Out(part.open)));
        }
        // Faded out on closing: the insides go.
        if s.alive && !self.open && s.alpha.value(now) <= 0.0 && !s.alpha.moving(now) {
            s.alive = false;
            s.fades.iter_mut().for_each(|f| f.set(0.0));
        }

        // Leaving with the side panel: as far right as it is (read from it, never a slide of
        // its own), cut at the frame.
        let shift = if s.leaving { s.side.as_ref().map_or(0.0, |d| (side::WIDTH + TUCK) * (1.0 - d.out.value(now))) } else { 0.0 };
        let (x, w, h, out) = (s.x.value(now) + shift, s.w.value(now), s.h.value(now), s.out.value(now));
        let room_right = s.frame.room.x + s.frame.room.width;
        let room_bottom = s.frame.room.y + s.frame.room.height;
        let (content, body) = boxes(x, w, h, out);
        let jelly = if smooth { 0.0 } else if self.open { JELLY_OPEN } else { JELLY_CLOSING };
        s.jelly.step(body.center(), now, jelly);
        let matrix = s.jelly.matrix();
        let shown = Rectangle { x, y: style::BAR, width: (room_right - x).clamp(0.0, w), height: (content.y + content.height - style::BAR).clamp(0.0, h) };
        // Down to the side panel under it, if apart: the menu takes the pointer there.
        let side_open = self.side.as_ref().is_some_and(|p| p.open) && s.side.is_some();
        let gap = if side_open { (live.y - shown.y - shown.height).max(0.0) } else { 0.0 };
        let hit = Rectangle { height: shown.height + gap, ..shown };
        // It takes the pointer while open, and while it still shows on its way in: the
        // pointer coming onto it then brings it back (his pick 2026-11-22: crossing the cog
        // from power into its menu shut it for 14 ms, filmed).
        let takes = self.open || (shown.width > 0.0 && shown.height > 0.0);
        s.look = Some(Look {
            card: content.shrink(PAD),
            takes,
            shown,
            hit,
            // Half the body's size from the insides' top left: their middle across, 0.6 of
            // their height down.
            pivot: Point::new(content.x + w / 2.0, content.y + (1.0 + EXTRA) / 2.0 * h),
            matrix,
        });

        // The side panel this picture: its jelly fed, its look, its height told (its
        // column under the menu: the list gives up the room, the switches stay put).
        let leaving = s.leaving;
        let mut side_panel = None;
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut()) {
            let out = side.out.value(now);
            // The jelly hears only its slide out of the frame: none for its top making room
            // or its growing out of a menu (his pick 2026-11-21, no wobble there).
            let centre = side_body(column, if side.grow || leaving { 1.0 } else { out }, 1.0, false).center();
            side.jelly.step(centre, now, JELLY_SIDE);
            let matrix = side.jelly.matrix();
            let body = side_body(live, out, matrix[2], side.grow);
            // Grown out of the menu: shown from the top down, the insides riding down
            // from behind it with its bottom. Where the menu is over it, shown only under
            // the menu (its top rising faster than a menu going back up keeps its insides
            // hidden behind it).
            let (down, drop) = if side.grow { ((live.height * out).clamp(0.0, live.height), live.height * (1.0 - out).max(0.0)) } else { (live.height, 0.0) };
            let over_it = shown.x < live.x + live.width && live.x < shown.x + shown.width;
            let from = if over_it { live.y.max(shown.y + shown.height) } else { live.y };
            // Shown (and taking the pointer) inside the room: the frame's edge strips under
            // the sheet keep theirs.
            let shown = Rectangle { x: body.x, y: from, width: (room_right - body.x).max(0.0), height: ((live.y + down).min(room_bottom) - from).max(0.0) };
            let top = (live.y + PAD).round();
            let content = Rectangle { x: (body.x + PAD).round(), y: (top - drop).round(), width: side::inside(), height: (live.y + live.height - PAD - top).max(0.0) };
            side.height = content.height;
            part.page.fit(&mut *side.page, side.height);
            side.look = Some(SideLook { shown, content, pivot: body.center(), matrix });
            if (out > 0.0 || side.out.moving(now) || side.jelly.moving()) && body.height > 0.5 {
                side_panel = Some(Panel { bounds: body, radius: style::ROUND_XL, jelly: matrix });
            }
        }

        // The bodies' picture, one blob: painted again only when something in it changed.
        let panel = Panel { bounds: body, radius: style::ROUND_XL, jelly: matrix };
        let on_sheet = Rectangle { x: s.left, y: style::BAR, width: room.width, height: room.height };
        let menu_area = whole(panel.reach(&shadow)).intersection(&on_sheet).filter(|_| out > 0.0 || moving(s));
        let side_area = side_panel.and_then(|p| whole(p.reach(&shadow)).intersection(&on_sheet));
        let panels: Vec<Panel> = menu_area.map(|_| panel).into_iter().chain(side_panel.filter(|_| side_area.is_some())).collect();
        let mut areas: Vec<Rectangle> = menu_area.into_iter().collect();
        if let Some(b) = side_area {
            areas.extend(menu_area.map_or_else(|| vec![b], |a| blob::less(b, a)));
        }
        s.picture = (!areas.is_empty()).then(|| Picture::keep(s.picture.take(), &s.frame, &panels, &areas, self.colours.frame, &shadow));

        // The parts that take the pointer: what shows of each, while open (Caelestia's mask).
        // The sheet is pinned right, so a change of width moves its left edge. The region
        // lands with the next picture, as the size asked now does (our exwlshellev holds
        // both for it), so it is laid from where that picture starts: never beside what it
        // covers, never over the edge strips under the sheet.
        let side_shown = self.side.as_ref().zip(s.side.as_ref()).filter(|(part, _)| part.open).and_then(|(_, side)| side.look).map(|l| l.shown);
        let parts: Vec<Rectangle> = [takes.then_some(hit), side_shown].into_iter().flatten().map(whole).filter(|r| r.width > 0.0 && r.height > 0.0).collect();
        let left = self.screen.width - ask.width;
        let zones: Vec<Rectangle> = parts.iter().map(|&r| r + Vector::new(-left, -style::BAR)).collect();
        if s.hit.as_ref() != Some(&zones) {
            s.hit = Some(zones.clone());
            shell.publish((self.on_event)(MenuEvent::Hit(zones)));
        }

        s.closed &= !self.open;
        if !self.open && !s.alive && out <= 0.0 && !s.out.moving(now) && !s.closed {
            s.closed = true;
            shell.publish((self.on_event)(MenuEvent::Closed));
        }
        let mut side_moving = false;
        let mut side_wake = None;
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut()) {
            side.closed &= !part.open;
            if !part.open && side.out.value(now) <= 0.0 && !side.out.moving(now) && !side.closed {
                side.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
            side_moving = side.target != Some(part.open) || side.out.moving(now) || side.jelly.moving() || part.page.moving(&*side.page, now);
            side_wake = part.page.wake(&*side.page, now).filter(|_| part.open);
        }
        let pages = self.pages.iter().zip(&s.pages).any(|((_, page), state)| page.moving(&**state, now));
        if pending || moving(s) || pages || side_moving {
            shell.request_redraw();
        } else if let Some(at) = self.pages[s.current].1.wake(&*s.pages[s.current], now).filter(|_| self.open).into_iter().chain(side_wake).min() {
            shell.request_redraw_at(at);
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Popout<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let tween = |m| Tween::new(0.0, m);
        tree::State::new(State {
            now: Instant::now(),
            pages: self.pages.iter().map(|(_, page)| page.new_state()).collect(),
            sizes: Vec::new(),
            frame: Frame::read(self.screen),
            target: None,
            out: tween(motion::SPATIAL),
            x: tween(motion::SPATIAL),
            w: tween(motion::SPATIAL),
            h: tween(motion::SPATIAL),
            alpha: tween(motion::EFFECTS),
            fades: vec![tween(motion::EFFECTS); self.pages.len()],
            current: self.current,
            alive: false,
            fresh: true,
            jelly: Jelly::default(),
            left: self.screen.width,
            before: self.screen.width,
            asked: None,
            hit: None,
            pointer: None,
            over: false,
            closed: false,
            leaving: false,
            look: None,
            picture: None,
            side: None,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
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
        // The side panel's state comes with it and goes with it; its page measures itself
        // here (its words, its cards) at the height it was last told.
        match &self.side {
            Some(part) => {
                let height = (column(&s.frame).height - 2.0 * PAD).max(0.0);
                let side = s.side.get_or_insert_with(|| SideState {
                    page: part.page.new_state(),
                    out: Tween::new(0.0, motion::SPATIAL),
                    target: None,
                    grow: false,
                    jelly: Jelly::default(),
                    height,
                    over: false,
                    closed: false,
                    look: None,
                });
                part.page.fit(&mut *side.page, side.height);
                part.page.size(&mut *side.page);
            }
            None => s.side = None,
        }
        layout::Node::new(limits.max())
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _viewport: &Rectangle) {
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
        let Some(look) = s.look else { return };
        let pointer = s.pointer;
        let on = |r: Rectangle| pointer.is_some_and(|p| r.contains(p));
        let page = s.current;
        let busy = s.alive && self.pages[page].1.busy(&*s.pages[page]);
        let over = busy || (look.takes && on(look.hit));
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(MenuEvent::Hover(over)));
        }
        // The side panel: the pointer on its shown part, not on the menu over it; its
        // insides hear it once it is out.
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut())
            && let Some(look) = side.look
        {
            let busy = part.page.busy(&*side.page);
            let on_side = busy || (part.open && !over && on(look.shown));
            if on_side != side.over {
                side.over = on_side;
                shell.publish((part.on_event)(MenuEvent::Hover(on_side)));
            }
            let rising = part.open && side.out.moving(now);
            let content = look.content;
            let at = pointer.filter(|_| busy || (on_side && !rising)).map(|p| Point::new(p.x - content.x, p.y - content.y));
            match part.page.update(&mut *side.page, event, at, now) {
                Reply::None => {}
                Reply::Used => {
                    shell.capture_event();
                    shell.invalidate_layout();
                    shell.request_redraw();
                }
                Reply::Pick(i) => {
                    shell.publish((part.on_event)(MenuEvent::Pick(i)));
                    shell.capture_event();
                }
                Reply::Close => {
                    shell.publish((part.on_event)(MenuEvent::Dismiss));
                    shell.capture_event();
                }
            }
        }
        // The page shown hears the pointer on the card (or held, wherever it is).
        let inside = busy || (self.open && look.card.intersection(&look.shown).is_some_and(on));
        let content = page_at(look.card, s.sizes[page]);
        let at = pointer.filter(|_| inside).map(|p| Point::new(p.x - content.x, p.y - content.y));
        match self.pages[page].1.update(&mut *s.pages[page], event, at, now) {
            Reply::None => {}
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

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let Some(look) = s.look else { return };
        let now = s.now;
        let o = Vector::new(layout.position().x - s.left, layout.position().y - style::BAR);
        for (area, dots) in s.picture.iter().flat_map(Picture::parts) {
            renderer.draw_pixels(*area + o, area.width as u32, dots.clone());
        }
        // The side panel's insides, under the menu's, fading with its slide.
        if let (Some(part), Some(side)) = (&self.side, &s.side)
            && let Some(l) = side.look
        {
            let alpha = side.out.value(now).clamp(0.0, 1.0);
            if alpha > 0.0 && l.shown.width > 0.0 {
                let shown = l.shown + o;
                renderer.with_stretch(shown, l.pivot + o, l.matrix, alpha, |r| {
                    r.with_layer(shown, |r| part.page.draw_in(&*side.page, r, l.content + o, shown, 1.0, now));
                });
            }
        }
        let alpha = s.alpha.value(now).clamp(0.0, 1.0);
        if alpha <= 0.0 || look.shown.height <= 0.0 {
            return;
        }
        let shown = look.shown + o;
        let card = Rectangle { x: look.card.x.round(), y: look.card.y.round(), width: look.card.width.round(), height: look.card.height.round() } + o;
        let ground = self.colours.ground;
        renderer.with_stretch(shown, look.pivot + o, look.matrix, 1.0, |r| {
            r.fill_quad(renderer::Quad { bounds: card, border: border::rounded(mp_ui::style::SECTION_CORNER), ..Default::default() }, Color { a: ground.a * alpha, ..ground });
            let Some(clip) = shown.intersection(&card) else { return };
            for (i, ((_, page), state)) in self.pages.iter().zip(&s.pages).enumerate() {
                let a = alpha * s.fades[i].value(now).clamp(0.0, 1.0);
                if a > 0.0 {
                    let content = page_at(look.card, s.sizes[i]) + o;
                    r.with_layer(clip, |r| page.draw_in(&**state, r, content, clip, a, now));
                }
            }
        });
    }

    fn mouse_interaction(&self, tree: &Tree, _layout: Layout<'_>, _cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        let menu = s.alive && self.pages[s.current].1.clickable(&*s.pages[s.current]);
        let side = self.side.as_ref().zip(s.side.as_ref()).is_some_and(|(part, side)| part.page.clickable(&*side.page));
        if menu || side { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }

    /// The side panel's page by its name, so what it keeps is read off it as it shuts
    /// (`menu::read`, `side::kept`).
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, _renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        if let Some(side) = tree.state.downcast_mut::<State>().side.as_mut() {
            operation.custom(Some(&side::id()), layout.bounds(), side.page.as_mut());
        }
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

    #[test]
    fn the_side_panel_makes_room_under_a_menu_over_it() {
        let column = Rectangle { x: 1000.0, y: style::BAR, width: side::WIDTH, height: 900.0 };
        // A menu all over the column, all the way out: up into its bottom by `JOIN`.
        let r = under(column, 1100.0, 200.0, 300.0, 1.0);
        assert_eq!((r.y, r.y + r.height), (style::BAR + 305.0 - JOIN, column.y + column.height));
        // Wider than the column, flush with its right: all of it too.
        assert_eq!(under(column, 986.0, 444.0, 300.0, 1.0).y, style::BAR + 305.0 - JOIN);
        // Half way out, half over it: half of half way less `JOIN`.
        assert_eq!(under(column, 900.0, 200.0, 300.0, 0.5).y, style::BAR + (305.0 / 2.0 - JOIN) / 2.0);
        // The first box `mp_ui::style::SECTION_GAP` under the menu's card: content bottom - PAD.
        assert_eq!(r.y + PAD - (style::BAR + 300.0 - PAD), mp_ui::style::SECTION_GAP);
        // Off the column (the clock's), or in the bar: none.
        assert_eq!(under(column, 400.0, 300.0, 300.0, 1.0), column);
        assert_eq!(under(column, 1100.0, 200.0, 300.0, 0.0), column);
    }
}
