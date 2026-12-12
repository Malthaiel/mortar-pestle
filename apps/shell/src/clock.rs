//! Local time (`mp_ui::time`), and one wake-up at the start of each minute.

use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::Subscription;

#[derive(Debug, Clone, Copy)]
pub struct Now(pub libc::tm);

/// `secs` since 1970 as this place's date and time.
pub fn at(secs: i64) -> Now {
    Now(mp_ui::time::local(secs))
}

pub fn now() -> Now {
    at(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64))
}

impl Now {
    /// The top bar's time as a Mac's menu bar writes it (`7:33 PM`, the Apple Sheet's
    /// `Menu Bar/x/Time`; Apple Look step 13): `mp_ui::time::hm`, with his MacBook's narrow
    /// space (U+202F) before AM / PM (measured 2026-12-12: 2.5 between "44" and "AM"; 5 with
    /// a plain space). `07:33PM` before. Here only: `hm` also names the recorder's files.
    pub fn time(&self) -> String {
        mp_ui::time::hm(&self.0).replace(' ', "\u{202F}")
    }

    /// The day before it (`Tue Dec 9`, `Menu Bar/x/Date`).
    pub fn day(&self) -> String {
        mp_ui::time::short_day(&self.0)
    }

    /// Today as (year, month 0-11, day 1-31).
    pub fn date(&self) -> (i32, u32, u32) {
        (self.0.tm_year + 1900, self.0.tm_mon as u32, self.0.tm_mday as u32)
    }

    /// Minutes since midnight (the calendar's line at the time now).
    pub fn minute(&self) -> u32 {
        (self.0.tm_hour * 60 + self.0.tm_min) as u32
    }
}

/// Fires as each new minute starts. A plain thread sleeps until then, so nothing
/// else wakes in between.
pub fn minutes() -> Subscription<()> {
    Subscription::run(|| {
        crate::listener(|mut tx| {
            while !tx.is_closed() {
                // Whole seconds read after the second started: never wakes early.
                thread::sleep(Duration::from_secs(60 - now().0.tm_sec.min(59) as u64));
                let _ = tx.try_send(());
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_hour_clock() {
        // SAFETY: a tm is plain numbers (and a name pointer nothing here reads).
        let at = |hour, min| Now(libc::tm { tm_hour: hour, tm_min: min, ..unsafe { std::mem::zeroed() } });
        mp_ui::time::region::hold_hours24(false);
        assert_eq!(at(0, 5).time(), "12:05\u{202F}AM");
        assert_eq!(at(9, 45).time(), "9:45\u{202F}AM");
        assert_eq!(at(12, 0).time(), "12:00\u{202F}PM");
        assert_eq!(at(19, 33).time(), "7:33\u{202F}PM");
    }
}
