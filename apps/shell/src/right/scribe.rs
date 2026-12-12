//! The right panel's Scribe tab (Scribe plan steps 2-3, his picks 2026-12-05): it records
//! a game call and turns it into a words page (`mp-scribe`). Three `card::section` boxes:
//! - Record: its state (Ready, Starting, Recording for 1:05, Paused at 1:05: the camera's
//!   words) over Audio | Video, Caelestia's quick toggles (`press::row`, each button
//!   `Width::Fill`, pictures only) at Material's small button (40 tall, pictures 20, round,
//!   8 while held, 12 while on). Video picks a screen (a click) or an area (a drag) first.
//!   While one runs: Pause (Play, lit, while paused) | Stop. The recorder is `record.rs`'s
//!   (`record::scribe`: three sound tracks, mic / Discord / the rest), followed by
//!   `capture.rs` beside the camera's; the shell asks for it (`main.rs`, `Msg::Record`).
//! - Setup: Group, Instructions, AI and Folder, Material's segmented list
//!   (`press::segmented`, the calendar's details page's): the group (a page, one name a
//!   line, the first him: the mic's voice) and the instructions (a page, Claude's system
//!   prompt; None: words only) each from a page list at the pointer (`Pages`, the
//!   dictionaries' code), the AI a list of Claude's models (`mp_job::scribe::MODELS`), the
//!   folder words pages go to from the Open window (until one is picked, beside the
//!   recordings).
//! - Jobs: Scribe's recordings (`record::scribes`), newest first: when, its length
//!   (ffprobe, read once a file and kept while the shell runs) and its state, read off its
//!   job file (`mp_job::scribe`, written by mp-scribe; never guessed): Ready (Run), the
//!   step it is on over Material's progress bar (`mp_ui::progress`: the pieces of talk
//!   done, empty while nothing can be counted yet, his pick 2026-12-05; AI Writing while
//!   Claude writes), Done (Open: the words page in the Notes tab, his pick; Answer: Claude's
//!   last answer there, and Run Again: Claude only, with the instructions and model picked
//!   now, greyed with no instructions: step 5, his picks 2026-12-06; a new answer shows in
//!   the Notes tab by itself, once), Error and why (Run again); Recording for the
//!   one being made, Starting for one asked for. One job at a time: Run greyed while one
//!   runs. Re-read when either folder changes (`watch`).
//! - Naming (step 4, his picks 2026-12-06): a job run with a group whose Discord voices the
//!   group's saved prints did not all name says Name Voices and grows open (`mp_ui::grow`)
//!   on each unknown voice: its number over its first words, Play (5 seconds of its own
//!   talk, in mpv) and its name button (a list at the pointer: the group's names, Someone
//!   Else typed in a text field under it and added to the group page, Skip). Once all are
//!   settled, Names beside Open grows it open on every voice, a new pick changing the page.
//!   Picks go through `mp-scribe name`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use iced::widget::{Id, column, container, image, row, text};
use iced::{Alignment, Element, Length, Pixels};
use mp_job::scribe as job;
use mp_ui::bar::{self, Bar};
use mp_ui::colours::Colours;
use mp_ui::icon::Pair;
use mp_ui::press::{self, Look, Width};
use mp_ui::style::{BODY_MEDIUM, BODY_SMALL, CORNER_FULL, CORNER_MEDIUM, CORNER_SMALL, ICON_LG, Role, SECTION_GAP, SPACE_100, SPACE_150};
use mp_ui::{REGULAR, ask, card, field, grow, progress, scroll};

use super::{CARD_PAD, Msg, Panel};
use crate::record::{self, Live};

/// A recording in the Jobs list: its file, "Recording at <when>", its length in ms once
/// read, its job as its file says (none: never run).
#[derive(Debug, Clone)]
pub struct Job {
    pub path: PathBuf,
    pub when: String,
    pub length: Option<u64>,
    pub job: Option<job::Job>,
}

/// Someone Else's text field.
pub fn typing() -> Id {
    Id::new("scribe-name")
}

/// The Type a Group pop-up's two fields.
pub fn group_name() -> Id {
    Id::new("scribe-group-name")
}

pub fn group_names() -> Id {
    Id::new("scribe-group-names")
}

/// Type a Group (his ask 2026-12-06), Material's dialog centred over the tab under its dim
/// (`ask::card`, `ask::over`): the group's name and its names (you first, commas between:
/// `entries` reads a line with commas as several), Cancel and Save (greyed till both hold
/// words). A click off it is Cancel. Drawn in the tab, not on the panel's menu layer at the
/// pointer: `ask::under` floats (iced's overlay), and the side panel's sheets
/// (`popout.rs`) draw no overlays, so a card placed so was never seen while its click-off
/// layer still took the clicks (his find 2026-12-06: "nothing happens").
fn new_group<'a>(p: &'a Panel, (name, names): &'a (String, String), c: Colours) -> Element<'a, Msg> {
    let name_line = field::bare("", name, &c).id(group_name()).on_input(Msg::GroupName).on_submit(Msg::GroupNext);
    let names_line = field::bare("", names, &c).id(group_names()).on_input(Msg::GroupNames).on_submit(Msg::GroupSave);
    let inside = column![field::boxed("Group Name", name_line, p.group_error.clone().map(|e| (e, true)), ask::ground(&c), &c), field::boxed("Names", names_line, Some(("You first, commas between".into(), false)), ask::ground(&c), &c),]
        .spacing(SPACE_150);
    let ready = !name.trim().is_empty() && !mp_job::entries(names).is_empty();
    let choices = vec![ask::choice("Cancel", ask::Kind::Text, Some(Msg::GroupCancel), &c), ask::choice("Save", ask::Kind::Filled, ready.then_some(Msg::GroupSave), &c)];
    let title = if p.editing.is_some() { "Edit Group" } else { "Type a Group" };
    ask::over(ask::card(title, None, Some(inside.into()), choices, &c), Msg::GroupCancel, &c)
}

/// How long a Run waits for its job file to change (mp-scribe writes it first thing,
/// through niri's start: well under a second) before it gives up and Run comes back.
pub const STARTS: Duration = Duration::from_secs(5);

/// Whether `recording`'s job file changed from `before` (when it was last written; none: no
/// file) within `STARTS` (blocking: off the drawing thread). A Run removes the file first;
/// Run Again's job is already there, Done.
pub fn started(recording: &Path, before: Option<SystemTime>) -> bool {
    let (file, began) = (job::file(recording), Instant::now());
    while began.elapsed() < STARTS {
        if std::fs::metadata(&file).and_then(|m| m.modified()).ok() != before {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Lengths read, by file, with when that file last changed: kept while the shell runs.
pub type Lengths = HashMap<PathBuf, (SystemTime, u64)>;

/// Scribe's recordings, newest first (its folder made if missing, so it can be watched),
/// each length from `known` as the file is now, else read when `probe` (a file still being
/// written reads again once it is done). With `probe` blocking: off the drawing thread.
pub fn read(mut known: Lengths, probe: bool) -> (Vec<Job>, Lengths) {
    for folder in [record::scribe_folder(), job::folder()] {
        let _ = std::fs::create_dir_all(folder);
    }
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
            let job = job::read(&s.path);
            Job { path: s.path, when: s.when, length, job }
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

/// The tab: Record, Setup, then Jobs filling the rest. `live`: Scribe's recording and its
/// file; `starting`: one asked for, not yet seen.
pub fn view<'a>(p: &'a Panel, live: Option<(Live, &'a Path)>, starting: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    // Material's roles in the words font's Regular (`mp_ui::REGULAR`), as the calendar's details.
    let words = |w: String, r: Role, colour| text(w).size(r.size).font(REGULAR).line_height(Pixels(r.line)).color(colour);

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

    let group = p.groups.picked.as_deref().map_or("None".to_string(), super::name);
    let folder = p.folder.as_deref().and_then(Path::file_name).map_or("Beside the Recordings".to_string(), |f| f.to_string_lossy().into_owned());
    let instructions = p.instructions.picked.as_deref().map_or("None".to_string(), super::name);
    let model = job::model(Some(&p.model)).0.to_string();
    let rows = vec![
        ("Group", press::value(group, &c), Some(Msg::Group)),
        ("Instructions", press::value(instructions, &c), Some(Msg::Instructions)),
        ("AI", press::value(model, &c), Some(Msg::Model)),
        ("Folder", press::value(folder, &c), Some(Msg::Folder)),
    ];
    let setup = press::segmented(rows, &c);
    let setup = card::section(container(setup).padding(CARD_PAD).width(Length::Fill), &c);

    let jobs: Element<'a, Msg> = if p.jobs.is_empty() {
        mp_ui::empty::view(mp_ui::empty::Kind::Nothing, "No recordings yet", &c)
    } else {
        let busy = p.busy();
        let rows = p.jobs.iter().map(|j| {
            let now = live.is_some_and(|(_, file)| file == j.path);
            let with_length = |state: &str| j.length.map_or(state.to_string(), |ms| format!("{} · {state}", record::clock(ms)));
            let run = || vec![bar::picture(&pictures.run, (!busy).then(|| Msg::Run(j.path.clone())))];
            // Its state, its bar's share while it runs, its buttons.
            let (state, share, buttons) = match &j.job {
                _ if now => ("Recording".to_string(), None, vec![]),
                _ if p.launching.as_ref() == Some(&j.path) => ("Starting".to_string(), Some(0.0), vec![]),
                None => (with_length("Ready"), None, run()),
                Some(job::Job::Running { step, done, of, .. }) => (step.clone(), Some(if *of > 0 { *done as f32 / *of as f32 } else { 0.0 }), vec![]),
                // Claude writing: nothing to count, so the bar sits empty (his pick 2026-12-05).
                Some(job::Job::Done(job::Done { writing: Some(_), .. })) => ("AI Writing".to_string(), Some(0.0), vec![]),
                Some(job::Job::Done(job::Done { page, voices, answer, .. })) => {
                    let waiting = voices.iter().any(|v| v.open);
                    let mut buttons = vec![bar::picture(&pictures.open, Some(Msg::Open(page.clone())))];
                    if let Some(answer) = answer {
                        buttons.push(bar::picture(&pictures.answer, Some(Msg::Open(answer.clone()))));
                    }
                    if !voices.is_empty() && !waiting {
                        buttons.push(bar::picture(&pictures.name, Some(Msg::Names(j.path.clone()))).lit(p.naming.as_ref() == Some(&j.path)));
                    }
                    // Claude only, the words kept; once the voices are named (his picks).
                    if !waiting {
                        buttons.push(bar::picture(&pictures.again, (!busy && p.instructions.picked.is_some()).then(|| Msg::Again(j.path.clone()))));
                    }
                    (with_length(if waiting { "Name Voices" } else { "Done" }), None, buttons)
                }
                Some(job::Job::Failed(why)) => (format!("Error · {why}"), None, run()),
            };
            let named = column![words(j.when.clone(), BODY_MEDIUM, c.on_surface), words(state, BODY_SMALL, c.on_surface_variant)].width(Length::Fill);
            let top = row![named].push((!buttons.is_empty()).then(|| Bar::new(buttons, None, &c))).spacing(SPACE_150).align_y(Alignment::Center);
            let mut job = column![top].spacing(SPACE_100);
            if let Some(share) = share {
                job = job.push(progress::bar(share, &c));
            }
            if let Some(job::Job::Done(job::Done { voices, .. })) = &j.job
                && !voices.is_empty()
            {
                let all = p.naming.as_ref() == Some(&j.path);
                job = job.push(grow::grow(naming(p, &j.path, voices, all, c), all || voices.iter().any(|v| v.open)));
            }
            job.into()
        });
        scroll::list(column(rows).spacing(SPACE_150).width(Length::Fill), c).height(Length::Fill).into()
    };
    let jobs = card::section(container(jobs).padding(CARD_PAD).width(Length::Fill).height(Length::Fill), &c);
    let tab = column![record, setup, jobs].spacing(SECTION_GAP).height(Length::Fill);
    match &p.new_group {
        Some(typed) => iced::widget::stack![tab, new_group(p, typed, c)].into(),
        None => tab.into(),
    }
}

/// A done job's voices to name: each name the page shows once (voices given one name are
/// one), only those waiting unless `all` (its Names button). Each: the name over its first
/// words, Play and the name button; Someone Else's text field under the one being typed.
fn naming<'a>(p: &'a Panel, recording: &'a Path, voices: &'a [job::Voice], all: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    let words = |w: &'a str, r: Role, colour| text(w).size(r.size).font(REGULAR).line_height(Pixels(r.line)).color(colour);
    let mut shown: Vec<&job::Voice> = Vec::new();
    for v in voices {
        if !shown.iter().any(|s| s.shown == v.shown) && (all || voices.iter().any(|o| o.shown == v.shown && o.open)) {
            shown.push(v);
        }
    }
    let rows = shown.into_iter().map(|v| {
        let clip = job::voices(recording).join(format!("{}.wav", v.label));
        let buttons = vec![bar::picture(&pictures.play, Some(Msg::Hear(clip))), bar::picture(&pictures.name, Some(Msg::NameList(recording.to_path_buf(), v.shown.clone())))];
        let named = column![words(&v.shown, BODY_MEDIUM, c.on_surface), words(&v.said, BODY_SMALL, c.on_surface_variant)].width(Length::Fill);
        let top = row![named, Bar::new(buttons, None, &c)].spacing(SPACE_150).align_y(Alignment::Center);
        let typed = p.typed.as_deref().filter(|_| p.voice.as_ref().is_some_and(|(r, s)| r == recording && *s == v.shown));
        match typed {
            Some(typed) => {
                let line = field::bare("", typed, &c).id(typing()).on_input(Msg::NameTyped).on_submit(Msg::NameDone);
                column![top, field::boxed("Name", line, None, mp_ui::card::seen(&c), &c)].spacing(SPACE_150).into()
            }
            None => top.into(),
        }
    });
    column(rows).spacing(SPACE_150).width(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_has_no_length() {
        assert_eq!(length(Path::new("/nonexistent/x.mkv")), None);
    }
}
