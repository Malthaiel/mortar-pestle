//! Packets into an mp4 file through FFmpeg's muxer. A picture is made only when the screen
//! changed, so each one lasts until the next: every packet is held back one step to learn its
//! length, and the last lasts until the file ends (with none, mp4 gives the last picture no
//! time and players skip it). The file's clock starts at 0 at its first packet.

use crate::enc::{Encoder, av_err};
use ffmpeg_sys_next as ff;
use std::ffi::CString;
use std::path::Path;
use std::ptr;

pub struct Mp4 {
    ctx: *mut ff::AVFormatContext,
    stream: *mut ff::AVStream,
    /// The encoder's time base (µs), rescaled into the stream's as each packet goes in.
    from: ff::AVRational,
    /// The first packet's time, the file's 0.
    start: Option<i64>,
    /// The packet waiting for the next one (or the end) to learn its length.
    held: *mut ff::AVPacket,
}

impl Mp4 {
    pub fn create(path: &Path, enc: &Encoder) -> Result<Mp4, String> {
        let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| "a NUL in the file name")?;
        let err = |what: &str, e: i32| format!("{}: {what}: {}", path.display(), av_err(e));
        // SAFETY: plain FFmpeg set-up on a context it allocates; every pointer is checked, and
        // the encoder's context is live.
        unsafe {
            let mut ctx = ptr::null_mut();
            let e = ff::avformat_alloc_output_context2(&mut ctx, ptr::null(), c"mp4".as_ptr(), name.as_ptr());
            if e < 0 {
                return Err(err("mp4", e));
            }
            let stream = ff::avformat_new_stream(ctx, ptr::null());
            if stream.is_null() {
                return Err(format!("{}: no stream", path.display()));
            }
            ff::avcodec_parameters_from_context((*stream).codecpar, enc.codec);
            (*stream).time_base = (*enc.codec).time_base;
            let e = ff::avio_open(&mut (*ctx).pb, name.as_ptr(), ff::AVIO_FLAG_WRITE);
            if e < 0 {
                return Err(err("open", e));
            }
            let e = ff::avformat_write_header(ctx, ptr::null_mut());
            if e < 0 {
                return Err(err("header", e));
            }
            Ok(Mp4 { ctx, stream, from: (*enc.codec).time_base, start: None, held: ff::av_packet_alloc() })
        }
    }

    /// Takes `packet` (it comes back empty) and writes the one before it.
    pub fn write(&mut self, packet: &mut ff::AVPacket) -> Result<(), String> {
        let start = *self.start.get_or_insert(packet.pts);
        packet.pts -= start;
        packet.dts -= start;
        // SAFETY: our held packet; the new one is live.
        unsafe {
            if !(*self.held).data.is_null() {
                (*self.held).duration = packet.pts - (*self.held).pts;
                self.put()?;
            }
            ff::av_packet_move_ref(self.held, packet);
        }
        Ok(())
    }

    /// The held packet into the file (the muxer takes it).
    fn put(&mut self) -> Result<(), String> {
        // SAFETY: our held packet, into our open file.
        let e = unsafe {
            ff::av_packet_rescale_ts(self.held, self.from, (*self.stream).time_base);
            (*self.held).stream_index = 0;
            ff::av_interleaved_write_frame(self.ctx, self.held)
        };
        if e < 0 { Err(format!("mp4 write: {}", av_err(e))) } else { Ok(()) }
    }

    /// Ends the file at `end` (µs, the encoder's clock): the last picture lasts until then.
    pub fn finish(mut self, end: i64) -> Result<(), String> {
        // SAFETY: our held packet and open file, finished and freed once.
        unsafe {
            if !(*self.held).data.is_null() {
                (*self.held).duration = (end - self.start.unwrap_or(end) - (*self.held).pts).max(1);
                self.put()?;
            }
            ff::av_packet_free(&mut self.held);
            let e = ff::av_write_trailer(self.ctx);
            ff::avio_closep(&mut (*self.ctx).pb);
            ff::avformat_free_context(self.ctx);
            if e < 0 { Err(format!("mp4 end: {}", av_err(e))) } else { Ok(()) }
        }
    }
}
