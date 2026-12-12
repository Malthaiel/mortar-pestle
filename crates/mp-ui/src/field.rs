//! The typing line (Default Components plan step 3): every box you type in writes its
//! words one way. `bare` is the line alone on a card (no face, no padding: the caller's
//! box round it), `on` the same line on a coloured face, `boxed` the line in a box's text
//! field; `search::field` sets the glass beside it; `area` is `bare` over many lines (a
//! calendar item's notes, Calendar Panel step 5: iced's own text editor); `time` is one of
//! Material's time fields (the calendar's typed time box). A caller adds its own `id`,
//! `on_input`, `on_submit` and, where it differs, `width`, `size`, `align_x`, `padding`.

use std::cell::Cell;
use std::rc::Rc;

use iced::advanced::text::highlighter::PlainText;
use iced::widget::text::LineHeight;
use iced::widget::{TextEditor, TextInput, column, container, stack, text, text_editor, text_input};
use iced::{Border, Color, Element, Padding, border};

use crate::REGULAR;
use crate::colours::{Colours, apple as grey};
use crate::style::{BODY, BODY_LARGE, BODY_SMALL, CORNER_EXTRA_SMALL, CORNER_SMALL, DISPLAY_MEDIUM, FADED, LINE, LINE_TIGHT, SELECTION, SPACE_50, SPACE_200};

/// The line on a card: the hint `on_surface_variant` (his pick 2026-11-22), the typed
/// words `on_surface`, the cursor and picked words Material's (`primary`).
pub fn bare<'a, Message: Clone + 'a>(placeholder: &str, value: &str, c: &Colours) -> TextInput<'a, Message> {
    line(placeholder, value, c.on_surface_variant, c.on_surface, c.primary)
}

/// The line in Apple's greys (Apple Look): the hint Apple's secondary grey (macOS 27's
/// toolbar `Search` placeholder; Text Tertiary before his look at step 17), the words
/// Label, the cursor and picked words `primary`: the search field's.
pub fn apple<'a, Message: Clone + 'a>(placeholder: &str, value: &str, c: &Colours) -> TextInput<'a, Message> {
    line(placeholder, value, c.secondary_label(), c.grey(grey::LABEL), c.primary)
}

/// A window's address panel: Search's omnibox (`Omnibox.swift`, his pick 2026-12-09, the
/// browser's), moved here when Files' Go to Folder became its second user (Apple Look step
/// 12, his pick: Finder's Go to Folder floats over the window). `apple`'s line in Apple's
/// Title 3 on a `PANEL_LINE` line, `PANEL_ROOM` round it (14 over and under, 22 each side),
/// no glass, `PANEL_WIDE` wide (Search's `Metrics.fieldWidth`), on the page card
/// (`card::page`: Search's panel is that card's faint edge and soft shadow). `bad` turns the
/// words `error` (Files: Enter found no such folder). The caller centres it over its page
/// with `PANEL_LIFT` of room kept under it, so it sits higher (Search's: "dead centre
/// reads as low").
pub const PANEL_WIDE: f32 = 560.0;
pub const PANEL_LINE: f32 = 22.0;
pub const PANEL_ROOM: [f32; 2] = [14.0, 22.0];
pub const PANEL_LIFT: f32 = 60.0;

/// The address panel: `on_input` on each change, `on_submit` on Enter.
pub fn panel<'a, Message: Clone + 'a>(id: iced::widget::Id, placeholder: &str, value: &str, on_input: impl Fn(String) -> Message + 'a, on_submit: Message, bad: bool, c: &Colours) -> Element<'a, Message> {
    let words = if bad { c.error } else { c.grey(grey::LABEL) };
    let style = crate::style::apple::TITLE_3;
    let input = line(placeholder, value, c.grey(grey::TERTIARY_LABEL), words, c.primary).id(id).on_input(on_input).on_submit(on_submit).size(style.size).line_height(LineHeight::Absolute(PANEL_LINE.into())).font(style.font());
    crate::card::page(container(input).padding(PANEL_ROOM).width(PANEL_WIDE), c).into()
}

/// Lines on a card, wrapping: `bare`'s look, at running text's line height. The caller
/// adds `on_action`, `height` and an `id`.
pub fn area<'a, Message: Clone + 'a>(placeholder: &'a str, content: &'a text_editor::Content, c: &Colours) -> TextEditor<'a, PlainText, Message> {
    let (hint, words, accent) = (c.on_surface_variant, c.on_surface, c.primary);
    text_editor(content).placeholder(placeholder).size(BODY).font(REGULAR).line_height(LINE).padding(0).style(move |_, _| text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: border::rounded(0),
        placeholder: hint,
        value: words,
        selection: Color { a: SELECTION, ..accent },
        cursor: accent,
    })
}

/// The line on a coloured face (a new event's name on its `accent` block, the address
/// box on its `warn` face): the typed words `words`, the hint `words` at `FADED`. Not
/// `muted`: Caelestia makes it as bright as `accent` on every wallpaper (measured
/// 2026-11-22: 1.0 to 1.35 against it, two colour sets), so it would not show. The
/// cursor and picked words take `words` too: Material's `primary` would vanish on an
/// accent face (Material Look step 10).
pub fn on<'a, Message: Clone + 'a>(placeholder: &str, value: &str, words: Color) -> TextInput<'a, Message> {
    line(placeholder, value, Color { a: FADED, ..words }, words, words)
}

/// A box's text field (rename, new folder): Material's outlined text field (Material Look
/// step 10, his pick 2026-12-01 over the filled one, off a compare page;
/// `OutlinedTextFieldTokens`, Compose `OutlinedTextField.kt` / `TextFieldImpl.kt` for the
/// room): `line` in body large, 16 in, 56 tall, corners 4; `label` in body small in a gap
/// cut in the top line (4 each side of it), the field 8 lower to make room for it; `note`
/// in body small, 4 under it and 16 in, `true` = an error (the line, label, cursor and
/// note `error`). `ground` is what it sits on (`ask::ground`), laid behind the label to cut
/// the gap.
pub fn boxed<'a, Message: Clone + 'a>(label: &'a str, line: TextInput<'a, Message>, note: Option<(String, bool)>, ground: Color, c: &Colours) -> Element<'a, Message> {
    let (c, error) = (*c, note.as_ref().is_some_and(|n| n.1));
    // The label's colour follows the field's state (typing, pointed at), which iced
    // tells only to the field's own style: the field, drawn first in the stack, leaves
    // it here for the label drawn after it in the same picture.
    let seen = Rc::new(Cell::new(text_input::Status::Active));
    let told = seen.clone();
    // Material's sizes, the desktop's Medium over the role's regular weight (his call 2026-12-04).
    let line = line.size(BODY_LARGE.size).font(REGULAR).line_height(LineHeight::Absolute(BODY_LARGE.line.into())).padding([(OUTLINED - BODY_LARGE.line) / 2.0, SPACE_200]).style(move |_, status| {
        told.set(status);
        let (edge, width, _) = outlined(status, error, &c);
        text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border { color: edge, width, radius: CORNER_EXTRA_SMALL.into() },
            icon: Color::TRANSPARENT,
            placeholder: c.on_surface_variant,
            value: c.on_surface,
            selection: Color { a: SELECTION, ..c.primary },
            cursor: if error { c.error } else { c.primary },
        }
    });
    let small = |words: String| text(words).size(BODY_SMALL.size).font(REGULAR).line_height(LineHeight::Absolute(BODY_SMALL.line.into()));
    let tag = container(small(label.to_string()).style(move |_| text::Style { color: Some(outlined(seen.get(), error, &c).2) })).padding([0.0, SPACE_50]).style(move |_| container::background(ground));
    let half = BODY_SMALL.line / 2.0;
    let field = stack![container(line).padding(Padding { top: half, ..Padding::ZERO }), container(tag).padding(Padding { left: SPACE_200 - SPACE_50, ..Padding::ZERO })];
    let note = note.map(|(words, wrong)| container(small(words).color(if wrong { c.error } else { c.on_surface_variant })).padding(Padding { top: SPACE_50, right: SPACE_200, bottom: 0.0, left: SPACE_200 }).into());
    column(std::iter::once(field.into()).chain(note)).into()
}

/// A time field's size (`TimeInputTokens.TimeFieldContainerWidth` / `Height`).
pub const TIME_WIDE: f32 = 96.0;
pub const TIME_TALL: f32 = 72.0;

/// One of Material's time fields (`TimeInputTokens`; Material Look app step 4, his pick
/// 2026-12-04 off a compare page): `TIME_WIDE` x `TIME_TALL`, corners 8, the digits display
/// medium, centred. Typing: `primary_container` with `on_primary_container` digits and a 2
/// `primary` line (`TimeFieldFocus*`; Compose's newer code draws the line `outline`, the
/// tokens won, as on the compare page); else `surface_container_highest`, `on_surface`, no
/// line. `error`: the digits and the line `error`, the face `error_container` (Compose's
/// `errorContainerColor`).
pub fn time<'a, Message: Clone + 'a>(value: &str, error: bool, c: &Colours) -> TextInput<'a, Message> {
    let c = *c;
    let pad = (TIME_TALL - DISPLAY_MEDIUM.line) / 2.0;
    text_input("", value)
        .size(DISPLAY_MEDIUM.size)
        // The desktop's Medium over the role's regular weight (his call 2026-12-04).
        .font(REGULAR)
        .line_height(LineHeight::Absolute(DISPLAY_MEDIUM.line.into()))
        .align_x(iced::alignment::Horizontal::Center)
        .width(TIME_WIDE)
        .padding([pad, 0.0])
        .style(move |_, status| {
            let typing = matches!(status, text_input::Status::Focused { .. });
            let (face, words, line) = match (typing, error) {
                (_, true) => (c.error_container, c.error, if typing { 2.0 } else { 0.0 }),
                (true, false) => (c.primary_container, c.on_primary_container, 2.0),
                (false, false) => (c.surface_container_highest, c.on_surface, 0.0),
            };
            let accent = if error { c.error } else { c.primary };
            text_input::Style {
                background: face.into(),
                border: Border { color: accent, width: line, radius: CORNER_SMALL.into() },
                icon: Color::TRANSPARENT,
                placeholder: words,
                value: words,
                selection: Color { a: SELECTION, ..accent },
                cursor: accent,
            }
        })
}

/// An outlined field's height (`TextFieldDefaults.MinHeight`).
pub const OUTLINED: f32 = 56.0;

/// An outlined field's line colour and width and its label's colour, in `status`
/// (`OutlinedTextFieldTokens`). Typing draws the line 3 (`FocusOutlineWidth`; Compose's
/// own code draws 2, the token file won, as on the compare page he picked from).
fn outlined(status: text_input::Status, error: bool, c: &Colours) -> (Color, f32, Color) {
    use text_input::Status::*;
    match (status, error) {
        (Focused { .. }, false) => (c.primary, 3.0, c.primary),
        (Focused { .. }, true) => (c.error, 3.0, c.error),
        (Hovered, false) => (c.on_surface, 1.0, c.on_surface),
        (Hovered, true) => (c.on_error_container, 1.0, c.on_error_container),
        (Active, false) => (c.outline, 1.0, c.on_surface_variant),
        (Active, true) => (c.error, 1.0, c.error),
        (Disabled, _) => (Color { a: DISABLED_OUTLINE, ..c.on_surface }, 1.0, c.greyed().1),
    }
}

/// A greyed outlined field's line (`DisabledOutlineOpacity`).
const DISABLED_OUTLINE: f32 = 0.12;

/// `accent` draws the cursor, and the picked words at `SELECTION` (Compose's
/// `TextSelectionColors`: the accent at 0.4).
pub(crate) fn line<'a, Message: Clone + 'a>(placeholder: &str, value: &str, hint: Color, words: Color, accent: Color) -> TextInput<'a, Message> {
    text_input(placeholder, value).size(BODY).font(REGULAR).line_height(LINE_TIGHT).padding(0).style(move |_, _| text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: border::rounded(0),
        icon: Color::TRANSPARENT,
        placeholder: hint,
        value: words,
        selection: Color { a: SELECTION, ..accent },
        cursor: accent,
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

    /// The outlined field's line and label as `OutlinedTextFieldTokens` has them.
    #[test]
    fn the_outlined_line_is_3_primary_while_typing_and_error_on_an_error() {
        let c = crate::colours::distinct();
        let typing = text_input::Status::Focused { is_hovered: false };
        assert_eq!(outlined(typing, false, &c), (c.primary, 3.0, c.primary));
        assert_eq!(outlined(typing, true, &c), (c.error, 3.0, c.error));
        assert_eq!(outlined(text_input::Status::Active, false, &c), (c.outline, 1.0, c.on_surface_variant));
        assert_eq!(outlined(text_input::Status::Hovered, true, &c), (c.on_error_container, 1.0, c.on_error_container));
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
