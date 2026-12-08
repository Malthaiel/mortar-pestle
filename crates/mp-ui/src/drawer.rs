//! The top box, holding any widgets: the music box. Since Caelestia Menus step 2 (his
//! picks 2026-11-21) Caelestia's dashboard (caelestia-dots/shell @0e6da61,
//! `modules/dashboard/Wrapper.qml`, `drawers/ContentWindow.qml` `dashBg`) under our top
//! bar: it grows down out of the bar's middle, overshoots a little and settles, and goes
//! back up into it on the same move. Its body is the frame's colour melted into the bar
//! (`blob`) under Caelestia's one shadow; its content, `PAD` in, rides with it; the jelly
//! stretches both. Before, it slid in whole from behind the
//! bar and floated `BAR_GAP` under it (`.hung`), and waited 200 ms to close.
//!
//! Caelestia's numbers:
//! - `out` (1 - its `offsetScale`) on DefaultSpatial (`motion::SPATIAL`), the same
//!   both ways.
//! - The box (content and `PAD`) at `(-h - 5) x (1 - out)` from under the bar's boxes
//!   (Wrapper's `topMargin`), centred on the screen, cut at the bar's edge.
//! - Caelestia fades the content with the slide; ours doesn't (his pick 2026-11-26, "just
//!   dont fade it at all": niri can't fade a sheet, below).
//! - The body is the box itself (no `extraWidth`), its corners `CORNER_EXTRA_LARGE` (`PanelBg`).
//! - The jelly: `deformAmount` 0.1 both ways, fed the body's centre; the content takes the
//!   same matrix about that centre (`dashboard.transform: dashBg.deformMatrix`).
//! - Only the part shown takes the pointer, and only while open (`Regions.qml`).
//!
//! Ours: the body moves on the exact slide, the content on whole dots (the CPU renderer
//! leaves a part-covered edge dot behind as a line), half a dot apart at most while it
//! moves, none at rest.
//!
//! Material (Material Look step 8, his picks 2026-12-01): already Material's standard
//! side sheet in colour (the frame's `surface`, no scrim; material-components-android
//! `sidesheet` tokens) and a sheet's corner (28, `extra-large`, which also keeps the
//! even gap round its 12-cornered boxes 16 in). It slides on default spatial both ways
//! and keeps the jelly, his picks over Compose's drawer (it shuts on fast-effects and
//! never stretches). The shadow is the frame's (`blob::Shadow`): it changes only with
//! the frame's own step.
//!
//! Fast at every size (Fast Panel Motion, his pick 2026-11-26): the content and `.over`'s
//! menus are painted at rest onto a sheet of their own (`Renderer::with_sheet`), and niri
//! slides, stretches and cuts that sheet, so a moving box is painted again only where
//! what it holds changes; the body's solid middle is one dot of its colour niri stretches
//! (`fill_sheet`); we paint only the body's edge ring each picture (`blob`). Before, the
//! whole box was painted and bent every picture: a full-size left panel slid at 36 a
//! second on the 3440 x 1440 screen (measured 2026-11-26). A motion out of nothing starts
//! a picture late (`State::wait`), once its sheet is painted.
//!
//! The surface starts at the bar's edge (it keeps clear of the bar's reserved edge), is
//! centred by the compositor (whole halves: smithay's `LayerMap::arrange`, which also cuts
//! it to the screen), and holds at least `room`: the body's melt, shadow and any jelly.
//! The box tells where it is (`Event::Hit`) so the program lets the pointer through
//! everywhere else.
//!
//! `.left()`: out of the frame's left side instead, Caelestia's sidebar mirrored
//! (`modules/sidebar/Wrapper.qml`, `drawers/ContentWindow.qml` `sidebarBg`, as the
//! shell's side panel ports it on the right, `popout.rs`): the left panel (Calendar Panel
//! plan step 2). A column as wide as its content and `PAD` (`left_column`): against the
//! screen's left edge and down to its bottom, over the frame's sides there (the same grey,
//! so its boxes sit `PAD` from what shows, the right panel's fix: his ask 2026-11-22),
//! from under the bar's boxes (`style::BAR_HANG`); slid `(w + 5) x (1 - out)` behind the
//! screen's edge; its body as tall as the column over the jelly's squeeze, plus 2
//! (`panel.height / m22 + 2`), about its middle; the jelly 0.03. It takes the pointer only
//! inside the room, so the left edge's strip keeps working. Its surface runs from the
//! screen's left edge (`left_room`).
//!
//! `.full(true)` on `.left()`: the box glides (`motion::SPATIAL`) from its column to
//! `left_full`, across to the frame's right side, `FULL_GAP` from the bar's edge, the
//! right side and the bottom, still melted into the frame's left side (Left Panel Full Size,
//! his picks 2026-11-26), and back again on `.full(false)`. The content is laid out at
//! the size it is going to and rides the box's top; the grow feeds no jelly (only the
//! slide does). `Event::Sized` once it has got there, so the program can narrow its
//! surface again after a shrink.
//!
//! `.bottom()`: up out of the frame's bottom side instead, Caelestia's launcher
//! (`modules/launcher/Wrapper.qml`, `drawers/ContentWindow.qml` `launcherBg`, Caelestia
//! Menus step 5, 2026-12-07): the Start menu. The music box mirrored: centred, its bottom
//! on the screen's bottom edge over the frame's bottom side (the same grey, so the
//! content sits `PAD` from what shows, the left panel's rule), slid `(h + 5) x (1 - out)`
//! down behind it on default spatial both ways, the jelly 0.1 (the launcher's
//! `deformAmount`), no fade (as the music box, his pick 2026-11-26). Its height glides
//! (`motion::SPATIAL`, bottom held) when the content changes size (fewer matches), as
//! Caelestia's list does. Its surface (`bottom_room`) sits on the screen's bottom edge.
//!
//! `.over(layer)`: a layer from the content's top left to the surface's far corner,
//! drawn over the content and never cut to the box, for menus taller than the box
//! (the music box's main page is about 300 tall; a song's menu with your playlists
//! runs longer). Placed by the content's corner, so a menu set at a place in the
//! content stays there when the surface changes size.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay, renderer};
use iced::time::Instant;
use iced::{Element, Event as IcedEvent, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::blob::{self, Frame, Jelly, Panel, Picture, Shadow};
use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style::{self, SPACE_200};

/// The gap from the box's edge to its content all round: Caelestia's dashboard's
/// `Tokens.padding.large` (`modules/dashboard/Content.qml` at `0e6da61`), his pick
/// 2026-11-21 (`style::MENU_PAD`'s 8 before), the top as the sides (Caelestia's top is
/// 6 inside its 10 frame; ours joins the bar, his pick again in step 2's planning).
pub const PAD: f32 = SPACE_200;

/// The music box's content width (Music Tab Redesign step 2): the shell's music box
/// lays its pages out this wide. Even, so the box sits on the same dot in a surface the
/// compositor centres and in one spanning the screen.
pub const MUSIC: f32 = 1440.0;

/// How far behind the bar's edge it hides when shut (Wrapper's `- 5`).
const TUCK: f32 = 5.0;
/// Caelestia's `deformAmount` for the dashboard, opening and closing, and the sidebar's.
const JELLY: f32 = 0.1;
const JELLY_SIDE: f32 = 0.03;

/// The drawer's sheets on its surface (`Renderer::with_sheet`): the body's solid middle
/// under the content.
const MIDDLE: u32 = 0;
const INSIDES: u32 = 1;

/// Where the box grows out of.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    /// Down out of the bar's middle (the music box).
    Top,
    /// Out of the frame's left side (the left panel).
    Left,
    /// Up out of the frame's bottom side (the Start menu).
    Bottom,
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    /// The pointer on the box's shown part or off it.
    Hover(bool),
    /// The part of the surface that should take the pointer.
    Hit(Rectangle),
    /// Shut and drawn away: the surface can go.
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

/// `content` in the top box, `open` or closing, on a screen `screen` big.
pub fn drawer<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, open: bool, screen: Size, colours: Colours, on_event: impl Fn(Event) -> Message + 'a) -> Drawer<'a, Message> {
    Drawer { content: content.into(), over: iced::widget::space().into(), open, screen, colours, on_event: Box::new(on_event), edge: Edge::Top, full: false }
}

impl<'a, Message: 'a> Drawer<'a, Message> {
    /// A layer over the content, from its top left to the surface's far corner, not
    /// cut to the box: menus. Put a menu here, never in a `stack` over the drawer: iced's
    /// `Stack` tells a lower layer the pointer has gone while it is over an upper one, so
    /// the drawer would think the pointer left and shut (the left panel's task menu,
    /// 2026-11-22); this layer is judged with the uncovered pointer.
    pub fn over(mut self, layer: impl Into<Element<'a, Message>>) -> Self {
        self.over = layer.into();
        self
    }

    /// Out of the frame's left side, a column down the screen's left edge (see the top).
    pub fn left(mut self) -> Self {
        self.edge = Edge::Left;
        self
    }

    /// Up out of the frame's bottom side, centred (see the top).
    pub fn bottom(mut self) -> Self {
        self.edge = Edge::Bottom;
        self
    }

    /// `.left()`'s box at full size (`left_full`), or back in its column (see the top).
    pub fn full(mut self, full: bool) -> Self {
        self.full = full;
        self
    }
}

/// The whole box round content this big: whole dots.
fn boxed(content: Size) -> Size {
    Size::new((content.width + 2.0 * PAD).ceil(), (content.height + 2.0 * PAD).ceil())
}

/// Where a box round `content` rests on a screen `width` wide: its top under the bar's
/// boxes (`style::BAR_HANG`; the part over the bar's edge hides in the bar), centred as
/// the compositor centres a surface (whole halves), its surface too.
pub fn rest(width: f32, content: Size) -> Rectangle {
    let size = boxed(content);
    Rectangle::new(Point::new((width / 2.0).floor() - (size.width / 2.0).floor(), style::BAR_HANG), size)
}

/// The least surface a box round `content` needs, down from the bar's edge: its body
/// at rest with room for any jelly, the melt and the shadow (`Panel::reach_any`), even
/// across so the compositor centres it and the box on whole dots.
pub fn room(content: Size, colours: &Colours) -> Size {
    let panel = Panel { bounds: Rectangle::new(Point::new(0.0, style::BAR_HANG), boxed(content)), radius: style::CORNER_EXTRA_LARGE, jelly: blob::REST };
    let reach = panel.reach_any(&Shadow::of(colours));
    Size::new((reach.width / 2.0).ceil() * 2.0, (reach.y + reach.height - style::BAR).ceil())
}

/// Where `.bottom()`'s box round `content` rests on a screen `screen` big: its bottom on
/// the screen's bottom edge (the part over the frame's bottom side melts into it),
/// centred as the compositor centres a surface (whole halves).
fn bottom_rest(screen: Size, content: Size) -> Rectangle {
    let size = boxed(content);
    Rectangle::new(Point::new((screen.width / 2.0).floor() - (size.width / 2.0).floor(), screen.height - size.height), size)
}

/// The least surface `.bottom()`'s box round `content` needs, up from the screen's
/// bottom edge: its body at rest with room for any jelly, the melt and the shadow
/// (`Panel::reach_any`), even across so the compositor centres it on whole dots.
pub fn bottom_room(content: Size, colours: &Colours) -> Size {
    let size = boxed(content);
    let panel = Panel { bounds: Rectangle::new(Point::ORIGIN, size), radius: style::CORNER_EXTRA_LARGE, jelly: blob::REST };
    let reach = panel.reach_any(&Shadow::of(colours));
    Size::new((reach.width / 2.0).ceil() * 2.0, (size.height - reach.y).ceil())
}

/// Where `.left()`'s box `width` wide rests: against the screen's left edge and down to
/// its bottom, from under the bar's boxes (the right panel's `popout::column`, mirrored).
pub fn left_column(frame: &Frame, width: f32) -> Rectangle {
    let y = style::BAR_HANG.min(frame.room.y);
    Rectangle { x: 0.0, y, width, height: (frame.screen.height - y).max(0.0) }
}

/// The gap round `.left()`'s box at full size, above, right and below (none left, where
/// it grows from): 16 at first (his pick 2026-11-26), then his ask the same day on
/// seeing it, "make it a decent amount smaller above right and bellow": Caelestia's
/// largest padding (`Tokens.padding.extraExtraLarge`).
const FULL_GAP: f32 = 48.0;

/// `.left()`'s box's width at full size: a set size, not a share of the screen (his ask
/// 2026-12-04: "on the 1080p monitor it'll take up a good portion of it, but on the
/// ultra wide, it won't take up as much"): what it took on his 1920-wide screen till then.
const FULL_WIDTH: f32 = 1864.0;

/// Where `.left()`'s box rests at full size (`.full`): from the screen's left edge, over
/// the frame's left side, `FULL_WIDTH` across, or to `FULL_GAP` short of the frame's
/// right side on a narrower screen, from `FULL_GAP` under the bar's edge to as far over
/// the frame's bottom.
pub fn left_full(frame: &Frame) -> Rectangle {
    let r = frame.room;
    Rectangle { x: 0.0, y: r.y + FULL_GAP, width: (r.x + r.width - FULL_GAP).clamp(0.0, FULL_WIDTH), height: (r.height - 2.0 * FULL_GAP).max(0.0) }
}

/// Where `.left()`'s content, and `.over`'s layer, start on its surface when its box
/// rests at `rest` (`left_column` or `left_full`): a menu set at the pointer is placed
/// from here.
pub fn left_corner(rest: Rectangle) -> Vector {
    Vector::new(rest.x + PAD, rest.y - style::BAR + PAD)
}

/// The least surface a box `width` wide out of the frame's left side needs, across from
/// the screen's left edge: its body at rest with room for any jelly, the melt and the
/// shadow (`Panel::reach_any`), whole dots. Its height is the screen's under the bar.
pub fn left_room(width: f32, screen: Size, colours: &Colours) -> f32 {
    let panel = Panel { bounds: left_column(&Frame::read(screen), width), radius: style::CORNER_EXTRA_LARGE, jelly: blob::REST };
    let reach = panel.reach_any(&Shadow::of(colours));
    (reach.x + reach.width).ceil()
}

/// Each edge to its nearest whole dot.
fn round(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.round(), r.y.round());
    Rectangle { x, y, width: (r.x + r.width).round() - x, height: (r.y + r.height).round() - y }
}

/// Where a sheet's picture shows (`Renderer::with_sheet`'s place): of `sheet` (where its
/// insides rest), the part under `shown` once slid `slide` (whole dots), on whole dots,
/// stretched by the jelly `matrix` about `pivot`. A sheet cannot slant, so the jelly's
/// slant is left out: fed one way it is 0 (the drawers); the bar's menu gliding while it
/// opens slants a hair.
pub fn placed(sheet: Rectangle, shown: Rectangle, slide: Vector, pivot: Point, matrix: [f32; 3]) -> Option<(Rectangle, Rectangle)> {
    let from = round((shown - slide).intersection(&sheet)?);
    let at = from + slide;
    let (c, [a, _, d]) = (pivot, matrix);
    let (x, y) = (c.x + a * (at.x - c.x), c.y + d * (at.y - c.y));
    let to = Rectangle { x, y, width: c.x + a * (at.x + at.width - c.x) - x, height: c.y + d * (at.y + at.height - c.y) - y };
    Some((from, to))
}

/// Out to whole dots.
fn whole(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.floor(), r.y.floor());
    Rectangle { x, y, width: (r.x + r.width).ceil() - x, height: (r.y + r.height).ceil() - y }
}

/// Where everything is this picture, on the screen.
#[derive(Clone, Copy)]
struct Look {
    /// The body; the content's slide from rest (whole dots); the part shown, below the
    /// bar's edge; the part that takes the pointer (out of the left side: inside the
    /// room); the jelly; whether anything moves.
    body: Rectangle,
    slide: Vector,
    shown: Option<Rectangle>,
    pointer: Option<Rectangle>,
    matrix: [f32; 3],
    moving: bool,
}

struct State {
    now: Instant,
    frame: Frame,
    /// The box at rest on the screen (its top under the bar's boxes; out of the left side, the
    /// column; out of the bottom, on the screen's bottom edge), and where the surface
    /// starts on it, across and down.
    rest: Rectangle,
    left: f32,
    top: f32,
    /// `.full`'s glide (and `.bottom()`'s new height): from where the box was to `rest`
    /// (0 .. 1), and the size laid out
    /// last; whether `Event::Sized` has gone for it.
    from: Rectangle,
    grow: Tween,
    full: bool,
    sized: bool,
    /// 0 in the bar .. 1 out (1 - `offsetScale`).
    out: Tween,
    open: bool,
    jelly: Jelly,
    look: Option<Look>,
    picture: Option<Picture>,
    /// The body's middle, surely solid: one flat box instead of dots (`middle`).
    middle: Option<Rectangle>,
    over: bool,
    hit: Option<Rectangle>,
    closed: bool,
    /// Pictures a motion waits before it starts: the first paints the content's sheet
    /// whole (the dearest picture), and a clock started before it would skip the
    /// motion's first steps.
    wait: u8,
}

impl State {
    /// Where the box rests this picture: on its way from `from` to `rest` (`.full`).
    fn resting(&self, now: Instant) -> Rectangle {
        let t = self.grow.value(now);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let (a, b) = (self.from, self.rest);
        Rectangle { x: mix(a.x, b.x), y: mix(a.y, b.y), width: mix(a.width, b.width), height: mix(a.height, b.height) }
    }
}

impl<Message> Drawer<'_, Message> {
    /// The screen's width, or the surface's while it isn't known.
    fn across(&self, room: Size) -> f32 {
        if self.screen.width > 0.0 { self.screen.width } else { room.width }
    }

    /// The screen's height, or the surface's while it isn't known.
    fn down(&self, room: Size) -> f32 {
        if self.screen.height > 0.0 { self.screen.height } else { room.height }
    }

    /// One picture: the slide, the jelly fed, the body painted, the pointer's part sent.
    fn step(&self, s: &mut State, room: Size, now: Instant, shell: &mut Shell<'_, Message>) {
        s.wait = s.wait.saturating_sub(1);
        if self.open != s.open {
            s.open = self.open;
            if self.open && s.out.value(now) <= 0.0 && !s.out.moving(now) {
                s.wait = 1;
            }
        }
        if s.wait == 0 {
            s.out.go(if s.open { 1.0 } else { 0.0 }, now);
            s.grow.go(1.0, now);
        }
        let out = s.out.value(now);
        let surface = Rectangle { x: s.left, y: s.top, width: room.width, height: room.height };
        let (body, slide, matrix, cut) = match self.edge {
            Edge::Top => {
                let dy = (-s.rest.height - TUCK) * (1.0 - out);
                let body = s.rest + Vector::new(0.0, dy);
                s.jelly.step(body.center(), now, JELLY);
                (body, Vector::new(0.0, dy), s.jelly.matrix(), surface)
            }
            Edge::Left => {
                let rest = s.resting(now);
                let dx = -(rest.width + TUCK) * (1.0 - out);
                let centre = rest.center() + Vector::new(dx, 0.0);
                // The slide alone feeds the jelly: a grow's moving centre would stretch it.
                s.jelly.step(Point::new(dx, 0.0), now, JELLY_SIDE);
                let matrix = s.jelly.matrix();
                let h = rest.height / matrix[2].max(0.01) + 2.0;
                let body = Rectangle { x: rest.x + dx, y: centre.y - h / 2.0, width: rest.width, height: h };
                // Cut at the screen's edge and to the column's height.
                let cut = Rectangle { x: rest.x, y: rest.y, width: (surface.x + surface.width - rest.x).max(0.0), height: rest.height };
                // The content, laid out where the box is going, rides its top.
                (body, Vector::new(dx, rest.y - s.rest.y), matrix, cut)
            }
            Edge::Bottom => {
                // A new height glides with the bottom held; the content sits where it is going.
                let rest = s.resting(now);
                let dy = (rest.height + TUCK) * (1.0 - out);
                let body = rest + Vector::new(0.0, dy);
                s.jelly.step(body.center(), now, JELLY);
                (body, Vector::new(0.0, dy), s.jelly.matrix(), surface)
            }
        };
        let whole_slide = Vector::new(slide.x.round(), slide.y.round());
        let shown = (body + (whole_slide - slide)).intersection(&cut);
        let pointer = if self.edge == Edge::Left { shown.and_then(|r| r.intersection(&s.frame.room)) } else { shown };
        let moving = s.out.moving(now) || s.jelly.moving() || s.grow.moving(now);
        s.look = Some(Look { body, slide: whole_slide, shown, pointer, matrix, moving });

        // The body's picture: painted again only when something in it changed.
        let shadow = Shadow::of(&self.colours);
        let panel = Panel { bounds: body, radius: style::CORNER_EXTRA_LARGE, jelly: matrix };
        let area = whole(panel.reach(&shadow)).intersection(&surface).filter(|_| out > 0.0 || moving);
        let colour = self.colours.surface;
        // Dots only round the edges: the solid middle is one flat box (`draw`). Blending a
        // body-sized dot picture every picture held the full-size grow to ~48 a second
        // on the small screen (20 ms gaps, measured 2026-11-26; the shape's own paint
        // was 1 ms): the shadow ring's fix (`reference_iced_tiny_skia_glide_frame_cost`).
        s.middle = area.and_then(|a| blob::middle(&panel).and_then(|m| m.intersection(&a)));
        let areas = area.map_or_else(Vec::new, |a| blob::less(a, s.middle.as_slice()));
        s.picture = area.map(|_| Picture::keep(s.picture.take(), &s.frame, &[panel], &areas, colour, &shadow));

        // The part that takes the pointer: what shows, while open (Caelestia's mask).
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
            now: Instant::now(),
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
            jelly: Jelly::default(),
            look: None,
            picture: None,
            middle: None,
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
        let s = tree.state.downcast_mut::<State>();
        match self.edge {
            Edge::Top => {
                s.left = (self.across(room) / 2.0).floor() - (room.width / 2.0).floor();
                s.top = style::BAR;
                s.rest = rest(self.across(room), content.size());
            }
            Edge::Bottom => {
                let screen = Size::new(self.across(room), self.down(room));
                s.left = (screen.width / 2.0).floor() - (room.width / 2.0).floor();
                s.top = screen.height - room.height;
                let rest = bottom_rest(screen, content.size());
                // A new size (fewer matches) glides there; the first layout has nowhere
                // to come from.
                if rest != s.rest && s.rest != Rectangle::default() {
                    s.from = s.resting(Instant::now());
                    s.grow = Tween::new(0.0, motion::SPATIAL);
                    s.wait = 2;
                    s.sized = false;
                }
                s.rest = rest;
            }
            Edge::Left => {
                s.left = 0.0;
                s.top = style::BAR;
                let rest = if self.full { full } else { Rectangle { width: (content.size().width + 2.0 * PAD).ceil(), ..column } };
                // A change of size glides there from wherever the box is now; the first
                // layout has nowhere to come from.
                if self.full != s.full && s.rest != Rectangle::default() {
                    s.from = s.resting(Instant::now());
                    s.grow = Tween::new(0.0, motion::SPATIAL);
                    s.wait = 2;
                    s.sized = false;
                }
                (s.full, s.rest) = (self.full, rest);
            }
        }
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
        s.now = match event {
            IcedEvent::Window(window::Event::RedrawRequested(now)) => {
                self.step(s, layout.bounds().size(), *now, shell);
                *now
            }
            _ => Instant::now(),
        };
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
        let all = layout.bounds();
        let o = Vector::new(all.x - s.left, all.y - s.top);
        for (area, dots) in s.picture.iter().flat_map(Picture::parts) {
            renderer.draw_pixels(*area + o, area.width as u32, dots.clone());
        }
        if let Some(m) = s.middle.filter(|_| s.picture.is_some()) {
            renderer.fill_sheet(MIDDLE, m + o, self.colours.surface);
        }
        // Shut and still: nothing to show or keep painted.
        if !self.open && !look.moving {
            return;
        }
        // The content and the menus over it, at rest on their sheet from the content's
        // top left to the surface's far corner. niri slides it on whole dots, stretches
        // it about the body's centre (the jelly never slants here: it is fed one way) and
        // cuts it to the part shown while it moves (at rest all of it, for menus past
        // the box); while nothing shows it stays painted, unseen (`State::wait`).
        let mut children = layout.children();
        let (child, over) = (children.next().expect("content"), children.next().expect("over"));
        let corner = child.bounds().position();
        let sheet = Rectangle::new(corner, Size::new((all.x + all.width - corner.x).max(0.0), (all.y + all.height - corner.y).max(0.0)));
        let place = look.shown.and_then(|shown| placed(sheet, if look.moving { shown + o } else { sheet + look.slide }, look.slide, look.body.center() + o, look.matrix));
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
    use iced::Color;

    /// The colour sheet laid over `middle` meets the painted ring dot for dot: every
    /// dot there, inside the frame, is the body's own colour, solid, however the jelly
    /// stretches or squeezes the box and wherever it is on its slide.
    #[test]
    fn middle_is_solid_under_the_jelly() {
        let frame = Frame::read(Size::new(3440.0, 1440.0));
        let shadow = Shadow::new(0.7, 15.0);
        let colour = Color::from_rgb(0.08, 0.09, 0.11);
        let mut checked = 0;
        for rest in [left_full(&frame), left_column(&frame, 462.0)] {
            // The last slants, as the bar's menu may while it glides (`blob::middle`'s other bound).
            for jelly in [blob::REST, [1.05, 0.0, 1.0 / 1.05], [0.95, 0.0, 1.0 / 0.95], [1.0, 0.0, 1.08], [1.04, 0.03, 1.0 / 1.04]] {
                for dx in [-0.9 * rest.width, -0.3 * rest.width, 0.0] {
                    let h = rest.height / jelly[2] + 2.0;
                    let body = Rectangle { x: rest.x + dx, y: rest.center_y() - h / 2.0, width: rest.width, height: h };
                    let panel = Panel { bounds: body, radius: style::CORNER_EXTRA_LARGE, jelly };
                    let Some(area) = blob::middle(&panel).and_then(|m| m.intersection(&whole(frame.room))) else { continue };
                    let dots = blob::paint(&frame, &[panel], area, colour, &shadow);
                    let first = dots[0];
                    assert!(first >> 24 == 0xff && dots.iter().all(|&d| d == first), "{rest:?} {jelly:?} {dx}: not one solid colour");
                    checked += 1;
                }
            }
        }
        assert!(checked >= 20, "only {checked} cases had a middle");
    }
}
