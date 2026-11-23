//! Packets into an mp4 file through FFmpeg's muxer: stream 0 the pictures, stream 1 the sound
//! when there is any. A picture is made only when the screen changed, so each one lasts until the
//! next: every packet is held back one step (per stream) to learn its length, and the last lasts
//! until the file ends (with none, mp4 gives the last picture no time and players skip it). The
//! file's clock starts at 0 at its first packet. Every packet's time is in µs, both encoders'.

use crate::enc::{Params, av_err};
use crate::ring::Clip;
use crate::ring_err;
use ffmpeg_sys_next as ff;
use std::ffi::CString;
use std::path::Path;
use std::ptr;

const US: ff::AVRational = ff::AVRational { num: 1, den: 1_000_000 };

pub struct Mp4 {
    ctx: *mut ff::AVFormatContext,
    streams: Vec<*mut ff::AVStream>,
    /// The first packet's time, the file's 0.
    start: Option<i64>,
    /// Per stream, the packet waiting for the next one (or the end) to learn its length.
    held: Vec<*mut ff::AVPacket>,
    /// A packet to fill from kept bytes (`write_bytes`).
    spare: *mut ff::AVPacket,
}

// SAFETY: its FFmpeg contexts are its own, reached only through `&mut self` (a recording's sits
// behind the kept stretch's lock), so one thread at a time.
unsafe impl Send for Mp4 {}

impl Mp4 {
    /// A file with one stream per `params`, in that order.
    pub fn create(path: &Path, params: &[Params]) -> Result<Mp4, String> {
        let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| "a NUL in the file name")?;
        let err = |what: &str, e: i32| format!("{}: {what}: {}", path.display(), av_err(e));
        // SAFETY: plain FFmpeg set-up on a context it allocates; every pointer is checked, and
        // each Params is a live copy. From the context on it is an Mp4, so Drop frees whatever
        // was made when a later step fails.
        unsafe {
            let mut ctx = ptr::null_mut();
            let e = ff::avformat_alloc_output_context2(&mut ctx, ptr::null(), c"mp4".as_ptr(), name.as_ptr());
            if e < 0 {
                return Err(err("mp4", e));
            }
            let mut mp4 = Mp4 { ctx, streams: Vec::new(), start: None, held: Vec::new(), spare: ff::av_packet_alloc() };
            for p in params {
                let stream = ff::avformat_new_stream(ctx, ptr::null());
                if stream.is_null() {
                    return Err(format!("{}: no stream", path.display()));
                }
                ff::avcodec_parameters_copy((*stream).codecpar, p.0);
                (*stream).time_base = US;
                mp4.streams.push(stream);
                mp4.held.push(ff::av_packet_alloc());
            }
            let e = ff::avio_open(&mut (*ctx).pb, name.as_ptr(), ff::AVIO_FLAG_WRITE);
            if e < 0 {
                return Err(err("open", e));
            }
            let e = ff::avformat_write_header(ctx, ptr::null_mut());
            if e < 0 {
                return Err(err("header", e));
            }
            Ok(mp4)
        }
    }

    /// Sets the file's 0 (µs, the encoders' clock) when its first packet may come in after a
    /// later one of another stream: a recording's sound can come before the keyframe it starts on.
    pub fn zero(&mut self, at: i64) {
        self.start = Some(at);
    }

    /// Writes a kept packet: its bytes (from `ring`), its time (µs), whether it is a keyframe,
    /// and its stream.
    pub fn write_bytes(&mut self, data: &[u8], pts: i64, key: bool, stream: usize) -> Result<(), String> {
        // SAFETY: our spare packet gets a fresh buffer of exactly `data`'s length (plus FFmpeg's
        // zeroed padding), filled before use; `write` then takes it.
        unsafe {
            let spare = self.spare;
            let e = ff::av_new_packet(spare, data.len() as i32);
            if e < 0 {
                return Err(format!("mp4 packet: {}", av_err(e)));
            }
            ptr::copy_nonoverlapping(data.as_ptr(), (*spare).data, data.len());
            ((*spare).pts, (*spare).dts) = (pts, pts);
            (*spare).flags = if key { ff::AV_PKT_FLAG_KEY } else { 0 };
            self.write(&mut *spare, stream)
        }
    }

    /// Takes `packet` of `stream` (it comes back empty) and writes that stream's one before it.
    pub fn write(&mut self, packet: &mut ff::AVPacket, stream: usize) -> Result<(), String> {
        let start = *self.start.get_or_insert(packet.pts);
        packet.pts -= start;
        packet.dts -= start;
        let held = self.held[stream];
        // SAFETY: our held packet; the new one is live.
        unsafe {
            if !(*held).data.is_null() {
                (*held).duration = packet.pts - (*held).pts;
                self.put(stream)?;
            }
            ff::av_packet_move_ref(held, packet);
        }
        Ok(())
    }

    /// The held packet of `stream` into the file (the muxer takes it).
    fn put(&mut self, stream: usize) -> Result<(), String> {
        // SAFETY: our held packet, into our open file's stream.
        let e = unsafe {
            let held = self.held[stream];
            ff::av_packet_rescale_ts(held, US, (*self.streams[stream]).time_base);
            (*held).stream_index = stream as i32;
            ff::av_interleaved_write_frame(self.ctx, held)
        };
        if e < 0 { Err(format!("mp4 write: {}", av_err(e))) } else { Ok(()) }
    }

    /// Ends the file at `end` (µs, the encoders' clock): each stream's last packet lasts until then.
    pub fn finish(mut self, end: i64) -> Result<(), String> {
        // SAFETY: our held packets and open file; Drop frees them after.
        unsafe {
            for stream in 0..self.held.len() {
                let held = self.held[stream];
                if !(*held).data.is_null() {
                    (*held).duration = (end - self.start.unwrap_or(end) - (*held).pts).max(1);
                    self.put(stream)?;
                }
            }
            let e = ff::av_write_trailer(self.ctx);
            if e < 0 { Err(format!("mp4 end: {}", av_err(e))) } else { Ok(()) }
        }
    }
}

/// Frees it whether it finished or not: the replay runs for days, so a failed save or recording
/// must not leave its FFmpeg memory behind.
impl Drop for Mp4 {
    fn drop(&mut self) {
        // SAFETY: ours, freed once here (av_packet_free empties the pointer it frees).
        unsafe {
            self.held.iter_mut().for_each(|h| ff::av_packet_free(h));
            ff::av_packet_free(&mut self.spare);
            ff::avio_closep(&mut (*self.ctx).pb);
            ff::avformat_free_context(self.ctx);
        }
    }
}

/// Writes `clip` (the kept stretch up to `end`, µs) into `path` with `streams` (pictures, then
/// sound when there is any) and says what went in; a file that failed half way is removed.
pub fn clip(clip: &Clip, streams: &[Params], path: &Path, end: i64) -> Result<String, String> {
    let sound = streams.len() > 1;
    let write = || {
        let mut file = Mp4::create(path, streams)?;
        let mut buf = Vec::new();
        for p in clip.packets.iter().filter(|p| !p.sound || sound) {
            clip.read(p, &mut buf).map_err(ring_err)?;
            file.write_bytes(&buf, p.pts, p.key, p.sound as usize)?;
        }
        file.finish(end)
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    let n = clip.packets.iter().filter(|p| p.sound && sound).count();
    Ok(format!("saved {:.1} s to {}: {} pictures, {n} sound packets", (end - clip.start) as f64 / 1e6, path.display(), clip.packets.iter().filter(|p| !p.sound).count()))
}
