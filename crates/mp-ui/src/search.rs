//! The search field (Keybinds plan step 2: the music box's, moved here as Settings
//! became its second user). Windows' `.icon-bar-field`: the glass, gap 8, the words,
//! as tall as a bar's items (`bar::SLOT`), fully round; `wash`, the whole of it
//! `pin_live` while typing. Its words are the shared typing line (`field::bare`). While
//! it holds words, Google's clear button sits at its end (Material Look step 11, his pick
//! 2026-12-01; he kept the box's own look).

use iced::widget::{Id, container, image, row, stack};
use iced::{Alignment, Element, Length, Padding, border};

use crate::bar::SLOT;
use crate::colours::Colours;
use crate::field;
use crate::icon::Pair;
use crate::pic;
use crate::press;
use crate::paint::mix;
use crate::style::{FOCUS, SPACE_100, ICON};

/// The glass, plain and lit (`ink` both, as the music box's): made once per colour change.
pub fn glass(c: &Colours) -> Pair {
    Pair::new(pic!("bx-search"), ICON, c.on_surface, c.on_surface)
}

/// The field: `placeholder` while empty, `typing` lighting it, `width` its words' room,
/// `on_submit` sent on Enter (the calendar's "Add a task"). While `value` holds words, an
/// X at its end (`on_surface_variant`, `on_surface` pointed at) sends `on_input` an empty
/// string.
#[allow(clippy::too_many_arguments)]
pub fn field<'a, Message: Clone + 'a>(id: Id, placeholder: &'a str, value: &'a str, on_input: impl Fn(String) -> Message + 'a, on_submit: Option<Message>, typing: bool, width: Length, glass: &Pair, c: &Colours) -> Element<'a, Message> {
    let c = *c;
    let clear = (!value.is_empty()).then(|| on_input(String::new()));
    // The words stop short of the X, which lies over the line's end.
    let room = if clear.is_some() { ICON as f32 + SPACE_100 } else { 0.0 };
    let input = field::bare(placeholder, value, &c).id(id).on_input(on_input).on_submit_maybe(on_submit).width(width).padding(Padding { right: room, ..Padding::ZERO });
    let line = row![image(glass.get(typing)).width(ICON as f32).height(ICON as f32), input].spacing(SPACE_100).align_y(Alignment::Center);
    // Over the line, not beside it: a stack hands the X's press to it alone, so the typing
    // box keeps the keys (iced's text box drops them on any press beside it).
    let inside: Element<'a, Message> = match clear {
        Some(cleared) => {
            let x = Pair::kept(pic!("bx-x"), ICON, c.on_surface_variant, c.on_surface);
            stack![line, container(press::picture(&x, cleared)).align_right(Length::Fill).center_y(Length::Fill)].into()
        }
        None => line.into(),
    };
    let edge = (SLOT - ICON as f32) / 2.0;
    container(inside)
        .padding([0.0, edge])
        .height(SLOT)
        .align_y(Alignment::Center)
        .style(move |_| container::Style { background: Some(if typing { mix(c.secondary_container, c.on_secondary_container, FOCUS) } else { c.secondary_container }.into()), border: border::rounded(SLOT / 2.0), ..Default::default() })
        .into()
}
