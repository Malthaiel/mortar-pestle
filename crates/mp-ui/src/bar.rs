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
//!
//! ```ignore
//! Bar::new(vec![bar::picture(&back, Some(Message::Back)), bar::words("Undo", None)], None, &colours).across()
//! ```

use iced::widget::text::Text;
use iced::widget::{column, row};
use iced::widget::{container, image, text};
use iced::{Alignment, Color, Element, Length, Padding, Pixels, border};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion;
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
}

impl<'a, Message: Clone + 'a> Bar<'a, Message> {
    /// `pick`: the button in `primary` (none: no pick).
    pub fn new(items: Vec<Item<'a, Message>>, pick: Option<usize>, c: &Colours) -> Self {
        Self { items, pick, colours: *c, across: false, before: 0, grid: None, tall: THICK, face: None }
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
        let across = b.across;
        let buttons = b.faces(false);
        if across { row(buttons).spacing(SPACE_25).into() } else { column(buttons).spacing(SPACE_25).into() }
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
