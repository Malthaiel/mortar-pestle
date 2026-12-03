//! Key boxes (Keybinds plan, his pick "key boxes", a new part approved 2026-11-19): a
//! shortcut drawn as one small box a key, `Super` `Shift` `T`. Each box a button's face
//! (`secondary_container`) with the key's name, as tall as the top bar's boxes, the count
//! badge's corner; a gap 4 between them. The numbers are tuned on his look. Material has
//! no twin: it is ours, dressed (Material Look step 16, 2026-12-03): the names in label
//! medium, in `on_secondary_container` (Material's words on that face).

use iced::widget::{Row, container, text};
use iced::{Alignment, Color, Element, border};

use crate::colours::Colours;
use crate::style::{BAR_BOX, CORNER_MEDIUM, LABEL_MEDIUM, Role, SPACE_50, SPACE_100};

/// The words' type role.
const NAME: Role = LABEL_MEDIUM;

/// `words` in `NAME`.
fn name<'a>(words: impl text::IntoFragment<'a>, colour: Color) -> text::Text<'a> {
    text(words).size(NAME.size).font(NAME.font()).line_height(text::LineHeight::Absolute(NAME.line.into())).color(colour)
}

/// One box a word (`keys::Combo::caps`).
pub fn caps<'a, Message: 'a>(caps: &[String], c: &Colours) -> Element<'a, Message> {
    let c = *c;
    Row::with_children(caps.iter().map(|cap| {
        container(name(cap.clone(), c.on_secondary_container))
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
    container(name(words, colour)).height(BAR_BOX).align_y(Alignment::Center).into()
}
