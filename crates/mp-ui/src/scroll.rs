//! Every scrolling list, one way (Default Components plan step 2, his order 2026-11-22:
//! "fold every singular scroll bar this app has into one ... same speed, motion,
//! animation"). `list` (up and down) and `sideways` are a whole list in one call: the
//! bar and the wheel's glide come with it. A part that draws its own list (the side
//! panel's notices, the recorder's lists, the browser's page) holds the same glide
//! (`Glide`) and paints the same bar (`Bar`); a part that steps on the wheel reads it
//! one way too (`notches`, `steps`).
//!
//! The bar Material's (Compose's `InteractiveScrollbar`, Material Look step 4, his pick
//! 2026-12-01 after seeing it beside Noctalia's 6 wide groove and handle): the handle
//! only, 8 thick, 2 in from the list's edge and ends, round ends, in `outline` at 0.7,
//! 0.8 with the pointer on it, 0.95 held (`style::SCROLL_*`). We paint it and move it
//! ourselves (`Faded`): iced's own bar has no inset at the ends, no least length but 2
//! and lights the whole rail, not the handle, so its bar is hidden. Drawn only while the
//! list is longer than its box, and fading in only while the pointer is over the list
//! (his ask 2026-11-21, every app, kept over Compose's "while it scrolls"; always shown
//! from 2026-11-12, before that only while the bar itself was pointed at).
//! The glide as Windows moved it: a notch glides 100 on Chromium's curve, as Windows'
//! engine (WebView2, Chromium) does.

use iced::advanced::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::{self, Operation};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::mouse::ScrollDelta;
use iced::time::Instant;
use iced::widget::{Id, Scrollable, container, scrollable};
use iced::{Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector, border, keyboard, window};

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::style::{CONTROL, CORNER_FULL, PANEL_PAD, SCROLL_BAR, SCROLL_HELD, SCROLL_HOVER, SCROLL_INSET, SCROLL_MIN, SCROLL_MOST, SCROLL_REST};

/// The padding round a list filling a card, its bar in the card's right margin (the
/// calendar's hours, then the music box's lists: his ask 2026-11-24, "the same thing"):
/// the card's `PANEL_PAD`, but on the right only what puts the bar (`SCROLL_INSET` in
/// from the list's edge) in the middle of that room, clear of the rows (his ask
/// 2026-11-22: it lay over them). The list's own rows take `clear` inside it.
pub fn margin() -> Padding {
    Padding { right: ((PANEL_PAD - SCROLL_BAR) / 2.0 - SCROLL_INSET).round(), ..Padding::new(PANEL_PAD) }
}

/// The padding inside a list in a `margin`: the rest of the right margin, so its rows
/// end `PANEL_PAD` from the card's edge as on its other sides.
pub fn clear() -> Padding {
    Padding { right: PANEL_PAD - margin().right, ..Padding::ZERO }
}

/// A list scrolling up and down, with its bar and the wheel's glide. Chain `id`,
/// `on_scroll`, `width` and `height` as on iced's own list; it goes wherever an
/// element goes.
pub fn list<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, c: Colours) -> List<'a, Message> {
    List { list: scrollable(content), c, sideways: false }
}

/// `list` turned: a list that scrolls sideways, the wheel's up and down moving it
/// left and right (iced turns them only with Shift held; a mouse wheel has no other).
/// The music box's cover wall (his ask 2026-11-08: "scroll goes sideways").
pub fn sideways<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, c: Colours) -> List<'a, Message> {
    List { list: scrollable(content), c, sideways: true }
}

/// A list from `list` or `sideways`, still taking iced's list's settings.
pub struct List<'a, Message> {
    list: Scrollable<'a, Message>,
    c: Colours,
    sideways: bool,
}

impl<'a, Message: 'a> List<'a, Message> {
    pub fn id(self, id: impl Into<Id>) -> Self {
        Self { list: self.list.id(id), ..self }
    }

    pub fn on_scroll(self, f: impl Fn(scrollable::Viewport) -> Message + 'a) -> Self {
        Self { list: self.list.on_scroll(f), ..self }
    }

    pub fn width(self, width: impl Into<Length>) -> Self {
        Self { list: self.list.width(width), ..self }
    }

    pub fn height(self, height: impl Into<Length>) -> Self {
        Self { list: self.list.height(height), ..self }
    }
}

impl<'a, Message: 'a> From<List<'a, Message>> for Element<'a, Message> {
    fn from(l: List<'a, Message>) -> Self {
        // iced's own bar hidden: `Faded` paints and moves Material's.
        let bar = scrollable::Scrollbar::hidden();
        let direction = if l.sideways { scrollable::Direction::Horizontal(bar) } else { scrollable::Direction::Vertical(bar) };
        let list = l.list.direction(direction).style(bare);
        smooth(Element::new(Faded { content: list.into(), c: l.c, sideways: l.sideways }))
    }
}

/// A list with Material's bar: it fades in while the pointer is anywhere over the list,
/// not only on the bar (his ask 2026-11-21, every app: "once the mouse is in that
/// section"), or while a press that began on it is held (the handle dragged past its
/// edge), and back out once it leaves (`Bar`). Its handle is dragged, and a press on its
/// track off the handle puts the handle's middle there and drags it on (iced's own,
/// Compose's `InteractiveScrollbar`).
struct Faded<'a, Message> {
    content: Element<'a, Message>,
    c: Colours,
    /// The wheel's up and down turned into left and right.
    sideways: bool,
}

struct Fade {
    bar: Bar,
    /// A press that began over the list, still held.
    held: bool,
    /// Where that press began (not on the bar), and the last picture it spent at an edge.
    from: Option<Point>,
    edge: Option<Instant>,
    /// The list as last read off it (after every event, so the picture drawn next is the
    /// list's own: measured, never worked out from the events).
    seen: Option<Seen>,
    /// The handle held, and how far along it the press took it.
    grab: Option<f32>,
    /// The pointer on the handle.
    on_handle: bool,
}

/// A list's box, how long it is in all along its way, and how far it is scrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    bounds: Rectangle,
    full: f32,
    at: f32,
}

/// A press dragged this far is a drag (`drag::Reorder`'s slip).
const SLIP: f32 = 10.0;

impl Fade {
    /// A press dragged within a row of the list's start or end (or past it) scrolls it
    /// that way, twice the wheel's pace (his checks 2026-11-22 on the calendar's hours:
    /// four hours a second, then the wheel's own pace, were too slow): the list handed
    /// a wheel move, then the pointer, kept inside it, so what follows the press (a
    /// `drag::Reorder`'s held item, the calendar's held block) follows it on. The way
    /// (1 back, -1 on) and this picture's move, while it scrolls.
    fn edge(&mut self, b: Rectangle, p: Point, sideways: bool, now: Instant) -> Option<(f32, f32)> {
        self.from.filter(|f| f.distance(p) > SLIP)?;
        let (at, start, length) = if sideways { (p.x, b.x, b.width) } else { (p.y, b.y, b.height) };
        let way = if at < start + CONTROL {
            1.0
        } else if at > start + length - CONTROL {
            -1.0
        } else {
            self.edge = None;
            return None;
        };
        let dt = self.edge.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        self.edge = Some(now);
        Some((way, way * 2.0 * pace() * dt))
    }
}

/// The room a list's bar takes across its end edge, its whole length: a press there is
/// the bar's, never the rows' (iced's own bar took its room the same way).
fn room(list: Rectangle, sideways: bool) -> Rectangle {
    let across = SCROLL_BAR + 2.0 * SCROLL_INSET;
    if sideways {
        Rectangle { y: list.y + list.height - across, height: across, ..list }
    } else {
        Rectangle { x: list.x + list.width - across, width: across, ..list }
    }
}

/// Where Material's bar lies over a list at `list` (on the screen), `full` long in all
/// along its way, scrolled `at`: the track `SCROLL_INSET` in from the list's end edge and
/// from its ends, the handle its shown share of it, at least `SCROLL_MIN`, at most
/// `SCROLL_MOST` (Compose's `InteractiveScrollbar`); none while it all fits, or while the
/// track is shorter than the least handle (Compose's too). Track, then handle.
fn rails(list: Rectangle, full: f32, at: f32, sideways: bool) -> Option<(Rectangle, Rectangle)> {
    let (start, view) = if sideways { (list.x, list.width) } else { (list.y, list.height) };
    let track = view - 2.0 * SCROLL_INSET;
    if full <= view || track < SCROLL_MIN {
        return None;
    }
    let len = (track * view / full).min(track * SCROLL_MOST).max(SCROLL_MIN);
    let from = start + SCROLL_INSET + (track - len) * (at / (full - view)).clamp(0.0, 1.0);
    let across = if sideways { list.y + list.height } else { list.x + list.width } - SCROLL_INSET - SCROLL_BAR;
    Some(if sideways {
        (Rectangle { x: start + SCROLL_INSET, y: across, width: track, height: SCROLL_BAR }, Rectangle { x: from, y: across, width: len, height: SCROLL_BAR })
    } else {
        (Rectangle { x: across, y: start + SCROLL_INSET, width: SCROLL_BAR, height: track }, Rectangle { x: across, y: from, width: SCROLL_BAR, height: len })
    })
}

/// How far a list `s` is scrolled with its handle starting at `handle` along its way:
/// `rails` turned round.
fn scrolled_to(s: Seen, handle: f32, sideways: bool) -> f32 {
    let Some((track, h)) = rails(s.bounds, s.full, s.at, sideways) else { return s.at };
    let (start, length, len) = if sideways { (track.x, track.width, h.width) } else { (track.y, track.height, h.height) };
    let view = if sideways { s.bounds.width } else { s.bounds.height };
    ((handle - start) / (length - len)).clamp(0.0, 1.0) * (s.full - view)
}

/// Reads the first list it meets (the one `Faded` holds, not one inside it).
struct Read {
    seen: Option<Seen>,
    sideways: bool,
}

impl Operation for Read {
    fn traverse(&mut self, _: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(&mut self, _: Option<&Id>, bounds: Rectangle, content: Rectangle, at: Vector, _: &mut dyn operation::Scrollable) {
        let (full, at) = if self.sideways { (content.width, at.x) } else { (content.height, at.y) };
        self.seen.get_or_insert(Seen { bounds, full, at });
    }
}

/// Scrolls the first list it meets (the one `Faded` holds) to `at`.
struct Seek {
    at: f32,
    sideways: bool,
}

impl Operation for Seek {
    fn traverse(&mut self, _: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(&mut self, _: Option<&Id>, _: Rectangle, _: Rectangle, _: Vector, list: &mut dyn operation::Scrollable) {
        let at = Some(self.at);
        list.scroll_to(if self.sideways { scrollable::AbsoluteOffset { x: at, y: None } } else { scrollable::AbsoluteOffset { x: None, y: at } });
    }
}

impl<Message> Faded<'_, Message> {
    /// The pointer's place along the list's way.
    fn along(&self, p: Point) -> f32 {
        if self.sideways { p.x } else { p.y }
    }

    /// The handle held from `grab` along it, the pointer at `p`: the list scrolled to
    /// match, and redrawn (iced tells the list's `on_scroll` on that redraw).
    fn drag(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, shell: &mut Shell<'_, Message>, p: Point, grab: f32) {
        let fade = tree.state.downcast_mut::<Fade>();
        let Some(s) = fade.seen else { return };
        let at = scrolled_to(s, self.along(p) - grab, self.sideways);
        fade.seen = Some(Seen { at, ..s });
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut Seek { at, sideways: self.sideways });
        shell.request_redraw();
    }

    #[allow(clippy::too_many_arguments)]
    fn react(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let b = layout.bounds();
        let over = cursor.is_over(b);
        let fade = tree.state.downcast_mut::<Fade>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(button)) if over => {
                fade.held = true;
                let p = cursor.position();
                let on_bar = p.filter(|p| room(b, self.sideways).contains(*p));
                fade.from = p.filter(|_| on_bar.is_none());
                let handle = fade.seen.and_then(|s| rails(s.bounds, s.full, s.at, self.sideways)).map(|(_, h)| h);
                if let (mouse::Button::Left, Some(p), Some(h)) = (button, on_bar, handle) {
                    let (start, len) = if self.sideways { (h.x, h.width) } else { (h.y, h.height) };
                    let at = self.along(p) - start;
                    // Off the handle: its middle goes to the press, then follows it.
                    let grab = if (0.0..=len).contains(&at) { at } else { len / 2.0 };
                    fade.grab = Some(grab);
                    fade.bar.hover(true, Instant::now());
                    self.drag(tree, layout, renderer, shell, p, grab);
                    shell.capture_event();
                    return;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(_)) => (fade.held, fade.from, fade.edge, fade.grab) = (false, None, None, None),
            Event::Mouse(mouse::Event::CursorMoved { position }) if fade.grab.is_some() => {
                let grab = fade.grab.unwrap_or_default();
                self.drag(tree, layout, renderer, shell, *position, grab);
                shell.capture_event();
                return;
            }
            _ => {}
        }
        let fade = tree.state.downcast_mut::<Fade>();
        let now = if let Event::Window(window::Event::RedrawRequested(now)) = event { *now } else { Instant::now() };
        fade.bar.hover(over || fade.held, now);
        if fade.bar.moving(now) {
            shell.request_redraw();
        }
        let turned = match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if self.sideways => Event::Mouse(mouse::Event::WheelScrolled {
                delta: match *delta {
                    ScrollDelta::Lines { x, y } => ScrollDelta::Lines { x: x + y, y: 0.0 },
                    ScrollDelta::Pixels { x, y } => ScrollDelta::Pixels { x: x + y, y: 0.0 },
                },
            }),
            _ => event.clone(),
        };
        self.content.as_widget_mut().update(&mut tree.children[0], &turned, layout, cursor, renderer, clipboard, shell, viewport);
        let (Event::Window(window::Event::RedrawRequested(now)), Some(p)) = (event, cursor.position()) else { return };
        let Some((_, by)) = tree.state.downcast_mut::<Fade>().edge(b, p, self.sideways, *now) else { return };
        shell.request_redraw();
        let inside = mouse::Cursor::Available(Point::new(p.x.clamp(b.x + 1.0, b.x + b.width - 1.0), p.y.clamp(b.y + 1.0, b.y + b.height - 1.0)));
        let delta = if self.sideways { ScrollDelta::Pixels { x: by, y: 0.0 } } else { ScrollDelta::Pixels { x: 0.0, y: by } };
        if by != 0.0 {
            self.content.as_widget_mut().update(&mut tree.children[0], &Event::Mouse(mouse::Event::WheelScrolled { delta }), layout, inside, renderer, clipboard, shell, viewport);
        }
        let moved = Event::Mouse(mouse::Event::CursorMoved { position: inside.position().unwrap_or(p) });
        self.content.as_widget_mut().update(&mut tree.children[0], &moved, layout, inside, renderer, clipboard, shell, viewport);
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Faded<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Fade>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Fade { bar: Bar::default(), held: false, from: None, edge: None, seen: None, grab: None, on_handle: false })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.content]);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        self.react(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
        let mut read = Read { seen: None, sideways: self.sideways };
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut read);
        let fade = tree.state.downcast_mut::<Fade>();
        let on = cursor.position().zip(read.seen).and_then(|(p, s)| rails(s.bounds, s.full, s.at, self.sideways).map(|(_, h)| h.contains(p))).unwrap_or(false);
        if (read.seen, on) != (fade.seen, fade.on_handle) {
            (fade.seen, fade.on_handle) = (read.seen, on);
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        let fade = tree.state.downcast_ref::<Fade>();
        let (Some(s), Some(clip)) = (fade.seen, layout.bounds().intersection(viewport)) else { return };
        let level = if fade.grab.is_some() {
            SCROLL_HELD
        } else if fade.on_handle {
            SCROLL_HOVER
        } else {
            SCROLL_REST
        };
        // Its own layer: a layer's words paint over its boxes, and the bar goes over the rows.
        renderer.with_layer(clip, |r| fade.bar.paint(r, s.bounds, s.full, s.at, self.sideways, level, &self.c, Instant::now()));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

/// iced's list with nothing of its own drawn: its bar hidden (`Faded` draws Material's),
/// its middle-click auto scroll marker unseen.
fn bare(_: &Theme, _: scrollable::Status) -> scrollable::Style {
    let rail = scrollable::Rail { background: None, border: border::rounded(0), scroller: scrollable::Scroller { background: Color::TRANSPARENT.into(), border: border::rounded(0) } };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll { background: Color::TRANSPARENT.into(), border: border::rounded(0), shadow: Shadow::default(), icon: Color::TRANSPARENT },
    }
}

/// The bar's fade: in while the pointer is over the list, out once it leaves, on
/// Caelestia's (`StyledScrollBar.qml`: its opacity on `Anim.DefaultEffects`, our
/// `motion::EFFECTS`; his pick "Fade in and out"). Every list's, and with `draw` the
/// bar of a list that draws itself (the side panel's notices: his pick 2026-11-22),
/// painted as a list's own.
pub struct Bar(Tween);

impl Default for Bar {
    fn default() -> Self {
        Self(Tween::new(0.0, motion::EFFECTS))
    }
}

impl Bar {
    pub fn hover(&mut self, over: bool, now: Instant) {
        self.0.go(if over { 1.0 } else { 0.0 }, now);
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.0.moving(now)
    }

    /// How far it shows, 0 to 1 (clamped: our renderer stops on a colour outside 0..1).
    fn shown(&self, now: Instant) -> f32 {
        self.0.value(now).clamp(0.0, 1.0)
    }

    /// Over a list at `list` (on the screen) `full` long in all, scrolled `scrolled`,
    /// down its right side, the handle at rest (`rails`); nothing while it all fits.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, renderer: &mut Renderer, list: Rectangle, full: f32, scrolled: f32, alpha: f32, c: &Colours, now: Instant) {
        self.paint(renderer, list, full, scrolled, false, SCROLL_REST * alpha, c, now);
    }

    /// The handle in `outline` at `level` of the fade's share.
    #[allow(clippy::too_many_arguments)]
    fn paint(&self, renderer: &mut Renderer, list: Rectangle, full: f32, at: f32, sideways: bool, level: f32, c: &Colours, now: Instant) {
        let a = level * self.shown(now);
        let Some((_, handle)) = rails(list, full, at, sideways).filter(|_| a > 0.0) else { return };
        renderer.fill_quad(renderer::Quad { bounds: handle, border: border::rounded(CORNER_FULL), ..renderer::Quad::default() }, c.outline.scale_alpha(a));
    }
}

/// A wheel notch's move on Windows' engine: 3 lines (`SPI_GETWHEELSCROLLLINES`' default)
/// of 100 / 3 (`kScrollbarPixelsPerLine`), Chromium's
/// `ui/events/blink/web_input_event_builders_win.cc`. iced's own is 60, at once.
pub const NOTCH: f32 = 100.0;
/// Chromium's wheel curve, ease-in-out (`kEaseInOutControlPoints`), its first point
/// raised on a retarget to keep the speed (`EaseInOutWithInitialSlope`):
/// `cc/animation/scroll_offset_animation_curve.cc`.
const X1: f32 = 0.42;
const X2: f32 = 0.58;

/// The wheel's up and down in notches, up positive as iced gives it: a notch 1, a
/// touchpad's pixels their share of a `NOTCH`. For a part the wheel turns (the volume,
/// 5% a notch) or that reads only its way (a recorded shortcut).
pub fn notches(delta: ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines { y, .. } => y,
        ScrollDelta::Pixels { y, .. } => y / NOTCH,
    }
}

/// Whole notches, for a part that moves a whole step a notch (the month, the Start
/// menu's rows): a touchpad's small moves add up in `carry` till they make one.
pub fn steps(carry: &mut f32, delta: ScrollDelta) -> i32 {
    let n = notches(delta);
    // Turned the other way: what was kept for the old way goes, so no notch is lost.
    if n * *carry < 0.0 {
        *carry = 0.0;
    }
    *carry += n;
    let whole = carry.trunc();
    *carry -= whole;
    whole as i32
}

/// The wheel's glide as plain state: how far the wheel has moved (down and right
/// positive, a list's scroll), a notch gliding on Chromium's curve. `smooth` holds
/// one for every list; a part that draws its own list holds one for its scroll, kept
/// within its room (`within`), and the browser one for its page.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    start: Instant,
    ms: f32,
    from: Vector,
    to: Vector,
    /// The curve's slope at its start: 0, or the speed kept from the glide before.
    slope: f32,
}

impl Default for Glide {
    fn default() -> Self {
        Self { start: Instant::now(), ms: 0.0, from: Vector::ZERO, to: Vector::ZERO, slope: 0.0 }
    }
}

impl Glide {
    fn curve(&self) -> [f32; 4] {
        [X1, X1 * self.slope, X2, 1.0]
    }

    fn progress(&self, now: Instant) -> f32 {
        if self.ms <= 0.0 { 1.0 } else { (now.saturating_duration_since(self.start).as_secs_f32() * 1000.0 / self.ms).min(1.0) }
    }

    /// Where it is now.
    pub fn value(&self, now: Instant) -> Vector {
        let p = self.progress(now);
        if p >= 1.0 { self.to } else { self.from + (self.to - self.from) * motion::bezier(self.curve(), p) }
    }

    /// Where it heads.
    pub fn to(&self) -> Vector {
        self.to
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.progress(now) < 1.0
    }

    /// There at once, at rest.
    pub fn set(&mut self, at: Vector) {
        *self = Self { start: self.start, ms: 0.0, from: at, to: at, slope: 0.0 };
    }

    /// Pixels a millisecond along the longer side (Chromium's `CalculateVelocity`).
    fn speed(&self, now: Instant) -> f32 {
        if self.ms <= 0.0 { 0.0 } else { motion::slope(self.curve(), self.progress(now)) * longer(self.to - self.from) / self.ms }
    }

    /// The wheel moved: a notch glides `NOTCH`; a touchpad's pixels move at once, as it
    /// glides them itself.
    pub fn wheel(&mut self, delta: ScrollDelta, now: Instant) {
        match delta {
            ScrollDelta::Lines { x, y } => self.by(Vector::new(-x, -y) * NOTCH, now),
            ScrollDelta::Pixels { x, y } => {
                let by = Vector::new(-x, -y);
                (self.from, self.to) = (self.from + by, self.to + by);
            }
        }
    }

    /// Kept within a list's room, 0 to `room` (how far past its box it reaches): a glide
    /// heading past an end heads to the end instead, keeping its speed (Chromium can't
    /// overshoot a list's end), as when the room shrinks.
    pub fn within(&mut self, room: Vector, now: Instant) {
        let end = Vector::new(self.to.x.clamp(0.0, room.x.max(0.0)), self.to.y.clamp(0.0, room.y.max(0.0)));
        if end != self.to {
            self.aim(end, true, now);
        }
    }

    /// A notch moving `step`. During a glide it adds to where the glide heads and keeps
    /// its speed (Chromium's `UpdateTarget`); turned the other way it sets off fresh
    /// from where it is (Chromium can't overshoot a list's end, so there it turns at
    /// once too; `smooth` can't see the end, so it turns at once everywhere).
    fn by(&mut self, step: Vector, now: Instant) {
        let at = self.value(now);
        let left = self.to - at;
        let turned = left.x * step.x + left.y * step.y < 0.0;
        self.aim(if turned { at + step } else { self.to + step }, !turned, now);
    }

    /// Off from where it is to `to`, keeping its speed (`keep`), never taking longer than
    /// that speed needs.
    fn aim(&mut self, to: Vector, keep: bool, now: Instant) {
        let at = self.value(now);
        let ahead = longer(to - at);
        if ahead.abs() < 0.01 {
            self.set(to);
            return;
        }
        let speed = if keep { self.speed(now) } else { 0.0 };
        // How long that speed takes to get there, with room for the slowing at the end.
        let bound = if speed.abs() < 1e-4 || ahead / speed < 0.0 { f32::INFINITY } else { ahead / speed * 2.5 };
        let ms = duration(ahead).min(bound);
        *self = Self { start: now, ms, from: at, to, slope: (speed * ms / ahead).clamp(-1000.0, 1000.0) };
    }
}

/// The longer side of a move, with its sign (Chromium's `MaximumDimension`).
fn longer(v: Vector) -> f32 {
    if v.x.abs() > v.y.abs() { v.x } else { v.y }
}

/// Chromium's wheel time (`kInverseDelta`): 12 frames at 60 a second for a move up to
/// 120, falling to 6 at 480 and over, so a fast spin snaps and a slow one glides.
fn duration(d: f32) -> f32 {
    (14.0 - d.abs() / 60.0).clamp(6.0, 12.0) * 1000.0 / 60.0
}

/// The wheel's pace in dots a second: a notch for each glide ("the speed is good", his
/// check 2026-11-22). A list scrolling by itself under a press held at its edge goes at
/// twice it (`Fade::edge`).
pub fn pace() -> f32 {
    NOTCH / duration(NOTCH) * 1000.0
}

/// Where each of the lists `ids` is scrolled, read off the live surface (a panel as it
/// shuts), so its next open puts them `back`: the reopen-as-shut rule of every panel
/// that opens and shuts (the music box's since 2026-11-12, the left panel's since his
/// ask 2026-11-23). Hidden pages count: an `mp_ui::slide` hands this to every page.
pub fn spots(ids: Vec<Id>) -> iced::Task<Vec<(Id, Vector)>> {
    iced::advanced::widget::operate(Spots { ids, found: Vec::new() })
}

/// The lists back where `spots` read them, on the reopened surface's first layout.
pub fn back<Message: Send + 'static>(spots: &[(Id, Vector)]) -> iced::Task<Message> {
    iced::Task::batch(spots.iter().map(|(id, at)| iced::widget::operation::scroll_to(id.clone(), scrollable::AbsoluteOffset { x: Some(at.x), y: Some(at.y) })))
}

struct Spots {
    ids: Vec<Id>,
    found: Vec<(Id, Vector)>,
}

impl iced::advanced::widget::Operation<Vec<(Id, Vector)>> for Spots {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Vec<(Id, Vector)>>)) {
        operate(self);
    }

    fn scrollable(&mut self, id: Option<&Id>, _: Rectangle, _: Rectangle, at: Vector, _: &mut dyn iced::advanced::widget::operation::Scrollable) {
        if let Some(id) = id.filter(|id| self.ids.contains(id)) {
            self.found.push((id.clone(), at));
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Vec<(Id, Vector)>> {
        iced::advanced::widget::operation::Outcome::Some(self.found.clone())
    }
}

/// Every list inside `content` glides on a wheel notch instead of jumping (his ask,
/// M&P Library plan step 6: "Smooth scrolling as Windows had"). `list` and `sideways`
/// come with it; round a part that reads the wheel's small moves itself (the music
/// box's lyrics and sliding names) it feeds them too. A notch is held back and handed
/// on frame by frame as small pixel moves, as a touchpad's are, so iced picks the list
/// under the pointer as it always does (an inner one first, then the one around it
/// once the inner one is at its end: an outer glide takes the notch, an inner one only
/// sees moves) and each list's own `on_scroll` and bottom hold work as with a
/// touchpad, whose moves pass as they are.
pub fn smooth<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Smooth { content: content.into() })
}

struct Smooth<'a, Message> {
    content: Element<'a, Message>,
}

#[derive(Default)]
struct State {
    glide: Glide,
    /// What has been handed on so far.
    sent: Vector,
    /// Where the pointer was at the last notch: the list the moves go to.
    at: Point,
    /// Shift held: the wheel goes sideways, as iced's own notches do.
    shift: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for Smooth<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.content]);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => s.shift = m.shift(),
            Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Lines { x, y } }) => {
                // Only over itself: round one list (the left panel's tasks, its hours) it
                // leaves the wheel to its neighbours (the month changes month on it).
                if let Some(at) = cursor.position_over(layout.bounds()) {
                    let (x, y) = if s.shift { (*y, *x) } else { (*x, *y) };
                    s.glide.wheel(ScrollDelta::Lines { x, y }, Instant::now());
                    s.at = at;
                    shell.request_redraw();
                    shell.capture_event();
                    return;
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                // The frame first, so nothing in it sees the move as taken; then the
                // move, drawn in this same frame.
                self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
                let s = tree.state.downcast_mut::<State>();
                let at = s.glide.value(*now);
                // The glide counts a list's scroll; iced's wheel moves are the other way.
                let step = s.sent - at;
                s.sent = at;
                if s.glide.moving(*now) {
                    shell.request_redraw();
                } else {
                    s.glide.set(Vector::ZERO);
                    s.sent = Vector::ZERO;
                }
                if step != Vector::ZERO {
                    let wheel = Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Pixels { x: step.x, y: step.y } });
                    self.content.as_widget_mut().update(&mut tree.children[0], &wheel, layout, mouse::Cursor::Available(s.at), renderer, clipboard, shell, viewport);
                }
                return;
            }
            _ => {}
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn notch(g: &mut Glide, down: f32, now: Instant) {
        g.wheel(ScrollDelta::Lines { x: 0.0, y: -down }, now);
    }

    #[test]
    fn one_notch_glides_100_in_200_ms() {
        let t = Instant::now();
        let mut g = Glide::default();
        notch(&mut g, 1.0, t);
        assert_eq!(g.ms, 200.0);
        assert!((g.value(t + Duration::from_millis(100)).y - 50.0).abs() < 0.5, "ease-in-out is half way at half time");
        assert_eq!(g.value(t + Duration::from_millis(200)).y, 100.0);
        assert!(!g.moving(t + Duration::from_millis(200)));
    }

    #[test]
    fn a_second_notch_adds_on_and_keeps_the_speed() {
        let t = Instant::now();
        let mut g = Glide::default();
        notch(&mut g, 1.0, t);
        let mid = t + Duration::from_millis(100);
        let speed = g.speed(mid);
        notch(&mut g, 1.0, mid);
        assert_eq!(g.to().y, 200.0);
        assert!((g.speed(mid) - speed).abs() < 0.01 * speed.abs(), "{} vs {}", g.speed(mid), speed);
    }

    #[test]
    fn the_other_way_turns_at_once() {
        let t = Instant::now();
        let mut g = Glide::default();
        notch(&mut g, 3.0, t);
        let later = t + Duration::from_millis(50);
        let at = g.value(later).y;
        notch(&mut g, -1.0, later);
        assert_eq!((g.from.y, g.to.y, g.slope), (at, at - 100.0, 0.0));
    }

    #[test]
    fn a_list_end_is_glided_to_not_past() {
        let t = Instant::now();
        let mut g = Glide::default();
        notch(&mut g, 1.0, t);
        g.within(Vector::new(0.0, 60.0), t);
        assert_eq!(g.to().y, 60.0);
        assert_eq!(g.value(t + Duration::from_millis(300)).y, 60.0);
        // At the end, a notch on does nothing.
        let later = t + Duration::from_millis(400);
        notch(&mut g, 1.0, later);
        g.within(Vector::new(0.0, 60.0), later);
        assert!(!g.moving(later));
        assert_eq!(g.value(later).y, 60.0);
    }

    #[test]
    fn the_bar_lies_2_in_its_handle_between_24_and_nine_tenths() {
        let list = Rectangle { x: 0.0, y: 0.0, width: 100.0, height: 204.0 };
        // Half shown: the handle half the 200 track, at its top.
        let (track, h) = rails(list, 408.0, 0.0, false).unwrap();
        assert_eq!(track, Rectangle { x: 90.0, y: 2.0, width: 8.0, height: 200.0 });
        assert_eq!((h.y, h.height), (2.0, 100.0));
        // Scrolled to the end: the handle at the track's end.
        let (_, h) = rails(list, 408.0, 204.0, false).unwrap();
        assert_eq!(h.y + h.height, 202.0);
        // Very long: never shorter than 24; barely longer: never more than 0.9 of the track.
        assert_eq!(rails(list, 100_000.0, 0.0, false).unwrap().1.height, 24.0);
        assert_eq!(rails(list, 205.0, 0.0, false).unwrap().1.height, 180.0);
        assert!(rails(list, 204.0, 0.0, false).is_none(), "all fits: no bar");
        // Sideways: along the bottom.
        let wide = Rectangle { width: 204.0, height: 100.0, ..list };
        assert_eq!(rails(wide, 408.0, 0.0, true).unwrap().1, Rectangle { x: 2.0, y: 90.0, width: 100.0, height: 8.0 });
        // A handle dragged to a spot scrolls the list to put it there.
        assert_eq!(scrolled_to(Seen { bounds: list, full: 408.0, at: 0.0 }, 52.0, false), 102.0);
    }

    #[test]
    fn steps_add_up_small_moves() {
        let mut carry = 0.0;
        assert_eq!(steps(&mut carry, ScrollDelta::Lines { x: 0.0, y: 1.0 }), 1);
        assert_eq!(steps(&mut carry, ScrollDelta::Pixels { x: 0.0, y: 60.0 }), 0);
        assert_eq!(steps(&mut carry, ScrollDelta::Pixels { x: 0.0, y: 60.0 }), 1);
        assert_eq!(steps(&mut carry, ScrollDelta::Lines { x: 0.0, y: -1.0 }), -1);
    }
}
