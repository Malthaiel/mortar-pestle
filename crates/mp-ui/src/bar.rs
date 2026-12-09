//! The default button bar (his call 2026-10-31: one part copied everywhere), Material's
//! connected button group since Material Look step 7 (his pick 2026-12-01, frame 02 of a
//! page of four looks; the sheet's `ConnectedButtonGroupSmallTokens`, Compose's
//! `ButtonGroup.kt` / `ToggleButton.kt` at the sheet's pinned commit): its buttons
//! `press::button`s `THICK` tall, `SPACE_25` apart, the bar's ends fully round and the
//! corners where two meet `INNER`, `INNER_HELD` while held; the pick (the shown page, the
//! saved choice, the button whose menu is up) `primary` / `on_primary`, fully round. The
//! other faces `secondary_container` / `on_secondary_container` (Material's tonal face, his
//! pick over its own `surface_container`, our cards' colour, where the faces vanish); a
//! button with no message is Material's disabled one (`on_surface` at 0.1 / 0.38), still.
//! A picture button `THICK` square, its picture `PICTURE` (`IconButtonSmallTokens`, his
//! pick); a word button label large, 16 each side (`ButtonSmallTokens`); a named button
//! (`named`) both, as wide as its bar: every app's side list (his pick 2026-12-07). Across
//! a row or down a column (the music box's, the side lists; Material's groups lie across
//! only), or a grid (`grid`: Files' places, his ask 2026-12-08: "like the music panel far
//! right icon buttons ... only the top right/left and bottom left/right have the more
//! rounded edge corners"), its buttons filling their cells. Picks and actions
//! alike (his pick 2026-12-01). Since step 9 the shape morphs on fast-spatial
//! (`press::Press::morph`) and the colour changes at once, as Compose's toggle buttons.
//! `segmented` draws a bar of word buttons as Apple's segmented control instead (Apple
//! Look step 4: Settings' choices; the other bars keep Material's till their steps).
//!
//! ```ignore
//! Bar::new(vec![bar::picture(&back, Some(Message::Back)), bar::words("Undo", None)], None, &colours).across()
//! ```

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::Instant;
use iced::widget::text::Text;
use iced::widget::{column, row};
use iced::widget::{container, image, text};
use iced::{Alignment, Color, Element, Event, Length, Padding, Pixels, Point, Rectangle, Renderer, Size, Theme, border, window};

use crate::colours::{Colours, apple};
use crate::icon::Pair;
use crate::motion::{self, Tween};
use crate::press::{self, Look, Width};
use crate::style::{CORNER_EXTRA_SMALL, CORNER_FULL, CORNER_SMALL, ICON, LABEL_LARGE, SPACE_25, SPACE_50, SPACE_100, SPACE_200, STRIP_PILL};

/// A bar's thickness, every button's: `ContainerHeight`.
pub const THICK: f32 = STRIP_PILL;
/// A search box's height inside a bar's thickness (`search::field`, `track`), 4 in.
pub const SLOT: f32 = THICK - 2.0 * SPACE_50;
/// A picture button's picture: `IconButtonSmallTokens.IconSize`.
pub const PICTURE: u32 = 24;
/// A bar of `n` buttons' length down a column (or across, picture buttons): `THICK` each,
/// `SPACE_25` between, as `Bar` lays them out.
pub fn long(n: usize) -> f32 {
    n as f32 * THICK + n.saturating_sub(1) as f32 * SPACE_25
}

/// Where two buttons meet: `InnerCornerCornerSize`.
pub const INNER: f32 = CORNER_SMALL;
/// The same while held: `PressedInnerCornerCornerSize`.
pub const INNER_HELD: f32 = CORNER_EXTRA_SMALL;

enum Face {
    Picture(Pair),
    Letter(char),
    Words(String),
    Named(Pair, String),
    Logo(image::Handle),
}

/// A side list's button (his pick 2026-12-07, off a compare page: the music box's button
/// column, a name right of each picture): the picture where a picture button has it,
/// centred in `THICK` from the start, its name 8 after it, 16 kept free at the end, cut
/// there; as wide as the bar. Files' places, Settings' pages.
pub fn named<'a, Message>(pair: &Pair, words: impl Into<String>, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Named(pair.clone(), words.into()), on, lit: false, wrap: None }
}

/// A button's words: label large in `ink`, on one line.
fn label<'a>(words: String, ink: Color) -> Text<'a> {
    text(words).size(LABEL_LARGE.size).font(LABEL_LARGE.font()).line_height(Pixels(LABEL_LARGE.line)).color(ink).wrapping(text::Wrapping::None)
}

/// One button: what it shows, its message (none: greyed out), lit on its own and what
/// wraps it.
pub struct Item<'a, Message> {
    face: Face,
    on: Option<Message>,
    lit: bool,
    wrap: Option<Box<dyn FnOnce(Element<'a, Message>) -> Element<'a, Message> + 'a>>,
}

/// A picture button, its picture drawn in the face's ink.
pub fn picture<'a, Message>(pair: &Pair, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Picture(pair.clone()), on, lit: false, wrap: None }
}

/// A picture button whose picture keeps its own colours: a site's logo (the browser's
/// pinned tabs, M&P Browser step 3).
pub fn logo<'a, Message>(picture: image::Handle, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Logo(picture), on, lit: false, wrap: None }
}

/// A button showing one letter at a picture's size, in the face's ink (Files' pins: their
/// folder's first letter).
pub fn letter<'a, Message>(letter: char, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Letter(letter), on, lit: false, wrap: None }
}

/// A word button (Settings' choices, Files' path pieces and Undo).
pub fn words<'a, Message>(words: impl Into<String>, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Words(words.into()), on, lit: false, wrap: None }
}

impl<'a, Message> Item<'a, Message> {
    /// Lit as a pick whatever the bar's `pick`: a group of on / off buttons, several on at
    /// once (Material's connected group of toggle buttons; the right panel's top row,
    /// Material Look app step 5, his ask 2026-12-05).
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    /// Round the whole face (`THICK` tall, its own width): `measured` for a menu opened
    /// under it, a `mouse_area` for the pointer coming and going.
    pub fn wrap(mut self, wrap: impl FnOnce(Element<'a, Message>) -> Element<'a, Message> + 'a) -> Self {
        self.wrap = Some(Box::new(wrap));
        self
    }
}

pub struct Bar<'a, Message> {
    items: Vec<Item<'a, Message>>,
    /// Buttons of the same group before it (`after`).
    before: usize,
    pick: Option<usize>,
    colours: Colours,
    across: bool,
    /// Rows of this many (`grid`), and every button's height.
    grid: Option<usize>,
    tall: f32,
    /// The face of a button not picked (`secondary_container` unless set).
    face: Option<Color>,
    segmented: bool,
}

impl<'a, Message: Clone + 'a> Bar<'a, Message> {
    /// `pick`: the button in `primary` (none: no pick).
    pub fn new(items: Vec<Item<'a, Message>>, pick: Option<usize>, c: &Colours) -> Self {
        Self { items, pick, colours: *c, across: false, before: 0, grid: None, tall: THICK, face: None, segmented: false }
    }

    /// The bar goes on a group whose first `n` members sit before it, `SPACE_25` away
    /// (the search bar holding the Start menu's cog: `search::field`'s `end`): its first
    /// button's corners there are `INNER`, not round.
    pub fn after(mut self, n: usize) -> Self {
        self.before = n;
        self
    }

    pub fn across(mut self) -> Self {
        self.across = true;
        self
    }

    /// Rows of `n`, joined as one group: only its four outer corners round, each button
    /// filling its cell. Laid out by `drag::Reorder` (`buttons()`, `.across(n)`,
    /// `SPACE_25` apart). shortcut: no grid of its own as an `Element`; add one when a grid
    /// needs no `Reorder`.
    pub fn grid(mut self, n: usize) -> Self {
        self.grid = Some(n.max(1));
        self
    }

    /// Buttons not picked on `face` instead of `secondary_container` (Files' places on the
    /// watch face's circles' `surface_container_highest`, his ask 2026-12-08).
    pub fn face(mut self, face: Color) -> Self {
        self.face = Some(face);
        self
    }

    /// Every button this tall instead of `THICK` (Files' places: `style::TOUCH`, his ask).
    pub fn height(mut self, tall: f32) -> Self {
        self.tall = tall;
        self
    }

    /// Drawn as Apple's segmented control (`Segments`), across: its pick on the slip, an
    /// item with no message greyed. Words only (`words`; a named button shows its name).
    pub fn segmented(mut self) -> Self {
        self.segmented = true;
        self
    }
}

/// Button `i` of `n`'s corners, `press::Look`'s order: the bar's ends fully round, `inner`
/// where two meet (one alone: round all round).
fn corners(i: usize, n: usize, across: bool, inner: f32) -> [f32; 4] {
    let first = if i == 0 { CORNER_FULL } else { inner };
    let last = if i + 1 == n { CORNER_FULL } else { inner };
    if across { [first, last, last, first] } else { [first, first, last, last] }
}

/// Button `i` of `n` in rows of `across`'s corners, `press::Look`'s order: the group's four
/// outer corners fully round (the first row's ends, the last row's first and the last
/// button), `inner` everywhere else.
fn grid_corners(i: usize, n: usize, across: usize, inner: f32) -> [f32; 4] {
    let round = |outer: bool| if outer { CORNER_FULL } else { inner };
    let last_row = (n.max(1) - 1) / across * across;
    [round(i == 0), round(i + 1 == across.min(n)), round(i + 1 == n), round(i == last_row)]
}

impl<'a, Message: Clone + 'a> Bar<'a, Message> {
    /// Its buttons one by one for a `drag::Reorder` (Files' pins, dragged into order), to lay
    /// out `SPACE_25` apart as the bar would. Their presses are `shared`: a button that took
    /// its press alone would leave `Reorder` no hold to lift, and `Reorder` would take its
    /// release as no click, so it did nothing (Files' side list, 2026-12-07).
    pub fn buttons(self) -> Vec<Element<'a, Message>> {
        self.faces(true)
    }

    /// The buttons, `shared` (`buttons`) or not (a bar of its own).
    fn faces(self, shared: bool) -> Vec<Element<'a, Message>> {
        let (c, n, across, k) = (self.colours, self.items.len(), self.across, self.before);
        self.items
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let picked = self.pick == Some(i) || item.lit;
                let (face, ink) = match (item.on.is_some(), picked) {
                    (false, _) => c.greyed(),
                    (true, true) => (c.primary, c.on_primary),
                    (true, false) => (self.face.unwrap_or(c.secondary_container), c.on_secondary_container),
                };
                let picture = |pair: Pair| image(pair.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32);
                let width = if matches!(item.face, Face::Named(..)) || self.grid.is_some() { Width::Fill } else { Width::Shrink };
                // A grid's button fills its cell, what it shows in the middle.
                let cell: Length = if self.grid.is_some() { Length::Fill } else { THICK.into() };
                let inside: Element<'a, Message> = match item.face {
                    Face::Picture(pair) => container(picture(pair)).center(cell).into(),
                    Face::Letter(ch) => container(text(ch.to_string()).size(PICTURE as f32).line_height(1.0).color(ink)).center(cell).into(),
                    Face::Logo(handle) => container(image(handle).width(PICTURE as f32).height(PICTURE as f32)).center(THICK).into(),
                    Face::Words(words) => container(label(words, ink)).padding([0.0, SPACE_200]).height(THICK).align_y(Alignment::Center).into(),
                    Face::Named(pair, words) => container(row![picture(pair), label(words, ink)].spacing(SPACE_100).align_y(Alignment::Center))
                        .padding(Padding { left: (THICK - PICTURE as f32) / 2.0, right: SPACE_200, ..Padding::ZERO })
                        .width(Length::Fill)
                        .height(THICK)
                        .align_y(Alignment::Center)
                        .clip(true)
                        .into(),
                };
                let inside = match item.wrap {
                    Some(wrap) => wrap(inside),
                    None => inside,
                };
                let rest = match self.grid {
                    _ if picked => [CORNER_FULL; 4],
                    Some(a) => grid_corners(i, n, a, INNER),
                    None => corners(i + k, n + k, across, INNER),
                };
                // Held, the press shape wins over the pick's (Compose's `shapeByInteraction`); one
                // alone takes a lone button's (`ButtonSmallTokens.PressedContainerShape`).
                let held = match self.grid {
                    _ if n + k == 1 => [CORNER_SMALL; 4],
                    Some(a) => grid_corners(i, n, a, INNER_HELD),
                    None => corners(i + k, n + k, across, INNER_HELD),
                };
                // A toggle button: its shape morphs on fast-spatial (`ToggleButton.kt`).
                let button = press::button(inside, Look { face, words: ink, rest, held: Some(held) }, item.on).width(width).height(self.tall).morph(motion::SPATIAL_FAST);
                if shared { button.shared().into() } else { button.into() }
            })
            .collect()
    }
}

impl<'a, Message: Clone + 'a> From<Bar<'a, Message>> for Element<'a, Message> {
    fn from(b: Bar<'a, Message>) -> Self {
        if b.segmented {
            return Element::new(Segments::new(b));
        }
        let across = b.across;
        let buttons = b.faces(false);
        if across { row(buttons).spacing(SPACE_25).into() } else { column(buttons).spacing(SPACE_25).into() }
    }
}

/// Apple's segmented control (the Apple Sheet's `Controls/Segmented Control/Single Select`
/// rows, Apple Look step 4, his pick 2026-12-09): a well `WELL` tall, corners
/// `WELL_CORNER`, Fills Tertiary; each item as wide as its words and `SEGMENT_PAD` each
/// side, `WELL_IN` in from the well, its words Apple's Body in the label grey; the pick on
/// a slip (`surface_bright`, corners `SLIP_CORNER`, the kit's two shadows, as the switch's
/// knob) sliding between picks on `SPATIAL_FAST` (Search's settle); a 1 x `SEPARATOR`
/// line of Fills Quaternary between two items, none beside the pick (a Mac hides those).
/// No hover or press look (the kit has none); the pick sent on a release over the item
/// pressed. Items keep their own widths (AppKit's fit), not the kit's equal ones: a long
/// screen name would widen every item.
const WELL: f32 = 22.0;
const WELL_CORNER: f32 = 6.0;
const WELL_IN: f32 = 1.0;
const SEGMENT_PAD: f32 = 8.0;
const SLIP_CORNER: f32 = 5.0;
const SEPARATOR: f32 = 12.0;
/// The separator's top in the well (the kit's 6, not centred).
const SEPARATOR_TOP: f32 = 6.0;

struct Segments<'a, M> {
    /// Each item's words and message (none: greyed).
    items: Vec<(Element<'a, M>, Option<M>)>,
    pick: Option<usize>,
    colours: Colours,
}

impl<'a, M: 'a> Segments<'a, M> {
    fn new(b: Bar<'a, M>) -> Self {
        let c = b.colours;
        let items = b
            .items
            .into_iter()
            .map(|item| {
                // shortcut: pictures and logos show nothing here; draw them when a segmented bar needs one.
                let words = match item.face {
                    Face::Words(w) | Face::Named(_, w) => w,
                    Face::Letter(ch) => ch.to_string(),
                    Face::Picture(_) | Face::Logo(_) => String::new(),
                };
                let ink = if item.on.is_some() { c.grey(apple::LABEL) } else { c.greyed().1 };
                let style = crate::style::apple::BODY;
                let words: Element<'a, M> = text(words).size(style.size).font(style.font()).line_height(Pixels(style.line)).color(ink).wrapping(text::Wrapping::None).into();
                (words, item.on)
            })
            .collect();
        Self { items, pick: b.pick, colours: c }
    }
}

/// The item under `x` (from the well's left), by the spans laid out.
fn item_at(spans: &[(f32, f32)], x: f32) -> Option<usize> {
    spans.iter().position(|&(start, w)| x >= start && x < start + w)
}

/// The line before item `j` shows unless the pick is on either side of it.
fn line_shows(j: usize, pick: Option<usize>) -> bool {
    !pick.is_some_and(|p| p + 1 == j || p == j)
}

struct Slots {
    /// Each item's start and width from the well's left, as last laid out.
    spans: Vec<(f32, f32)>,
    /// The slip's start and width.
    slip: Option<(Tween, Tween)>,
    pressed: Option<usize>,
    now: Instant,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Segments<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Slots>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Slots { spans: Vec::new(), slip: None, pressed: None, now: Instant::now() })
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|(words, _)| Tree::new(words)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let words: Vec<&Element<'_, M>> = self.items.iter().map(|(words, _)| words).collect();
        tree.diff_children(&words);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let mut x = WELL_IN;
        let mut spans = Vec::new();
        let nodes = self
            .items
            .iter_mut()
            .zip(&mut tree.children)
            .map(|((words, _), t)| {
                let node = words.as_widget_mut().layout(t, renderer, &layout::Limits::new(Size::ZERO, Size::INFINITE));
                let s = node.size();
                let w = (s.width + 2.0 * SEGMENT_PAD).ceil();
                spans.push((x, w));
                let placed = node.move_to(Point::new(x + ((w - s.width) / 2.0).round(), WELL_IN + ((WELL - 2.0 * WELL_IN - s.height) / 2.0).round()));
                x += w;
                placed
            })
            .collect();
        tree.state.downcast_mut::<Slots>().spans = spans;
        layout::Node::with_children(limits.resolve(Length::Shrink, Length::Shrink, Size::new(x + WELL_IN, WELL)), nodes)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer, _clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _viewport: &Rectangle) {
        let s = tree.state.downcast_mut::<Slots>();
        s.now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let at = cursor.position_in(layout.bounds()).and_then(|p| item_at(&s.spans, p.x));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if at.is_some_and(|i| self.items[i].1.is_some()) => {
                s.pressed = at;
                shell.capture_event();
            }
            // The release is left to others (a taken one starves the widgets after).
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.pressed.is_some() => {
                if at == s.pressed
                    && let Some(on) = at.and_then(|i| self.items[i].1.clone())
                {
                    shell.publish(on);
                }
                s.pressed = None;
            }
            _ => {}
        }
        let now = s.now;
        match (self.pick.and_then(|i| s.spans.get(i).copied()), &mut s.slip) {
            (Some((x, w)), Some((start, width))) => {
                start.go(x, now);
                width.go(w, now);
                if start.moving(now) || width.moving(now) {
                    shell.request_redraw();
                }
            }
            (Some((x, w)), slip) => *slip = Some((Tween::new(x, motion::SPATIAL_FAST), Tween::new(w, motion::SPATIAL_FAST))),
            (None, slip) => *slip = None,
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<Slots>();
        let (b, c) = (layout.bounds(), &self.colours);
        renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(WELL_CORNER), ..Default::default() }, c.grey(apple::FILL_TERTIARY));
        for (j, &(x, _)) in s.spans.iter().enumerate().skip(1) {
            if !line_shows(j, self.pick) {
                continue;
            }
            let line = Rectangle::new(Point::new(b.x + x, b.y + SEPARATOR_TOP), Size::new(1.0, SEPARATOR));
            renderer.fill_quad(renderer::Quad { bounds: line, ..Default::default() }, c.grey(apple::FILL_QUATERNARY));
        }
        // The slip where it has slid to; before its first update, at the pick.
        let slip = match (&s.slip, self.pick.and_then(|i| s.spans.get(i))) {
            (Some((start, width)), _) => Some((start.value(s.now), width.value(s.now))),
            (None, Some(&span)) => Some(span),
            (None, None) => None,
        };
        if let Some((x, w)) = slip {
            let slip = Rectangle::new(Point::new(b.x + x, b.y + WELL_IN), Size::new(w, WELL - 2.0 * WELL_IN));
            crate::switch::lifted(renderer, slip, SLIP_CORNER, c.surface_bright, 1.0);
        }
        for (((words, _), t), l) in self.items.iter().zip(&tree.children).zip(layout.children()) {
            words.as_widget().draw(t, renderer, theme, style, l, cursor, viewport);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<Slots>();
        let live = cursor.position_in(layout.bounds()).and_then(|p| item_at(&s.spans, p.x)).is_some_and(|i| self.items[i].1.is_some());
        if live { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

/// A round `secondary_container` track `THICK` tall round what it holds, 4 in at its
/// ends: a search box where a bar would sit (the music box's web search, Files' address
/// box), till the search step.
pub fn track<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, c: &Colours) -> container::Container<'a, Message> {
    let face = c.secondary_container;
    container(inside).padding([0.0, SPACE_50]).height(THICK).align_y(Alignment::Center).style(move |_| container::Style { background: Some(face.into()), border: border::rounded(CORNER_FULL), ..Default::default() })
}

/// A bare picture centred in a `SLOT` square, no face (the music box's speaker); not a
/// bar button.
pub fn icon<'a, Message: 'a>(picture: image::Handle) -> Element<'a, Message> {
    container(image(picture).width(ICON as f32).height(ICON as f32)).center(SLOT).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_are_round_and_the_meeting_corners_inner() {
        assert_eq!(corners(0, 1, true, INNER), [CORNER_FULL; 4]);
        // Across: left end, middle, right end.
        assert_eq!(corners(0, 3, true, INNER), [CORNER_FULL, INNER, INNER, CORNER_FULL]);
        assert_eq!(corners(1, 3, true, INNER), [INNER; 4]);
        assert_eq!(corners(2, 3, true, INNER_HELD), [INNER_HELD, CORNER_FULL, CORNER_FULL, INNER_HELD]);
        // Down: top end, bottom end.
        assert_eq!(corners(0, 2, false, INNER), [CORNER_FULL, CORNER_FULL, INNER, INNER]);
        assert_eq!(corners(1, 2, false, INNER), [INNER, INNER, CORNER_FULL, CORNER_FULL]);
    }

    #[test]
    fn a_segment_is_found_by_its_span_and_the_lines_beside_the_pick_hide() {
        let spans = [(1.0, 50.0), (51.0, 80.0), (131.0, 40.0)];
        assert_eq!([0.5, 1.0, 50.9, 51.0, 170.9, 171.0].map(|x| item_at(&spans, x)), [None, Some(0), Some(0), Some(1), Some(2), None]);
        // Lines sit before items 1 and 2.
        assert_eq!([1, 2].map(|j| line_shows(j, None)), [true, true]);
        assert_eq!([1, 2].map(|j| line_shows(j, Some(0))), [false, true]);
        assert_eq!([1, 2].map(|j| line_shows(j, Some(1))), [false, false]);
        assert_eq!([1, 2].map(|j| line_shows(j, Some(2))), [true, false]);
    }

    #[test]
    fn a_grid_rounds_only_its_four_outer_corners() {
        const F: f32 = CORNER_FULL;
        // Ten in rows of three: 0 top left, 2 top right, 9 alone on the last row.
        assert_eq!(grid_corners(0, 10, 3, INNER), [F, INNER, INNER, INNER]);
        assert_eq!(grid_corners(2, 10, 3, INNER), [INNER, F, INNER, INNER]);
        assert_eq!(grid_corners(4, 10, 3, INNER), [INNER; 4]);
        assert_eq!(grid_corners(8, 10, 3, INNER), [INNER; 4]);
        assert_eq!(grid_corners(9, 10, 3, INNER), [INNER, INNER, F, F]);
        // One row: its ends.
        assert_eq!(grid_corners(0, 2, 3, INNER), [F, INNER, INNER, F]);
        assert_eq!(grid_corners(1, 2, 3, INNER), [INNER, F, F, INNER]);
        assert_eq!(grid_corners(0, 1, 3, INNER), [F; 4]);
    }
}
