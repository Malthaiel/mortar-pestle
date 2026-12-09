//! `item`: Apple's side list row (the Apple Sheet's `Lists/Sidebar List/Item with Icon`,
//! Apple Look step 3, his picks 2026-12-09): `ITEM` tall, a `BOX` for the picture `LEAD` in
//! from its start, `GAP` on to its name in Apple's Body, an end piece (a tab's speaker)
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

/// Apple's side row's height (`Item with Icon/Default/Level 0`: 28; the Finder sheet's rows
/// 28 apart, so touching).
pub const ITEM: f32 = 28.0;
/// Between two rows (Search's `SideBar.gap`, `Side.swift`): a list's `spacing`, a drag
/// list's too, and above a list's last "New" row.
pub const APART: f32 = 2.0;
/// The side column's own room each side of its rows (Search's `.padding(.horizontal, 10)`
/// on the column): the rows this far from the window's edge and from the page.
pub const SIDE_PAD: f32 = 10.0;
/// The page card from the window's other edges (Search's `Metrics.cardGap`).
pub const CARD_GAP: f32 = 8.0;
/// The picture's box (the row's `Symbol`, 20 x 20), in from the row's start (6).
pub const BOX: f32 = 20.0;
const LEAD: f32 = 6.0;
/// The box's end (26) to the name (31).
pub const GAP: f32 = 5.0;
/// The end piece's box (the `Number` badge, 18) to the row's end (77 + 18 of 100).
const END: f32 = 5.0;
/// The drawn picture: the symbol's own box is 15 tall (`Symbols/Active` `Tint`; Search's
/// tab mark is 15 too).
pub const PICTURE: u32 = 15;
/// The patch's corners (`Platters/Selected + Unfocused`).
pub const CORNER: f32 = 5.0;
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

/// The section title's height and its words' top (`Section Title`: 32 tall, the words 13 down).
const TITLE: f32 = 32.0;
const TITLE_TOP: f32 = 13.0;
/// The title layer's own opacity over Apple's secondary words (the kit's 74.9%).
const TITLE_OPACITY: f32 = 0.749;

/// The section title's grey (`title`'s words; a menu's group names too, `drop::header`).
pub fn title_ink(c: &Colours) -> Color {
    c.secondary_label().scale_alpha(TITLE_OPACITY)
}

/// Apple's section title over a group of side rows (`Lists/Sidebar List/Section Title`,
/// Apple Look step 5, his pick 2026-12-09: Finder's "Favorites"): Subheadline Emphasized
/// in the secondary grey, its start in line with the rows' pictures (16 in = a row's 10 +
/// `LEAD`).
pub fn title<'a, M: 'a>(words: impl text::IntoFragment<'a>, c: &Colours) -> Element<'a, M> {
    let role = apple::SUBHEADLINE_EMPHASIZED;
    let words = text(words).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(title_ink(c)).wrapping(text::Wrapping::None);
    container(words).padding(Padding { top: TITLE_TOP, left: LEAD, ..Padding::ZERO }).height(TITLE).into()
}

/// Apple's side row: `picture` in its box, then `name`, then `end` (a tab's speaker) at the
/// row's end; `lit` the pick, on the patch; `on` its press.
pub fn item<'a, M: 'a>(picture: impl Into<Element<'a, M>>, name: impl Into<Element<'a, M>>, end: Option<Element<'a, M>>, lit: bool, on: Option<M>, c: &Colours) -> Press<'a, M> {
    let mut inside = iced::widget::row![container(picture).center(BOX), space().width(GAP), container(name).width(Length::Fill).clip(true)].align_y(Alignment::Center).height(ITEM);
    if let Some(end) = end {
        inside = inside.push(container(end).center_y(ITEM));
    }
    let face = if lit { patch(c) } else { Color::TRANSPARENT };
    press::button(inside, look(face, CORNER, c), on).padding(Padding { left: LEAD, right: END, ..Padding::ZERO })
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
    item(picture, name, end, lit, on, c).padding(Padding { left: LEAD + LEVEL * level as f32, right: END, ..Padding::ZERO })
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
