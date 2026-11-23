//! What the replay keeps and what it records, behind one lock (moves 3.3 + 3.4): every packet
//! from the picture loop and from the sound thread goes into the kept stretch (`ring`) and, while
//! a recording runs, into its file too.
//!
//! A recording starts on a keyframe the picture loop makes when asked, so its file opens on a
//! whole picture. A pause cuts the stretch out of the file's clock: packets from the pause on are
//! left out until the keyframe made when it goes on, and every packet after that is moved back by
//! the time cut, sound and pictures alike. So the file shows no frozen stretch and the sound stays
//! in step.
//!
//! Every packet is placed by its own time, never by when it comes in: the encoder hands a picture
//! out only once the next one is sent (seconds later on a still screen; measured 2026-11-23, when
//! waiting for the keyframe's packet started a recording 1.9 s early and dropped 3 s of sound), and
//! sound comes a block late (`sound`). So the picture loop tells the recording the keyframe's time
//! as it sends it (`went_on`), and that time alone starts the file or ends a cut.

use crate::enc::Params;
use crate::ring::Ring;
use crate::ring_err;
use crate::save::Mp4;
use std::path::PathBuf;

pub struct Kept {
    pub ring: Ring,
    pub rec: Option<Recording>,
}

impl Kept {
    /// One packet (µs on the monotonic clock) into the kept stretch, and the recording if one runs.
    pub fn push(&mut self, pts: i64, data: &[u8], key: bool, sound: bool) -> Result<(), String> {
        self.ring.push(pts, data, key, sound).map_err(ring_err)?;
        if let Some(r) = &mut self.rec {
            r.put(pts, data, key, sound);
        }
        Ok(())
    }
}

pub struct Recording {
    pub path: PathBuf,
    file: Mp4,
    clock: Clock,
    /// Why the file stopped taking packets (a write failed); `stop` says it.
    failed: Option<String>,
}

impl Recording {
    pub fn new(path: PathBuf, streams: &[Params]) -> Result<Recording, String> {
        Ok(Recording { file: Mp4::create(&path, streams)?, path, clock: Clock::default(), failed: None })
    }

    fn put(&mut self, pts: i64, data: &[u8], key: bool, sound: bool) {
        if self.failed.is_some() {
            return;
        }
        let Some(at) = self.clock.place(pts) else { return };
        if let Err(e) = self.file.write_bytes(data, at, key, sound as usize) {
            eprintln!("mp-replay: recording {}: {e}", self.path.display());
            self.failed = Some(e);
        }
    }

    /// The picture loop just sent the keyframe it was asked for, at `t`: the recording starts
    /// there, or goes on from there after a pause.
    pub fn went_on(&mut self, t: i64) {
        if self.clock.went_on(t) {
            // Sound from `t` on can come in before this keyframe's packet does.
            self.file.zero(t);
        }
    }

    /// Pauses (`on`) or goes on, at `now`: true when going on, so the picture loop makes the
    /// keyframe it goes on from.
    pub fn pause(&mut self, on: bool, now: i64) -> bool {
        self.clock.pause(on, now)
    }

    /// Ends the file at `now` (at its pause, if paused): its path, or why there is none.
    pub fn stop(self, now: i64) -> Result<PathBuf, String> {
        let done = self.file.finish(self.clock.end(now));
        if self.clock.start.is_none() {
            let _ = std::fs::remove_file(&self.path);
            return Err("nothing was recorded".into());
        }
        if let Some(e) = self.failed {
            return Err(format!("{}: stopped early: {e}", self.path.display()));
        }
        done.map(|()| self.path)
    }
}

/// A recording's clock: which packets go in, and at what time once the pauses are cut out.
#[derive(Default)]
struct Clock {
    /// The keyframe the recording starts on: nothing before it goes in. None till it is sent.
    start: Option<i64>,
    /// The stretches cut out, in time order, each (from, to): `to` is the keyframe it went on
    /// from, None while paused or waiting for that keyframe.
    cuts: Vec<(i64, Option<i64>)>,
    paused: bool,
}

impl Clock {
    /// Where a packet at `pts` goes in the file (µs, the file's 0 at `start`), or None when it is
    /// left out.
    fn place(&self, pts: i64) -> Option<i64> {
        if pts < self.start? {
            return None;
        }
        let mut shift = 0;
        for &(from, to) in &self.cuts {
            match to {
                Some(to) if pts >= to => shift += to - from,
                _ if pts >= from => return None,
                _ => break,
            }
        }
        Some(pts - shift)
    }

    /// The keyframe asked for was sent at `t`: true when it starts the recording (a pause before
    /// that cut nothing). Sent while paused again, it waits for the next one.
    fn went_on(&mut self, t: i64) -> bool {
        if self.paused {
            return false;
        }
        if self.start.is_none() {
            self.start = Some(t);
            self.cuts.clear();
            return true;
        }
        if let Some((from, to @ None)) = self.cuts.last_mut() {
            *to = Some(t.max(*from));
        }
        false
    }

    /// Paused again before the keyframe after a pause came, the same cut goes on.
    fn pause(&mut self, on: bool, now: i64) -> bool {
        if on == self.paused {
            return false;
        }
        self.paused = on;
        if on && !matches!(self.cuts.last(), Some((_, None))) {
            self.cuts.push((now, None));
        }
        !on
    }

    /// The file's end for a stop at `now`: where the open cut began if there is one, less every
    /// closed cut.
    fn end(&self, now: i64) -> i64 {
        let (mut end, mut shift) = (now, 0);
        for &(from, to) in &self.cuts {
            match to {
                Some(to) => shift += to - from,
                None => end = from,
            }
        }
        end - shift
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 1000;

    /// Pictures every 10 ms and sound every 20 ms from `from` to `to`: where each went, as
    /// (pts, placed).
    fn feed(c: &Clock, from: i64, to: i64) -> Vec<(i64, Option<i64>)> {
        let mut out = Vec::new();
        for t in (from..to).step_by(10 * MS as usize) {
            out.push((t, c.place(t)));
            if t % (20 * MS) == 0 {
                out.push((t, c.place(t)));
            }
        }
        out
    }

    #[test]
    fn starts_on_its_keyframe_whenever_that_packet_comes() {
        let mut c = Clock::default();
        assert!(feed(&c, 0, 50 * MS).iter().all(|g| g.1.is_none()), "nothing before it is sent");
        assert!(c.went_on(50 * MS));
        // Sound after it, come in before its packet; then a late packet from before it.
        assert_eq!(c.place(60 * MS), Some(60 * MS));
        assert_eq!(c.place(40 * MS), None);
        assert_eq!(c.place(50 * MS), Some(50 * MS));
    }

    #[test]
    fn a_pause_is_cut_out_with_no_frozen_stretch() {
        let mut c = Clock::default();
        c.went_on(0);
        assert!(feed(&c, 0, 100 * MS).iter().all(|g| g.1 == Some(g.0)));
        assert!(!c.pause(true, 100 * MS));
        assert!(!c.went_on(200 * MS), "a keyframe while paused goes on from nothing");
        assert!(feed(&c, 100 * MS, 300 * MS).iter().all(|g| g.1.is_none()));
        assert!(c.pause(false, 300 * MS), "going on asks for a keyframe");
        assert!(feed(&c, 300 * MS, 320 * MS).iter().all(|g| g.1.is_none()), "nothing till it is sent");
        c.went_on(320 * MS);
        // It lands where the pause began: 220 ms cut out, for pictures and sound alike.
        let on = feed(&c, 320 * MS, 400 * MS);
        assert!(on.iter().all(|g| g.1 == Some(g.0 - 220 * MS)), "{on:?}");
        assert_eq!(c.place(250 * MS), None, "a picture from inside the pause, come in late");
        assert_eq!(c.end(400 * MS), 180 * MS);
    }

    #[test]
    fn late_sound_from_before_the_pause_keeps_its_place() {
        let mut c = Clock::default();
        c.went_on(0);
        c.pause(true, 100 * MS);
        c.pause(false, 150 * MS);
        c.went_on(160 * MS);
        assert_eq!(c.place(160 * MS), Some(100 * MS));
        assert_eq!(c.place(80 * MS), Some(80 * MS), "stamped before the pause, come in after");
        assert_eq!(c.place(120 * MS), None, "stamped inside the pause");
    }

    #[test]
    fn stopped_while_paused_ends_at_the_pause() {
        let mut c = Clock::default();
        c.went_on(0);
        c.pause(true, 100 * MS);
        c.pause(false, 200 * MS);
        c.went_on(250 * MS);
        c.pause(true, 300 * MS);
        // Two pauses, the second still open: the file ends where it began, less the first.
        assert_eq!(c.end(900 * MS), 300 * MS - 150 * MS);
        // Paused again before the keyframe after a pause: one cut, not two.
        let mut d = Clock::default();
        d.went_on(0);
        d.pause(true, 100 * MS);
        d.pause(false, 120 * MS);
        d.pause(true, 130 * MS);
        assert_eq!(d.cuts.len(), 1);
    }

    #[test]
    fn paused_before_it_began_starts_when_it_goes_on() {
        let mut c = Clock::default();
        c.pause(true, 10 * MS);
        assert!(!c.went_on(15 * MS), "the start's keyframe while paused");
        c.pause(false, 20 * MS);
        assert!(c.went_on(30 * MS));
        assert_eq!(c.place(30 * MS), Some(30 * MS));
        assert_eq!(c.end(100 * MS), 100 * MS);
    }
}
