//! FFmpeg's hevc_vulkan encoder on our own device: its pool of NV12 pictures (painted by
//! `gpu`), the encoder's settings, and the packets out.

use ash::vk;
use ash::vk::Handle as _;
use ffmpeg_sys_next as ff;
use std::ffi::CStr;
use std::ptr;

/// The detail level: gpu-screen-recorder's own default ("very high"), his pick 2026-11-11
/// (ledger L3: 18 doubles the memory a kept minute takes).
const QP: &CStr = c"25";
/// The encoder's own keyframe spacing, in pictures: a net only. `main` forces a keyframe
/// every 2 s of time, which at 60 a second comes first and restarts this count.
const GOP: i32 = 4 * 60;

/// An FFmpeg error code in words.
pub fn av_err(code: i32) -> String {
    let mut buf = [0 as std::ffi::c_char; 128];
    // SAFETY: the buffer and its length are right; av_strerror always ends it with NUL.
    unsafe {
        ff::av_strerror(code, buf.as_mut_ptr(), buf.len());
        CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
    }
}

/// A copy of an encoder's stream settings (size, codec, headers), for a file's header; unlike
/// the encoder it may go to (and be shared with) another thread.
pub struct Params(pub *mut ff::AVCodecParameters);

// SAFETY: an owned copy no one else points at, freed once in Drop.
unsafe impl Send for Params {}
// SAFETY: never written after `of`; a file's header only reads it (avcodec_parameters_copy), so
// the bus thread and the picture loop may share one.
unsafe impl Sync for Params {}

impl Params {
    pub fn of(codec: *const ff::AVCodecContext) -> Params {
        // SAFETY: a live, opened encoder context; the copy is ours.
        unsafe {
            let p = ff::avcodec_parameters_alloc();
            ff::avcodec_parameters_from_context(p, codec);
            Params(p)
        }
    }
}

impl Drop for Params {
    fn drop(&mut self) {
        // SAFETY: our own copy, freed once.
        unsafe { ff::avcodec_parameters_free(&mut self.0) };
    }
}

pub struct Encoder {
    pub codec: *mut ff::AVCodecContext,
    frames: *mut ff::AVBufferRef,
    frame: *mut ff::AVFrame,
    packet: *mut ff::AVPacket,
}

impl Encoder {
    /// `device`: our device as FFmpeg holds it (`gpu::Gpu::ffmpeg`).
    pub fn new(device: *mut ff::AVBufferRef, width: u32, height: u32) -> Result<Encoder, String> {
        // SAFETY: plain FFmpeg set-up on contexts it allocates; every pointer is checked.
        unsafe {
            let frames = ff::av_hwframe_ctx_alloc(device);
            if frames.is_null() {
                return Err("av_hwframe_ctx_alloc failed".into());
            }
            let fc = (*frames).data.cast::<ff::AVHWFramesContext>();
            (*fc).format = ff::AVPixelFormat::AV_PIX_FMT_VULKAN;
            (*fc).sw_format = ff::AVPixelFormat::AV_PIX_FMT_NV12;
            (*fc).width = width as i32;
            (*fc).height = height as i32;
            let e = ff::av_hwframe_ctx_init(frames);
            if e < 0 {
                return Err(format!("picture pool: {}", av_err(e)));
            }
            let codec = ff::avcodec_find_encoder_by_name(c"hevc_vulkan".as_ptr());
            if codec.is_null() {
                return Err("no hevc_vulkan encoder in this FFmpeg".into());
            }
            let c = ff::avcodec_alloc_context3(codec);
            (*c).width = width as i32;
            (*c).height = height as i32;
            (*c).pix_fmt = ff::AVPixelFormat::AV_PIX_FMT_VULKAN;
            (*c).time_base = ff::AVRational { num: 1, den: 1_000_000 };
            (*c).framerate = ff::AVRational { num: 60, den: 1 };
            (*c).color_range = ff::AVColorRange::AVCOL_RANGE_MPEG;
            (*c).colorspace = ff::AVColorSpace::AVCOL_SPC_BT709;
            (*c).color_primaries = ff::AVColorPrimaries::AVCOL_PRI_BT709;
            (*c).color_trc = ff::AVColorTransferCharacteristic::AVCOL_TRC_BT709;
            (*c).hw_frames_ctx = ff::av_buffer_ref(frames);
            // mp4 wants the stream headers up front, for a saved clip and a recording alike.
            (*c).flags |= ff::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            // gpu-screen-recorder's own four (measured 2026-11-11: with none set a still screen
            // made 115-122 KB P-frames, 36 MB per 5 s; with these 1.3 MB).
            (*c).max_b_frames = 0;
            (*c).gop_size = GOP;
            let mut opts: *mut ff::AVDictionary = ptr::null_mut();
            ff::av_dict_set(&mut opts, c"rc_mode".as_ptr(), c"cqp".as_ptr(), 0);
            ff::av_dict_set(&mut opts, c"qp".as_ptr(), QP.as_ptr(), 0);
            // One tray (FFmpeg's default two): each picture's packet comes out as it is sent. With
            // two, the newest stayed inside till the next picture (seconds on a still screen), so a
            // clip or a recording could end one picture short. Measured 2026-11-23: -16.8 MB on the
            // desktop (one 14.3 MB output buffer less), -13.5 during his full-screen video; the send
            // now waits for the encode (11.7 ms a picture on average, 20.4 at most) and 60 a second
            // still held: 2367 gaps, every one a whole tick (his pick 2026-11-12, move 4.3).
            ff::av_dict_set(&mut opts, c"async_depth".as_ptr(), c"1".as_ptr(), 0);
            let e = ff::avcodec_open2(c, codec, &mut opts);
            let unused = ff::av_dict_iterate(opts, ptr::null());
            let unused = (!unused.is_null()).then(|| CStr::from_ptr((*unused).key).to_string_lossy().into_owned());
            ff::av_dict_free(&mut opts);
            if e < 0 {
                return Err(format!("hevc_vulkan: {}", av_err(e)));
            }
            if let Some(key) = unused {
                return Err(format!("hevc_vulkan ignored the option {key}"));
            }
            Ok(Encoder { codec: c, frames, frame: ff::av_frame_alloc(), packet: ff::av_packet_alloc() })
        }
    }

    /// A free picture from the pool, to paint into, then `send`.
    pub fn picture(&mut self) -> Result<Picture, String> {
        // SAFETY: our frame is empty (unref'd after every send) and the pool is ours.
        unsafe {
            let e = ff::av_hwframe_get_buffer(self.frames, self.frame, 0);
            if e < 0 {
                return Err(format!("picture pool: {}", av_err(e)));
            }
            Ok(Picture { frames: (*self.frames).data.cast(), vk: (*self.frame).data[0].cast() })
        }
    }

    /// Encodes the picture just painted, at `pts` (µs on the monotonic clock); `key` forces
    /// a keyframe.
    pub fn send(&mut self, pts: i64, key: bool) -> Result<(), String> {
        // SAFETY: the frame holds a pool picture from `picture`; FFmpeg takes its own reference.
        let e = unsafe {
            (*self.frame).pts = pts;
            (*self.frame).pict_type = if key { ff::AVPictureType::AV_PICTURE_TYPE_I } else { ff::AVPictureType::AV_PICTURE_TYPE_NONE };
            let e = ff::avcodec_send_frame(self.codec, self.frame);
            ff::av_frame_unref(self.frame);
            e
        };
        if e < 0 { Err(format!("encode: {}", av_err(e))) } else { Ok(()) }
    }

    /// Asks for the last pictures still inside the encoder; `packets` then hands them out.
    pub fn drain(&mut self) -> Result<(), String> {
        // SAFETY: a null frame is FFmpeg's end-of-stream.
        let e = unsafe { ff::avcodec_send_frame(self.codec, ptr::null()) };
        if e < 0 { Err(format!("encode end: {}", av_err(e))) } else { Ok(()) }
    }

    /// Every packet ready now, each handed to `take` (which may keep it with av_packet_ref).
    pub fn packets(&mut self, mut take: impl FnMut(&mut ff::AVPacket) -> Result<(), String>) -> Result<(), String> {
        loop {
            // SAFETY: our own packet, unref'd after each use.
            let e = unsafe { ff::avcodec_receive_packet(self.codec, self.packet) };
            if e == ff::AVERROR(libc::EAGAIN) || e == ff::AVERROR_EOF {
                return Ok(());
            }
            if e < 0 {
                return Err(format!("encode: {}", av_err(e)));
            }
            // SAFETY: the packet FFmpeg just filled; unref'd whatever `take` did.
            let kept = take(unsafe { &mut *self.packet });
            // SAFETY: as above.
            unsafe { ff::av_packet_unref(self.packet) };
            kept?;
        }
    }
}

/// The picture `gpu` paints into: FFmpeg's pool frame, a two-plane NV12 image.
pub struct Picture {
    frames: *mut ff::AVHWFramesContext,
    vk: *mut ff::AVVkFrame,
}

/// What a submission needs to know of the picture, read under its lock.
pub struct Target {
    pub image: vk::Image,
    pub semaphore: vk::Semaphore,
    /// Wait for this value, signal the next.
    pub value: u64,
    pub access: vk::AccessFlags2,
    pub queue_family: u32,
}

impl Picture {
    pub fn image(&self) -> vk::Image {
        // SAFETY: a live pool frame from `Encoder::picture`.
        vk::Image::from_raw(unsafe { (*self.vk).img[0] })
    }

    /// Runs `submit` under the frame's lock, then records what it did as FFmpeg's own
    /// `ff_vk_exec_add_dep_frame` does (`libavutil/vulkan.c`, n9.0.2): the semaphore one
    /// on, the picture in GENERAL layout, written by a shader.
    pub fn submit(&mut self, submit: impl FnOnce(&Target) -> Result<(), String>) -> Result<(), String> {
        // SAFETY: frames and vk are the live pool context and frame from `Encoder::picture`;
        // the lock functions are FFmpeg's (filled in at av_hwframe_ctx_init).
        unsafe {
            let hw = (*self.frames).hwctx.cast::<ff::AVVulkanFramesContext>();
            let (lock, unlock) = ((*hw).lock_frame.ok_or("no lock_frame")?, (*hw).unlock_frame.ok_or("no unlock_frame")?);
            lock(self.frames, self.vk);
            let f = &mut *self.vk;
            let target = Target { image: vk::Image::from_raw(f.img[0]), semaphore: vk::Semaphore::from_raw(f.sem[0]), value: f.sem_value[0], access: vk::AccessFlags2::from_raw(f.access[0]), queue_family: f.queue_family[0] };
            let done = submit(&target);
            if done.is_ok() {
                f.sem_value[0] += 1;
                f.layout[0] = vk::ImageLayout::GENERAL.as_raw();
                f.access[0] = vk::AccessFlags2::SHADER_WRITE.as_raw();
            }
            unlock(self.frames, self.vk);
            done
        }
    }
}
