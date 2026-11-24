//! The desktop's parts a switch in Settings turns off (Calendar Panel step 6; the music
//! player next, Music Window step 3). Each is on unless its `<name>-off` file sits in
//! `~/.config/mp-ui/` (on by default: his zero-setup rule). Settings' Panels page writes
//! it, then taps (`mp-theme tap`); mp-shell reads it at start and on each tap
//! (`colours::changes`).

use std::io;
use std::path::PathBuf;

/// The left panel: its edge strips, Super+C, the clock menu's days and the reminders.
pub const CALENDAR: &str = "calendar";

fn file(part: &str) -> PathBuf {
    crate::colours::config_dir().join(format!("mp-ui/{part}-off"))
}

pub fn on(part: &str) -> bool {
    !file(part).exists()
}

pub fn set(part: &str, on: bool) -> io::Result<()> {
    let file = file(part);
    if on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        };
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, "")
}
