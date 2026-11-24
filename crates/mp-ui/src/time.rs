//! Local time through libc: one reader for every date and time an app shows or
//! writes (the strip's clock, the File Explorer's dates, the Bin's deletion date).
//! Before 2026-11-24 the strip and the File Explorer each held a copy.

/// `secs` since 1970 as this place's date and time.
pub fn local(secs: i64) -> libc::tm {
    // SAFETY: localtime_r fills the zeroed tm we own; the time is a plain number.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(secs as libc::time_t), &mut tm);
        tm
    }
}
