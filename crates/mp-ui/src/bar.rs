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
//! pick); a word button label large, 16 each side (`ButtonSmallTokens`). Across a row or
//! down a column (the music box's; Material's groups lie across only). Picks and actions
//! alike (his pick 2026-12-01). Since step 9 the shape morphs on fast-spatial
//! (`press::Press::morph`) and the colour changes at once, as Compose's toggle buttons.
//!
//! ```ignore
//! Bar::new(vec![bar::picture(&back, Some(Message::Back)), bar::words("Undo", None)], None, &colours).across()
//! ```

use iced::widget::{column, row};
use iced::widget::{container, image, text};
use iced::{Alignment, Element, Pixels, border};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion;
use crate::press::{self, Look, Width};
use crate::style::{CORNER_EXTRA_SMALL, CORNER_FULL, CORNER_SMALL, DISABLED, DISABLED_FACE, ICON, LABEL_LARGE, SPACE_25, SPACE_50, SPACE_200, STRIP_PILL};

/// A bar's thickness, every button's: `ContainerHeight`.
pub const THICK: f32 = STRIP_PILL;
/// A search box's height inside a bar's thickness (`search::field`, `track`), 4 in.
pub const SLOT: f32 = THICK - 2.0 * SPACE_50;
/// A picture button's picture: `IconButtonSmallTokens.IconSize`.
pub const PICTURE: u32 = 24;
/// Where two buttons meet: `InnerCornerCornerSize`.
pub const INNER: f32 = CORNER_SMALL;
/// The same while held: `PressedInnerCornerCornerSize`.
pub const INNER_HELD: f32 = CORNER_EXTRA_SMALL;

enum Face {
    Picture(Pair),
    Words(String),
}

/// One button: what it shows, its message (none: greyed out) and what wraps it.
pub struct Item<'a, Message> {
    face: Face,
    on: Option<Message>,
    wrap: Option<Box<dyn FnOnce(Element<'a, Message>) -> Element<'a, Message> + 'a>>,
}

/// A picture button, its picture drawn in the face's ink.
pub fn picture<'a, Message>(pair: &Pair, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Picture(pair.clone()), on, wrap: None }
}

/// A word button (Settings' choices, Files' path pieces and Undo).
pub fn words<'a, Message>(words: impl Into<String>, on: Option<Message>) -> Item<'a, Message> {
    Item { face: Face::Words(words.into()), on, wrap: None }
}

impl<'a, Message> Item<'a, Message> {
    /// Round the whole face (`THICK` tall, its own width): `measured` for a menu opened
    /// under it, a `mouse_area` for the pointer coming and going.
    pub fn wrap(mut self, wrap: impl FnOnce(Element<'a, Message>) -> Element<'a, Message> + 'a) -> Self {
        self.wrap = Some(Box::new(wrap));
        self
    }
}

pub struct Bar<'a, Message> {
    items: Vec<Item<'a, Message>>,
    pick: Option<usize>,
    colours: Colours,
    across: bool,
}

impl<'a, Message: Clone + 'a> Bar<'a, Message> {
    /// `pick`: the button in `primary` (none: no pick).
    pub fn new(items: Vec<Item<'a, Message>>, pick: Option<usize>, c: &Colours) -> Self {
        Self { items, pick, colours: *c, across: false }
    }

    pub fn across(mut self) -> Self {
        self.across = true;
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

impl<'a, Message: Clone + 'a> From<Bar<'a, Message>> for Element<'a, Message> {
    fn from(b: Bar<'a, Message>) -> Self {
        let (c, n, across) = (b.colours, b.items.len(), b.across);
        let buttons = b.items.into_iter().enumerate().map(|(i, item)| {
            let picked = b.pick == Some(i);
            let (face, ink) = match (item.on.is_some(), picked) {
                (false, _) => (c.on_surface.scale_alpha(DISABLED_FACE), c.on_surface.scale_alpha(DISABLED)),
                (true, true) => (c.primary, c.on_primary),
                (true, false) => (c.secondary_container, c.on_secondary_container),
            };
            let inside: Element<'a, Message> = match item.face {
                Face::Picture(pair) => container(image(pair.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32)).center(THICK).into(),
                Face::Words(words) => container(text(words).size(LABEL_LARGE.size).font(LABEL_LARGE.font()).line_height(Pixels(LABEL_LARGE.line)).color(ink).wrapping(text::Wrapping::None))
                    .padding([0.0, SPACE_200])
                    .height(THICK)
                    .align_y(Alignment::Center)
                    .into(),
            };
            let inside = match item.wrap {
                Some(wrap) => wrap(inside),
                None => inside,
            };
            let rest = if picked { [CORNER_FULL; 4] } else { corners(i, n, across, INNER) };
            // Held, the press shape wins over the pick's (Compose's `shapeByInteraction`); one
            // alone takes a lone button's (`ButtonSmallTokens.PressedContainerShape`).
            let held = if n == 1 { [CORNER_SMALL; 4] } else { corners(i, n, across, INNER_HELD) };
            // A toggle button: its shape morphs on fast-spatial (`ToggleButton.kt`).
            press::button(inside, Look { face, words: ink, rest, held: Some(held) }, item.on).width(Width::Shrink).height(THICK).morph(motion::SPATIAL_FAST).into()
        });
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
}
