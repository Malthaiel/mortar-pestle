//! mp-voice: voice typing (Voice Notes plan). The Super + V press starts it and the let go
//! (SIGUSR1; SIGINT and SIGTERM the same) ends it. It records the mic with pw-record and
//! loads the picked Moonshine model at the same time, hands the sound to Moonshine's stream
//! as it comes so the words are worked out while he talks, and after the let go types the
//! words into the window that has the keys (`typing`) and exits: nothing runs or stays loaded
//! between presses.
//!
//! `$XDG_RUNTIME_DIR/mp-voice` holds its pid while it runs; a start while one lives exits at
//! once. Two minutes with no let go ends it as one. With the picked model not on the drive
//! yet it fetches it instead (a notice counting up, then one when ready) and types nothing.
//! Started by niri (no terminal), it says what each run cost, never the words, in
//! `$XDG_STATE_HOME/mp-voice.log`, made afresh each run.
//!
//! Settings' Voice page (Voice Notes step 3) asks it, so what a model is stays here alone:
//! `mp-voice --models` lists the sizes, `mp-voice --pick <word>` saves the pick and fetches
//! it when it isn't on the drive. Voice typing switched off there (`voice-off`), a start
//! ends at once.
//!
//! The right panel's Notes top row sets two more (his asks 2026-11-26): `voice-stamp`
//! (the time button lit) puts the time, as the top bar's clock writes it, in bold before
//! each page line; `voice-words` names a dictionary page, whose words (one a line) the
//! model leans toward on every hold, typed or into the page (Moonshine's `keyterms`).

mod moonshine;
mod typing;

use mp_child::child;

use std::fs;
use std::io::Read;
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
    let arg = std::env::args().nth(1);
    // Settings' Voice page reads the list; nothing else runs (and the last run's log stays).
    if arg.as_deref() == Some("--models") {
        return models();
    }
    // On Linux Moonshine leaves ONNX Runtime its pool of a thread per core, spinning while it
    // waits (its no-spin setting is Windows only: core/ort-utils/ort-utils.cpp
    // `ort_configure_cpu_threading` at d8d8fa29). The makers' switch runs it all on our one
    // thread: small, 10 s clip, 1.43 s of processor instead of 15.95, the same words and wait
    // (measured 2026-11-26).
    // SAFETY: first thing in main, before any thread starts.
    unsafe { std::env::set_var("MOONSHINE_ORT_SINGLE_THREAD", "1") };
    // niri throws a started program's output away: off a terminal, it goes to a file. A
    // failed one leaves the notices.
    // SAFETY: asks about our own stderr.
    if unsafe { libc::isatty(libc::STDERR_FILENO) } == 0 {
        let _ = mp_child::log_to(&xdg("XDG_STATE_HOME", ".local/state").join("mp-voice.log"));
    }
    let picking = arg.as_deref() == Some("--pick");
    if picking {
        if let Err(e) = pick(&std::env::args().nth(2).unwrap_or_default()) {
            eprintln!("mp-voice: pick: {e}");
            notice(0, "Voice model not picked", &e);
            std::process::exit(1);
        }
    } else if config().join("voice-off").exists() {
        // `mp_ui::parts::VOICE` off: niri's file has no shortcut for it then; a start by
        // hand ends here.
        eprintln!("mp-voice: off in Settings");
        return;
    }
    // Held for a pick too: the let go of a press (`pkill -USR1 -x mp-voice`) reaches every
    // copy, and would end a download.
    let sig = stop_signals();
    let pid = runtime().join("mp-voice");
    if !claim(&pid) {
        // A press while one fetches, or a pick while one listens: the next press fetches it.
        return;
    }
    let ran = if picking { get() } else { run(sig) };
    let _ = fs::remove_file(&pid);
    if let Err(e) = ran {
        eprintln!("mp-voice: stopped: {e}");
        notice(0, "Voice typing stopped", &e);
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

/// The desktop's settings folder, Settings' (`~/.config/mp-ui`).
fn config() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("mp-ui")
}

/// The size picked in Settings: its word in this file.
fn pick_file() -> PathBuf {
    config().join("voice-model")
}

/// Each size's folder of model files is in here.
fn models_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("mp-voice")
}

/// The size picked in Settings, Balanced when none is.
fn picked() -> (&'static str, u32, &'static str) {
    let want = fs::read_to_string(pick_file()).unwrap_or_default();
    SIZES.into_iter().find(|s| s.0 == want.trim()).unwrap_or(SIZES[1])
}

/// `--models`, for Settings' Voice page: the two folders it watches (the models', the
/// pick's), then a line a size: its word, name, download size in bytes, 1 when it is on the
/// drive, 1 when it is the pick (tabs between).
fn models() {
    let folder = models_dir();
    // Made here, so Settings can watch it before the first download.
    let _ = fs::create_dir_all(&folder);
    println!("{}\n{}", folder.display(), config().display());
    let picked = picked().0;
    for (word, arch, label) in SIZES {
        let bytes = moonshine::files(arch).map_or(0, |f| f.iter().filter_map(|f| f.2).sum::<u64>());
        println!("{word}\t{label}\t{bytes}\t{}\t{}", folder.join(word).is_dir() as u8, (word == picked) as u8);
    }
}

/// `--pick`: Settings' pick saved for the next press.
fn pick(word: &str) -> Result<(), String> {
    if !SIZES.iter().any(|s| s.0 == word) {
        return Err(format!("no model size {word:?}"));
    }
    mp_save::save(pick_file(), format!("{word}\n")).map_err(|e| format!("{}: {e}", pick_file().display()))
}

/// Fetches the picked model until the one picked is on the drive: a pick made while one
/// downloads is fetched after it.
fn get() -> Result<(), String> {
    loop {
        let (size, arch, label) = picked();
        let dir = models_dir().join(size);
        if dir.is_dir() {
            return Ok(());
        }
        fetch(&dir, arch, label)?;
    }
}

fn run(sig: i32) -> Result<(), String> {
    let (size, arch, _) = picked();
    let dir = models_dir().join(size);
    if !dir.is_dir() {
        return get();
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
    let words = dictionary();
    let mut options = vec![("decode_incomplete_lines", "false")];
    if !words.is_empty() {
        options.push(("keyterms", &words));
    }
    let stream = moonshine::Stream::open(&dir, arch, &options)?;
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
        "mp-voice: {size}: {:.1} s heard, {} dictionary words, loaded in {} ms, words {} ms after the let go, peak RAM {peak} MB, processor {cpu:.2} s",
        heard as f32 / moonshine::RATE as f32,
        if words.is_empty() { 0 } else { words.split(',').count() },
        loaded.as_millis(),
        wait.as_millis()
    );
    if heard < SHORTEST || words.is_empty() {
        eprintln!("mp-voice: nothing to type");
        return Ok(());
    }
    // Voice into the page (the right panel's voice button, Voice Notes step 5): while
    // `voice-page` holds a page (the shell writes it), each hold is a new line at that
    // page's end instead of typing; the page gone, typed as usual, with a notice.
    if let Ok(page) = fs::read_to_string(config().join("voice-page")) {
        let page = PathBuf::from(page.trim_end());
        match fs::read(&page) {
            Ok(mut all) => {
                let stamp = config().join("voice-stamp").exists().then(|| mp_time::clock(&mp_time::now()));
                all.extend(page_line(&all, &words, stamp.as_deref()));
                mp_save::save(&page, &all).map_err(|e| format!("{}: {e}", page.display()))?;
                eprintln!("mp-voice: added a line to the page");
                return Ok(());
            }
            Err(e) => {
                notice(0, "Voice page not found", &format!("{}: {e}. Typed instead.", page.display()));
            }
        }
    }
    let typing = Instant::now();
    // A space after, so the next hold's words don't run on.
    let text = format!("{words} ");
    typing::type_text(&text)?;
    eprintln!("mp-voice: typed {} characters in {} ms", text.chars().count(), typing.elapsed().as_millis());
    Ok(())
}


/// What a hold adds to a page `all`: its words on a line of their own, ending the file,
/// after the time in bold when `stamp` holds one (`**09:21PM** words`, his pick).
fn page_line(all: &[u8], words: &str, stamp: Option<&str>) -> Vec<u8> {
    let start = if all.is_empty() || all.ends_with(b"\n") { "" } else { "\n" };
    let stamp = stamp.map(|t| format!("**{t}** ")).unwrap_or_default();
    format!("{start}{stamp}{words}\n").into_bytes()
}

/// The dictionary picked in the right panel (`voice-words` names its page), as Moonshine's
/// `keyterms` want it: its words, one a line, joined by commas; empty with none picked.
fn dictionary() -> String {
    let Ok(page) = fs::read_to_string(config().join("voice-words")) else { return String::new() };
    match fs::read_to_string(page.trim_end()) {
        Ok(text) => terms(&text),
        Err(e) => {
            eprintln!("mp-voice: dictionary {}: {e}", page.trim_end());
            String::new()
        }
    }
}

/// A dictionary page's words: one a line, a list's mark (`- `, `* `, `1. `, a tick) taken
/// off, headings, the frontmatter and empty lines skipped; a comma splits a line in two
/// (the comma is how the terms are told apart).
fn terms(page: &str) -> String {
    let mut lines = page.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim_end() == "---") {
        lines.next();
        lines.by_ref().find(|l| l.trim_end() == "---");
    }
    let mut out: Vec<&str> = Vec::new();
    for line in lines {
        let mut l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        l = l.strip_prefix(['-', '*', '+']).map_or(l, str::trim_start);
        if let Some((_, rest)) = l.split_once(". ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            l = rest.trim_start();
        }
        for tick in ["[ ] ", "[x] ", "[X] "] {
            l = l.strip_prefix(tick).unwrap_or(l);
        }
        out.extend(l.split(',').map(str::trim).filter(|t| !t.is_empty()));
    }
    out.join(",")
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

/// Fetches a model's files into `dir`, whole or not at all: one notice, counting up each
/// second as the files come (replaced in place), then saying it is ready.
fn fetch(dir: &Path, arch: u32, label: &'static str) -> Result<(), String> {
    let files = moonshine::files(arch)?;
    let total = files.iter().filter_map(|f| f.2).sum::<u64>();
    let mb = |b: u64| b / 1_000_000;
    let id = notice(0, "Getting the voice model", &format!("{label}, {} MB. Voice typing works once it is here.", mb(total)));
    let new = dir.with_extension("new");
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new).map_err(|e| format!("{}: {e}", new.display()))?;
    let (stop, stopped) = mpsc::channel::<()>();
    let counted = new.clone();
    // Each count replaces the last; its id kept, so a first notice that failed (0) is not
    // followed by a new one every second.
    let counter = std::thread::spawn(move || {
        let mut id = id;
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(Duration::from_secs(1)) {
            let have: u64 = fs::read_dir(&counted).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
            id = notice(id, "Getting the voice model", &format!("{label}: {} of {} MB", mb(have), mb(total)));
        }
        id
    });
    for (name, url, size) in &files {
        // The library's own list; still, a name must be one plain file and an address a web one.
        if name.contains('/') || name.starts_with('.') || !url.starts_with("https://") {
            let _ = fs::remove_dir_all(&new);
            return Err(format!("an odd entry in Moonshine's file list: {name} {url}"));
        }
        let to = new.join(name);
        let got = child(&mut Command::new("curl")).args(["-sSfL", "--speed-limit", "10000", "--speed-time", "30", "-A", AGENT, "-o"]).arg(&to).arg(url).status();
        let whole = got.is_ok_and(|s| s.success()) && size.is_none_or(|s| fs::metadata(&to).is_ok_and(|m| m.len() == s));
        if !whole {
            let _ = fs::remove_dir_all(&new);
            return Err(format!("could not fetch {url}"));
        }
    }
    // The counter stops before the last word, so no count lands over it.
    drop(stop);
    let id = counter.join().unwrap_or(id);
    fs::rename(&new, dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    notice(id, "Voice model ready", &format!("{label} is on the drive."));
    Ok(())
}

/// A desktop notice (mp-shell serves them), in place of notice `replaces` when not 0; its id,
/// 0 when it failed (said on stderr).
fn notice(replaces: u32, summary: &str, body: &str) -> u32 {
    let sent = zbus::block_on(async {
        let bus = zbus::Connection::session().await?;
        let hints = std::collections::HashMap::<&str, zbus::Variant>::new();
        let call = ("Voice typing", replaces, "", summary, body, Vec::<&str>::new(), hints, -1i32);
        bus.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &call).await?.body().deserialize::<u32>()
    });
    sent.unwrap_or_else(|e| {
        eprintln!("mp-voice: notice: {e}");
        0
    })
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
    #[test]
    fn a_hold_is_a_line_at_the_page_end() {
        assert_eq!(super::page_line(b"", "hi", None), b"hi\n");
        assert_eq!(super::page_line(b"# Page\n", "hi", None), b"hi\n");
        assert_eq!(super::page_line(b"# Page", "hi", None), b"\nhi\n");
        assert_eq!(super::page_line(b"", "hi", Some("09:21PM")), b"**09:21PM** hi\n");
    }

    #[test]
    fn a_dictionary_page_is_its_words() {
        let page = "---\ntags: words\n---\n# Deadlock\n\n- Lady Geist\n* Mo & Krill\n1. McGinnis\n- [ ] Vindicta\nHaze, Ivy\n";
        assert_eq!(super::terms(page), "Lady Geist,Mo & Krill,McGinnis,Vindicta,Haze,Ivy");
    }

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
