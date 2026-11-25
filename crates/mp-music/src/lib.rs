//! What the music player (mp-player) and the music box (mp-shell) both read, one reader
//! each so the two can't drift apart (his asks 2026-11-24): where the songs and the
//! library's own files are, a song's file by its key (its path under `~/Music` without
//! the ending: the plan's Storage section) and its names, and where the player stopped
//! (`spot`). Each program kept its own copy before.

use std::env;
use std::path::{Path, PathBuf};

pub mod spot;

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// `~/Music`, where every song on this PC is kept.
pub fn music() -> PathBuf {
    home().join("Music")
}

/// A file of the library's own (the player's spot, listens, the songs' sources, the
/// albums, the playlists) in `$XDG_DATA_HOME/mp-library/`.
pub fn library(name: &str) -> PathBuf {
    let data = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    data.join("mp-library").join(name)
}

/// A song's key that is its own link (a YouTube song not kept in `~/Music`).
pub fn is_link(key: &str) -> bool {
    key.starts_with("https://") || key.starts_with("http://")
}

/// A song file in a folder of `~/Music`: anything but the cover and the words beside it.
pub fn is_song(p: &Path) -> bool {
    p.is_file() && !matches!(p.extension().and_then(|e| e.to_str()), Some("jpg" | "png" | "lrc"))
}

/// The file a key names: the song in its folder whose name without the ending is the
/// key's last part. None for a link or a missing file.
pub fn find(key: &str) -> Option<PathBuf> {
    if is_link(key) {
        return None;
    }
    let full = music().join(key);
    let (dir, name) = (full.parent()?, full.file_name()?);
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.file_stem() == Some(name) && is_song(p))
}

/// The song's file is on this PC.
pub fn on_disk(key: &str) -> bool {
    find(key).is_some()
}

/// A song's names as the top bar and the music box show them.
#[derive(Debug, Default, PartialEq)]
pub struct Names {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Seconds, as the file says; none when it doesn't (or there is no file).
    pub length: Option<f64>,
}

/// The file's own tags (lofty: symphonia's reader found 9 of his 49 MP3 titles, lofty
/// all 49 and 10x faster, 2026-10-31), else the song's place in `~/Music`.
pub fn names(key: &str, path: &Path) -> Names {
    use lofty::prelude::*;
    let mut names = from_place(key);
    let file = lofty::read_from_path(path).ok();
    if let Some(tag) = file.as_ref().and_then(|f| f.primary_tag().or(f.first_tag())) {
        for (field, value) in [(&mut names.title, tag.title()), (&mut names.artist, tag.artist()), (&mut names.album, tag.album())] {
            if let Some(v) = value {
                *field = v.into_owned();
            }
        }
    }
    names.length = file.as_ref().and_then(seconds);
    names
}

/// A song file's length in seconds, as its own header says.
pub fn length(path: &Path) -> Option<f64> {
    seconds(&lofty::read_from_path(path).ok()?)
}

fn seconds(file: &lofty::file::TaggedFile) -> Option<f64> {
    use lofty::prelude::*;
    Some(file.properties().duration().as_secs_f64()).filter(|s| *s > 0.0)
}

/// Names from the place: `Artist/Album/NN Title` (or `D-NN Title`: the number dropped),
/// `Artist/Singles/Title` (the whole name: a single's leading number is its own),
/// `Unsorted/name`.
fn from_place(key: &str) -> Names {
    let parts: Vec<&str> = key.split('/').collect();
    let name = parts.last().copied().unwrap_or(key);
    let numbered = |n: &str| n.split('-').all(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
    let (artist, album) = match parts.as_slice() {
        [artist, album, _] if *album != "Singles" => (*artist, *album),
        [artist, _, _] => (*artist, ""),
        _ => ("", ""),
    };
    let title = match name.split_once(' ') {
        Some((n, rest)) if !album.is_empty() && numbered(n) => rest,
        _ => name,
    };
    Names { title: title.into(), artist: artist.into(), album: album.into(), length: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_the_place() {
        let n = |k: &str| {
            let p = from_place(k);
            (p.title, p.artist, p.album)
        };
        let s = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(n("Aphex Twin/Selected Ambient Works/03 Ptolemy"), s("Ptolemy", "Aphex Twin", "Selected Ambient Works"));
        assert_eq!(n("Aphex Twin/Selected Ambient Works/2-01 We are the music makers"), s("We are the music makers", "Aphex Twin", "Selected Ambient Works"));
        // A single keeps its leading number; a name with no number keeps all of it.
        assert_eq!(n("Prince/Singles/1999 Remastered"), s("1999 Remastered", "Prince", ""));
        assert_eq!(n("A/B/Intro"), s("Intro", "A", "B"));
        assert_eq!(n("Unsorted/03 thing"), s("03 thing", "", ""));
    }

    #[test]
    fn a_link_has_no_file() {
        assert!(is_link("https://youtu.be/x") && !is_link("A/B/01 One"));
        assert_eq!(find("https://youtu.be/x"), None);
        // No file: the place's names, no length.
        assert_eq!(names("A/B/01 One", Path::new("/nowhere/01 One.opus")), Names { title: "One".into(), artist: "A".into(), album: "B".into(), length: None });
    }
}
