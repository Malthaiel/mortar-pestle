//! The kept stretch (Replay Engine move 3.1, from the Windows engine's `replay_ring.rs`), kept on
//! the drive (his pick 2026-11-12, ShadowPlay's way): packets go into files in a scratch folder and
//! only a small list of where each one sits stays in memory. Written pages are handed to the drive
//! and dropped from the system's file cache as they go, so the kept stretch holds no RAM at all.
//!
//! Pictures leave in whole runs from one keyframe to the next, so what is kept starts on a
//! keyframe. A still screen has one keyframe for the whole stillness (`main` makes no repeats),
//! so a clip that starts inside it starts on that keyframe, moved to the clip's start time. Sound
//! is kept by time, from wherever a clip would start. A file goes once nothing kept is in it.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::sync::Arc;

/// A new file after this long (µs), so old bytes leave the drive a file at a time.
const FILE_SPAN: i64 = 10_000_000;
/// Hand written pages to the drive and drop them from the file cache after this many bytes.
const FLUSH: u64 = 1 << 20;

/// Where one kept packet sits.
#[derive(Clone, Copy)]
pub struct Packet {
    /// µs on the monotonic clock, pictures and sound alike.
    pub pts: i64,
    /// A picture a clip can start on.
    pub key: bool,
    pub sound: bool,
    file: u32,
    at: u32,
    len: u32,
}

struct Slot {
    file: Option<Arc<File>>,
    /// Kept packets inside it; at 0 (and no longer written to) the file goes.
    live: u32,
}

pub struct Ring {
    dir: PathBuf,
    keep: i64,
    cap: u64,
    pictures: VecDeque<Packet>,
    sound: VecDeque<Packet>,
    bytes: u64,
    /// `files[0]` is file number `first`; the last one is being written.
    files: VecDeque<Slot>,
    first: u32,
    file_start: i64,
    written: u64,
    flushed: u64,
}

impl Ring {
    /// Keeps at least `keep` µs (plus the run it starts in) in a fresh folder `dir`; past `cap`
    /// bytes the oldest runs go early (a net: never reached by anything measured).
    pub fn new(dir: PathBuf, keep: i64, cap: u64) -> io::Result<Ring> {
        // Left over from a run that crashed, or ours from last time.
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        std::fs::create_dir_all(&dir)?;
        Ok(Ring { dir, keep, cap, pictures: VecDeque::new(), sound: VecDeque::new(), bytes: 0, files: VecDeque::new(), first: 0, file_start: 0, written: 0, flushed: 0 })
    }

    /// Keeps one packet. Nothing is kept until the first keyframe.
    pub fn push(&mut self, pts: i64, data: &[u8], key: bool, sound: bool) -> io::Result<()> {
        if self.pictures.is_empty() && !key {
            return Ok(());
        }
        if self.files.is_empty() || pts - self.file_start >= FILE_SPAN {
            self.next_file(pts)?;
        }
        let slot = self.files.back_mut().expect("a file is open");
        slot.file.as_ref().expect("the newest file is open").as_ref().write_all(data)?;
        slot.live += 1;
        let at = u32::try_from(self.written).map_err(|_| io::Error::other("a kept file passed 4 GB"))?;
        let packet = Packet { pts, key, sound, file: self.first + self.files.len() as u32 - 1, at, len: data.len() as u32 };
        self.written += data.len() as u64;
        self.bytes += data.len() as u64;
        if sound {
            self.sound.push_back(packet)
        } else {
            self.pictures.push_back(packet)
        }
        if self.written - self.flushed >= FLUSH {
            self.flush();
        }
        self.trim(pts);
        Ok(())
    }

    /// The kept stretch for a clip ending at `now`: from the latest keyframe at or before
    /// `now - keep` (the oldest kept if none), the sound from the same moment. None until the
    /// first keyframe.
    pub fn clip(&self, now: i64) -> Option<Clip> {
        let from = now - self.keep;
        let i = self.pictures.iter().rposition(|p| p.key && p.pts <= from).unwrap_or(0);
        let start = self.start(i, from)?;
        let mut packets: Vec<Packet> = self.pictures.range(i..).copied().collect();
        packets[0].pts = start;
        packets.extend(self.sound.iter().filter(|s| s.pts >= start));
        packets.sort_by_key(|p| p.pts);
        Some(Clip { start, packets, files: self.files.iter().map(|s| s.file.clone()).collect(), first: self.first })
    }

    /// When a clip from the keyframe `pictures[i]` starts: at `from` itself if nothing changed on
    /// the screen between that keyframe and `from` (it then shows the whole time), else at the
    /// keyframe.
    fn start(&self, i: usize, from: i64) -> Option<i64> {
        let key = self.pictures.get(i)?;
        let still = self.pictures.get(i + 1).is_none_or(|p| p.pts > from);
        Some(if still { key.pts.max(from) } else { key.pts })
    }

    /// Drops the oldest run while the next one still starts at or before `now - keep` (or the
    /// ring is over its net), then the sound from before where a clip would now start.
    fn trim(&mut self, now: i64) {
        let from = now - self.keep;
        while let Some(next) = self.pictures.iter().skip(1).position(|p| p.key).map(|i| i + 1) {
            if self.bytes <= self.cap && self.pictures[next].pts > from {
                break;
            }
            for _ in 0..next {
                let p = self.pictures.pop_front().expect("counted");
                self.drop_packet(p);
            }
        }
        let Some(start) = self.start(0, from) else { return };
        while self.sound.front().is_some_and(|s| s.pts < start) {
            let s = self.sound.pop_front().expect("checked");
            self.drop_packet(s);
        }
    }

    fn drop_packet(&mut self, p: Packet) {
        self.bytes -= p.len as u64;
        let newest = self.files.len() - 1;
        let i = (p.file - self.first) as usize;
        self.files[i].live -= 1;
        if self.files[i].live == 0 && i != newest {
            self.close(i);
        }
        while self.files.front().is_some_and(|s| s.file.is_none()) {
            self.files.pop_front();
            self.first += 1;
        }
    }

    /// Ends the file being written (gone at once if nothing in it is kept) and opens the next.
    fn next_file(&mut self, pts: i64) -> io::Result<()> {
        if let Some(last) = self.files.len().checked_sub(1) {
            self.flush();
            if self.files[last].live == 0 {
                self.close(last);
            }
        }
        let n = self.first + self.files.len() as u32;
        let file = File::options().create_new(true).read(true).append(true).open(self.dir.join(n.to_string()))?;
        self.files.push_back(Slot { file: Some(Arc::new(file)), live: 0 });
        (self.file_start, self.written, self.flushed) = (pts, 0, 0);
        Ok(())
    }

    /// Deletes file `files[i]` (a clip still reading it keeps it open until done).
    fn close(&mut self, i: usize) {
        if self.files[i].file.take().is_some() {
            let _ = std::fs::remove_file(self.dir.join((self.first + i as u32).to_string()));
        }
    }

    /// Starts writing the newest file's cached pages to the drive and drops the ones already
    /// written, so the kept stretch never sits in RAM as file cache.
    fn flush(&mut self) {
        let Some(file) = self.files.back().and_then(|s| s.file.as_ref()) else { return };
        // SAFETY: a plain hint on our own open file; the whole file (length 0 = to its end).
        unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        self.flushed = self.written;
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A clip's packets, in time order; its files stay open (and readable) while it lives, even if
/// the ring deletes them meanwhile.
pub struct Clip {
    /// The clip's first moment (µs); the first picture is moved here.
    pub start: i64,
    pub packets: Vec<Packet>,
    files: Vec<Option<Arc<File>>>,
    first: u32,
}

impl Clip {
    /// The bytes of `p` into `buf`.
    pub fn read(&self, p: &Packet, buf: &mut Vec<u8>) -> io::Result<()> {
        let file = self.files[(p.file - self.first) as usize].as_ref().ok_or_else(|| io::Error::other("a kept file is gone"))?;
        buf.resize(p.len as usize, 0);
        file.read_exact_at(buf, p.at as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: i64 = 1_000_000;
    const TICK: i64 = SEC / 60;

    fn ring(name: &str, keep: i64, cap: u64) -> Ring {
        Ring::new(std::env::temp_dir().join(format!("mp-replay-test-{}-{name}", std::process::id())), keep, cap).unwrap()
    }

    /// A 2 s run at 60 a second from `at`: a keyframe then 119 pictures of `size` bytes, plus
    /// sound every 20 ms. Returns the next run's start.
    fn run(r: &mut Ring, at: i64, size: usize) -> i64 {
        for i in 0..120 {
            r.push(at + i * TICK, &vec![i as u8; size], i == 0, false).unwrap();
        }
        for i in 0..100 {
            r.push(at + i * 20_000, &[1; 10], false, true).unwrap();
        }
        at + 120 * TICK
    }

    fn files(r: &Ring) -> usize {
        std::fs::read_dir(&r.dir).unwrap().count()
    }

    #[test]
    fn starts_on_a_keyframe_only() {
        let mut r = ring("seed", 60 * SEC, u64::MAX);
        r.push(0, &[1; 100], false, false).unwrap();
        r.push(0, &[1; 100], false, true).unwrap();
        assert!(r.clip(SEC).is_none());
        r.push(TICK, &[1; 100], true, false).unwrap();
        let c = r.clip(2 * TICK).unwrap();
        assert_eq!((c.packets.len(), c.packets[0].key, c.start), (1, true, TICK));
    }

    #[test]
    fn keeps_at_least_keep_and_starts_on_a_keyframe() {
        let mut r = ring("keep", 4 * SEC, u64::MAX);
        let mut t = 10 * SEC;
        for _ in 0..10 {
            t = run(&mut r, t, 100);
        }
        let head = r.pictures.front().unwrap();
        assert!(head.key);
        let span = r.pictures.back().unwrap().pts - head.pts;
        assert!((4 * SEC..6 * SEC).contains(&span), "span {span}");
    }

    #[test]
    fn net_drops_whole_runs_but_never_the_newest() {
        let mut r = ring("net", 3600 * SEC, 5 * 120 * 500);
        let mut t = 0;
        for _ in 0..40 {
            t = run(&mut r, t, 500);
        }
        let sound = r.sound.iter().map(|s| s.len as u64).sum::<u64>();
        assert!(r.bytes - sound <= 5 * 120 * 500, "bytes {}", r.bytes);
        assert!(r.pictures.len() >= 3 * 120 && r.pictures[0].key);
        let mut big = ring("net-one", 3600 * SEC, 10);
        run(&mut big, 0, 500);
        assert_eq!(big.pictures.len(), 120, "one run bigger than the net stays");
    }

    #[test]
    fn clip_starts_at_the_latest_keyframe_before_its_start() {
        let mut r = ring("clip", 3 * SEC, u64::MAX);
        let mut t = 0;
        for _ in 0..5 {
            t = run(&mut r, t, 100);
        }
        let end = r.pictures.back().unwrap().pts;
        let c = r.clip(end).unwrap();
        let want = (0..5).map(|i| i * 120 * TICK).filter(|&k| k <= end - 3 * SEC).max().unwrap();
        assert_eq!(c.start, want);
        assert!(c.packets[0].key && !c.packets[0].sound);
        assert!(c.packets.windows(2).all(|w| w[0].pts <= w[1].pts), "time order");
        assert!(c.packets.iter().filter(|p| p.sound).all(|s| s.pts >= c.start));
    }

    #[test]
    fn a_still_keyframe_moves_to_the_clip_start() {
        let mut r = ring("still", 60 * SEC, u64::MAX);
        let t = run(&mut r, 0, 100);
        r.push(t, &[9; 100], true, false).unwrap(); // the one keyframe of a still screen
        for i in 0..50 * 300 {
            r.push(t + i * 20_000, &[1; 10], false, true).unwrap(); // 5 min of sound, no pictures
        }
        let now = t + 300 * SEC;
        let c = r.clip(now).unwrap();
        assert_eq!(c.start, now - 60 * SEC);
        assert_eq!((c.packets[0].pts, c.packets[0].key), (now - 60 * SEC, true));
        assert_eq!(c.packets.iter().filter(|p| !p.sound).count(), 1);
        let sound = r.sound.front().unwrap().pts;
        assert!(sound >= now - 60 * SEC - 20_000 - SEC / 50, "old sound trimmed: {sound}");
        let left = 2 + (60 * SEC / FILE_SPAN) as usize; // the keyframe's file + the kept sound's
        assert!(files(&r) <= left, "30 files made, {} left", files(&r));
    }

    #[test]
    fn a_clip_reads_its_bytes_after_the_ring_deleted_the_file() {
        let mut r = ring("read", 4 * SEC, u64::MAX);
        let mut t = run(&mut r, 0, 1000);
        let c = r.clip(t).unwrap();
        let mut buf = Vec::new();
        let second = c.packets.iter().filter(|p| !p.sound).nth(1).unwrap();
        c.read(second, &mut buf).unwrap();
        assert_eq!(buf, vec![1u8; 1000]);
        for _ in 0..20 {
            t = run(&mut r, t, 1000);
        }
        assert!(!r.dir.join("0").exists());
        c.read(&c.packets[0], &mut buf).unwrap();
        assert_eq!(buf, vec![0u8; 1000]);
        let dir = r.dir.clone();
        drop(r);
        assert!(!dir.exists());
    }
}
