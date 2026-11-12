//! mp-replay: the instant replay (Replay Engine plan, step 2). Reads one screen through
//! gpu-screen-recorder's capped helper, paints it with the pointer into NV12 on our own
//! Vulkan device, and encodes HEVC through FFmpeg. A picture is made only when the screen or
//! the pointer changed, plus a keyframe every 2 s, so a still screen costs next to nothing.
//!
//! For now (move 2.2) it records to a file: `mp-replay --screen DP-1 --record out.mp4 --for 20`.

mod enc;
mod gpu;
mod kms;
mod save;

use std::path::PathBuf;
use std::time::{Duration, Instant};

/// At most this many pictures a second (DP-1 refreshes at 240).
const RATE: u32 = 60;
/// A keyframe at least this often (µs), so a saved clip can start anywhere in what is kept.
const KEY_EVERY: i64 = 2_000_000;

struct Args {
    screen: String,
    record: PathBuf,
    secs: u64,
}

fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let (mut screen, mut record, mut secs) = (None, None, None);
    while let Some(flag) = a.next() {
        let mut value = || a.next().ok_or(format!("{flag} wants a value"));
        match flag.as_str() {
            "--screen" => screen = Some(value()?),
            "--record" => record = Some(PathBuf::from(value()?)),
            "--for" => secs = Some(value()?.parse().map_err(|_| "--for wants whole seconds")?),
            _ => return Err(format!("unknown argument {flag}")),
        }
    }
    let usage = "usage: mp-replay --screen DP-1 --record out.mp4 --for 20";
    Ok(Args { screen: screen.ok_or(usage)?, record: record.ok_or(usage)?, secs: secs.ok_or(usage)? })
}

/// Now on the monotonic clock, in µs: every picture's (and later every sound packet's) time.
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
    let mut out = save::Mp4::create(&args.record, &enc)?;
    eprintln!("mp-replay: {} {width}x{height}: {}", args.screen, screen.describe());

    let tick = Duration::from_secs(1) / RATE;
    let end = Instant::now() + Duration::from_secs(args.secs);
    let mut next = Instant::now();
    let (mut screen_fb, mut pointer) = (0, kms::Pointer { fb: 0, x: i32::MIN, y: i32::MIN });
    let (mut shown, mut cursor) = (None, None);
    let (mut last_key, mut overlays) = (i64::MIN, 0);
    let (mut sent, mut grabs, mut packets, mut keys, mut bytes) = (0u64, 0u64, 0u64, 0u64, 0usize);
    let mut put = |p: &mut ffmpeg_sys_next::AVPacket| {
        (packets, bytes) = (packets + 1, bytes + p.size as usize);
        keys += (p.flags & ffmpeg_sys_next::AV_PKT_FLAG_KEY != 0) as u64;
        out.write(p)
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
        let key = t.saturating_sub(last_key) >= KEY_EVERY;
        if !changed && at == pointer && !key {
            continue;
        }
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
        enc.packets(&mut put)?;
    }
    enc.drain()?;
    enc.packets(&mut put)?;
    out.finish(now_us())?;
    eprintln!("mp-replay: {} s: {sent} pictures ({grabs} grabs), {packets} packets ({keys} key), {:.1} MB", args.secs, bytes as f64 / 1e6);
    Ok(())
}
