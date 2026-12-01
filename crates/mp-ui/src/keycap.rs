//! Key boxes (Keybinds plan, his pick "key boxes", a new part approved 2026-11-19): a
//! shortcut drawn as one small box a key, `Super` `Shift` `T`. Each box a button's face
//! (`wash`) with the key's name in `SMALL`, as tall as the top bar's boxes, the count
//! badge's corner; a gap 4 between them. The numbers are tuned on his look.

use iced::widget::{Row, container, text};
use iced::{Alignment, Color, Element, border};

use crate::MEDIUM;
use crate::colours::Colours;
use crate::style::{BAR_BOX, SPACE_50, SPACE_100, LINE_TIGHT, CORNER_MEDIUM, SMALL};

/// One box a word (`keys::Combo::caps`).
pub fn caps<'a, Message: 'a>(caps: &[String], c: &Colours) -> Element<'a, Message> {
    let c = *c;
    Row::with_children(caps.iter().map(|cap| {
        container(text(cap.clone()).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(c.on_surface))
            .padding([0.0, SPACE_100])
            .height(BAR_BOX)
            .align_y(Alignment::Center)
            .style(move |_| container::Style { background: Some(c.secondary_container.into()), border: border::rounded(CORNER_MEDIUM), ..Default::default() })
            .into()
    }))
    .spacing(SPACE_50)
    .align_y(Alignment::Center)
    .into()
}

/// Words where the boxes go (`No key`, `Press the new keys`), as tall as a box.
pub fn words<'a, Message: 'a>(words: &'a str, colour: Color) -> Element<'a, Message> {
    container(text(words).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(colour)).height(BAR_BOX).align_y(Alignment::Center).into()
}
