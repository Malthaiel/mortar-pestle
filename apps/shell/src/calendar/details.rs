//! An item's details page (Calendar Panel plan step 5, his pick "Build it like this"
//! 2026-11-22): a click on an event's block, an all-day pill or a task's name slides the
//! tasks and hours boxes over to it (`mp_ui::slide`); the month stays on top and its
//! picked day is the item's day, so a click there moves it. Back (the arrow, Esc, a click
//! off the panel) saves what changed (his pick: Google Tasks' way), asking Google's three
//! choices once for a repeating item (the panel's menu at the pointer).
//!
//! An event: its name, All day, Starts / Ends (Google's typed time box, `typed.rs`), Repeat (our six), Reminder, notes. A task: its name, Day (a switch: off = no
//! day; a repeating task keeps its day), Time (No Time or a time), Repeat, Reminder,
//! notes. An all-day item's or a task's with no time reminders are at 9 AM on the day or
//! the day before (Google's); a timed one's before its start.

use iced::advanced::image;
use iced::widget::{column, image as picture, row, space, text, text_editor};
use iced::{Alignment, Color, Element, Length, Pixels};

use super::day::{self, DAY, STEP};
use super::ics::{self, Day, Rule, When};
use super::store::{Item, Store};
use super::tasks::{MONTHS, clock};
use super::{Act, Scope};
use crate::colours::Colours;
use mp_ui::icon::Pair;
use mp_ui::bar::PICTURE;
use mp_ui::style::{BODY_LARGE, BODY_MEDIUM, CORNER_EXTRA_SMALL, CORNER_LARGE, Role, SPACE_25, SPACE_100, SPACE_150, SPACE_200, TITLE_LARGE};
use mp_ui::{MEDIUM, ask, drop, field, press, switch};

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
    /// The item's day: Google's date box (`typed::date`).
    Date,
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
    /// The item's day when it opened: the month goes to its new one after.
    pub opened: Option<Day>,
}

/// The page's name field.
pub(super) fn title_id() -> iced::widget::Id {
    iced::widget::Id::new("calendar-details-name")
}

/// The page's notes (an id so your typing there comes back after a close: `read_kept`).
pub(super) fn notes_id() -> iced::widget::Id {
    iced::widget::Id::new("calendar-details-notes")
}

/// "Mon, Nov 23".
pub(super) fn named(d: Day) -> String {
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
        Some(Details { at, day, task: i.task, repeats: i.repeats, key: page.key, was: fields.clone(), now: fields, notes, from, opened: on })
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

    /// A repeating item's change waiting on which days it is for (the three buttons in
    /// Delete's place); a new repeat asks its own two in a menu instead.
    pub fn waiting(&self) -> bool {
        self.repeats && self.now.rule == self.was.rule && !self.lines().is_empty()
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
            Field::Repeat => REPEATS.iter().enumerate().map(|(i, (label, _))| row(label, repeat(now.rule.as_deref()) == Some(i), Act::Repeat(i))).collect(),
            Field::Remind => reminders(now.all_day).iter().map(|&(label, r)| row(label, now.remind == r, Act::Remind(r))).collect(),
            // Days and times go through their boxes (`typed.rs`).
            Field::Date | Field::Start | Field::End | Field::Time => Vec::new(),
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

/// The page (Material Look app step 4, his pick 2026-12-04 off a compare page: Google's
/// segmented list, Compose `ListTokens`): Back, the name (title large) and Delete along the
/// top, Material's standard icon buttons (40, a 24 picture, no face); every word Rubik
/// Medium, as the desktop's (his call; `field::bare` / `area` draw Medium); 12 under them the
/// rows, each a 56 face of its own (`surface_container_high`, as the hour boxes), 2 apart,
/// 16 round at the group's ends and 4 between, rounding to 16 while held
/// (`ItemPressedContainerExpressiveShape`; the 12 while pointed at is not copied), the name
/// body large and the value body medium `on_surface_variant` at its end (or a switch), a
/// click anywhere on a row its act; the notes 16 under, body large, filling the rest.
/// While a repeating item's change waits (`waiting`), Delete's place holds three picture
/// buttons, this event, this and following, all events (his ask 2026-12-04, over Google's
/// question box; no words under them till tooltips come): one saves the change so.
pub fn view<'a>(d: &'a Details, back: &image::Handle, trash: &Pair, ways: &[Pair; 3], c: Colours) -> Element<'a, Act> {
    let now = &d.now;
    // Material's sizes and line heights, but the desktop's Medium (his call 2026-12-04:
    // the roles' regular weight looked thin beside the rest of the desktop).
    let role = |s: String, r: Role, colour| text(s).size(r.size).font(MEDIUM).line_height(Pixels(r.line)).color(colour);
    let picture = |handle: image::Handle| picture(handle).width(PICTURE as f32).height(PICTURE as f32);
    let button = |handle: image::Handle, act| ask::press(picture(handle), ask::BUTTON, SPACE_100, Color::TRANSPARENT, c.on_surface_variant, Some(act));
    let back = button(back.clone(), Act::Back);
    let trash = button(trash.tinted(PICTURE, c.on_surface_variant), Act::Trash);
    let hint = if d.task { "Add a task" } else { "Add a title" };
    let name = field::bare(hint, &now.name, &c).id(title_id()).on_input(Act::Title).size(TITLE_LARGE.size).line_height(Pixels(TITLE_LARGE.line)).width(Length::Fill);
    let mut top = row![back, name].spacing(SPACE_150).align_y(Alignment::Center);
    if d.waiting() {
        for (way, scope) in ways.iter().zip([Scope::One, Scope::After, Scope::All]) {
            top = top.push(button(way.tinted(PICTURE, c.on_surface_variant), Act::SaveAs(scope)));
        }
    } else {
        top = top.push(trash);
    }
    // Each row: its name, what sits at its end, its act (None: a plain face).
    let value = |s: String| -> Element<'a, Act> { role(s, BODY_MEDIUM, c.on_surface_variant).into() };
    let mut rows: Vec<(&str, Element<'a, Act>, Option<Act>)> = Vec::new();
    if d.task {
        // A repeating task keeps its day: no switch, no act. A day set: a click opens the
        // date box, the switch takes it off.
        let flip = now.rule.is_none().then(|| Act::HasDay(now.day.is_none()));
        let mut end = row![value(now.day.map_or("No day".into(), named))].spacing(SPACE_150).align_y(Alignment::Center);
        if let Some(flip) = flip.clone() {
            end = end.push(switch::toggle(now.day.is_some(), &c, flip));
        }
        let act = flip.map(|flip| if now.day.is_some() { Act::List(Field::Date) } else { flip });
        rows.push(("Day", end.into(), act));
        if now.day.is_some() {
            rows.push(("Time", value(if now.all_day { "No Time".into() } else { clock(now.start) }), Some(Act::List(Field::Time))));
        }
    } else {
        rows.push(("All day", switch::toggle(now.all_day, &c, Act::AllDay(!now.all_day)), Some(Act::AllDay(!now.all_day))));
        rows.push(("Date", value(now.day.map_or(String::new(), named)), Some(Act::List(Field::Date))));
        if !now.all_day {
            rows.push(("Starts", value(clock(now.start)), Some(Act::List(Field::Start))));
            rows.push(("Ends", value(clock(now.end % DAY)), Some(Act::List(Field::End))));
        }
    }
    if now.day.is_some() {
        let repeat = repeat(now.rule.as_deref()).map_or("Custom", |i| REPEATS[i].0);
        let remind = reminders(now.all_day).iter().find(|(_, r)| *r == now.remind).map_or("Custom", |(label, _)| label);
        rows.push(("Repeat", value(repeat.into()), Some(Act::List(Field::Repeat))));
        rows.push(("Reminder", value(remind.into()), Some(Act::List(Field::Remind))));
    }
    let n = rows.len();
    let rows = rows.into_iter().enumerate().map(|(i, (label, end, act))| -> Element<'a, Act> {
        let look = press::Look { face: c.surface_container_high, words: c.on_surface, rest: press::joined_ends(i, n, CORNER_LARGE, CORNER_EXTRA_SMALL), held: Some([CORNER_LARGE; 4]) };
        let inside = row![role(label.into(), BODY_LARGE, c.on_surface), space::horizontal(), end].align_y(Alignment::Center);
        press::button(inside, look, act).height(ROW).padding([0.0, SPACE_200]).into()
    });
    let notes = field::area("Add notes", &d.notes, &c).id(notes_id()).on_action(Act::Notes).size(BODY_LARGE.size).line_height(Pixels(BODY_LARGE.line)).height(Length::Fill);
    column![top, space().height(SPACE_150), column(rows).spacing(SPACE_25), space().height(SPACE_200), notes].height(Length::Fill).into()
}

/// A row's height (`ListTokens.ItemOneLineContainerHeight`).
const ROW: f32 = 56.0;

impl Details {
    /// The minutes `field`'s typed time box opens on (`Field::Start`: the start, which an
    /// end must come after).
    pub fn minutes(&self, field: Field) -> u32 {
        if field == Field::End { self.now.end } else { self.now.start }
    }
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
