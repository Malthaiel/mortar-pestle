//! The day's tasks (Calendar Panel plan step 3), the left panel's second box under the
//! month: "Add a task" (the shared field, `mp_ui::search::field`, with a plus: Enter
//! saves on the picked day and leaves the field ready for the next, Esc drops what you
//! typed, a click off keeps it: his pick 2026-11-22), then the day's tasks, a row each:
//! the round tick (the approved new part: `faint` ring off, `accent` with an `on_accent`
//! check on, as a switch), the name cut to its room, its time if it has one. On today,
//! unticked tasks with no day and one-time ones from before today come first (his pick
//! 14), a late one showing its day; ticked ones go struck through, `faint`, to the
//! bottom. A right-click on a row opens Delete / Duplicate (`mp_ui::drop`).

use iced::widget::text::{Rich, Span};
use iced::widget::{Id, column, container, mouse_area, row, scrollable, space, text};
use iced::{Alignment, Element, Length, border, mouse};

use super::Act;
use super::ics::Day;
use super::store::{Item, Store};
use crate::colours::Colours;
use crate::popups;
use mp_ui::MEDIUM;
use mp_ui::icon::Pair;
use mp_ui::style::{BODY, CONTROL, GAP_2, ICON, ROUND_FULL, SMALL};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A task as its row shows it.
pub struct Row {
    /// Its block, and the day it stands for (a repeating task's day, a late one's).
    pub at: usize,
    pub day: Day,
    pub name: String,
    pub when: Option<String>,
    pub done: bool,
}

/// The "Add a task" field's name, for asking whether it has your typing.
pub fn field_id() -> Id {
    Id::new("calendar-add-task")
}

/// The box's insides at their tallest (step 4, his pick "Tasks up to 3, hours fill"):
/// the field and three rows; more scroll inside it.
pub fn tallest() -> f32 {
    CONTROL + GAP_2 + 3.0 * CONTROL
}

/// A clock time as the top bar's clock menu writes it: "9 AM", "9:30 AM".
pub(super) fn clock(min: u32) -> String {
    let (h, m) = (min / 60, min % 60);
    let half = if h < 12 { "AM" } else { "PM" };
    let h = if h % 12 == 0 { 12 } else { h % 12 };
    if m == 0 { format!("{h} {half}") } else { format!("{h}:{m:02} {half}") }
}

/// The tasks shown on `picked`: on today the carried ones first, then the day's own,
/// the ticked ones last.
pub fn rows(store: &Store, picked: Day, today: Day) -> Vec<Row> {
    let carried = if picked == today { store.loose(today) } else { Vec::new() };
    let row = |i: Item| {
        let day = i.start.map_or(picked, |w| w.day);
        let when = match i.start {
            Some(w) if w.day != picked => Some(format!("{} {}", MONTHS[w.day.1 as usize], w.day.2)),
            Some(w) => w.min.map(clock),
            None => None,
        };
        Row { at: i.at, day, name: i.name, when, done: i.done }
    };
    let mut rows: Vec<Row> = carried.into_iter().chain(store.on(picked).into_iter().filter(|i| i.task)).map(row).collect();
    rows.sort_by_key(|r| r.done);
    rows
}

/// The round tick: a ring while not done, the accent with its check once done.
fn tick<'a>(done: bool, check: &Pair, c: Colours) -> Element<'a, Act> {
    let side = ICON as f32;
    let inside: Element<'a, Act> = if done { iced::widget::image(check.get(true)).width(side).height(side).into() } else { space().into() };
    container(inside)
        .width(side)
        .height(side)
        .style(move |_| container::Style {
            background: done.then(|| c.accent.into()),
            border: border::rounded(ROUND_FULL).color(if done { c.accent } else { c.faint }).width(2.0),
            ..Default::default()
        })
        .into()
}

/// The box's insides, `width` across: the field, then the rows (past three they scroll,
/// gliding on the wheel: the box is held to `tallest`).
pub fn view<'a>(rows: Vec<Row>, draft: &'a str, typing: bool, plus: &Pair, check: &Pair, c: Colours, width: f32) -> Element<'a, Act> {
    let field = mp_ui::search::field(field_id(), "Add a task", draft, Act::Draft, Some(Act::Submit), typing, Length::Fill, plus, &c);
    let list = rows.into_iter().map(|r| {
        let taken = ICON as f32 + GAP_2 + r.when.as_deref().map_or(0.0, |w| GAP_2 + popups::width(w, SMALL));
        let when = r.when.map(|w| text(w).size(SMALL).font(MEDIUM).color(c.muted));
        let name = popups::cut(&r.name, BODY, width - taken);
        let name: Element<'a, Act> = if r.done {
            let struck: [Span<'a>; 1] = [Span::new(name).strikethrough(true)];
            Rich::with_spans(struck).size(BODY).font(MEDIUM).color(c.faint).into()
        } else {
            text(name).size(BODY).font(MEDIUM).color(c.ink).into()
        };
        let ticker = mouse_area(tick(r.done, check, c)).on_press(Act::Tick(r.at, r.day, !r.done)).interaction(mouse::Interaction::Pointer);
        let line = row![ticker, name, space::horizontal()].push(when).spacing(GAP_2).align_y(Alignment::Center).height(CONTROL);
        mouse_area(line).on_right_press(Act::Menu(r.at, r.day)).into()
    });
    let list = mp_ui::scroll::smooth(mp_ui::scroll::styled(scrollable(column(list)), c));
    column![field, list].spacing(GAP_2).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_times() {
        assert_eq!([0, 9 * 60, 9 * 60 + 30, 12 * 60, 23 * 60 + 5].map(clock), ["12 AM", "9 AM", "9:30 AM", "12 PM", "11:05 PM"]);
    }
}
