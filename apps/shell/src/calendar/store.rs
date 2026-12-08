//! The calendar's items (Calendar Panel plan, step 1): its one file
//! (`~/.local/share/mp-calendar/calendar.ics`), what falls on a day, making,
//! changing and deleting, with Google's three choices for one day of a repeating
//! item. A one-day change is its own block, tied to its run by the run's `UID` and
//! the day in its `RECURRENCE-ID`; a deleted day is an `EXDATE`. Both are matched
//! by the day alone, so they survive any later change to the run (his pick
//! 2026-11-21: "Friday keeps 10 AM"). A missed day of a repeating task stays on
//! its own day: repeats never go late (his pick).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::ics::{self, Day, Part, Rule, When};

/// Google's three choices for one day of a repeating item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scope {
    /// This one.
    One,
    /// This and all after it.
    After,
    /// All of them.
    All,
}

/// Lines to put on an item: (name, value as the file writes it); none = take it off.
pub type Set<'a> = [(&'a str, Option<String>)];

/// The lines that hold an item's times.
const TIMES: [&str; 3] = ["DTSTART", "DTEND", "DUE"];

/// One item on a day.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Its block in the file: what a change names.
    pub at: usize,
    pub task: bool,
    pub name: String,
    /// None: a task with no day.
    pub start: Option<When>,
    pub end: Option<When>,
    pub done: bool,
    /// One day of a repeating run: a change asks the three choices.
    pub repeats: bool,
    /// Its reminders: minutes from its start (before it, less than 0).
    pub remind: Vec<i64>,
}

/// What the details page reads of an item beyond its `Item` (step 5).
pub struct Page {
    pub notes: String,
    /// Its repeat as written (`RRULE`): the run's, for one day of it.
    pub rule: Option<String>,
    /// A task's day line: `DUE`, or `DTSTART` when it has one.
    pub key: &'static str,
}

/// Cloned for the details page's preview (`Panel::refresh`).
#[derive(Clone)]
pub struct Store {
    cal: Part,
    path: PathBuf,
    /// The file's modified time when last read or written.
    stamp: Option<SystemTime>,
    /// The file couldn't be read: it is never written over.
    pub read_only: bool,
}

const EMPTY: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Mortar & Pestle//Calendar//EN\r\nEND:VCALENDAR\r\n";

fn empty() -> Part {
    ics::parse(EMPTY).expect("EMPTY is a calendar")
}

/// `~/.local/share/mp-calendar/calendar.ics`, beside the music library's own folder.
pub fn path() -> PathBuf {
    mp_ui::desktop::xdg("XDG_DATA_HOME", ".local/share").join("mp-calendar/calendar.ics")
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn since_1970() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// A name no other item has.
fn uid() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    format!("{}-{}@mp-calendar", since_1970().as_nanos(), N.fetch_add(1, Ordering::Relaxed))
}

/// Now in world time: the standard's `DTSTAMP`.
fn stamp() -> String {
    let s = since_1970().as_secs() as i64;
    format!("{}Z", When { day: ics::day_of(s / 86_400), min: Some((s % 86_400 / 60) as u32) }.text())
}

/// Where an item starts: `DTSTART`, else a task's `DUE`.
fn start(p: &Part) -> Option<When> {
    ics::when(p.get("DTSTART").or_else(|| p.get("DUE"))?)
}

/// The repeat a block follows: one of ours, on a run with a `UID`.
fn run(p: &Part) -> Option<Rule> {
    p.get("UID")?;
    if p.get("RECURRENCE-ID").is_some() {
        return None;
    }
    Rule::read(p.get("RRULE")?)
}

/// The run's day a one-day change stands for.
fn stands_for(p: &Part) -> Option<Day> {
    Some(ics::when(p.get("RECURRENCE-ID")?)?.day)
}

/// A copy of a block with its times moved to start on `day`, clock times kept.
fn moved(p: &Part, day: Day) -> Part {
    let mut q = p.clone();
    let by = start(p).map_or(0, |s| ics::serial(day) - ics::serial(s.day));
    for key in TIMES {
        if let Some(w) = p.get(key).and_then(ics::when) {
            let w = When { day: ics::plus(w.day, by), ..w };
            q.set(&w.key(key), Some(w.text().as_str()));
        }
    }
    q
}

/// Ends a run on the day before `day` (`UNTIL`, written as its start is: a day, or a time).
fn end_run(p: &mut Part, day: Day) {
    let (Some(rule), Some(first)) = (p.get("RRULE"), start(p)) else { return };
    let until = When { day: ics::plus(day, -1), min: first.min.map(|_| 23 * 60 + 59) }.text();
    let mut keys: Vec<String> = rule.split(';').filter(|k| !k.starts_with("UNTIL=")).map(str::to_string).collect();
    keys.push(format!("UNTIL={until}"));
    p.set("RRULE", Some(keys.join(";").as_str()));
}

/// The days a run leaves out on purpose: deleted (`EXDATE`).
fn deleted(p: &Part) -> impl Iterator<Item = Day> + '_ {
    p.all("EXDATE").flat_map(|v| v.split(',')).filter_map(|v| Some(ics::when(v)?.day))
}

/// Block `at` as shown `by` days after its own first day.
fn item(at: usize, p: &Part, first: Option<When>, by: i64, repeats: bool) -> Item {
    let shift = |w: When| When { day: ics::plus(w.day, by), ..w };
    let end = p.get("DTEND").and_then(ics::when);
    Item { at, task: p.kind == "VTODO", name: p.text("SUMMARY").unwrap_or_default(), start: first.map(shift), end: end.map(shift), done: p.get("STATUS") == Some("COMPLETED"), repeats, remind: reminders(p, first, end) }
}

/// A block's reminders (`VALARM`s) in minutes from its start: one counted from its end
/// (`RELATED=END`, our tasks' way: they have only a due time) moved by its length; one
/// at a set time (not a length) isn't followed.
fn reminders(p: &Part, start: Option<When>, end: Option<When>) -> Vec<i64> {
    let Some(start) = start else { return Vec::new() };
    let length = end.map_or(0, |e| e.minutes() - start.minutes());
    let trigger = |q: &Part| {
        let line = q.lines.iter().find(|l| ics::name(l).eq_ignore_ascii_case("TRIGGER"))?;
        let by = ics::duration(q.get("TRIGGER")?)?;
        Some(if line.split(':').next().is_some_and(|head| head.contains("RELATED=END")) { by + length } else { by })
    };
    p.parts.iter().filter(|q| q.kind == "VALARM").filter_map(trigger).collect()
}

/// The days that hold something (the month's dots), worked out once per change, so a
/// month asks 42 days a picture cheaply: one-time days, and each run with the days it
/// leaves out (deleted, or changed on their own: those count on their own day).
#[derive(Default)]
pub struct Marks {
    days: Vec<i64>,
    runs: Vec<(Day, Rule, Vec<Day>)>,
}

impl Marks {
    pub fn has(&self, day: Day) -> bool {
        self.days.binary_search(&ics::serial(day)).is_ok() || self.runs.iter().any(|(first, rule, out)| rule.falls_on(*first, day) && !out.contains(&day))
    }
}

fn apply(p: &mut Part, set: &Set) {
    for (key, to) in set {
        put(p, key, to.as_deref());
    }
}

/// A line put on a block. `VALARM` (ours: a reminder's length) is its first reminder
/// block instead, made, changed or dropped; a task with only a due time counts it from
/// that (`RELATED=END`, as the standard asks). Other reminders are left as they are.
fn put(p: &mut Part, key: &str, to: Option<&str>) {
    if key != "VALARM" {
        return p.set(key, to);
    }
    let first = p.parts.iter().position(|q| q.kind == "VALARM");
    let trigger = if p.kind == "VTODO" && p.get("DTSTART").is_none() { "TRIGGER;RELATED=END" } else { "TRIGGER" };
    match (first, to) {
        (Some(i), Some(to)) => p.parts[i].set(trigger, Some(to)),
        (None, Some(to)) => {
            let lines = vec!["ACTION:DISPLAY".into(), "DESCRIPTION:Reminder".into(), format!("{trigger}:{to}")];
            p.parts.push(Part { kind: "VALARM".into(), lines, parts: Vec::new() });
        }
        (Some(i), None) => drop(p.parts.remove(i)),
        (None, None) => {}
    }
}

impl Store {
    /// Reads the calendar; no file yet = an empty one, written on the first change.
    pub fn load(path: PathBuf) -> Store {
        let cal = match fs::read_to_string(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Some(empty()),
            read => read.ok().as_deref().and_then(ics::parse),
        };
        Store { read_only: cal.is_none(), cal: cal.unwrap_or_else(empty), stamp: modified(&path), path }
    }

    /// Reads the file again if it changed since (another app edited it): whether it did.
    pub fn fresh(&mut self) -> bool {
        let changed = modified(&self.path) != self.stamp;
        if changed {
            *self = Store::load(self.path.clone());
        }
        changed
    }

    /// Writes the whole calendar to a new file and swaps it in, so a crash or a
    /// power cut never leaves half a file.
    pub fn save(&mut self) -> io::Result<()> {
        if self.read_only {
            return Err(io::Error::other("the calendar file couldn't be read, so it is left as it was"));
        }
        // Another app changed the file since it was read (the shell reads it again only
        // while the panel is shut): this copy would wipe that change. Not read again here:
        // an open page holds its item by place in the list, and a re-read could move it.
        if modified(&self.path) != self.stamp {
            return Err(io::Error::other("the calendar changed in another app: shut and open the panel, then try again"));
        }
        mp_save::save(&self.path, ics::write(&self.cal))?;
        self.stamp = modified(&self.path);
        Ok(())
    }

    /// Each run's days changed on their own: (the run's `UID`, the day).
    fn changed(&self) -> Vec<(&str, Day)> {
        self.cal.parts.iter().filter_map(|p| Some((p.get("UID")?, stands_for(p)?))).collect()
    }

    /// Everything on a day, in file order.
    pub fn on(&self, day: Day) -> Vec<Item> {
        let changed = self.changed();
        let mut items = Vec::new();
        for (at, p) in self.cal.parts.iter().enumerate() {
            let task = p.kind == "VTODO";
            let Some(first) = start(p).filter(|_| task || p.kind == "VEVENT") else { continue };
            let rule = run(p);
            let here = match rule {
                Some(rule) => rule.falls_on(first.day, day) && !deleted(p).any(|d| d == day) && !changed.contains(&(p.get("UID").unwrap_or_default(), day)),
                None => first.day == day,
            };
            if !here {
                continue;
            }
            items.push(item(at, p, Some(first), ics::serial(day) - ics::serial(first.day), rule.is_some() || stands_for(p).is_some()));
        }
        items
    }

    /// Block `at` as shown on `day` (a repeating one's day, a task's own day): what the
    /// details page opens on.
    pub fn get(&self, at: usize, day: Day) -> Option<Item> {
        let p = self.cal.parts.get(at)?;
        let first = start(p);
        let by = match (run(p), first) {
            (Some(_), Some(f)) => ics::serial(day) - ics::serial(f.day),
            _ => 0,
        };
        Some(item(at, p, first, by, run(p).is_some() || stands_for(p).is_some()))
    }

    /// Block `at`'s `UID`: its name whatever moves round it (a block's place changes as
    /// others are deleted or split).
    pub fn uid(&self, at: usize) -> Option<String> {
        self.cal.parts.get(at)?.get("UID").map(String::from)
    }

    /// The block now named `uid` as shown on `day`: that day's own change when it has
    /// one, else the item itself (a run, a one-time item, a task with no day).
    pub fn find(&self, uid: &str, day: Day) -> Option<usize> {
        let ours = || self.cal.parts.iter().enumerate().filter(|(_, p)| p.get("UID") == Some(uid));
        ours().find(|(_, p)| stands_for(p) == Some(day)).or_else(|| ours().find(|(_, p)| stands_for(p).is_none())).map(|(at, _)| at)
    }

    /// The rest the details page shows of block `at` shown on `day`.
    pub fn page(&self, at: usize, day: Day) -> Page {
        let p = &self.cal.parts[at];
        let rule = match self.run_of(at, day) {
            Some((run_at, ..)) => self.cal.parts[run_at].get("RRULE"),
            None => p.get("RRULE"),
        };
        Page { notes: p.text("DESCRIPTION").unwrap_or_default(), rule: rule.map(str::to_string), key: if p.get("DTSTART").is_some() { "DTSTART" } else { "DUE" } }
    }

    /// What reminds you after minute `from` up to minute `to` (minutes since 1970 on this
    /// clock, `When::minutes`), ticked tasks left out. The days round `to` are looked at:
    /// from the day before (a reminder after its start) to a week on (one a week before).
    pub fn alarms(&self, from: i64, to: i64) -> Vec<Item> {
        let today = to.div_euclid(1440);
        let due = |i: &Item| !i.done && i.start.is_some_and(|s| i.remind.iter().any(|r| (from + 1..=to).contains(&(s.minutes() + r))));
        (today - 1..=today + 7).flat_map(|d| self.on(ics::day_of(d))).filter(due).collect()
    }

    /// The tasks today carries (his pick 14): unticked ones with no day, and unticked
    /// one-time ones from before today. A repeating task's missed day stays on its own
    /// day (his pick 19), as does one from another app's fancier repeat.
    pub fn loose(&self, today: Day) -> Vec<Item> {
        let late = |p: &Part, first: Option<When>| first.is_none_or(|w| w.day < today && p.get("RRULE").is_none() && stands_for(p).is_none());
        let carried = |(at, p): (usize, &Part)| {
            let first = start(p);
            (p.kind == "VTODO" && p.get("STATUS") != Some("COMPLETED") && late(p, first)).then(|| item(at, p, first, 0, false))
        };
        self.cal.parts.iter().enumerate().filter_map(carried).collect()
    }

    /// The days that hold something, for the month's dots.
    pub fn marks(&self) -> Marks {
        let changed = self.changed();
        let mut m = Marks::default();
        let items = || self.cal.parts.iter().filter(|p| p.kind == "VTODO" || p.kind == "VEVENT");
        // One repeating every day marks no day, nor do its one-day changes: on every day it
        // says nothing (his ask 2026-12-08, the badges: "right now every day has a badge").
        let daily: Vec<&str> = items().filter(|p| run(p).is_some_and(|r| matches!(r.freq, ics::Freq::Daily))).filter_map(|p| p.get("UID")).collect();
        for p in items().filter(|p| p.get("UID").is_none_or(|u| !daily.contains(&u))) {
            let Some(first) = start(p) else { continue };
            match run(p) {
                Some(rule) => {
                    let uid = p.get("UID").unwrap_or_default();
                    let out = deleted(p).chain(changed.iter().filter(|(u, _)| *u == uid).map(|(_, d)| *d)).collect();
                    m.runs.push((first.day, rule, out));
                }
                None => m.days.push(ics::serial(first.day)),
            }
        }
        m.days.sort_unstable();
        m.days.dedup();
        m
    }

    /// A new event or task with these lines; returns its block.
    pub fn add(&mut self, task: bool, set: &Set) -> usize {
        let kind = if task { "VTODO" } else { "VEVENT" };
        let mut p = Part { kind: kind.into(), lines: vec![format!("UID:{}", uid()), format!("DTSTAMP:{}", stamp())], parts: Vec::new() };
        apply(&mut p, set);
        self.cal.parts.push(p);
        self.cal.parts.len() - 1
    }

    /// Ticks a task shown on `day` done or not; one day of a repeating task alone.
    pub fn tick(&mut self, at: usize, day: Day, done: bool) {
        self.change(at, day, Scope::One, &[("STATUS", done.then(|| "COMPLETED".into())), ("COMPLETED", done.then(stamp))]);
    }

    /// A one-time copy of the item at block `at` on the day it shows (his pick: one copy
    /// on that day, even of a repeating one); returns its block.
    pub fn duplicate(&mut self, at: usize, day: Day) -> usize {
        let mut copy = moved(&self.cal.parts[at], day);
        for key in ["RRULE", "EXDATE", "RECURRENCE-ID"] {
            copy.set(key, None);
        }
        copy.set("UID", Some(uid().as_str()));
        copy.set("DTSTAMP", Some(stamp().as_str()));
        self.cal.parts.push(copy);
        self.cal.parts.len() - 1
    }

    /// The repeating run a shown item belongs to, the run's day it stands for,
    /// and the run's start.
    fn run_of(&self, at: usize, day: Day) -> Option<(usize, Day, When)> {
        let p = &self.cal.parts[at];
        let (run_at, day) = match stands_for(p) {
            Some(stood) => (self.cal.parts.iter().position(|q| q.get("UID") == p.get("UID") && run(q).is_some())?, stood),
            None => (run(p).map(|_| at)?, day),
        };
        Some((run_at, day, start(&self.cal.parts[run_at])?))
    }

    /// Changes the item at block `at` shown on `day`; one day of a repeating run
    /// by `scope`. Times in `set` are that day's. Returns the block standing for `day`
    /// after it (a one-day change made, a run split off, one-day changes dropped: the
    /// details page goes on with it, each change saved at once).
    pub fn change(&mut self, at: usize, day: Day, scope: Scope, set: &Set) -> usize {
        let old = self.uid(at);
        let new = self.edit(at, day, scope, set);
        new.or(old).and_then(|uid| self.find(&uid, day)).unwrap_or(at)
    }

    /// `change`'s work; the new run's `UID` when it split one.
    fn edit(&mut self, at: usize, day: Day, scope: Scope, set: &Set) -> Option<String> {
        let Some((run_at, day, first)) = self.run_of(at, day) else {
            apply(&mut self.cal.parts[at], set);
            return None;
        };
        if scope == Scope::One {
            if at != run_at {
                apply(&mut self.cal.parts[at], set);
                return None;
            }
            let mut one = moved(&self.cal.parts[run_at], day);
            one.set("RRULE", None);
            one.set("EXDATE", None);
            let id = When { day, ..first };
            one.set(&id.key("RECURRENCE-ID"), Some(id.text().as_str()));
            apply(&mut one, set);
            self.cal.parts.push(one);
            return None;
        }
        // "This and all after it" from the first day is all of them.
        let split = scope == Scope::After && day > first.day;
        let old = self.cal.parts[run_at].get("UID").unwrap_or_default().to_string();
        let new = if split { uid() } else { old.clone() };
        // The run's one-day changes it covers keep their own times (the shown one
        // takes the change whole) and go with the new run; its repeat is the run's, not
        // theirs. Its repeat taken off, they go: no run is left for them to change.
        let covered = |q: &Part| q.get("UID") == Some(old.as_str()) && stands_for(q).is_some_and(|d| scope == Scope::All || d >= day);
        let off = set.iter().any(|(key, to)| *key == "RRULE" && to.is_none());
        if off {
            self.cal.parts.retain(|q| !covered(q));
        }
        // The run's place once they've gone.
        let run_at = self.cal.parts.iter().position(|q| q.get("UID") == Some(old.as_str()) && run(q).is_some())?;
        for (i, q) in self.cal.parts.iter_mut().enumerate() {
            if !off && covered(q) {
                for (key, to) in set.iter().filter(|(key, _)| *key != "RRULE" && (i == at || !TIMES.contains(&ics::name(key)))) {
                    put(q, key, to.as_deref());
                }
                q.set("UID", Some(new.as_str()));
            }
        }
        if split {
            let mut rest = moved(&self.cal.parts[run_at], day);
            rest.set("UID", Some(new.as_str()));
            end_run(&mut self.cal.parts[run_at], day);
            apply(&mut rest, set);
            self.cal.parts.push(rest);
            return Some(new);
        }
        // All of them: the run keeps its own first day, moved as far as `day` moved.
        let by = ics::serial(first.day) - ics::serial(day);
        let set: Vec<_> = set
            .iter()
            .map(|(key, to)| match to.as_deref().and_then(ics::when).filter(|_| TIMES.contains(&ics::name(key))) {
                Some(w) => (*key, Some(When { day: ics::plus(w.day, by), ..w }.text())),
                None => (*key, to.clone()),
            })
            .collect();
        apply(&mut self.cal.parts[run_at], &set);
        None
    }

    /// Deletes the item at block `at` shown on `day`; one day of a repeating run
    /// by `scope`.
    pub fn delete(&mut self, at: usize, day: Day, scope: Scope) {
        let Some((run_at, day, first)) = self.run_of(at, day) else {
            self.cal.parts.remove(at);
            return;
        };
        let uid = self.cal.parts[run_at].get("UID").unwrap_or_default().to_string();
        let ours = |q: &Part| q.get("UID") == Some(uid.as_str());
        match scope {
            Scope::One => {
                let gone = When { day, ..first };
                self.cal.parts[run_at].lines.push(format!("{}:{}", gone.key("EXDATE"), gone.text()));
                if at != run_at {
                    self.cal.parts.remove(at);
                }
            }
            Scope::After if day > first.day => {
                end_run(&mut self.cal.parts[run_at], day);
                self.cal.parts.retain(|q| !ours(q) || stands_for(q).is_none_or(|d| d < day));
            }
            _ => self.cal.parts.retain(|q| !ours(q)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh file path for one test.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mp-calendar-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.ics"));
        let _ = fs::remove_file(&path);
        path
    }

    fn lines(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, Option<String>)> {
        pairs.iter().map(|&(k, v)| (k, Some(v.to_string()))).collect()
    }

    /// November 2026's day `d`.
    fn nov(d: u32) -> Day {
        (2026, 10, d)
    }

    /// What a day shows: (name, start minute).
    fn shows(s: &Store, day: Day) -> Vec<(String, Option<u32>)> {
        s.on(day).into_iter().map(|i| (i.name, i.start.and_then(|s| s.min))).collect()
    }

    fn one(name: &str, min: u32) -> Vec<(String, Option<u32>)> {
        vec![(name.to_string(), Some(min))]
    }

    /// A daily 9 AM walk from Monday 23 November 2026.
    fn walk(name: &str) -> Store {
        let mut s = Store::load(temp(name));
        s.add(false, &lines(&[("SUMMARY", "Walk"), ("DTSTART", "20261123T090000"), ("DTEND", "20261123T093000"), ("RRULE", "FREQ=DAILY")]));
        s
    }

    fn at(s: &Store, day: Day) -> usize {
        s.on(day)[0].at
    }

    #[test]
    fn three_choices_keep_hand_changes() {
        let mut s = walk("walk");
        assert_eq!(shows(&s, nov(22)), []);
        assert_eq!(shows(&s, nov(23)), one("Walk", 540));
        // Just Friday to 10 AM.
        s.change(at(&s, nov(27)), nov(27), Scope::One, &lines(&[("DTSTART", "20261127T100000"), ("DTEND", "20261127T103000")]));
        assert_eq!(shows(&s, nov(27)), one("Walk", 600));
        assert_eq!(shows(&s, nov(26)), one("Walk", 540));
        // Tuesday on to 8 AM: Friday keeps 10 AM.
        s.change(at(&s, nov(24)), nov(24), Scope::After, &lines(&[("DTSTART", "20261124T080000"), ("DTEND", "20261124T083000")]));
        let week: Vec<_> = (23..=28).map(|d| shows(&s, nov(d))).collect();
        assert_eq!(week, [one("Walk", 540), one("Walk", 480), one("Walk", 480), one("Walk", 480), one("Walk", 600), one("Walk", 480)]);
        // All of the new run, from Wednesday: 7 AM and a new name; Friday takes the name, keeps its time.
        s.change(at(&s, nov(25)), nov(25), Scope::All, &lines(&[("SUMMARY", "Run"), ("DTSTART", "20261125T070000"), ("DTEND", "20261125T073000")]));
        let week: Vec<_> = (23..=28).map(|d| shows(&s, nov(d))).collect();
        assert_eq!(week, [one("Walk", 540), one("Run", 420), one("Run", 420), one("Run", 420), one("Run", 600), one("Run", 420)]);
        assert_eq!(s.on(nov(28))[0].end.and_then(|w| w.min), Some(450));
        // Saved and read back the same; the saved file comes back byte for byte.
        s.save().unwrap();
        let again = Store::load(s.path.clone());
        assert_eq!((23..=28).map(|d| again.on(nov(d))).collect::<Vec<_>>(), (23..=28).map(|d| s.on(nov(d))).collect::<Vec<_>>());
        let text = fs::read_to_string(&s.path).unwrap();
        assert_eq!(ics::write(&ics::parse(&text).unwrap()), text);
    }

    #[test]
    fn deletes() {
        let mut s = walk("deletes");
        s.delete(at(&s, nov(25)), nov(25), Scope::One);
        assert_eq!((shows(&s, nov(25)), shows(&s, nov(26))), (vec![], one("Walk", 540)));
        // A day changed by hand, then deleted: its own block goes too.
        s.change(at(&s, nov(27)), nov(27), Scope::One, &lines(&[("DTSTART", "20261127T100000")]));
        assert_eq!(s.cal.parts.len(), 2);
        s.delete(at(&s, nov(27)), nov(27), Scope::One);
        assert_eq!((shows(&s, nov(27)), s.cal.parts.len()), (vec![], 1));
        // Saturday on.
        s.change(at(&s, nov(30)), nov(30), Scope::One, &lines(&[("DTSTART", "20261130T100000")]));
        s.delete(at(&s, nov(28)), nov(28), Scope::After);
        assert_eq!([26, 28, 29, 30].map(|d| shows(&s, nov(d)).len()), [1, 0, 0, 0]);
        assert_eq!(s.cal.parts.len(), 1);
        // All of them.
        s.change(at(&s, nov(24)), nov(24), Scope::One, &lines(&[("SUMMARY", "Short walk")]));
        s.delete(at(&s, nov(23)), nov(23), Scope::All);
        assert!(s.cal.parts.is_empty());
    }

    #[test]
    fn a_repeating_task_is_ticked_one_day() {
        let mut s = Store::load(temp("task"));
        let day = When { day: nov(23), min: None };
        s.add(true, &[("SUMMARY", Some("Water plants".into())), (day.key("DTSTART").as_str(), Some(day.text())), ("RRULE", Some("FREQ=DAILY".into()))]);
        s.change(at(&s, nov(24)), nov(24), Scope::One, &lines(&[("STATUS", "COMPLETED")]));
        let done = |d| s.on(nov(d)).iter().map(|i| (i.task, i.done, i.start.and_then(|s| s.min))).collect::<Vec<_>>();
        assert_eq!([done(23), done(24), done(25)], [[(true, false, None)], [(true, true, None)], [(true, false, None)]]);
        assert!(ics::write(&s.cal).contains("DTSTART;VALUE=DATE:20261123\r\n"));
        assert!(ics::write(&s.cal).contains("RECURRENCE-ID;VALUE=DATE:20261124\r\n"));
    }

    #[test]
    fn today_carries_loose_and_late_tasks() {
        let mut s = Store::load(temp("loose"));
        s.add(true, &lines(&[("SUMMARY", "Someday")]));
        let late = s.add(true, &lines(&[("SUMMARY", "Late"), ("DUE;VALUE=DATE", "20261120")]));
        s.add(true, &lines(&[("SUMMARY", "Today"), ("DUE;VALUE=DATE", "20261124")]));
        let done = s.add(true, &lines(&[("SUMMARY", "Done late"), ("DUE;VALUE=DATE", "20261119")]));
        s.tick(done, nov(19), true);
        // A repeating task's missed days stay on their own days.
        s.add(true, &lines(&[("SUMMARY", "Daily"), ("DUE;VALUE=DATE", "20261101"), ("RRULE", "FREQ=DAILY")]));
        let carried = |s: &Store| s.loose(nov(24)).into_iter().map(|i| (i.name, i.start.map(|w| w.day))).collect::<Vec<_>>();
        assert_eq!(carried(&s), [("Someday".to_string(), None), ("Late".to_string(), Some(nov(20)))]);
        s.tick(late, nov(20), true);
        assert_eq!(carried(&s), [("Someday".to_string(), None)]);
        // Unticked again: back, its done time gone.
        s.tick(late, nov(20), false);
        assert_eq!(carried(&s).len(), 2);
        assert_eq!(s.cal.parts[late].get("COMPLETED"), None);
    }

    #[test]
    fn the_month_marks_busy_days_but_not_every_day_ones() {
        let mut s = walk("marks");
        s.add(true, &lines(&[("SUMMARY", "Post"), ("DUE;VALUE=DATE", "20261119")]));
        // Friday's every-day walk moved by hand to Saturday: still the walk, so unmarked.
        s.change(at(&s, nov(27)), nov(27), Scope::One, &lines(&[("DTSTART", "20261121T100000")]));
        s.add(false, &lines(&[("SUMMARY", "Swim"), ("DTSTART", "20261124T080000"), ("RRULE", "FREQ=WEEKLY")]));
        let m = s.marks();
        assert_eq!([19, 20, 21, 24, 27, 30].map(|d| m.has(nov(d))), [true, false, false, true, false, false]);
        // The same as asking each day for what it holds, the walk left out.
        assert!((1..=30).map(nov).chain((1..=31).map(|d| (2026, 11, d))).all(|d| m.has(d) == s.on(d).iter().any(|i| i.name != "Walk")));
    }

    #[test]
    fn reminders_are_written_and_found() {
        let mut s = walk("remind");
        let walk = at(&s, nov(23));
        s.change(walk, nov(23), Scope::All, &[("VALARM", Some("-PT10M".into()))]);
        assert_eq!(s.on(nov(25))[0].remind, [-10]);
        // A task with only a due time counts from it, as the standard asks.
        let task = s.add(true, &lines(&[("SUMMARY", "Post"), ("DUE", "20261124T120000")]));
        s.change(task, nov(24), Scope::One, &[("VALARM", Some("-PT1H".into()))]);
        assert!(ics::write(&s.cal).contains("TRIGGER;RELATED=END:-PT1H\r\n"));
        let m = |d, min| ics::serial(nov(d)) * 1440 + min;
        let names = |from, to| s.alarms(from, to).into_iter().map(|i| i.name).collect::<Vec<_>>();
        assert_eq!(names(m(24, 529), m(24, 530)), ["Walk"]);
        assert!(names(m(24, 530), m(24, 531)).is_empty());
        assert_eq!(names(m(24, 659), m(24, 660)), ["Post"]);
        s.change(walk, nov(23), Scope::All, &[("VALARM", None)]);
        assert!(s.on(nov(25))[0].remind.is_empty());
    }

    #[test]
    fn a_repeat_taken_off_takes_its_one_day_changes() {
        let mut s = walk("off");
        s.change(at(&s, nov(27)), nov(27), Scope::One, &lines(&[("DTSTART", "20261127T100000")]));
        s.change(at(&s, nov(25)), nov(25), Scope::After, &[("RRULE", None)]);
        let week: Vec<_> = (23..=28).map(|d| shows(&s, nov(d))).collect();
        assert_eq!(week, [one("Walk", 540), one("Walk", 540), one("Walk", 540), vec![], vec![], vec![]]);
        s.change(at(&s, nov(23)), nov(23), Scope::All, &[("RRULE", None)]);
        assert_eq!((23..=28).map(|d| shows(&s, nov(d)).len()).collect::<Vec<_>>(), [1, 0, 1, 0, 0, 0]);
    }

    #[test]
    fn a_copy_is_one_time_on_its_day() {
        let mut s = walk("copy");
        let copy = s.duplicate(at(&s, nov(25)), nov(25));
        assert_eq!(shows(&s, nov(25)), [one("Walk", 540), one("Walk", 540)].concat());
        assert_eq!(shows(&s, nov(26)), one("Walk", 540));
        assert_ne!(s.cal.parts[copy].get("UID"), s.cal.parts[0].get("UID"));
        assert_eq!(s.cal.parts[copy].get("RRULE"), None);
    }

    /// Shaped as Google Calendar exports, made by hand (no Google account here).
    const GOOGLE: &str = "BEGIN:VCALENDAR\r\nPRODID:-//Google Inc//Google Calendar 70.9054//EN\r\nVERSION:2.0\r\nCALSCALE:GREGORIAN\r\nMETHOD:PUBLISH\r\nX-WR-CALNAME:Home\r\nX-WR-TIMEZONE:America/New_York\r\nBEGIN:VTIMEZONE\r\nTZID:America/New_York\r\nX-LIC-LOCATION:America/New_York\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nTZNAME:EDT\r\nDTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nTZNAME:EST\r\nDTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nDTSTART;TZID=America/New_York:20261103T090000\r\nDTEND;TZID=America/New_York:20261103T100000\r\nRRULE:FREQ=WEEKLY;BYDAY=TU\r\nDTSTAMP:20261121T220000Z\r\nUID:7kq2@google.com\r\nCREATED:20261101T120000Z\r\nDESCRIPTION:Bring the notes\\, and the laptop\r\nLAST-MODIFIED:20261101T120000Z\r\nLOCATION:\r\nSEQUENCE:0\r\nSTATUS:CONFIRMED\r\nSUMMARY:Team call\r\nTRANSP:OPAQUE\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:This is an event reminder\r\nTRIGGER:-P0DT0H10M0S\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261126\r\nDTEND;VALUE=DATE:20261127\r\nDTSTAMP:20261121T220000Z\r\nUID:thanks@google.com\r\nSUMMARY:Thanksgiving\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261110T150000Z\r\nDTEND:20261110T160000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=2TU\r\nDTSTAMP:20261121T220000Z\r\nUID:club@google.com\r\nSUMMARY:Book club\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn another_apps_file_opens_and_keeps_its_lines() {
        let path = temp("google");
        fs::write(&path, GOOGLE).unwrap();
        let mut s = Store::load(path.clone());
        assert!(!s.read_only);
        assert_eq!(ics::write(&s.cal), GOOGLE);
        let names = |d| s.on(nov(d)).into_iter().map(|i| i.name).collect::<Vec<_>>();
        // A place-tagged time read as here; Tuesdays only.
        assert_eq!(shows(&s, nov(3)), one("Team call", 540));
        assert_eq!([4, 17, 24].map(|d| names(d).contains(&"Team call".to_string())), [false, true, true]);
        // A repeat fancier than ours: its first day only (world time 15:00, so the 10th here).
        assert_eq!(names(10), ["Team call", "Book club"]);
        assert!(!names(17).contains(&"Book club".to_string()));
        assert!(!s.on((2026, 11, 8)).iter().any(|i| i.name == "Book club"), "nor the 2nd Tuesday after");
        assert_eq!(s.on(nov(26)).iter().map(|i| (i.name.as_str(), i.start.and_then(|s| s.min))).collect::<Vec<_>>(), [("Thanksgiving", None)]);
        // A change keeps every other line of the file as it was.
        s.change(at(&s, nov(26)), nov(26), Scope::One, &lines(&[("SUMMARY", "Thanksgiving dinner")]));
        s.save().unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        for line in GOOGLE.split("\r\n").filter(|l| *l != "SUMMARY:Thanksgiving") {
            assert!(saved.contains(&format!("{line}\r\n")) || line.is_empty(), "{line}");
        }
        assert!(saved.contains("SUMMARY:Thanksgiving dinner\r\n"));
    }

    #[test]
    fn an_unreadable_file_is_left_alone() {
        for (name, bytes) in [("bytes", &[0xff, 0xfe, b'x'][..]), ("words", &b"hello"[..])] {
            let path = temp(name);
            fs::write(&path, bytes).unwrap();
            let mut s = Store::load(path.clone());
            assert!(s.read_only);
            s.add(false, &lines(&[("SUMMARY", "Lost?")]));
            assert!(s.save().is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn reads_again_when_another_app_changed_it() {
        let mut s = walk("fresh");
        s.save().unwrap();
        s.fresh();
        assert_eq!(shows(&s, nov(23)), one("Walk", 540));
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&s.path, EMPTY).unwrap();
        s.fresh();
        assert_eq!(shows(&s, nov(23)), []);
    }

    /// Audit 2026-11-24: a change while the panel shows (no re-read) never saves over
    /// what another app wrote meanwhile.
    #[test]
    fn never_saves_over_another_apps_change() {
        let mut s = walk("theirs");
        s.save().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&s.path, EMPTY).unwrap();
        s.add(true, &lines(&[("SUMMARY", "Mine")]));
        assert!(s.save().is_err());
        assert_eq!(fs::read_to_string(&s.path).unwrap(), EMPTY);
    }
}
