//! Caelestia's buttons (his ask 2026-11-22: Settings' side list and rows, the music
//! box's five player buttons, the calendar's blocks; caelestia-dots/shell @0e6da61
//! `components/controls/ButtonBase.qml`, `components/StateLayer.qml`,
//! `plugin/src/Caelestia/Components/buttonrow.cpp`, `modules/nexus/common/ConnectedRect.qml`):
//! a face whose corners ease (`motion::EFFECTS`, its `RadiusBehavior`) to `held` while a
//! press lasts and to new rest corners when they change, its colour easing too
//! (`StyledRect`'s colour animation); Material's state layer, its words' colour at `HOVER`
//! while the pointer is on it, `PRESS` while held (no ease); what it holds on top,
//! centred; its message sent on a release over it after a press on it. A face with no
//! message is a plain face: no patch, no press (Caelestia's rows with a control inside).
//! Not copied: the ripple spreading from the press (our renderer can't keep a circle
//! inside round corners without drawing it dot by dot).
//!
//! `shared` leaves the press to what holds the face too: a `drag::Reorder` row lifts
//! on a hold (the music box's playlist songs, his ask 2026-11-24); a release something
//! else took (the drop) lets go of the face without sending its message.
//!
//! `row` lays several side by side as Caelestia's `ButtonRow`: the ones `Width::Fill`
//! share the room the rest leave, and the one held grows `GROW` wider
//! (`motion::SPATIAL_FAST`, its `FastSpatial`) while its neighbours give the room (one
//! at an end all of it, one between two half). `joined` gives row `i` of `n` stacked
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

use crate::icon::Pair;
use crate::motion::{self, Tween};
use crate::style::{SPACE_50, HOVER, ICON, PRESS, CORNER_EXTRA_LARGE};

/// How much wider a held button in a `row` grows: Caelestia's `shapeMorphExpansion`
/// ("Apparently it's always 24px no matter the width of the button").
pub const GROW: f32 = 24.0;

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

/// A colour easing to each new one (Caelestia's `CAnim`, an effects ease).
#[derive(Debug, Clone, Copy)]
struct Fade {
    from: Color,
    to: Color,
    t: Tween,
}

impl Fade {
    fn new(c: Color) -> Self {
        Self { from: c, to: c, t: Tween::new(1.0, motion::EFFECTS) }
    }

    fn colour(&self, now: Instant) -> Color {
        let t = self.t.value(now).clamp(0.0, 1.0);
        let (a, b) = (self.from, self.to);
        Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
    }

    fn go(&mut self, c: Color, now: Instant) {
        if c != self.to {
            self.from = self.colour(now);
            self.to = c;
            self.t.set(0.0);
            self.t.go(1.0, now);
        }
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
}

/// One button as wide as its place, as tall as what it holds and `padding` (or `height`).
pub fn button<'a, M>(inside: impl Into<Element<'a, M>>, look: Look, on: Option<M>) -> Press<'a, M> {
    Press { items: vec![item(inside, look, on, Width::Fill)], spacing: 0.0, height: None, padding: Padding::ZERO, grow: false, shared: false }
}

/// Buttons side by side `spacing` apart, `height` tall, the held one growing.
pub fn row<'a, M>(items: Vec<Item<'a, M>>, spacing: f32, height: f32) -> Press<'a, M> {
    Press { items, spacing, height: Some(height), padding: Padding::ZERO, grow: true, shared: false }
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
}

struct One {
    corners: Corners,
    face: Fade,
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

    /// Each button's width: its own or a share of the room left, the held one grown and
    /// its neighbours narrower by as much (`ButtonRow::relayout`).
    /// `kinds`: each button's width, a `Shrink` one measured to `Fixed`.
    fn widths(&self, kinds: &[Width], room: f32, grown: impl Fn(usize) -> f32) -> Vec<f32> {
        let n = kinds.len();
        let gaps = self.spacing * n.saturating_sub(1) as f32;
        let fixed: f32 = kinds.iter().filter_map(|w| if let Width::Fixed(w) = w { Some(w) } else { None }).sum();
        let fills = kinds.iter().filter(|&&w| w == Width::Fill).count().max(1) as f32;
        let share = ((room - gaps - fixed) / fills).max(0.0);
        (0..n)
            .map(|i| {
                let own = match kinds[i] {
                    Width::Fixed(w) => w,
                    _ => share,
                };
                let prev = if i > 0 { grown(i - 1) / if i > 1 { 2.0 } else { 1.0 } } else { 0.0 };
                let next = if i + 1 < n { grown(i + 1) / if i + 2 < n { 2.0 } else { 1.0 } } else { 0.0 };
                own + grown(i) - prev - next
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
        let grown: Vec<f32> = (0..self.items.len()).map(|i| if grow { s.ones.get(i).map_or(0.0, |o| o.grow.value(now)) } else { 0.0 }).collect();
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
        let widths = self.widths(&kinds, room, |i| grown[i]);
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
            s.ones = self.items.iter().zip(&slots).map(|(i, &slot)| One { corners: Corners::new(i.look.rest.map(|r| r.min(Self::cap(slot)))), face: Fade::new(i.look.face), grow: Tween::new(0.0, motion::SPATIAL_FAST) }).collect();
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
            // already taken (a held `Reorder` row dropped) only lets go.
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(i) = s.held.take()
                    && over == Some(i)
                    && !taken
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
            one.face.go(item.look.face, now);
            if self.grow {
                one.grow.go(if held { GROW } else { 0.0 }, now);
                resizing |= one.grow.moving(now);
            }
            moving |= one.corners.moving(now) || one.face.t.moving(now);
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
                renderer.fill_quad(renderer::Quad { bounds, border: Border { radius, ..Default::default() }, ..Default::default() }, one.face.colour(s.now));
                let layer = if s.held == Some(i) { PRESS } else if s.over == Some(i) { HOVER } else { 0.0 };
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

/// Caelestia's `label.scale: pressed ? 0.8 : 1`.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(held: Option<usize>) -> Vec<f32> {
        let look = Look { face: Color::BLACK, words: Color::WHITE, rest: [0.0; 4], held: None };
        let one = |w| item(iced::widget::space(), look, None::<()>, w);
        let p = row(vec![one(Width::Fixed(30.0)), one(Width::Fixed(40.0)), one(Width::Fill), one(Width::Fixed(40.0)), one(Width::Fixed(30.0))], 4.0, 40.0);
        let kinds: Vec<Width> = p.items.iter().map(|i| i.width).collect();
        p.widths(&kinds, 300.0, |i| if Some(i) == held { GROW } else { 0.0 })
    }

    #[test]
    fn the_held_one_grows_and_its_neighbours_give_way() {
        assert_eq!(widths(None), vec![30.0, 40.0, 144.0, 40.0, 30.0]);
        // Between two: half from each. At an end: all from its one neighbour.
        assert_eq!(widths(Some(2)), vec![30.0, 28.0, 168.0, 28.0, 30.0]);
        assert_eq!(widths(Some(0)), vec![54.0, 16.0, 144.0, 40.0, 30.0]);
        assert_eq!(widths(Some(1)), vec![18.0, 64.0, 132.0, 40.0, 30.0]);
        for held in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            assert_eq!(widths(held).iter().sum::<f32>(), 284.0, "the row keeps its width");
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
