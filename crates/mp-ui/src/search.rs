//! The search field (Keybinds plan step 2: the music box's, moved here as Settings
//! became its second user). Windows' `.icon-bar-field`: the glass, gap 8, the words,
//! as tall as a bar's items (`bar::SLOT`), fully round; `wash`, the whole of it
//! `pin_live` while typing. Its words are the shared typing line (`field::bare`).

use iced::widget::{Id, container, image, row};
use iced::{Alignment, Element, Length, border};

use crate::bar::SLOT;
use crate::colours::Colours;
use crate::field;
use crate::icon::Pair;
use crate::pic;
use crate::paint::mix;
use crate::style::{FOCUS, SPACE_100, ICON};

/// The glass, plain and lit (`ink` both, as the music box's): made once per colour change.
pub fn glass(c: &Colours) -> Pair {
    Pair::new(pic!("bx-search"), ICON, c.on_surface, c.on_surface)
}

/// The field: `placeholder` while empty, `typing` lighting it, `width` its words' room,
/// `on_submit` sent on Enter (the calendar's "Add a task").
#[allow(clippy::too_many_arguments)]
pub fn field<'a, Message: Clone + 'a>(id: Id, placeholder: &'a str, value: &'a str, on_input: impl Fn(String) -> Message + 'a, on_submit: Option<Message>, typing: bool, width: Length, glass: &Pair, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    let input = field::bare(placeholder, value, &c).id(id).on_input(on_input).on_submit_maybe(on_submit).width(width);
    let edge = (SLOT - ICON as f32) / 2.0;
    container(row![image(glass.get(typing)).width(ICON as f32).height(ICON as f32), input].spacing(SPACE_100).align_y(Alignment::Center))
        .padding([0.0, edge])
        .height(SLOT)
        .align_y(Alignment::Center)
        .style(move |_| container::Style { background: Some(if typing { mix(c.secondary_container, c.on_secondary_container, FOCUS) } else { c.secondary_container }.into()), border: border::rounded(SLOT / 2.0), ..Default::default() })
        .into()
}
