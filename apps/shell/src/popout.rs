//! The top bar's menu (Caelestia Menus step 1 piece 6, his picks 2026-11-21): one per
//! screen, Caelestia's bar pop-out (caelestia-dots/shell @0e6da61,
//! `modules/bar/popouts/{Wrapper,ClipWrapper,Content}.qml`, `bar/Bar.qml` `checkPopout`,
//! `drawers/ContentWindow.qml` `popoutBg`) turned to our bar along the top: it grows
//! down out of the bar while the pointer rests on the clock, power, Bluetooth or the
//! speaker, glides along the bar from button to button, its old insides sliding out as the
//! new slide in (`row`), and slides back into the bar once the pointer leaves bar and menu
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
//! - Ours: nothing fades (his pick 2026-11-26, "just dont fade it at all": niri has no
//!   fade, and each part's insides are a sheet niri moves, `Renderer::with_sheet`); a new
//!   page slides in the way the pointer went, the old one out (his pick 2026-11-29: the
//!   music box's pages, `mp_ui::slide`), where Caelestia's cross-fade (Content's `Popout`).
//!   All the way in, the insides are gone, so the next open starts on its page.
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
//!   (`rightMargin`), its insides `drawer::PAD` in, not fading (Caelestia's `opacity`), cut at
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
//!
//! The notices' pop-ups share it too (Caelestia Menus step 4, his picks 2026-11-22):
//! Caelestia's notifications (`modules/notifications/{Wrapper,Content}.qml`,
//! `drawers/ContentWindow.qml` `notifsBg`, `drawers/Panels.qml`), a box in the top-right
//! corner, `side::WIDTH` wide against the screen's right edge, from under the bar's boxes:
//! - Its height is the cards' plus `PAD` round them, gliding on DefaultSpatial
//!   (`Behavior on implicitHeight`), so it grows down out of the bar and the frame as a
//!   card comes and closes up as one leaves; the cards hang from its top, the box's
//!   bottom showing them (filmed 2026-11-25: ~84 dots down in ~0.2 s, back in ~0.18 s).
//!   Its bottom grows out from `TUCK` above the column's top, as the menu's insides ride
//!   out from behind the bar. The cards keep their own bounce (his pick 5: in on
//!   `SPATIAL`, out on `SPATIAL_FAST`, `popups.rs`).
//! - The jelly: `deformAmount` 0.15 (PanelBg's default), the cards on the same matrix.
//! - Under a menu over its column, its top comes down under the menu's as the side
//!   panel's does (`under`, `JOIN`), read from where the menu is each picture: the two
//!   slide down and up as one shape (his pick 1), and a card arriving while the menu is
//!   out grows down out of it. Over the side panel, the side panel's top is its bottom
//!   (`NJOIN`: its first box 12 under the last card, his pick 2: Caelestia's order,
//!   `anchors.top: notifications.bottom`), gliding up as they leave. Joined either way,
//!   it moves smooth (SlowEffects, no jelly: "panels that join behave and space as one
//!   panel", 2026-11-22), and so does a menu over it.
//! - The pointer on the pop-ups holds their time (`popups.rs`); under a menu, the menu
//!   too (his catch: else they would jump up from under the pointer); over the side
//!   panel, the side panel too. Off all, the menu goes back into the bar and the pop-ups
//!   glide up into the corner.
//!
//! The tools share it too (Right Panel Split step 2, his picks 2026-11-26): Caelestia's
//! utilities (`modules/utilities/Wrapper.qml`, `drawers/ContentWindow.qml` `utilsBg`,
//! `drawers/Panels.qml`), a box in the bottom-right corner, `side::WIDTH` wide against the
//! screen's right edge and bottom, holding ordinary widgets (`tools`), not a `Page`:
//! - Its height is what it holds plus `PAD` round it, read each layout (a list inside
//!   gliding open, `mp_ui::grow`, grows it up with it).
//! - `out` on DefaultSpatial both ways, slid `(h + 5) x (1 - out)` behind the frame's
//!   bottom side (`anchors.bottomMargin: (-implicitHeight - 5) * offsetScale`), its insides
//!   `PAD` in, not fading, cut at the frame; they hear the pointer only once out.
//! - Its body reaches a fifth of its height more down past the screen (the menu's
//!   `EXTRA` the other way), so the jelly never lifts it off.
//! - Since the camera (2026-11-27, his ask) the body is not painted: only its insides
//!   rise out of the corner. Its place still sizes the sheet, holds them, cuts the side
//!   panel's bottom off over them and takes the pointer.
//! - The jelly: `deformAmount` 0.15 (no sidebar showing), fed the slide alone (the left
//!   panel's way: a list gliding open moves the body's middle too).

use std::any::Any;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::menu::{MenuEvent, Page, Reply};
use crate::motion::{self, Tween};
use crate::{side, style};
use mp_ui::blob::{self, Frame, Jelly, Panel, Picture, Shadow};
use mp_ui::drawer::{PAD, placed};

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
/// How far the side panel's top reaches up into the pop-ups' box over it: its first box
/// then sits `SECTION_GAP` under their last card, one panel (as under a menu, `JOIN`).
const NJOIN: f32 = PAD + PAD - mp_ui::style::SECTION_GAP;
/// The sheets each part's insides are painted on, once, where they rest; niri slides,
/// stretches and cuts them (`mp_ui::drawer::placed`). Stacked as asked in `draw`.
const SIDE: u32 = 0;
const NOTICES: u32 = 1;
const TOOLS: u32 = 2;
const OVER: u32 = 3;
const MENU: u32 = 4;
/// The side panel's foot (`side_pieces`), under the middles' ids (`MIDDLE` up).
const SIDE_FOOT: u32 = 64;
/// The bodies' solid middles, one flat sheet each under every part (`blob::middle`): the
/// menu's, the pop-ups' and the side panel's, `MIDDLE` up.
const MIDDLE: u32 = 5;
/// Caelestia's `deformAmount` for the bar's menu, open and closing.
const JELLY_OPEN: f32 = 0.15;
const JELLY_CLOSING: f32 = 0.1;
/// The side panel's (`sidebarBg`), and the pop-ups' (`notifsBg`, PanelBg's default).
const JELLY_SIDE: f32 = 0.03;
const JELLY_NOTICES: f32 = 0.15;
/// The tools' (`utilsBg`, with no sidebar showing).
const JELLY_TOOLS: f32 = 0.15;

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
    notices: Option<NoticesPart<'a, Message>>,
    /// A layer over the side panel's insides (`over`), and whether it holds a menu.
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

/// The tools on the sheet: open, their own events (hover, out, closed).
struct ToolsPart<'a, Message> {
    open: bool,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

/// The side panel on the menu's sheet: whether it is open, its own events (hover, out,
/// closed).
struct SidePart<'a, Message> {
    open: bool,
    on_event: Box<dyn Fn(MenuEvent) -> Message + 'a>,
}

/// The pop-ups on the menu's sheet: the cards (`popups::Popups`), showing while any
/// pops up; their own event (closed: no card and the box all the way in).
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
    /// (the tools' gears', `mp_ui::drop::layer`, placed by the sheet's own layout places,
    /// as a part inside reads them with `mp_ui::measured`), as `mp_ui::drawer`'s `over`. A menu goes here, never in a `stack` over the sheet:
    /// iced's `Stack` tells a lower layer the pointer has gone while it is over an upper
    /// one, and the panel would shut under its menu.
    /// While it holds a menu the whole sheet takes the pointer (a menu may reach past the
    /// part it came from: a click off it closes it), and the pointer on the menu holds
    /// the tools.
    pub fn over(self, layer: impl Into<Element<'a, Message>>) -> Self {
        Self { over: layer.into(), menu: true, ..self }
    }

    /// The side panel on the same sheet, out of the frame's right side: `view` laid out
    /// `side::inside()` wide and as tall as its column leaves (Right Panel Split step 3:
    /// ordinary widgets, the right panel's tabs and page).
    pub fn side(self, view: impl Into<Element<'a, Message>>, open: bool, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { side_view: view.into(), side: Some(SidePart { open, on_event: Box::new(on_event) }), ..self }
    }

    /// The pop-ups on the same sheet, out of the top-right corner.
    pub fn notices(self, page: Box<dyn Page + 'a>, on_event: impl Fn(MenuEvent) -> Message + 'a) -> Self {
        Self { notices: Some(NoticesPart { page, on_event: Box::new(on_event) }), ..self }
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
        let panel = Panel { bounds: body, radius: style::CORNER_EXTRA_LARGE, jelly };
        let reach = if any { panel.reach_any(shadow) } else { panel.reach(shadow) };
        reach.intersection(&self.below())
    }

    /// The pointer for what the side panel holds: on its shown part while it is open, moved
    /// back by how far its insides are drawn from where they were laid out; else none.
    fn side_cursor(&self, s: &State, layout: Layout<'_>) -> mouse::Cursor {
        let Some(l) = s.side.as_ref().and_then(|d| d.look).filter(|_| self.side.as_ref().is_some_and(|p| p.open)) else { return mouse::Cursor::Unavailable };
        let o = Vector::new(layout.position().x - s.left, layout.position().y - style::BAR);
        let Some(child) = layout.children().nth(2) else { return mouse::Cursor::Unavailable };
        let [(_, head, top), (_, _, foot)] = side_pieces(child.bounds(), l.shown + o, side_shift(&s.frame, l.content), l.content.y + l.content.height + o.y);
        // Over the foot, the foot's own slide.
        s.pointer.filter(|p| l.shown.contains(*p)).map_or(mouse::Cursor::Unavailable, |p| mouse::Cursor::Available(p + o - if p.y + o.y < head.y + head.height { top } else { foot }))
    }

    /// The sheet holding `r`: from its left to the screen's right edge, from the bar down.
    fn sheet(&self, r: Rectangle) -> Size {
        Size::new((self.screen.width - r.x.floor()).max(1.0), (r.y + r.height - style::BAR).ceil().max(1.0))
    }

    /// Each page's middle along a row of them in the bar's order, their insides two card
    /// paddings apart (each keeps its own as they pass): a swap slides along it, as
    /// `mp_ui::slide`'s view along its pages.
    fn row(&self, sizes: &[Size]) -> Vec<f32> {
        let mut order: Vec<usize> = (0..self.pages.len().min(sizes.len())).collect();
        order.sort_by(|&a, &b| self.pages[a].0.total_cmp(&self.pages[b].0));
        let mut at = vec![0.0; sizes.len()];
        let mut x = 0.0;
        for i in order {
            let w = sizes[i].width - 2.0 * INSET;
            at[i] = x + w / 2.0;
            x += w + 2.0 * style::PANEL_PAD;
        }
        at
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
    // The menu's bottom past its tuck (`boxes`' content bottom + 5, less the bar's edge),
    // less `JOIN`.
    lowered(column, share(column, x, w) * ((h + TUCK) * out - JOIN))
}

/// How much of a menu `w` wide at `x` is over the column, as a share of the narrower of
/// the two.
fn share(column: Rectangle, x: f32, w: f32) -> f32 {
    let across = (x + w).min(column.x + column.width) - x.max(column.x);
    (across / w.min(column.width).max(1.0)).clamp(0.0, 1.0)
}

/// `column` with its top `by` lower, never above its own top or past its bottom.
fn lowered(column: Rectangle, by: f32) -> Rectangle {
    let drop = by.clamp(0.0, column.height);
    Rectangle { y: column.y + drop, height: column.height - drop, ..column }
}

/// The pop-ups' box for cards `cards` tall in `column`: the cards, `PAD` round them, and
/// the `TUCK` its bottom grows out from; none with no card. Kept to the column.
fn notices_h(cards: f32, column: Rectangle) -> f32 {
    if cards > 0.0 { ((cards + 2.0 * PAD).ceil() + TUCK).min(column.height + TUCK) } else { 0.0 }
}

/// The pop-ups' body, its box `h` grown out of the top of `column` (under the bar's boxes,
/// or under the menu over it): its bottom `h - TUCK` under the column's top, its top a
/// tuck further up into the bar or the menu, so it never lifts off them.
fn notices_body(column: Rectangle, h: f32) -> Rectangle {
    Rectangle { y: column.y - 2.0 * TUCK, height: h + TUCK, ..column }
}

/// The side panel's body `out` of the frame (`grow`: out of the menu over it, top down),
/// the jelly squeezing it `m11` up and down: as tall as the column over the squeeze plus
/// 2, about its middle.
fn side_body(column: Rectangle, out: f32, m11: f32, grow: bool) -> Rectangle {
    let h = column.height / m11.max(0.01) + 2.0;
    let rest = Rectangle { x: column.x, y: column.center_y() - h / 2.0, width: column.width, height: h };
    if grow { Rectangle { height: h * out.max(0.0), ..rest } } else { Rectangle { x: column.x + (side::WIDTH + TUCK) * (1.0 - out), ..rest } }
}

/// Where the side panel's insides are laid out: its column's top left, `PAD` in, at rest
/// (all the way out, nothing over it). They are drawn where they are this picture, moved
/// from here (`side_shift`).
fn side_rest(frame: &Frame) -> Point {
    let column = column(frame);
    Point::new((column.x + PAD).round(), (column.y + PAD).round())
}

/// How far the side panel's insides are from where they were laid out (`side_rest`): its
/// slide, the menu or pop-ups over it, its growing out of a menu. Whole dots.
fn side_shift(frame: &Frame, content: Rectangle) -> Vector {
    let rest = side_rest(frame);
    Vector::new(content.x - rest.x, content.y - rest.y)
}

/// The side panel's two pieces (Fast Panel Motion chat 5), each `(sheet, shown, slide)`
/// in the popout's places: laid out once at full height (`rest`) and painted once, its
/// foot (`right::CARD_PAD` tall: the card's empty bottom band and round corners) slid to
/// the insides' live `bottom` and the rest slid with their top (`top`, `side_shift`) and
/// cut where the foot starts. A menu or the tools over the panel squeeze it exactly as
/// laying it out shorter did, with nothing painted again: laid out shorter every picture,
/// it was a whole repaint (2.6-3.5 ms; the menu over it ~195/s on the big screen,
/// self-drive 2026-11-29).
fn side_pieces(rest: Rectangle, shown: Rectangle, top: Vector, bottom: f32) -> [(Rectangle, Rectangle, Vector); 2] {
    let foot_h = crate::right::CARD_PAD.min(rest.height);
    let cut = rest.y + rest.height - foot_h;
    let foot = Vector::new(top.x, bottom - (rest.y + rest.height));
    let line = cut + foot.y;
    let head = Rectangle { height: cut - rest.y, ..rest };
    let head_shown = Rectangle { height: (line - shown.y).clamp(0.0, shown.height), ..shown };
    [(head, head_shown, top), (Rectangle { y: cut, height: foot_h, ..rest }, shown, foot)]
}

/// The tools' box round what they hold, `content` tall: `PAD` round it, whole dots.
fn tools_h(content: Size) -> f32 {
    (content.height + 2.0 * PAD).ceil()
}

/// The tools' box at rest, `h` tall: against the screen's right edge and its bottom, over
/// the frame's sides there (the side panel's way, `column`).
fn tools_rest(frame: &Frame, h: f32) -> Rectangle {
    Rectangle { x: frame.screen.width - side::WIDTH, y: frame.screen.height - h, width: side::WIDTH, height: h }
}

/// How far the tools' box is slid down behind the frame's bottom side, `out` of it.
fn tools_drop(rest: Rectangle, out: f32) -> f32 {
    (rest.height + TUCK) * (1.0 - out)
}

/// The tools' body `out` of the frame's bottom side, reaching `EXTRA` of its height more
/// down past the screen, so the jelly never lifts it off.
fn tools_body(rest: Rectangle, out: f32) -> Rectangle {
    Rectangle { y: rest.y + tools_drop(rest, out), height: (1.0 + EXTRA) * rest.height, ..rest }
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
    /// Over the pop-ups' column, with them showing under it: the pointer on them holds it.
    joined: bool,
    pivot: Point,
    matrix: [f32; 3],
    /// How far the insides are from where they rest on their sheet (all the way out, not
    /// leaving with the side panel), whole dots.
    slide: Vector,
}

/// The side panel's part of the state, made when it comes and dropped when it goes (each
/// open starts afresh, as its own surface did).
struct SideState {
    /// 0 behind the frame .. 1 out.
    out: Tween,
    /// The open last set going, once the sheet held it; growing out of the menu over it
    /// (opened under one), not sliding out of the frame.
    target: Option<bool>,
    grow: bool,
    jelly: Jelly,
    over: bool,
    closed: bool,
    look: Option<PartLook>,
}

/// The pop-ups' part of the state, made with the sheet (each sheet starts afresh, as
/// their own surface did).
struct NoticesState {
    page: Box<dyn Any>,
    /// The cards' height (`Page::size`), the box's height gliding to fit them
    /// (`notices_h`), and the height last set going, once the sheet held it.
    cards: f32,
    h: Tween,
    target: Option<f32>,
    jelly: Jelly,
    closed: bool,
    look: Option<PartLook>,
}

/// The tools' part of the state, made when they come and dropped when they go.
struct ToolsState {
    /// 0 behind the frame .. 1 out; the open last set going, once the sheet held it.
    out: Tween,
    target: Option<bool>,
    jelly: Jelly,
    over: bool,
    closed: bool,
    look: Option<ToolsLook>,
}

/// Where the tools are this picture, on the screen: the body, the part shown (inside the
/// room: it takes the pointer there), their slide down from rest (whole dots), the jelly.
#[derive(Clone, Copy)]
struct ToolsLook {
    body: Rectangle,
    shown: Rectangle,
    slide: f32,
    matrix: [f32; 3],
}

/// Where the side panel or the pop-ups are this picture, on the screen.
#[derive(Clone, Copy)]
struct PartLook {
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
    /// Where along the pages' row (`Popout::row`) the card shows: gliding to a new page's
    /// middle slides the old out and the new in.
    row: Tween,
    /// The page slid to; whether the insides are there at all (all the way in, they go);
    /// nothing placed yet.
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
    /// The bodies' middles, surely solid: flat boxes instead of dots (`blob::middle`).
    middles: Vec<Rectangle>,
    side: Option<SideState>,
    notices: Option<NoticesState>,
    tools: Option<ToolsState>,
    /// What the tools hold, as last laid out.
    tools_size: Size,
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
        let moving = |s: &State| [s.out, s.x, s.w, s.h, s.row].iter().any(|t| t.moving(now)) || s.jelly.moving();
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
        // The pop-ups the same way: their column under the menu as the side panel's is,
        // its top read from where the menu is; the side panel's column then under them
        // (`NJOIN`), read from their box's height now.
        let column = column(&s.frame);
        let menu_col = under(column, s.x.value(now), s.w.value(now), s.h.value(now), s.out.value(now));
        let menu_over = menu_col.y > column.y + 0.5;
        let notices_now = s.notices.as_ref().map_or(0.0, |n| n.h.value(now).max(0.0));
        let live = lowered(menu_col, notices_now - TUCK - NJOIN);
        let notices_want = s.notices.as_ref().map(|n| notices_h(n.cards, column));
        let notices_on = notices_now > 0.0 || notices_want.is_some_and(|h| h > 0.0);
        // The tools where they are now: their box at rest as tall as what they hold.
        let tools_rest_now = tools_rest(&s.frame, tools_h(s.tools_size));
        let tools_now = self.tools.as_ref().zip(s.tools.as_ref()).map(|(part, t)| {
            let still = t.target == Some(part.open) && !t.out.moving(now) && !t.jelly.moving();
            (tools_body(tools_rest_now, t.out.value(now)), t.jelly.matrix(), part.open, still)
        });
        // Its bottom on the tools' top where they show (Caelestia's `anchors.bottom:
        // utilities.top`): its last box 12 over their first, one panel (as under pop-ups,
        // `NJOIN`), read from where they are this picture.
        let live = tools_now.map_or(live, |(body, ..)| Rectangle { height: (live.height.min(body.y + NJOIN - live.y)).max(0.0), ..live });
        let side_now = self.side.as_ref().zip(s.side.as_ref()).map(|(part, side)| {
            let m = side.jelly.matrix();
            let still = side.target == Some(part.open) && !side.out.moving(now) && !side.jelly.moving();
            (side_body(live, side.out.value(now), m[2], side.grow), m, part.open, still)
        });

        // The sheet: what the body needs now (where it would start, while hidden) and,
        // with a target waiting, there too, room for any jelly while anything moves; the
        // side panel's the same, and while open where it rests at its tallest (no menu
        // over it).
        let notices_still = s.notices.as_ref().is_none_or(|n| n.target == notices_want && !n.h.moving(now) && !n.jelly.moving());
        let still = !pending && !moving(s) && side_now.is_none_or(|(.., still)| still) && notices_still && tools_now.is_none_or(|(.., still)| still);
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
        // The pop-ups': their body now while it shows, and its height to come.
        let notices_need = s.notices.as_ref().map(|n| {
            let now_body = (notices_now > 0.0 || n.h.moving(now)).then(|| self.need(notices_body(menu_col, notices_now), n.jelly.matrix(), !notices_still, &shadow)).flatten();
            let to = notices_want.filter(|&h| h > 0.0 && n.target != Some(h)).and_then(|h| self.need(notices_body(menu_col, h), blob::REST, true, &shadow));
            [now_body, to]
        });
        // The tools': their body now, and while open where it rests out.
        let tools_need = tools_now.map(|(body, m, open, still)| [self.need(body, m, !still, &shadow), open.then(|| self.need(tools_body(tools_rest_now, 1.0), blob::REST, true, &shadow)).flatten()]);
        let full = [now_need, goal]
            .into_iter()
            .chain(side_need.into_iter().flatten())
            .chain(notices_need.into_iter().flatten())
            .chain(tools_need.into_iter().flatten())
            .flatten()
            .reduce(|a, b| a.union(&b));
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
        // Over the pop-ups (going to be, or still), the same: they move as one panel.
        let side_out = self.side.as_ref().is_some_and(|p| p.open) || s.side.as_ref().is_some_and(|d| d.out.value(now) > 0.0 || d.out.moving(now));
        let smooth = side_out || (notices_on && (menu_over || (self.open && share(column, wanted.0, size.width) > 0.0)));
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
            // (Not with pop-ups between them: the menu goes back into the bar, as off all.)
            let with_side = !open
                && menu_over
                && notices_now <= 0.0
                && self.side.as_ref().is_some_and(|p| !p.open)
                && s.side.as_ref().is_some_and(|d| d.target == Some(true) && (!d.grow || d.out.value(now) >= 0.99));
            if with_side {
                s.leaving = true;
            } else {
                s.out.go_with(to, now, glide);
            }
            // A new page slides along the row with the card's glide; an open starts on it.
            let at = self.row(&s.sizes)[page];
            if open && !s.alive {
                s.alive = true;
                s.row.set(at);
            } else if s.alive && page != s.current {
                s.row.go_with(at, now, glide);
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
            if !part.open && !side.grow && !self.open && !s.leaving && s.out.value(now) > 0.0 && menu_over && notices_now <= 0.0 {
                s.leaving = true;
                s.out.set(s.out.value(now));
            }
            // Leaving with the menu: out of the frame's way, not back up into the menu.
            if s.leaving {
                side.grow = false;
            }
            if part.open && side.out.value(now) <= 0.0 {
                // Out of a menu right over it; under pop-ups it slides out of the frame,
                // as Caelestia's sidebar under its notifications.
                side.grow = menu_over && notices_now <= 0.0;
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
        // The pop-ups' box to its cards' height: growing once the sheet holds it, closing
        // up at once; alone on DefaultSpatial (Caelestia's), joined smooth.
        if let (Some(to), Some(n)) = (notices_want, s.notices.as_mut())
            && n.target != Some(to)
            && (to <= n.h.value(now) || holds(want))
        {
            n.h.go_with(to, now, if menu_over || side_out { motion::EFFECTS_SLOW } else { motion::SPATIAL });
            n.target = Some(to);
        }
        // The tools' the same as the side panel's (closing needs no room).
        if let (Some(part), Some(t)) = (&self.tools, s.tools.as_mut())
            && t.target != Some(part.open)
            && (!part.open || holds(want))
        {
            t.out.go(if part.open { 1.0 } else { 0.0 }, now);
            t.target = Some(part.open);
            shell.publish((part.on_event)(MenuEvent::Out(part.open)));
        }
        // All the way in on closing: the insides go. Open, a page's size changing keeps it
        // in the card (the row's ends follow it, `mp_ui::slide`'s way).
        if s.alive && !self.open && s.out.value(now) <= 0.0 && !s.out.moving(now) {
            s.alive = false;
        } else if s.alive {
            let at = self.row(&s.sizes)[s.current];
            s.row.follow(at);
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
        // The pop-ups this picture: their jelly fed (none while joined), their look, shown
        // from under the menu's card where it is over them down to their box's bottom,
        // inside the room. Under its card, not its padding: the first card sits 12 under
        // the menu's card, inside the menu's 16 (`JOIN`), so a cut at the padding took its
        // top 4 dots and round corners (his photo 2026-11-25; the side panel's first box
        // the same since step 3).
        let over_col = shown.x < column.x + column.width && column.x < shown.x + shown.width && shown.height > 0.0;
        let card_bottom = content.y + content.height - PAD;
        let mut notices_panel = None;
        let mut notices_shown = None;
        let mut cards_bottom = None;
        if let Some(n) = s.notices.as_mut().filter(|_| self.notices.is_some()) {
            let body = notices_body(menu_col, notices_now);
            n.jelly.step(body.center(), now, if menu_over || side_out { 0.0 } else { JELLY_NOTICES });
            let matrix = n.jelly.matrix();
            let from = if over_col { menu_col.y.max(card_bottom) } else { menu_col.y }.max(style::BAR);
            let bottom = (menu_col.y - TUCK + notices_now).min(room_bottom);
            let r = Rectangle { x: menu_col.x, y: from, width: (room_right - menu_col.x).max(0.0), height: (bottom - from).max(0.0) };
            let content = Rectangle { x: (menu_col.x + PAD).round(), y: (menu_col.y + PAD).round(), width: side::inside(), height: n.cards };
            n.look = Some(PartLook { shown: r, content, pivot: body.center(), matrix });
            cards_bottom = Some((content.y + n.cards).min(bottom));
            if (notices_now > 0.0 || n.h.moving(now) || n.jelly.moving()) && body.height > 0.5 {
                notices_panel = Some(Panel { bounds: body, radius: style::CORNER_EXTRA_LARGE, jelly: matrix });
            }
            notices_shown = Some(r).filter(|r| r.height > 0.0 && r.width > 0.0);
        }
        // Down to the pop-ups or the side panel under it, if apart: the menu takes the
        // pointer there.
        let side_open = self.side.as_ref().is_some_and(|p| p.open) && s.side.is_some();
        let next = notices_shown.map(|r| r.y).or(side_open.then_some(live.y));
        let gap = next.map_or(0.0, |y| (y - shown.y - shown.height).max(0.0));
        let hit = Rectangle { height: shown.height + gap, ..shown };
        // It takes the pointer while open, and while it still shows on its way in: the
        // pointer coming onto it then brings it back (his pick 2026-11-22: crossing the cog
        // from power into its menu shut it for 14 ms, filmed).
        let takes = self.open || (shown.width > 0.0 && shown.height > 0.0);
        s.look = Some(Look {
            card: content.shrink(PAD),
            takes,
            joined: over_col && notices_shown.is_some(),
            shown,
            hit,
            // Half the body's size from the insides' top left: their middle across, 0.6 of
            // their height down.
            pivot: Point::new(content.x + w / 2.0, content.y + (1.0 + EXTRA) / 2.0 * h),
            matrix,
            // At rest all the way out of the bar (`boxes` at `out` 1), not slid right.
            slide: Vector::new(shift.round(), (content.y - style::BAR_HANG).round()),
        });

        // The side panel this picture: its jelly fed, its look, its height told (its
        // column under the menu: the list gives up the room, the switches stay put).
        let leaving = s.leaving;
        let mut side_panel = None;
        if let (Some(_), Some(side)) = (&self.side, s.side.as_mut()) {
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
            let from = if over_it { live.y.max(card_bottom) } else { live.y };
            // Under pop-ups, shown only under their last card (as under a menu's card).
            let from = cards_bottom.filter(|_| notices_shown.is_some()).map_or(from, |b| from.max(b));
            // Shown (and taking the pointer) inside the room: the frame's edge strips under
            // the sheet keep theirs.
            let shown = Rectangle { x: body.x, y: from, width: (room_right - body.x).max(0.0), height: ((live.y + down).min(room_bottom) - from).max(0.0) };
            let top = (live.y + PAD).round();
            let content = Rectangle { x: (body.x + PAD).round(), y: (top - drop).round(), width: side::inside(), height: (live.y + live.height - PAD - top).max(0.0) };
            side.look = Some(PartLook { shown, content, pivot: body.center(), matrix });
            if (out > 0.0 || side.out.moving(now) || side.jelly.moving()) && body.height > 0.5 {
                side_panel = Some(Panel { bounds: body, radius: style::CORNER_EXTRA_LARGE, jelly: matrix });
            }
        }

        // The tools this picture: the jelly fed their slide alone, their look, shown (and
        // taking the pointer) inside the room: the corner's strip under the sheet keeps its
        // own. No body is painted for them: only what they hold (the camera) rises out of
        // the corner (his ask 2026-11-27: "i dont want it to be inside of a panel - just
        // the camera itself comes up"); the body's place still holds them and reaches down
        // to the corner's strip, so the pointer never crosses a gap on its way up.
        if let (Some(_), Some(t)) = (&self.tools, s.tools.as_mut()) {
            let out = t.out.value(now);
            let slide = tools_drop(tools_rest_now, out);
            t.jelly.step(Point::new(0.0, slide), now, JELLY_TOOLS);
            let matrix = t.jelly.matrix();
            let body = tools_body(tools_rest_now, out);
            let top = body.y.max(style::BAR);
            let shown = Rectangle { x: body.x, y: top, width: (room_right - body.x).max(0.0), height: (room_bottom - top).max(0.0) };
            t.look = Some(ToolsLook { body, shown, slide: slide.round(), matrix });
        }

        // The bodies' picture, one blob: painted again only when something in it changed.
        let panel = Panel { bounds: body, radius: style::CORNER_EXTRA_LARGE, jelly: matrix };
        let on_sheet = Rectangle { x: s.left, y: style::BAR, width: room.width, height: room.height };
        let menu_panel = (out > 0.0 || moving(s)).then_some(panel);
        let mut panels = Vec::new();
        let mut areas = Vec::new();
        let mut taken = Vec::new();
        let mut middles = Vec::new();
        for p in [menu_panel, notices_panel, side_panel].into_iter().flatten() {
            if let Some(a) = whole(p.reach(&shadow)).intersection(&on_sheet) {
                panels.push(p);
                areas.extend(blob::less(a, &taken));
                taken.push(a);
                middles.extend(blob::middle(&p).and_then(|m| m.intersection(&a)));
            }
        }
        // Dots only round the edges, each solid middle one flat box (`draw`), as the drawers':
        // painted whole, the side panel under a menu took 2-3.3 ms a picture on the big
        // screen and missed one picture in four (measured 2026-11-29).
        let areas: Vec<Rectangle> = areas.into_iter().flat_map(|a| blob::less(a, &middles)).collect();
        s.middles = middles;
        s.picture = (!areas.is_empty()).then(|| Picture::keep(s.picture.take(), &s.frame, &panels, &areas, self.colours.surface, &shadow));

        // The parts that take the pointer: what shows of each, while open (Caelestia's mask).
        // The sheet is pinned right, so a change of width moves its left edge. The region
        // lands with the next picture, as the size asked now does (our exwlshellev holds
        // both for it), so it is laid from where that picture starts: never beside what it
        // covers, never over the edge strips under the sheet.
        let side_shown = self.side.as_ref().zip(s.side.as_ref()).filter(|(part, _)| part.open).and_then(|(_, side)| side.look).map(|l| l.shown);
        let left = self.screen.width - ask.width;
        let tools_shown = self.tools.as_ref().zip(s.tools.as_ref()).filter(|(part, _)| part.open).and_then(|(_, t)| t.look).map(|l| l.shown);
        // A menu on the layer over the sheet: all of it (a click off the menu closes it).
        let whole_sheet = self.menu.then_some(Rectangle { x: left, y: style::BAR, width: ask.width, height: ask.height });
        let parts: Vec<Rectangle> = [takes.then_some(hit), notices_shown, side_shown, tools_shown, whole_sheet].into_iter().flatten().map(whole).filter(|r| r.width > 0.0 && r.height > 0.0).collect();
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
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut()) {
            side.closed &= !part.open;
            if !part.open && side.out.value(now) <= 0.0 && !side.out.moving(now) && !side.closed {
                side.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
            side_moving = side.target != Some(part.open) || side.out.moving(now) || side.jelly.moving();
        }
        // The pop-ups: closed once no card is left and the box is all the way in; their
        // cards' times wake it.
        let mut notices_moving = false;
        let mut notices_wake = None;
        if let (Some(part), Some(n)) = (&self.notices, s.notices.as_mut()) {
            let page_moving = part.page.moving(&*n.page, now);
            let gone = n.cards <= 0.0 && notices_now <= 0.0 && !n.h.moving(now) && !page_moving;
            n.closed &= gone;
            if gone && !n.closed {
                n.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
            notices_moving = n.target != notices_want || n.h.moving(now) || n.jelly.moving() || page_moving;
            notices_wake = part.page.wake(&*n.page, now);
        }
        // The tools: closed once all the way in.
        let mut tools_moving = false;
        if let (Some(part), Some(t)) = (&self.tools, s.tools.as_mut()) {
            t.closed &= !part.open;
            if !part.open && t.out.value(now) <= 0.0 && !t.out.moving(now) && !t.closed {
                t.closed = true;
                shell.publish((part.on_event)(MenuEvent::Closed));
            }
            tools_moving = t.target != Some(part.open) || t.out.moving(now) || t.jelly.moving();
        }
        let pages = self.pages.iter().zip(&s.pages).any(|((_, page), state)| page.moving(&**state, now));
        if pending || moving(s) || pages || side_moving || notices_moving || tools_moving {
            shell.request_redraw();
        } else if let Some(at) = self.pages[s.current].1.wake(&*s.pages[s.current], now).filter(|_| self.open).into_iter().chain(notices_wake).min() {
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
            row: tween(motion::SPATIAL),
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
            middles: Vec::new(),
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
        // The side panel's state comes with it and goes with it; what it holds is laid out
        // below at the height its column last left it.
        match &self.side {
            Some(_) => {
                s.side.get_or_insert_with(|| SideState {
                    out: Tween::new(0.0, motion::SPATIAL),
                    target: None,
                    grow: false,
                    jelly: Jelly::default(),
                    over: false,
                    closed: false,
                    look: None,
                });
            }
            None => s.side = None,
        }
        // The pop-ups' cards measure themselves (new ones set going, gone ones flying out).
        match &self.notices {
            Some(part) => {
                let n = s.notices.get_or_insert_with(|| NoticesState { page: part.page.new_state(), cards: 0.0, h: Tween::new(0.0, motion::SPATIAL), target: None, jelly: Jelly::default(), closed: false, look: None });
                n.cards = part.page.size(&mut *n.page).height;
            }
            None => s.notices = None,
        }
        let room = limits.max();
        // The tools' state comes and goes with them; what they hold is laid out at rest,
        // its slide only drawn (`draw`).
        match &self.tools {
            Some(_) => {
                s.tools.get_or_insert_with(|| ToolsState { out: Tween::new(0.0, motion::SPATIAL), target: None, jelly: Jelly::default(), over: false, closed: false, look: None });
            }
            None => s.tools = None,
        }
        let frame = s.frame;
        let most = Size::new(side::inside(), (column(&frame).height - 2.0 * PAD).max(0.0));
        // The layer over the sheet, from its top left (the sheet's own layout places).
        let over = self.over.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, room));
        let tools = self.tools_view.as_widget_mut().layout(&mut tree.children[1], renderer, &layout::Limits::new(Size::ZERO, most));
        let size = tools.size();
        tree.state.downcast_mut::<State>().tools_size = size;
        let at = tools_rest(&frame, tools_h(size));
        let tools_at = Point::new(at.x + PAD - (self.screen.width - room.width), at.y + PAD - style::BAR);
        // The side panel's insides at rest, as wide as its boxes and as tall as its column
        // with nothing over it: a menu or the tools over it squeeze it by sliding its two
        // pieces (`side_pieces`), never by laying it out again.
        let fit = Size::new(side::inside(), (column(&frame).height - 2.0 * PAD).max(0.0));
        let side = self.side_view.as_widget_mut().layout(&mut tree.children[2], renderer, &layout::Limits::new(Size::ZERO, fit));
        let rest = side_rest(&frame);
        let side_at = Point::new(rest.x - (self.screen.width - room.width), rest.y - style::BAR);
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
        // The layer over the side panel hears the pointer first, as a stack's top layer
        // does: a press it takes stops there, and where it shows something the parts
        // below are not under the pointer (they still hold the panel open).
        let over_at = layout.children().next().expect("over");
        self.over.as_widget_mut().update(&mut tree.children[0], event, over_at, cursor, renderer, clipboard, shell, viewport);
        if shell.is_event_captured() {
            return;
        }
        let covered = self.over.as_widget().mouse_interaction(&tree.children[0], over_at, cursor, viewport, renderer) != mouse::Interaction::None;
        let Some(look) = s.look else { return };
        let pointer = s.pointer;
        let on = |r: Rectangle| pointer.is_some_and(|p| r.contains(p));
        let page = s.current;
        let busy = s.alive && self.pages[page].1.busy(&*s.pages[page]);
        let on_menu = look.takes && on(look.hit);
        // The pop-ups: the pointer on their shown part, not on the menu over them; from
        // the menu down onto them joined under it, the menu stays (his pick 6).
        let on_notices = !on_menu && s.notices.as_ref().and_then(|n| n.look).is_some_and(|l| l.shown.height > 0.0 && on(l.shown));
        let over = busy || on_menu || (look.takes && look.joined && on_notices);
        if over != s.over {
            s.over = over;
            shell.publish((self.on_event)(MenuEvent::Hover(over)));
        }
        // Their cards hear it there (held, wherever it is): it holds their time.
        if let (Some(part), Some(n)) = (&self.notices, s.notices.as_mut())
            && let Some(l) = n.look
        {
            let busy = part.page.busy(&*n.page);
            let at = pointer.filter(|_| (busy || on_notices) && !covered).map(|p| Point::new(p.x - l.content.x, p.y - l.content.y));
            if let Reply::Used = part.page.update(&mut *n.page, event, at, now) {
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        // The side panel: the pointer on its shown part, not on the menu over it, or on
        // the pop-ups over it (they hold it too); what it holds hears it on its own part
        // once it is out, from the pointer the compositor last told, less how far it is
        // drawn from where it was laid out (`side_shift`).
        let left = s.left;
        let frame = s.frame;
        if let (Some(part), Some(side)) = (&self.side, s.side.as_mut())
            && let Some(look) = side.look
        {
            let own = part.open && !over && on(look.shown);
            let on_side = own || (part.open && !over && on_notices);
            if on_side != side.over {
                side.over = on_side;
                shell.publish((part.on_event)(MenuEvent::Hover(on_side)));
            }
            let rising = part.open && side.out.moving(now);
            let shift = side_shift(&frame, look.content);
            let at = pointer.filter(|_| own && !rising && !covered).map(|p| p + Vector::new(layout.position().x - left, layout.position().y - style::BAR) - shift);
            let cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            let child = layout.children().nth(2).expect("side");
            self.side_view.as_widget_mut().update(&mut tree.children[2], event, child, cursor, renderer, clipboard, shell, viewport);
        }
        // The tools: the pointer on their shown part, or on a menu of theirs on the layer
        // over the sheet; what they hold hears it on their part once they are out, from
        // the pointer the compositor last told (the sheet's own may be off: `pointer`).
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
        // The page shown hears the pointer on the card (or held, wherever it is).
        let inside = busy || (self.open && look.card.intersection(&look.shown).is_some_and(on));
        let content = page_at(look.card, s.sizes[page]) + Vector::new((self.row(&s.sizes)[page] - s.row.value(now)).round(), 0.0);
        let at = pointer.filter(|_| inside && !covered).map(|p| Point::new(p.x - content.x, p.y - content.y));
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
        let Some(look) = s.look else { return };
        let now = s.now;
        let o = Vector::new(layout.position().x - s.left, layout.position().y - style::BAR);
        for (area, dots) in s.picture.iter().flat_map(Picture::parts) {
            renderer.draw_pixels(*area + o, area.width as u32, dots.clone());
        }
        for (id, m) in (MIDDLE..).zip(&s.middles).filter(|_| s.picture.is_some()) {
            renderer.fill_sheet(id, *m + o, self.colours.surface);
        }
        // Each part's insides on a sheet of their own, painted once where they rest (as laid
        // out) and placed by niri: slid, stretched by the jelly, cut to what shows
        // (`mp_ui::drawer::placed`; nothing fades). Stacked as asked: the side panel, the
        // pop-ups, the tools, the layer over them, the menu on top.
        if let (Some(_), Some(side)) = (&self.side, &s.side)
            && let Some(l) = side.look
            && l.shown.width > 0.0
            && l.shown.height > 0.0
        {
            let child = layout.children().nth(2).expect("side");
            let rest = child.bounds();
            let cursor = self.side_cursor(s, layout);
            let pieces = side_pieces(rest, l.shown + o, side_shift(&s.frame, l.content), l.content.y + l.content.height + o.y);
            for (id, (sheet, shown, slide)) in [SIDE, SIDE_FOOT].into_iter().zip(pieces) {
                let place = placed(sheet, shown, slide, l.pivot + o, l.matrix);
                renderer.with_sheet(id, sheet, place, |r| self.side_view.as_widget().draw(&tree.children[2], r, theme, style, child, cursor, &rest));
            }
        }
        // The pop-ups' cards, hanging from their box's top: at rest from the column's top
        // (nothing over it) down to the room's bottom, slid down under a menu over them.
        if let (Some(part), Some(n)) = (&self.notices, &s.notices)
            && let Some(l) = n.look
            && l.shown.height > 0.0
        {
            let (col, room) = (column(&s.frame), s.frame.room);
            let slide = Vector::new(0.0, l.content.y - (col.y + PAD).round());
            let rest = Rectangle { x: col.x, y: col.y, width: (room.x + room.width - col.x).max(1.0), height: (room.y + room.height - col.y).max(1.0) } + o;
            renderer.with_sheet(NOTICES, rest, placed(rest, l.shown + o, slide, l.pivot + o, l.matrix), |r| part.page.draw_in(&*n.page, r, l.content - slide + o, rest, 1.0, now));
        }
        // The tools' insides at rest, slid down by their slide, stretched with the body.
        if let (Some(_), Some(t)) = (&self.tools, &s.tools)
            && let Some(l) = t.look
            && l.shown.height > 0.0
        {
            let child = layout.children().nth(1).expect("tools");
            let rest = child.bounds();
            let place = placed(rest, l.shown + o, Vector::new(0.0, l.slide), l.body.center() + o, l.matrix);
            renderer.with_sheet(TOOLS, rest, place, |r| self.tools_view.as_widget().draw(&tree.children[1], r, theme, style, child, cursor, &rest));
        }
        // The layer over the side panel, never cut to it: a sheet over the parts (a window's
        // own drawing lies under every sheet), only while it holds a menu.
        let all = layout.bounds();
        if self.menu {
            let over_at = layout.children().next().expect("over");
            renderer.with_sheet(OVER, all, placed(all, all, Vector::ZERO, all.center(), blob::REST), |r| self.over.as_widget().draw(&tree.children[0], r, theme, style, over_at, cursor, &all));
        }
        if look.shown.height <= 0.0 {
            return;
        }
        // The menu's card and its pages at rest (all the way out), on a sheet as wide as the
        // window, so the card gliding repaints only where it went; the pages side by side
        // along their row, the card showing its part of it.
        let rest = Rectangle { x: look.card.x.round(), y: look.card.y.round(), width: look.card.width.round(), height: look.card.height.round() } - look.slide;
        let card = rest + o;
        let ground = self.colours.surface_container;
        let (row, view) = (self.row(&s.sizes), s.row.value(now));
        renderer.with_sheet(MENU, all, placed(all, look.shown + o, look.slide, look.pivot + o, look.matrix), |r| {
            r.fill_quad(renderer::Quad { bounds: card, border: border::rounded(mp_ui::style::SECTION_CORNER), ..Default::default() }, ground);
            for (i, ((_, page), state)) in self.pages.iter().zip(&s.pages).enumerate() {
                let content = page_at(look.card - look.slide, s.sizes[i]) + Vector::new((row[i] - view).round(), 0.0) + o;
                if content.intersects(&card) {
                    r.with_layer(card, |r| page.draw_in(&**state, r, content, card, 1.0, now));
                }
            }
        });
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
        let menu = s.alive && self.pages[s.current].1.clickable(&*s.pages[s.current]);
        let notices = self.notices.as_ref().zip(s.notices.as_ref()).is_some_and(|(part, n)| part.page.clickable(&*n.page));
        if menu || notices { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }

    /// The layer over the side panel (a long menu's scroll), the tools (their lists) and
    /// the side panel (its lists' scroll spots, read as it shuts and put back).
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

    #[test]
    fn side_pieces_squeeze_from_the_top_and_from_the_bottom() {
        let rest = Rectangle { x: 10.0, y: 100.0, width: 398.0, height: 1000.0 };
        let shown = Rectangle { x: 0.0, y: 0.0, width: 430.0, height: 2000.0 };
        let foot = crate::right::CARD_PAD;
        // A menu over it: the top rides down 300, the foot stays at the bottom and the
        // rest shows down to where the foot starts.
        let [(head, head_shown, top), (sheet, _, slide)] = side_pieces(rest, shown, Vector::new(0.0, 300.0), 1100.0);
        assert_eq!((head.y, head.height, top.y), (100.0, 1000.0 - foot, 300.0));
        assert_eq!((sheet.y, sheet.height, slide.y), (1100.0 - foot, foot, 0.0));
        assert_eq!(head_shown.y + head_shown.height, 1100.0 - foot);
        // The tools under it: the bottom rises 200 and the rest is cut there.
        let [(_, head_shown, top), (_, _, slide)] = side_pieces(rest, shown, Vector::ZERO, 900.0);
        assert_eq!((top.y, slide.y, head_shown.y + head_shown.height), (0.0, -200.0, 900.0 - foot));
    }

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

    #[test]
    fn pop_ups_and_the_side_panel_stack_one_panel() {
        let column = Rectangle { x: 1000.0, y: style::BAR_HANG, width: side::WIDTH, height: 900.0 };
        let gap = mp_ui::style::SECTION_GAP;
        // At rest the box ends 16 under its cards (they start 16 under its column's top).
        let cards = 100.0;
        let h = notices_h(cards, column);
        let body = notices_body(column, h);
        assert_eq!(body.y + body.height, column.y + PAD + cards + PAD);
        // The side panel under them: its first box 12 under their last card.
        let side = lowered(column, h - TUCK - NJOIN);
        assert_eq!(side.y + PAD - (column.y + PAD + cards), gap);
        // No pop-ups: no box, and the side panel's column as it was.
        assert_eq!(notices_h(0.0, column), 0.0);
        assert_eq!(lowered(column, -TUCK - NJOIN), column);
        // Under a menu all over the column: the first card 12 under the menu's card.
        let col = under(column, 1100.0, 200.0, 300.0, 1.0);
        assert_eq!(col.y + PAD - (style::BAR_HANG + 300.0 - PAD), gap);
        // The tools: at rest against the bottom, hidden a tuck under it, the jelly's room
        // below the screen.
        let frame = Frame::read(Size::new(2560.0, 1440.0));
        let rest = tools_rest(&frame, tools_h(Size::new(side::inside(), 300.0)));
        assert_eq!((rest.y, rest.height, rest.x + rest.width), (1440.0 - 332.0, 332.0, 2560.0));
        assert_eq!(tools_body(rest, 1.0).y, rest.y);
        assert!(tools_body(rest, 1.0).y + tools_body(rest, 1.0).height > 1440.0);
        assert_eq!(tools_body(rest, 0.0).y, 1440.0 + TUCK);
        // Too many cards for the screen: the box stops at its bottom.
        assert_eq!(notices_body(column, notices_h(5000.0, column)).y + notices_body(column, notices_h(5000.0, column)).height, column.y + column.height);
    }
}
