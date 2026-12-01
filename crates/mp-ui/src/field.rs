//! The typing line (Default Components plan step 3): every box you type in writes its
//! words one way. `bare` is the line alone on a card (no face, no padding: the caller's
//! box round it), `on` the same line on a coloured face, `boxed` the line in a box's text
//! field; `search::field` sets the glass beside it; `area` is `bare` over many lines (a
//! calendar item's notes, Calendar Panel step 5: iced's own text editor). A caller adds its own `id`,
//! `on_input`, `on_submit` and, where it differs, `width`, `size`, `align_x`, `padding`.

use iced::advanced::text::highlighter::PlainText;
use iced::widget::{TextEditor, TextInput, container, text_editor, text_input};
use iced::{Alignment, Color, Element, Length, border};

use crate::MEDIUM;
use crate::colours::Colours;
use crate::style::{BODY, CONTROL, FADED, SPACE_100, LINE, LINE_TIGHT, CORNER_LARGE};

/// The line on a card: the hint `muted` (his pick 2026-11-22), the typed words `ink`.
pub fn bare<'a, Message: Clone + 'a>(placeholder: &str, value: &str, c: &Colours) -> TextInput<'a, Message> {
    line(placeholder, value, c.on_surface_variant, c.on_surface, c.outline)
}

/// Lines on a card, wrapping: `bare`'s look, at running text's line height. The caller
/// adds `on_action`, `height` and an `id`.
pub fn area<'a, Message: Clone + 'a>(placeholder: &'a str, content: &'a text_editor::Content, c: &Colours) -> TextEditor<'a, PlainText, Message> {
    let (hint, words, picked) = (c.on_surface_variant, c.on_surface, c.outline);
    text_editor(content).placeholder(placeholder).size(BODY).font(MEDIUM).line_height(LINE).padding(0).style(move |_, _| text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: border::rounded(0),
        placeholder: hint,
        value: words,
        selection: picked,
    })
}

/// The line on a coloured face (a new event's name on its `accent` block, the address
/// box on its `warn` face): the typed words `words`, the hint `words` at `FADED`. Not
/// `muted`: Caelestia makes it as bright as `accent` on every wallpaper (measured
/// 2026-11-22: 1.0 to 1.35 against it, two colour sets), so it would not show.
pub fn on<'a, Message: Clone + 'a>(placeholder: &str, value: &str, words: Color, c: &Colours) -> TextInput<'a, Message> {
    line(placeholder, value, Color { a: FADED, ..words }, words, c.outline)
}

/// A box's text field (rename, new folder): the line in `wash`, `CONTROL` tall, corner
/// `CORNER_LARGE`, its words `SPACE_100` in from the sides.
pub fn boxed<'a, Message: Clone + 'a>(line: TextInput<'a, Message>, c: &Colours) -> Element<'a, Message> {
    let wash = c.secondary_container;
    container(line).padding([0.0, SPACE_100]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center).style(move |_| container::Style { background: Some(wash.into()), border: border::rounded(CORNER_LARGE), ..Default::default() }).into()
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

/// Whether field `id` has the keys, ALWAYS answered: false when no such field shows.
/// iced's `operation::is_focused` gives no answer for a field not on screen, so a task
/// waiting on it never goes on: the calendar asked "Add a task", then the new event's
/// name box (shown only while naming one), and a click off the panel never ended your
/// typing (his find 2026-11-23, read in the log). Use this for any field that comes and
/// goes.
pub fn focused(id: iced::widget::Id) -> iced::Task<bool> {
    iced::advanced::widget::operate(Focused { id, on: false })
}

/// Which of fields `ids` has the keys, ALWAYS answered: None when none does (iced's
/// `find_focused` gives no answer then: the trap above). A panel reads it as it shuts
/// and gives that box the keys back on its first layout (`operation::focus`), so your
/// typing goes straight on where you left it (his ask 2026-11-23: "type without having
/// to click in the same box"; the calendar and the music box). Only `ids`: a field on
/// another surface may have the keys.
pub fn which(ids: Vec<iced::widget::Id>) -> iced::Task<Option<iced::widget::Id>> {
    iced::advanced::widget::operate(Which { ids, on: None })
}

struct Which {
    ids: Vec<iced::widget::Id>,
    on: Option<iced::widget::Id>,
}

impl iced::advanced::widget::Operation<Option<iced::widget::Id>> for Which {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Option<iced::widget::Id>>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&iced::widget::Id>, _: iced::Rectangle, state: &mut dyn iced::advanced::widget::operation::Focusable) {
        if state.is_focused()
            && let Some(id) = id.filter(|id| self.ids.contains(id))
        {
            self.on = Some(id.clone());
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<iced::widget::Id>> {
        iced::advanced::widget::operation::Outcome::Some(self.on.clone())
    }
}

struct Focused {
    id: iced::widget::Id,
    on: bool,
}

impl iced::advanced::widget::Operation<bool> for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<bool>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&iced::widget::Id>, _: iced::Rectangle, state: &mut dyn iced::advanced::widget::operation::Focusable) {
        if id == Some(&self.id) {
            self.on |= state.is_focused();
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<bool> {
        iced::advanced::widget::operation::Outcome::Some(self.on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::widget::Operation;
    use iced::advanced::widget::operation::{Focusable, Outcome};
    use iced::widget::Id;

    struct On(bool);

    impl Focusable for On {
        fn is_focused(&self) -> bool {
            self.0
        }
        fn focus(&mut self) {}
        fn unfocus(&mut self) {}
    }

    /// Answers even when no field has the keys (iced's own reader goes silent then), and
    /// only for the fields asked about.
    #[test]
    fn which_always_answers_and_only_for_its_ids() {
        let answer = |seen: &[(&'static str, bool)]| {
            let mut w = Which { ids: vec![Id::new("a"), Id::new("b")], on: None };
            for (id, on) in seen {
                w.focusable(Some(&Id::new(*id)), iced::Rectangle::default(), &mut On(*on));
            }
            match w.finish() {
                Outcome::Some(found) => found,
                _ => panic!("no answer"),
            }
        };
        assert_eq!(answer(&[("a", false), ("b", false)]), None);
        assert_eq!(answer(&[("other", true), ("a", false)]), None);
        assert_eq!(answer(&[("a", false), ("b", true)]), Some(Id::new("b")));
    }
}
