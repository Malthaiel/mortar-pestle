//! The search field (Keybinds plan step 2: the music box's, moved here as Settings
//! became its second user). Windows' `.icon-bar-field`: the glass, gap 8, the words,
//! as tall as a bar's items (`bar::SLOT`), fully round; `wash`, the whole of it
//! `pin_live` while typing. The music box still draws its own copy until it moves over.

use iced::widget::{Id, container, image, row, text_input};
use iced::{Alignment, Color, Element, Length, border};

use crate::MEDIUM;
use crate::bar::SLOT;
use crate::colours::Colours;
use crate::icon::Pair;
use crate::pic;
use crate::style::{BODY, GAP_2, ICON, LINE_TIGHT};

/// The glass, plain and lit (`ink` both, as the music box's): made once per colour change.
pub fn glass(c: &Colours) -> Pair {
    Pair::new(pic!("bx-search", "tb-search"), ICON, c.ink, c.ink)
}

/// The field: `placeholder` while empty, `typing` lighting it, `width` its words' room,
/// `on_submit` sent on Enter (the calendar's "Add a task").
#[allow(clippy::too_many_arguments)]
pub fn field<'a, Message: Clone + 'a>(id: Id, placeholder: &'a str, value: &'a str, on_input: impl Fn(String) -> Message + 'a, on_submit: Option<Message>, typing: bool, width: Length, glass: &Pair, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    let input = text_input(placeholder, value).id(id).on_input(on_input).on_submit_maybe(on_submit).width(width).size(BODY).font(MEDIUM).line_height(LINE_TIGHT).padding(0).style(move |_, _| text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: border::rounded(0),
        icon: Color::TRANSPARENT,
        placeholder: c.muted,
        value: c.ink,
        selection: c.faint,
    });
    let edge = (SLOT - ICON as f32) / 2.0;
    container(row![image(glass.get(typing)).width(ICON as f32).height(ICON as f32), input].spacing(GAP_2).align_y(Alignment::Center))
        .padding([0.0, edge])
        .height(SLOT)
        .align_y(Alignment::Center)
        .style(move |_| container::Style { background: Some(if typing { c.pin_live } else { c.wash }.into()), border: border::rounded(SLOT / 2.0), ..Default::default() })
        .into()
}
