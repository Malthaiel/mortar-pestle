//! The screen recorder's process side (Side Panel Recorder plan; the side panel's box it
//! serves is `recorder.rs`, the replay's pop-up `capture.rs`). niri starts every recorder
//! (`Spawn`), so it outlives the panel and a shell restart (the shell is a service).
//!
//! - **Instant replay** (Malthaiel's asks 2026-11-04): always on unless he turns it
//!   Off, one screen, the last 30 s / 1 min / 2 min kept, HEVC at up to 60 pictures a
//!   second, sound off at first. Since Replay Engine step 3 (2026-11-24) it is our own
//!   `mp-replay` (`apps/replay`), called on the session bus; the strip names every file it
//!   writes. His choices live in a small file (`want`); the shell starts the replay as it
//!   starts and checks again each time the panel opens (`sync`), and watches it while it
//!   runs (`watch`). A tap saves the whole kept stretch (`save`) as
//!   `Clip from 2026-11-04 13-12-43.mp4` beside the recordings. No old-recorder backup (his
//!   pick 2026-11-24): a replay that can't start is said in a notice and stays off; one that
//!   stops by itself is said and started again once.
//! - **A recording** of the replay's screen with the replay's sound runs inside the
//!   replay, pause included. An area, another screen, other sound, or the replay Off gets
//!   gpu-screen-recorder of its own, HEVC Vulkan (his pick 2026-11-04; H.264 Vulkan
//!   before), with pause = SIGUSR2; its stop = SIGINT finishes the file first (0.12-0.23 s,
//!   measured 2026-11-03).
//!
//! What runs is read from the live processes each time, never assumed: the recorders
//! from /proc (`comm` is cut to 15 letters), the replay's settings from its own command
//! line, a recording inside it from the file it holds open, how long a recording has
//! run from its start. Paused is the one thing a process can't tell, so each pause is
//! noted in a file named by its pid in the runtime folder (memory, gone at sign-out).
//!
//! - **A Scribe recording** (Scribe plan step 2, the right panel's Scribe tab): its own
//!   gpu-screen-recorder, told from the camera's by the file it writes (in `scribe_folder`),
//!   keeping three sound tracks, sound alone or with video of a screen or an area.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::Color;
use serde_json::json;

use crate::{clock, niri, notices};

/// When the last clip landed on the disk (ms since 1970): the replay picture shows a
/// check for a moment after.
pub static SAVED: AtomicU64 = AtomicU64::new(0);

/// gpu-screen-recorder's `comm`: a recording of its own.
const COMM: &str = "gpu-screen-reco";
/// The replay's program, and where it takes its calls (`apps/replay/src/bus.rs`).
const ENGINE: &str = "mp-replay";
const NAME: &str = "dev.malthaiel.MortarPestle.Replay";
const PATH: &str = "/dev/malthaiel/MortarPestle/Replay";
/// The word a recording's file name starts with (`Recording from <date>.mp4`).
const RECORDING: &str = "Recording";
/// A Scribe recording's sound tracks, in `mp-scribe`'s order (`apps/scribe` `TRACKS`): the
/// mic, Discord's call, everything but Discord. Discord's sound is named `WEBRTC
/// VoiceEngine`, and only while in a call (Scribe step 1): out of one, gpu-screen-recorder
/// says so and starts anyway ("for applications that haven't started yet", 2026-12-05).
const SCRIBE_SOUND: [&str; 3] = ["default_input", "app:WEBRTC VoiceEngine", "app-inverse:WEBRTC VoiceEngine"];
/// The replay's lengths, his rows: 30 s (the default), 1 min, 2 min.
pub const LENGTHS: [u32; 3] = [30, 60, 120];
/// A started replay answers on the bus in ~0.3 s, warm or cold (measured 2026-11-24): one
/// that hasn't by this is given up on.
const READY: Duration = Duration::from_secs(5);
/// How often a start looks for that answer.
const POLL: Duration = Duration::from_millis(100);
/// A replay told to stop is gone in ~45 ms (measured 2026-11-24): one still there after
/// this is killed.
const GONE: Duration = Duration::from_secs(1);
/// A replay that stops by itself sooner than this after its start (ms) isn't started
/// again, so a broken one can't start and stop over and over.
const LIVED: u64 = 60_000;
/// How long a bus call may take: D-Bus's own usual limit (a save answers once the clip
/// is written).
const CALL: Duration = Duration::from_secs(25);

/// A recording running: its own recorder, or inside the replay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Live {
    pub pid: i32,
    /// When it started, ms since 1970.
    pub since: u64,
    /// Time paused before the pause now, and when that began (0: not paused).
    pub paused_ms: u64,
    pub paused_at: u64,
    pub inside: bool,
}

impl Live {
    pub fn paused(&self) -> bool {
        self.paused_at > 0
    }

    /// How long it has filmed by `now`, in ms: the clock holds while paused.
    pub fn filmed(&self, now: u64) -> u64 {
        let end = if self.paused() { self.paused_at } else { now };
        end.saturating_sub(self.since + self.paused_ms)
    }

    /// The same recording read again, while it still runs.
    pub fn again(&self) -> Option<Live> {
        if self.inside { replay_of(self.pid).and_then(|r| inside(&r)) } else { live(self.pid) }
    }
}

/// The replay as he wants it (his rows), kept in a small file.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub on: bool,
    pub secs: u32,
    pub sound: bool,
    /// niri's plug of the screen it films (`DP-2`), now; saved by the screen's own name.
    pub screen: String,
}

/// The replay running, as its own command line says.
#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    pub pid: i32,
    pub secs: u32,
    pub sound: bool,
    pub screen: String,
}

/// What runs now.
pub struct Seen {
    pub live: Option<Live>,
    /// A Scribe recording, and its file.
    pub scribe: Option<(Live, PathBuf)>,
    pub replay: Option<Replay>,
    /// slurp is up: an area being picked.
    pub picking: bool,
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn recorders() -> impl Iterator<Item = i32> {
    fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
}

pub fn look() -> Seen {
    let mut seen = Seen { live: None, scribe: None, replay: None, picking: false };
    for pid in recorders() {
        match fs::read_to_string(format!("/proc/{pid}/comm")).as_deref().map(str::trim_end) {
            Ok(ENGINE) => {
                if seen.replay.is_none()
                    && let Some(r) = replay_of(pid)
                {
                    if seen.live.is_none() {
                        seen.live = inside(&r);
                    }
                    seen.replay = Some(r);
                }
            }
            Ok(COMM) => match output(pid) {
                Some(file) if file.starts_with(scribe_folder()) => seen.scribe = seen.scribe.take().or_else(|| Some((live(pid)?, file))),
                _ => seen.live = seen.live.or_else(|| live(pid)),
            },
            Ok("slurp") => seen.picking = true,
            _ => {}
        }
    }
    seen
}

/// The replays running (a start's throwaway warm-up copy is none).
fn replays() -> Vec<Replay> {
    recorders().filter(|pid| fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim_end() == ENGINE)).filter_map(replay_of).collect()
}

/// Process `pid`'s command line, its words.
fn args(pid: i32) -> Vec<String> {
    let line = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    line.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect()
}

/// Replay `pid`'s settings, from its command line.
fn replay_of(pid: i32) -> Option<Replay> {
    let args = args(pid);
    parse(pid, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The file recorder `pid` writes (its `-o`).
fn output(pid: i32) -> Option<PathBuf> {
    let args = args(pid);
    args.iter().position(|a| a == "-o").and_then(|i| args.get(i + 1)).map(PathBuf::from)
}

/// A replay's settings from its command line (`mp-replay --screen DP-2 --keep 120 --log ...
/// --sound`, as `start_replay` writes it); its warm-up copy (`--warm`, 0.2 s) is none.
fn parse(pid: i32, args: &[&str]) -> Option<Replay> {
    let after = |flag: &str| args.iter().position(|a| *a == flag).and_then(|i| args.get(i + 1)).map(|v| v.to_string());
    if args.contains(&"--warm") {
        return None;
    }
    Some(Replay { pid, secs: after("--keep")?.parse().ok()?, sound: args.contains(&"--sound"), screen: after("--screen")? })
}

/// A recording inside replay `r`: the replay holds the file the strip named
/// (`Recording from <date>.mp4`) open while it films; it began when the file was made.
fn inside(r: &Replay) -> Option<Live> {
    let file = fs::read_dir(format!("/proc/{}/fd", r.pid)).ok()?.flatten().filter_map(|fd| fs::read_link(fd.path()).ok()).find(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with(RECORDING) && name.ends_with(".mp4")
    })?;
    let made = fs::metadata(&file).and_then(|m| m.created()).ok()?;
    let since = made.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let (paused_ms, paused_at) = paused(r.pid);
    Some(Live { pid: r.pid, since, paused_ms, paused_at, inside: true })
}

/// Process `pid` from /proc: its name, whether it has ended (a zombie), and when it started
/// (ms since 1970). Two small reads, cheap enough each second.
fn stat(pid: i32) -> Option<(String, bool, u64)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (head, rest) = stat.rsplit_once(')')?;
    // After the name: the state is the 3rd field, the start (clock ticks after boot) the 22nd.
    let rest: Vec<&str> = rest.split_whitespace().collect();
    let ticks: u64 = rest.get(19)?.parse().ok()?;
    // SAFETY: sysconf only reads.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    let up: f64 = fs::read_to_string("/proc/uptime").ok()?.split_whitespace().next()?.parse().ok()?;
    let since = now_ms().saturating_sub((up * 1000.0) as u64) + ticks * 1000 / hz;
    Some((head.split_once('(')?.1.to_string(), rest.first() == Some(&"Z"), since))
}

/// A recording of its own (`pid`) while it still runs.
fn live(pid: i32) -> Option<Live> {
    let (name, ended, since) = stat(pid)?;
    if name != COMM || ended {
        return None;
    }
    let (paused_ms, paused_at) = paused(pid);
    Some(Live { pid, since, paused_ms, paused_at, inside: false })
}

fn alive(pid: i32) -> bool {
    stat(pid).is_some_and(|s| !s.1)
}

/// Recording `pid`'s pause note (one a recording: the camera's and Scribe's can run at once).
fn note_path(pid: i32) -> PathBuf {
    mp_ui::desktop::runtime().join("mp-shell-pauses").join(pid.to_string())
}

/// The pause note's times for recording `pid`: ms paused before, the pause now's start
/// (0: not paused).
fn paused(pid: i32) -> (u64, u64) {
    let s = fs::read_to_string(note_path(pid)).unwrap_or_default();
    let mut n = s.split_whitespace().map(str::parse::<u64>);
    match (n.next(), n.next()) {
        (Some(Ok(before)), Some(Ok(at))) => (before, at),
        _ => (0, 0),
    }
}

/// Pauses or goes on (the replay by its call, its own recorder by SIGUSR2, which toggles
/// it), noted for every later read; then read again.
pub fn pause(r: &Live) -> Option<Live> {
    let done = if r.inside {
        // On the drawing thread: the call answers in ~0.24 ms (measured 2026-11-25).
        ask(Ask::Pause(!r.paused())).map_err(|e| eprintln!("mp-shell: recording: {e}")).is_ok()
    } else {
        // SAFETY: a signal to the recorder's own pid, just read live.
        unsafe { libc::kill(r.pid, libc::SIGUSR2) == 0 }
    };
    if done {
        let now = now_ms();
        let (paused_ms, paused_at) = if r.paused() { (r.paused_ms + now.saturating_sub(r.paused_at), 0) } else { (r.paused_ms, now) };
        let _ = mp_save::save(note_path(r.pid), format!("{paused_ms} {paused_at}"));
    }
    r.again()
}

/// Stops it: its own recorder finishes the file on SIGINT, then ends; the replay is asked
/// to end its recording (the file already has its name), and a replay change put off
/// while it ran is made.
pub fn stop(r: &Live) {
    let note = note_path(r.pid);
    if !r.inside {
        // SAFETY: as `pause`.
        unsafe { libc::kill(r.pid, libc::SIGINT) };
        let _ = fs::remove_file(note);
        return;
    }
    thread::spawn(move || {
        if let Err(e) = ask(Ask::Stop) {
            eprintln!("mp-shell: recording: {e}");
        }
        let _ = fs::remove_file(note);
        sync();
    });
}

/// A call on the session bus about the replay.
enum Ask<'a> {
    /// Write the kept stretch into this file.
    Save(&'a str),
    /// Start recording into this file.
    Record(&'a str),
    Pause(bool),
    Stop,
    /// The bus: which program holds the replay's name.
    Owner,
    /// Whether the replay's calls are served yet ("unknown object" till it films).
    Served,
}

/// One call, as the strip's other one-off calls (`share.rs`): its reply, or what went
/// wrong in words, the replay's own reason when it gave one ("nothing kept yet").
fn ask(what: Ask<'_>) -> Result<zbus::Message, String> {
    const BUS: &str = "org.freedesktop.DBus";
    let call = async {
        let conn = zbus::connection::Builder::session().method_timeout(CALL).build().await?;
        match what {
            Ask::Save(path) => conn.call_method(Some(NAME), PATH, Some(NAME), "Save", &(path,)).await,
            Ask::Record(path) => conn.call_method(Some(NAME), PATH, Some(NAME), "Record", &(path,)).await,
            Ask::Pause(on) => conn.call_method(Some(NAME), PATH, Some(NAME), "Pause", &(on,)).await,
            Ask::Stop => conn.call_method(Some(NAME), PATH, Some(NAME), "StopRecord", &()).await,
            Ask::Owner => conn.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), "GetConnectionUnixProcessID", &(NAME,)).await,
            Ask::Served => conn.call_method(Some(NAME), PATH, Some("org.freedesktop.DBus.Introspectable"), "Introspect", &()).await,
        }
    };
    zbus::block_on(call).map_err(|e| match e {
        zbus::Error::FDO(e) => match *e {
            zbus::fdo::Error::Failed(why) => why,
            e => e.to_string(),
        },
        zbus::Error::MethodError(_, Some(why), _) => why,
        e => e.to_string(),
    })
}

/// Replay `pid` answers: it holds the replay's name (taken first, before its warm-up and
/// the screen) and serves its calls (once it films).
fn answers(pid: i32) -> bool {
    let owner = ask(Ask::Owner).ok().and_then(|m| m.body().deserialize::<u32>().ok());
    owner == Some(pid as u32) && ask(Ask::Served).is_ok()
}

pub fn folder() -> PathBuf {
    mp_ui::desktop::home().join("Videos/Recordings")
}

/// Scribe's recordings (mkv: sound alone, three opus tracks, with or without video).
pub fn scribe_folder() -> PathBuf {
    folder().join("Scribe")
}

/// A new file in `dir` (made if missing): `<word> from <date>.<ext>`, as niri names its
/// screenshots.
fn new_file(dir: &Path, word: &str, ext: &str) -> PathBuf {
    let _ = fs::create_dir_all(dir);
    dir.join(format!("{word} from {}.{ext}", stamp()))
}

/// A recording or clip in the folder: where, and what and when as the box's row says it.
pub struct Saved {
    pub path: PathBuf,
    pub when: String,
}

/// The folder's recordings and clips, newest first (Caelestia's `RecordingList`).
pub fn saved() -> Vec<Saved> {
    newest(&folder(), "mp4", |name| if name.starts_with("Clip") { "Clip" } else { "Recording" })
}

/// Scribe's recordings, newest first (its Jobs list).
pub fn scribes() -> Vec<Saved> {
    newest(&scribe_folder(), "mkv", |_| "Recording")
}

/// niri's screenshots, newest first (the recorder box's second list, his ask 2026-11-06).
pub fn shots() -> Vec<Saved> {
    newest(&shots_folder(), "png", |_| "Screenshot")
}

/// `folder`'s files ending `ext`, newest first, each row "what at when".
fn newest(folder: &Path, ext: &str, what: impl Fn(&str) -> &'static str) -> Vec<Saved> {
    let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == ext)).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files
        .into_iter()
        .map(|(t, path)| {
            let what = what(path.file_name().and_then(|n| n.to_str()).unwrap_or_default());
            Saved { when: format!("{what} at {}", when(t)), path }
        })
        .collect()
}

pub fn play(path: &Path) {
    niri::act(json!({ "Spawn": { "command": ["mpv", path] } }));
}

/// A screenshot in mpv, held up till closed (mpv shows a picture 1 s by default; his
/// pick 2026-11-06 over Firefox).
pub fn view(path: &Path) {
    niri::act(json!({ "Spawn": { "command": ["mpv", "--image-display-duration=inf", path] } }));
}

/// A folder in mp-files (it shows the open window when one runs).
pub fn show(folder: &Path) {
    niri::act(json!({ "Spawn": { "command": ["mp-files", folder.to_string_lossy()] } }));
}

/// "Nov 3, 9:45 PM" (on a 24-hour clock "Nov 3, 21:45").
fn when(t: SystemTime) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let t = clock::at(t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)).0;
    format!("{} {}, {}", MONTHS[t.tm_mon as usize % 12], t.tm_mday, mp_ui::time::hm(&t))
}

/// Starts recording screen `output`, or an `area` of it, with or without the PC's
/// `sound`: inside the replay when it films that screen with that sound, else on a
/// recorder of its own. An area is picked first (`pick`; Esc = nothing recorded).
pub fn start(output: &str, area: bool, sound: bool, accent: Color, frame: Color) {
    if !area && let Some(r) = look().replay.filter(|r| r.screen == output && r.sound == sound) {
        thread::spawn(move || {
            // An earlier recording's note, in the same replay, would read as paused.
            let _ = fs::remove_file(note_path(r.pid));
            if let Err(e) = ask(Ask::Record(&new_file(&folder(), RECORDING, "mp4").to_string_lossy())) {
                eprintln!("mp-shell: recording: {e}");
            }
        });
        return;
    }
    let sound: &'static [&str] = if sound { &["default_output"] } else { &[] };
    if area {
        return pick(false, accent, frame, move |area| spawn(Some(&area), sound, &new_file(&folder(), RECORDING, "mp4")));
    }
    spawn(Some(output), sound, &new_file(&folder(), RECORDING, "mp4"));
}

/// Starts a Scribe recording: its three sound tracks alone, or with video of a screen or
/// an area picked first (slurp: a click picks a whole screen, a drag an area; Esc =
/// nothing recorded).
pub fn scribe(video: bool, accent: Color, frame: Color) {
    let file = || new_file(&scribe_folder(), RECORDING, "mkv");
    if video {
        return pick(true, accent, frame, move |area| spawn(Some(&area), &SCRIBE_SOUND, &file()));
    }
    spawn(None, &SCRIBE_SOUND, &file());
}

/// A recorder of its own, started by niri: video of `target` (a screen, or an area as
/// `WxH+X+Y`) or none (sound alone), each of `sound` a track of its own, into `file`.
fn spawn(target: Option<&str>, sound: &[&str], file: &Path) {
    let mut command = vec!["gpu-screen-recorder".to_string()];
    if let Some(target) = target {
        command.extend(["-w", target, "-f", "60", "-k", "hevc_vulkan"].map(String::from));
    }
    command.extend(["-v".into(), "no".into()]);
    for s in sound {
        command.extend(["-a".into(), s.to_string()]);
    }
    command.extend(["-o".into(), file.to_string_lossy().into_owned()]);
    niri::act(json!({ "Spawn": { "command": command } }));
}

/// An area picked with slurp, on a side thread and waited for (so the recorder's start in
/// /proc is the recording's own), then `then` with it; `screens`: a click picks a whole
/// screen. slurp in our colours: the border `accent`, the rest under the frame's colour at
/// the faded 40%.
fn pick(screens: bool, accent: Color, frame: Color, then: impl FnOnce(String) + Send + 'static) {
    let hex = |c: Color, a: f32| {
        let [r, g, b, _] = c.into_rgba8();
        format!("#{r:02x}{g:02x}{b:02x}{:02x}", (a * 255.0).round() as u8)
    };
    let (dim, border) = (hex(frame, mp_ui::style::FADED), hex(accent, 1.0));
    thread::spawn(move || {
        let mut slurp = Command::new("slurp");
        slurp.args(["-f", "%wx%h+%x+%y", "-b", &dim, "-c", &border]);
        if screens {
            slurp.arg("-o");
        }
        let picked = slurp.stdin(Stdio::null()).stderr(Stdio::null()).output();
        if let Ok(out) = picked
            && out.status.success()
        {
            let area = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !area.is_empty() {
                then(area);
            }
        }
    });
}

fn want_path() -> PathBuf {
    crate::apps::state("replay")
}

/// His replay choices: `on 30 mute LG Electronics LG ULTRAGEAR+`, the screen by its own name
/// (`mp_ui::niri::screen_name`), handed back as the plug it is on now; none saved
/// yet = on, 30 s, no sound. A screen not plugged in, or a plug name saved before
/// 2026-11-24, = the biggest screen.
pub fn want() -> Want {
    let text = fs::read_to_string(want_path()).unwrap_or_default();
    let mut w = text.trim().splitn(4, ' ');
    let (on, secs, sound, screen) = (w.next(), w.next().and_then(|s| s.parse().ok()), w.next(), w.next());
    let plug = screen.and_then(|s| niri::screen_ids().into_iter().find(|(_, id)| id == s)).map(|(plug, _)| plug);
    Want {
        on: on != Some("off"),
        secs: secs.filter(|s| LENGTHS.contains(s)).unwrap_or(LENGTHS[0]),
        sound: sound == Some("sound"),
        screen: plug.unwrap_or_else(|| niri::screens().into_iter().max_by_key(|s| s.2).map(|s| s.0).unwrap_or_default()),
    }
}

/// Keeps his new choices, the screen by its own name, then brings the replay in line.
pub fn set_want(w: &Want) {
    let id = niri::screen_ids().into_iter().find(|(plug, _)| *plug == w.screen).map_or_else(|| w.screen.clone(), |(_, id)| id);
    let text = format!("{} {} {} {id}\n", if w.on { "on" } else { "off" }, w.secs, if w.sound { "sound" } else { "mute" });
    let path = want_path();
    if let Err(e) = mp_save::save(&path, text) {
        eprintln!("mp-shell: replay: {}: {e}", path.display());
    }
    thread::spawn(sync);
}

/// One `sync` at a time; a watcher holds it too while it weighs its replay's end.
static SYNC: Mutex<()> = Mutex::new(());
/// The replay being watched (its pid; 0: none). `sync` clears it before it ends that
/// replay itself, so the watcher knows that end was asked for.
static WATCHED: AtomicI32 = AtomicI32::new(0);

/// Brings the running replay in line with `want`: started when none runs, stopped
/// when Off, or swapped for a new one when a setting differs (the kept stretch goes
/// with the old one). Put off while a recording runs inside it: its stop calls this
/// again. Blocks (a start waits for the new replay's answer): run it off the drawing
/// thread.
pub fn sync() {
    let _one = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    in_line();
}

/// `sync`'s work, its lock held.
fn in_line() {
    let w = want();
    let replays = replays();
    if replays.iter().any(|r| inside(r).is_some()) {
        return;
    }
    let fits = |r: &Replay| w.on && r.secs == w.secs && r.sound == w.sound && r.screen == w.screen;
    let (mut kept, mut ended) = (None, Vec::new());
    for r in &replays {
        if fits(r) && kept.is_none() {
            kept = Some(r.pid);
        } else {
            let _ = WATCHED.compare_exchange(r.pid, 0, Relaxed, Relaxed);
            // It ends on SIGINT, a recording in it finished first.
            // SAFETY: a signal to a replay's own pid, just read live.
            unsafe { libc::kill(r.pid, libc::SIGINT) };
            ended.push(r.pid);
        }
    }
    // A new one takes the same bus name and, on that screen, the same kept folder: the
    // old ones go first.
    let by = Instant::now() + GONE;
    while ended.iter().any(|&pid| alive(pid)) && Instant::now() < by {
        thread::sleep(Duration::from_millis(10));
    }
    for pid in ended.into_iter().filter(|&pid| alive(pid)) {
        // SAFETY: as above.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    match kept {
        Some(pid) => watch(pid),
        None if w.on && !w.screen.is_empty() => match start_replay(&w) {
            Ok(pid) => watch(pid),
            Err(why) => notices::post("Instant replay", "Instant replay could not start", &why),
        },
        None => {}
    }
}

/// The replay's log (`mp-replay --log`): niri throws a started program's own output away.
fn log_path() -> PathBuf {
    crate::apps::state("replay.log")
}

/// Starts the replay as `w` says and waits for its answer: its pid, or why it didn't
/// start, as a sentence.
fn start_replay(w: &Want) -> Result<i32, String> {
    let log = log_path();
    if let Some(dir) = log.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // The last run's log stays beside it (`.old`), for a look after a stop.
    let _ = fs::rename(&log, log.with_extension("log.old"));
    let mut command = vec![ENGINE.to_string(), "--screen".into(), w.screen.clone(), "--keep".into(), w.secs.to_string(), "--log".into(), log.to_string_lossy().into_owned()];
    if w.sound {
        command.push("--sound".into());
    }
    niri::act(json!({ "Spawn": { "command": command } }));
    let (asked, mut seen) = (Instant::now(), None);
    while asked.elapsed() < READY {
        thread::sleep(POLL);
        // Read before the look: its log is the first thing it makes, so a log here and no
        // replay in the look = it came and went, even one gone before any look saw it (one
        // refused the bus name ends in 1-2 ms, measured 2026-11-25; the first look is at 100).
        let ran = log.exists();
        match replays().into_iter().find(|r| r.screen == w.screen && r.secs == w.secs && r.sound == w.sound).map(|r| r.pid) {
            Some(pid) if answers(pid) => return Ok(pid),
            Some(pid) => seen = Some(pid),
            None if ran || seen.is_some() => return Err(sentence(&said())),
            None => {}
        }
    }
    let Some(pid) = seen else {
        // niri says nothing back when it can't start a program (no `mp-replay` link in
        // ~/.local/bin on 2026-11-24's first try).
        return Err(format!("It never started: is {ENGINE} installed where niri finds programs?"));
    };
    // SAFETY: a signal to the replay's own pid, just read live.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    Err(format!("It did not answer in {} s.", READY.as_secs()))
}

/// Watches replay `pid` till it ends, on a thread asleep in the kernel meanwhile (a
/// pidfd). An end `sync` didn't ask for is said in a notice and the replay started again
/// once, unless it ran under `LIVED` (his picks 2026-11-24).
fn watch(pid: i32) {
    if WATCHED.swap(pid, Relaxed) == pid {
        return;
    }
    let born = stat(pid).map_or_else(now_ms, |s| s.2);
    thread::spawn(move || {
        // SAFETY: plain calls on a pid just read live and on our own fd, closed after; a
        // pid already gone gives no fd, read as its end.
        unsafe {
            let fd = libc::syscall(libc::SYS_pidfd_open, pid, 0) as i32;
            if fd >= 0 {
                let mut end = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
                while libc::poll(&mut end, 1, -1) < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {}
                libc::close(fd);
            }
        }
        let _one = SYNC.lock().unwrap_or_else(|e| e.into_inner());
        if WATCHED.compare_exchange(pid, 0, Relaxed, Relaxed).is_err() {
            return;
        }
        let why = sentence(&said());
        if now_ms().saturating_sub(born) < LIVED {
            return notices::post("Instant replay", "Instant replay stopped", &why);
        }
        notices::post("Instant replay", "Instant replay stopped", &format!("{why} Starting it again."));
        in_line();
    });
}

/// Why the replay ended, from its log's last line.
fn said() -> String {
    why(&fs::read_to_string(log_path()).unwrap_or_default())
}

/// What follows `mp-replay: stopped: ` on the log's last line (`apps/replay/src/main.rs`
/// writes it on an error); a crash or a kill says nothing of its own.
fn why(log: &str) -> String {
    let last = log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default();
    last.strip_prefix("mp-replay: stopped: ").map_or_else(|| "it gave no reason".to_string(), String::from)
}

/// `why` as a sentence for a notice: its first letter big, one full stop at its end.
fn sentence(why: &str) -> String {
    let why = why.trim().trim_end_matches('.');
    let mut letters = why.chars();
    letters.next().map_or_else(String::new, |first| format!("{}{}.", first.to_uppercase(), letters.as_str()))
}

/// Saves what the replay keeps, then says so: the replay picture's check (`SAVED`) and
/// a notice with the clip's name, or a notice saying why there is none.
pub fn save() {
    thread::spawn(|| {
        let saved = match look().replay {
            None => Err("Instant replay is off.".to_string()),
            Some(_) => {
                let clip = new_file(&folder(), "Clip", "mp4");
                ask(Ask::Save(&clip.to_string_lossy())).map(|_| clip)
            }
        };
        match saved {
            Ok(clip) => {
                SAVED.store(now_ms(), Relaxed);
                let name = clip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                notices::post("Instant replay", "Clip saved", &name);
            }
            Err(e) => notices::post("Instant replay", "No clip saved", &e),
        }
    });
}

/// Where niri saves screenshots: its `screenshot-path`'s folder (his config), else
/// niri's default.
pub fn shots_folder() -> PathBuf {
    let home = mp_ui::desktop::home();
    let config = std::env::var_os("NIRI_CONFIG").map(PathBuf::from).unwrap_or_else(|| mp_ui::desktop::xdg("XDG_CONFIG_HOME", ".config").join("mp-canvas/config.kdl"));
    let set = fs::read_to_string(config).ok().and_then(|text| text.lines().map(str::trim).find_map(|l| l.strip_prefix("screenshot-path")).and_then(|v| v.trim().strip_prefix('"')?.split('"').next().map(String::from)));
    let path = set.map_or_else(|| home.join("Pictures/Screenshots/x"), |p| p.strip_prefix("~/").map_or_else(|| PathBuf::from(&p), |rest| home.join(rest)));
    path.parent().map_or(path.clone(), Path::to_path_buf)
}

/// Now, as niri's screenshot names: `2026-11-03 21-45-10`.
fn stamp() -> String {
    let t = clock::at((now_ms() / 1000) as i64).0;
    format!("{}-{:02}-{:02} {:02}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
}

/// "1:05" (Windows' `clock`): hours only once there are any.
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(65_999), "1:05");
        assert_eq!(clock(3_661_000), "1:01:01");
    }

    #[test]
    fn filmed_holds_while_paused() {
        let live = Live { pid: 1, since: 1000, paused_ms: 200, paused_at: 0, inside: false };
        assert_eq!(live.filmed(5000), 3800);
        assert_eq!(Live { paused_at: 3000, ..live }.filmed(5000), 1800);
        // A clock set back: never below zero.
        assert_eq!(live.filmed(500), 0);
    }

    #[test]
    fn reads_the_replays_command_line() {
        let args = ["mp-replay", "--screen", "DP-2", "--keep", "120", "--log", "/x/replay.log", "--sound"];
        assert_eq!(parse(7, &args), Some(Replay { pid: 7, secs: 120, sound: true, screen: "DP-2".into() }));
        assert_eq!(parse(7, &args[..7]).map(|r| r.sound), Some(false));
        // A start's throwaway warm-up copy is no replay.
        assert_eq!(parse(8, &["mp-replay", "--warm", "--screen", "DP-2"]), None);
    }

    #[test]
    fn says_why_it_stopped() {
        assert_eq!(why("mp-replay: DP-2 3440x1440: card1\nmp-replay: stopped: the screen changed size to 1920x1080\n"), "the screen changed size to 1920x1080");
        // A crash or a kill says nothing of its own.
        assert_eq!(why("mp-replay: DP-2 3440x1440: card1\n"), "it gave no reason");
        assert_eq!(why(""), "it gave no reason");
        assert_eq!(sentence("it gave no reason"), "It gave no reason.");
        assert_eq!(sentence("another mp-replay holds it."), "Another mp-replay holds it.");
    }
}
