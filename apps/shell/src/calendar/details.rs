//! An item's details page (Calendar Panel plan step 5, his pick "Build it like this"
//! 2026-11-22): a click on an event's block, an all-day pill or a task's name slides the
//! tasks and hours boxes over to it (`mp_ui::slide`); the month stays on top and its
//! picked day is the item's day, so a click there moves it. Back (the arrow, Esc, a click
//! off the panel) saves what changed (his pick: Google Tasks' way), asking Google's three
//! choices once for a repeating item (the panel's menu at the pointer).
//!
//! An event: its name, All day, Starts / Ends (a list of every 15 minutes, opened at the
//! time set), Repeat (our six), Reminder, notes. A task: its name, Day (a switch: off = no
//! day; a repeating task keeps its day), Time (No Time or a time), Repeat, Reminder,
//! notes. An all-day item's or a task's with no time reminders are at 9 AM on the day or
//! the day before (Google's); a timed one's before its start.

use std::sync::OnceLock;

use iced::advanced::image;
use iced::widget::{column, container, image as picture, row, space, text, text_editor};
use iced::{Alignment, Element, Length};

use super::day::{self, DAY, STEP};
use super::ics::{self, Day, Rule, When};
use super::store::{Item, Store};
use super::tasks::{MONTHS, clock};
use super::{Act, Scope};
use crate::colours::Colours;
use mp_ui::icon::Pair;
use mp_ui::style::{BODY, CONTROL, CONTROL_SM, SPACE_100, SPACE_150, ICON, LINE_TIGHT, STROKE, TITLE};
use mp_ui::{MEDIUM, ask, drop, field, switch};

/// Our six repeats (his pick 2026-11-21): the menu's word, the file's rule.
const REPEATS: [(&str, Option<&str>); 6] =
    [("Never", None), ("Daily", Some("FREQ=DAILY")), ("Weekdays", Some("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR")), ("Weekly", Some("FREQ=WEEKLY")), ("Monthly", Some("FREQ=MONTHLY")), ("Yearly", Some("FREQ=YEARLY"))];
/// Reminders of a timed item: minutes from its start.
const TIMED: [(&str, Option<i64>); 6] = [("None", None), ("At the Start", Some(0)), ("10 Minutes Before", Some(-10)), ("30 Minutes Before", Some(-30)), ("1 Hour Before", Some(-60)), ("1 Day Before", Some(-1440))];
/// Reminders of an all-day item, or a task with no time: from its midnight.
const DAYLONG: [(&str, Option<i64>); 3] = [("None", None), ("On the Day at 9 AM", Some(9 * 60)), ("The Day Before at 9 AM", Some(-15 * 60))];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A details row's list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    Start,
    End,
    Time,
    Repeat,
    Remind,
}

/// What the page shows and you change.
#[derive(Clone, PartialEq)]
pub struct Fields {
    name: String,
    /// None: a task with no day.
    pub day: Option<Day>,
    /// No times: an all-day event, a task with no time (its times kept for turning it off).
    all_day: bool,
    start: u32,
    end: u32,
    pub rule: Option<String>,
    remind: Option<i64>,
    notes: String,
}

pub struct Details {
    /// Its block and the day it was opened on (one day of a repeating run).
    pub at: usize,
    pub day: Day,
    pub task: bool,
    pub repeats: bool,
    /// A task's day line (`DUE`, or `DTSTART` when it has one).
    key: &'static str,
    pub was: Fields,
    pub now: Fields,
    notes: text_editor::Content,
    /// The month's picked day before it opened: back there after.
    pub from: Day,
}

/// The page's name field.
pub(super) fn title_id() -> iced::widget::Id {
    iced::widget::Id::new("calendar-details-name")
}

/// The page's notes (an id so your typing there comes back after a close: `read_kept`).
pub(super) fn notes_id() -> iced::widget::Id {
    iced::widget::Id::new("calendar-details-notes")
}

/// Every 15 minutes of a day and its end (24:00, "12 AM"), as the clock writes them (one
/// list a clock: 12 and 24 hours).
fn times() -> &'static [String] {
    static T: [OnceLock<Vec<String>>; 2] = [OnceLock::new(), OnceLock::new()];
    T[mp_ui::time::region::hours24() as usize].get_or_init(|| (0..=DAY / STEP).map(|i| clock(i * STEP % DAY)).collect())
}

/// "Mon, Nov 23".
fn named(d: Day) -> String {
    format!("{}, {} {}", WEEKDAYS[ics::weekday(d) as usize], MONTHS[d.1 as usize], d.2)
}

/// Which of our six a rule is; None: a fancier one from another app.
fn repeat(rule: Option<&str>) -> Option<usize> {
    let Some(rule) = rule else { return Some(0) };
    let r = Rule::read(rule)?;
    match (r.freq, r.days) {
        (ics::Freq::Daily, 0) => Some(1),
        (ics::Freq::Weekly, 0b1_1111) => Some(2),
        (ics::Freq::Weekly, d) if d.count_ones() <= 1 => Some(3),
        (ics::Freq::Monthly, 0) => Some(4),
        (ics::Freq::Yearly, 0) => Some(5),
        _ => None,
    }
}

fn reminders(all_day: bool) -> &'static [(&'static str, Option<i64>)] {
    if all_day { &DAYLONG } else { &TIMED }
}

impl Details {
    /// Block `at` shown on `day`, the month on `from`.
    pub fn open(store: &Store, at: usize, day: Day, from: Day) -> Option<Details> {
        let i: Item = store.get(at, day)?;
        let page = store.page(at, day);
        let on = i.start.map(|w| w.day);
        let start = i.start.and_then(|w| w.min);
        let s = start.unwrap_or(9 * 60);
        let end = match (i.end, start) {
            (Some(e), Some(_)) if Some(e.day) > on => DAY,
            (Some(e), Some(_)) => e.min.unwrap_or(DAY),
            _ => s + 60,
        };
        let fields = Fields { name: i.name, day: on, all_day: start.is_none(), start: s, end: end.max(s + STEP).min(DAY), rule: page.rule, remind: i.remind.first().copied(), notes: page.notes };
        let notes = text_editor::Content::with_text(&fields.notes);
        Some(Details { at, day, task: i.task, repeats: i.repeats, key: page.key, was: fields.clone(), now: fields, notes, from })
    }

    /// A change on the page (`picked`: the month's day).
    pub fn act(&mut self, act: Act, picked: Day) {
        let now = &mut self.now;
        // All day / no time turned on or off: a reminder set takes the other list's first.
        let whole = |now: &mut Fields, on: bool| {
            if now.all_day != on {
                now.remind = now.remind.map(|_| reminders(on)[1].1.unwrap_or(0));
            }
            now.all_day = on;
        };
        match act {
            Act::Title(name) => now.name = name,
            Act::AllDay(on) => whole(now, on),
            Act::HasDay(on) => {
                now.day = on.then_some(picked);
                if !on {
                    now.remind = None;
                }
            }
            Act::Day(day) => now.day = Some(day),
            // A new start keeps its length (Google's).
            Act::Start(m) => (now.start, now.end) = (m, (m + now.end - now.start).max(m + STEP).min(DAY)),
            Act::End(m) => now.end = m,
            Act::Time(t) => {
                whole(now, t.is_none());
                now.start = t.unwrap_or(now.start);
            }
            // A run's last day is kept.
            Act::Repeat(i) => {
                let until = self.was.rule.as_deref().and_then(|r| r.split(';').find(|k| k.starts_with("UNTIL=")));
                now.rule = REPEATS[i].1.map(|r| until.map_or(r.to_string(), |u| format!("{r};{u}")));
            }
            Act::Remind(r) => now.remind = r,
            Act::Notes(a) => {
                self.notes.perform(a);
                now.notes = self.notes.text();
            }
            _ => {}
        }
    }

    /// The file lines your changes make (none: nothing changed).
    pub fn lines(&self) -> Vec<(String, Option<String>)> {
        let (was, now) = (&self.was, &self.now);
        let mut set = Vec::new();
        let mut put = |key: &str, to: Option<String>| set.push((key.to_string(), to));
        if now.name != was.name {
            put("SUMMARY", Some(ics::escape(now.name.trim())));
        }
        if (now.day, now.all_day, now.start, now.end) != (was.day, was.all_day, was.start, was.end) {
            match now.day {
                None => put(self.key, None),
                Some(d) if self.task => {
                    let w = When { day: d, min: (!now.all_day).then_some(now.start) };
                    put(&w.key(self.key), Some(w.text()));
                }
                // An all-day event ends the next day, as the standard writes it.
                Some(d) if now.all_day => {
                    let (a, b) = (When { day: d, min: None }, When { day: ics::plus(d, 1), min: None });
                    put(&a.key("DTSTART"), Some(a.text()));
                    put(&b.key("DTEND"), Some(b.text()));
                }
                Some(d) => {
                    put("DTSTART", Some(day::when(d, now.start as i64).text()));
                    put("DTEND", Some(day::when(d, now.end as i64).text()));
                }
            }
        }
        if now.rule != was.rule {
            put("RRULE", now.rule.clone());
        }
        if now.remind != was.remind {
            put("VALARM", now.remind.map(ics::trigger));
        }
        if now.notes != was.notes {
            put("DESCRIPTION", (!now.notes.is_empty()).then(|| ics::escape(&now.notes)));
        }
        set
    }

    /// A row's list as the menu shows it, and the picked row's place in it.
    pub fn list(&self, field: Field) -> (Vec<drop::Item<'static, Act>>, usize) {
        let now = &self.now;
        let row = |label: &'static str, picked: bool, pick: Act| drop::Item::Plain(drop::Plain { label, picked, pick });
        let rows: Vec<drop::Item<'static, Act>> = match field {
            Field::Start => (0..DAY / STEP).map(|i| row(&times()[i as usize], i * STEP == now.start, Act::Start(i * STEP))).collect(),
            Field::End => (1..=DAY / STEP).filter(|i| i * STEP > now.start).map(|i| row(&times()[i as usize], i * STEP == now.end, Act::End(i * STEP))).collect(),
            Field::Time => std::iter::once(row("No Time", now.all_day, Act::Time(None))).chain((0..DAY / STEP).map(|i| row(&times()[i as usize], !now.all_day && i * STEP == now.start, Act::Time(Some(i * STEP))))).collect(),
            Field::Repeat => REPEATS.iter().enumerate().map(|(i, (label, _))| row(label, repeat(now.rule.as_deref()) == Some(i), Act::Repeat(i))).collect(),
            Field::Remind => reminders(now.all_day).iter().map(|&(label, r)| row(label, now.remind == r, Act::Remind(r))).collect(),
        };
        let at = rows.iter().position(|r| matches!(r, drop::Item::Plain(p) if p.picked)).unwrap_or(0);
        (rows, at)
    }
}

/// Google's three choices as menu rows (`one`: with "this one"; not when the repeat
/// itself changed).
pub fn scopes(one: bool, task: bool) -> Vec<drop::Item<'static, Act>> {
    let words = if task { ["This Task", "This and Following Tasks", "All Tasks"] } else { ["This Event", "This and Following Events", "All Events"] };
    let row = |i: usize, scope| drop::Item::Plain(drop::Plain { label: words[i], picked: false, pick: Act::Scope(scope) });
    let mut rows = vec![row(1, Scope::After), row(2, Scope::All)];
    if one {
        rows.insert(0, row(0, Scope::One));
    }
    rows
}

/// The page: Back, the name and Delete along the top, the rows, then the notes filling
/// the rest.
pub fn view<'a>(d: &'a Details, back: &image::Handle, trash: &Pair, c: Colours) -> Element<'a, Act> {
    let now = &d.now;
    let side = ICON as f32;
    let words = |s: String, colour| text(s).size(BODY).font(MEDIUM).line_height(LINE_TIGHT).color(colour);
    let button = |inside: Element<'a, Act>, act| ask::press(inside, CONTROL, SPACE_100, c.secondary_container, c.on_surface, Some(act));
    let back = button(picture(back.clone()).width(side).height(side).into(), Act::Back);
    let trash = button(picture(trash.get(false)).width(side).height(side).into(), Act::Trash);
    let hint = if d.task { "Add a task" } else { "Add a title" };
    let name = field::bare(hint, &now.name, &c).id(title_id()).on_input(Act::Title).size(TITLE).width(Length::Fill);
    let mut rows: Vec<Element<'a, Act>> = vec![row![back, name, trash].spacing(SPACE_150).align_y(Alignment::Center).into()];
    let line = |label: &str, right: Element<'a, Act>| -> Element<'a, Act> { row![words(label.to_string(), c.on_surface), space::horizontal(), right].align_y(Alignment::Center).height(CONTROL).into() };
    let pick = |value: String, field| ask::press(words(value, c.on_surface), CONTROL_SM, SPACE_150, c.secondary_container, c.on_surface, Some(Act::List(field)));
    if d.task {
        // A repeating task keeps its day.
        let switch = now.rule.is_none().then(|| switch::toggle(now.day.is_some(), &c, Act::HasDay(now.day.is_none())));
        let right = row![words(now.day.map_or("No day".into(), named), c.on_surface_variant)].push(switch).spacing(SPACE_150).align_y(Alignment::Center);
        rows.push(line("Day", right.into()));
        if now.day.is_some() {
            rows.push(line("Time", pick(if now.all_day { "No Time".into() } else { clock(now.start) }, Field::Time)));
        }
    } else {
        rows.push(line("All day", switch::toggle(now.all_day, &c, Act::AllDay(!now.all_day))));
        if !now.all_day {
            rows.push(line("Starts", pick(clock(now.start), Field::Start)));
            rows.push(line("Ends", pick(clock(now.end % DAY), Field::End)));
        }
    }
    if now.day.is_some() {
        let repeat = repeat(now.rule.as_deref()).map_or("Custom", |i| REPEATS[i].0);
        let remind = reminders(now.all_day).iter().find(|(_, r)| *r == now.remind).map_or("Custom", |(label, _)| label);
        rows.push(line("Repeat", pick(repeat.into(), Field::Repeat)));
        rows.push(line("Reminder", pick(remind.into(), Field::Remind)));
    }
    let hairline = c.outline_variant;
    let rule = container(space()).height(STROKE).width(Length::Fill).style(move |_| container::background(hairline));
    let notes = field::area("Add notes", &d.notes, &c).id(notes_id()).on_action(Act::Notes).height(Length::Fill);
    column(rows).push(container(rule).padding([SPACE_100, 0.0])).push(notes).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_become_lines() {
        let path = std::env::temp_dir().join(format!("mp-calendar-details-{}.ics", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut s = Store::load(path);
        let rule = "FREQ=DAILY;UNTIL=20261130";
        let at = s.add(false, &[("SUMMARY", Some("Walk".into())), ("DTSTART", Some("20261123T090000".into())), ("DTEND", Some("20261123T093000".into())), ("RRULE", Some(rule.into()))]);
        let day = (2026, 10, 25);
        let mut d = Details::open(&s, at, day, day).unwrap();
        assert!(d.lines().is_empty() && d.repeats);
        // A new start keeps the length; a new repeat keeps the run's last day.
        for act in [Act::Start(600), Act::Repeat(3), Act::Remind(Some(-10))] {
            d.act(act, day);
        }
        let want = [("DTSTART", "20261125T100000"), ("DTEND", "20261125T103000"), ("RRULE", "FREQ=WEEKLY;UNTIL=20261130"), ("VALARM", "-PT10M")];
        assert_eq!(d.lines(), want.map(|(k, v)| (k.to_string(), Some(v.to_string()))));
        // All day: the reminder moves to the all-day list's first.
        d.act(Act::AllDay(true), day);
        assert_eq!(d.now.remind, Some(9 * 60));
        assert!(d.lines().contains(&("DTSTART;VALUE=DATE".to_string(), Some("20261125".to_string()))));
    }
}
