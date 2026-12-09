//! The day's tasks (Calendar Panel plan step 3), the left panel's second box under the
//! month: "Add a task" (the shared field, `mp_ui::search::field`, with a plus: Enter
//! saves on the picked day and leaves the field ready for the next, Esc drops what you
//! typed, a click off keeps it: his pick 2026-11-22), then the day's tasks, a row each:
//! the round tick (the approved new part: `faint` ring off, `accent` with an `on_accent`
//! check on, as a switch), the name cut to its room, its time if it has one; Material's
//! hover patch on the whole row (Material Look app step 4). On today,
//! unticked tasks with no day and one-time ones from before today come first (his pick
//! 14), a late one showing its day; ticked ones go struck through, `faint`, to the
//! bottom. A right-click on a row opens Delete / Duplicate (`mp_ui::drop`).

use iced::widget::text::{Rich, Span};
use iced::widget::{Id, column, container, mouse_area, row, space, text};
use iced::{Alignment, Color, Element, Length};

use super::Act;
use super::ics::Day;
use super::store::{Item, Store};
use super::timer::Timed;
use crate::colours::Colours;
use mp_ui::REGULAR;
use mp_ui::icon::Pair;
use mp_ui::press;
use mp_ui::style::{BODY, CONTROL, CORNER_MEDIUM, SMALL, SPACE_50, SPACE_100};

pub(super) const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A task as its row shows it.
pub struct Row {
    /// Its block, and the day it stands for (a repeating task's day, a late one's).
    pub at: usize,
    pub day: Day,
    pub name: String,
    pub when: Option<String>,
    pub done: bool,
}

/// How far a row's hover patch reaches past its words each side: the box's own padding
/// gives it up (`mod.rs`), so the words stay where they were.
pub const ROOM: f32 = SPACE_50;

/// The "Add a task" field's name, for asking whether it has your typing.
pub fn field_id() -> Id {
    Id::new("calendar-add-task")
}

/// The box's insides at their tallest (step 4, his pick "Tasks up to 3, hours fill"):
/// the field and three rows; more scroll inside it.
pub fn tallest() -> f32 {
    CONTROL + SPACE_100 + 3.0 * CONTROL
}

/// A clock time as the top bar's clock menu writes it: "9 AM", "9:30 AM"; on a 24-hour
/// clock "09:00", "09:30".
pub(super) fn clock(min: u32) -> String {
    let (h, m) = (min / 60, min % 60);
    if mp_ui::time::region::hours24() {
        return format!("{h:02}:{m:02}");
    }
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

/// The box's insides, `width` across: the field, then the rows (past three they scroll,
/// gliding on the wheel: the box is held to `tallest`). The task the timer times wears
/// its picture at its row's end, `SPACE_100` in (Calendar Timer pick 18).
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(rows: Vec<Row>, draft: &'a str, typing: bool, plus: &Pair, check: &Pair, c: Colours, width: f32, timed: Option<(&Timed, iced::widget::image::Handle)>) -> Element<'a, Act> {
    let field = mp_ui::search::field(field_id(), "Add a task", draft, Act::Draft, Some(Act::Submit), typing, Length::Fill, plus, None, &c);
    let list = rows.into_iter().map(|r| {
        let mark = timed.as_ref().filter(|(t, _)| t.is(r.at, r.day, &r.name)).map(|(_, p)| container(iced::widget::image(p.clone())).padding(iced::Padding { right: SPACE_100 - ROOM, ..iced::Padding::ZERO }));
        let marked = mark.as_ref().map_or(0.0, |_| SPACE_100 + mp_ui::style::ICON as f32 + SPACE_100 - ROOM);
        let taken = mp_ui::switch::TICK + SPACE_100 + r.when.as_deref().map_or(0.0, |w| SPACE_100 + mp_ui::words::width(w, SMALL)) + marked;
        let when = r.when.map(|w| text(w).size(SMALL).font(REGULAR).color(c.on_surface_variant));
        let name = mp_ui::words::cut(&r.name, BODY, width - taken);
        let name: Element<'a, Act> = if r.done {
            let struck: [Span<'a>; 1] = [Span::new(name).strikethrough(true)];
            Rich::with_spans(struck).size(BODY).font(REGULAR).color(c.outline).into()
        } else {
            text(name).size(BODY).font(REGULAR).color(c.on_surface).into()
        };
        let ticker = mp_ui::switch::tick(r.done, check, Some(Act::Tick(r.at, r.day, !r.done)), &c);
        let line = row![ticker, name, space::horizontal()].push(when).push(mark).spacing(SPACE_100).align_y(Alignment::Center);
        // Material's hover and press layers on the whole row (his pick 2026-12-04: today's
        // look plus the patches), reaching `ROOM` past its words; opens on a release.
        let look = press::Look { face: Color::TRANSPARENT, words: c.on_surface, rest: [CORNER_MEDIUM; 4], held: None };
        let face = press::button(line, look, Some(Act::Open(r.at, r.day))).height(CONTROL).padding([0.0, ROOM]);
        mouse_area(face).on_right_press(Act::Menu(r.at, r.day)).into()
    });
    let list = mp_ui::scroll::list(column(list), c).id(list_id());
    column![container(field).padding([0.0, ROOM]), list].spacing(SPACE_100).into()
}

/// The tasks' scrolling list: its spot kept while the panel is shut.
pub(super) fn list_id() -> Id {
    Id::new("calendar-tasks")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_times() {
        mp_ui::time::region::hold_hours24(false);
        assert_eq!([0, 9 * 60, 9 * 60 + 30, 12 * 60, 23 * 60 + 5].map(clock), ["12 AM", "9 AM", "9:30 AM", "12 PM", "11:05 PM"]);
    }
}
