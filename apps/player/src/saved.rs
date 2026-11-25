//! The player's own facts in `$XDG_DATA_HOME/mp-library/` (plan's Storage section):
//! `listens` (one line per listen: time, seconds heard, song key), plain text,
//! tab-separated. `player` (the list, where it was, volume, shuffle, repeat, the song as
//! shown) is `mp_music::spot`'s, shared with the music box.

use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// The library's files: one place for the player and the music box (`mp_music`).
pub use mp_music::library;

/// A file of ours with its folder made: the music box makes the folder too, but a media
/// key on a fresh install comes here first.
fn ours(name: &str) -> PathBuf {
    let path = library(name);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    path
}

/// One listen: now, seconds heard, the song.
pub fn listened(seconds: f64, key: &str) {
    let line = format!("{}\t{}\t{key}\n", now(), seconds.round() as u64);
    let path = ours("listens");
    if let Err(e) = fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(line.as_bytes())) {
        eprintln!("mp-player: {}: {e}", path.display());
    }
}

/// Now as `2026-10-30T21:05:09+00:00`, the copied plays' form (theirs carry nanoseconds).
fn now() -> String {
    stamp(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64)
}

fn stamp(secs: i64) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970 to a date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}+00:00", rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_is_the_calendar_s_date() {
        assert_eq!(stamp(0), "1970-01-01T00:00:00+00:00");
        assert_eq!(stamp(1_793_480_709), "2026-10-31T21:05:09+00:00");
        // A leap day, and the last second of a year.
        assert_eq!(stamp(1_709_164_800), "2024-02-29T00:00:00+00:00");
        assert_eq!(stamp(946_684_799), "1999-12-31T23:59:59+00:00");
    }
}
