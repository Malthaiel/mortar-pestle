//! This place's ways of writing things (Settings' Language & region page, his ask
//! 2026-12-02, Caelestia's `modules/nexus/pages/LanguageAndRegion.qml` @0e6da61): the
//! clock (12 or 24 hours), temperatures (°C, °F, K) and data sizes (steps of 1000 or
//! 1024). Each pick is one word in its own file in `~/.config/mp-ui/`, written by
//! Settings; no file = Auto: this PC's own region (glibc's `LC_TIME` / `LC_MEASUREMENT`),
//! data sizes decimal. Read once, and again after `reload`: mp-ui calls it on mp-theme's
//! tap (`colours::changes`), mp-voice before each stamp. Here, not in mp-ui, because
//! mp-voice (no window kit) writes the time too.

use std::ffi::CStr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// The picks' files: `12` / `24`; `c` / `f` / `k`; `binary` / `decimal`.
pub const CLOCK: &str = "clock";
pub const TEMPERATURE: &str = "temperature";
pub const DATA_SIZE: &str = "data-size";

/// A pick's file (mp-ui's `colours::config_dir`, read here as mp-voice and mp-tap read it:
/// they don't link mp-ui).
pub fn file(pick: &str) -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
    let config = config.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("mp-ui").join(pick)
}

/// A pick's saved word (none = Auto).
pub fn saved(pick: &str) -> Option<String> {
    Some(std::fs::read_to_string(file(pick)).ok()?.trim().to_owned()).filter(|w| !w.is_empty())
}

const UNREAD: u8 = u8::MAX;
static HOURS24: AtomicU8 = AtomicU8::new(UNREAD);
static DEGREES: AtomicU8 = AtomicU8::new(UNREAD);
static BINARY: AtomicU8 = AtomicU8::new(UNREAD);

/// Each pick read again at its next use (a draw reads the kept one: no file read a frame),
/// and the time zone at once: glibc's `localtime_r` reads `/etc/localtime` only on a
/// program's first call, `tzset` again when it changed (Settings sets the weather town's
/// zone, `timedatectl`; no app sets `TZ`, which would win over the file).
pub fn reload() {
    for pick in [&HOURS24, &DEGREES, &BINARY] {
        pick.store(UNREAD, Relaxed);
    }
    // SAFETY: glibc's tzset takes its own lock, as localtime_r does.
    unsafe { tzset() };
}

// Not in the libc crate for this target; glibc's own.
unsafe extern "C" {
    fn tzset();
}

fn kept(pick: &AtomicU8, read: impl FnOnce() -> u8) -> u8 {
    match pick.load(Relaxed) {
        UNREAD => {
            let v = read();
            pick.store(v, Relaxed);
            v
        }
        v => v,
    }
}

/// Times on a 24-hour clock: the pick, else the region's own time format.
pub fn hours24() -> bool {
    kept(&HOURS24, || match saved(CLOCK).as_deref() {
        Some("24") => 1,
        Some("12") => 0,
        _ => region(libc::LC_TIME_MASK, libc::T_FMT, |f| !["%r", "%I", "%l", "%p"].iter().any(|t| f.windows(2).any(|w| w == t.as_bytes()))).unwrap_or(false) as u8,
    }) == 1
}

/// Tests: the clock held at 12 or 24 hours, whatever the pick and the region.
#[doc(hidden)]
pub fn hold_hours24(on: bool) {
    HOURS24.store(on as u8, Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Degrees {
    C,
    F,
    K,
}

/// glibc's `_NL_MEASUREMENT_MEASUREMENT` (`_NL_ITEM(LC_MEASUREMENT, 0)`), not in the libc
/// crate: its first byte 1 = metric, 2 = US.
const MEASUREMENT: libc::nl_item = libc::LC_MEASUREMENT << 16;

/// Temperatures' unit: the pick, else the region's (US: °F).
pub fn degrees() -> Degrees {
    let n = kept(&DEGREES, || match saved(TEMPERATURE).as_deref() {
        Some("c") => 0,
        Some("k") => 2,
        Some("f") => 1,
        _ => region(libc::LC_MEASUREMENT_MASK, MEASUREMENT, |m| m.first() != Some(&1)).unwrap_or(true) as u8,
    });
    [Degrees::C, Degrees::F, Degrees::K][n.min(2) as usize]
}

/// A temperature in the picked unit, whole degrees: "72°F", "22°C", "295 K".
pub fn temperature(fahrenheit: f64) -> String {
    written(fahrenheit, degrees())
}

fn written(fahrenheit: f64, unit: Degrees) -> String {
    let celsius = (fahrenheit - 32.0) / 1.8;
    match unit {
        Degrees::F => format!("{}°F", fahrenheit.round() as i64),
        Degrees::C => format!("{}°C", celsius.round() as i64),
        Degrees::K => format!("{} K", (celsius + 273.15).round() as i64),
    }
}

/// Data sizes in steps of 1024 (KiB, MiB): the pick; else 1000 (kB, MB).
pub fn binary() -> bool {
    kept(&BINARY, || (saved(DATA_SIZE).as_deref() == Some("binary")) as u8) == 1
}

/// GNOME's "simple" size (`g_format_size`): "1 byte", "512 bytes", then one decimal,
/// "4.2 kB" or, binary, "4.1 KiB".
pub fn size(bytes: u64) -> String {
    sized(bytes, binary())
}

fn sized(bytes: u64, binary: bool) -> String {
    let (step, units) = if binary { (1024.0, ["KiB", "MiB", "GiB", "TiB", "PiB"]) } else { (1000.0, ["kB", "MB", "GB", "TB", "PB"]) };
    match bytes {
        1 => "1 byte".into(),
        n if (n as f64) < step => format!("{n} bytes"),
        n => {
            let mut v = n as f64 / step;
            let mut unit = 0;
            // 999.96 kB reads "1.0 MB", never "1000.0 kB".
            while v >= step - 0.05 && unit < 4 {
                v /= step;
                unit += 1;
            }
            format!("{v:.1} {}", units[unit])
        }
    }
}

/// `item` of this PC's own region (LANG / LC_*), read on a locale of its own so the
/// program's (`setlocale`) is left alone; none when glibc can't make one.
fn region<T>(mask: libc::c_int, item: libc::nl_item, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
    // SAFETY: the locale is checked before use and freed once; nl_langinfo_l's string
    // belongs to it and is read before it is freed.
    unsafe {
        let locale = libc::newlocale(mask, c"".as_ptr(), std::ptr::null_mut());
        if locale.is_null() {
            return None;
        }
        let out = read(CStr::from_ptr(libc::nl_langinfo_l(item, locale)).to_bytes());
        libc::freelocale(locale);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_gnome_writes_them() {
        assert_eq!(sized(1, false), "1 byte");
        assert_eq!(sized(512, false), "512 bytes");
        assert_eq!(sized(4_200, false), "4.2 kB");
        assert_eq!(sized(999_960, false), "1.0 MB");
        assert_eq!(sized(1000, true), "1000 bytes");
        assert_eq!(sized(4_200, true), "4.1 KiB");
        assert_eq!(sized(5 << 30, true), "5.0 GiB");
    }

    #[test]
    fn temperatures_in_each_unit() {
        assert_eq!(written(71.96, Degrees::F), "72°F");
        assert_eq!(written(71.96, Degrees::C), "22°C");
        assert_eq!(written(71.96, Degrees::K), "295 K");
        assert_eq!(written(31.5, Degrees::C), "0°C");
    }

    #[test]
    fn the_us_region_reads_twelve_hours_and_fahrenheit() {
        // SAFETY: before any other thread of this test reads the locale variables.
        unsafe { std::env::set_var("LC_ALL", "en_US.UTF-8") };
        if region(libc::LC_TIME_MASK, libc::T_FMT, |_| ()).is_none() {
            return; // en_US not built on this PC
        }
        assert_eq!(region(libc::LC_MEASUREMENT_MASK, MEASUREMENT, |m| m.first().copied()), Some(Some(2)));
        assert!(region(libc::LC_TIME_MASK, libc::T_FMT, |f| f == b"%r").unwrap());
    }
}
