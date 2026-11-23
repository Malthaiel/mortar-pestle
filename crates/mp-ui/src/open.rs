//! A file opened with its usual program, the freedesktop way GNOME's GIO follows:
//! its type (the name's, else "text" when its start reads as text), the type's
//! program from `mimeapps.list` ([Default Applications], then [Added Associations])
//! in the user's then the system's folders, then the programs' own claims
//! (`mimeinfo.cache`), trying the type's parents after (a Rust file opens as plain
//! text). The program's `Exec` line gets the file in place of its field codes and
//! starts through niri's `Spawn` (`niri::spawn`), as the Start menu starts programs, so
//! it is niri's child, not ours. `Terminal=true` runs inside foot.
//!
//! A type from a name alone (nothing read from the file while a folder lists):
//! shared-mime-info's `/usr/share/mime/globs2` (`weight:type:glob[:flags]`, highest
//! weight first), its simple globs only (`*.ext` and whole names), the longest
//! matching end winning (the shared-mime-info spec).
//!
//! The File Explorer's, moved here when Notes became its second user (M&P Notes plan
//! step 1: a PDF picked in its side list); the desktop entries themselves are read by
//! `desktop`, as the Start menu reads them.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::desktop::{self, Entry};
use crate::niri;

#[derive(Default)]
struct Globs {
    /// `*.tar.gz` -> its type, lower case unless the glob says it cares (`cs`).
    ends: HashMap<String, &'static str>,
    ends_cased: HashMap<String, &'static str>,
    names: HashMap<String, &'static str>,
    names_cased: HashMap<String, &'static str>,
}

fn globs() -> &'static Globs {
    static GLOBS: OnceLock<Globs> = OnceLock::new();
    GLOBS.get_or_init(|| {
        let mut g = Globs::default();
        let Ok(text) = std::fs::read_to_string("/usr/share/mime/globs2") else { return g };
        // Read once for the program's life: the types stay, borrowed for good.
        let text: &'static str = Box::leak(text.into_boxed_str());
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut parts = line.splitn(4, ':');
            let (Some(_weight), Some(mime), Some(glob)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let cased = parts.next().is_some_and(|f| f.split(',').any(|f| f == "cs"));
            if let Some(end) = glob.strip_prefix("*.") {
                if end.contains(['*', '?', '[']) {
                    continue;
                }
                // The file lists the heaviest first: the first seen keeps the end.
                if cased {
                    g.ends_cased.entry(end.to_string()).or_insert(mime);
                } else {
                    g.ends.entry(end.to_lowercase()).or_insert(mime);
                }
            } else if !glob.contains(['*', '?', '[']) {
                if cased {
                    g.names_cased.entry(glob.to_string()).or_insert(mime);
                } else {
                    g.names.entry(glob.to_lowercase()).or_insert(mime);
                }
            }
        }
        g
    })
}

/// The type a name says, or none (no known end).
pub fn mime(name: &str) -> Option<&'static str> {
    let g = globs();
    if let Some(m) = g.names_cased.get(name).or_else(|| g.names.get(&name.to_lowercase())) {
        return Some(m);
    }
    // From the first dot on: the longest end first.
    for (i, _) in name.match_indices('.') {
        let end = &name[i + 1..];
        if end.is_empty() {
            continue;
        }
        if let Some(m) = g.ends_cased.get(end) {
            return Some(m);
        }
        if let Some(m) = g.ends.get(&end.to_lowercase()) {
            return Some(m);
        }
    }
    None
}

/// A type's parents (`/usr/share/mime/subclasses`: `child parent` a line), for a
/// program that opens the parent (a Rust file opens as plain text).
pub fn parents(m: &str) -> Vec<&'static str> {
    static SUB: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    let sub = SUB.get_or_init(|| {
        let Ok(text) = std::fs::read_to_string("/usr/share/mime/subclasses") else { return Vec::new() };
        let text: &'static str = Box::leak(text.into_boxed_str());
        text.lines().filter_map(|l| l.split_once(' ')).collect()
    });
    let mut out: Vec<&'static str> = Vec::new();
    let mut at = vec![m.to_string()];
    while let Some(m) = at.pop() {
        for (child, parent) in sub {
            if *child == m && !out.contains(parent) {
                out.push(parent);
                at.push(parent.to_string());
            }
        }
    }
    out
}

/// A type's description, as GIO's `g_content_type_get_description` reads it: the
/// first (untranslated) `<comment>` of shared-mime-info's `<type>.xml`; none for an
/// unknown type.
fn describe(mime: &str) -> Option<String> {
    if mime == "application/octet-stream" {
        return None;
    }
    let xml = desktop::data_dirs().into_iter().find_map(|d| std::fs::read_to_string(d.join("mime").join(format!("{mime}.xml"))).ok());
    let said = xml
        .as_deref()
        .and_then(|x| x.split_once("<comment>"))
        .and_then(|(_, rest)| rest.split_once("</comment>"))
        .map(|(c, _)| c.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&apos;", "'").replace("&quot;", "\""));
    Some(said.unwrap_or_else(|| mime.to_string()))
}

/// GNOME Files' words for a file no program opens (`show_unhandled_type_error`).
fn unhandled(mime: &str) -> String {
    match describe(mime) {
        Some(kind) => format!("There is no app installed for \u{201c}{kind}\u{201d} files"),
        None => "The file is of an unknown type".into(),
    }
}

/// The program for a type: its own, else its parents', else plain text's for text.
fn program(mime: &str) -> Option<Entry> {
    let mut types = vec![mime];
    types.extend(parents(mime));
    if mime.starts_with("text/") && !types.contains(&"text/plain") {
        types.push("text/plain");
    }
    let entries = desktop::entries();
    types.iter().flat_map(|m| programs(m)).find_map(|id| Entry::find(&id, &entries))
}

/// Files by the program that opens them, in the order first met (GNOME Files'
/// `make_activation_parameters`), each type looked up once; those no program
/// opens, as (name, GNOME's words why).
pub fn group(paths: &[PathBuf]) -> (Vec<(Entry, Vec<PathBuf>)>, Vec<(String, String)>) {
    let mut by_type: HashMap<&'static str, Option<usize>> = HashMap::new();
    let (mut groups, mut errors): (Vec<(Entry, Vec<PathBuf>)>, Vec<(String, String)>) = (Vec::new(), Vec::new());
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mime = mime(&name).unwrap_or_else(|| sniff(path));
        let at = match by_type.get(mime) {
            Some(&at) => at,
            None => {
                let at = program(mime).map(|d| match groups.iter().position(|(g, _)| g.file == d.file) {
                    Some(i) => i,
                    None => {
                        groups.push((d, Vec::new()));
                        groups.len() - 1
                    }
                });
                by_type.insert(mime, at);
                at
            }
        };
        match at {
            Some(i) => groups[i].1.push(path.clone()),
            None => errors.push((name, unhandled(mime))),
        }
    }
    (groups, errors)
}

/// Starts each program: once with all its files when its `Exec` takes a list
/// (`%F`, `%U`), else once a file (GIO's way); what failed, as (its first file's
/// name, why).
pub fn start(groups: Vec<(Entry, Vec<PathBuf>)>) -> Vec<(String, String)> {
    let mut errors = Vec::new();
    for (d, files) in groups {
        let runs: Vec<Vec<PathBuf>> = if d.takes_many() { vec![files] } else { files.into_iter().map(|f| vec![f]).collect() };
        for run in runs {
            if let Err(e) = niri::spawn(d.command(&run)) {
                errors.push((run[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), e));
            }
        }
    }
    errors
}

/// No known end: text if its first 1 KB is clean UTF-8 with no zero byte.
fn sniff(path: &Path) -> &'static str {
    let mut head = [0u8; 1024];
    let n = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    let head = &head[..n];
    let text = !head.contains(&0) && (std::str::from_utf8(head).is_ok() || std::str::from_utf8(&head[..n.saturating_sub(3)]).is_ok());
    if text { "text/plain" } else { "application/octet-stream" }
}

/// The programs for a type, in the spec's order, each once.
fn programs(mime: &str) -> Vec<String> {
    let config = desktop::xdg("XDG_CONFIG_HOME", ".config");
    let config_dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    let mut lists: Vec<PathBuf> = vec![config.join("mimeapps.list")];
    lists.extend(config_dirs.split(':').map(|d| PathBuf::from(d).join("mimeapps.list")));
    lists.extend(desktop::data_dirs().into_iter().map(|d| d.join("applications/mimeapps.list")));
    let mut out: Vec<String> = Vec::new();
    let mut add = |ids: &str| {
        for id in ids.split(';').filter(|s| !s.is_empty()) {
            if !out.iter().any(|o| o == id) {
                out.push(id.to_string());
            }
        }
    };
    let read = |file: &Path| std::fs::read_to_string(file).unwrap_or_default();
    for name in ["Default Applications", "Added Associations"] {
        for file in &lists {
            add(desktop::group(&read(file), name).get(mime).unwrap_or(&""));
        }
    }
    for d in desktop::data_dirs() {
        add(desktop::group(&read(&d.join("applications/mimeinfo.cache")), "MIME Cache").get(mime).unwrap_or(&""));
    }
    out
}

/// A web address (`https:`, `mailto:`) in the program its scheme belongs to
/// (`x-scheme-handler/<scheme>` in `mimeapps.list`, as a browser claims it): Notes'
/// links (M&P Notes step 1 piece B).
pub fn web(address: &str) -> Result<(), String> {
    let scheme = address.split_once(':').map(|(s, _)| s.to_ascii_lowercase()).filter(|s| !s.is_empty()).ok_or_else(|| format!("\u{201c}{address}\u{201d} is not an address"))?;
    let d = program(&format!("x-scheme-handler/{scheme}")).ok_or_else(|| format!("There is no app installed for \u{201c}{scheme}\u{201d} addresses"))?;
    niri::spawn(d.command_address(address))
}

/// A folder in a new foot window (the File Explorer's step 6 Open in Terminal).
pub fn terminal(folder: &Path) -> Result<(), String> {
    niri::spawn(vec!["foot".into(), "--working-directory".into(), folder.to_string_lossy().into_owned()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_end_wins() {
        assert_eq!(mime("a.tar.gz"), Some("application/x-compressed-tar"));
        assert_eq!(mime("photo.JPG"), Some("image/jpeg"));
        assert_eq!(mime("Makefile"), Some("text/x-makefile"));
        assert!(parents("text/rust").contains(&"text/plain"));
    }

    #[test]
    fn unhandled_words() {
        assert_eq!(unhandled("application/octet-stream"), "The file is of an unknown type");
        // A type with no description file says its own name.
        assert_eq!(unhandled("application/x-mp-none"), "There is no app installed for \u{201c}application/x-mp-none\u{201d} files");
    }
}
