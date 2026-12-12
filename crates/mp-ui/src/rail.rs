//! `item`: Apple's side list row (the Apple Sheet's `Lists/Sidebar List/Item with Icon`,
//! Apple Look step 3, his picks 2026-12-09): `ITEM` tall, a `BOX` for the picture `LEAD` in
//! from its start (`PATCH_OUT` further in since step 17: macOS 27's patch reaches past the
//! row's content), `GAP` on to its name in Apple's Body, an end piece (a tab's speaker)
//! `END` from its end; rows `APART` (Search's, his pick 2026-12-09: touching, the pointer's
//! patch met the pick's). The pick on a quiet grey `patch` (Apple's Fills
//! Primary; his pick over an accent pill), at once, as a Mac does, no slide; the pointer's
//! a fainter one (Fills Tertiary). The browser's tabs and Settings' pages (Apple Look step
//! 4, where Settings' Material rows, `row`, went: it was their last user).
//!
//! `beside`: a window of a side list and its page as Search lays one out (his pick
//! 2026-12-09, every app with a side list): the rows `SIDE_PAD` from the window's edge and
//! as far from the page, the page `CARD_GAP` from the window's other edges.

use iced::widget::{Row, Text, container, space, text};
use iced::{Alignment, Color, Element, Length, Padding, Pixels};

use crate::colours::{Colours, apple as apple_grey};
use crate::paint::mix;
use crate::press::{self, Look, Press};
use crate::style::{HOVER, apple};

/// Apple's side row's height (the macOS 27 kit's Sidebars `Item`, Size=Medium: 32, Apple Look
/// step 15; macOS 15's 28 before).
pub const ITEM: f32 = 32.0;
/// Between two rows (Search's `SideBar.gap`, `Side.swift`): a list's `spacing`, a drag
/// list's too, and above a list's last "New" row.
pub const APART: f32 = 2.0;
/// The side column's own room each side of its rows (Search's `.padding(.horizontal, 10)`
/// on the column): the rows this far from the window's edge and from the page.
pub const SIDE_PAD: f32 = 10.0;
/// The page card from the window's other edges (Search's `Metrics.cardGap`).
pub const CARD_GAP: f32 = 8.0;
/// The picture's box (the kit's `_Leading` Size=Medium symbol, 24 wide), in from the row's
/// start (6, Search's).
pub const BOX: f32 = 24.0;
const LEAD: f32 = 6.0;
/// The pick's patch past the row's content each side (macOS 27's `_Selection`, 4 past its
/// `Item`, Apple Look step 17): the patch stays where Search's sat, `SIDE_PAD` from the
/// window's edge, and the content moves this far in.
pub const PATCH_OUT: f32 = 4.0;
/// The box's end to the name (the `_Leading` row's gap, 4).
pub const GAP: f32 = 4.0;
/// The end piece's end to the patch's: the kit's `Item` holds its `Detail` 2 in from its end,
/// the patch 4 past that (macOS 15's `Number` badge 5 before).
const END: f32 = 2.0 + PATCH_OUT;
/// The drawn picture: the symbol's own box is 15 tall (`Symbols/Active` `Tint`; Search's
/// tab mark is 15 too).
pub const PICTURE: u32 = 15;
/// The patch's corners (the kit's `Selection`, 8; the toolbar's buttons and the menus'
/// pointer bar borrow it).
pub const CORNER: f32 = 8.0;
/// Apple's greys are the text colour at a set strength over the ground (the sheet's Fills
/// and Text): the pick's patch Fills Primary, the pointer's Fills Tertiary, faint words
/// Text Tertiary.
// Read from `colours::apple`, their one home (was restated here till 2026-12-09).
const PICKED: f32 = apple_grey::FILL_PRIMARY;
const POINTED: f32 = apple_grey::FILL_TERTIARY;
const FAINT: f32 = apple_grey::TERTIARY_LABEL;

/// The pick's patch, solid on the `surface` frame the side lists lie on (a lifted row's
/// card too).
pub fn patch(c: &Colours) -> Color {
    mix(c.surface, c.on_surface, PICKED)
}

/// Faint words and pictures (a "New tab" row).
pub fn faint(c: &Colours) -> Color {
    c.on_surface.scale_alpha(FAINT)
}

/// A quiet face: `face` at rest, the pointer's patch over it (the press button paints its
/// hover as its words' colour at `style::HOVER`, so the colour is scaled to land on
/// Apple's strength), corners `corner`. The browser's pinned squares too.
pub fn look(face: Color, corner: f32, c: &Colours) -> Look {
    Look { face, words: c.on_surface.scale_alpha(POINTED / HOVER), rest: [corner; 4], held: None }
}

/// A side row's name in Apple's Body, in `ink`, on one line (cut at the row's end).
pub fn label<'a>(words: impl text::IntoFragment<'a>, ink: Color) -> Text<'a> {
    text(words).size(apple::BODY.size).line_height(Pixels(apple::BODY.line)).font(apple::BODY.font()).color(ink).wrapping(text::Wrapping::None)
}

/// The section title's height (the kit's `Section Header`, Size=Medium: 22, its words 14 on
/// top and 8 under; macOS 15's 32 before).
const TITLE: f32 = 22.0;

/// The section title's grey (`title`'s words; a menu's group names too, `drop::header`):
/// Apple's secondary label (macOS 15's layer at 74.9% over it before).
pub fn title_ink(c: &Colours) -> Color {
    c.secondary_label()
}

/// Apple's section title over a group of side rows (`Lists/Sidebar List/Section Title`,
/// Apple Look step 5, his pick 2026-12-09: Finder's "Favorites"; macOS 27's at step 15):
/// `apple::SECTION_HEADER` in the secondary grey, its start in line with the rows' pictures (20 in = a
/// row's 10 + `PATCH_OUT` + `LEAD`).
pub fn title<'a, M: 'a>(words: impl text::IntoFragment<'a>, c: &Colours) -> Element<'a, M> {
    let role = apple::SECTION_HEADER;
    let words = text(words).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(title_ink(c)).wrapping(text::Wrapping::None);
    container(words).padding(Padding { left: PATCH_OUT + LEAD, ..Padding::ZERO }).height(TITLE).into()
}

/// Apple's side row: `picture` in its box, then `name`, then `end` (a tab's speaker) at the
/// row's end; `lit` the pick, on the patch; `on` its press.
pub fn item<'a, M: 'a>(picture: impl Into<Element<'a, M>>, name: impl Into<Element<'a, M>>, end: Option<Element<'a, M>>, lit: bool, on: Option<M>, c: &Colours) -> Press<'a, M> {
    let mut inside = iced::widget::row![container(picture).center(BOX), space().width(GAP), container(name).width(Length::Fill).clip(true)].align_y(Alignment::Center).height(ITEM);
    if let Some(end) = end {
        inside = inside.push(container(end).center_y(ITEM));
    }
    let face = if lit { patch(c) } else { Color::TRANSPARENT };
    press::button(inside, look(face, CORNER, c), on).padding(Padding { left: PATCH_OUT + LEAD, right: END, ..Padding::ZERO })
}

/// A level's step in (`Item with Icon/Default/Level 0` / `1` / `2`: content 10 / 18 / 26 in).
pub const LEVEL: f32 = 8.0;
/// A tree row's arrow box: the kit's `Chevron` box, 13 wide.
const ARROW: f32 = 13.0;
/// The arrow's drawing: Boxicons' chevron at 16 is 7.6 long, about the ink of Apple's 9
/// Bold chevron (its 8 x 11 text box); a few dots of its blank fall outside the box.
const ARROW_PICTURE: u32 = 16;

/// Apple's side row in a tree (Notes' pages, Apple Look step 6, his picks 2026-12-09):
/// `item`, `level` deep, `LEVEL` further in a level; a folder's `arrow` (shut or open) in
/// Text Tertiary as its end piece (his ask 2026-12-09: a level-0 picture as far in as in
/// every other side list, so the arrow left the row's start, where the kit has it); the
/// patch the whole row's width.
#[allow(clippy::too_many_arguments)]
pub fn branch<'a, M: 'a>(level: usize, arrow: Option<&crate::icon::Pair>, picture: impl Into<Element<'a, M>>, name: impl Into<Element<'a, M>>, lit: bool, on: Option<M>, c: &Colours) -> Press<'a, M> {
    // Drawn at its own size, cut to its box.
    let end = arrow.map(|pair| iced::widget::image(pair.tinted(ARROW_PICTURE, faint(c))).width(ARROW).height(ITEM).content_fit(iced::ContentFit::None).into());
    item(picture, name, end, lit, on, c).padding(Padding { left: PATCH_OUT + LEAD + LEVEL * level as f32, right: END, ..Padding::ZERO })
}

/// A side list's window as Search lays it out: `side` (as wide as its rows) `SIDE_PAD` from
/// the window's edge, then `edge` (a `seam::Seam`'s, `SIDE_PAD` wide) or as much room, then
/// `page`, `CARD_GAP` from the window's top, end and foot. The rows end as far from the page
/// as they start from the window's edge (his ask 2026-12-09: they weren't even).
pub fn beside<'a, M: 'a>(side: impl Into<Element<'a, M>>, edge: Option<Element<'a, M>>, page: impl Into<Element<'a, M>>) -> Row<'a, M> {
    Row::new().push(container(side).padding(Padding { left: SIDE_PAD, ..Padding::ZERO })).push(edge.unwrap_or_else(|| space().width(SIDE_PAD).into())).push(page).padding(Padding {
        top: CARD_GAP,
        right: CARD_GAP,
        bottom: CARD_GAP,
        left: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_patch_reaches_past_the_rows_content_as_macos_27s() {
        // The kit's `Item` content starts 4 inside its `_Selection` patch; ours then keeps
        // Search's 6 to the picture's box. The patch itself stays `SIDE_PAD` from the edge.
        assert_eq!(PATCH_OUT, 4.0);
        assert_eq!(SIDE_PAD + PATCH_OUT + LEAD, 20.0, "the picture's box from the window's edge");
        assert_eq!(END, 6.0, "the end piece's end from the patch's");
    }
}
