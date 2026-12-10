//! Local time through libc: one reader for every date and time an app shows or writes
//! (the strip's clock, the File Explorer's dates, the Bin's deletion date, a voice line's
//! time). Before 2026-11-24 the strip and the File Explorer each held a copy; in mp-ui
//! (`mp_ui::time`) until mp-voice, with no window kit, wrote the time too (2026-11-26).
//! A time follows the clock pick (`region::hours24`, Settings' Language & region page).

pub mod region;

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

/// The time zone's letters at `tm` ("CST", "EDT"), as glibc names it; none when it has none.
pub fn zone_letters(tm: &libc::tm) -> Option<String> {
    // SAFETY: localtime_r points tm_zone at a name glibc keeps for the program's life
    // (`__tzstring`), or leaves it null.
    (!tm.tm_zone.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(tm.tm_zone) }.to_string_lossy().into_owned())
}

/// Months and weekdays as a short date writes them (the recorder's names, Files' dates,
/// the calendar, the top bar): one list for every app (Apple Look step 13; five hand
/// copies before). Weekdays from Monday, as the calendar's grid.
pub const MONTHS_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
pub const WEEKDAYS_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The day as a Mac's menu bar writes it before the time (`Tue Dec 9`, the Apple Sheet's
/// `Menu Bar/x/Date`).
pub fn short_day(tm: &libc::tm) -> String {
    let weekday = WEEKDAYS_SHORT[(tm.tm_wday + 6).rem_euclid(7) as usize];
    format!("{weekday} {} {}", MONTHS_SHORT[tm.tm_mon.clamp(0, 11) as usize], tm.tm_mday)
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
/// two-digit hours, AM / PM after the minutes; on a 24-hour clock `19:33`.
pub fn clock(tm: &libc::tm) -> String {
    bar(tm, region::hours24())
}

fn bar(tm: &libc::tm, hours24: bool) -> String {
    if hours24 {
        return format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
    }
    let (h, half) = twelve(tm);
    format!("{h:02}:{:02}{half}", tm.tm_min)
}

/// A time in a line of words, GNOME's way (Files' today, the recorder's names):
/// `9:45 PM`; on a 24-hour clock `21:45`.
pub fn hm(tm: &libc::tm) -> String {
    spoken(tm, region::hours24())
}

fn spoken(tm: &libc::tm, hours24: bool) -> String {
    if hours24 {
        return format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
    }
    let (h, half) = twelve(tm);
    format!("{h}:{:02} {half}", tm.tm_min)
}

/// A date and time as Obsidian writes one in a page's front matter (`2026-12-05T13:45`):
/// Notes' new pages (`mp_ui::page::vault::fresh`) and Scribe's words pages, which can't
/// take mp-ui (no window kit).
pub fn written(tm: &libc::tm) -> String {
    format!("{:04}-{:02}-{:02}T{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clock_reads_as_the_bar_writes_it() {
        // SAFETY: a zeroed tm is a valid plain struct.
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        for (hour, min, want) in [(0, 5, "12:05AM"), (9, 21, "09:21AM"), (12, 0, "12:00PM"), (21, 21, "09:21PM")] {
            (tm.tm_hour, tm.tm_min) = (hour, min);
            assert_eq!(super::bar(&tm, false), want);
        }
        (tm.tm_hour, tm.tm_min) = (7, 5);
        assert_eq!(super::bar(&tm, true), "07:05");
        assert_eq!(super::spoken(&tm, false), "7:05 AM");
        assert_eq!(super::spoken(&tm, true), "07:05");
        // 2026-12-09 was a Wednesday (tm_wday 3, Sunday 0); December is tm_mon 11.
        (tm.tm_wday, tm.tm_mon, tm.tm_mday) = (3, 11, 9);
        assert_eq!(super::short_day(&tm), "Wed Dec 9");
        tm.tm_wday = 0;
        assert_eq!(super::short_day(&tm), "Sun Dec 9");
        tm.tm_hour = 21;
        assert_eq!(super::spoken(&tm, false), "9:05 PM");
        assert_eq!(super::spoken(&tm, true), "21:05");
        (tm.tm_year, tm.tm_mon, tm.tm_mday) = (126, 11, 5);
        assert_eq!(super::written(&tm), "2026-12-05T21:05");
    }
}
