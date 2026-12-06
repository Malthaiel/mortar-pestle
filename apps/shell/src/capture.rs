//! What the screen capture runs (Left Strip Return plan step 5; the process side is
//! `record.rs`, the side panel's box `recorder.rs`): recordings, the instant replay's
//! saves and niri's screenshots, the recorder's settings menu, and the share card.
//!
//! The capture pop-ups (the replay's and the screenshots', blurring the screen) went
//! 2026-11-26 (his ask): the tools save a clip and take the shots themselves, and each
//! gear opens a menu (`Capture::menu`, `mp_ui::drop`'s, on the sheet's top layer): the
//! recorder's Record Sound (the PC's sound in a recording, out of its button row since
//! Right Panel Split step 2, his pick), Instant Replay on / off and its sound (a check
//! when on), its length and its screen (a check on the picked one); the screenshots' Show
//! Pointer (niri's `show_pointer` for whole-screen and area shots, his pick). A pick sets
//! it and shuts the menu, as Caelestia's. Record Sound and Show Pointer are remembered
//! across strip restarts in a file of their own (`choices`, his pick "Remember both"),
//! the replay's file keeping its shape.
//!
//! One `Capture` (what runs) serves the tools and the right panel's Scribe tab, whose
//! recording runs beside the camera's (`Run`, one each). Nothing runs at rest:
//! /proc is read ten times a second only while a start, stop or save is awaited, once a
//! second while a recording runs.

use std::sync::atomic::Ordering::Relaxed;
use std::thread;
use std::time::Duration;

use iced::time::Instant;
use iced::widget::{column, container, image, row, space};
use iced::{Element, Length, Point, Rectangle, Size, Subscription};
use mp_ui::drop::{self, Item, Pair};
use mp_ui::pic;
use mp_ui::style::{CORNER_LARGE, ICON, ICON_XL, SPACE_50, SPACE_100, SPACE_150, SPACE_200, STROKE};
use mp_ui::{ask, press};
use serde_json::json;

use crate::colours::Colours;
use crate::niri;
use crate::record::{self, LENGTHS, Live, SAVED};

/// /proc read while a start, stop or save is awaited, a start or stop given up after;
/// once a second while a recording runs (its clock's pace). A save is waited for longer.
const POLL: u64 = 100;
const SECOND: u64 = 1000;
const GIVE_UP: Duration = Duration::from_secs(2);
const SAVE_WAIT: Duration = Duration::from_secs(10);

/// The replay's lengths' words, as `LENGTHS`; the menu's switches' words.
const LENGTH_WORDS: [&str; 3] = ["30 Seconds", "1 Minute", "2 Minutes"];
const SWITCHES: [&str; 2] = ["Instant Replay", "Replay Sound"];

/// Record Sound and Show Pointer: `sound pointer`, either word `mute` / `no-pointer` when
/// off; none saved yet = no sound, the pointer shown.
fn choices() -> std::path::PathBuf {
    crate::apps::state("capture")
}

/// niri's own screenshots, as his keys Print / Super+Shift+S / Alt+Print.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shot {
    Screen,
    Region,
    Window,
}

/// A job the box asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Replay,
    /// A recording of the whole screen, or of an area picked first (slurp), with the
    /// PC's sound when Record Sound is on.
    Record {
        region: bool,
    },
    /// A Scribe recording: its sound alone, or with video (a screen or an area picked
    /// first).
    Scribe {
        video: bool,
    },
    /// The camera's recording stopped or paused, or (`scribe`) Scribe's.
    Stop {
        scribe: bool,
    },
    Pause {
        scribe: bool,
    },
    Shot(Shot),
}

/// A setting flipped or picked in the settings menu.
#[derive(Debug, Clone, PartialEq)]
pub enum Set {
    RecordSound,
    ShowPointer,
    ReplayOn,
    ReplaySound,
    Length(u32),
    /// niri's name for the screen the replay films.
    Screen(String),
}

/// What the settings menu or the share card tells the shell.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Set(Set),
    /// The share card: a tab shown (0 applications, 1 screens), a tile picked, Go Live.
    Tab(usize),
    Choose(Shared),
    Go,
    Close,
}

/// The settings menus' row pictures (plain, lit): the replay, the sound, a length, a
/// screen, the pointer, the check.
pub struct Pictures {
    replay: Pair,
    sound: Pair,
    length: Pair,
    screen: Pair,
    pointer: Pair,
    check: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let pair = |svg: &'static [u8]| Pair::new(svg, ICON, c.on_surface, c.on_surface);
        Self { replay: pair(pic!("bx-repeat")), sound: pair(pic!("bx-volume-full")), length: pair(pic!("bx-clock")), screen: pair(pic!("bx-desktop")), pointer: pair(pic!("bx-mouse")), check: pair(pic!("bx-check")) }
    }
}

/// A start or stop asked for and not yet seen in /proc.
#[derive(Clone, Copy)]
enum Wait {
    /// Asked at, and slurp last seen at (an area being picked).
    Start(Instant, Instant),
    Stop(Instant),
}

/// One recording as of the last read, a start or stop awaited, and (Scribe's) its file.
#[derive(Default)]
struct Run {
    live: Option<Live>,
    wait: Option<Wait>,
    file: Option<std::path::PathBuf>,
}

impl Run {
    /// Read again: `seen` is /proc's look (taken while any start is awaited) at this
    /// run's slot (the recording, its file), and slurp up.
    fn tick(&mut self, now: Instant, seen: Option<(Option<Live>, Option<std::path::PathBuf>, bool)>) {
        match (self.wait, seen) {
            (Some(Wait::Start(asked, slurp)), Some((found, file, picking))) => {
                let slurp = if picking { now } else { slurp };
                (self.live, self.file) = (found, file);
                self.wait = (self.live.is_none() && now < asked.max(slurp) + GIVE_UP).then_some(Wait::Start(asked, slurp));
            }
            (Some(Wait::Stop(asked)), _) => {
                self.live = self.live.and_then(|l| l.again());
                if self.live.is_none() || now > asked + GIVE_UP {
                    self.wait = None;
                }
            }
            _ => self.live = self.live.and_then(|l| l.again()),
        }
        if self.live.is_none() {
            self.file = None;
        }
    }

    fn starting(&self) -> bool {
        matches!(self.wait, Some(Wait::Start(..)))
    }

    fn stop(&mut self, now: Instant) {
        if let Some(l) = self.live {
            record::stop(&l);
            self.wait = Some(Wait::Stop(now));
        }
    }

    fn pause(&mut self) {
        if let Some(l) = self.live {
            self.live = record::pause(&l);
        }
    }
}

/// What runs, as of the last read: one for the panel and the pop-ups.
pub struct Capture {
    /// The camera's recording, Scribe's.
    film: Run,
    scribe: Run,
    /// A clip asked for at, and `SAVED` then: waited for till it changes.
    saving: Option<(Instant, u64)>,
    /// His replay choices, and niri's screens to pick from (read as the menu first
    /// shows).
    want: record::Want,
    screens: Vec<(String, String, u64)>,
    /// Record Sound and Show Pointer (`choices`).
    sound: bool,
    pointer: bool,
}

impl Capture {
    /// Read live as the shell starts (a recording outlives a shell restart).
    pub fn new() -> Self {
        let kept = std::fs::read_to_string(choices()).unwrap_or_default();
        let mut words = kept.split_whitespace();
        let (sound, pointer) = (words.next() == Some("sound"), words.next() != Some("no-pointer"));
        let seen = record::look();
        let (live, file) = seen.scribe.unzip();
        Self { film: Run { live: seen.live, ..Run::default() }, scribe: Run { live, wait: None, file }, saving: None, want: record::want(), screens: Vec::new(), sound, pointer }
    }

    /// The instant replay on (Save Clip in reach).
    pub fn replay(&self) -> bool {
        self.want.on
    }

    /// The recording running, and a start asked for and not yet seen (the box's state).
    pub fn live(&self) -> Option<Live> {
        self.film.live
    }

    pub fn starting(&self) -> bool {
        self.film.starting()
    }

    /// Scribe's recording: running (and its file), a start awaited.
    pub fn scribe(&self) -> (Option<(Live, &std::path::Path)>, bool) {
        (self.scribe.live.zip(self.scribe.file.as_deref()), self.scribe.starting())
    }

    /// How often it wants reading now, in ms; none at rest.
    fn pace(&self) -> Option<u64> {
        let runs = [&self.film, &self.scribe];
        if runs.iter().any(|r| r.wait.is_some()) || self.saving.is_some() { Some(POLL) } else { runs.iter().any(|r| r.live.is_some()).then_some(SECOND) }
    }

    /// Its reads, on a thread of their own at `pace` (as the clock's minutes).
    pub fn ticks(&self) -> Subscription<()> {
        self.pace().map_or_else(Subscription::none, |ms| {
            Subscription::run_with(ms, |&ms| {
                crate::listener(move |mut tx| {
                    while !tx.is_closed() {
                        thread::sleep(Duration::from_millis(ms));
                        let _ = tx.try_send(());
                    }
                })
            })
        })
    }

    /// Reads /proc: a start or stop seen (or given up on), a save landed, the clock.
    pub fn tick(&mut self) {
        let now = Instant::now();
        if let Some((asked, was)) = self.saving
            && (SAVED.load(Relaxed) != was || now > asked + SAVE_WAIT)
        {
            self.saving = None;
        }
        // One look at /proc for both, taken only while a start is awaited.
        let seen = (self.film.starting() || self.scribe.starting()).then(record::look);
        self.film.tick(now, seen.as_ref().map(|s| (s.live, None, s.picking)));
        self.scribe.tick(
            now,
            seen.map(|s| {
                let (live, file) = s.scribe.unzip();
                (live, file, s.picking)
            }),
        );
    }

    /// The box's job (a shot once the panel has gone): a recording films `output` (the
    /// box's screen), a window shot takes `window` (niri's focused one when none).
    pub fn act(&mut self, kind: Kind, output: &str, window: Option<u64>, c: &Colours) {
        let now = Instant::now();
        match kind {
            Kind::Replay => {
                self.saving = Some((now, SAVED.load(Relaxed)));
                record::save();
            }
            Kind::Record { region } => {
                record::start(output, region, self.sound, c.primary, c.surface);
                self.film.wait = Some(Wait::Start(now, now));
            }
            Kind::Scribe { video } => {
                record::scribe(video, c.primary, c.surface);
                self.scribe.wait = Some(Wait::Start(now, now));
            }
            Kind::Stop { scribe } => if scribe { &mut self.scribe } else { &mut self.film }.stop(now),
            Kind::Pause { scribe } => if scribe { &mut self.scribe } else { &mut self.film }.pause(),
            Kind::Shot(shot) => niri::act(match shot {
                Shot::Screen => json!({ "ScreenshotScreen": { "write_to_disk": true, "show_pointer": self.pointer, "path": null } }),
                Shot::Region => json!({ "Screenshot": { "show_pointer": self.pointer, "path": null } }),
                Shot::Window => json!({ "ScreenshotWindow": { "id": window, "write_to_disk": true, "show_pointer": false, "path": null } }),
            }),
        }
    }

    /// A setting flipped or picked: the replay is brought in line at once; Record Sound
    /// and Show Pointer are kept in their own file.
    pub fn set(&mut self, set: Set) {
        if matches!(set, Set::RecordSound | Set::ShowPointer) {
            match set {
                Set::RecordSound => self.sound = !self.sound,
                _ => self.pointer = !self.pointer,
            }
            let text = format!("{} {}\n", if self.sound { "sound" } else { "mute" }, if self.pointer { "pointer" } else { "no-pointer" });
            return crate::apps::save(&choices(), text);
        }
        let w = &mut self.want;
        match set {
            Set::RecordSound | Set::ShowPointer => {}
            Set::ReplayOn => w.on = !w.on,
            Set::ReplaySound => w.sound = !w.sound,
            Set::Length(secs) => w.secs = secs,
            Set::Screen(name) => w.screen = name,
        }
        record::set_want(w);
    }

    /// niri's screens, for the replay's screen rows: read as the menu first shows.
    pub fn read_screens(&mut self) {
        if self.screens.is_empty() {
            self.screens = niri::screens();
        }
    }

    /// A gear's settings menu (`mp_ui::drop`'s, his asks 2026-11-26; 0 the recorder's,
    /// 1 the screenshots'), from its button row `row` on a sheet `room` big: under it,
    /// their right edges in line (the gear is the row's last), a gap-1 apart (Caelestia's
    /// `Menu` attached to its button), above it when there is no room under.
    pub fn menu<'a>(&'a self, which: usize, row: Rectangle, room: Size, p: &'a Pictures, c: &Colours) -> Element<'a, Out> {
        let want = &self.want;
        let check = |icon: &Pair, label, picked, set| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked, pick: Out::Set(set) });
        let rows = if which == 0 {
            let mut rows =
                vec![check(&p.sound, "Record Sound", self.sound, Set::RecordSound), check(&p.replay, SWITCHES[0], want.on, Set::ReplayOn), check(&p.sound, SWITCHES[1], want.sound, Set::ReplaySound), Item::Header("Replay Length")];
            rows.extend(LENGTHS.iter().zip(LENGTH_WORDS).map(|(&secs, label)| check(&p.length, label, want.secs == secs, Set::Length(secs))));
            rows.push(Item::Header("Replay Screen"));
            rows.extend(self.screens.iter().map(|(name, model, _)| check(&p.screen, model.as_str(), want.screen == *name, Set::Screen(name.clone()))));
            rows
        } else {
            vec![check(&p.pointer, "Show Pointer", self.pointer, Set::ShowPointer)]
        };
        let (w, h) = (drop::width(&rows), drop::height(&rows));
        let under = row.y + row.height + SPACE_50;
        let y = if under + h <= room.height { under } else { row.y - SPACE_50 - h };
        drop::layer(rows, Some(&p.check), *c, Point::new(row.x + row.width - w, y), room, Out::Close)
    }
}

/// What a share card's tile shares: a screen by niri's name, a window by niri's id.
#[derive(Debug, Clone, PartialEq)]
pub enum Shared {
    Screen(String),
    Window(u64),
}

/// A share card's tile: its picture (plain `ink`, lit `on_accent`), name, and what it shares.
pub struct ShareTile<'a> {
    pub picture: &'a Pair,
    pub name: &'a str,
    pub is: Shared,
}

/// The share card's width: the pop-up box's before Material Look step 6 (his pick 2026-12-01:
/// the no-title boxes keep their room).
const WIDE: f32 = 440.0;

/// The share card (his picks 2026-11-22, Discord's Screen Share window for its layout):
/// Applications and Screens as Caelestia's tabs (`mp_ui::tabs`), the shown tab's tiles two
/// across (the program's or a screen's picture on a face in the screen's own `shape`, its
/// name under it: no live pictures, his pick), a hairline, Cancel and Go Live at the foot. A
/// click picks a tile (its face `accent`); Go Live shares it, greyed till one is picked.
/// `WIDE` wide; Esc or a click off it cancels. The tiles' room is as tall as
/// the longer tab's (`most` tiles) on both, so the card keeps its size and the tabs stay under
/// the pointer (his ask 2026-11-22); taller than the screen (`room`) less the bar above and
/// below, it scrolls.
#[allow(clippy::too_many_arguments, reason = "the card's eight inputs are each its own fact from main.rs; a struct would only rename them")]
pub fn share<'a>(tabs: [&'a Pair; 2], tab: usize, tiles: Vec<ShareTile<'a>>, picked: Option<&Shared>, shape: f32, most: usize, room: f32, c: &Colours) -> Element<'a, Out> {
    let wide = WIDE - 2.0 * ask::BARE_PAD;
    let (w, h) = (((wide - SPACE_200) / 2.0).floor(), (((wide - SPACE_200) / 2.0).floor() * shape).round());
    let rows = most.div_ceil(2) as f32;
    let tall = rows * mp_ui::tile::height(h) + (rows - 1.0).max(0.0) * SPACE_150;
    // The rest of the card: tabs, foot (hairline, buttons), the gaps between, its padding.
    let rest = mp_ui::tabs::height() + STROKE + ask::BUTTON + 3.0 * SPACE_150 + 2.0 * ask::BARE_PAD;
    let tall = tall.min(room - 2.0 * mp_ui::style::BAR - rest).max(0.0).ceil();
    let tile = |t: ShareTile<'a>| -> Element<'a, Out> {
        let on = picked == Some(&t.is);
        let (face, words) = if on { (c.primary, c.on_primary) } else { (c.secondary_container, c.on_surface) };
        let picture = container(image(t.picture.get(on)).width(ICON_XL as f32).height(ICON_XL as f32)).center_x(w);
        // A tile, not a button: its corners stay 16 (Material Look step 9 rounded the buttons).
        let look = press::Look { face, words, rest: [CORNER_LARGE; 4], held: None };
        let face = press::button(picture, look, Some(Out::Choose(t.is.clone()))).width(press::Width::Shrink).height(h);
        mp_ui::tile::named(face, t.name, w, Out::Choose(t.is), c)
    };
    let mut lines: Vec<Element<'a, Out>> = Vec::new();
    let mut tiles = tiles.into_iter();
    while let Some(first) = tiles.next() {
        lines.push(row(std::iter::once(tile(first)).chain(tiles.next().map(tile))).spacing(SPACE_200).into());
    }
    let go = ask::choice("Go Live", ask::Kind::Filled, picked.is_some().then_some(Out::Go), c);
    let buttons = row![space().width(Length::Fill), ask::choice("Cancel", ask::Kind::Text, Some(Out::Close), c), go].spacing(SPACE_100);
    let hairline = c.outline_variant;
    let line = container(space()).width(Length::Fill).height(STROKE).style(move |_| container::background(hairline));
    let foot = column![line, buttons].spacing(SPACE_150);
    let tabs = mp_ui::tabs::tabs(vec![(tabs[0], "Applications"), (tabs[1], "Screens")], tab, Out::Tab, c);
    let grid = mp_ui::scroll::list(column(lines).spacing(SPACE_150), *c).height(tall);
    let inside = column![tabs, grid, foot].spacing(SPACE_150).width(wide);
    ask::over(ask::bare(inside, c), Out::Close, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_waits_for_its_recording_then_takes_it_and_its_file() {
        let now = Instant::now();
        let mut run = Run { wait: Some(Wait::Start(now, now)), ..Run::default() };
        // Not seen yet: still awaited.
        run.tick(now, Some((None, None, false)));
        assert!(run.starting() && run.live.is_none());
        // Seen: running, with its file, no longer awaited.
        let live = Live { pid: 7, since: 0, paused_ms: 0, paused_at: 0, inside: false };
        run.tick(now, Some((Some(live), Some("/x/Recording.mkv".into()), false)));
        assert_eq!((run.live, run.file.as_deref(), run.starting()), (Some(live), Some(std::path::Path::new("/x/Recording.mkv")), false));
        // Never seen: given up after GIVE_UP, slurp up holding it longer.
        let mut run = Run { wait: Some(Wait::Start(now, now)), ..Run::default() };
        run.tick(now + GIVE_UP / 2, Some((None, None, true)));
        run.tick(now + GIVE_UP + GIVE_UP / 4, Some((None, None, false)));
        assert!(run.starting());
        run.tick(now + GIVE_UP * 2, Some((None, None, false)));
        assert!(!run.starting() && run.file.is_none());
    }
}
