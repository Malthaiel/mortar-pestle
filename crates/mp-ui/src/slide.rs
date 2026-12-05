//! Pages side by side, one shown (Music Tab Redesign step 1, his ask: "the sliding
//! animation you are going to create"): Caelestia's dashboard (`modules/dashboard/
//! Content.qml` @bcbb5d5: the pages sit in a row, the view glides to the picked one's
//! place, its width and height glide to that page's size at the same time) as Windows
//! copied it (`Dashboard.jsx` `.dash-row`, a `translateX` over `--dur-spatial`), on the
//! rulebook's move time (`motion::SPATIAL`). The pages lie a gap apart (`SPACE_100`, or `.gap(g)`), so the boxes inside never touch as
//! they pass. Caelestia's finger-drag between pages is left out (Windows left it too).
//!
//! Each page takes its own size; the view is the shown page's, gliding when it
//! changes, and cuts off what lies outside it. Only the pages in view are drawn and
//! hear the pointer. `.down()` stacks the pages top to bottom instead, the view gliding
//! up and down the same way (the music box's big box, his ask 2026-11-24: "apply that
//! to changing the right section ... but vertically"). The slide is as wide (and tall)
//! as its pages ask: a page filling its place makes it fill its place.
//!
//! Material (Material Look step 17, checked 2026-12-03): `motion::SPATIAL` is the spring
//! Material moves its own panes on (Compose `PaneMotionDefaults.AnimationSpec`, 0.8 /
//! 380, androidx @4c92ebf). Compose's bare pager settles on a no-bounce 400 instead
//! (`PagerDefaults`): a foundation default, not Material's; not copied.
//!
//! While it slides, each page on its way lies on a sheet of its own (`Renderer::
//! with_inner_sheet`), painted once where it rests and moved by niri with the sheet round
//! it; at rest the pages are back on that sheet. Repainted as they moved, the right
//! panel's tabs painted their whole 398 x 1368 sheet every picture, ~3 ms, and 28 of 100
//! pictures came late on the big screen (Fast Panel Motion, measured 2026-11-29). The
//! slide starts a picture after it is picked, once those sheets are painted (the
//! drawers' `wait`). Something drawn over the pages on the sheet round them (a drop menu
//! on a drawer's `.over`) lies under them while they slide.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay, renderer};
use iced::time::Instant;
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::motion::{self, Tween};
use crate::style::SPACE_100;

pub struct Slide<'a, Message> {
    pages: Vec<Element<'a, Message>>,
    current: usize,
    gap: f32,
    down: bool,
}

/// `pages` left to right, `current` shown.
pub fn slide<'a, Message>(pages: Vec<Element<'a, Message>>, current: usize) -> Slide<'a, Message> {
    let current = current.min(pages.len().saturating_sub(1));
    Slide { pages, current, gap: SPACE_100, down: false }
}

impl<Message> Slide<'_, Message> {
    /// The gap between the pages (the music box's: its sections' gap, so they pass as
    /// far apart as they sit).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// The pages top to bottom, the view gliding up and down.
    pub fn down(mut self) -> Self {
        self.down = true;
        self
    }
}

struct State {
    now: Instant,
    shown: Option<usize>,
    /// The view's start along the pages (its left, or its top `down`), and its size.
    x: Tween,
    w: Tween,
    h: Tween,
    /// Pictures before a slide starts, and where it goes: the view's start and size.
    wait: u8,
    goal: Option<[f32; 3]>,
    /// While it slides: the least and most of the view's starts on its way, and the
    /// pages laid out at their own top left, drawn from there onto their sheets (laid out
    /// where they are and shifted back, their text read as changed every picture).
    along: Option<(f32, f32)>,
    rest: Vec<layout::Node>,
}

impl State {
    fn moving(&self, now: Instant) -> bool {
        self.x.moving(now) || self.w.moving(now) || self.h.moving(now)
    }
}

impl<Message> Slide<'_, Message> {
    /// The pages' places and sizes in the view: those it shows.
    fn in_view<'b>(&self, layout: Layout<'b>) -> impl Iterator<Item = (usize, Layout<'b>)> {
        let view = layout.bounds();
        layout.children().enumerate().filter(move |(_, l)| l.bounds().intersects(&view))
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Slide<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let tween = || Tween::new(0.0, motion::SPATIAL);
        tree::State::new(State { now: Instant::now(), shown: None, x: tween(), w: tween(), h: tween(), wait: 0, goal: None, along: None, rest: Vec::new() })
    }

    fn children(&self) -> Vec<Tree> {
        self.pages.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.pages);
    }

    fn size(&self) -> Size<Length> {
        // A page filling its place: the slide fills it, so a row lays it out after its
        // fixed parts and the page gets the room they leave (the big window's big box).
        let fill = |l: Length| if l == Length::Fill { Length::Fill } else { Length::Shrink };
        self.pages
            .iter()
            .map(|p| p.as_widget().size_hint())
            .fold(Size::new(Length::Shrink, Length::Shrink), |a, p| Size::new(if a.width == Length::Fill { a.width } else { fill(p.width) }, if a.height == Length::Fill { a.height } else { fill(p.height) }))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let page_limits = layout::Limits::new(Size::ZERO, limits.max());
        let nodes: Vec<layout::Node> = self.pages.iter_mut().zip(&mut tree.children).map(|(page, t)| page.as_widget_mut().layout(t, renderer, &page_limits)).collect();
        let mut xs = Vec::with_capacity(nodes.len());
        let mut x = 0.0;
        for n in &nodes {
            xs.push(x);
            x += if self.down { n.size().height } else { n.size().width } + self.gap;
        }
        let s = tree.state.downcast_mut::<State>();
        let Some(page) = nodes.get(self.current).map(layout::Node::size) else {
            return layout::Node::new(Size::ZERO);
        };
        let (to_x, now) = (xs[self.current], Instant::now());
        match s.shown {
            // First drawn: there at once.
            None => {
                s.x.set(to_x);
                s.w.set(page.width);
                s.h.set(page.height);
            }
            // Another page: the view glides to it, from the second picture on (`update`).
            Some(shown) if shown != self.current => {
                let from = s.x.value(s.now.max(now));
                let (lo, hi) = s.along.unwrap_or((from, from));
                s.along = Some((lo.min(from).min(to_x), hi.max(from).max(to_x)));
                s.goal = Some([to_x, page.width, page.height]);
                s.wait = 2;
            }
            // Still to start: there, with what it holds now.
            Some(_) if s.goal.is_some() => s.goal = Some([to_x, page.width, page.height]),
            // The same page: a page before it changing width keeps it in place, its own
            // size changing glides the view (Caelestia's `Behavior`s).
            Some(_) => {
                s.x.follow(to_x);
                s.w.go(page.width, now);
                s.h.go(page.height, now);
            }
        }
        s.shown = Some(self.current);
        s.rest = if s.along.is_some() { nodes.clone() } else { Vec::new() };
        let at = s.now.max(now);
        let left = s.x.value(at);
        let size = limits.resolve(Length::Shrink, Length::Shrink, Size::new(s.w.value(at).round(), s.h.value(at).round()));
        let down = self.down;
        let children = nodes.into_iter().zip(xs).map(|(n, x)| n.move_to(if down { Point::new(0.0, (x - left).round()) } else { Point::new((x - left).round(), 0.0) })).collect();
        layout::Node::with_children(size, children)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.now = *now;
            s.wait = s.wait.saturating_sub(1);
            if s.wait == 0
                && let Some([x, w, h]) = s.goal.take()
            {
                s.x.go(x, *now);
                s.w.go(w, *now);
                s.h.go(h, *now);
            }
            // Arrived: this picture the pages go back on the sheet round them.
            if s.goal.is_none() && !s.x.moving(*now) {
                s.along = None;
            }
            if s.moving(*now) || s.goal.is_some() {
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        // The pointer counts only inside the view: a page passing under the box's edge
        // can't be clicked.
        let cursor = if cursor.is_over(layout.bounds()) { cursor } else { mouse::Cursor::Unavailable };
        let shown: Vec<usize> = self.in_view(layout).map(|(i, _)| i).collect();
        for ((i, page), (t, l)) in self.pages.iter_mut().enumerate().zip(tree.children.iter_mut().zip(layout.children())) {
            // Keys and the like still reach every page; the pointer only those in view.
            let pointer = matches!(event, Event::Mouse(_) | Event::Touch(_));
            if pointer && !shown.contains(&i) {
                continue;
            }
            page.as_widget_mut().update(t, event, l, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let view = layout.bounds();
        let Some(clip) = view.intersection(viewport) else { return };
        let cursor = if cursor.is_over(view) { cursor } else { mouse::Cursor::Unavailable };
        let s = tree.state.downcast_ref::<State>();
        // Sliding: every place the view passes, the pages there each on a sheet, drawn whole
        // where they rest (in the view) and shown where they are, cut to the view.
        let left = s.x.value(s.now);
        let sweep = s.along.map(|(lo, hi)| if self.down { Rectangle { y: view.y + lo - left, height: hi - lo + view.height, ..view } } else { Rectangle { x: view.x + lo - left, width: hi - lo + view.width, ..view } });
        let on_sheet = |l: &Layout<'_>| sweep.is_some_and(|w| l.bounds().intersects(&w));
        for (i, l) in layout.children().enumerate().filter(|(_, l)| on_sheet(l)) {
            let Some(node) = s.rest.get(i) else { continue };
            let rest = Layout::with_offset(view.position() - Point::ORIGIN, node);
            let shift = l.bounds().position() - rest.position();
            let place = l.bounds().intersection(&clip).map(|to| (to - shift, to));
            let cursor = cursor.position().map_or(mouse::Cursor::Unavailable, |p| mouse::Cursor::Available(p - shift));
            renderer.with_inner_sheet(rest.bounds(), place, |r| self.pages[i].as_widget().draw(&tree.children[i], r, theme, style, rest, cursor, &rest.bounds()));
        }
        renderer.with_layer(clip, |renderer| {
            for (i, l) in self.in_view(layout).filter(|(_, l)| !on_sheet(l)) {
                self.pages[i].as_widget().draw(&tree.children[i], renderer, theme, style, l, cursor, &clip);
            }
        });
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        self.in_view(layout).map(|(i, l)| self.pages[i].as_widget().mouse_interaction(&tree.children[i], l, cursor, viewport, renderer)).max().unwrap_or_default()
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((page, t), l) in self.pages.iter_mut().zip(&mut tree.children).zip(layout.children()) {
                page.as_widget_mut().operate(t, l, renderer, operation);
            }
        });
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.pages, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message: 'a> From<Slide<'a, Message>> for Element<'a, Message> {
    fn from(s: Slide<'a, Message>) -> Self {
        Element::new(s)
    }
}
