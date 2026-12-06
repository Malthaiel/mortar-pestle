//! What our windowless programs share (mp-voice, mp-scribe), each piece moved here with its
//! second user (Scribe plan step 3, 2026-12-05): the XDG folders, a desktop notice, a page
//! read as a list, and Scribe's job file (`scribe`), which the shell's Scribe tab reads.

use std::path::PathBuf;

/// An XDG folder: `var`, else `default` under the home folder.
pub fn xdg(var: &str, default: &str) -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(default);
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(home)
}

/// A desktop notice from `app` (mp-shell serves them), in place of notice `replaces` when not
/// 0; its id, 0 when it failed (said on stderr). mp-voice's, moved here for mp-scribe.
pub fn notice(app: &str, replaces: u32, summary: &str, body: &str) -> u32 {
    let sent = zbus::block_on(async {
        let bus = zbus::Connection::session().await?;
        let hints = std::collections::HashMap::<&str, zbus::Variant>::new();
        let call = (app, replaces, "", summary, body, Vec::<&str>::new(), hints, -1i32);
        bus.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &call).await?.body().deserialize::<u32>()
    });
    sent.unwrap_or_else(|e| {
        eprintln!("{app}: notice: {e}");
        0
    })
}

/// A page read as a list, one entry a line (as anyone writes a list in a note): its front
/// matter and headings skipped, list marks and ticks taken off, a line with commas several
/// entries. A dictionary's words (mp-voice's model leans toward them), a group's names
/// (mp-scribe: the first is him, the mic track's voice).
pub fn entries(page: &str) -> Vec<String> {
    let mut lines = page.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim_end() == "---") {
        lines.next();
        lines.by_ref().find(|l| l.trim_end() == "---");
    }
    let mut out = Vec::new();
    for line in lines {
        let mut l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        l = l.strip_prefix(['-', '*', '+']).map_or(l, str::trim_start);
        if let Some((_, rest)) = l.split_once(". ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            l = rest.trim_start();
        }
        for tick in ["[ ] ", "[x] ", "[X] "] {
            l = l.strip_prefix(tick).unwrap_or(l);
        }
        out.extend(l.split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from));
    }
    out
}

/// Scribe's jobs (Scribe plan step 3): `mp-scribe run` keeps each recording's job in a file
/// of its own and the shell's Scribe tab reads it (watching `folder`), never guessing: while
/// it runs, its step and the pieces of talk turned into words (counted off the engine's own
/// files as it writes them); then the words page it wrote, or why it stopped. Kept past a
/// restart, so a job done still shows Done after the pages' folder changes.
pub mod scribe {
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};

    #[derive(Debug, Clone, PartialEq)]
    pub enum Job {
        /// mp-scribe `pid` on it: its step's words, the pieces done of all (0 of 0 until the
        /// words start).
        Running {
            pid: u32,
            step: String,
            done: usize,
            of: usize,
        },
        /// The words page.
        Done(PathBuf),
        Failed(String),
    }

    pub fn folder() -> PathBuf {
        super::xdg("XDG_STATE_HOME", ".local/state").join("mp-scribe/jobs")
    }

    /// A recording's job file: its file's name with `.json` added (Scribe's recordings all
    /// sit in one folder, so a name is one recording).
    pub fn file(recording: &Path) -> PathBuf {
        let mut name = recording.file_name().unwrap_or_default().to_os_string();
        name.push(".json");
        folder().join(name)
    }

    pub fn write(recording: &Path, job: &Job) -> Result<(), String> {
        let path = file(recording);
        mp_save::save(&path, text(job)).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// A recording's job as its file says it; none with no file. A running job whose
    /// program is gone (a crash, the computer restarted) failed; a done one whose words page
    /// is gone is none again.
    pub fn read(recording: &Path) -> Option<Job> {
        match parse(&std::fs::read_to_string(file(recording)).ok()?)? {
            Job::Running { pid, .. } if !running(pid) => Some(Job::Failed("Stopped before the words were done".into())),
            Job::Done(page) if !page.is_file() => None,
            job => Some(job),
        }
    }

    fn text(job: &Job) -> String {
        match job {
            Job::Running { pid, step, done, of } => json!({"pid": pid, "step": step, "done": done, "of": of}),
            Job::Done(page) => json!({"page": page.to_string_lossy()}),
            Job::Failed(why) => json!({"error": why}),
        }
        .to_string()
    }

    fn parse(text: &str) -> Option<Job> {
        let v: Value = serde_json::from_str(text).ok()?;
        if let Some(page) = v["page"].as_str() {
            return Some(Job::Done(PathBuf::from(page)));
        }
        if let Some(why) = v["error"].as_str() {
            return Some(Job::Failed(why.to_string()));
        }
        let n = |key: &str| v[key].as_u64().map(|n| n as usize);
        Some(Job::Running { pid: v["pid"].as_u64()? as u32, step: v["step"].as_str()?.to_string(), done: n("done")?, of: n("of")? })
    }

    /// Whether `pid` is an mp-scribe still running (a pid is reused after a restart).
    fn running(pid: u32) -> bool {
        std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim_end() == "mp-scribe")
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_job_reads_back_as_written() {
            for job in [Job::Running { pid: 7, step: "Getting Words".into(), done: 3, of: 73 }, Job::Done("/a/b - Words.md".into()), Job::Failed("out of memory".into())] {
                assert_eq!(parse(&text(&job)), Some(job));
            }
            assert_eq!(parse("{}"), None);
            assert!(!running(u32::MAX), "no such program");
            assert_eq!(file(Path::new("/v/Recording from x.mkv")).file_name().unwrap(), "Recording from x.mkv.json");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_is_its_entries() {
        let page = "---\ntags: words\n---\n# Deadlock\n\n- Lady Geist\n* Mo & Krill\n1. McGinnis\n- [ ] Vindicta\nHaze, Ivy\n";
        assert_eq!(super::entries(page), ["Lady Geist", "Mo & Krill", "McGinnis", "Vindicta", "Haze", "Ivy"]);
        assert!(super::entries("---\na: b\n---\n").is_empty());
    }
}
