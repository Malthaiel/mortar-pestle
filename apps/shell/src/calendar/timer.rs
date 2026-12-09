//! The left panel's timer (Calendar Timer plan, steps 1-2; his picks 2026-12-08): one at a
//! time, shown on the clock beside the month (`face.rs`). A Pomodoro (25 minutes' focus,
//! 5 of break, 15 after every fourth focus, round until stopped), a countdown of 5 to 60
//! minutes, a count up, or an event's, counting down to its end (no pause: the end is
//! fixed). A new start replaces the one running. Its times are the world's (milliseconds
//! since 1970), so a pause, a shell restart or the PC asleep loses nothing; it is saved
//! on each change (`~/.local/state/mp-shell/timer`, a `key value` line each) and read as
//! the shell starts. An end is a desktop notice only, no sound (`notices::post`); one
//! missed by more than 2 minutes (the shell down, the PC asleep) passes quietly, the
//! reminders' rule (`mod.rs` `due`), and a Pomodoro walks on through the phases it missed
//! to the one running now. It only reads the calendar, never writes to it.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::Subscription;

use super::ics::{self, Day};
use super::store::Store;

/// The countdowns the clock's menu offers: minutes, and its row's name.
pub const LENGTHS: [(u32, &str); 6] = [(5, "5 Minutes"), (10, "10 Minutes"), (15, "15 Minutes"), (25, "25 Minutes"), (45, "45 Minutes"), (60, "60 Minutes")];
/// A Pomodoro's round, minutes: focus and break by turns, the fourth break long.
const PHASES: [i64; 8] = [25, 5, 25, 5, 25, 5, 25, 15];
const MINUTE: i64 = 60_000;
/// An end found later than this passes quietly.
const MISSED: i64 = 2 * MINUTE;

/// What runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Pomodoro,
    /// Minutes.
    Countdown(u32),
    Up,
    /// To an event's end.
    Event,
}

/// A run's time, ms: counting down, its end (going) or the time left (paused); counting
/// up, its start (going) or the time gone (paused).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock {
    Going(i64),
    Held(i64),
}

/// The calendar item a run times (pick 18: its row wears the timer's picture): its block,
/// the day it shows on, its name and its `UID`. Its block moves when items before it come
/// or go and its name can change, so `Timer::follow` finds it again by `UID` after each
/// change (an item with none: by block and name), and the row picture matches all three.
#[derive(Clone, Debug, PartialEq)]
pub struct Timed {
    pub at: usize,
    pub day: Day,
    pub name: String,
    pub uid: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub kind: Kind,
    pub clock: Clock,
    /// A Pomodoro's place in its round (`PHASES`): the odd ones are breaks.
    pub phase: usize,
    pub timed: Option<Timed>,
}

impl Run {
    /// Ms left at `now`; counting up, ms gone.
    pub fn left(&self, now: i64) -> i64 {
        match (self.kind, self.clock) {
            (Kind::Up, Clock::Going(start)) => now - start,
            (_, Clock::Going(end)) => end - now,
            (_, Clock::Held(ms)) => ms,
        }
    }

    pub fn paused(&self) -> bool {
        matches!(self.clock, Clock::Held(_))
    }

    /// A Pomodoro's break: the clock's edge melts round (pick 9).
    pub fn resting(&self) -> bool {
        self.kind == Kind::Pomodoro && self.phase % 2 == 1
    }
}

impl Timed {
    /// Whether it is the item at `at`, showing on `day`, named `name`.
    pub fn is(&self, at: usize, day: Day, name: &str) -> bool {
        self.at == at && self.day == day && self.name == name
    }
}

/// A kind's whole time, ms (counting up or an event's: none).
pub fn length(kind: Kind) -> i64 {
    match kind {
        Kind::Pomodoro => PHASES[0] * MINUTE,
        Kind::Countdown(m) => m as i64 * MINUTE,
        Kind::Up | Kind::Event => 0,
    }
}

/// The world's time now, ms since 1970.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// `min` on `day` of this place's clock as the world's time: `now` moved on by the
/// clock's difference (no local-to-world reader exists; `minutes_now`'s way).
/// shortcut: an end across a clock change is off by the hour it moves; read the zone's
/// offset at the end itself if a timer over that night matters.
pub fn world(day: Day, min: u32, now: i64) -> i64 {
    let secs = now.div_euclid(1000);
    let here = crate::clock::at(secs);
    let local = |d: Day, m: i64| ics::serial(d) * 86_400 + m * 60;
    let shown = local(here.date(), here.minute() as i64) + here.0.tm_sec as i64;
    (secs + local(day, min as i64) - shown) * 1000
}

pub struct Timer {
    pub run: Option<Run>,
    /// What a click on the idle clock or a task's Start Timer starts: the kind last
    /// started (Pomodoro the first time; never an event's).
    pub last: Kind,
    path: PathBuf,
}

impl Timer {
    /// The saved timer, as the shell starts.
    pub fn load() -> Self {
        Self::read(crate::apps::state("timer"))
    }

    pub(super) fn read(path: PathBuf) -> Self {
        let file = std::fs::read_to_string(&path).unwrap_or_default();
        let (mut last, mut kind, mut clock, mut phase, mut timed) = (Kind::Pomodoro, None, None, 0, None);
        for (key, value) in file.lines().filter_map(|l| l.split_once(' ')) {
            match key {
                "last" => last = parse(value).filter(|k| *k != Kind::Event).unwrap_or(last),
                "kind" => kind = parse(value),
                "going" => clock = value.parse().ok().map(Clock::Going),
                "held" => clock = value.parse().ok().map(Clock::Held),
                "phase" => phase = value.parse::<usize>().unwrap_or(0) % PHASES.len(),
                "timed" => timed = item(value),
                _ => {}
            }
        }
        let run = kind.zip(clock).map(|(kind, clock)| Run { kind, clock, phase, timed });
        Self { run, last, path }
    }

    fn save(&self) {
        let mut text = format!("last {}\n", word(self.last));
        if let Some(r) = &self.run {
            let (way, ms) = match r.clock {
                Clock::Going(ms) => ("going", ms),
                Clock::Held(ms) => ("held", ms),
            };
            text += &format!("kind {}\n{way} {ms}\nphase {}\n", word(r.kind), r.phase);
            if let Some(t) = &r.timed {
                let uid = if t.uid.is_empty() { "-" } else { &t.uid };
                text += &format!("timed {} {} {} {} {uid} {}\n", t.at, t.day.0, t.day.1, t.day.2, t.name.replace('\n', " "));
            }
        }
        crate::apps::save(&self.path, text);
    }

    /// `kind` started at `now`, timing `timed` (a task's) or nothing.
    pub fn start(&mut self, kind: Kind, timed: Option<Timed>, now: i64) {
        self.last = kind;
        let clock = Clock::Going(if kind == Kind::Up { now } else { now + length(kind) });
        self.run = Some(Run { kind, clock, phase: 0, timed });
        self.save();
    }

    /// An event's, counting down to its `end` (started late, only the time left).
    pub fn start_event(&mut self, timed: Timed, end: i64) {
        self.run = Some(Run { kind: Kind::Event, clock: Clock::Going(end), phase: 0, timed: Some(timed) });
        self.save();
    }

    /// A click on the clock: the last kind starts when none runs; else it pauses or goes
    /// on. An event's has no pause (its end is fixed): a click stops it (his pick
    /// 2026-12-08: a click on the clock never does nothing).
    pub fn click(&mut self, now: i64) {
        let Some(r) = &mut self.run else { return self.start(self.last, None, now) };
        if r.kind == Kind::Event {
            return self.stop();
        }
        r.clock = match r.clock {
            Clock::Going(_) => Clock::Held(r.left(now)),
            Clock::Held(ms) if r.kind == Kind::Up => Clock::Going(now - ms),
            Clock::Held(ms) => Clock::Going(now + ms),
        };
        self.save();
    }

    pub fn stop(&mut self) {
        if self.run.take().is_some() {
            self.save();
        }
    }

    /// The timed item found again after the calendar changed (his ask 2026-12-08: a
    /// deleted event's timer kept running): its new block and name; gone from its day
    /// (deleted, that one day of a run deleted), the timer stops.
    pub fn follow(&mut self, store: &Store) {
        let Some(t) = self.run.as_mut().and_then(|r| r.timed.as_mut()) else { return };
        let day = t.day;
        let at = if t.uid.is_empty() { Some(t.at) } else { store.find(&t.uid, day) };
        // A task with no day shows on every day; anything else must show on its day.
        let shown = at.and_then(|at| store.get(at, day)).filter(|i| (!t.uid.is_empty() || i.name == t.name) && (i.start.is_none() || store.on(day).iter().any(|o| o.at == i.at)));
        match shown {
            None => self.stop(),
            Some(i) if (i.at, &i.name) != (t.at, &t.name) => {
                (t.at, t.name) = (i.at, i.name);
                self.save();
            }
            Some(_) => {}
        }
    }

    /// The ends passed by `now`: a Pomodoro's next phase, else the run's end. What to
    /// tell (title, words), nothing for an end found more than 2 minutes late.
    pub fn step(&mut self, now: i64) -> Vec<(String, String)> {
        let mut told = Vec::new();
        let before = self.run.clone();
        while let Some(r) = &mut self.run
            && r.kind != Kind::Up
            && let Clock::Going(end) = r.clock
            && end <= now
        {
            let tell = now - end <= MISSED;
            let name = r.timed.as_ref().map(|t| t.name.clone());
            let news = match r.kind {
                Kind::Pomodoro => {
                    let focus = r.phase % 2 == 0;
                    r.phase = (r.phase + 1) % PHASES.len();
                    r.clock = Clock::Going(end + PHASES[r.phase] * MINUTE);
                    if focus { (name.map_or("Focus done".into(), |n| format!("Focus done: {n}")), format!("{} minute break", PHASES[r.phase])) } else { ("Break done".into(), "Back to focus".into()) }
                }
                Kind::Countdown(m) => {
                    self.run = None;
                    ("Countdown done".into(), name.unwrap_or_else(|| format!("{m} minutes")))
                }
                // An event's (counting up has no end).
                _ => {
                    self.run = None;
                    (format!("{} is over", name.unwrap_or_default()), "Timer stopped".into())
                }
            };
            if tell {
                told.push(news);
            }
        }
        if self.run != before {
            self.save();
        }
        told
    }

    /// The next end, while one is coming (a run counting down, going).
    pub fn next_end(&self) -> Option<i64> {
        match self.run.as_ref()? {
            Run { kind: Kind::Up, .. } | Run { clock: Clock::Held(_), .. } => None,
            Run { clock: Clock::Going(end), .. } => Some(*end),
        }
    }

    /// Fires at the next end: a thread asleep until then, none while no end is coming.
    /// A sleeping PC stops that thread's clock, so the shell's minute tick steps the
    /// timer too (`main.rs` `Message::Tick`).
    pub fn wait(&self) -> Subscription<()> {
        self.next_end().map_or_else(Subscription::none, |end| {
            Subscription::run_with(end, |&end| {
                crate::listener(move |mut tx| {
                    let ms = end - now();
                    if ms > 0 {
                        std::thread::sleep(Duration::from_millis(ms as u64));
                    }
                    let _ = tx.try_send(());
                })
            })
        })
    }
}

fn word(kind: Kind) -> String {
    match kind {
        Kind::Pomodoro => "pomodoro".into(),
        Kind::Countdown(m) => format!("countdown {m}"),
        Kind::Up => "up".into(),
        Kind::Event => "event".into(),
    }
}

fn parse(s: &str) -> Option<Kind> {
    match s.split_once(' ') {
        Some(("countdown", m)) => m.parse().ok().map(Kind::Countdown),
        _ => [Kind::Pomodoro, Kind::Up, Kind::Event].into_iter().find(|k| word(*k) == s),
    }
}

/// A saved `timed` line: block, year, month, day, then the name.
fn item(s: &str) -> Option<Timed> {
    let mut parts = s.splitn(6, ' ');
    let mut number = || parts.next()?.parse::<i64>().ok();
    let (at, year, month, day) = (number()?, number()?, number()?, number()?);
    let uid = parts.next().filter(|u| *u != "-").unwrap_or_default().to_string();
    Some(Timed { at: at as usize, day: (year as i32, month as u32, day as u32), uid, name: parts.next()?.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> Timer {
        let path = std::env::temp_dir().join(format!("mp-timer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Timer::read(path)
    }

    const T0: i64 = 1_765_000_000_000;

    #[test]
    fn a_pomodoro_rounds_focus_and_break_the_fourth_break_long() {
        let mut t = fresh("round");
        t.start(Kind::Pomodoro, None, T0);
        let mut at = T0;
        let mut breaks = Vec::new();
        for _ in 0..9 {
            at = t.next_end().unwrap();
            let told = t.step(at);
            assert_eq!(told.len(), 1);
            if told[0].0.starts_with("Focus") {
                breaks.push(told[0].1.clone());
            }
        }
        assert_eq!(breaks, ["5 minute break", "5 minute break", "5 minute break", "15 minute break", "5 minute break"]);
        // Nine ends: the whole round (130 minutes), then the next focus.
        assert_eq!(at - T0, (25 + 5 + 25 + 5 + 25 + 5 + 25 + 15 + 25) * MINUTE);
        assert!(t.run.as_ref().unwrap().resting());
    }

    #[test]
    fn a_pause_keeps_the_time_left_and_counting_up_keeps_its_count() {
        let mut t = fresh("pause");
        t.start(Kind::Countdown(10), None, T0);
        t.click(T0 + 3 * MINUTE);
        assert!(t.next_end().is_none() && t.run.as_ref().unwrap().paused());
        // Away an hour: nothing ends, the 7 minutes still left.
        assert!(t.step(T0 + 63 * MINUTE).is_empty());
        t.click(T0 + 63 * MINUTE);
        assert_eq!(t.next_end(), Some(T0 + 70 * MINUTE));
        t.start(Kind::Up, None, T0);
        t.click(T0 + MINUTE);
        t.click(T0 + 5 * MINUTE);
        assert_eq!(t.run.as_ref().unwrap().left(T0 + 6 * MINUTE), 2 * MINUTE);
        assert_eq!(t.last, Kind::Up);
    }

    #[test]
    fn an_event_counts_to_its_end_started_late_or_early_and_a_click_stops_it() {
        let mut t = fresh("event");
        let timed = Timed { at: 3, day: (2026, 11, 8), name: "Gym".into(), uid: "gym@test".into() };
        // Started 20 minutes into an hour-long event: 40 left; early, all of it and more.
        for (start, left) in [(T0 + 20 * MINUTE, 40), (T0 - 10 * MINUTE, 70)] {
            t.start_event(timed.clone(), T0 + 60 * MINUTE);
            assert_eq!(t.run.as_ref().unwrap().left(start), left * MINUTE);
        }
        t.click(T0);
        assert!(t.run.is_none(), "a click stops an event's, which has no pause");
        t.start_event(timed, T0 + 60 * MINUTE);
        assert_eq!(t.step(T0 + 60 * MINUTE), [("Gym is over".to_string(), "Timer stopped".to_string())]);
        assert!(t.run.is_none());
        assert_eq!(t.last, Kind::Pomodoro, "an event's is never the last kind");
    }

    #[test]
    fn the_timed_item_is_followed_and_its_delete_stops_the_timer() {
        let path = std::env::temp_dir().join(format!("mp-timer-store-{}.ics", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut s = Store::load(path.clone());
        let day = (2026, 11, 8);
        let event = |name: &str| [("SUMMARY", Some(name.to_string())), ("DTSTART", Some("20261208T090000".into())), ("DTEND", Some("20261208T100000".into()))];
        s.add(false, &event("First"));
        let at = s.add(false, &event("Gym"));
        let mut t = fresh("follow");
        t.start_event(Timed { at, day, name: "Gym".into(), uid: s.uid(at).unwrap() }, T0 + 60 * MINUTE);
        // The item before it deleted: the timer follows Gym to its new block.
        s.delete(at - 1, day, super::super::store::Scope::One);
        t.follow(&s);
        assert_eq!(t.run.as_ref().and_then(|r| r.timed.as_ref()).map(|t| t.at), Some(at - 1));
        assert_eq!(Timer::read(t.path.clone()).run, t.run, "followed, saved");
        // Gym itself deleted: the timer stops.
        s.delete(at - 1, day, super::super::store::Scope::One);
        t.follow(&s);
        assert!(t.run.is_none());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&t.path);
    }

    #[test]
    fn the_saved_file_reads_back_as_it_was() {
        let mut t = fresh("file");
        t.start(Kind::Countdown(45), Some(Timed { at: 12, day: (2026, 0, 31), name: "Read chapter 3".into(), uid: "read@test".into() }), T0);
        t.click(T0 + 1000);
        let back = Timer::read(t.path.clone());
        assert_eq!((back.run, back.last), (t.run.clone(), t.last));
        t.start(Kind::Pomodoro, None, T0);
        t.step(T0 + 25 * MINUTE);
        let back = Timer::read(t.path.clone());
        assert_eq!((back.run, back.last), (t.run, Kind::Pomodoro));
        let _ = std::fs::remove_file(&t.path);
    }

    #[test]
    fn ends_missed_while_away_pass_quietly() {
        // Back 3 hours after a Pomodoro started: its phases walked on quietly to the one
        // running now (a round is 130 minutes; the 2nd round's second focus, 160 to 185).
        let mut t = fresh("away");
        t.start(Kind::Pomodoro, None, T0);
        assert!(t.step(T0 + 180 * MINUTE).is_empty());
        let r = t.run.as_ref().unwrap();
        assert_eq!((r.phase, r.left(T0 + 180 * MINUTE)), (2, 5 * MINUTE));
        // A countdown ended an hour ago: gone, untold; 1 minute late: told.
        t.start(Kind::Countdown(5), None, T0);
        assert!(t.step(T0 + 65 * MINUTE).is_empty() && t.run.is_none());
        t.start(Kind::Countdown(5), None, T0);
        assert_eq!(t.step(T0 + 6 * MINUTE).len(), 1);
    }

    #[test]
    fn a_local_time_reads_as_the_worlds() {
        let now = now();
        let here = crate::clock::at(now / 1000);
        let in_an_hour = world(here.date(), here.minute() + 60, now);
        assert_eq!(in_an_hour - (now - now % 1000 - here.0.tm_sec as i64 * 1000), 60 * MINUTE);
    }
}
