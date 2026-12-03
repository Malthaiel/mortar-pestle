//! A face with its name under it, the whole tile pressable: Settings' wallpapers and the
//! share card's programs and screens (Screen Sharing plan, his pick 2026-11-22 "one
//! shared part"; the two were hand-made apart till then). The caller makes the face (a
//! picture, a button face); the name is one line, `on_surface_variant`: centred when it
//! fits, else from its start and cut at the tile's edge (his pick "One line, cut at the
//! edge"), so every tile in a row is as tall as `height` says. Material has no twin: it is
//! ours, dressed (Material Look step 16, 2026-12-03): the name in label medium, the
//! type role of Material's navigation bar item, the nearest part (a face with its name
//! under it, pressed whole).

use iced::widget::{column, container, mouse_area, text};
use iced::{Alignment, Element, mouse};

use crate::colours::Colours;
use crate::style::{LABEL_MEDIUM, Role, SPACE_100};

/// The name's type role.
const NAME: Role = LABEL_MEDIUM;

/// `face`, `width` wide, with `name` under it; a press anywhere on the tile sends `on`.
pub fn named<'a, M: Clone + 'a>(face: impl Into<Element<'a, M>>, name: &'a str, width: f32, on: M, c: &Colours) -> Element<'a, M> {
    let fits = crate::words::shaped_in(name, NAME.size, NAME.font(), text::Shaping::Auto) <= width;
    let name = text(name).size(NAME.size).font(NAME.font()).line_height(text::LineHeight::Absolute(NAME.line.into())).color(c.on_surface_variant).wrapping(text::Wrapping::None);
    let name = container(name).width(width).align_x(if fits { Alignment::Center } else { Alignment::Start }).clip(true);
    mouse_area(column![face.into(), name].spacing(SPACE_100)).on_press(on).interaction(mouse::Interaction::Pointer).into()
}

/// A tile's height for a face `face` tall: the face, the gap, the name's one line.
pub fn height(face: f32) -> f32 {
    face + SPACE_100 + NAME.line
}
