//! Where the music player stopped, in `$XDG_DATA_HOME/mp-library/player`: mp-player
//! saves it as it quits and picks it up on its next start; the music box (mp-shell)
//! shows its song while the player is closed (his ask 2026-11-24: after a restart the
//! box showed nothing till Play). Each program read the file on its own before.

use std::fs;

use crate::library;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Repeat {
    #[default]
    None,
    Track,
    Playlist,
}

impl Repeat {
    /// MPRIS's `LoopStatus` words.
    pub fn word(self) -> &'static str {
        match self {
            Repeat::None => "None",
            Repeat::Track => "Track",
            Repeat::Playlist => "Playlist",
        }
    }

    pub fn from_word(word: &str) -> Option<Repeat> {
        [Repeat::None, Repeat::Track, Repeat::Playlist].into_iter().find(|r| r.word() == word)
    }
}

/// What `player` holds. Line 1: list place of the current song, seconds in, volume,
/// shuffle (0 / 1), repeat, then the current song as the player last showed it
/// (title, artist, album, seconds long, `xesam:url`; missing in a file saved before
/// 2026-11-24); line 2: the shuffled order (list places, spaces), empty when not
/// shuffled; then one song key per line, in list order.
#[derive(Debug, Default)]
pub struct Spot {
    pub list: Vec<String>,
    pub order: Vec<usize>,
    pub current: usize,
    pub seconds: f64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length: Option<f64>,
    /// Empty when the player had no song to show.
    pub url: String,
}

pub fn load() -> Option<Spot> {
    read(&fs::read_to_string(library("player")).ok()?)
}

fn read(text: &str) -> Option<Spot> {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next()?.split('\t').collect();
    let order = lines.next()?.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let list: Vec<String> = lines.map(String::from).collect();
    let [current, seconds, volume, shuffle, repeat, shown @ ..] = head.as_slice() else { return None };
    let shown = |i: usize| shown.get(i).map_or(String::new(), |s| s.to_string());
    let mut spot = Spot { current: current.parse().ok()?, seconds: seconds.parse().ok()?, volume: volume.parse().ok()?, shuffle: *shuffle == "1", repeat: Repeat::from_word(repeat)?, order, list, ..Default::default() };
    (spot.title, spot.artist, spot.album, spot.url) = (shown(0), shown(1), shown(2), shown(4));
    spot.length = shown(3).parse().ok();
    (spot.current < spot.list.len()).then_some(spot)
}

fn write(spot: &Spot) -> String {
    let order: Vec<String> = spot.order.iter().map(|n| n.to_string()).collect();
    // A tab or a line break in a name would split the line.
    let one = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let length = spot.length.map_or(String::new(), |l| format!("{l:.1}"));
    let head = format!("{}\t{:.1}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{length}\t{}", spot.current, spot.seconds, spot.volume, spot.shuffle as u8, spot.repeat.word(), one(&spot.title), one(&spot.artist), one(&spot.album), one(&spot.url));
    format!("{head}\n{}\n{}\n", order.join(" "), spot.list.join("\n"))
}

pub fn save(spot: &Spot) {
    let path = library("player");
    // The music box makes the folder too, but a media key on a fresh install comes here first.
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(e) = mp_save::save(&path, write(spot)) {
        eprintln!("mp-player: saving {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_comes_back_as_saved() {
        let list: Vec<String> = ["A/B/01 One", "https://youtu.be/x", "Unsorted/two"].map(String::from).into();
        let spot = Spot {
            list: list.clone(),
            order: vec![2, 0, 1],
            current: 1,
            seconds: 61.3,
            volume: 0.55,
            shuffle: true,
            repeat: Repeat::Playlist,
            title: "Tab\there".into(),
            artist: "Who".into(),
            album: String::new(),
            length: Some(185.0),
            url: "https://youtu.be/x".into(),
        };
        let back = read(&write(&spot)).unwrap();
        assert_eq!((back.list, back.order, back.current, back.seconds, back.volume, back.shuffle, back.repeat), (list.clone(), vec![2, 0, 1], 1, 61.3, 0.55, true, Repeat::Playlist));
        assert_eq!((back.title.as_str(), back.artist.as_str(), back.album.as_str(), back.length, back.url.as_str()), ("Tab here", "Who", "", Some(185.0), "https://youtu.be/x"));
        // Not shuffled: the order line is empty, and still there; no length kept.
        let back = read(&write(&Spot { list, ..Default::default() })).unwrap();
        assert_eq!((back.order, back.shuffle, back.repeat, back.length), (vec![], false, Repeat::None, None));
        // A current place past the list, a cut-off head: no spot.
        assert!(read("3\t0.0\t1.00\t0\tNone\n\na\nb\n").is_none());
        assert!(read("0\t0.0\t1.00\t0\n\na\n").is_none());
    }

    #[test]
    fn a_spot_saved_before_the_names_still_reads() {
        let back = read("0\t2.7\t0.50\t0\tTrack\n\nA/B/01 One\n").unwrap();
        assert_eq!((back.current, back.seconds, back.repeat, back.list.len()), (0, 2.7, Repeat::Track, 1));
        assert!(back.title.is_empty() && back.url.is_empty() && back.length.is_none());
    }

    #[test]
    fn repeat_words_are_mpris_s() {
        for r in [Repeat::None, Repeat::Track, Repeat::Playlist] {
            assert_eq!(Repeat::from_word(r.word()), Some(r));
        }
        assert_eq!(Repeat::from_word("none"), None);
    }
}
