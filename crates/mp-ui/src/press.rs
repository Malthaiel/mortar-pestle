//! Material's buttons (Material Look step 9, his picks 2026-12-01; first Caelestia's,
//! his ask 2026-11-22: Settings' side list and rows, the music box's five player buttons,
//! the calendar's blocks): a face whose corners ease to `held` while a press lasts and to
//! new rest corners when they change, on default-effects (Compose `Button.kt` /
//! `IconButton.kt`'s `shapeByInteraction`: "intentional here to prevent any bounce"), or
//! on `morph`'s motion (a toggle button's fast-spatial, `ToggleButton.kt`: the bars); its
//! colour changes at once (Compose animates no button's colour; his pick over the ease
//! Caelestia's `StyledRect` had); Material's state layer, its words' colour at `HOVER`
//! while the pointer is on it, `PRESS` while held (no ease); what it holds on top,
//! centred; its message sent on a release over it after a press on it. A face with no
//! message is a plain face: no patch, no press (rows with a control inside).
//! Not copied: the ripple (his call 2026-11-30, Material Look pick 18).
//!
//! `shared` leaves the press to what holds the face too: a `drag::Reorder` row lifts
//! on a hold (the music box's playlist songs, his ask 2026-11-24); a release something
//! else took (the drop) lets go of the face without sending its message.
//!
//! `row` lays several side by side as Material's standard button group
//! (`StandardButtonGroupSmallTokens`, Compose `ButtonGroup.kt`): `BETWEEN` apart, the ones
//! `Width::Fill` sharing the room the rest leave, and the one held growing by `GROW` of
//! its own width (`motion::SPATIAL_FAST`) while its neighbours give the room (one at an
//! end all of it, one between two half). `joined` gives row `i` of `n` stacked
//! rows its corners; `Corners` is the easing itself, for a part that draws its own faces
//! (the calendar's hours).
//!
//! `picture` is Caelestia's faceless picture button (the notch's in `card::notched`).

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::{Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Size, Theme, Vector, border, window};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion::{self, Tween};
use crate::style::{CORNER_EXTRA_LARGE, HOVER, ICON, PRESS, SPACE_50, SPACE_150};

/// How much of its own width a held button in a `row` grows by
/// (`PressedItemWidthMultiplierPercent` 15, his pick 2026-12-01 over Caelestia's fixed 24).
/// shortcut: Compose also caps the growth at the neighbour's padding (`animateWidth`'s
/// compression limit); not copied, add it if a row's buttons ever get narrow.
pub const GROW: f32 = 0.15;

/// The gap between a `row`'s buttons (`StandardButtonGroupSmallTokens.BetweenSpace`).
pub const BETWEEN: f32 = SPACE_150;

/// A face's colours and corners. Corners go top left, top right, bottom right, bottom
/// left; each is cut to half the face's shorter side (`CORNER_FULL` = round ends).
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub face: Color,
    /// What is drawn on it: the hover patch takes this colour.
    pub words: Color,
    pub rest: [f32; 4],
    /// Each corner while held, in `rest`'s order (`[r; 4]`: all alike); `None`: they stay.
    pub held: Option<[f32; 4]>,
}

/// Row `i` of `n` stacked `style::SPACE_25` apart (Caelestia's `ConnectedRect`): the
/// first `CORNER_EXTRA_LARGE` on top, the last underneath, `between` where two meet.
pub fn joined(i: usize, n: usize, between: f32) -> [f32; 4] {
    joined_ends(i, n, CORNER_EXTRA_LARGE, between)
}

/// `joined` with `ends` on the first's top and the last's bottom (Material's menu rows
/// and sections, `drop`).
pub fn joined_ends(i: usize, n: usize, ends: f32, between: f32) -> [f32; 4] {
    let top = if i == 0 { ends } else { between };
    let bottom = if i + 1 == n { ends } else { between };
    [top, top, bottom, bottom]
}

/// A drawn face's place and corners as they show this picture, told to an operation
/// (`Operation::custom`): a list's bar reads the rows at its card's corners
/// (`scroll`). A part drawing its own faces tells its own (the calendar's hours).
pub struct Face(pub border::Radius);

/// Four corners, each gliding to where it is aimed.
#[derive(Debug, Clone, Copy)]
pub struct Corners([Tween; 4]);

impl Corners {
    pub fn new(rest: [f32; 4]) -> Self {
        Self::on(rest, motion::EFFECTS)
    }

    /// `new` on another motion (a menu section's corners: fast-spatial, `elevation`).
    pub fn on(rest: [f32; 4], motion: motion::Motion) -> Self {
        Self(rest.map(|r| Tween::new(r, motion)))
    }

    /// To `rest`, or to `held` while it is `Some`; both cut to `cap`, half
    /// the face's shorter side, so a round end eases from where it shows.
    pub fn aim(&mut self, rest: [f32; 4], held: Option<[f32; 4]>, cap: f32, now: Instant) {
        for (t, r) in self.0.iter_mut().zip(held.unwrap_or(rest)) {
            t.go(r.min(cap), now);
        }
    }

    pub fn radius(&self, now: Instant) -> border::Radius {
        let [top_left, top_right, bottom_right, bottom_left] = self.0.map(|t| t.value(now).max(0.0));
        border::Radius { top_left, top_right, bottom_right, bottom_left }
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.0.iter().any(|t| t.moving(now))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Width {
    Fixed(f32),
    Fill,
    /// As wide as what it holds and the padding (a word button: `bar::words`).
    Shrink,
}

/// One button of a `row`.
pub struct Item<'a, M> {
    inside: Element<'a, M>,
    look: Look,
    on: Option<M>,
    width: Width,
}

pub fn item<'a, M>(inside: impl Into<Element<'a, M>>, look: Look, on: Option<M>, width: Width) -> Item<'a, M> {
    Item { inside: inside.into(), look, on, width }
}

pub struct Press<'a, M> {
    items: Vec<Item<'a, M>>,
    spacing: f32,
    height: Option<f32>,
    padding: Padding,
    grow: bool,
    shared: bool,
    morph: motion::Motion,
}

/// One button as wide as its place, as tall as what it holds and `padding` (or `height`).
pub fn button<'a, M>(inside: impl Into<Element<'a, M>>, look: Look, on: Option<M>) -> Press<'a, M> {
    Press { items: vec![item(inside, look, on, Width::Fill)], spacing: 0.0, height: None, padding: Padding::ZERO, grow: false, shared: false, morph: motion::EFFECTS }
}

/// Buttons side by side `BETWEEN` apart, `height` tall, the held one growing.
pub fn row<'a, M>(items: Vec<Item<'a, M>>, height: f32) -> Press<'a, M> {
    Press { items, spacing: BETWEEN, height: Some(height), padding: Padding::ZERO, grow: true, shared: false, morph: motion::EFFECTS }
}

impl<M> Press<'_, M> {
    /// Round what each button holds.
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// One button's width (a `button` fills its place).
    pub fn width(mut self, width: Width) -> Self {
        for item in &mut self.items {
            item.width = width;
        }
        self
    }

    /// `gap` apart instead of `BETWEEN` (the music box's player buttons keep 4, his call
    /// 2026-12-01).
    pub fn spacing(mut self, gap: f32) -> Self {
        self.spacing = gap;
        self
    }

    /// This tall, what it holds centred down it.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The press not taken: what holds the face hears it too (a `drag::Reorder` lifting
    /// it on a hold).
    pub fn shared(mut self) -> Self {
        self.shared = true;
        self
    }

    /// The corners on `motion` instead of default-effects: a toggle button's
    /// fast-spatial (`ToggleButton.kt`; the button bars, `bar`).
    pub fn morph(mut self, motion: motion::Motion) -> Self {
        self.morph = motion;
        self
    }
}

struct One {
    corners: Corners,
    /// 0 at rest, 1 held: the share of `GROW` it has grown by.
    grow: Tween,
}

struct State {
    ones: Vec<One>,
    /// Each button's place, from the top left.
    slots: Vec<Rectangle>,
    over: Option<usize>,
    held: Option<usize>,
    now: Instant,
}

impl<M> Press<'_, M> {
    fn cap(slot: Rectangle) -> f32 {
        slot.width.min(slot.height) / 2.0
    }

    /// The button `p` is on as drawn (`paint::on`), each corner the tighter of its rest
    /// and held ones, so the easing never moves the pointer off and on again.
    fn at(&self, s: &State, corner: Vector, p: Point) -> Option<usize> {
        s.slots.iter().zip(&self.items).position(|(&slot, item)| {
            let cap = Self::cap(slot);
            let held = item.look.held.unwrap_or([f32::MAX; 4]);
            crate::paint::on(p, slot + corner, std::array::from_fn(|k| item.look.rest[k].min(held[k]).min(cap)))
        })
    }

    /// Each button's width: its own or a share of the room left, the held one grown by
    /// `GROW` of it and its neighbours narrower by as much (`ButtonGroup.kt`'s measure).
    /// `kinds`: each button's width, a `Shrink` one measured to `Fixed`; `held`: how far
    /// each has grown, 0 to 1.
    fn widths(&self, kinds: &[Width], room: f32, held: impl Fn(usize) -> f32) -> Vec<f32> {
        let n = kinds.len();
        let gaps = self.spacing * n.saturating_sub(1) as f32;
        let fixed: f32 = kinds.iter().filter_map(|w| if let Width::Fixed(w) = w { Some(w) } else { None }).sum();
        let fills = kinds.iter().filter(|&&w| w == Width::Fill).count().max(1) as f32;
        let share = ((room - gaps - fixed) / fills).max(0.0);
        let own: Vec<f32> = kinds.iter().map(|k| if let Width::Fixed(w) = k { *w } else { share }).collect();
        let grown = |i: usize| held(i) * GROW * own[i];
        (0..n)
            .map(|i| {
                let prev = if i > 0 { grown(i - 1) / if i > 1 { 2.0 } else { 1.0 } } else { 0.0 };
                let next = if i + 1 < n { grown(i + 1) / if i + 2 < n { 2.0 } else { 1.0 } } else { 0.0 };
                own[i] + grown(i) - prev - next
            })
            .collect()
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Press<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { ones: Vec::new(), slots: Vec::new(), over: None, held: None, now: Instant::now() })
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|i| Tree::new(&i.inside)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let insides: Vec<&Element<'_, M>> = self.items.iter().map(|i| &i.inside).collect();
        tree.diff_children(&insides);
    }

    fn size(&self) -> Size<Length> {
        let fill = self.items.iter().any(|i| i.width == Width::Fill);
        Size::new(if fill { Length::Fill } else { Length::Shrink }, self.height.map_or(Length::Shrink, Length::Fixed))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_ref::<State>();
        let now = s.now;
        let grow = self.grow;
        let held: Vec<f32> = (0..self.items.len()).map(|i| if grow { s.ones.get(i).map_or(0.0, |o| o.grow.value(now)) } else { 0.0 }).collect();
        let n = self.items.len();
        let gaps = self.spacing * n.saturating_sub(1) as f32;
        let p = self.padding;
        let most_inside = self.height.map_or(limits.max().height, |h| h - p.y()).max(0.0);
        // A `Shrink` button: what it holds laid out first, read, then laid out at that width.
        let kinds: Vec<Width> = self
            .items
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(item, child)| match item.width {
                Width::Shrink => Width::Fixed(item.inside.as_widget_mut().layout(child, renderer, &layout::Limits::new(Size::ZERO, Size::new((limits.max().width - p.x()).max(0.0), most_inside))).size().width + p.x()),
                w => w,
            })
            .collect();
        let fill = kinds.contains(&Width::Fill);
        let fixed: f32 = kinds.iter().filter_map(|w| if let Width::Fixed(w) = w { Some(w) } else { None }).sum();
        let room = if fill { limits.max().width } else { fixed + gaps };
        let widths = self.widths(&kinds, room, |i| held[i]);
        // Whole dots: each edge rounded, so the faces don't blur and the gaps stay even.
        let mut edges = Vec::with_capacity(n);
        let mut at = 0.0;
        for w in &widths {
            let x = f32::round(at);
            edges.push((x, (f32::round(at + w) - x).max(0.0)));
            at += w + self.spacing;
        }
        let mut nodes: Vec<layout::Node> = self
            .items
            .iter_mut()
            .zip(&mut tree.children)
            .zip(&edges)
            .map(|((item, child), &(_, w))| item.inside.as_widget_mut().layout(child, renderer, &layout::Limits::new(Size::ZERO, Size::new((w - p.x()).max(0.0), most_inside))))
            .collect();
        let tallest = nodes.iter().map(|n| n.size().height).fold(0.0, f32::max);
        let h = self.height.unwrap_or(tallest + p.y());
        let slots: Vec<Rectangle> = edges.iter().map(|&(x, w)| Rectangle::new(Point::new(x, 0.0), Size::new(w, h))).collect();
        for (node, slot) in nodes.iter_mut().zip(&slots) {
            let c = node.size();
            let x = slot.x + p.left + ((slot.width - p.x() - c.width) / 2.0).max(0.0);
            let y = p.top + ((h - p.y() - c.height) / 2.0).max(0.0);
            node.move_to_mut(Point::new(x.round(), y.round()));
        }
        let s = tree.state.downcast_mut::<State>();
        if s.ones.len() != n {
            s.ones = self.items.iter().zip(&slots).map(|(i, &slot)| One { corners: Corners::on(i.look.rest.map(|r| r.min(Self::cap(slot))), self.morph), grow: Tween::new(0.0, motion::SPATIAL_FAST) }).collect();
        }
        s.slots = slots;
        let width = edges.last().map_or(0.0, |&(x, w)| x + w).max(if fill { room } else { 0.0 });
        layout::Node::with_children(Size::new(width, h), nodes)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        for ((item, child), l) in self.items.iter_mut().zip(&mut tree.children).zip(layout.children()) {
            item.inside.as_widget_mut().update(child, event, l, cursor, renderer, clipboard, shell, viewport);
        }
        let taken = shell.is_event_captured();
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        s.now = now;
        let corner = layout.bounds().position() - Point::ORIGIN;
        let over = cursor.position().and_then(|p| self.at(s, corner, p)).filter(|&i| self.items.get(i).is_some_and(|it| it.on.is_some()));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if !taken && over.is_some() => {
                s.held = over;
                if !self.shared {
                    shell.capture_event();
                }
            }
            // The release is left to others (a taken one starves the widgets after). One
            // already taken (a held `Reorder` row dropped) only lets go a shared face; a
            // press this button took itself is its own click even so: a `Reorder` takes
            // the release after a button's press only to stop its item's own on-release
            // (`drag.rs` `down`; the browser tab's X would be dead behind it).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(i) = s.held.take()
                    && over == Some(i)
                    && (!taken || !self.shared)
                    && let Some(on) = self.items[i].on.clone()
                {
                    shell.publish(on);
                }
            }
            _ => {}
        }
        if s.over != over {
            s.over = over;
            shell.request_redraw();
        }
        let (mut moving, mut resizing) = (false, false);
        for (i, (item, one)) in self.items.iter().zip(&mut s.ones).enumerate() {
            let held = s.held == Some(i);
            let cap = s.slots.get(i).map_or(f32::MAX, |&r| Self::cap(r));
            one.corners.aim(item.look.rest, item.look.held.filter(|_| held), cap, now);
            if self.grow {
                one.grow.go(if held { 1.0 } else { 0.0 }, now);
                resizing |= one.grow.moving(now);
            }
            moving |= one.corners.moving(now);
        }
        if moving || resizing {
            shell.request_redraw();
        }
        if resizing {
            shell.invalidate_layout();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let corner: Vector = layout.bounds().position() - Point::ORIGIN;
        for (i, ((item, child), l)) in self.items.iter().zip(&tree.children).zip(layout.children()).enumerate() {
            if let (Some(slot), Some(one)) = (s.slots.get(i), s.ones.get(i)) {
                let radius = one.corners.radius(s.now);
                let bounds = *slot + corner;
                renderer.fill_quad(renderer::Quad { bounds, border: Border { radius, ..Default::default() }, ..Default::default() }, item.look.face);
                let layer = if s.held == Some(i) {
                    PRESS
                } else if s.over == Some(i) {
                    HOVER
                } else {
                    0.0
                };
                if layer > 0.0 {
                    renderer.fill_quad(renderer::Quad { bounds, border: Border { radius, ..Default::default() }, ..Default::default() }, item.look.words.scale_alpha(layer));
                }
            }
            item.inside.as_widget().draw(child, renderer, theme, style, l, cursor, viewport);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        let corner = layout.bounds().position() - Point::ORIGIN;
        let inside = self.items.iter().zip(&tree.children).zip(layout.children()).map(|((item, child), l)| item.inside.as_widget().mouse_interaction(child, l, cursor, viewport, renderer)).max().unwrap_or_default();
        let on = cursor.position().and_then(|p| self.at(s, corner, p)).is_some_and(|i| self.items[i].on.is_some());
        if inside == mouse::Interaction::None && on { mouse::Interaction::Pointer } else { inside }
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let s = tree.state.downcast_ref::<State>();
        let corner = layout.bounds().position() - Point::ORIGIN;
        for (slot, one) in s.slots.iter().zip(&s.ones) {
            operation.custom(None, *slot + corner, &mut Face(one.corners.radius(s.now)));
        }
        for ((item, child), l) in self.items.iter_mut().zip(&mut tree.children).zip(layout.children()) {
            item.inside.as_widget_mut().operate(child, l, renderer, operation);
        }
    }
}

impl<'a, M: Clone + 'a> From<Press<'a, M>> for Element<'a, M> {
    fn from(p: Press<'a, M>) -> Self {
        Element::new(p)
    }
}

/// Caelestia's picture button (`IconButton.Text`, the settings window's corner button,
/// `modules/nexus/Nexus.qml` `windowBtn`; Left Panel Full Size step 2): no face, no
/// hover patch (its `stateLayer.opacity: 0`); the picture eases from `Pair`'s plain copy
/// to its lit one while the pointer is on it and is drawn at `HELD_SCALE` its size while
/// held, both on `motion::EFFECTS`; `on` sent on a release over it after a press on it.
/// As big as Caelestia's: its label's line (Material Symbols: 1.25 its size, 30 at 24) and
/// 2 round it (`padding: extraSmall / 2`), 34 at 24 (measured on its settings window).
/// The picture's own blank stays (his pick 2026-11-30: our Boxicons at Caelestia's size,
/// not grown to its lines).
pub fn picture<'a, M: Clone + 'a>(pair: &Pair, on: M) -> Element<'a, M> {
    let plain = pair.get(false);
    let side = match &plain {
        image::Handle::Rgba { width, .. } => *width as f32,
        _ => ICON as f32,
    };
    Element::new(Picture { lit: pair.get(true), plain, side, on })
}

/// Caelestia's `label.scale: pressed ? 0.8 : 1`, kept at Material Look step 13 (his pick
/// 2026-12-03) over Material's icon button (a round state layer squeezing while held).
const HELD_SCALE: f32 = 0.8;

struct Picture<M> {
    plain: image::Handle,
    lit: image::Handle,
    /// The picture's own size, read off it.
    side: f32,
    on: M,
}

impl<M> Picture<M> {
    fn room(&self) -> f32 {
        (self.side * 1.25).round() + SPACE_50
    }
}

struct Shown {
    /// 0 plain, 1 lit.
    lit: Tween,
    scale: Tween,
    held: bool,
    now: Instant,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Picture<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Shown>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Shown { lit: Tween::new(0.0, motion::EFFECTS), scale: Tween::new(1.0, motion::EFFECTS), held: false, now: Instant::now() })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.room()), Length::Fixed(self.room()))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.room(), self.room()))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<Shown>();
        s.now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over && !shell.is_event_captured() => {
                s.held = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                if over {
                    shell.publish(self.on.clone());
                }
            }
            _ => {}
        }
        let now = s.now;
        s.lit.go(if over { 1.0 } else { 0.0 }, now);
        s.scale.go(if s.held { HELD_SCALE } else { 1.0 }, now);
        if s.lit.moving(now) || s.scale.moving(now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<Shown>();
        let b = layout.bounds();
        let side = self.side * s.scale.value(s.now);
        let spot = Rectangle::new(Point::new(b.center_x() - side / 2.0, b.center_y() - side / 2.0), Size::new(side, side));
        // The lit copy over the plain one, as see-through as it is far from lit.
        renderer.draw_image(image::Image::new(self.plain.clone()), spot, *viewport);
        let lit = s.lit.value(s.now).clamp(0.0, 1.0);
        if lit > 0.0 {
            renderer.draw_image(image::Image { opacity: lit, ..image::Image::new(self.lit.clone()) }, spot, *viewport);
        }
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }
}

/// Apple's form rows (Apple Look step 4, his pick 2026-12-09; macOS 27's `Form` and
/// `Form Row` since steps 15 and 17): a one-line row 42 tall, one with a subtitle 50; what
/// they hold 10 in from each end (the kit's rows sit 10 in); the group one box, corners 12
/// (the kit's `Form`, as its Group Box: `style::SECTION_CORNER`), Apple's quaternary fill
/// (3%), no line round it, and a 1 line of Labels/Quinary (5%) between rows, as wide as the
/// rows (10 in each side). macOS 15's 36, corners 6, quinary fill and a line round the box
/// before.
pub const FORM_ROW: f32 = 42.0;
const FORM_IN: f32 = 10.0;
const FORM_CORNER: f32 = crate::style::SECTION_CORNER;
const FORM_EDGE: f32 = 0.05;
/// Over and under what a row holds: a title over a subtitle (16 + 2 + 14) centred in 50.
/// Apple's sits 10 over and 8 under; centred is 9 each.
const FORM_PAD: f32 = 9.0;

/// Apple's form group: each row `left` (a title, or a title over a subtitle: `form_title`)
/// and `right` (a control, a `value`, or nothing) with a press anywhere on it its act
/// (`None`: the control takes the clicks). No hover or press look (Apple's rows have
/// none); sent on a release over the row.
pub fn form<'a, M: Clone + 'a>(rows: Vec<(Element<'a, M>, Element<'a, M>, Option<M>)>, c: &Colours) -> Element<'a, M> {
    use crate::colours::apple;
    use iced::widget::{Column, container, row, space};
    let edge = c.grey(FORM_EDGE);
    let clear = Look { face: Color::TRANSPARENT, words: Color::TRANSPARENT, rest: [0.0; 4], held: None };
    let mut items: Vec<Element<'a, M>> = Vec::new();
    for (i, (left, right, act)) in rows.into_iter().enumerate() {
        if i > 0 {
            let line = container(space().width(Length::Fill).height(1.0)).style(move |_| container::Style { background: Some(edge.into()), ..Default::default() });
            items.push(container(line).padding([0.0, FORM_IN]).into());
        }
        let strut = space().width(0.0).height(FORM_ROW - 2.0 * FORM_PAD);
        let inside = row![strut, container(left).width(Length::Fill), right].spacing(FORM_IN).align_y(iced::Alignment::Center);
        items.push(button(inside, clear, act).width(Width::Fill).padding([FORM_PAD, FORM_IN]).into());
    }
    let fill = c.grey(apple::FILL_QUATERNARY);
    container(Column::with_children(items)).style(move |_| container::Style { background: Some(fill.into()), border: border::rounded(FORM_CORNER), ..Default::default() }).into()
}

/// A form row's title (Apple's Body, label grey) over its subtitle (Subheadline,
/// secondary grey), 2 apart; no subtitle: the title alone.
pub fn form_title<'a, M: 'a>(title: impl iced::widget::text::IntoFragment<'a>, subtitle: Option<iced::widget::text::Fragment<'a>>, c: &Colours) -> Element<'a, M> {
    use crate::colours::apple;
    use crate::style::apple as words;
    let line = |w: crate::style::Role| iced::widget::text::LineHeight::Absolute(w.line.into());
    let title = iced::widget::text(title).size(words::BODY.size).font(words::BODY.font()).line_height(line(words::BODY)).color(c.grey(apple::LABEL));
    match subtitle {
        Some(s) => iced::widget::column![title, iced::widget::text(s).size(words::SUBHEADLINE.size).font(words::SUBHEADLINE.font()).line_height(line(words::SUBHEADLINE)).color(c.secondary_label())].spacing(2.0).into(),
        None => title.into(),
    }
}

/// Apple's form rows for a list of names, each with `end` at its end (a `value`, a
/// switch) and its act: the calendar's details page, Scribe's Setup box (they were
/// Material's segmented list rows till Apple Look step 4).
pub fn segmented<'a, M: Clone + 'a>(rows: Vec<(&'a str, Element<'a, M>, Option<M>)>, c: &Colours) -> Element<'a, M> {
    form(rows.into_iter().map(|(label, end, act)| (form_title(label, None, c), end, act)).collect(), c)
}

/// A form row's value at its end (`Right Accessories/Label`): Apple's Body, secondary grey.
pub fn value<'a, M: 'a>(words: String, c: &Colours) -> Element<'a, M> {
    use crate::style::apple::BODY;
    iced::widget::text(words).size(BODY.size).font(BODY.font()).line_height(iced::widget::text::LineHeight::Absolute(BODY.line.into())).color(c.secondary_label()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(held: Option<usize>) -> Vec<f32> {
        let look = Look { face: Color::BLACK, words: Color::WHITE, rest: [0.0; 4], held: None };
        let one = |w| item(iced::widget::space(), look, None::<()>, w);
        let p = row(vec![one(Width::Fixed(40.0)), one(Width::Fixed(60.0)), one(Width::Fill), one(Width::Fixed(60.0)), one(Width::Fixed(40.0))], 40.0);
        let kinds: Vec<Width> = p.items.iter().map(|i| i.width).collect();
        p.widths(&kinds, 400.0, |i| if Some(i) == held { 1.0 } else { 0.0 })
    }

    #[test]
    fn the_held_one_grows_by_15_percent_and_its_neighbours_give_way() {
        // 12 apart: 400 - 4 x 12 - 200 fixed leaves 152 to the filling one.
        assert_eq!(widths(None), vec![40.0, 60.0, 152.0, 60.0, 40.0]);
        // Between two: half from each. At an end: all from its one neighbour.
        let near = |a: Vec<f32>, b: [f32; 5]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
        assert!(near(widths(Some(2)), [40.0, 48.6, 174.8, 48.6, 40.0]), "{:?}", widths(Some(2)));
        assert!(near(widths(Some(0)), [46.0, 54.0, 152.0, 60.0, 40.0]), "{:?}", widths(Some(0)));
        assert!(near(widths(Some(1)), [35.5, 69.0, 147.5, 60.0, 40.0]), "{:?}", widths(Some(1)));
        for held in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            assert!((widths(held).iter().sum::<f32>() - 352.0).abs() < 1e-3, "the row keeps its width");
        }
    }

    #[test]
    fn joined_rows_round_only_the_outer_ends() {
        assert_eq!(joined(0, 1, 4.0), [CORNER_EXTRA_LARGE; 4]);
        assert_eq!(joined(0, 3, 4.0), [CORNER_EXTRA_LARGE, CORNER_EXTRA_LARGE, 4.0, 4.0]);
        assert_eq!(joined(1, 3, 0.0), [0.0; 4]);
        assert_eq!(joined(2, 3, 4.0), [4.0, 4.0, CORNER_EXTRA_LARGE, CORNER_EXTRA_LARGE]);
    }
}
