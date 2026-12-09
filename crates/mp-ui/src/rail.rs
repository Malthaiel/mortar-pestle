//! Settings' side list rows (Caelestia's `modules/nexus/navpane/NavLocations.qml` @0e6da61,
//! his ask 2026-11-22; the Material Sheet's navigation rail row), shared since the browser's
//! tab card took them (his ask 2026-12-08): a row each, `BETWEEN` apart,
//! `surface_container_high`, joined (one group: the ends `CORNER_EXTRA_LARGE`,
//! `CORNER_EXTRA_SMALL` between), the picked one `primary` and round all over (32; his ask
//! 2026-12-08, it was `secondary_container`); held, each eases to 12. In a row, 16 in: a
//! circle as tall as two lines of words and 1 over each end, `secondary_container` on every
//! row, the pick's too (his pick: a site's logo keeps a calm ground), holding the picture;
//! then 12 on, the name over a second line (Settings: the page's note; the browser's tabs had
//! their numbers there till Apple Look step 3). A row with no second line (his ask: the
//! browser's asleep tabs) has 8 over and under instead of 16 and the same circle, so the
//! pictures line up down a list of both.
//!
//! `item`: Apple's side list row (the Apple Sheet's `Lists/Sidebar List/Item with Icon`,
//! Apple Look step 3, his picks 2026-12-09): `ITEM` tall, a `BOX` for the picture `LEAD` in
//! from its start, `GAP` on to its name in Apple's Body, an end piece (a tab's speaker)
//! `END` from its end; rows touching. The pick on a quiet grey `patch` (Apple's Fills
//! Primary; his pick over an accent pill), at once, as a Mac does, no slide; the pointer's
//! a fainter one (Fills Tertiary). The browser's tabs first; Settings' side list next.

use iced::widget::{Column, Text, column, container, space, text};
use iced::{Alignment, Color, Element, Length, Padding, Pixels, border};

use crate::colours::Colours;
use crate::paint::mix;
use crate::press::{self, Look, Press};
use crate::style::{BODY, CORNER_EXTRA_LARGE_INCREASED, CORNER_EXTRA_SMALL, CORNER_FULL, CORNER_MEDIUM, HOVER, LINE_TIGHT, SMALL, SPACE_50, SPACE_100, SPACE_150, SPACE_200, apple};

/// Between two rows.
pub const BETWEEN: f32 = SPACE_50;

/// The picture's circle: two lines of words and 1 over each end.
pub fn circle() -> f32 {
    (BODY * LINE_TIGHT + SMALL * LINE_TIGHT).ceil() + 2.0
}

/// The words' colours, the name's then the second line's: on the pick both `on_primary`
/// (Material has one ink on `primary`; the grey one is unreadable there).
pub fn ink(lit: bool, c: &Colours) -> (Color, Color) {
    if lit { (c.on_primary, c.on_primary) } else { (c.on_surface, c.on_surface_variant) }
}

/// The picture's ink on its circle.
pub fn picture_ink(lit: bool, c: &Colours) -> Color {
    if lit { c.on_primary } else { c.on_surface }
}

/// A row's name, on one line (cut at the row's end).
pub fn name<'a>(words: impl text::IntoFragment<'a>, lit: bool, c: &Colours) -> Text<'a> {
    text(words).size(BODY).line_height(LINE_TIGHT).color(ink(lit, c).0).wrapping(text::Wrapping::None)
}

/// A row's second line's words.
pub fn note<'a>(words: impl text::IntoFragment<'a>, lit: bool, c: &Colours) -> Text<'a> {
    text(words).size(SMALL).line_height(LINE_TIGHT).color(ink(lit, c).1)
}

/// Row `i` of `n`: `picture` in the circle, `top` over `second` (none: the one-line row),
/// `lit` the pick, `on` its press.
#[allow(clippy::too_many_arguments)]
pub fn row<'a, M: 'a>(picture: impl Into<Element<'a, M>>, top: impl Into<Element<'a, M>>, second: Option<Element<'a, M>>, i: usize, n: usize, lit: bool, on: Option<M>, c: &Colours) -> Press<'a, M> {
    let ground = c.secondary_container;
    let dot = container(picture).center(circle()).style(move |_| container::Style { background: Some(ground.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
    let one = second.is_none();
    let words: Column<'a, M> = match second {
        Some(s) => column![top.into(), s],
        None => column![top.into()],
    };
    let inside = iced::widget::row![dot, container(words).width(Length::Fill).clip(true)].spacing(SPACE_150).align_y(Alignment::Center).width(Length::Fill);
    let rest = if lit { [CORNER_EXTRA_LARGE_INCREASED; 4] } else { press::joined(i, n, CORNER_EXTRA_SMALL) };
    let face = if lit { c.primary } else { c.surface_container_high };
    let look = Look { face, words: ink(lit, c).0, rest, held: Some([CORNER_MEDIUM; 4]) };
    let tall = if one { SPACE_100 } else { SPACE_200 };
    press::button(inside, look, on).padding(Padding { top: tall, bottom: tall, left: SPACE_200, right: SPACE_200 })
}

/// Apple's side row's height (`Item with Icon/Default/Level 0`: 28; the Finder sheet's rows
/// 28 apart, so touching).
pub const ITEM: f32 = 28.0;
/// The picture's box (the row's `Symbol`, 20 x 20), in from the row's start (6).
pub const BOX: f32 = 20.0;
const LEAD: f32 = 6.0;
/// The box's end (26) to the name (31).
const GAP: f32 = 5.0;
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
const PICKED: f32 = 0.10;
const POINTED: f32 = 0.05;
const FAINT: f32 = 0.25;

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
