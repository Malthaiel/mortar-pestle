//! `item`: Apple's side list row (the Apple Sheet's `Lists/Sidebar List/Item with Icon`,
//! Apple Look step 3, his picks 2026-12-09): `ITEM` tall, a `BOX` for the picture `LEAD` in
//! from its start, `GAP` on to its name in Apple's Body, an end piece (a tab's speaker)
//! `END` from its end; rows touching. The pick on a quiet grey `patch` (Apple's Fills
//! Primary; his pick over an accent pill), at once, as a Mac does, no slide; the pointer's
//! a fainter one (Fills Tertiary). The browser's tabs and Settings' pages (Apple Look step
//! 4, where Settings' Material rows, `row`, went: it was their last user).

use iced::widget::{Text, container, space, text};
use iced::{Alignment, Color, Element, Length, Padding, Pixels};

use crate::colours::Colours;
use crate::paint::mix;
use crate::press::{self, Look, Press};
use crate::style::{HOVER, apple};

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
