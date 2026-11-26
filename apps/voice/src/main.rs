//! mp-voice: voice typing (Voice Notes plan). The Super + V press starts it and the let go
//! (SIGUSR1; SIGINT and SIGTERM the same) ends it. It records the mic with pw-record and
//! loads the picked Moonshine model at the same time, hands the sound to Moonshine's stream
//! as it comes so the words are worked out while he talks, and after the let go hands the
//! words on and exits: nothing runs or stays loaded between presses. Plan step 1: the words
//! go to stderr, with what the run cost.
//!
//! `$XDG_RUNTIME_DIR/mp-voice` holds its pid while it runs; a start while one lives exits at
//! once. Two minutes with no let go ends it as one. With the picked model not on the drive
//! yet it fetches it instead (a notice before and after) and types nothing.

mod moonshine;

use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// The longest hold: a lost let go ends here.
const CAP: Duration = Duration::from_secs(120);
/// Less sound than this (0.3 s) types nothing: a tap, not words.
const SHORTEST: usize = moonshine::RATE as usize * 3 / 10;
const AGENT: &str = "MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )";
/// Settings' three sizes (Fast / Balanced / Best): the word in `~/.config/mp-ui/voice-model`
/// and the model's folder, its MOONSHINE_MODEL_ARCH_* (the header), its name in notices.
const SIZES: [(&str, u32, &str); 3] = [("tiny", 2, "Fast"), ("small", 4, "Balanced"), ("medium", 5, "Best")];

fn main() {
    // On Linux Moonshine leaves ONNX Runtime its pool of a thread per core, spinning while it
    // waits (its no-spin setting is Windows only: core/ort-utils/ort-utils.cpp
    // `ort_configure_cpu_threading` at d8d8fa29). The makers' switch runs it all on our one
    // thread: small, 10 s clip, 1.43 s of processor instead of 15.95, the same words and wait
    // (measured 2026-11-26).
    // SAFETY: first thing in main, before any thread starts.
    unsafe { std::env::set_var("MOONSHINE_ORT_SINGLE_THREAD", "1") };
    let sig = stop_signals();
    let pid = runtime().join("mp-voice");
    if !claim(&pid) {
        return;
    }
    let ran = run(sig);
    let _ = fs::remove_file(&pid);
    if let Err(e) = ran {
        eprintln!("mp-voice: stopped: {e}");
        notice("Voice typing stopped", &e);
        std::process::exit(1);
    }
}

/// The let go and the stop signals, held on every thread before the first starts and read
/// from a signalfd (as mp-replay's).
fn stop_signals() -> i32 {
    // SAFETY: `set` is zeroed, then filled by sigemptyset before any call reads it.
    let fd = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in [libc::SIGUSR1, libc::SIGINT, libc::SIGTERM] {
            libc::sigaddset(&mut set, s);
        }
        #[allow(clippy::disallowed_methods, reason = "the let go of a program with no window: mp_ui::signals hands taps to a window's loop, and mp-ui needs a drawing engine (mp-replay and mp-player keep the same line)")]
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        libc::signalfd(-1, &set, libc::SFD_CLOEXEC)
    };
    if fd < 0 {
        eprintln!("mp-voice: signalfd: {}", std::io::Error::last_os_error());
        std::process::exit(1);
    }
    fd
}

/// `$XDG_RUNTIME_DIR` (`/tmp` when unset), read here as mp-replay does: no window kit.
fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// `$XDG_<…>` when set, else `~/<default>`.
fn xdg(var: &str, default: &str) -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(default);
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(home)
}

/// Takes the pid file at `path`, or false while a live copy of this program holds it. The
/// pid goes into a file of its own first, then is linked in whole: no one reads it half made.
fn claim(path: &Path) -> bool {
    let me = std::process::id();
    let own = path.with_extension(me.to_string());
    let made = fs::File::create(&own).and_then(|mut f| std::io::Write::write_all(&mut f, me.to_string().as_bytes()));
    if let Err(e) = made {
        eprintln!("mp-voice: {}: {e}", own.display());
        return false;
    }
    let mut took = fs::hard_link(&own, path).is_ok();
    if !took && !alive(path) {
        // Left by a copy that ended without removing it.
        let _ = fs::remove_file(path);
        took = fs::hard_link(&own, path).is_ok();
    }
    let _ = fs::remove_file(&own);
    took
}

/// The pid in `path` is a running copy of this program.
fn alive(path: &Path) -> bool {
    let comm = |pid: &str| fs::read_to_string(format!("/proc/{pid}/comm")).ok();
    let held = fs::read_to_string(path).unwrap_or_default();
    !held.trim().is_empty() && comm(held.trim()).is_some_and(|c| Some(c) == comm("self"))
}

/// The size picked in Settings (`~/.config/mp-ui/voice-model`), Balanced when none is.
fn picked() -> (&'static str, u32, &'static str) {
    let want = fs::read_to_string(xdg("XDG_CONFIG_HOME", ".config").join("mp-ui/voice-model")).unwrap_or_default();
    SIZES.into_iter().find(|s| s.0 == want.trim()).unwrap_or(SIZES[1])
}

fn run(sig: i32) -> Result<(), String> {
    let (size, arch, label) = picked();
    let dir = xdg("XDG_DATA_HOME", ".local/share").join("mp-voice").join(size);
    if !dir.is_dir() {
        return fetch(&dir, arch, label);
    }
    let start = Instant::now();
    let mut rec = child(&mut Command::new("pw-record"))
        .args(["--raw", "--rate", "16000", "--channels", "1", "--format", "f32", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("pw-record: {e}"))?;
    let (tx, rx) = mpsc::channel();
    let sound = rec.stdout.take().ok_or("pw-record gave no sound")?;
    std::thread::spawn(move || listen(sound, &tx));
    let let_go = watch(sig, rec.id());
    // The model loads while he talks; what he says meanwhile waits in `rx`. A line's words
    // are worked out once he pauses, not again with every new piece: on his clips about half
    // the processor (small, 30 s: 4.2 s instead of 7.7), the same words, at most ~0.1 s more
    // wait on a short phrase (his pick 2026-11-26).
    let stream = moonshine::Stream::open(&dir, arch, &[("decode_incomplete_lines", "false")])?;
    let loaded = start.elapsed();
    let mut heard = 0;
    while let Ok(piece) = rx.recv() {
        heard += piece.len();
        stream.add(&piece)?;
        while let Ok(more) = rx.try_recv() {
            heard += more.len();
            stream.add(&more)?;
        }
        stream.update()?;
    }
    let Some(at) = let_go.get().copied() else {
        // pw-record ended by itself: no mic, or the sound server gone.
        let mut why = String::new();
        if let Some(mut e) = rec.stderr.take() {
            let _ = e.read_to_string(&mut why);
        }
        let _ = rec.wait();
        return Err(format!("pw-record stopped: {}", why.trim()));
    };
    let _ = rec.wait();
    let words = stream.finish()?;
    let wait = at.elapsed();
    let (peak, cpu) = usage();
    eprintln!(
        "mp-voice: {size}: {:.1} s heard, loaded in {} ms, words {} ms after the let go, peak RAM {peak} MB, processor {cpu:.2} s",
        heard as f32 / moonshine::RATE as f32,
        loaded.as_millis(),
        wait.as_millis()
    );
    if heard < SHORTEST || words.is_empty() {
        eprintln!("mp-voice: nothing to type");
    } else {
        eprintln!("mp-voice: words: {words}");
    }
    Ok(())
}

/// A child that dies with mp-voice, its signals unblocked first (mp-player's `child`,
/// apps/player/src/web.rs). Rust's std hands a child the starting thread's held signals
/// ("Inherit the signal mask from the parent", std/src/sys/process/unix/unix.rs, rustc
/// 1.100): pw-record started bare never heard the SIGINT that stops it and the run hung
/// (2026-11-26: its SigBlk 0x4202, the SIGINT left pending).
fn child(cmd: &mut Command) -> &mut Command {
    // SAFETY: async-signal-safe calls only between fork and exec. The death signal comes
    // when the thread that started it ends: the main thread, which lives to the end.
    unsafe {
        cmd.pre_exec(|| {
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        })
    }
}

/// Reads pw-record's sound (little-endian floats) and sends it on in pieces as it comes.
fn listen(mut sound: impl Read, tx: &mpsc::Sender<Vec<f32>>) {
    // 100 ms at 16 kHz; a float cut between two reads waits for its other bytes.
    let mut buf = [0u8; 6400];
    let mut have = 0;
    loop {
        match sound.read(&mut buf[have..]) {
            Ok(0) | Err(_) => return,
            Ok(n) => have += n,
        }
        let whole = have / 4 * 4;
        let piece = buf[..whole].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        if tx.send(piece).is_err() {
            return;
        }
        buf.copy_within(whole..have, 0);
        have -= whole;
    }
}

/// Waits on its own thread for the let go (or `CAP`), notes when it came and stops pw-record
/// (`rec`) at once, so nothing said after the let go is heard even while the model loads.
fn watch(sig: i32, rec: u32) -> Arc<OnceLock<Instant>> {
    let at = Arc::new(OnceLock::new());
    let mine = at.clone();
    std::thread::spawn(move || {
        let mut fd = libc::pollfd { fd: sig, events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd of ours; a pending signal makes the signalfd readable.
        unsafe { libc::poll(&mut fd, 1, CAP.as_millis() as i32) };
        let _ = mine.set(Instant::now());
        // SAFETY: SIGINT to our own child, which ends it after its last sound.
        unsafe { libc::kill(rec as i32, libc::SIGINT) };
    });
    at
}

/// Fetches a model's files into `dir`, whole or not at all, with a notice before and after.
fn fetch(dir: &Path, arch: u32, label: &str) -> Result<(), String> {
    let files = moonshine::files(arch)?;
    let mb = files.iter().filter_map(|f| f.2).sum::<u64>() / 1_000_000;
    notice("Getting the voice model", &format!("{label}, {mb} MB. Voice typing works once it is here."));
    let new = dir.with_extension("new");
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new).map_err(|e| format!("{}: {e}", new.display()))?;
    for (name, url, size) in &files {
        // The library's own list; still, a name must be one plain file and an address a web one.
        if name.contains('/') || name.starts_with('.') || !url.starts_with("https://") {
            let _ = fs::remove_dir_all(&new);
            return Err(format!("an odd entry in Moonshine's file list: {name} {url}"));
        }
        let to = new.join(name);
        let got = Command::new("curl").args(["-sSfL", "--speed-limit", "10000", "--speed-time", "30", "-A", AGENT, "-o"]).arg(&to).arg(url).status();
        let whole = got.is_ok_and(|s| s.success()) && size.is_none_or(|s| fs::metadata(&to).is_ok_and(|m| m.len() == s));
        if !whole {
            let _ = fs::remove_dir_all(&new);
            return Err(format!("could not fetch {url}"));
        }
    }
    fs::rename(&new, dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    notice("Voice model ready", &format!("{label} is on the drive."));
    Ok(())
}

/// A desktop notice (mp-shell serves them); a failed one goes to stderr.
fn notice(summary: &str, body: &str) {
    let sent = zbus::block_on(async {
        let bus = zbus::Connection::session().await?;
        let hints = std::collections::HashMap::<&str, zbus::Variant>::new();
        let call = ("Voice typing", 0u32, "", summary, body, Vec::<&str>::new(), hints, -1i32);
        bus.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &call).await
    });
    if let Err(e) = sent {
        eprintln!("mp-voice: notice: {e}");
    }
}

/// This run's peak RAM (MB) and processor time (s), as the kernel counted them.
fn usage() -> (i64, f64) {
    // SAFETY: getrusage fills the zeroed struct.
    let u = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        u
    };
    let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    (u.ru_maxrss / 1024, secs(u.ru_utime) + secs(u.ru_stime))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_cut_mid_float_comes_out_whole() {
        // Three bytes a read: every float spans two reads.
        struct Drip(Vec<u8>, usize);
        impl Read for Drip {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = 3.min(self.0.len() - self.1).min(buf.len());
                buf[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
                self.1 += n;
                Ok(n)
            }
        }
        let want = [0.5f32, -1.0, 0.25, 0.0, 1.0];
        let bytes = want.iter().flat_map(|f| f.to_le_bytes()).collect();
        let (tx, rx) = mpsc::channel();
        listen(Drip(bytes, 0), &tx);
        drop(tx);
        assert_eq!(rx.iter().flatten().collect::<Vec<_>>(), want);
    }

    #[test]
    fn a_child_starts_with_no_signal_held() {
        // SAFETY: this test thread's own mask; the child is started from this thread.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGINT);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }
        let mut sleep = child(Command::new("sleep").arg("5")).spawn().unwrap();
        let status = fs::read_to_string(format!("/proc/{}/status", sleep.id())).unwrap();
        sleep.kill().unwrap();
        let _ = sleep.wait();
        let held = status.lines().find_map(|l| l.strip_prefix("SigBlk:")).unwrap().trim();
        assert_eq!(u64::from_str_radix(held, 16).unwrap(), 0);
    }

    #[test]
    fn one_live_copy_holds_the_pid_file() {
        let dir = std::env::temp_dir().join(format!("mp-voice-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mp-voice");
        assert!(claim(&path));
        // Held by this live process: a second claim is turned away.
        assert!(!claim(&path));
        // Left behind by a dead one: taken over.
        std::fs::File::create(&path).and_then(|mut f| std::io::Write::write_all(&mut f, b"999999999")).unwrap();
        assert!(claim(&path));
        fs::remove_dir_all(&dir).unwrap();
    }
}
