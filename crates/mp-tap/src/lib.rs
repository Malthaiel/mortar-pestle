//! The sound tap (his pick 2026-11-09, for the music box's bars; back 2026-11-21 for the bars round the cookie cover): the music player puts
//! a copy of the sound it sends to the speakers in a small shared file in memory
//! (`$XDG_RUNTIME_DIR`, which is tmpfs) as it sends it, and the bars read the slice
//! being heard from it: cliamp's audible tap (`player/tap.go`, `WaveformSamplesInto`:
//! written, less the speakers' delay, plus the time since the write), read where the
//! player sends 200 ms ahead. Measured 2026-11-09: a write 2.3 us, 23 a second while a
//! song plays (0.0007% of the processor); the file 512 KiB.
//!
//! The file: a 64-byte head (`Head`, after a count that changes with each one), then a
//! ring of `RING` bytes of the stream's own samples, f32 little-endian, interleaved.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The ring: 1.4 s of 48 kHz stereo, 0.7 s at 96 kHz; the bars read 2048 frames from
/// the speakers' delay (~243 ms) back.
pub const RING: u64 = 1 << 19;
const HEAD: u64 = 64;

fn path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("mp-player.tap"))
}

/// Nanoseconds since 1970: the one clock both programs read.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Head {
    /// Bytes put in the ring since the player started.
    written: u64,
    /// `written` where the stream now playing began (a new stream, a flush): what came
    /// before is never heard.
    start: u64,
    /// When the last bytes went in (ns since 1970), moved on by a pause's length.
    at: u64,
    /// When the stream was paused (ns since 1970); 0 while it plays.
    paused: u64,
    /// Seconds from sending sound to hearing it (`Out::ahead`).
    ahead: f64,
    rate: u32,
    channels: u32,
}

impl Head {
    fn bytes(&self, seq: u64) -> [u8; 56] {
        let mut b = [0u8; 56];
        for (i, v) in [seq, self.written, self.start, self.at, self.paused, self.ahead.to_bits()].into_iter().enumerate() {
            b[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        b[48..52].copy_from_slice(&self.rate.to_le_bytes());
        b[52..56].copy_from_slice(&self.channels.to_le_bytes());
        b
    }

    fn read(b: &[u8; 56]) -> (u64, Head) {
        let u = |i: usize| u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
        let w = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        (u(0), Head { written: u(1), start: u(2), at: u(3), paused: u(4), ahead: f64::from_bits(u(5)), rate: w(48), channels: w(52) })
    }
}

/// The player's side.
pub struct Writer {
    file: File,
    head: Head,
    seq: u64,
}

impl Writer {
    /// A fresh tap (an old one's sound is dropped); None without a runtime folder.
    pub fn create() -> Option<Writer> {
        let file = OpenOptions::new().create(true).read(true).write(true).truncate(true).open(path()?).ok()?;
        file.set_len(HEAD + RING).ok()?;
        let mut w = Writer { file, head: Head::default(), seq: 0 };
        w.publish();
        Some(w)
    }

    fn publish(&mut self) {
        self.seq += 1;
        let _ = self.file.write_all_at(&self.head.bytes(self.seq), 0);
    }

    /// Sound just sent to a stream of `rate` and `channels`, heard `ahead` seconds on.
    pub fn put(&mut self, sound: &[u8], rate: u32, channels: u8, ahead: f64) {
        let mut at = self.head.written;
        for part in sound.chunks(RING as usize) {
            let off = at % RING;
            let first = part.len().min((RING - off) as usize);
            let _ = self.file.write_all_at(&part[..first], HEAD + off);
            let _ = self.file.write_all_at(&part[first..], HEAD);
            at += part.len() as u64;
        }
        self.head = Head { written: at, at: now(), ahead, rate, channels: channels as u32, ..self.head };
        self.publish();
    }

    /// A new stream, or the old one emptied (a seek, a skip): what was sent before is
    /// never heard.
    pub fn restart(&mut self) {
        self.head.start = self.head.written;
        self.publish();
    }

    /// The speakers stop (or go on): the heard spot holds, then carries on from there.
    pub fn pause(&mut self, paused: bool) {
        match (paused, self.head.paused) {
            (true, 0) => self.head.paused = now(),
            (false, since) if since != 0 => (self.head.at, self.head.paused) = (self.head.at + now().saturating_sub(since), 0),
            _ => return,
        }
        self.publish();
    }

    /// The speakers' delay measured again.
    pub fn ahead(&mut self, ahead: f64) {
        self.head.ahead = ahead;
        self.publish();
    }
}

/// The bars' side.
#[derive(Default)]
pub struct Reader {
    file: Option<File>,
    bytes: Vec<u8>,
}

/// What `Reader::heard` found.
pub struct Heard {
    pub rate: u32,
    /// Playing: false while paused (the slice is the one heard as it paused).
    pub live: bool,
}

impl Reader {
    fn head(&self) -> Option<Head> {
        let file = self.file.as_ref()?;
        let mut b = [0u8; 56];
        // Read twice: a head the player was writing meanwhile is not trusted.
        for _ in 0..3 {
            file.read_exact_at(&mut b, 0).ok()?;
            let (seq, head) = Head::read(&b);
            file.read_exact_at(&mut b, 0).ok()?;
            if Head::read(&b).0 == seq {
                return Some(head);
            }
        }
        None
    }

    /// The `out.len()` frames heard last, mixed to one channel (cliamp's
    /// `samplesIntoAt`), zero before the stream began. None when nothing is heard now:
    /// no player, nothing of this stream yet, or all of it played.
    pub fn heard(&mut self, out: &mut [f64]) -> Option<Heard> {
        self.read(out, None)
    }

    /// As `heard`, one side only (0 left, 1 right; a one-channel stream gives it to both), for
    /// the bar ripple's stereo bars (mp-shell `ripple.rs`).
    pub fn heard_side(&mut self, out: &mut [f64], side: usize) -> Option<Heard> {
        self.read(out, Some(side))
    }

    fn read(&mut self, out: &mut [f64], side: Option<usize>) -> Option<Heard> {
        if self.file.is_none() {
            self.file = File::open(path()?).ok();
        }
        let Some(h) = self.head() else {
            // The player made a new tap, or none is there: open it again next time.
            self.file = None;
            return None;
        };
        let channels = h.channels as u64;
        let frame = 4 * channels;
        if h.rate == 0 || channels == 0 {
            return None;
        }
        let t = if h.paused != 0 { h.paused } else { now() };
        let sent = ((h.written - h.start) / frame) as f64;
        let heard = sent - h.ahead * h.rate as f64 + t.saturating_sub(h.at) as f64 / 1e9 * h.rate as f64;
        if heard <= 0.0 || heard > sent {
            return None;
        }
        let end = heard as u64;
        // Frames still in the ring: the newest RING bytes.
        let kept = (RING / frame).min((h.written - h.start) / frame);
        let first = end.saturating_sub(out.len() as u64).max((sent as u64).saturating_sub(kept));
        let n = (end - first) as usize;
        let lead = out.len() - n;
        out[..lead].fill(0.0);
        self.bytes.resize(n * frame as usize, 0);
        let off = (h.start + first * frame) % RING;
        let split = self.bytes.len().min((RING - off) as usize);
        let file = self.file.as_ref()?;
        let (a, b) = self.bytes.split_at_mut(split);
        file.read_exact_at(a, HEAD + off).ok()?;
        file.read_exact_at(b, HEAD).ok()?;
        for (o, f) in out[lead..].iter_mut().zip(self.bytes.chunks_exact(frame as usize)) {
            let s = f.as_chunks::<4>().0;
            *o = match side {
                Some(c) => f32::from_le_bytes(s[c.min(s.len() - 1)]) as f64,
                None => s.iter().map(|s| f32::from_le_bytes(*s)).sum::<f32>() as f64 / channels as f64,
            };
        }
        Some(Heard { rate: h.rate, live: h.paused == 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_round_trips() {
        let h = Head { written: 7, start: 3, at: 99, paused: 5, ahead: 0.2427, rate: 48000, channels: 2 };
        assert_eq!(Head::read(&h.bytes(11)), (11, h));
    }
}
