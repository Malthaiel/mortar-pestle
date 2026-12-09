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

use crate::{Message, Pop, Shell, calendar, right, sheet};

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
        let tab = self.right.as_ref().map(|p| Message::Right(right::Msg::Tab((p.tab + 1) % 3)));
        // The item nearest the left panel's day (60 days either way), to slide over to its
        // details page and back (Back saves only what changed: nothing; the month goes back
        // to the day it was opened from).
        let page = self.calendar.as_ref().and_then(|p| (0..60).flat_map(|n| [n, -n]).map(|n| calendar::plus(p.picked, n)).find_map(|day| self.calendar_file.on(day).first().map(|i| Message::Cal(calendar::Act::Open(i.at, day)))));
        let messages = match step {
            Clock | ClockAgain => return self.drive_menu(strip, Some(Pop::Clock)),
            Power => return self.drive_menu(strip, Some(Pop::Power)),
            Bluetooth => return self.drive_menu(strip, Some(Pop::Bluetooth)),
            Sound | SoundOverRight => return self.drive_menu(strip, Some(Pop::Sound)),
            Bell => return self.drive_menu(strip, Some(Pop::Bell)),
            MenuShut | SoundOverRightOff => return self.drive_menu(strip, None),
            Music | MusicShut => vec![Message::MusicPress(strip)],
            Right => vec![Message::Zone(side, true)],
            RightTab | RightTabBack => tab.into_iter().collect(),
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

    /// Bar menu `pop` shown on the bar `strip`'s screen as a click shows it (`press`), from
    /// another straight away, or shut (`None`), but with no click catcher: a made-up press
    /// carries no press number niri grants a menu grab on, so the catcher would close at
    /// once and shut the menu (`grab`, Apple Look step 11: a click opens the menus now).
    fn drive_menu(&mut self, strip: iced::window::Id, pop: Option<Pop>) -> Task<Message> {
        let Some(s) = self.screen(strip) else { return Task::none() };
        s.opened = pop.is_some();
        let Some(pop) = pop else { return Task::none() };
        s.shown = pop;
        sheet(s, true)
    }
}
