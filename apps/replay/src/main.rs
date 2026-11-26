//! mp-replay: the instant replay (Replay Engine plan, step 2). Reads one screen through
//! gpu-screen-recorder's capped helper, paints it with the pointer into NV12 on our own
//! Vulkan device, and encodes HEVC through FFmpeg. A picture is made only when the screen or
//! the pointer changed, plus a keyframe every 2 s while it changes and one when it stops, so a
//! still screen costs next to nothing. What is kept lives on the drive (`ring`).
//!
//! `mp-replay --screen DP-1 [--keep 120] [--sound]` runs until SIGINT / SIGTERM (it finishes a
//! recording first) and takes its calls on the session bus (`bus`): save the kept stretch, record,
//! pause, stop. For tests, `--for <s>` ends it after a while and `--save <file>` writes what it
//! kept at the end. `--sound`: the PC's sound too. `--warm`: the throwaway first run (`warm_up`).
//! `--log <file>`: everything it says goes there (the strip starts it through niri, which throws
//! a started program's own output away); its last line is `mp-replay: stopped: <why>` when it
//! ends on an error, which the strip quotes in a notice.

mod bus;
mod enc;
mod gpu;
mod kms;
mod record;
mod ring;
mod save;
mod sound;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// At most this many pictures a second (DP-1 refreshes at 240).
const RATE: u32 = 60;
/// A keyframe at least this often (µs) while the screen changes, so a saved clip starts at most
/// this much before the moment asked.
const KEY_EVERY: i64 = 2_000_000;
/// The kept stretch's net (bytes): a full-screen 60 fps video keeps ~190 MB in 2 minutes, so
/// only something twice as busy reaches it; then the oldest seconds go (his pick 2026-11-12).
const NET: u64 = 400_000_000;

struct Args {
    screen: String,
    keep: i64,
    save: Option<PathBuf>,
    sound: bool,
    secs: Option<u64>,
    warm: bool,
    log: Option<PathBuf>,
}

fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let (mut screen, mut keep, mut save, mut secs, mut sound, mut warm, mut log) = (None, 120, None, None, false, false, None);
    while let Some(flag) = a.next() {
        let mut value = || a.next().ok_or(format!("{flag} wants a value"));
        match flag.as_str() {
            "--screen" => screen = Some(value()?),
            "--keep" => keep = value()?.parse().map_err(|_| "--keep wants whole seconds")?,
            "--save" => save = Some(PathBuf::from(value()?)),
            "--sound" => sound = true,
            "--for" => secs = Some(value()?.parse().map_err(|_| "--for wants whole seconds")?),
            "--warm" => warm = true,
            "--log" => log = Some(PathBuf::from(value()?)),
            _ => return Err(format!("unknown argument {flag}")),
        }
    }
    let usage = "usage: mp-replay --screen DP-1 [--keep 120] [--sound] [--log file] [--for 150] [--save kept.mp4]";
    Ok(Args { screen: screen.ok_or(usage)?, keep: keep * 1_000_000, save, sound, secs, warm, log })
}

/// Everything said from here on goes into `path`, made afresh (the `--warm` child, started
/// after, says its lines there too).
fn log_to(path: &std::path::Path) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // SAFETY: two open fds of ours; the file's own copy closes as `file` drops.
    if unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) } < 0 {
        return Err(format!("{}: {}", path.display(), std::io::Error::last_os_error()));
    }
    Ok(())
}

/// The kept stretch's folder: one per screen in the user's cache (on the drive; never the
/// runtime folder, which is RAM).
fn kept_dir(screen: &str) -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache");
    std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(home).join("mp-replay").join(screen)
}

/// A kept-stretch write that failed, in words.
fn ring_err(e: std::io::Error) -> String {
    format!("the kept stretch: {e}")
}

/// Now on the monotonic clock, in µs: every picture's and every sound packet's time.
fn now_us() -> i64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: a valid timespec to fill.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec * 1_000_000 + t.tv_nsec / 1000
}

fn main() {
    // SAFETY: plain C calls, before any thread starts: big blocks go straight back to the
    // system and every thread shares one memory pile (as apps/files).
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 131_072);
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
    // SIGTERM / SIGINT wait in a signalfd the picture loop reads each tick (as mp-player's poll),
    // on every thread's mask before the first thread starts.
    // SAFETY: `set` is a zeroed sigset_t that sigemptyset fills before any call reads it; the
    // calls take no other memory of ours.
    let sig = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        #[allow(clippy::disallowed_methods, reason = "the stop signals of a program with no window: mp_ui::colours::hold is mp-theme's tap in a windowed app, and mp-ui needs a drawing engine (mp-player keeps the same line)")]
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        libc::signalfd(-1, &set, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK)
    };
    if sig < 0 {
        eprintln!("mp-replay: signalfd: {}", std::io::Error::last_os_error());
        std::process::exit(1);
    }
    let ran = args().and_then(|a| {
        if let Some(path) = &a.log {
            log_to(path)?;
        }
        if a.warm { warm(&a.screen) } else { run(&a, sig) }
    });
    if let Err(e) = ran {
        // The strip's notice quotes what follows `stopped: ` (`apps/shell/src/record.rs` `said`).
        eprintln!("mp-replay: stopped: {e}");
        std::process::exit(1);
    }
}

/// SIGTERM or SIGINT came (`sig`, a non-blocking signalfd).
fn stopped(sig: i32) -> bool {
    let mut info = [0u8; 128];
    // SAFETY: 128 writable bytes, one signalfd_siginfo.
    unsafe { libc::read(sig, info.as_mut_ptr().cast(), info.len()) > 0 }
}

/// The screen `name`, its helper, our device and an encoder the size of the screen's first
/// picture (handed back too).
fn open(name: &str) -> Result<(kms::Screen, kms::Helper, gpu::Gpu, enc::Encoder, kms::Plane), String> {
    let screen = kms::Screen::open(name)?;
    let mut helper = kms::Helper::start(&screen.path)?;
    let gpu = gpu::Gpu::new(&screen.path)?;
    let first = helper.grab(screen.connector)?.screen.ok_or("the screen shows nothing")?;
    let enc = enc::Encoder::new(gpu.ffmpeg, first.width, first.height)?;
    Ok((screen, helper, gpu, enc, first))
}

/// The card's driver compiles our colour pass and its encoder on a program's first run (a new
/// build, a new driver) and then keeps its compiler's memory for the program's life: +45 MB,
/// read 2026-11-23 (97.9 MB against ~50). So a throwaway copy of this program, same file,
/// same settings, same surroundings, makes and uses everything once first (`warm`); the
/// driver keeps the compiled result on the drive (`~/.cache/nvidia/GLCache`) and this run
/// finds it there. A failed warm-up only costs that memory: said, and the run goes on.
///
/// Not covered, and nothing here can cover it (measured 2026-11-25, driver 620.73.04): 8-18 s
/// into some runs the driver builds a shader on a thread of its own and keeps +15-28 MB for the
/// program's life. It follows no call of ours (not the picture count: a 300-picture warm-up did
/// not wake it; not the pointer; not a busy screen), no driver setting stops it, and a start that
/// finds its result in the cache stays flat. `ram_check`'s line counts it in.
fn warm_up(screen: &str) {
    let ran = std::env::current_exe().and_then(|me| std::process::Command::new(me).args(["--warm", "--screen", screen]).status());
    match ran {
        Ok(s) if s.success() => {}
        Ok(s) => eprintln!("mp-replay: the warm-up run: {s}"),
        Err(e) => eprintln!("mp-replay: the warm-up run: {e}"),
    }
}

/// `--warm`: two pictures of the screen through the colour pass and the encoder, then out.
fn warm(name: &str) -> Result<(), String> {
    let (_screen, _helper, mut gpu, mut enc, first) = open(name)?;
    let shown = gpu.import(first)?.ok_or("the screen's format is not one the colour pass reads")?;
    for key in [true, false] {
        let mut pic = enc.picture()?;
        gpu.paint(&mut pic, shown, None)?;
        enc.send(now_us(), key)?;
        enc.packets(|_| Ok(()))?;
    }
    Ok(())
}

fn run(args: &Args, sig: i32) -> Result<(), String> {
    let bus = bus::start()?;
    warm_up(&args.screen);
    let (screen, mut helper, mut gpu, mut enc, first) = open(&args.screen)?;
    let (width, height) = (first.width, first.height);
    let dir = kept_dir(&args.screen);
    let ring = ring::Ring::new(dir.clone(), args.keep, NET).map_err(|e| format!("{}: {e}", dir.display()))?;
    let kept = Arc::new(Mutex::new(record::Kept { ring, rec: None }));
    let (sound, heard) = match args.sound {
        true => sound::Sound::start(kept.clone()).map(|(s, p)| (Some(s), Some(p)))?,
        false => (None, None),
    };
    let streams: Arc<[enc::Params]> = [Some(enc::Params::of(enc.codec)), heard].into_iter().flatten().collect();
    let key_now = Arc::new(AtomicBool::new(false));
    bus.serve(bus::Replay { kept: Arc::downgrade(&kept), streams: streams.clone(), key: key_now.clone() });
    eprintln!("mp-replay: {} {width}x{height}: {}", args.screen, screen.describe());

    let tick = Duration::from_secs(1) / RATE;
    let begun = Instant::now();
    let end = args.secs.map(|s| begun + Duration::from_secs(s));
    let mut next = Instant::now();
    let (mut screen_fb, mut pointer) = (0, kms::Pointer { fb: 0, x: i32::MIN, y: i32::MIN });
    let (mut shown, mut cursor) = (None, None);
    // `dirty`: a picture went out since the last keyframe, so a still screen still owes one.
    let (mut last_key, mut dirty, mut overlays, mut unread) = (i64::MIN, false, 0, 0);
    let (mut sent, mut grabs, mut packets, mut keys, mut bytes) = (0u64, 0u64, 0u64, 0u64, 0usize);
    let mut put = |p: &mut ffmpeg_sys_next::AVPacket| {
        let key = p.flags & ffmpeg_sys_next::AV_PKT_FLAG_KEY != 0;
        (packets, bytes, keys) = (packets + 1, bytes + p.size as usize, keys + key as u64);
        // SAFETY: the packet FFmpeg just filled holds `size` bytes at `data`.
        let data = unsafe { std::slice::from_raw_parts(p.data, p.size as usize) };
        kept.lock().unwrap().push(p.pts, data, key, false)
    };
    while !stopped(sig) && end.is_none_or(|e| Instant::now() < e) {
        next += tick;
        match next.checked_duration_since(Instant::now()) {
            Some(wait) => std::thread::sleep(wait),
            None => next = Instant::now(),
        }
        screen.wait_refresh();
        let (fb, at) = (screen.screen_fb(), screen.pointer());
        let changed = fb != screen_fb || at.fb != pointer.fb;
        let t = now_us();
        let due = t.saturating_sub(last_key) >= KEY_EVERY;
        // A recording starting or going on wants one now, still screen or not (`record`).
        let asked = key_now.swap(false, Relaxed);
        // One keyframe per still stretch: a repeat only when pictures went out since the last
        // one, so a clip can start inside the stillness on it (`ring`) and a still screen keeps
        // and writes nothing more.
        if !changed && at == pointer && !(due && dirty) && !asked {
            continue;
        }
        let key = due || asked;
        if changed {
            let grab = helper.grab(screen.connector)?;
            grabs += 1;
            if grab.overlays != overlays {
                eprintln!("mp-replay: {} overlay plane(s) on the screen, not in the picture", grab.overlays);
                overlays = grab.overlays;
            }
            // A picture the pass cannot read (a full-screen program's own buffer shown
            // straight, in a format we have no reader for or in several buffers) keeps the last
            // picture, said once, rather than ending the replay (mpv's ended it, 2026-11-24).
            let unreadable = match grab.screen {
                Some(s) if (s.width, s.height) != (width, height) => return Err(format!("the screen changed size to {}x{}", s.width, s.height)),
                Some(s) => {
                    let format = s.format;
                    match gpu.import(s)? {
                        Some(ino) => {
                            shown = Some(ino);
                            None
                        }
                        None => Some(format),
                    }
                }
                None => grab.unread,
            };
            match unreadable {
                Some(format) if format != unread => {
                    eprintln!("mp-replay: the screen shows format {format:#010x}, which the colour pass cannot read: the last picture stays");
                    unread = format;
                }
                Some(_) => {}
                None => unread = 0,
            }
            cursor = match grab.pointer {
                Some(c) if at.fb != 0 => gpu.import(c)?,
                _ => None,
            };
            screen_fb = fb;
        }
        pointer = at;
        let Some(s) = shown else {
            // Nothing shown yet to make that keyframe of: ask again next tick.
            key_now.fetch_or(asked, Relaxed);
            continue;
        };
        let mut pic = enc.picture()?;
        gpu.paint(&mut pic, s, cursor.map(|c| (c, at.x, at.y)))?;
        enc.send(t, key)?;
        // Its time, now: its packet may come out of the encoder only with the next picture.
        if asked && let Some(r) = &mut kept.lock().unwrap().rec {
            r.went_on(t);
        }
        sent += 1;
        if key {
            last_key = t;
        }
        dirty = !key;
        enc.packets(&mut put)?;
    }
    enc.drain()?;
    enc.packets(&mut put)?;
    drop(put);
    let now = now_us();
    if let Some(s) = sound {
        s.stop();
    }
    let rec = kept.lock().unwrap().rec.take();
    if let Some(r) = rec {
        match r.stop(now) {
            Ok(path) => eprintln!("mp-replay: the recording ended with the replay: {}", path.display()),
            Err(e) => eprintln!("mp-replay: the recording: {e}"),
        }
    }
    eprintln!("mp-replay: {} s: {sent} pictures ({grabs} grabs), {packets} packets ({keys} key), {:.1} MB", begun.elapsed().as_secs(), bytes as f64 / 1e6);
    if let Some(path) = &args.save {
        let clip = kept.lock().unwrap().ring.clip(now).ok_or("nothing kept yet")?;
        eprintln!("mp-replay: {}", save::clip(&clip, &streams, path, now)?);
    }
    Ok(())
}
