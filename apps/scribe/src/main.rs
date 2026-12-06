//! mp-scribe: Scribe's job runner (Scribe plan). `mp-scribe run <recording> [--to <folder>]
//! [--group <page>]` turns a Scribe recording (three sound tracks: his mic, Discord,
//! everything but Discord) into a words page, `<recording> - Words.md`, in the folder (beside
//! the recording without one): a new line each time the voice changes, timed from the
//! recording's start, its voice named: the group's first name for the mic ("Me" with no
//! group), and Discord's voices "Voice 1", "Voice 2"... in the order they first speak (plan
//! step 4 puts names on them). The game track is never turned into words.
//!
//! The Scribe tab's Run starts it through niri (plan step 3): its lines then go into
//! `$XDG_STATE_HOME/mp-scribe.log`, it tells how it goes in its job file (`mp_job::scribe`:
//! its step and the pieces done, then the words page or why it stopped) and ends with a
//! notice. The test set's runs (`--detail <file>`, `score.py`) do neither and keep their
//! lines on stderr.
//!
//! The work is NVIDIA's NeMo-Speech.cpp command line (`nemo/fetch.sh`), run as a child and
//! its JSON read back, both models as they come, no rules of ours on top (his call
//! 2026-12-06, after the rule-by-rule tuning of steps 1-3): ffmpeg pulls the mic and Discord
//! tracks out as 16 kHz WAVs, whole and in `PIECE`s, into `$XDG_CACHE_HOME/mp-scribe/
//! <recording>/`, removed after; the voice model (Nemotron 3 Diarization) hears each whole
//! track, so a friend keeps one number all through; the big model (Nemotron 3.5 Transcribe)
//! gets the words of every piece in one load; each Discord word goes to the voice the voice
//! model hears at its time. Its models live in `$XDG_DATA_HOME/mp-scribe`
//! (`NEMO_SPEECH_MODEL_DIR`); a missing one it downloads itself, checked against its pinned
//! size and SHA-256.
//!
//! Names (plan step 4, his picks 2026-12-06): with a group, each Discord voice's print
//! (`print.rs`, from all its talk) is held against the prints the group has saved, and the
//! closest name at `LINE` or over names it; the rest wait for him in the tab, which names
//! them through `mp-scribe name <recording> <shown> [<new>]` (Skip: no new name). Only his
//! picks save a print: `$XDG_DATA_HOME/mp-scribe/prints/<group>/<name>/<recording> -
//! <voice>.print`.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use mp_job::scribe::{self, Job, Voice};
use mp_job::xdg;
use serde_json::Value;

mod print;

/// NeMo-Speech.cpp's command line, unpacked by nemo/fetch.sh.
// shortcut: found in this checkout by its full path; a package puts it beside the program instead.
const NEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/nemo/out/bin/nemo-speech");
/// Nemotron 3.5 Transcribe's IQ4_NL decoder, the makers' ready-made one (his pick
/// 2026-12-05, over a Q2_0 made by hand: fewest mistakes, and already fast: a 9.8 min
/// Discord track in 49 s, 16 of them loading).
const MODEL: &str = "nemotron-transcribe";
/// The makers' 16 GB row (docs/salm/configuration.md, v0.3.1): one request at a time,
/// some of the model in the PC's memory. A 9.8 min piece: +13.2 GB on the card, 10 GB of
/// PC memory (measured 2026-12-05); the 1 h context did not fit the card.
const SETTINGS: [&str; 14] = [
    "--asr.salm.max_sequences",
    "1",
    "--asr.salm.n_ctx_per_sequence",
    "32768",
    "--asr.salm.max_context",
    "32768",
    "--asr.salm.n_cpu_moe",
    "28",
    "--asr.salm.n_batch",
    "512",
    "--asr.salm.encoder_max_batch",
    "1",
    "--asr.salm.encoder_ahead_seconds",
    "600",
];
/// The model card's "who said what, with punctuation" instruction, word for word (Prompt
/// Guide, docs/salm/README.md), with `--diarize`. The words' times hang on it: on his clip
/// each Discord voice got 2.9 to 3.4 words a second of its talk with it; the guide's "the
/// words as spoken" one gave one voice 6.4 and the others 0.9 and 1.2, and its tags run on
/// to <spk:7> gave 1.1 / 3.4 / 4.1 (measured 2026-12-05). Its own speaker labels go unused:
/// each piece numbers them afresh, where the voice model's numbers hold all through.
const INSTRUCTION: &str =
    "Transcribe this audio with punctuation and capitalization. Include all spoken words and verbal fillers. Write numbers in their standard written form. Put speaker tags <spk:0> <spk:1> <spk:2> <spk:3> on the transcription.";
/// The longest piece of sound the big model gets at once, in seconds: the card holds no
/// more (a 1 h request did not fit; a 59 min one lost 4 words in 5, its word times out of
/// card memory; a 9.8 min track came back whole: step 1, 2026-12-05). The engine ends a
/// piece early without a word of warning when its loop guard fires or its allowance of 6
/// tokens a second runs out (salm_guards.h, salm_policy.cpp, v0.3.1): the rest of that
/// piece is lost (the test set's 30 s talk-only pieces lost less, most on noisy sound: plan
/// step 7, dropped 2026-12-06 for the plain way, his call).
const PIECE: &str = "600";
/// The recording's sound tracks, in order, that become words: the mic, then Discord (the
/// third, everything but Discord, never does).
const TRACKS: [&str; 2] = ["mic", "discord"];
/// The longest line a voice's Play button plays, in seconds: its clearest line is shown
/// and played (his ask 2026-12-06: the clearest, most concise lines, longer ones
/// preferred), a longer one only when it has none this short, cut here.
const CLIP: f64 = 12.0;
/// The most of a voice's talk (its first) its print is made from, in seconds: the voice
/// model's memory grows with what it hears (a friend's whole 524 s of talk took 10.5 GB,
/// measured 2026-12-06 on the test set), and an hour-long match would not fit.
const PRINT: f64 = 60.0;

const USAGE: &str = "usage: mp-scribe run <recording> [--to <folder>] [--group <page>] [--detail <file>]\n       mp-scribe name <recording> <shown> [<new>]";

fn main() {
    let list: Vec<String> = std::env::args().skip(1).collect();
    if let [cmd, recording, shown, new @ ..] = list.as_slice()
        && cmd == "name"
        && new.len() <= 1
    {
        // The shell starts it and keeps what it says in its own journal.
        if let Err(e) = name(Path::new(recording), shown, new.first().map(String::as_str)) {
            eprintln!("mp-scribe: {e}");
            mp_job::notice("Scribe", 0, "Naming stopped", &e);
            std::process::exit(1);
        }
        return;
    }
    let Some(args) = Args::read(&list) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    // A test-set run tells no one: no job file, no notice, its lines where score.py reads them.
    let tell = args.detail.is_none();
    if tell {
        let _ = mp_child::log_to(&xdg("XDG_STATE_HOME", ".local/state").join("mp-scribe.log"));
    }
    let report = Report(tell.then_some(args.recording.as_path()));
    let name = args.recording.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match run_job(&args, &report) {
        Ok((page, voices)) => {
            println!("{}", page.display());
            report.put(&Job::Done { page, group: args.group.clone(), voices });
            if tell {
                mp_job::notice("Scribe", 0, "Words ready", &name);
            }
        }
        Err(e) => {
            eprintln!("mp-scribe: {e}");
            report.put(&Job::Failed(e.clone()));
            if tell {
                mp_job::notice("Scribe", 0, "Scribe stopped", &format!("{name}: {e}"));
            }
            std::process::exit(1);
        }
    }
}

/// `run <recording>`, then `--to <folder>` (where the words page goes), `--group <page>` (a
/// group page: one name a line, the first him) and `--detail <file>` (the test set's).
#[derive(Debug, Default, PartialEq)]
struct Args {
    recording: PathBuf,
    to: Option<PathBuf>,
    group: Option<PathBuf>,
    detail: Option<PathBuf>,
}

impl Args {
    fn read(list: &[String]) -> Option<Args> {
        let [run, recording, rest @ ..] = list else { return None };
        if run != "run" {
            return None;
        }
        let mut args = Args { recording: recording.into(), ..Args::default() };
        for pair in rest.chunks(2) {
            let [flag, value] = pair else { return None };
            let slot = match flag.as_str() {
                "--to" => &mut args.to,
                "--group" => &mut args.group,
                "--detail" => &mut args.detail,
                _ => return None,
            };
            *slot = Some(value.into());
        }
        Some(args)
    }
}

/// Where a job tells how it goes (`mp_job::scribe`): its recording's job file, none for a
/// test-set run. A file that can't be written is said in the log; the job goes on.
struct Report<'a>(Option<&'a Path>);

impl Report<'_> {
    fn step(&self, step: &str, done: usize, of: usize) {
        self.put(&Job::Running { pid: std::process::id(), step: step.into(), done, of });
    }

    fn put(&self, job: &Job) {
        if let Some(Err(e)) = self.0.map(|r| scribe::write(r, job)) {
            eprintln!("mp-scribe: {e}");
        }
    }
}

/// Writes the words page and gives its path, and its Discord voices when there is a group
/// (their prints and clips kept for naming, `scribe::voices`). `detail`, the test set's
/// (`score.py`): each word with its time and voice, when each voice talks, and each Discord
/// voice's print, as JSON.
fn run_job(args: &Args, report: &Report) -> Result<(PathBuf, Vec<Voice>), String> {
    let recording = args.recording.as_path();
    let stem = recording.file_stem().ok_or_else(|| format!("{}: not a file", recording.display()))?.to_string_lossy();
    let group = args.group.as_deref().map(Group::read).transpose()?;
    // The group's first name is the mic's voice.
    let me = group.as_ref().and_then(|g| g.names.first()).map_or("Me", String::as_str);
    // A run again starts with no voices from the last run.
    if report.0.is_some() {
        let _ = fs::remove_dir_all(scribe::voices(recording));
    }
    let work = xdg("XDG_CACHE_HOME", ".cache").join("mp-scribe").join(&*stem);
    let found = words(recording, &work, me, report);
    let _ = fs::remove_dir_all(&work);
    let (mut all, talk, heard) = found?;
    if let Some(file) = &args.detail {
        let list: Vec<Value> = all.iter().map(|(w, voice)| serde_json::json!({"word": w.text, "start": w.start, "end": w.end, "voice": voice})).collect();
        let prints: serde_json::Map<String, Value> = heard.iter().filter_map(|(v, h)| Some((v.clone(), Value::from(h.print.clone()?)))).collect();
        mp_save::save(file, serde_json::json!({"words": list, "talk": talk, "prints": prints}).to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let voices = match &group {
        Some(g) => {
            let voices = match_voices(&mut all, &heard, &g.saved());
            // Only a job the tab follows keeps what naming needs (a test-set run has no job).
            if report.0.is_some() {
                keep_voices(recording, &heard);
            }
            voices
        }
        None => Vec::new(),
    };
    let folder = args.to.as_deref().or(recording.parent()).unwrap_or(Path::new("."));
    let page = folder.join(format!("{stem} - Words.md"));
    mp_save::save(&page, page_text(recording, group.as_ref().map(|g| g.name.as_str()), &turns(all), &mp_time::now())).map_err(|e| format!("{}: {e}", page.display()))?;
    Ok((page, voices))
}

/// A group page (one name a line, the first him): its name (its prints' folder) and names.
struct Group {
    page: PathBuf,
    name: String,
    names: Vec<String>,
}

impl Group {
    fn read(page: &Path) -> Result<Group, String> {
        let text = fs::read_to_string(page).map_err(|e| format!("group {}: {e}", page.display()))?;
        let name = page.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Ok(Group { page: page.to_path_buf(), name, names: mp_job::entries(&text) })
    }

    /// Where a name's prints are kept.
    fn prints(&self, name: &str) -> PathBuf {
        scribe::prints().join(&self.name).join(name)
    }

    /// Every print saved for a name still on the page, with its name.
    fn saved(&self) -> Vec<(String, Vec<f32>)> {
        let mut out = Vec::new();
        for name in &self.names {
            for file in fs::read_dir(self.prints(name)).into_iter().flatten().flatten() {
                if let Ok(b) = fs::read(file.path()) {
                    out.push((name.clone(), print::from_bytes(&b)));
                }
            }
        }
        out
    }
}

/// A Discord voice's own talk, as the voice model heard it: its print (none when too
/// short for the voice model), and its clearest line (`clearest`) and that line's sound,
/// to show and play to him.
struct Heard {
    print: Option<Vec<f32>>,
    said: String,
    clip: Vec<f32>,
}

/// `own` less every span of `others`: when this voice talks with no other voice over it.
fn alone(own: &[(f64, f64)], others: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &span in own {
        let mut left = vec![span];
        for &(os, oe) in others {
            left = left.into_iter().flat_map(|(a, b)| if oe <= a || os >= b { vec![(a, b)] } else { [(a, os), (oe, b)].into_iter().filter(|(x, y)| y > x).collect() }).collect();
        }
        out.extend(left);
    }
    out
}

/// A voice's clearest line: one no other voice talks over, then one no longer than `CLIP`,
/// then the most words.
fn clearest<'a>(label: &str, lines: &'a [Turn], others: &[(f64, f64)]) -> Option<&'a Turn> {
    let clear = |t: &Turn| others.iter().all(|&(s, e)| e <= t.start || s >= t.end);
    lines.iter().filter(|t| t.voice == label).max_by_key(|t| (clear(t), t.end - t.start <= CLIP, t.text.split_whitespace().count()))
}

/// The `Heard` of each voice in `talk` (seconds), from Discord's `samples` and its `lines`.
fn hear(samples: &[f32], talk: &HashMap<String, Vec<(f64, f64)>>, lines: &[Turn], report: &Report) -> Result<Vec<(String, Heard)>, String> {
    report.step("Matching Voices", 0, 0);
    let began = Instant::now();
    let printer = print::Printer::new()?;
    let rate = f64::from(print::RATE);
    let at = |t: f64| ((t * rate).max(0.0) as usize).min(samples.len());
    // Voice 1, Voice 2... in order.
    let mut heard: Vec<(String, Heard)> = (1..=talk.len())
        .filter_map(|n| {
            let label = format!("Voice {n}");
            let others: Vec<(f64, f64)> = talk.iter().filter(|(v, _)| **v != label).flat_map(|(_, s)| s.iter().copied()).collect();
            // Its print from its talk with no one over it (his clip's three friends printed
            // 0.90-0.93 alike from all their talk, 2026-12-06), all of it if it has none.
            let mine = talk.get(&label)?;
            let clear = alone(mine, &others);
            let sound = |spans: &[(f64, f64)]| -> Vec<f32> { spans.iter().flat_map(|&(s, e)| &samples[at(s)..at(e).max(at(s))]).copied().collect() };
            let own = if clear.is_empty() { sound(mine) } else { sound(&clear) };
            let line = clearest(&label, lines, &others);
            let clip = line.map_or(Vec::new(), |t| samples[at(t.start)..at(t.end.min(t.start + CLIP)).max(at(t.start))].to_vec());
            let said = line.map_or(String::new(), |t| t.text.clone());
            Some((label, Heard { print: printer.print(&own[..own.len().min(at(PRINT))]), said, clip }))
        })
        .collect();
    heard.retain(|(_, h)| !h.clip.is_empty());
    // SAFETY: getrusage fills the struct it is given.
    let most = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        u.ru_maxrss / 1024
    };
    eprintln!("mp-scribe: voice prints: {:.1} s, {most} MB at most", began.elapsed().as_secs_f64());
    Ok(heard)
}

/// At or over this, a voice's print is the same person as a saved one (cosine). Measured on
/// the test set (`score.py prints`, 2026-12-06, prints from 60 s): one person on two days
/// scored 0.764 at the lowest (21 pairs), two people 0.736 at the highest (319 pairs), so
/// 0.75 named every pair right. A narrow gap: a change to the prints is measured again.
const LINE: f32 = 0.75;

/// Each Discord voice named after the saved print closest to its own, at `LINE` or over;
/// the rest wait for him (`open`), shown by their number. The words take the names.
fn match_voices(all: &mut [(Word, String)], heard: &[(String, Heard)], saved: &[(String, Vec<f32>)]) -> Vec<Voice> {
    let voices: Vec<Voice> = heard
        .iter()
        .map(|(label, h)| {
            let best = h.print.as_ref().and_then(|p| saved.iter().map(|(name, s)| (name, print::cosine(p, s))).max_by(|a, b| a.1.total_cmp(&b.1)));
            let named = best.filter(|b| b.1 >= LINE).map(|b| b.0.clone());
            Voice { label: label.clone(), shown: named.clone().unwrap_or_else(|| label.clone()), open: named.is_none(), said: h.said.clone() }
        })
        .collect();
    for (_, voice) in all.iter_mut() {
        if let Some(v) = voices.iter().find(|v| &v.label == voice) {
            voice.clone_from(&v.shown);
        }
    }
    voices
}

/// Each voice's print and clip, for naming (`scribe::voices`). One that can't be saved is
/// said in the log: the words page still comes.
fn keep_voices(recording: &Path, heard: &[(String, Heard)]) {
    let dir = scribe::voices(recording);
    for (label, h) in heard {
        let print = h.print.as_ref().map(|p| mp_save::save(dir.join(format!("{label}.print")), print::bytes(p)));
        for done in [print, Some(mp_save::save(dir.join(format!("{label}.wav")), wav(&h.clip)))].into_iter().flatten() {
            if let Err(e) = done {
                eprintln!("mp-scribe: {}: {e}", dir.display());
            }
        }
    }
}

/// `samples` as a 16-bit WAV file (mpv plays the clips).
fn wav(samples: &[f32]) -> Vec<u8> {
    let (rate, data) = (print::RATE as u32, samples.len() as u32 * 2);
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend(b"RIFF");
    b.extend((36 + data).to_le_bytes());
    b.extend(b"WAVEfmt ");
    // PCM, one channel, 2 bytes a sample.
    for (n, size) in [(16, 4), (1, 2), (1, 2), (rate, 4), (rate * 2, 4), (2, 2), (16, 2)] {
        b.extend(&u32::to_le_bytes(n)[..size]);
    }
    b.extend(b"data");
    b.extend(data.to_le_bytes());
    b.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    b
}

/// `name <recording> <shown> [<new>]`: the voices the words page shows as `shown` named
/// `new`, or with none ("Skip") left unnamed, shown by the first one's number, no print kept.
/// The name is swapped on the page (his pick 2026-12-06: his own fixes there stay; voices
/// given one name stay one); each voice's print moves from the old name's prints to the new
/// one's; a name not on the group page yet is added to it.
fn name(recording: &Path, shown: &str, new: Option<&str>) -> Result<(), String> {
    let Some(Job::Done { page, group: Some(group), mut voices }) = scribe::read(recording) else {
        return Err(format!("{}: no named job to change", recording.display()));
    };
    let group = Group::read(&group)?;
    let first = voices.iter().find(|v| v.shown == shown).ok_or_else(|| format!("no voice shown as {shown}"))?.label.clone();
    let to = new.map(str::trim).unwrap_or(&first).to_string();
    if to.is_empty() || to.contains(['/', '\n']) || to.starts_with('.') || to.contains(":**") {
        return Err(format!("{to:?} can't be a name"));
    }
    // The mic's name is his alone: a swap to or from it would reach his own lines too.
    if group.names.first().is_some_and(|me| *me == to || me == shown) {
        return Err(format!("{} is the mic's voice", group.names[0]));
    }
    if new.is_some() && !group.names.contains(&to) {
        add_name(&group.page, &to)?;
    }
    if to != shown {
        let text = fs::read_to_string(&page).map_err(|e| format!("{}: {e}", page.display()))?;
        mp_save::save(&page, text.replace(&format!("] {shown}:**"), &format!("] {to}:**"))).map_err(|e| format!("{}: {e}", page.display()))?;
    }
    let stem = recording.file_stem().unwrap_or_default().to_string_lossy();
    for v in voices.iter_mut().filter(|v| v.shown == shown) {
        let file = format!("{stem} - {}.print", v.label);
        match fs::remove_file(group.prints(shown).join(&file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{shown}'s print: {e}")),
            _ => {}
        }
        if new.is_some()
            && let Ok(b) = fs::read(scribe::voices(recording).join(format!("{}.print", v.label)))
        {
            let path = group.prints(&to).join(&file);
            mp_save::save(&path, b).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        (v.shown, v.open) = (to.clone(), false);
    }
    scribe::write(recording, &Job::Done { page, group: Some(group.page), voices })
}

/// `name` added to the end of a group page as its own line, marked as the line before it.
fn add_name(page: &Path, name: &str) -> Result<(), String> {
    let mut text = fs::read_to_string(page).map_err(|e| format!("{}: {e}", page.display()))?;
    let mark = text.lines().rev().find(|l| !l.trim().is_empty()).and_then(|l| ["- ", "* ", "+ "].into_iter().find(|m| l.trim_start().starts_with(m))).unwrap_or("");
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{mark}{name}\n"));
    mp_save::save(page, text).map_err(|e| format!("{}: {e}", page.display()))
}

/// Every word of both tracks with its voice (`me` the mic's), when each voice talks (the
/// voice model's), and what each Discord voice said in its own talk (`hear`).
#[allow(clippy::type_complexity, reason = "three plain lists, each named where it is taken apart")]
fn words(recording: &Path, work: &Path, me: &str, report: &Report) -> Result<(Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>, Vec<(String, Heard)>), String> {
    let (full, wav) = (work.join("full"), work.join("wav"));
    for dir in [&full, &wav] {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // Each track whole (the voice model's) and in pieces (the big model's), in one read.
    let mut pull = Command::new("ffmpeg");
    pull.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(recording);
    for (n, track) in TRACKS.iter().enumerate() {
        let map = format!("0:a:{n}");
        let sound = ["-map", map.as_str(), "-ac", "1", "-ar", "16000"];
        pull.args(sound).arg(full.join(format!("{track}.wav")));
        pull.args(sound).args(["-f", "segment", "-segment_time", PIECE, "-segment_list_type", "csv", "-segment_list"]).arg(work.join(format!("{track}.csv"))).arg(wav.join(format!("{track}-%03d.wav")));
    }
    // Discord's samples as plain floats too, for its voices' prints and clips.
    pull.args(["-map", "0:a:1", "-ac", "1", "-ar", "16000", "-f", "f32le"]).arg(work.join("discord.f32"));
    report.step("Reading the Tracks", 0, 0);
    exec("ffmpeg", &mut pull)?;
    let voices = work.join("voices");
    report.step("Finding Voices", 0, 0);
    exec("nemo-speech diarize", nemo().arg("diarize").arg(&full).args(["--format", "json", "--force", "--output-dir"]).arg(&voices))?;
    let pieces = |track: &str| read_list(&work.join(format!("{track}.csv")));
    let segments = |track: &str| json(&voices.join(format!("{track}.json"))).map(|v| read_segments(&v));
    let (mic, discord) = (pieces("mic")?, pieces("discord")?);
    // One load of the big model for every piece of both tracks.
    let out = work.join("words");
    let of = mic.len() + discord.len();
    report.step("Loading the Model", 0, of);
    transcribe(nemo().arg("transcribe").arg(&wav).args(["--model", MODEL, "--format", "json", "--word-times", "--diarize", "--force", "--output-dir"]).arg(&out).args(SETTINGS).args(["--instruction", INSTRUCTION]), &out, of, report)?;
    let (mut all, mut talk) = name_voices(track_words(&discord, &out)?, &segments("discord")?);
    let samples = fs::read(work.join("discord.f32")).map_err(|e| format!("discord.f32: {e}"))?;
    let heard = hear(&print::from_bytes(&samples), &talk, &turns(all.clone()), report)?;
    // Whatever the voice model hears on the mic track is him.
    talk.insert(me.to_string(), segments("mic")?.iter().map(|&(s, e, _)| (s, e)).collect());
    all.extend(track_words(&mic, &out)?.into_iter().map(|w| (w, me.to_string())));
    Ok((all, talk, heard))
}

/// ffmpeg's piece list, `mic-001.wav,600.000000,1200.000000` a line: each piece's file,
/// start and end.
fn read_list(list: &Path) -> Result<Vec<(String, f64, f64)>, String> {
    let text = fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    let read = |line: &str| {
        let mut cells = line.split(',');
        match (cells.next(), cells.next().map(str::parse::<f64>), cells.next().map(str::parse::<f64>)) {
            (Some(file), Some(Ok(start)), Some(Ok(end))) => Ok((file.to_string(), start, end)),
            _ => Err(format!("{}: {line}: not a piece", list.display())),
        }
    };
    text.lines().filter(|l| !l.trim().is_empty()).map(read).collect()
}

/// A track's words from its pieces, each piece's times moved by where it starts. A piece
/// whose words could not be timed (the engine still gives its words: docs/salm/README.md)
/// keeps them as one word at its start, never dropped.
fn track_words(pieces: &[(String, f64, f64)], out: &Path) -> Result<Vec<Word>, String> {
    let mut words = Vec::new();
    for (file, start, end) in pieces {
        let (start, end) = (*start, *end);
        let found = json(&out.join(Path::new(file).with_extension("json")))?;
        let timed = read_words(&found);
        let said = found["text"].as_str().unwrap_or_default().trim();
        if timed.is_empty() && !said.is_empty() {
            words.push(Word { text: said.to_string(), start, end });
        }
        words.extend(timed.into_iter().map(|w| Word { start: w.start + start, end: w.end + start, ..w }));
    }
    Ok(words)
}

/// nemo-speech with its models in our folder.
fn nemo() -> Command {
    let mut c = Command::new(NEMO);
    c.env("NEMO_SPEECH_MODEL_DIR", xdg("XDG_DATA_HOME", ".local/share").join("mp-scribe"));
    c
}

/// Runs `cmd` to its end, saying how long it took; a failure gives its last line said.
fn exec(what: &str, cmd: &mut Command) -> Result<(), String> {
    let began = Instant::now();
    let out = mp_child::child(cmd).output().map_err(|e| format!("{what}: {e}"))?;
    eprintln!("mp-scribe: {what}: {:.1} s", began.elapsed().as_secs_f64());
    ended(what, out.status, &String::from_utf8_lossy(&out.stderr))
}

/// The big model's run (`exec`'s), telling `report` the pieces done of `of` as it goes: the
/// engine writes each piece's JSON into `out` the moment that piece is done (measured
/// 2026-12-05 on his clip: none for the first ~18 s, the model loading, then the 73 at an
/// even pace), so what is done is counted, never guessed from the time.
fn transcribe(cmd: &mut Command, out: &Path, of: usize, report: &Report) -> Result<(), String> {
    let what = "nemo-speech transcribe";
    let began = Instant::now();
    let mut child = mp_child::child(cmd).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{what}: {e}"))?;
    // Read as it comes: a full pipe would stop the engine mid-job.
    let mut err = child.stderr.take().ok_or("no stderr")?;
    let said = std::thread::spawn(move || {
        let mut said = String::new();
        let _ = err.read_to_string(&mut said);
        said
    });
    let mut done = 0;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("{what}: {e}"))? {
            break status;
        }
        let now = fs::read_dir(out).map_or(0, |d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count());
        if now != done {
            done = now;
            report.step("Getting Words", done, of);
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    eprintln!("mp-scribe: {what}: {:.1} s", began.elapsed().as_secs_f64());
    ended(what, status, &said.join().unwrap_or_default())
}

/// A child's end: a failure gives its last line `said`.
fn ended(what: &str, status: ExitStatus, said: &str) -> Result<(), String> {
    if status.success() {
        return Ok(());
    }
    let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message");
    Err(format!("{what} failed ({status}): {last}"))
}

fn json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

#[derive(Debug, Clone, PartialEq)]
struct Word {
    text: String,
    start: f64,
    end: f64,
}

/// One voice's words until another voice speaks.
#[derive(Debug, PartialEq)]
struct Turn {
    voice: String,
    start: f64,
    end: f64,
    text: String,
}

/// `transcribe --format json`'s words: `{"words": [{"word", "start", "end"}]}`, seconds.
fn read_words(v: &Value) -> Vec<Word> {
    let list = v["words"].as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter().filter_map(|w| Some(Word { text: w["word"].as_str()?.to_string(), start: w["start"].as_f64()?, end: w["end"].as_f64()? })).collect()
}

/// `diarize --format json`'s turns: `{"segments": [{"start", "end", "speaker"}]}`, the
/// speaker numbered from 1.
fn read_segments(v: &Value) -> Vec<(f64, f64, u64)> {
    let list = v["segments"].as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter().filter_map(|s| Some((s["start"].as_f64()?, s["end"].as_f64()?, s["speaker"].as_u64()?))).collect()
}

/// The speaker of the segment that overlaps `w` most; with none overlapping, the nearest.
fn speaker_of(w: &Word, segments: &[(f64, f64, u64)]) -> Option<u64> {
    let overlap = |&(s, e, _): &(f64, f64, u64)| w.end.min(e) - w.start.max(s);
    let best = segments.iter().max_by(|a, b| overlap(a).total_cmp(&overlap(b)))?;
    if overlap(best) > 0.0 {
        return Some(best.2);
    }
    let gap = |&(s, e, _): &(f64, f64, u64)| (s - w.end).max(w.start - e);
    segments.iter().min_by(|a, b| gap(a).total_cmp(&gap(b))).map(|s| s.2)
}

/// Each Discord word with the voice the voice model hears at its time, "Voice 1", "Voice
/// 2"... in the order they first speak (its own numbers skip a voice that said no word);
/// also when each voice talks.
fn name_voices(words: Vec<Word>, segments: &[(f64, f64, u64)]) -> (Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>) {
    let mut names: HashMap<u64, String> = HashMap::new();
    let named = words
        .into_iter()
        .map(|w| {
            let voice = match speaker_of(&w, segments) {
                Some(n) => {
                    let next = names.len() + 1;
                    names.entry(n).or_insert_with(|| format!("Voice {next}")).clone()
                }
                None => "Discord".to_string(),
            };
            (w, voice)
        })
        .collect();
    let mut talk: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
    for &(s, e, n) in segments {
        if let Some(voice) = names.get(&n) {
            talk.entry(voice.clone()).or_default().push((s, e));
        }
    }
    (named, talk)
}

/// Words to lines, in time order: a new line each time the voice changes.
fn turns(mut words: Vec<(Word, String)>) -> Vec<Turn> {
    words.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    let mut out: Vec<Turn> = Vec::new();
    for (w, voice) in words {
        match out.last_mut() {
            Some(t) if t.voice == voice => {
                t.text.push(' ');
                t.text.push_str(&w.text);
                t.end = t.end.max(w.end);
            }
            _ => out.push(Turn { voice, start: w.start, end: w.end, text: w.text }),
        }
    }
    out
}

/// A time from the recording's start: `12:04`, or `1:02:04` past an hour.
fn stamp(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

/// The page: front matter (when it was made, as Obsidian writes it, the recording and the
/// group, if any), then a line a turn.
fn page_text(recording: &Path, group: Option<&str>, turns: &[Turn], at: &libc::tm) -> String {
    // A JSON string is a YAML double-quoted one: spaces, colons and quotes stay safe.
    let mut page = format!("---\ncreated: {}\nrecording: {}\n", mp_time::written(at), Value::from(recording.display().to_string()));
    if let Some(group) = group {
        page.push_str(&format!("group: {}\n", Value::from(group)));
    }
    page.push_str("---\n");
    for t in turns {
        page.push_str(&format!("\n**[{}] {}:** {}\n", stamp(t.start), t.voice, t.text));
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, start: f64, end: f64) -> Word {
        Word { text: text.into(), start, end }
    }

    #[test]
    fn reads_the_engines_json() {
        let words = serde_json::json!({"text": "Hi there", "words": [{"word": "Hi", "start": 1.5, "end": 1.8, "confidence": 0, "speaker": 2}, {"word": "there", "start": 1.9, "end": 2.2, "confidence": 0}]});
        assert_eq!(read_words(&words), vec![w("Hi", 1.5, 1.8), w("there", 1.9, 2.2)]);
        let voices = serde_json::json!({"file": "d.wav", "segments": [{"start": 23.371, "end": 24.179, "speaker": 1}]});
        assert_eq!(read_segments(&voices), vec![(23.371, 24.179, 1)]);
        assert!(read_words(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn a_word_goes_to_the_voice_it_overlaps_most_else_the_nearest() {
        let segs = [(0.0, 1.0, 3), (1.0, 3.0, 5), (10.0, 11.0, 2)];
        assert_eq!(speaker_of(&w("a", 0.8, 1.5), &segs), Some(5));
        assert_eq!(speaker_of(&w("b", 0.1, 0.9), &segs), Some(3));
        assert_eq!(speaker_of(&w("c", 8.0, 8.5), &segs), Some(2));
        assert_eq!(speaker_of(&w("d", 4.0, 4.5), &segs), Some(5));
        assert_eq!(speaker_of(&w("e", 1.0, 2.0), &[]), None);
    }

    #[test]
    fn voices_are_numbered_as_they_first_speak() {
        let segs = [(0.0, 1.0, 4), (1.0, 2.0, 2), (2.0, 3.0, 4), (5.0, 6.0, 9)];
        let (named, talk) = name_voices(vec![w("a", 0.1, 0.5), w("b", 1.1, 1.5), w("c", 2.1, 2.5)], &segs);
        let voices: Vec<&str> = named.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(voices, ["Voice 1", "Voice 2", "Voice 1"]);
        // Voice 9 said no word: no name, no talk.
        assert_eq!(talk, HashMap::from([("Voice 1".into(), vec![(0.0, 1.0), (2.0, 3.0)]), ("Voice 2".into(), vec![(1.0, 2.0)])]));
    }

    #[test]
    fn a_line_ends_when_the_voice_changes() {
        let me = |t: &str, s: f64| (w(t, s, s + 0.3), "Me".to_string());
        let got = turns(vec![me("one", 0.0), me("two", 0.5), me("three", 1.5), me("four", 5.0), (w("hey", 1.0, 1.2), "Voice 1".into())]);
        let texts: Vec<(&str, &str, f64)> = got.iter().map(|t| (t.voice.as_str(), t.text.as_str(), t.start)).collect();
        assert_eq!(texts, [("Me", "one two", 0.0), ("Voice 1", "hey", 1.0), ("Me", "three four", 1.5)]);
    }

    #[test]
    fn a_pieces_words_move_by_where_it_starts() {
        let dir = std::env::temp_dir().join(format!("mp-scribe-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let one = |w: &str, s: f64| format!(r#"{{"text": "{w}", "words": [{{"word": "{w}", "start": {s}, "end": {}, "speaker": 1}}]}}"#, s + 0.5);
        mp_save::save(dir.join("mic-000.json"), one("a", 1.0)).unwrap();
        mp_save::save(dir.join("mic-001.json"), one("b", 2.0)).unwrap();
        // Words the engine could not time: kept whole at the piece's start.
        mp_save::save(dir.join("mic-002.json"), r#"{"text": "c d", "words": []}"#).unwrap();
        mp_save::save(dir.join("mic.csv"), "mic-000.wav,0.000000,600.000000\nmic-001.wav,600.000000,1200.000000\nmic-002.wav,1200.000000,1210.000000\n").unwrap();
        let got = track_words(&read_list(&dir.join("mic.csv")).unwrap(), &dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, vec![w("a", 1.0, 1.5), w("b", 602.0, 602.5), w("c d", 1200.0, 1210.0)]);
    }

    #[test]
    fn stamps_and_page() {
        assert_eq!(stamp(724.9), "12:04");
        assert_eq!(stamp(3724.0), "1:02:04");
        // SAFETY: a plain C struct; all zeros is a valid tm.
        let mut at: libc::tm = unsafe { std::mem::zeroed() };
        (at.tm_year, at.tm_mon, at.tm_mday, at.tm_hour, at.tm_min) = (126, 11, 5, 19, 31);
        let page = page_text(Path::new("/r/A \"b\": c.mkv"), None, &[Turn { voice: "Me".into(), start: 3.0, end: 3.5, text: "Hi.".into() }], &at);
        assert_eq!(page, "---\ncreated: 2026-12-05T19:31\nrecording: \"/r/A \\\"b\\\": c.mkv\"\n---\n\n**[00:03] Me:** Hi.\n");
        let page = page_text(Path::new("/r/c.mkv"), Some("Team"), &[], &at);
        assert_eq!(page, "---\ncreated: 2026-12-05T19:31\nrecording: \"/r/c.mkv\"\ngroup: \"Team\"\n---\n");
    }

    #[test]
    fn voices_take_the_closest_saved_name_at_the_line() {
        let heard = |print: Option<Vec<f32>>| Heard { print, said: "push mid".into(), clip: vec![0.0] };
        let heard = [("Voice 1".to_string(), heard(Some(vec![1.0, 0.1]))), ("Voice 2".to_string(), heard(Some(vec![0.0, 1.0]))), ("Voice 3".to_string(), heard(None))];
        let saved = [("Rook".to_string(), vec![1.0, 0.0]), ("Haze".to_string(), vec![0.5, 0.9])];
        let mut all = vec![(w("push", 0.0, 0.5), "Voice 1".to_string()), (w("mid", 0.6, 0.9), "Voice 1".to_string()), (w("no", 1.0, 1.2), "Voice 2".to_string()), (w("hi", 2.0, 2.2), "Me".to_string())];
        let voices = match_voices(&mut all, &heard, &saved);
        let got: Vec<(&str, &str, bool, &str)> = voices.iter().map(|v| (v.label.as_str(), v.shown.as_str(), v.open, v.said.as_str())).collect();
        // Voice 2 is 0.87 from Haze: over the line. Voice 3 had too little talk for a print.
        assert!(print::cosine(&[0.0, 1.0], &[0.5, 0.9]) >= LINE);
        assert_eq!(got, [("Voice 1", "Rook", false, "push mid"), ("Voice 2", "Haze", false, "push mid"), ("Voice 3", "Voice 3", true, "push mid")]);
        let shown: Vec<&str> = all.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(shown, ["Rook", "Rook", "Haze", "Me"]);
        // Nothing saved: every voice waits for him.
        assert!(match_voices(&mut all.clone(), &heard, &[]).iter().all(|v| v.open));
    }

    #[test]
    fn a_voice_shows_its_clearest_longest_line_and_prints_its_own_talk() {
        let t = |voice: &str, start: f64, end: f64, text: &str| Turn { voice: voice.into(), start, end, text: text.into() };
        let lines = [t("Voice 1", 0.0, 2.0, "one two three four"), t("Voice 1", 5.0, 6.0, "five six"), t("Voice 1", 10.0, 30.0, "a b c d e f g h"), t("Voice 2", 1.0, 1.5, "hey")];
        // The first line has Voice 2 over it, the third runs past CLIP: the second.
        let others = [(1.0, 1.5)];
        assert_eq!(clearest("Voice 1", &lines, &others).map(|l| l.text.as_str()), Some("five six"));
        assert_eq!(clearest("Voice 1", &lines, &[]).map(|l| l.text.as_str()), Some("one two three four"));
        assert_eq!(clearest("Voice 3", &lines, &[]), None);
        assert_eq!(alone(&[(0.0, 2.0), (5.0, 6.0)], &[(1.0, 1.5), (5.5, 7.0)]), vec![(0.0, 1.0), (1.5, 2.0), (5.0, 5.5)]);
    }

    #[test]
    fn a_name_is_added_to_the_group_page_as_its_lines_are() {
        let dir = std::env::temp_dir().join(format!("mp-scribe-group-{}", std::process::id()));
        let page = dir.join("Team.md");
        mp_save::save(&page, "# Team\n- Me\n- Rook").unwrap();
        add_name(&page, "Haze").unwrap();
        assert_eq!(fs::read_to_string(&page).unwrap(), "# Team\n- Me\n- Rook\n- Haze\n");
        mp_save::save(&page, "Me\nRook\n").unwrap();
        add_name(&page, "Haze").unwrap();
        assert_eq!(fs::read_to_string(&page).unwrap(), "Me\nRook\nHaze\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_clip_is_a_wav_file() {
        let b = wav(&[0.0, 1.0, -2.0]);
        assert_eq!((&b[..4], &b[8..16], &b[36..40], b.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..], 44 + 6));
        assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), 16000);
        assert_eq!(&b[44..], &[0, 0, 0xff, 0x7f, 0x01, 0x80]);
    }

    #[test]
    fn reads_its_arguments() {
        let read = |list: &[&str]| Args::read(&list.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(read(&["run", "r.mkv"]), Some(Args { recording: "r.mkv".into(), ..Args::default() }));
        let all = read(&["run", "r.mkv", "--group", "g.md", "--to", "/p", "--detail", "d.json"]).unwrap();
        assert_eq!((all.to, all.group, all.detail), (Some("/p".into()), Some("g.md".into()), Some("d.json".into())));
        for bad in [&["run"][..], &["go", "r.mkv"], &["run", "r.mkv", "--to"], &["run", "r.mkv", "--what", "x"]] {
            assert_eq!(read(bad), None, "{bad:?}");
        }
    }
}
