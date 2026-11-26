//! What the screen capture runs (Left Strip Return plan step 5; the process side is
//! `record.rs`, the side panel's box `recorder.rs`): recordings, the instant replay's
//! saves and niri's screenshots, the recorder's settings menu, and the share card.
//!
//! The capture pop-ups (the replay's and the screenshots', blurring the screen) went
//! 2026-11-26 (his ask): the box saves a clip and takes the shots itself, and its settings
//! face opens the menu (`Capture::menu`, `mp_ui::drop`'s, on the side panel's own layer):
//! Instant Replay on / off and its sound (a check when on), its length and its screen (a
//! check on the picked one). A pick sets it and shuts the menu, as Caelestia's.
//!
//! One `Capture` (what runs) serves the panel and its recorder box. Nothing runs at rest:
//! /proc is read ten times a second only while a start, stop or save is awaited, once a
//! second while a recording runs.

use std::sync::atomic::Ordering::Relaxed;
use std::thread;
use std::time::Duration;

use iced::time::Instant;
use iced::widget::{column, container, image, row, space};
use iced::{Color, Element, Length, Point, Rectangle, Size, Subscription};
use mp_ui::pic;
use mp_ui::drop::{self, Item, Pair};
use mp_ui::style::{CONTROL, GAP_1, GAP_2, GAP_3, GAP_4, ICON, ICON_XL, STROKE};
use mp_ui::ask;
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
    /// A recording of the whole screen, or of an area picked first (slurp), with or
    /// without the PC's sound (the side panel's box).
    Record {
        region: bool,
        sound: bool,
    },
    Stop,
    Pause,
    Shot(Shot),
}

/// A setting flipped or picked in the settings menu.
#[derive(Debug, Clone, PartialEq)]
pub enum Set {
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

/// The settings menu's row pictures (plain, lit): the replay, its sound, a length, a
/// screen, the check.
pub struct Pictures {
    replay: Pair,
    sound: Pair,
    length: Pair,
    screen: Pair,
    check: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let pair = |svg: &[u8]| Pair::new(svg, ICON, c.ink, c.ink);
        Self { replay: pair(pic!("bx-repeat")), sound: pair(pic!("bx-volume-full")), length: pair(pic!("bx-clock")), screen: pair(pic!("bx-desktop")), check: pair(pic!("bx-check")) }
    }
}

/// A start or stop asked for and not yet seen in /proc.
#[derive(Clone, Copy)]
enum Wait {
    /// Asked at, and slurp last seen at (an area being picked).
    Start(Instant, Instant),
    Stop(Instant),
}

/// What runs, as of the last read: one for the panel and the pop-ups.
pub struct Capture {
    live: Option<Live>,
    wait: Option<Wait>,
    /// A clip asked for at, and `SAVED` then: waited for till it changes.
    saving: Option<(Instant, u64)>,
    /// His replay choices, and niri's screens to pick from (read as the menu first
    /// shows).
    want: record::Want,
    screens: Vec<(String, String, u64)>,
}

impl Capture {
    /// Read live as the shell starts (a recording outlives a shell restart).
    pub fn new() -> Self {
        Self { live: record::look().live, wait: None, saving: None, want: record::want(), screens: Vec::new() }
    }

    /// The instant replay on (Save Clip in reach).
    pub fn replay(&self) -> bool {
        self.want.on
    }

    /// The recording running, and a start asked for and not yet seen (the box's state).
    pub fn live(&self) -> Option<Live> {
        self.live
    }

    pub fn starting(&self) -> bool {
        matches!(self.wait, Some(Wait::Start(..)))
    }

    /// How often it wants reading now, in ms; none at rest.
    fn pace(&self) -> Option<u64> {
        if self.wait.is_some() || self.saving.is_some() { Some(POLL) } else { self.live.map(|_| SECOND) }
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
        match self.wait {
            Some(Wait::Start(asked, slurp)) => {
                let seen = record::look();
                let slurp = if seen.picking { now } else { slurp };
                self.live = seen.live;
                self.wait = (self.live.is_none() && now < asked.max(slurp) + GIVE_UP).then_some(Wait::Start(asked, slurp));
            }
            Some(Wait::Stop(asked)) => {
                self.live = self.live.and_then(|l| l.again());
                if self.live.is_none() || now > asked + GIVE_UP {
                    self.wait = None;
                }
            }
            None => self.live = self.live.and_then(|l| l.again()),
        }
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
            Kind::Record { region, sound } => {
                record::start(output, region, sound, c.accent, c.frame);
                self.wait = Some(Wait::Start(now, now));
            }
            Kind::Stop => {
                if let Some(l) = self.live {
                    record::stop(&l);
                    self.wait = Some(Wait::Stop(now));
                }
            }
            Kind::Pause => {
                if let Some(l) = self.live {
                    self.live = record::pause(&l);
                }
            }
            Kind::Shot(shot) => niri::act(match shot {
                Shot::Screen => json!({ "ScreenshotScreen": { "write_to_disk": true, "show_pointer": true, "path": null } }),
                Shot::Region => json!({ "Screenshot": { "show_pointer": true, "path": null } }),
                Shot::Window => json!({ "ScreenshotWindow": { "id": window, "write_to_disk": true, "show_pointer": false, "path": null } }),
            }),
        }
    }

    /// A setting flipped or picked: the replay is brought in line at once.
    pub fn set(&mut self, set: Set) {
        let w = &mut self.want;
        match set {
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

    /// The settings menu (`mp_ui::drop`'s, his ask 2026-11-26), from the settings face
    /// `face` in the panel content's places (`content` tall): under it, their right edges
    /// in line, a gap-1 apart (Caelestia's `Menu` attached to its expand button), above it
    /// when there is no room under.
    pub fn menu<'a>(&'a self, (face, content): (Rectangle, f32), p: &'a Pictures, c: &Colours) -> Element<'a, Out> {
        let want = &self.want;
        let row = |icon: &Pair, label, picked, set| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked, pick: Out::Set(set) });
        let mut rows = vec![row(&p.replay, SWITCHES[0], want.on, Set::ReplayOn), row(&p.sound, SWITCHES[1], want.sound, Set::ReplaySound), Item::Header("Replay Length")];
        rows.extend(LENGTHS.iter().zip(LENGTH_WORDS).map(|(&secs, label)| row(&p.length, label, want.secs == secs, Set::Length(secs))));
        rows.push(Item::Header("Replay Screen"));
        rows.extend(self.screens.iter().map(|(name, model, _)| row(&p.screen, model.as_str(), want.screen == *name, Set::Screen(name.clone()))));
        let (w, h) = (drop::width(&rows), drop::height(&rows));
        let under = face.y + face.height + GAP_1;
        let y = if under + h <= content { under } else { face.y - GAP_1 - h };
        let room = Size::new(face.x + face.width, content);
        drop::layer(rows, Some(&p.check), *c, Point::new(face.x + face.width - w, y), room, Out::Close)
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

/// The share card (his picks 2026-11-22, Discord's Screen Share window for its layout):
/// Applications and Screens as Caelestia's tabs (`mp_ui::tabs`), the shown tab's tiles two
/// across (the program's or a screen's picture on a face in the screen's own `shape`, its
/// name under it: no live pictures, his pick), a hairline, Cancel and Go Live at the foot. A
/// click picks a tile (its face `accent`); Go Live shares it, greyed till one is picked. A
/// box's width (`ask::WIDTH`); Esc or a click off it cancels. The tiles' room is as tall as
/// the longer tab's (`most` tiles) on both, so the card keeps its size and the tabs stay under
/// the pointer (his ask 2026-11-22); taller than the screen (`room`) less the bar above and
/// below, it scrolls.
pub fn share<'a>(tabs: [&'a Pair; 2], tab: usize, tiles: Vec<ShareTile<'a>>, picked: Option<&Shared>, shape: f32, most: usize, room: f32, c: &Colours) -> Element<'a, Out> {
    let wide = ask::WIDTH - 2.0 * GAP_3;
    let (w, h) = (((wide - GAP_4) / 2.0).floor(), (((wide - GAP_4) / 2.0).floor() * shape).round());
    let rows = most.div_ceil(2) as f32;
    let tall = rows * mp_ui::tile::height(h) + (rows - 1.0).max(0.0) * GAP_3;
    // The rest of the card: tabs, foot (hairline, buttons), the gaps between, its padding.
    let rest = mp_ui::tabs::height() + STROKE + CONTROL + 3.0 * GAP_3 + 2.0 * GAP_3;
    let tall = tall.min(room - 2.0 * mp_ui::style::BAR - rest).max(0.0).ceil();
    let tile = |t: ShareTile<'a>| -> Element<'a, Out> {
        let on = picked == Some(&t.is);
        let (face, words) = if on { (c.accent, c.on_accent) } else { (c.wash, c.ink) };
        let picture = container(image(t.picture.get(on)).width(ICON_XL as f32).height(ICON_XL as f32)).center_x(w);
        let face = ask::press(picture, h, 0.0, face, words, Some(Out::Choose(t.is.clone())));
        mp_ui::tile::named(face, t.name, w, Out::Choose(t.is), c)
    };
    let mut lines: Vec<Element<'a, Out>> = Vec::new();
    let mut tiles = tiles.into_iter();
    while let Some(first) = tiles.next() {
        lines.push(row(std::iter::once(tile(first)).chain(tiles.next().map(tile))).spacing(GAP_4).into());
    }
    let go = ask::choice("Go Live", c.accent, c.on_accent, picked.is_some().then_some(Out::Go));
    let buttons = row![space().width(Length::Fill), ask::choice("Cancel", Color::TRANSPARENT, c.ink, Some(Out::Close)), go].spacing(GAP_2);
    let hairline = c.hairline;
    let line = container(space()).width(Length::Fill).height(STROKE).style(move |_| container::background(hairline));
    let foot = column![line, buttons].spacing(GAP_3);
    let tabs = mp_ui::tabs::tabs(vec![(tabs[0], "Applications"), (tabs[1], "Screens")], tab, Out::Tab, c);
    let grid = mp_ui::scroll::list(column(lines).spacing(GAP_3), *c).height(tall);
    let inside = column![tabs, grid, foot].spacing(GAP_3).width(wide);
    ask::over(ask::bare(inside, c), Out::Close, c)
}
