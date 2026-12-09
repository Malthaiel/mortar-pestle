//! The self-drive (Fast Panel Motion chat 5, his ask 2026-11-29: "all these tests are
//! super tedious"): `pkill -RTMIN+6 -x mp-shell` plays the strip's motions by itself,
//! one step every `PACE`, on each screen in turn (the widest first), so their frame
//! times (iced_tiny_skia's `mpframe` lines, `MP_FRAME_TIMES`) are read with no hand on
//! the mouse. A step sends what the pointer or a key would; `mpdrive <wall ms> <screen>
//! <step>` in the log marks where each began, on `mpframe`'s clock. The same signal
//! again starts over; `apps/shell/drive_times.py` reads the log. Hands off the mouse
//! and keys while it runs: a real pointer on a part sends its own word, and a panel it
//! opens holds the keys as if pointed at.

use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::{Subscription, Task};

use crate::{Message, Pop, Shell, calendar, right};

/// Room for the slowest motion (`motion::SLOW` 492 ms, a full-size grow) to settle.
const PACE: Duration = Duration::from_millis(1200);

/// Each screen's steps, in order (named in the log as written here).
#[derive(Debug, Clone, Copy)]
enum Step {
    Clock,
    Power,
    Bluetooth,
    Sound,
    Bell,
    ClockAgain,
    MenuShut,
    Music,
    MusicShut,
    Right,
    RightTab,
    RightTabBack,
    SoundOverRight,
    SoundOverRightOff,
    RightShut,
    Camera,
    CameraShut,
    Left,
    LeftPage,
    LeftPageBack,
    LeftGrow,
    LeftFullPage,
    LeftFullPageBack,
    LeftShrink,
    LeftShut,
    LeftFullOpen,
    LeftFullShut,
}

use Step::*;

const STEPS: [Step; 27] = [
    Clock,
    Power,
    Bluetooth,
    Sound,
    Bell,
    ClockAgain,
    MenuShut,
    Music,
    MusicShut,
    Right,
    RightTab,
    RightTabBack,
    SoundOverRight,
    SoundOverRightOff,
    RightShut,
    Camera,
    CameraShut,
    Left,
    LeftPage,
    LeftPageBack,
    LeftGrow,
    LeftFullPage,
    LeftFullPageBack,
    LeftShrink,
    LeftShut,
    LeftFullOpen,
    LeftFullShut,
];

/// A beat every `PACE` while it drives.
pub fn beats() -> Subscription<()> {
    Subscription::run(|| {
        crate::listener(|mut tx| {
            while !tx.is_closed() {
                thread::sleep(PACE);
                let _ = tx.try_send(());
            }
        })
    })
}

fn wall() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1e3)
}

impl Shell {
    /// The next step, or the end once every screen has had them all.
    pub(crate) fn drive_step(&mut self) -> Task<Message> {
        let Some(n) = self.drive else { return Task::none() };
        let mut screens: Vec<_> = self.screens.values().map(|s| (s.size().width, s.output().to_string(), s.strip, s.side_zone, s.corner_zone, s.calendar_zone)).collect();
        screens.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some((_, output, strip, side, corner, left)) = screens.into_iter().nth(n / STEPS.len()) else {
            self.drive = None;
            eprintln!("mpdrive {:.1} - end", wall());
            return Task::none();
        };
        let step = STEPS[n % STEPS.len()];
        eprintln!("mpdrive {:.1} {output} {step:?}", wall());
        self.drive = Some(n + 1);
        let hover = |pop, on| Message::ButtonHover(strip, pop, on);
        let swap = |from, to| vec![hover(from, false), hover(to, true)];
        let tab = self.right.as_ref().map(|p| Message::Right(right::Msg::Tab((p.tab + 1) % 3)));
        // The item nearest the left panel's day (60 days either way), to slide over to its
        // details page and back (Back saves only what changed: nothing; the month goes back
        // to the day it was opened from).
        let page = self.calendar.as_ref().and_then(|p| (0..60).flat_map(|n| [n, -n]).map(|n| calendar::plus(p.picked, n)).find_map(|day| self.calendar_file.on(day).first().map(|i| Message::Cal(calendar::Act::Open(i.at, day)))));
        let messages = match step {
            Clock => vec![hover(Pop::Clock, true)],
            Power => swap(Pop::Clock, Pop::Power),
            Bluetooth => swap(Pop::Power, Pop::Bluetooth),
            Sound => swap(Pop::Bluetooth, Pop::Sound),
            Bell => swap(Pop::Sound, Pop::Bell),
            ClockAgain => swap(Pop::Bell, Pop::Clock),
            MenuShut => vec![hover(Pop::Clock, false)],
            Music => vec![Message::MusicHover(strip, true)],
            MusicShut => vec![Message::MusicHover(strip, false)],
            Right => vec![Message::Zone(side, true)],
            RightTab | RightTabBack => tab.into_iter().collect(),
            SoundOverRight => vec![hover(Pop::Sound, true)],
            SoundOverRightOff => vec![hover(Pop::Sound, false)],
            RightShut => vec![Message::Zone(side, false)],
            Camera => vec![Message::Zone(corner, true)],
            CameraShut => vec![Message::Zone(corner, false)],
            Left => vec![Message::Zone(left, true)],
            LeftPage | LeftFullPage => page.into_iter().collect(),
            LeftPageBack | LeftFullPageBack => vec![Message::Cal(calendar::Act::Back)],
            LeftGrow | LeftFullShut => vec![Message::CalendarKey(true)],
            LeftShrink => vec![Message::CalendarKey(false)],
            LeftShut => vec![Message::Zone(left, false), Message::CalendarKey(false)],
            // Super+Alt+C opens on the focused screen; this one is asked for by name.
            LeftFullOpen if self.calendar.is_none() => return self.open_left(output, true, true),
            LeftFullOpen => Vec::new(),
        };
        let tasks: Vec<_> = messages.into_iter().map(|m| self.update(m)).collect();
        Task::batch(tasks)
    }
}
