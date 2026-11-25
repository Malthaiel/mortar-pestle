//! One safe save for every file of his (Ponytail Audit finding 3, his pick 2026-11-24):
//! a crash, a full drive or two saves at once never leave a file half written. Before
//! it, 8 programs each hand-made the side-file-then-move and 13 more saves wrote
//! straight onto the file (a crash mid-save would have emptied his shortcut changes, and
//! Settings would then write niri's binds from the defaults). `fs::write` onto a file is caught by
//! the root clippy.toml and points here.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

/// Saves `bytes` as `path`, whole or not at all: its folder made first, the bytes written
/// to a new file beside it and flushed to the drive (1 ms on his drive, 2.6 at worst,
/// measured 2026-11-24), then moved over it in one step. A crash before the move leaves
/// the old file as it was (and a hidden `.<name>.<pid>-<n>.new` beside it); after it, the
/// new one. A link is followed, so the file it points to is replaced, never the link
/// (`~/.config` spots link into `~/Code/dots`).
// shortcut: the new file gets the usual rights, not the old one's; copy them over if a saved file ever needs its own.
pub fn save(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref();
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::other(format!("{}: not a file's path", path.display())));
    };
    fs::create_dir_all(dir)?;
    // Its own side file: two saves of one file at once never write into the same one.
    static N: AtomicU32 = AtomicU32::new(0);
    let side = dir.join(format!(".{}.{}-{}.new", name.to_string_lossy(), std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let done = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&side)
        .and_then(|mut f| f.write_all(bytes.as_ref()).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&side, &path));
    if done.is_err() {
        let _ = fs::remove_file(&side);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mp-save-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn saves_whole_with_nothing_left_beside() {
        let dir = folder("whole");
        let file = dir.join("deep/keys");
        save(&file, "old").unwrap();
        save(&file, "new").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(names(&dir.join("deep")), ["keys"]);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The crash this guards: the new bytes written but not yet moved over. The move is
    /// made to fail (a folder stands at the path), and what was there is untouched.
    #[test]
    fn a_save_that_fails_after_writing_leaves_the_old_whole() {
        let dir = folder("fails");
        fs::create_dir_all(dir.join("list/inside")).unwrap();
        assert!(save(dir.join("list"), "new").is_err());
        assert_eq!(names(&dir), ["list"]);
        assert_eq!(names(&dir.join("list")), ["inside"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saves_at_once_never_mix() {
        let dir = folder("once");
        let file = dir.join("list");
        let threads: Vec<_> = (b'a'..=b'h')
            .map(|c| {
                let file = file.clone();
                std::thread::spawn(move || (0..10).for_each(|_| save(&file, vec![c; 1 << 20]).unwrap()))
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap());
        let got = fs::read(&file).unwrap();
        assert!(got.len() == 1 << 20 && got.iter().all(|&b| b == got[0]));
        assert_eq!(names(&dir), ["list"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_link_stays_a_link() {
        let dir = folder("link");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("real"), "old").unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        save(dir.join("link"), "new").unwrap();
        assert!(fs::symlink_metadata(dir.join("link")).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(dir.join("real")).unwrap(), "new");
        fs::remove_dir_all(dir).unwrap();
    }
}
