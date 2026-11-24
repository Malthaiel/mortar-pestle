//! The PC's sound for the kept stretch (move 3.2): the default output's monitor (what the
//! speakers get), read from the sound server (PipeWire's PulseAudio side) through the
//! `pulseaudio` crate's plain wire format as mp-shell's sound box reads it, squeezed to opus by
//! FFmpeg's libopus, every packet stamped on the monotonic clock beside the pictures and kept in
//! the same ring (and a recording, `record`). When the default output changes, the recording moves to the new one's monitor
//! (as today's recorder does). One thread, waiting on the server between blocks.

use crate::enc::{Params, av_err};
use crate::now_us;
use crate::record::Kept;
use ffmpeg_sys_next as ff;
use pulseaudio::protocol::{self as pa, Command, SubscriptionMask, TagStructRead, TagStructReader};
use std::ffi::CString;
use std::io::{BufReader, Cursor, Read};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

const RATE: u32 = 48_000;
const CHANNELS: u8 = 2;
/// Bytes a sample of all channels takes: 32-bit float.
const FRAME: usize = CHANNELS as usize * 4;
/// Today's recorder's opus rate (gpu-screen-recorder `src/recorder/audio_codec.c`): the same quality.
const BITRATE: i64 = 128_000;
/// The server hands the sound over in blocks this long (ms): fewer wake-ups than one per opus
/// packet, still far under what a save could miss.
const BLOCK_MS: u32 = 100;
/// The sound's own clock (counted samples) is set again from the arrival time when the two
/// disagree by more than this (µs): the sound card's clock drifts from the monotonic one, and a
/// pause in the sound (an idle output) leaves a gap.
const DRIFT: i64 = 40_000;

pub struct Sound {
    sock: UnixStream,
    thread: JoinHandle<()>,
}

impl Sound {
    /// Starts hearing the default output into `kept`; with the opus stream's settings, for a
    /// file's header.
    pub fn start(kept: Arc<Mutex<Kept>>) -> Result<(Sound, Params), String> {
        let opus = Opus::new()?;
        let params = Params::of(opus.codec);
        let (sock, version) = connect().map_err(|e| format!("sound server: {e}"))?;
        let stop = sock.get_ref().try_clone().map_err(|e| format!("sound server: {e}"))?;
        let thread = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || {
                if let Err(e) = listen(sock, version, opus, &kept) {
                    eprintln!("mp-replay: sound stopped: {e}");
                }
            })
            .map_err(|e| format!("sound thread: {e}"))?;
        Ok((Sound { sock: stop, thread }, params))
    }

    /// Ends the connection (the thread's read fails) and waits for the thread.
    pub fn stop(self) {
        let _ = self.sock.shutdown(Shutdown::Both);
        let _ = self.thread.join();
    }
}

/// Signs in, as mp-shell's `sound::connect`, asking to hear when the server's defaults change.
fn connect() -> Result<(BufReader<UnixStream>, u16), Box<dyn std::error::Error>> {
    let path = pulseaudio::socket_path_from_env().ok_or("no sound server socket")?;
    let mut sock = BufReader::new(UnixStream::connect(path)?);
    let cookie = pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    let auth = pa::AuthParams { version: pa::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
    pa::write_command_message(sock.get_mut(), 0, &Command::Auth(auth), pa::MAX_VERSION)?;
    let version = pa::MAX_VERSION.min(pa::read_reply_message::<pa::AuthReply>(&mut sock, pa::MAX_VERSION)?.1.version);
    let mut props = pa::Props::new();
    props.set(pa::Prop::ApplicationName, c"Replay");
    pa::write_command_message(sock.get_mut(), 1, &Command::SetClientName(props), version)?;
    pa::read_reply_message::<pa::SetClientNameReply>(&mut sock, version)?;
    pa::write_command_message(sock.get_mut(), 2, &Command::Subscribe(SubscriptionMask::SERVER), version)?;
    pa::read_ack_message(&mut sock)?;
    Ok((sock, version))
}

/// Reads the connection until it ends: the server's answers and notices, and our stream's blocks.
fn listen(mut sock: BufReader<UnixStream>, version: u16, mut opus: Opus, kept: &Mutex<Kept>) -> Result<(), String> {
    let mut seq = 2;
    let mut send = |sock: &mut BufReader<UnixStream>, c: &Command| {
        seq += 1;
        pa::write_command_message(sock.get_mut(), seq, c, version).map(|()| seq).map_err(|e| e.to_string())
    };
    let mut asking = Some(send(&mut sock, &Command::GetServerInfo)?);
    let (mut monitor, mut making, mut channel): (Option<CString>, Option<u32>, Option<u32>) = (None, None, None);
    let mut payload = Vec::new();
    // Sound not yet squeezed, and the time of its first sample (µs).
    let (mut pending, mut at) = (Vec::new(), None::<i64>);
    let (mut blocks, mut resets) = (0u64, 0u64);
    let block = |frames: usize| (frames as i64 * 1_000_000) / RATE as i64;
    while let Ok(desc) = pa::read_descriptor(&mut sock) {
        payload.resize(desc.length as usize, 0);
        if sock.read_exact(&mut payload).is_err() {
            break;
        }
        if desc.channel != u32::MAX {
            if Some(desc.channel) != channel {
                continue;
            }
            // A block of sound: its first sample came one block's length before now.
            let seen = now_us() - block(payload.len() / FRAME);
            let expected = at.map(|t| t + block(pending.len() / FRAME));
            if expected.is_none_or(|e| (seen - e).abs() > DRIFT) {
                resets += expected.is_some() as u64;
                (pending, at) = (Vec::new(), Some(seen));
            }
            pending.extend_from_slice(&payload);
            blocks += 1;
            let size = opus.frame_size * FRAME;
            let mut used = 0;
            while pending.len() - used >= size {
                let t = at.expect("set above");
                opus.encode(&pending[used..used + size], t, |data, pts| kept.lock().unwrap().push(pts, data, false, true))?;
                at = Some(t + block(opus.frame_size));
                used += size;
            }
            pending.drain(..used);
            continue;
        }
        let mut r = Cursor::new(payload.as_slice());
        match Command::read_tag_prefixed(&mut r, version) {
            Ok((_, Command::SubscribeEvent(_))) if asking.is_none() => asking = Some(send(&mut sock, &Command::GetServerInfo)?),
            Ok((s, Command::Reply)) if Some(s) == asking => {
                asking = None;
                let info = pa::ServerInfo::read(&mut TagStructReader::new(&mut r, version), version).map_err(|e| e.to_string())?;
                let Some(sink) = info.default_sink_name else { continue };
                let wanted = CString::new([sink.as_bytes(), b".monitor"].concat()).expect("no NUL inside a C string");
                if monitor.as_ref() == Some(&wanted) {
                    continue;
                }
                if let Some(c) = channel.take() {
                    send(&mut sock, &Command::DeleteRecordStream(c))?;
                }
                let block_bytes = RATE * FRAME as u32 * BLOCK_MS / 1000;
                // The server keeps a buffer of `max_length` for the stream: its default (asked
                // as u32::MAX) cost pipewire-pulse +2.8-3.8 MB, a 1 s one +1.1 (pipewire itself
                // -1.5 more), measured 2026-11-24; 0.4 s saved no more. 1 s rides out a stall.
                let params = pa::RecordStreamParams {
                    sample_spec: pa::SampleSpec { format: pa::SampleFormat::Float32Le, channels: CHANNELS, sample_rate: RATE },
                    channel_map: pa::ChannelMap::stereo(),
                    source_name: Some(wanted.clone()),
                    buffer_attr: pa::stream::BufferAttr { max_length: 10 * block_bytes, target_length: u32::MAX, pre_buffering: u32::MAX, minimum_request_length: u32::MAX, fragment_size: block_bytes },
                    ..Default::default()
                };
                making = Some(send(&mut sock, &Command::CreateRecordStream(params))?);
                eprintln!("mp-replay: sound from {}", wanted.to_string_lossy());
                monitor = Some(wanted);
            }
            Ok((s, Command::Reply)) if Some(s) == making => {
                making = None;
                let reply = pa::CreateRecordStreamReply::read(&mut TagStructReader::new(&mut r, version), version).map_err(|e| e.to_string())?;
                channel = Some(reply.channel);
                (pending, at) = (Vec::new(), None);
            }
            Ok((_, Command::RecordStreamKilled(c))) if Some(c) == channel => {
                eprintln!("mp-replay: the sound server ended the sound stream");
                (channel, monitor) = (None, None);
            }
            Ok((s, Command::Error(e))) => {
                eprintln!("mp-replay: sound server refused #{s}: {e:?}");
                if Some(s) == making {
                    (making, monitor) = (None, None);
                }
            }
            _ => {}
        }
    }
    eprintln!("mp-replay: sound: {blocks} blocks, clock set again {resets} times");
    Ok(())
}

/// FFmpeg's libopus encoder, fed whole packets of interleaved 32-bit float sound.
struct Opus {
    codec: *mut ff::AVCodecContext,
    frame: *mut ff::AVFrame,
    packet: *mut ff::AVPacket,
    /// Samples a packet takes (the encoder's own size, read after it opens).
    frame_size: usize,
}

// SAFETY: made on one thread and then used only by the sound thread it moves to.
unsafe impl Send for Opus {}

impl Opus {
    fn new() -> Result<Opus, String> {
        // SAFETY: plain FFmpeg set-up on contexts it allocates; every pointer is checked.
        unsafe {
            let codec = ff::avcodec_find_encoder_by_name(c"libopus".as_ptr());
            if codec.is_null() {
                return Err("no libopus encoder in this FFmpeg".into());
            }
            let c = ff::avcodec_alloc_context3(codec);
            (*c).sample_fmt = ff::AVSampleFormat::AV_SAMPLE_FMT_FLT;
            (*c).sample_rate = RATE as i32;
            ff::av_channel_layout_default(&mut (*c).ch_layout, CHANNELS as i32);
            (*c).bit_rate = BITRATE;
            (*c).time_base = ff::AVRational { num: 1, den: 1_000_000 };
            (*c).flags |= ff::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            let e = ff::avcodec_open2(c, codec, ptr::null_mut());
            if e < 0 {
                return Err(format!("libopus: {}", av_err(e)));
            }
            Ok(Opus { codec: c, frame: ff::av_frame_alloc(), packet: ff::av_packet_alloc(), frame_size: (*c).frame_size as usize })
        }
    }

    /// Squeezes one packet's worth of `sound` starting at `pts` (µs); each packet out goes to `take`.
    fn encode(&mut self, sound: &[u8], pts: i64, mut take: impl FnMut(&[u8], i64) -> Result<(), String>) -> Result<(), String> {
        // SAFETY: our frame (emptied by every unref, so described again here) gets a fresh buffer
        // of `frame_size` samples = `sound`'s length; the packet FFmpeg fills holds `size` bytes
        // at `data`, unref'd after use.
        unsafe {
            let (f, c) = (self.frame, self.codec);
            ((*f).nb_samples, (*f).format, (*f).sample_rate) = ((*c).frame_size, (*c).sample_fmt as i32, (*c).sample_rate);
            ff::av_channel_layout_copy(&mut (*f).ch_layout, &(*c).ch_layout);
            let e = ff::av_frame_get_buffer(self.frame, 0);
            if e < 0 {
                return Err(format!("sound frame: {}", av_err(e)));
            }
            ptr::copy_nonoverlapping(sound.as_ptr(), (*self.frame).data[0], sound.len());
            (*self.frame).pts = pts;
            let e = ff::avcodec_send_frame(self.codec, self.frame);
            ff::av_frame_unref(self.frame);
            if e < 0 {
                return Err(format!("libopus: {}", av_err(e)));
            }
            while ff::avcodec_receive_packet(self.codec, self.packet) >= 0 {
                let p = &*self.packet;
                let kept = take(std::slice::from_raw_parts(p.data, p.size as usize), p.pts);
                ff::av_packet_unref(self.packet);
                kept?;
            }
        }
        Ok(())
    }
}
