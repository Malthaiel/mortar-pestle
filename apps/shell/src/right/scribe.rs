//! The right panel's Scribe tab (Scribe plan step 2, his picks 2026-12-05): it records a
//! game call to be turned into words (`mp-scribe`, step 3 on). Two `card::section` boxes
//! so far (Setup comes with step 3):
//! - Record: its state (Ready, Starting, Recording for 1:05, Paused at 1:05: the camera's
//!   words) over Audio | Video, Caelestia's quick toggles (`press::row`, each button
//!   `Width::Fill`, pictures only) at Material's small button (40 tall, pictures 20, round,
//!   8 while held, 12 while on). Video picks a screen (a click) or an area (a drag) first.
//!   While one runs: Pause (Play, lit, while paused) | Stop. The recorder is `record.rs`'s
//!   (`record::scribe`: three sound tracks, mic / Discord / the rest), followed by
//!   `capture.rs` beside the camera's; the shell asks for it (`main.rs`, `Msg::Record`).
//! - Jobs: Scribe's recordings (`record::scribes`), newest first: when, its length
//!   (ffprobe, read once a file and kept while the shell runs) and its state, Ready, or
//!   Recording for the one being made. Re-read when its folder changes (`watch`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use iced::widget::{column, container, image, text};
use iced::{Element, Length, Pixels};
use mp_ui::colours::Colours;
use mp_ui::icon::Pair;
use mp_ui::press::{self, Look, Width};
use mp_ui::style::{BODY_MEDIUM, BODY_SMALL, CORNER_FULL, CORNER_MEDIUM, CORNER_SMALL, ICON_LG, Role, SECTION_GAP, SPACE_150};
use mp_ui::{MEDIUM, ask, card, scroll};

use super::{CARD_PAD, Msg, Panel};
use crate::record::{self, Live};

/// A recording in the Jobs list: its file, "Recording at <when>", its length in ms once read.
#[derive(Debug, Clone)]
pub struct Job {
    pub path: PathBuf,
    pub when: String,
    pub length: Option<u64>,
}

/// Lengths read, by file, with when that file last changed: kept while the shell runs.
pub type Lengths = HashMap<PathBuf, (SystemTime, u64)>;

/// Scribe's recordings, newest first (its folder made if missing, so it can be watched),
/// each length from `known` as the file is now, else read when `probe` (a file still being
/// written reads again once it is done). With `probe` blocking: off the drawing thread.
pub fn read(mut known: Lengths, probe: bool) -> (Vec<Job>, Lengths) {
    let _ = std::fs::create_dir_all(record::scribe_folder());
    let jobs: Vec<Job> = record::scribes()
        .into_iter()
        .map(|s| {
            let modified = std::fs::metadata(&s.path).and_then(|m| m.modified()).ok();
            let length = match (modified, known.get(&s.path)) {
                (Some(m), Some(&(at, ms))) if at == m => Some(ms),
                (Some(m), _) if probe => length(&s.path).inspect(|&ms| {
                    known.insert(s.path.clone(), (m, ms));
                }),
                _ => None,
            };
            Job { path: s.path, when: s.when, length }
        })
        .collect();
    if probe {
        known.retain(|path, _| jobs.iter().any(|j| j.path == *path));
    }
    (jobs, known)
}

/// A recording's length in ms, as ffprobe reads it (none while it is being written: no
/// length in its head yet).
fn length(file: &Path) -> Option<u64> {
    let out = mp_child::child(Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(file)).output().ok()?;
    let secs: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some((secs * 1000.0).round() as u64)
}

/// The tab: Record over Jobs, Jobs filling the rest. `live`: Scribe's recording and its
/// file; `starting`: one asked for, not yet seen.
pub fn view<'a>(p: &'a Panel, live: Option<(Live, &'a Path)>, starting: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    // Material's roles in Rubik Medium (his call 2026-12-04), as the calendar's details.
    let words = |w: String, r: Role, colour| text(w).size(r.size).font(MEDIUM).line_height(Pixels(r.line)).color(colour);

    // A quick toggle: lit while `on`, greyed with no message.
    let button = |picture: &Pair, on: bool, msg: Option<Msg>| {
        let (face, ink) = match (msg.is_some(), on) {
            (false, _) => c.greyed(),
            (true, true) => (c.primary, c.on_primary),
            (true, false) => (c.secondary_container, c.on_secondary_container),
        };
        let picture = image(picture.tinted(ICON_LG, ink)).width(ICON_LG as f32).height(ICON_LG as f32);
        let look = Look { face, words: ink, rest: [if on { CORNER_MEDIUM } else { CORNER_FULL }; 4], held: Some([CORNER_SMALL; 4]) };
        press::item(picture, look, msg, Width::Fill)
    };
    let (state, buttons) = match live {
        Some((l, _)) => {
            let time = record::clock(l.filmed(record::now_ms()));
            let state = if l.paused() { format!("Paused at {time}") } else { format!("Recording for {time}") };
            (state, vec![button(if l.paused() { &pictures.play } else { &pictures.pause }, l.paused(), Some(Msg::Pause)), button(&pictures.stop, false, Some(Msg::Stop))])
        }
        None => {
            let go = |video| (!starting).then_some(Msg::Record(video));
            ((if starting { "Starting" } else { "Ready" }).to_string(), vec![button(&pictures.mic, false, go(false)), button(&pictures.video, false, go(true))])
        }
    };
    let record = column![words(state, BODY_MEDIUM, c.on_surface_variant), press::row(buttons, ask::BUTTON)].spacing(SPACE_150);
    let record = card::section(container(record).padding(CARD_PAD).width(Length::Fill), &c);

    let jobs: Element<'a, Msg> = if p.jobs.is_empty() {
        mp_ui::empty::view(mp_ui::empty::Kind::Nothing, "No recordings yet", &c)
    } else {
        let rows = p.jobs.iter().map(|j| {
            let now = live.is_some_and(|(_, file)| file == j.path);
            let state = match (now, j.length) {
                (true, _) => "Recording".to_string(),
                (false, Some(ms)) => format!("{} · Ready", record::clock(ms)),
                (false, None) => "Ready".to_string(),
            };
            column![words(j.when.clone(), BODY_MEDIUM, c.on_surface), words(state, BODY_SMALL, c.on_surface_variant)].into()
        });
        scroll::list(column(rows).spacing(SPACE_150).width(Length::Fill), c).height(Length::Fill).into()
    };
    let jobs = card::section(container(jobs).padding(CARD_PAD).width(Length::Fill).height(Length::Fill), &c);
    column![record, jobs].spacing(SECTION_GAP).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_has_no_length() {
        assert_eq!(length(Path::new("/nonexistent/x.mkv")), None);
    }
}
