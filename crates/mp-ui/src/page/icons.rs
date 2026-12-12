//! Pictures as letters (Notes Icons plan, step 1): the makers' filled Boxicons as one
//! font, each picture a letter from U+F101 on (`assets/boxicons/make.py`), its middle at
//! half the words font's x-height and its line measures, so a picture sits in a line of words
//! like a letter: it wraps with them, takes their colour and leaves their line where it
//! was. Names as `:name:` codes take them (`fire`, no `bx-`), in `names`' order.
//! The pictures picked for folders and files (step 2, Iconize's) are kept by `Picks`,
//! found by `find` for the picker.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use iced::Font;

pub const FONT_TTF: &[u8] = include_bytes!("../../assets/boxicons/boxicons-filled.ttf");
/// The font's own family name (its `name` table).
pub const FONT: Font = Font::with_name("boxicons-filled");
const NAMES: &str = include_str!("../../assets/boxicons/names");
const FIRST: u32 = 0xF101;

/// Obsidian's picture after a web link (`public/external-link.svg`, a box with an arrow
/// out of it): Boxicons' nearest.
pub const WEB: &str = "arrow-out-up-right-square";
/// The right-click menu's pictures (Notes Icons plan step 2): Change Icon, Remove Icon.
pub const CHANGE: &str = "image";
pub const REMOVE: &str = "trash";
/// A folder's New note (Obsidian's square pen, its file list's New note button).
pub const NEW: &str = "edit";

/// The letter of picture `name`; none for a name Boxicons doesn't have.
pub fn letter(name: &str) -> Option<char> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        return None;
    }
    NAMES.lines().position(|n| n == name).and_then(|i| char::from_u32(FIRST + i as u32))
}

/// The tiles the picker adds at a time (Iconize's `this.limit = 150`, which stops
/// there; ours reaches every picture, 150 more each time the list nears its end: his ask
/// 2026-11-24, "make sure all the icons can be selected ... they all shouldnt load at
/// once") and the most names "Recently Used" holds (its `recentlyUsedIconsSize`, 5).
pub const MOST: usize = 150;
pub const RECENT: usize = 5;

/// Every picture's name A to Z as people count (the makers' own order is not).
pub fn names() -> &'static [&'static str] {
    static SORTED: OnceLock<Vec<&'static str>> = OnceLock::new();
    SORTED.get_or_init(|| {
        let mut all: Vec<&'static str> = NAMES.lines().collect();
        all.sort_by(|a, b| crate::sort::natural(a, b));
        all
    })
}

/// The picker's tiles for `query`: with nothing typed, the recent names (`recent`) and
/// then every name A to Z, a recent one in both (Iconize's); else the names holding the
/// typed letters in order (`mp_ui::sort::score`, the Start menu's): the name itself
/// first, then names starting with it (the matcher alone put "file-report" over "fire":
/// its bonuses favour word starts over a run), then best first, ties to the shorter.
/// Spaces typed are dropped (no name has one). All of them (names only: the picker
/// draws a few at a time); also how many lead as "Recently Used".
pub fn find(query: &str, recent: &[&str]) -> (Vec<&'static str>, usize) {
    let q: String = query.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    if q.is_empty() {
        let lead: Vec<&'static str> = recent.iter().filter_map(|r| names().iter().find(|n| *n == r).copied()).collect();
        let n = lead.len();
        return (lead.into_iter().chain(names().iter().copied()).collect(), n);
    }
    let mut scored: Vec<(&'static str, i32)> = names().iter().map(|&n| (n, crate::sort::score(&q, n))).filter(|&(_, s)| s >= 0).collect();
    scored.sort_by_key(|&(n, s)| (n != q, !n.starts_with(&q), -s, n.len()));
    (scored.into_iter().map(|(n, _)| n).collect(), 0)
}

/// The pictures picked for folders and files: `~/.config/mp-notes/icons`, outside the
/// vaults (nothing written into his pages or `.obsidian/`), one line a pick,
/// `name<TAB>full path`, in pick order, so "Recently Used" is the last names picked.
/// A removed pick keeps its line with no path while its name is a recent one. A rename or
/// move made outside Notes loses the file's picture (Iconize's limit outside Obsidian).
#[derive(Default)]
pub struct Picks {
    lines: Vec<(String, Option<PathBuf>)>,
    /// Each path's letter, for drawing.
    letters: HashMap<PathBuf, char>,
}

fn picks_file() -> PathBuf {
    crate::colours::config_dir().join("mp-notes/icons")
}

impl Picks {
    pub fn load() -> Self {
        Self::read(&std::fs::read_to_string(picks_file()).unwrap_or_default())
    }

    /// Lines with a name Boxicons doesn't have (an older pack's) are dropped.
    fn read(text: &str) -> Self {
        let lines = text
            .lines()
            .filter_map(|l| {
                let (name, path) = l.split_once('\t')?;
                letter(name)?;
                Some((name.to_string(), (!path.is_empty()).then(|| PathBuf::from(path))))
            })
            .collect();
        let mut picks = Self { lines, letters: HashMap::new() };
        picks.index();
        picks
    }

    fn text(&self) -> String {
        self.lines.iter().map(|(n, p)| format!("{n}\t{}\n", p.as_deref().map(Path::to_string_lossy).unwrap_or_default())).collect()
    }

    fn index(&mut self) {
        self.letters = self.lines.iter().filter_map(|(n, p)| Some((p.clone()?, letter(n)?))).collect();
    }

    /// The letter of the picture picked for `path`.
    pub fn letter(&self, path: &Path) -> Option<char> {
        self.letters.get(path).copied()
    }

    /// The last different names picked, the newest first.
    pub fn recent(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for (n, _) in self.lines.iter().rev() {
            if out.len() == RECENT {
                break;
            }
            if !out.contains(&n.as_str()) {
                out.push(n);
            }
        }
        out
    }

    /// `name` picked for `path`, written: its line at the end (`path`'s old one gone).
    pub fn pick(&mut self, name: &str, path: &Path) -> std::io::Result<()> {
        self.put(name, path);
        self.save()
    }

    /// `path`'s picture taken off, written; its name stays among the recent ones.
    pub fn remove(&mut self, path: &Path) -> std::io::Result<()> {
        self.take(path);
        self.save()
    }

    fn put(&mut self, name: &str, path: &Path) {
        self.lines.retain(|(n, p)| p.as_deref() != Some(path) && !(p.is_none() && n == name));
        self.lines.push((name.to_string(), Some(path.to_path_buf())));
        self.tidy();
    }

    fn take(&mut self, path: &Path) {
        if let Some(line) = self.lines.iter_mut().find(|(_, p)| p.as_deref() == Some(path)) {
            line.1 = None;
        }
        self.tidy();
    }

    fn save(&self) -> std::io::Result<()> {
        mp_save::save(picks_file(), self.text())
    }

    /// Lines with no path kept only for a recent name, once each; the letters found again.
    fn tidy(&mut self) {
        let recent: Vec<String> = self.recent().into_iter().map(String::from).collect();
        let mut kept: Vec<String> = Vec::new();
        let mut i = self.lines.len();
        while i > 0 {
            i -= 1;
            let (n, p) = &self.lines[i];
            if p.is_none() {
                if !recent.contains(n) || kept.contains(n) {
                    self.lines.remove(i);
                    continue;
                }
                kept.push(n.clone());
            }
        }
        self.index();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_keep_order_and_recent_names() {
        let at = |p: &Picks, f: &str| p.letter(Path::new(f));
        let mut p = Picks::read("fire\t/v/a.md\nstar\t/v/b\nno-such\t/v/c.md\nheart\t\n");
        assert_eq!(at(&p, "/v/a.md"), letter("fire"));
        assert_eq!(at(&p, "/v/c.md"), None, "an unknown name is dropped");
        assert_eq!(p.recent(), ["heart", "star", "fire"]);
        // A new pick for a path replaces its line, at the end; a removed one keeps its name.
        p.put("moon", Path::new("/v/a.md"));
        assert_eq!((at(&p, "/v/a.md"), p.recent()), (letter("moon"), vec!["moon", "heart", "star"]));
        p.take(Path::new("/v/b"));
        assert_eq!((at(&p, "/v/b"), p.recent()), (None, vec!["moon", "heart", "star"]));
        // Picking a removed name again: one line for it, with its path.
        p.put("star", Path::new("/v/g"));
        assert_eq!(p.lines.iter().filter(|(n, _)| n == "star").count(), 1);
        // More names: an old one with no path goes, ones with a path stay.
        for (n, f) in [("sun", "/v/d"), ("leaf", "/v/e"), ("tree", "/v/f")] {
            p.put(n, Path::new(f));
        }
        assert_eq!(p.recent(), ["tree", "leaf", "sun", "star", "moon"]);
        assert!(!p.lines.iter().any(|(n, _)| n == "heart"), "an old name with no path goes");
        assert_eq!(Picks::read(&p.text()).lines, p.lines, "written and read back alike");
    }

    #[test]
    fn find_ranks_and_leads_with_recent() {
        let (all, lead) = find("", &["fire", "no-such"]);
        assert_eq!((lead, all[0], all[1]), (1, "fire", names()[0]));
        assert_eq!(all.len(), names().len() + 1, "every picture, a recent one twice");
        let (hits, lead) = find("Fire", &["star"]);
        assert_eq!((lead, hits[0]), (0, "fire"));
        assert!(hits[1].starts_with("fire"), "{}", hits[1]);
        assert!(hits.iter().all(|h| crate::sort::score("fire", h) >= 0));
        assert_eq!(find("arrow up", &[]).0[0], find("arrowup", &[]).0[0]);
        assert!(find("zzzzqqq", &[]).0.is_empty());
        let n = names();
        assert!(n.windows(2).all(|w| crate::sort::natural(w[0], w[1]).is_le()));
    }

    #[test]
    fn names_to_letters() {
        assert_eq!(letter("8-ball"), Some('\u{f101}'), "the first");
        assert_eq!(letter("fire"), Some('\u{f424}'));
        for used in [WEB, CHANGE, REMOVE, NEW] {
            assert!(letter(used).is_some(), "{used}");
        }
        assert_eq!(NAMES.lines().count(), 1884);
        for no in ["", "Fire", "bx-fire", "fire ", "30", "no-such-picture"] {
            assert_eq!(letter(no), None, "{no:?}");
        }
    }
}
