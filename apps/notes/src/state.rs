//! Where he was (M&P Notes step 1, "Remembered"; his picks 2026-12-08, Obsidian's own
//! way, read in its 1.15.1 `app.js`: its layout file holds the side widths and each
//! tab's page, its file list's open folders are kept per vault): the vault shown, each
//! vault's last page and how far down it was, the open folders, the side list's width.
//! Read at start, saved as they change (`main.rs` `keep`). One line each, a word and a
//! tab before its values: `vault <folder>`, `side <width>`, `page <vault> <page> <y>`,
//! `open <folder>`; a line it can't read is skipped.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Default, PartialEq)]
pub struct State {
    pub vault: Option<PathBuf>,
    pub side: Option<f32>,
    /// Each vault's last page and how far down it was scrolled.
    pub pages: HashMap<PathBuf, (PathBuf, f32)>,
    pub open: HashSet<PathBuf>,
}

/// Beside the File Explorer's and the strip's: where he was, not a setting of his.
fn file() -> PathBuf {
    mp_ui::desktop::xdg("XDG_STATE_HOME", ".local/state").join("mp-notes/state")
}

impl State {
    pub fn load() -> Self {
        std::fs::read_to_string(file()).map(|t| Self::read(&t)).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        mp_save::save(file(), self.write())
    }

    fn read(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[..] {
                ["vault", v] => s.vault = Some(v.into()),
                ["side", w] => s.side = w.parse().ok(),
                ["page", v, p, y] => {
                    if let Ok(y) = y.parse() {
                        s.pages.insert(v.into(), (p.into(), y));
                    }
                }
                ["open", f] => {
                    s.open.insert(f.into());
                }
                _ => {}
            }
        }
        s
    }

    // shortcut: a path holding a tab or a line break (or not UTF-8) is not kept right; tell the lines apart some other way if one ever does.
    fn write(&self) -> String {
        let mut out = String::new();
        if let Some(v) = &self.vault {
            out += &format!("vault\t{}\n", v.display());
        }
        if let Some(w) = self.side {
            out += &format!("side\t{w}\n");
        }
        for (v, (p, y)) in &self.pages {
            out += &format!("page\t{}\t{}\t{y}\n", v.display(), p.display());
        }
        for f in &self.open {
            out += &format!("open\t{}\n", f.display());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_reads_back() {
        let s = State {
            vault: Some("/v/My Vault".into()),
            side: Some(341.5),
            pages: HashMap::from([("/v/My Vault".into(), ("/v/My Vault/A Page.md".into(), 1234.25)), ("/w".into(), ("/w/b.md".into(), 0.0))]),
            open: HashSet::from(["/v/My Vault/Some Folder".into(), "/w/x".into()]),
        };
        assert_eq!(State::read(&s.write()), s);
    }

    #[test]
    fn a_broken_line_is_skipped() {
        let s = State::read("side\twide\npage\t/v\t/v/a.md\nwhat\t/v\nvault\t/v\n");
        assert_eq!(s, State { vault: Some("/v".into()), ..Default::default() });
    }
}
