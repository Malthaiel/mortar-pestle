//! Local time through libc: one reader for every date and time an app shows or writes
//! (the strip's clock, the File Explorer's dates, the Bin's deletion date, a voice line's
//! time). Before 2026-11-24 the strip and the File Explorer each held a copy; in mp-ui
//! (`mp_ui::time`) until mp-voice, with no window kit, wrote the time too (2026-11-26).

/// `secs` since 1970 as this place's date and time.
pub fn local(secs: i64) -> libc::tm {
    // SAFETY: localtime_r fills the zeroed tm we own; the time is a plain number.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(secs as libc::time_t), &mut tm);
        tm
    }
}

/// The time now, as `local` reads it.
pub fn now() -> libc::tm {
    local(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64))
}

/// The hour on a 12-hour clock, and its half of the day.
pub fn twelve(tm: &libc::tm) -> (i32, &'static str) {
    let h = match tm.tm_hour % 12 {
        0 => 12,
        h => h,
    };
    (h, if tm.tm_hour < 12 { "AM" } else { "PM" })
}

/// The top bar's clock as the picture shows it (`07:33PM`; his pick 2026-11-08):
/// 12-hour, two-digit hours, AM / PM after the minutes.
pub fn clock(tm: &libc::tm) -> String {
    let (h, half) = twelve(tm);
    format!("{h:02}:{:02}{half}", tm.tm_min)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clock_reads_as_the_bar_writes_it() {
        // SAFETY: a zeroed tm is a valid plain struct.
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        for (hour, min, want) in [(0, 5, "12:05AM"), (9, 21, "09:21AM"), (12, 0, "12:00PM"), (21, 21, "09:21PM")] {
            (tm.tm_hour, tm.tm_min) = (hour, min);
            assert_eq!(super::clock(&tm), want);
        }
    }
}
