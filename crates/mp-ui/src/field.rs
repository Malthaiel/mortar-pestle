//! The typing line (Default Components plan step 3): every box you type in writes its
//! words one way. `bare` is the line alone on a card (no face, no padding: the caller's
//! box round it), `on` the same line on a coloured face, `boxed` the line in a box's text
//! field; `search::field` sets the glass beside it. A caller adds its own `id`,
//! `on_input`, `on_submit` and, where it differs, `width`, `size`, `align_x`, `padding`.

use iced::widget::{TextInput, container, text_input};
use iced::{Alignment, Color, Element, Length, border};

use crate::MEDIUM;
use crate::colours::Colours;
use crate::style::{BODY, CONTROL, FADED, GAP_2, LINE_TIGHT, ROUND_LARGE};

/// The line on a card: the hint `muted` (his pick 2026-11-22), the typed words `ink`.
pub fn bare<'a, Message: Clone + 'a>(placeholder: &str, value: &str, c: &Colours) -> TextInput<'a, Message> {
    line(placeholder, value, c.muted, c.ink, c.faint)
}

/// The line on a coloured face (a new event's name on its `accent` block, the address
/// box on its `warn` face): the typed words `words`, the hint `words` at `FADED`. Not
/// `muted`: Caelestia makes it as bright as `accent` on every wallpaper (measured
/// 2026-11-22: 1.0 to 1.35 against it, two colour sets), so it would not show.
pub fn on<'a, Message: Clone + 'a>(placeholder: &str, value: &str, words: Color, c: &Colours) -> TextInput<'a, Message> {
    line(placeholder, value, Color { a: FADED, ..words }, words, c.faint)
}

/// A box's text field (rename, new folder): the line in `wash`, `CONTROL` tall, corner
/// `ROUND_LARGE`, its words `GAP_2` in from the sides.
pub fn boxed<'a, Message: Clone + 'a>(line: TextInput<'a, Message>, c: &Colours) -> Element<'a, Message> {
    let wash = c.wash;
    container(line).padding([0.0, GAP_2]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center).style(move |_| container::Style { background: Some(wash.into()), border: border::rounded(ROUND_LARGE), ..Default::default() }).into()
}

fn line<'a, Message: Clone + 'a>(placeholder: &str, value: &str, hint: Color, words: Color, picked: Color) -> TextInput<'a, Message> {
    text_input(placeholder, value).size(BODY).font(MEDIUM).line_height(LINE_TIGHT).padding(0).style(move |_, _| text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: border::rounded(0),
        icon: Color::TRANSPARENT,
        placeholder: hint,
        value: words,
        selection: picked,
    })
}
