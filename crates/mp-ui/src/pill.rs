//! The strip pills' highlight (his calls 2026-10-30): an accent pill that rests on
//! one item, or on none (a button bar), and slides, on the rulebook's move as the workspace
//! selector's, to the one whose menu shows or to a new pick. The items are drawn plain,
//! then a second, picked copy inside the pill's clip, so what it covers changes colour
//! as it moves (the workspace selector's way, Caelestia's `Colouriser`). Down a column (a
//! song list) or across a row (a button bar: Windows' `IconBar`, M&P Library step 3).
//! It moves as the Media tab's buttons pill (his call 2026-10-31): with nothing to rest
//! on it fades in where it lands and fades out where it was. Since Noctalia Look step 6
//! (his pick 2026-11-08) it no longer follows the pointer: the item under it gets a
//! hover patch, shown at once, none on the pill's own item (Noctalia's `Tab` /
//! `TabActive` buttons); a gap between items belongs to the nearest one, so the patch
//! never blinks off between them. Its greys are Search's for a card (Search Look): the
//! pill `wash`, the patch `hover`. A grid (`grid`, Notes' picture picker: Iconize's
//! tiles) is a column of rows, its items the rows' own; the pill slides both ways.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::widget::{Container, Image, Text, container, image, text};
use iced::{Alignment, Color, Element, Event, Length, Padding, Pixels, Rectangle, Renderer, Size, Theme, border, window};

use crate::colours::Colours;
use crate::motion::{self, Tween};
use crate::icon::Pair;
use crate::paint::mix;
use crate::style::{CORNER_FULL, HOVER, LABEL_LARGE, SPACE_200, SPACE_300};

/// A side list's row, Material's navigation drawer item (Material Look step 4, his pick
/// 2026-12-01; the sheet's `NavigationDrawerTokens`, Compose's `NavigationDrawerItem` at
/// the sheet's pinned commit for its padding): `line` 16 in at its start and 24 at its
/// end, `ROW` tall, the list's width, cut at its end; its picture `picture`, then 12
/// (`SPACE_150`), then its words `name`. The File Explorer's places, Notes' pages and
/// vault switcher, the browser's tabs. A column of them goes in a `Highlight` resting on
/// the open one: Material's fully round `secondary_container` pill, sliding (ours).
pub fn row<'a, Message: 'a>(line: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    container(line).padding(Padding { left: SPACE_200, right: SPACE_300, ..Padding::ZERO }).height(ROW).width(Length::Fill).align_y(Alignment::Center).clip(true)
}

/// A side row's height: `ActiveIndicatorHeight`.
pub const ROW: f32 = 56.0;

/// A side row's words: label large in `ink` (`ink`, or a lifted row's), on one line.
pub fn name<'a>(words: impl text::IntoFragment<'a>, ink: Color) -> Text<'a> {
    text(words).size(LABEL_LARGE.size).font(LABEL_LARGE.font()).line_height(Pixels(LABEL_LARGE.line)).color(ink).wrapping(text::Wrapping::None)
}

/// A side row's picture, 24 (`IconSize`), in its words' colour.
pub fn picture(pair: &Pair, ink: Color) -> Image {
    image(pair.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32)
}

/// A side row's picture size: `IconSize`.
pub const PICTURE: u32 = 24;

/// A side row's words and pictures: `on_surface_variant`, `on_secondary_container` on the
/// pill (`InactiveLabelTextColor` / `ActiveLabelTextColor`); a row lifted by
/// `drag::Reorder::lift` takes `on_primary`.
pub fn ink(lit: bool, c: &Colours) -> Color {
    if lit { c.on_secondary_container } else { c.on_surface_variant }
}

pub struct Highlight<'a, Message> {
    /// A column of items, plain, taking the pointer.
    plain: Element<'a, Message>,
    /// The same column, laid out alike, picked (`ink`); none = never a pill (`hover`).
    lit: Option<Element<'a, Message>>,
    /// The item it rests on; none = no pill.
    rest: Option<usize>,
    /// The item whose menu shows, held while the pointer is on the menu.
    held: Option<usize>,
    accent: Color,
    /// The hovered item's patch.
    patch: Color,
    /// Items sit side by side, not stacked.
    across: bool,
    /// The pill's thickness, centred on the items; none = each item's own.
    thick: Option<f32>,
    /// Its corner (and the patch's); none = fully round (`style::CORNER_FULL`, Caelestia's tab pill).
    corner: Option<f32>,
    /// Standing down: no pill (an item held to drag wears the accent itself, as
    /// Windows' `TrackList` `hold`).
    off: bool,
    /// Items out of reach (greyed out): no patch on them.
    skip: Vec<usize>,
    /// A line this thick along the items' foot instead of a pill behind them (`under`).
    under: Option<f32>,
    /// A column of rows, the items the rows' own (`grid`).
    grid: bool,
}

impl<'a, Message> Highlight<'a, Message> {
    pub fn new(plain: impl Into<Element<'a, Message>>, lit: impl Into<Element<'a, Message>>, rest: Option<usize>, held: Option<usize>, c: &Colours) -> Self {
        Self { lit: Some(lit.into()), rest, held, ..Self::hover(plain, c) }
    }

    /// The hover patch alone, no pill ever (a drop menu's rows): no lit copy is built.
    pub fn hover(plain: impl Into<Element<'a, Message>>, c: &Colours) -> Self {
        let (accent, patch) = (c.secondary_container, mix(c.surface_container, c.on_surface, HOVER));
        Self { plain: plain.into(), lit: None, rest: None, held: None, accent, patch, across: false, thick: None, corner: None, off: false, skip: Vec::new(), under: None, grid: false }
    }

    pub fn across(mut self) -> Self {
        self.across = true;
        self
    }

    /// The pill's colour, when it lies on something other than the card (`bar::Bar`'s track).
    pub fn accent(mut self, accent: Color) -> Self {
        self.accent = accent;
        self
    }

    pub fn thick(mut self, thick: f32) -> Self {
        self.thick = Some(thick);
        self
    }

    pub fn corner(mut self, corner: f32) -> Self {
        self.corner = Some(corner);
        self
    }

    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }

    pub fn skip(mut self, skip: Vec<usize>) -> Self {
        self.skip = skip;
        self
    }
    /// A line `thick` along the items' foot instead of a pill behind them, its top corners
    /// round, sliding the same way (Caelestia's tab indicator, `tabs`; across only).
    pub fn under(mut self, thick: f32) -> Self {
        self.under = Some(thick);
        self
    }

    /// A grid: `plain` (and `lit`) a column of rows, the items the rows' own, counted row
    /// by row; the patch on the item under the pointer (none off them: a short last row),
    /// the pill sliding across and down.
    pub fn grid(mut self) -> Self {
        self.grid = true;
        self
    }
}

/// The items' places: the children, or in a grid the rows' children.
fn items(plain: Layout<'_>, grid: bool) -> Vec<Rectangle> {
    if grid { plain.children().flat_map(|row| row.children()).map(|i| i.bounds()).collect() } else { plain.children().map(|i| i.bounds()).collect() }
}

struct State {
    /// The pill's start and length along the items, from the widget's start.
    pill: Option<(Tween, Tween)>,
    /// How shown it is, 0 to 1.
    alpha: Tween,
    /// Where the item it is on sits across: start (from the widget's) and thickness.
    cross: (f32, f32),
    /// In a grid, the same sliding (`grid`).
    across: Option<(Tween, Tween)>,
    /// The item under the pointer.
    hover: Option<usize>,
    now: Option<Instant>,
}

impl<Message> Widget<Message, Theme, Renderer> for Highlight<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { pill: None, alpha: Tween::new(0.0, motion::EFFECTS), cross: (0.0, 0.0), across: None, hover: None, now: None })
    }

    fn children(&self) -> Vec<Tree> {
        std::iter::once(&self.plain).chain(&self.lit).map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&std::iter::once(&self.plain).chain(&self.lit).collect::<Vec<_>>());
    }

    fn size(&self) -> Size<Length> {
        self.plain.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let plain = self.plain.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        let lit = self.lit.as_mut().map(|lit| lit.as_widget_mut().layout(&mut tree.children[1], renderer, limits));
        layout::Node::with_children(plain.size(), std::iter::once(plain).chain(lit).collect())
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) {
        let plain = layout.children().next().expect("plain");
        self.plain.as_widget_mut().update(&mut tree.children[0], event, plain, cursor, renderer, clipboard, shell, viewport);
        let s = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        s.now = Some(now);
        let items = items(plain, self.grid);
        let b = layout.bounds();
        // Anywhere on the widget: the nearest item along it, gaps included (a grid: the one under it).
        let along = |r: &Rectangle, p: iced::Point| if self.across { (r.x - p.x).max(p.x - r.x - r.width) } else { (r.y - p.y).max(p.y - r.y - r.height) };
        let nearest = |p: iced::Point| if self.grid { items.iter().position(|r| r.contains(p)) } else { (0..items.len()).min_by(|&i, &j| along(&items[i], p).total_cmp(&along(&items[j], p))) };
        let hovered = cursor.position_over(b).and_then(nearest).filter(|i| !self.skip.contains(i));
        if hovered != s.hover {
            s.hover = hovered;
            shell.request_redraw();
        }
        let Some(item) = self.held.or(self.rest).filter(|_| !self.off).and_then(|i| items.get(i)) else {
            // Gone: it fades out where it is.
            s.alpha.go(0.0, now);
            if s.alpha.moving(now) {
                shell.request_redraw();
            }
            return;
        };
        let (y, h) = if self.across { (item.x - b.x, item.width) } else { (item.y - b.y, item.height) };
        s.cross = if self.across { (item.y - b.y, item.height) } else { (item.x - b.x, item.width) };
        let (py, ph) = s.pill.get_or_insert_with(|| (Tween::new(y, motion::SPATIAL), Tween::new(h, motion::SPATIAL)));
        // Unseen: it shows where it lands; seen: it slides there.
        if s.alpha.value(now) < 0.01 {
            py.set(y);
            ph.set(h);
        } else {
            py.go(y, now);
            ph.go(h, now);
        }
        let mut moving = py.moving(now) || ph.moving(now);
        if self.grid {
            let (x, w) = s.cross;
            let (px, pw) = s.across.get_or_insert_with(|| (Tween::new(x, motion::SPATIAL), Tween::new(w, motion::SPATIAL)));
            if s.alpha.value(now) < 0.01 {
                px.set(x);
                pw.set(w);
            } else {
                px.go(x, now);
                pw.go(w, now);
            }
            moving = moving || px.moving(now) || pw.moving(now);
        }
        s.alpha.go(1.0, now);
        if moving || s.alpha.moving(now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let mut children = layout.children();
        let (plain, lit) = (children.next().expect("plain"), children.next());
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let corner = self.corner.unwrap_or(CORNER_FULL);
        // Noctalia's hover, under the items: the item's square, the pill's thickness across.
        let picked = self.held.or(self.rest);
        let hovered = s.hover.filter(|&i| !self.off && Some(i) != picked).and_then(|i| items(plain, self.grid).get(i).copied());
        if let Some(item) = hovered {
            let patch = match (self.thick, self.across) {
                (Some(t), true) => Rectangle { y: b.y + (b.height - t) / 2.0, height: t, ..item },
                (Some(t), false) => Rectangle { x: b.x + (b.width - t) / 2.0, width: t, ..item },
                (None, _) => item,
            };
            let patch = snap(patch);
            if let Some(view) = patch.intersection(viewport) {
                renderer.with_layer(snap(view), |renderer| {
                    renderer.fill_quad(renderer::Quad { bounds: patch, border: border::rounded(corner), ..Default::default() }, self.patch);
                });
            }
        }
        self.plain.as_widget().draw(&tree.children[0], renderer, theme, style, plain, cursor, viewport);
        let (Some((py, ph)), Some(now), Some(lit_copy), Some(lit)) = (&s.pill, s.now, &self.lit, lit) else { return };
        let alpha = s.alpha.value(now).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let (start, along) = (py.value(now), ph.value(now));
        let (cross, thick) = match (self.thick, &s.across) {
            (Some(t), _) => ((if self.across { b.height } else { b.width } - t) / 2.0, t),
            (None, Some((px, pw))) if self.grid => (px.value(now), pw.value(now)),
            (None, _) => s.cross,
        };
        let pill = if self.across { Rectangle { x: b.x + start, y: b.y + cross, width: along, height: thick } } else { Rectangle { x: b.x + cross, y: b.y + start, width: thick, height: along } };
        let (pill, radius) = match self.under {
            Some(t) => (Rectangle { y: b.y + b.height - t, height: t, ..pill }, border::Radius { top_left: t, top_right: t, bottom_right: 0.0, bottom_left: 0.0 }),
            None => (pill, corner.into()),
        };
        // Whole pixels on screen, not just from the widget's start (a parent can sit on a
        // part pixel, as under a 45.6 header): the CPU renderer redraws a
        // shape's exact bounds, so a part-covered edge pixel stays behind as a line.
        let pill = snap(pill);
        // A layer is cut to its own bounds only, never to the one it sits in (iced's
        // `layer::Stack::push_clip`): cut to the view, or a list scrolled fast paints the
        // pill, lagging on a row gone by, past the list's edge (the music box's Tracks).
        let Some(view) = pill.intersection(viewport) else { return };
        renderer.with_layer(snap(view), |renderer| {
            renderer.fill_quad(renderer::Quad { bounds: pill, border: border::rounded(radius), ..Default::default() }, self.accent.scale_alpha(alpha));
            // iced can't fade a whole copy, so the lit one takes over halfway through
            // the fade (the Media tab fades each picture; 75 ms either way here).
            if alpha >= 0.5 {
                lit_copy.as_widget().draw(&tree.children[1], renderer, theme, style, lit, cursor, viewport);
            }
        });
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let plain = layout.children().next().expect("plain");
        self.plain.as_widget().mouse_interaction(&tree.children[0], plain, cursor, viewport, renderer)
    }
}

/// A rectangle on whole pixels of the screen.
fn snap(r: Rectangle) -> Rectangle {
    let (x, y) = (r.x.round(), r.y.round());
    Rectangle { x, y, width: (r.x + r.width).round() - x, height: (r.y + r.height).round() - y }
}

impl<'a, Message: 'a> From<Highlight<'a, Message>> for Element<'a, Message> {
    fn from(h: Highlight<'a, Message>) -> Self {
        Element::new(h)
    }
}
