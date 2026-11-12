//! mp-replay: the instant replay (Replay Engine plan, step 2). Reads one screen through
//! gpu-screen-recorder's capped helper, paints it with the pointer into NV12 on our own
//! Vulkan device, and encodes HEVC through FFmpeg. A picture is made only when the screen or
//! the pointer changed, plus a keyframe every 2 s while it changes and one when it stops, so a
//! still screen costs next to nothing. What is kept lives on the drive (`ring`).
//!
//! For now (move 3.1) it runs for a while, then writes what it kept and/or what it recorded:
//! `mp-replay --screen DP-1 --keep 120 --for 150 --save kept.mp4 [--record all.mp4] [--sound]`
//! (`--sound`: the PC's sound too, into the kept stretch; a recording is pictures only for now).

mod enc;
mod gpu;
mod kms;
mod ring;
mod save;
mod sound;

use std::path::PathBuf;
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
    record: Option<PathBuf>,
    sound: bool,
    secs: u64,
}

fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let (mut screen, mut keep, mut save, mut record, mut secs, mut sound) = (None, 120, None, None, None, false);
    while let Some(flag) = a.next() {
        let mut value = || a.next().ok_or(format!("{flag} wants a value"));
        match flag.as_str() {
            "--screen" => screen = Some(value()?),
            "--keep" => keep = value()?.parse().map_err(|_| "--keep wants whole seconds")?,
            "--save" => save = Some(PathBuf::from(value()?)),
            "--record" => record = Some(PathBuf::from(value()?)),
            "--sound" => sound = true,
            "--for" => secs = Some(value()?.parse().map_err(|_| "--for wants whole seconds")?),
            _ => return Err(format!("unknown argument {flag}")),
        }
    }
    let usage = "usage: mp-replay --screen DP-1 [--keep 120] --for 150 [--save kept.mp4] [--record all.mp4] [--sound]";
    Ok(Args { screen: screen.ok_or(usage)?, keep: keep * 1_000_000, save, record, sound, secs: secs.ok_or(usage)? })
}

/// The kept stretch's folder: one per screen in the user's cache (on the drive; never the
/// runtime folder, which is RAM).
fn kept_dir(screen: &str) -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache");
    std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(home).join("mp-replay").join(screen)
}

/// Now on the monotonic clock, in µs: every picture's (and later every sound packet's) time.
/// A kept-stretch write that failed, in words.
fn ring_err(e: std::io::Error) -> String {
    format!("the kept stretch: {e}")
}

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
    if let Err(e) = args().and_then(|a| run(&a)) {
        eprintln!("mp-replay: {e}");
        std::process::exit(1);
    }
}

fn run(args: &Args) -> Result<(), String> {
    let screen = kms::Screen::open(&args.screen)?;
    let mut helper = kms::Helper::start(&screen.path)?;
    let mut gpu = gpu::Gpu::new(&screen.path)?;
    let first = helper.grab(screen.connector)?.screen.ok_or("the screen shows nothing")?;
    let (width, height) = (first.width, first.height);
    let mut enc = enc::Encoder::new(gpu.ffmpeg, width, height)?;
    let pictures = enc::Params::of(enc.codec);
    let mut out = args.record.as_deref().map(|p| save::Mp4::create(p, &[&pictures])).transpose()?;
    let dir = kept_dir(&args.screen);
    let ring = Arc::new(Mutex::new(ring::Ring::new(dir.clone(), args.keep, NET).map_err(|e| format!("{}: {e}", dir.display()))?));
    let sound = args.sound.then(|| sound::Sound::start(ring.clone())).transpose()?;
    eprintln!("mp-replay: {} {width}x{height}: {}", args.screen, screen.describe());

    let tick = Duration::from_secs(1) / RATE;
    let end = Instant::now() + Duration::from_secs(args.secs);
    let mut next = Instant::now();
    let (mut screen_fb, mut pointer) = (0, kms::Pointer { fb: 0, x: i32::MIN, y: i32::MIN });
    let (mut shown, mut cursor) = (None, None);
    // `dirty`: a picture went out since the last keyframe, so a still screen still owes one.
    let (mut last_key, mut dirty, mut overlays) = (i64::MIN, false, 0);
    let (mut sent, mut grabs, mut packets, mut keys, mut bytes) = (0u64, 0u64, 0u64, 0u64, 0usize);
    let mut put = |p: &mut ffmpeg_sys_next::AVPacket| {
        let key = p.flags & ffmpeg_sys_next::AV_PKT_FLAG_KEY != 0;
        (packets, bytes, keys) = (packets + 1, bytes + p.size as usize, keys + key as u64);
        // SAFETY: the packet FFmpeg just filled holds `size` bytes at `data`.
        let data = unsafe { std::slice::from_raw_parts(p.data, p.size as usize) };
        ring.lock().unwrap().push(p.pts, data, key, false).map_err(ring_err)?;
        out.as_mut().map_or(Ok(()), |o| o.write(p, 0))
    };
    while Instant::now() < end {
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
        // One keyframe per still stretch: a repeat only when pictures went out since the last
        // one, so a clip can start inside the stillness on it (`ring`) and a still screen keeps
        // and writes nothing more.
        if !changed && at == pointer && !(due && dirty) {
            continue;
        }
        let key = due;
        if changed {
            let grab = helper.grab(screen.connector)?;
            grabs += 1;
            if grab.overlays != overlays {
                eprintln!("mp-replay: {} overlay plane(s) on the screen, not in the picture", grab.overlays);
                overlays = grab.overlays;
            }
            if let Some(s) = grab.screen {
                if (s.width, s.height) != (width, height) {
                    return Err(format!("the screen changed size to {}x{}", s.width, s.height));
                }
                shown = Some(gpu.import(s)?);
            }
            cursor = match grab.pointer {
                Some(c) if at.fb != 0 => Some(gpu.import(c)?),
                _ => None,
            };
            screen_fb = fb;
        }
        pointer = at;
        let Some(s) = shown else { continue };
        let mut pic = enc.picture()?;
        gpu.paint(&mut pic, s, cursor.map(|c| (c, at.x, at.y)))?;
        enc.send(t, key)?;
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
    let sounds = sound.map(sound::Sound::stop);
    if let Some(o) = out {
        o.finish(now)?;
    }
    eprintln!("mp-replay: {} s: {sent} pictures ({grabs} grabs), {packets} packets ({keys} key), {:.1} MB", args.secs, bytes as f64 / 1e6);
    if let Some(path) = &args.save {
        let clip = ring.lock().unwrap().clip(now).ok_or("nothing kept yet")?;
        let streams: Vec<&enc::Params> = [Some(&pictures), sounds.as_ref()].into_iter().flatten().collect();
        let mut file = save::Mp4::create(path, &streams)?;
        let mut buf = Vec::new();
        for p in clip.packets.iter().filter(|p| !p.sound || sounds.is_some()) {
            clip.read(p, &mut buf).map_err(ring_err)?;
            file.write_bytes(&buf, p.pts, p.key, p.sound as usize)?;
        }
        file.finish(now)?;
        let n = clip.packets.iter().filter(|p| p.sound).count();
        eprintln!("mp-replay: saved {:.1} s: {} pictures, {n} sound packets", (now - clip.start) as f64 / 1e6, clip.packets.len() - n);
    }
    Ok(())
}
