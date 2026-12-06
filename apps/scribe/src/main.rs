//! mp-scribe: Scribe's job runner (Scribe plan). `mp-scribe run <recording> [--to <folder>]
//! [--group <page>]` turns a Scribe recording (three sound tracks: his mic, Discord,
//! everything but Discord) into a words page, `<recording> - Words.md`, in the folder (beside
//! the recording without one): one line per turn, timed from the recording's start, its
//! voice named: the group's first name for the mic ("Me" with no group), and Discord's
//! voices "Voice 1", "Voice 2"... in the order they first speak (plan step 4 puts names on
//! them). The game track is never turned into words.
//!
//! The Scribe tab's Run starts it through niri (plan step 3): its lines then go into
//! `$XDG_STATE_HOME/mp-scribe.log`, it tells how it goes in its job file (`mp_job::scribe`:
//! its step and the pieces done, then the words page or why it stopped) and ends with a
//! notice. The test set's runs (`--detail <file>`, `score.py`) do neither and keep their
//! lines on stderr.
//!
//! The work is NVIDIA's NeMo-Speech.cpp command line (`nemo/fetch.sh`), run as a child and
//! its JSON read back: ffmpeg first pulls the mic and Discord tracks out as 16 kHz WAVs (the
//! only sound it reads) into `$XDG_CACHE_HOME/mp-scribe/<recording>/`, removed after; its
//! own voice model then hears each whole track once (`diarize`); ffmpeg cuts each track
//! into pieces of the talk it heard, at most 30 seconds, at quiet spots (what it heard no
//! one in is never sent); the words of every piece, each with the big model's own speaker
//! label, come in one more run that loads it once (`name_voices` ties those labels to the
//! voice model's voices). Its models live in
//! `$XDG_DATA_HOME/mp-scribe` (`NEMO_SPEECH_MODEL_DIR`); a missing one it downloads itself,
//! checked against its pinned size and SHA-256.
//!
//! Names (plan step 4, his picks 2026-12-06): with a group, each Discord voice's print
//! (`print.rs`, from all its talk) is held against the prints the group has saved, and the
//! closest name at `LINE` or over names it; the rest wait for him in the tab, which names
//! them through `mp-scribe name <recording> <shown> [<new>]` (Skip: no new name). Only his
//! picks save a print: `$XDG_DATA_HOME/mp-scribe/prints/<group>/<name>/<recording> -
//! <voice>.print`.
//!
//! The AI (plan step 5): with `--instructions <page>` (and `--model <id>`, `MODELS`) a run
//! goes on to Claude's answer, `<recording> - <instructions>.md` beside the words page,
//! once every voice is named (`answer`); while voices wait the job keeps the pick and the
//! tab starts `mp-scribe ask <recording> --instructions <page> --model <id>` after the last
//! is named (his pick 2026-12-06). `ask` alone is Run Again: Claude only, the words kept.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use mp_job::scribe::{self, Ask, Done, Job, Voice};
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
/// Guide, docs/salm/README.md). The words' times hang on it: on his clip each Discord voice
/// got 2.9 to 3.4 words a second of its talk with it; the guide's "the words as spoken" one
/// gave one voice 6.4 and the others 0.9 and 1.2, and its tags run on to <spk:7> gave
/// 1.1 / 3.4 / 4.1 (measured 2026-12-05). The voices come from the voice model (8 at
/// most), so four tags cap nothing.
const INSTRUCTION: &str =
    "Transcribe this audio with punctuation and capitalization. Include all spoken words and verbal fillers. Write numbers in their standard written form. Put speaker tags <spk:0> <spk:1> <spk:2> <spk:3> on the transcription.";
/// A turn ends at a pause longer than this, so a line's time stays near its words.
const PAUSE: f64 = 2.0;
/// The longest piece of sound the model gets at once, in seconds. In a long piece it skips
/// talk, the more so with noise between the talk: of a noisy meeting's mic track a 9.7 min
/// piece gave 18 words, a 10 min one 134 (162 said); of its Discord track 30 s pieces of
/// talk gave a third fewer wrong words than 2 min ones (Scribe's test set, 2026-12-05). A
/// 59 min piece also lost 4 words in 5 and its word times ran out of card memory (step 1).
/// The engine also ends a piece early without a word of warning when its loop guard fires
/// or its allowance of 6 tokens a second runs out (salm_guards.h, salm_policy.cpp, v0.3.1):
/// a short piece loses little then. Every piece goes through one load.
const PIECE: f64 = 30.0;
/// Sound kept each side of the voice model's talk, in seconds, so first and last words stay
/// whole (the engine's own silence filter keeps 0.2; it is not offered for this model).
const PAD: f64 = 0.25;
/// Talk this close after a piece (seconds) goes in it while it stays within `PIECE`, else
/// the next piece starts where it ends: pieces meet, or more than this lies between them.
const JOIN: f64 = 2.0;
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

const USAGE: &str = "usage: mp-scribe run <recording> [--to <folder>] [--group <page>] [--instructions <page> [--model <id>]] [--detail <file>]\n       mp-scribe ask <recording> --instructions <page> [--model <id>]\n       mp-scribe name <recording> <shown> [<new>]";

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
    let stopped = |e: String, job: Job| -> ! {
        eprintln!("mp-scribe: {e}");
        report.put(&job);
        if tell {
            mp_job::notice("Scribe", 0, "Scribe stopped", &format!("{name}: {e}"));
        }
        std::process::exit(1);
    };
    let done = if args.ask {
        match scribe::read(&args.recording) {
            Some(Job::Done(done)) => done,
            // Its job file stays as it was.
            _ => {
                eprintln!("mp-scribe: {}: no words page to ask about", args.recording.display());
                std::process::exit(1);
            }
        }
    } else {
        match run_job(&args, &report) {
            Ok((page, voices)) => {
                println!("{}", page.display());
                Done { page, group: args.group.clone(), voices, ..Done::default() }
            }
            Err(e) => stopped(e.clone(), Job::Failed(e)),
        }
    };
    // Words only (no instructions), or Claude waiting for the names (the tab asks once the
    // last is named, his pick 2026-12-06): the words are the news.
    let ask = args.claude();
    let waiting = done.voices.iter().any(|v| v.open);
    if ask.is_none() || waiting {
        report.put(&Job::Done(Done { ask: ask.filter(|_| waiting), ..done }));
        if tell {
            mp_job::notice("Scribe", 0, "Words ready", &name);
        }
        return;
    }
    let ask = ask.expect("asked");
    // Still done while Claude writes: a crash here leaves the words and Run Again.
    report.put(&Job::Done(Done { ask: None, writing: Some(std::process::id()), ..done.clone() }));
    match answer(&args.recording, &done, &ask) {
        Ok(page) => {
            println!("{}", page.display());
            report.put(&Job::Done(Done { ask: None, answer: Some(page), fresh: true, ..done }));
            if tell {
                mp_job::notice("Scribe", 0, "Answer ready", &name);
            }
        }
        // The words page kept: Run Again (the plan's failure row: Claude signed out or at
        // the plan's limit).
        Err(e) => stopped(e, Job::Done(Done { ask: None, ..done })),
    }
}

/// `run <recording>`, then `--to <folder>` (where the words page goes), `--group <page>` (a
/// group page: one name a line, the first him), `--instructions <page>` and `--model <id>`
/// (Claude's, step 5) and `--detail <file>` (the test set's). `ask <recording>` (Run Again:
/// Claude only, on a done job's words page) takes the instructions, needed, and the model.
#[derive(Debug, Default, PartialEq)]
struct Args {
    ask: bool,
    recording: PathBuf,
    to: Option<PathBuf>,
    group: Option<PathBuf>,
    instructions: Option<PathBuf>,
    model: Option<String>,
    detail: Option<PathBuf>,
}

impl Args {
    fn read(list: &[String]) -> Option<Args> {
        let [cmd, recording, rest @ ..] = list else { return None };
        let ask = match cmd.as_str() {
            "run" => false,
            "ask" => true,
            _ => return None,
        };
        let mut args = Args { ask, recording: recording.into(), ..Args::default() };
        for pair in rest.chunks(2) {
            let [flag, value] = pair else { return None };
            match flag.as_str() {
                "--instructions" => args.instructions = Some(value.into()),
                "--model" => args.model = Some(value.clone()),
                "--to" if !ask => args.to = Some(value.into()),
                "--group" if !ask => args.group = Some(value.into()),
                "--detail" if !ask => args.detail = Some(value.into()),
                _ => return None,
            }
        }
        (!ask || args.instructions.is_some()).then_some(args)
    }

    /// What Claude is asked with, if anything: the model by its id, the first when none.
    fn claude(&self) -> Option<Ask> {
        let model = scribe::model(self.model.as_deref()).1.to_string();
        self.instructions.clone().map(|instructions| Ask { instructions, model })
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
    mp_save::save(&page, page_text(recording, group.as_ref().map(|g| g.name.as_str()), &turns(all, &talk), &mp_time::now())).map_err(|e| format!("{}: {e}", page.display()))?;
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

/// The words of `line` heard in its clip: those within `CLIP` of its start (the clip ends
/// with the last), so what the tab shows under a voice is what its Play plays (his find
/// 2026-12-06: a word past the cut was shown but never heard).
fn in_clip<'a>(all: &'a [(Word, String)], line: &Turn) -> Vec<&'a Word> {
    let end = line.end.min(line.start + CLIP);
    all.iter().filter(|(w, v)| *v == line.voice && w.start >= line.start && w.end <= end).map(|(w, _)| w).collect()
}

/// A voice's clearest line: one no other voice talks over, then one no longer than `CLIP`,
/// then the most words.
fn clearest<'a>(label: &str, lines: &'a [Turn], others: &[(f64, f64)]) -> Option<&'a Turn> {
    let clear = |t: &Turn| others.iter().all(|&(s, e)| e <= t.start || s >= t.end);
    lines.iter().filter(|t| t.voice == label).max_by_key(|t| (clear(t), t.end - t.start <= CLIP, t.text.split_whitespace().count()))
}

/// The `Heard` of each voice in `talk` (seconds), from Discord's `samples`, the page's
/// `lines` and every word (`all`).
fn hear(samples: &[f32], talk: &HashMap<String, Vec<(f64, f64)>>, lines: &[Turn], all: &[(Word, String)], report: &Report) -> Result<Vec<(String, Heard)>, String> {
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
            let kept = line.map_or(Vec::new(), |t| in_clip(all, t));
            let clip = kept.first().zip(kept.last()).map_or(Vec::new(), |(a, b)| samples[at(a.start)..at(b.end).max(at(a.start))].to_vec());
            let said = kept.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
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
/// the test set (`score.py prints`, 2026-12-06, ERes2Net prints from 60 s, the rules on):
/// one person on two days scored 0.707 at the lowest (21 pairs: a 15 s split of a voice),
/// two people 0.492 at the highest (275 pairs); the line sits mid-gap. His clip's three friends score 0.24-0.38 to each other. A
/// change to the prints (model, `PRINT`) is measured again.
const LINE: f32 = 0.60;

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
    wav_of(&samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect::<Vec<u8>>())
}

/// 16-bit sound at `print::RATE` (`pcm`, its bytes) as a WAV file.
fn wav_of(pcm: &[u8]) -> Vec<u8> {
    let (rate, data) = (print::RATE as u32, pcm.len() as u32);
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
    b.extend(pcm);
    b
}

/// `name <recording> <shown> [<new>]`: the voices the words page shows as `shown` named
/// `new`, or with none ("Skip") left unnamed, shown by the first one's number, no print kept.
/// The name is swapped on the page (his pick 2026-12-06: his own fixes there stay; voices
/// given one name stay one); each voice's print moves from the old name's prints to the new
/// one's; a name not on the group page yet is added to it.
fn name(recording: &Path, shown: &str, new: Option<&str>) -> Result<(), String> {
    let Some(Job::Done(mut done @ Done { group: Some(_), .. })) = scribe::read(recording) else {
        return Err(format!("{}: no named job to change", recording.display()));
    };
    let group = Group::read(done.group.as_deref().expect("a group"))?;
    let (page, voices) = (&done.page, &mut done.voices);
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
        let text = fs::read_to_string(page).map_err(|e| format!("{}: {e}", page.display()))?;
        mp_save::save(page, text.replace(&format!("] {shown}:**"), &format!("] {to}:**"))).map_err(|e| format!("{}: {e}", page.display()))?;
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
    scribe::write(recording, &Job::Done(done))
}

/// Claude's answer (plan step 5): the instructions page its system prompt, the group's names
/// and the words page what it is asked (`prompt`), through Claude Code on his plan
/// (`claude`). Written beside the words page as `<recording> - <instructions>.md`, numbered
/// when one is there (his pick 2026-12-06: both kept, his changes to the old one too), its
/// front matter linking the words page and the instructions; its path.
fn answer(recording: &Path, done: &Done, ask: &Ask) -> Result<PathBuf, String> {
    let words = fs::read_to_string(&done.page).map_err(|e| format!("{}: {e}", done.page.display()))?;
    let names = done.group.as_deref().map(Group::read).transpose()?.map(|g| g.names).unwrap_or_default();
    let (model, id) = scribe::model(Some(&ask.model));
    let began = Instant::now();
    let said = claude(&ask.instructions, id, &prompt(&names, &words))?;
    eprintln!("mp-scribe: claude ({model}): {:.1} s", began.elapsed().as_secs_f64());
    let stem = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let page = free(done.page.parent().unwrap_or(Path::new(".")), &format!("{} - {}", stem(recording), stem(&ask.instructions)));
    let link = |p: &Path| Value::from(format!("[[{}]]", stem(p)));
    let front = format!("---\ncreated: {}\nwords: {}\ninstructions: {}\nmodel: {}\n---\n\n", mp_time::written(&mp_time::now()), link(&done.page), link(&ask.instructions), Value::from(model));
    mp_save::save(&page, format!("{front}{}\n", said.trim())).map_err(|e| format!("{}: {e}", page.display()))?;
    Ok(page)
}

/// `<base>.md` in `folder`, else the first of `<base> 2.md`, `<base> 3.md`... not there yet.
fn free(folder: &Path, base: &str) -> PathBuf {
    (1..).map(|n| folder.join(if n == 1 { format!("{base}.md") } else { format!("{base} {n}.md") })).find(|p| !p.exists()).expect("a free name")
}

/// What Claude is asked: who talks (the group's names, the first on the mic) and the words
/// page less its front matter (his pick 2026-12-05: the words only).
fn prompt(names: &[String], words: &str) -> String {
    let body = words.strip_prefix("---\n").and_then(|r| r.split_once("\n---\n")).map_or(words, |(_, b)| b);
    let mut out = String::new();
    if let [me, rest @ ..] = names {
        out.push_str(&format!("The people talking: {me} (the recording's own mic){}.\n\n", rest.iter().map(|n| format!(", {n}")).collect::<String>()));
    }
    out.push_str("The recording's words, a line a turn, timed from its start:\n\n");
    out.push_str(body.trim());
    out
}

/// Claude Code's answer to `prompt`, `instructions` its system prompt: one turn, no tools,
/// nothing kept, `xhigh` effort (the plan's), and none of this PC's settings, rules pages,
/// hooks or add-ons (`--setting-sources ""`: checked 2026-12-06, none reach it; `--bare`
/// would want an API key, and Scribe runs on his plan's own sign-in). Its error (signed
/// out, the plan's limit) is the job's.
fn claude(instructions: &Path, model: &str, prompt: &str) -> Result<String, String> {
    let mut cmd = Command::new("claude");
    cmd.args(["-p", "--model", model, "--effort", "xhigh", "--setting-sources", "", "--strict-mcp-config", "--tools", "", "--no-session-persistence", "--output-format", "json", "--system-prompt-file"])
        .arg(instructions)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = mp_child::child(&mut cmd).spawn().map_err(|e| format!("claude: {e}"))?;
    // All of it before any answer: `-p` reads to the end first, so no pipe fills.
    let sent = child.stdin.take().expect("piped").write_all(prompt.as_bytes());
    let out = child.wait_with_output().map_err(|e| format!("claude: {e}"))?;
    sent.map_err(|e| format!("claude: {e}"))?;
    reply(&out.stdout, &String::from_utf8_lossy(&out.stderr), out.status)
}

/// Claude Code's JSON answer read: its words, or its own error (`is_error`), else why it
/// ended.
fn reply(out: &[u8], said: &str, status: ExitStatus) -> Result<String, String> {
    let Ok(v) = serde_json::from_slice::<Value>(out) else {
        ended("claude", status, said)?;
        return Err("claude gave no answer".into());
    };
    let result = v["result"].as_str().unwrap_or_default().trim();
    match v["is_error"].as_bool() {
        Some(false) if !result.is_empty() => Ok(result.to_string()),
        Some(false) => Err("Claude gave an empty answer".into()),
        _ => Err(if result.is_empty() { "Claude stopped".into() } else { format!("Claude: {result}") }),
    }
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
    let mut pull = Command::new("ffmpeg");
    pull.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(recording);
    for (n, track) in TRACKS.iter().enumerate() {
        pull.args(["-map", &format!("0:a:{n}"), "-ac", "1", "-ar", "16000"]).arg(full.join(format!("{track}.wav")));
    }
    // Discord's samples as plain floats too, for its voices' prints and clips.
    pull.args(["-map", "0:a:1", "-ac", "1", "-ar", "16000", "-f", "f32le"]).arg(work.join("discord.f32"));
    report.step("Reading the Tracks", 0, 0);
    exec("ffmpeg", &mut pull)?;
    // The voice model hears each whole track: Discord's voices keep one number all through,
    // and the mic's quiet spots are found too, where its pieces are cut.
    let voices = work.join("voices");
    report.step("Finding Voices", 0, 0);
    exec("nemo-speech diarize", nemo().arg("diarize").arg(&full).args(["--format", "json", "--force", "--output-dir"]).arg(&voices))?;
    let mut spoken = Vec::new();
    for track in TRACKS {
        let segments = read_segments(&json(&voices.join(format!("{track}.json")))?);
        let whole = full.join(format!("{track}.wav"));
        let bytes = fs::read(&whole).map_err(|e| format!("{}: {e}", whole.display()))?;
        let pcm = samples(&bytes).ok_or_else(|| format!("{}: no sound in it", whole.display()))?;
        // 16 kHz, one channel, 16 bits: a sample is 2 bytes, 16000 a second.
        let at = |t: f64| ((t.max(0.0) * 16000.0) as usize * 2).min(pcm.len());
        let mut sent = Vec::new();
        for (n, ((s, e), keep)) in overlapped(&pieces(&segments, pcm)).into_iter().enumerate() {
            let file = format!("{track}-{n:03}.wav");
            mp_save::save(wav.join(&file), wav_of(&pcm[at(s)..at(e).max(at(s))])).map_err(|e| format!("{file}: {e}"))?;
            sent.push(Piece { file, start: s, end: e, keep });
        }
        spoken.push((segments, sent));
    }
    // One load of the big model for every piece of both tracks (none when no one talks).
    let out = work.join("words");
    let of = spoken.iter().map(|(_, sent): &(_, Vec<Piece>)| sent.len()).sum();
    if of > 0 {
        report.step("Loading the Model", 0, of);
        transcribe(nemo().arg("transcribe").arg(&wav).args(["--model", MODEL, "--format", "json", "--word-times", "--diarize", "--force", "--output-dir"]).arg(&out).args(SETTINGS).args(["--instruction", INSTRUCTION]), &out, of, report)?;
    }
    let [(mic_voices, mic_list), (discord_voices, discord_list)] = <[_; 2]>::try_from(spoken).map_err(|_| "two tracks")?;
    let (mut all, discord) = name_voices(track_words(&discord_list, &out)?, &discord_voices);
    // Whatever the voice model hears on the mic track is him. His words go in before the
    // voice list's lines are made, so his replies close a friend's line there as on the
    // page (his find 2026-12-06: a line glued over his reply showed words its clip lacks).
    let mut talk = discord.clone();
    talk.insert(me.to_string(), mic_voices.iter().map(|&(s, e, _)| (s, e)).collect());
    all.extend(track_words(&mic_list, &out)?.into_iter().map(|w| (w, me.to_string())));
    let samples = fs::read(work.join("discord.f32")).map_err(|e| format!("discord.f32: {e}"))?;
    // The prints from Discord's talk alone (his voice is not on that track), as measured.
    let heard = hear(&print::from_bytes(&samples), &discord, &turns(all.clone(), &talk), &all, report)?;
    Ok((all, talk, heard))
}

/// Sound each piece shares with its neighbour where a cut falls inside nonstop talk, in
/// seconds. The big model loses words at a piece's start and end: of the words 30 s pieces
/// lost and 10-minute ones kept, 37% lay within 1 s of such a cut, against 7% of all words
/// (a held-out meeting, EN2001a, 2026-12-06; 56-70% while two people talked). Both pieces
/// hear the cut's surroundings and each word is kept from the one it is not at the edge of
/// (the chunked way of NeMo's own long-form transcription: overlap, keep each middle).
const OVERLAP: f64 = 2.0;

/// A piece sent to the big model: its file, the stretch of the track it holds (seconds),
/// and the stretch whose words it keeps (cut where it shares sound with a neighbour).
#[derive(Debug, PartialEq)]
struct Piece {
    file: String,
    start: f64,
    end: f64,
    keep: (f64, f64),
}

/// `pieces`' stretches, each with `OVERLAP` of its neighbour where they meet (a cut inside
/// talk; `pieces` makes those meet exactly), and the stretch each keeps words from.
#[allow(clippy::type_complexity, reason = "two plain stretches, taken apart where used")]
fn overlapped(talk: &[(f64, f64)]) -> Vec<((f64, f64), (f64, f64))> {
    (0..talk.len())
        .map(|i| {
            let (s, e) = talk[i];
            let before = i > 0 && talk[i - 1].1 == s;
            let after = i + 1 < talk.len() && talk[i + 1].0 == e;
            let from = if before { (s - OVERLAP).max(talk[i - 1].0) } else { s };
            let to = if after { (e + OVERLAP).min(talk[i + 1].1) } else { e };
            ((from, to), (if before { s } else { f64::NEG_INFINITY }, if after { e } else { f64::INFINITY }))
        })
        .collect()
}

/// A track's words from the pieces sent, each piece's times moved by where it starts and its
/// labels marked with its number (each piece numbers its speakers afresh); a word only from
/// the piece that keeps its middle (`Piece::keep`), so shared sound gives each word once. A
/// piece whose words could not be timed (the engine still gives its words:
/// docs/salm/README.md) keeps them as one word at its start, never dropped.
fn track_words(pieces: &[Piece], out: &Path) -> Result<Vec<Word>, String> {
    let mut words = Vec::new();
    for (n, Piece { file, start, end, keep }) in pieces.iter().enumerate() {
        let (start, end) = (*start, *end);
        let kept = |w: &Word| (keep.0..keep.1).contains(&((w.start + w.end) / 2.0));
        let found = json(&out.join(Path::new(file).with_extension("json")))?;
        let timed = read_words(&found);
        let said = found["text"].as_str().unwrap_or_default().trim();
        if timed.is_empty() && !said.is_empty() {
            words.push(Word { text: said.to_string(), start, end, who: None });
        }
        words.extend(timed.into_iter().map(|w| Word { start: w.start + start, end: w.end + start, who: w.who.map(|(_, l)| (n, l)), ..w }).filter(|w| kept(w)));
    }
    Ok(words)
}

/// The stretches of a track (`pcm`: 16 kHz, one channel, 16 bits) that go to the big model,
/// in order: the voice model's talk (`segments`) with `PAD` each side; talk within `JOIN` of a
/// piece added to it while it stays within `PIECE`, else starting the next where it ends; a
/// longer stretch cut at its quietest spot in a piece's last third, most likely between two
/// words. Nothing else is sent: the model makes words up from noise, and long stretches of it
/// make it skip talk.
fn pieces(segments: &[(f64, f64, u64)], pcm: &[u8]) -> Vec<(f64, f64)> {
    let length = pcm.len() as f64 / 32000.0;
    let mut spans: Vec<(f64, f64)> = segments.iter().map(|&(s, e, _)| ((s - PAD).max(0.0), (e + PAD).min(length))).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (s, e) in spans {
        let mut from = s;
        if let Some(last) = out.last_mut() {
            if e <= last.1 {
                continue;
            }
            if s - last.1 <= JOIN {
                if e - last.0 <= PIECE {
                    last.1 = e;
                    continue;
                }
                from = last.1;
            }
        }
        while e - from > PIECE {
            let cut = quietest(pcm, from + PIECE * 2.0 / 3.0, from + PIECE);
            out.push((from, cut));
            from = cut;
        }
        out.push((from, e));
    }
    out
}

/// The middle of the quietest tenth of a second of `pcm` between `from` and `to` seconds
/// (looked at every twentieth): inside one voice's talk the voice model hears no gap, but the
/// sound dips between words.
fn quietest(pcm: &[u8], from: f64, to: f64) -> f64 {
    let energy = |at: usize| pcm.get(at * 2..(at + 1600) * 2).map_or(f64::MAX, |w| w.as_chunks::<2>().0.iter().map(|&b| f64::from(i16::from_le_bytes(b)).powi(2)).sum::<f64>());
    let (first, last) = ((from * 16000.0) as usize, ((to - 0.1) * 16000.0) as usize);
    (first..=last).step_by(800).min_by(|&a, &b| energy(a).total_cmp(&energy(b))).map_or(to, |at| (at + 800) as f64 / 16000.0)
}

/// The sound of a WAV ffmpeg wrote: its "data" chunk.
fn samples(wav: &[u8]) -> Option<&[u8]> {
    let mut at = 12;
    while let Some(head) = wav.get(at..at + 8) {
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if &head[..4] == b"data" {
            return wav.get(at + 8..).map(|d| &d[..d.len().min(size)]);
        }
        at += 8 + size + size % 2;
    }
    None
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
    /// The big model's speaker label: its piece and its number there.
    who: Option<(usize, u64)>,
}

/// A run of one voice's words with no long pause.
#[derive(Debug, PartialEq)]
struct Turn {
    voice: String,
    start: f64,
    end: f64,
    text: String,
}

/// `transcribe --format json`'s words: `{"words": [{"word", "start", "end", "speaker"}]}`,
/// seconds, the speaker (with `--diarize`) numbered from 1.
fn read_words(v: &Value) -> Vec<Word> {
    let list = v["words"].as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter().filter_map(|w| Some(Word { text: w["word"].as_str()?.to_string(), start: w["start"].as_f64()?, end: w["end"].as_f64()?, who: w["speaker"].as_u64().map(|l| (0, l)) })).collect()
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

/// A voice the voice model hears for less than this in the whole recording (seconds) is a
/// stray (a cough, a sound it took for a person), never a voice of its own: on his clip two
/// held 1.5 and 2.4 s. With 30 s pieces a one-word label in a stray's turn made a voice of
/// it (2026-12-05). A fixed time, not a share of the talk (his pick 2026-12-06): a share
/// grows with the recording, and 2% of a 40-minute match would drop a quiet friend.
const STRAY: f64 = 5.0;

/// Each Discord word with its voice, "Voice 1", "Voice 2"... in the order they first speak
/// (the voice model's own numbers skip a voice that said no word). Who said a word is the
/// big model's label: it splits two friends talking at once, where timing each word against
/// the voice model's turns gave both to one (his find 2026-12-05, "lines get mixed"). Each
/// label is tied to the voice model's voice most of its words' times fall in, so a friend
/// keeps one number across pieces; a word with no label goes by its own time. Tried on the
/// test set (2026-12-05): the voice model deciding wherever it hears one voice put more words
/// on a wrong voice (EN2001e 7.9% against 7.0%). Where the labels lump two people talking at
/// once, `untangle` parts them. Also gives when each voice talks.
fn name_voices(words: Vec<Word>, segments: &[(f64, f64, u64)]) -> (Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>) {
    let mut held: HashMap<u64, f64> = HashMap::new();
    for &(s, e, n) in segments {
        *held.entry(n).or_default() += e - s;
    }
    let segments: Vec<(f64, f64, u64)> = segments.iter().copied().filter(|&(_, _, n)| held[&n] >= STRAY).collect();
    let segments = segments.as_slice();
    let mut votes: HashMap<(usize, u64), HashMap<u64, usize>> = HashMap::new();
    for w in &words {
        if let (Some(who), Some(n)) = (w.who, speaker_of(w, segments)) {
            *votes.entry(who).or_default().entry(n).or_default() += 1;
        }
    }
    // Most votes; a tie to the lower number, so a run reads the same each time.
    let tied: HashMap<(usize, u64), u64> = votes.into_iter().filter_map(|(who, v)| v.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(n, _)| (who, n))).collect();
    let mut whose: Vec<Option<u64>> = words.iter().map(|w| w.who.and_then(|who| tied.get(&who).copied()).or_else(|| speaker_of(w, segments))).collect();
    untangle(&words, &mut whose, segments);
    let mut names: HashMap<u64, String> = HashMap::new();
    let named = words
        .into_iter()
        .zip(whose)
        .map(|(w, who)| {
            let voice = match who {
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

/// One person never says two words at once: where one voice (`whose`, the voice model's
/// numbers) has words said at once (`together`), the big model's labels lumped two people
/// (his clip at 04:16: one friend's "Where the fuck is the teleporter?" woven into another's
/// reading, all on the reader's voice). Its words are strung into chains, each word after
/// the one it follows with no overlap; a word said at once with every chain still going
/// starts one beside them. Of two such chains one goes to the other voice the voice model
/// hears over them only on proof: that chain lies more in that voice's talk with no one
/// over it than in its own voice's, and the other chain the reverse (two people rarely start
/// and stop at one instant, and the voice model hears each alone at those ends). One
/// person's words at once (the big model's times wobble, or it writes a word twice) are
/// more common than two people's: on Scribe's test set (2026-12-06) 36 knots against 15,
/// none of the 36 moved and both chains moved were right.
fn untangle(words: &[Word], whose: &mut [Option<u64>], segments: &[(f64, f64, u64)]) {
    let mut talk: HashMap<u64, Vec<(f64, f64)>> = HashMap::new();
    for &(s, e, n) in segments {
        talk.entry(n).or_default().push((s, e));
    }
    let lone: HashMap<u64, Vec<(f64, f64)>> = talk.keys().map(|&n| (n, alone(&talk[&n], &segments.iter().filter(|s| s.2 != n).map(|&(s, e, _)| (s, e)).collect::<Vec<_>>()))).collect();
    let span = |i: usize| (words[i].start, words[i].end);
    // Seconds of `at` inside `spans`.
    let held = |spans: &[(f64, f64)], at: (f64, f64)| spans.iter().map(|&(s, e)| (at.1.min(e) - at.0.max(s)).max(0.0)).sum::<f64>();
    let alone_in = |chain: &[usize], n: u64| chain.iter().map(|&i| held(lone.get(&n).map_or(&[][..], Vec::as_slice), span(i))).sum::<f64>();
    let mut voices: Vec<u64> = whose.iter().flatten().copied().collect();
    voices.sort_unstable();
    voices.dedup();
    for v in voices {
        let mut mine: Vec<usize> = (0..words.len()).filter(|&i| whose[i] == Some(v)).collect();
        mine.sort_by(|&a, &b| span(a).0.total_cmp(&span(b).0).then(span(a).1.total_cmp(&span(b).1)));
        let mut chains: Vec<Vec<usize>> = Vec::new();
        let mut knots: Vec<(usize, usize)> = Vec::new();
        for i in mine {
            let (s, e) = span(i);
            let last = |c: &[usize]| span(c[c.len() - 1]);
            // The chain it follows: of those it is not said at once with, within `PAUSE`, one
            // that ended by its start (the latest), else the one it overlaps least. A bit of
            // slack for the pieces' start times added to the engine's.
            let rank = |c: usize| {
                let end = last(&chains[c]).1;
                if end <= s + 1e-6 { (1, end) } else { (0, -end) }
            };
            let fits = (0..chains.len()).filter(|&c| !together(last(&chains[c]), (s, e)) && s - last(&chains[c]).1 <= PAUSE);
            match fits.max_by(|&a, &b| rank(a).0.cmp(&rank(b).0).then(rank(a).1.total_cmp(&rank(b).1))) {
                Some(c) => chains[c].push(i),
                None => {
                    knots.extend((0..chains.len()).filter(|&c| together(last(&chains[c]), (s, e))).map(|c| (c, chains.len())));
                    chains.push(vec![i]);
                }
            }
        }
        for (a, b) in knots {
            let (one, two) = (&chains[a], &chains[b]);
            let both = (span(two[0]).0, span(one[one.len() - 1]).1.min(span(two[two.len() - 1]).1));
            // The voice heard most over both, a tie to the lower number.
            let Some((_, other)) = talk.iter().filter(|(n, _)| **n != v).map(|(n, t)| (held(t, both), *n)).filter(|h| h.0 > 0.0).max_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1))) else { continue };
            if let Some(go) = [(one, two), (two, one)].into_iter().find(|(go, stay)| alone_in(go, other) > alone_in(go, v) && alone_in(stay, v) > alone_in(stay, other)).map(|(go, _)| go) {
                for &i in go {
                    whose[i] = Some(other);
                }
            }
        }
    }
}

/// Words to turns, in time order. Voices taking turns close each other's lines; two voices
/// talking at once each keep their own line, not a word-by-word weave (his finds
/// 2026-12-05: a weave, then a reply glued onto the line before the question); a voice's
/// pause past `PAUSE` closes its own. At once: the voice model hears both (`talk`) at that
/// word, or the word shares its time with one of the other voice's (`together`): the voice
/// model can miss a voice under another (his clip at 02:52, his find 2026-12-05: 1.7 s of a
/// friend's talk heard as the other's alone wove both sentences a word a line), where the
/// big model gives both voices' words the same times.
fn turns(mut words: Vec<(Word, String)>, talk: &HashMap<String, Vec<(f64, f64)>>) -> Vec<Turn> {
    words.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    let talking = |voice: &str, t: f64| talk.get(voice).is_some_and(|spans| spans.iter().any(|&(s, e)| s <= t && t <= e));
    // Each voice's words' times, in order of their starts.
    let mut said: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
    for (w, voice) in &words {
        said.entry(voice.clone()).or_default().push((w.start, w.end));
    }
    // A word is never longer than a piece (an untimed piece's words are kept as one).
    let over = |voice: &str, w: &Word| said.get(voice).is_some_and(|spans| spans[..spans.partition_point(|s| s.0 < w.end)].iter().rev().take_while(|s| s.0 > w.start - PIECE).any(|&s| together(s, (w.start, w.end))));
    let mut out: Vec<Turn> = Vec::new();
    // Each voice's open turn (its place in `out`) and where its last word ended.
    let mut open: HashMap<String, (usize, f64)> = HashMap::new();
    for (w, voice) in words {
        let mid = (w.start + w.end) / 2.0;
        open.retain(|other, _| *other == voice || talking(other, mid) && talking(&voice, mid) || over(other, &w));
        match open.get_mut(&voice) {
            Some((i, end)) if w.start - *end <= PAUSE => {
                out[*i].text.push(' ');
                out[*i].text.push_str(&w.text);
                out[*i].end = out[*i].end.max(w.end);
                *end = w.end;
            }
            _ => {
                open.insert(voice.clone(), (out.len(), w.end));
                out.push(Turn { voice, start: w.start, end: w.end, text: w.text });
            }
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// Whether two words (start, end) were said at once: they share at least half of the
/// shorter one's time. A reply's first word starting just before the question's last one
/// ends shares a sliver (his clip at 02:29: 0.01 s of a 0.03 s word), which stays a reply.
fn together(a: (f64, f64), b: (f64, f64)) -> bool {
    let both = a.1.min(b.1) - a.0.max(b.0);
    both > 0.0 && both >= 0.5 * (a.1 - a.0).min(b.1 - b.0)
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
        Word { text: text.into(), start, end, who: None }
    }

    fn said(text: &str, start: f64, label: u64) -> Word {
        Word { who: Some((0, label)), ..w(text, start, start + 0.3) }
    }

    #[test]
    fn reads_the_engines_json() {
        let words = serde_json::json!({"text": "Hi there", "words": [{"word": "Hi", "start": 1.5, "end": 1.8, "confidence": 0, "speaker": 2}, {"word": "there", "start": 1.9, "end": 2.2, "confidence": 0}]});
        assert_eq!(read_words(&words), vec![Word { who: Some((0, 2)), ..w("Hi", 1.5, 1.8) }, w("there", 1.9, 2.2)]);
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
    fn two_friends_at_once_keep_their_own_words() {
        // His clip at 04:16: the voice model's turns overlap, and timing alone gave every
        // word to one voice; the big model's labels split them. Before and after, each
        // label talks alone, which ties it to its voice.
        let segs = [(0.0, 5.0, 4), (10.0, 15.0, 2), (20.0, 23.0, 4), (21.0, 30.0, 2)];
        let mut words = vec![said("hi", 1.0, 1), said("there", 2.0, 1), said("yo", 11.0, 2)];
        words.extend([said("where", 20.5, 1), said("quick", 21.5, 2), said("is", 21.8, 1), said("brown", 22.1, 2), said("teleport", 22.4, 1), said("fox", 24.0, 2)]);
        let (named, talk) = name_voices(words, &segs);
        let got = turns(named, &talk);
        let lines: Vec<(&str, &str)> = got.iter().map(|t| (t.voice.as_str(), t.text.as_str())).collect();
        assert_eq!(lines, [("Voice 1", "hi there"), ("Voice 2", "yo"), ("Voice 1", "where is teleport"), ("Voice 2", "quick brown fox")]);
    }

    #[test]
    fn two_friends_on_one_label_are_parted() {
        // His clip at 04:16 (the big model's times; one label for every word): a friend's
        // question woven into another's reading. The voice model hears the asker (1) from
        // 256.45 and the reader (3) from 257.3, each alone at one end.
        let words = [
            ("You", 250.43, 250.61),
            ("do?", 250.61, 251.01),
            ("Where", 256.68, 257.24),
            ("the", 257.24, 257.4),
            ("fuck", 257.4, 257.8),
            ("Uh,", 257.52, 258.11),
            ("is", 257.8, 258.03),
            ("the", 258.03, 258.27),
            ("quick", 258.11, 258.35),
            ("teleporter?", 258.27, 258.94),
            ("qu", 258.35, 258.75),
            ("the", 258.75, 259.23),
            ("the", 259.23, 259.39),
            ("quick", 259.39, 259.63),
            ("brown", 259.63, 260.03),
            ("fox.", 260.03, 260.34),
            ("Why?", 269.48, 269.85),
        ];
        let words = words.iter().map(|&(t, s, e)| Word { who: Some((0, 1)), ..w(t, s, e) }).collect();
        let segs = [(242.25, 245.49, 1), (244.7, 246.66, 3), (247.93, 248.64, 1), (250.21, 251.08, 3), (256.45, 259.04, 1), (257.3, 266.31, 3), (269.25, 269.93, 3)];
        let (named, talk) = name_voices(words, &segs);
        let lines: Vec<(String, String)> = turns(named, &talk).into_iter().map(|t| (t.voice, t.text)).collect();
        let line = |v: &str, t: &str| (v.to_string(), t.to_string());
        assert_eq!(lines, [line("Voice 1", "You do?"), line("Voice 2", "Where the fuck is the teleporter?"), line("Voice 1", "Uh, quick qu the the quick brown fox."), line("Voice 1", "Why?")]);
        // One person's words said at once (a word written twice) with another voice over
        // them, but neither part heard alone: nothing moves.
        let doubled = [("it", 4.0, 4.3), ("can", 4.3, 4.6), ("be", 4.6, 4.8), ("be", 4.6, 4.85), ("a", 4.85, 5.0), ("crocodile", 5.0, 5.6)];
        let words = doubled.iter().map(|&(t, s, e)| Word { who: Some((0, 1)), ..w(t, s, e) }).collect();
        let (named, _) = name_voices(words, &[(0.0, 6.0, 4), (3.8, 5.8, 2), (10.0, 13.0, 2)]);
        assert!(named.iter().all(|(_, v)| v == "Voice 1"));
    }

    #[test]
    fn words_said_at_once_keep_two_lines_where_the_voice_model_hears_one() {
        // His clip at 02:52 (the big model's times): the voice model heard only the first
        // friend from 172.8 to 174.5, and each word closed the other's line.
        let one = [("I", 172.62, 172.70), ("don't", 173.06, 173.34), ("blame", 173.34, 173.42), ("you,", 173.42, 173.58), ("I", 173.58, 173.62), ("don't", 173.62, 173.90), ("know", 173.90, 174.22)];
        let two = [("Oh,", 172.62, 172.73), ("is", 173.18, 173.42), ("it", 173.42, 173.58), ("mid", 173.58, 173.74), ("bossing?", 173.74, 173.90), ("or", 173.90, 174.22), ("what?", 174.22, 174.90)];
        let mut words: Vec<(Word, String)> = one.iter().map(|&(t, s, e)| (w(t, s, e), "Voice 1".to_string())).collect();
        words.extend(two.iter().map(|&(t, s, e)| (w(t, s, e), "Voice 2".to_string())));
        let talk = HashMap::from([("Voice 1".to_string(), vec![(172.49, 175.26)]), ("Voice 2".to_string(), vec![(171.87, 172.83), (174.49, 178.38)])]);
        let lines: Vec<(String, String)> = turns(words, &talk).into_iter().map(|t| (t.voice, t.text)).collect();
        assert_eq!(lines, [("Voice 1".into(), "I don't blame you, I don't know".into()), ("Voice 2".into(), "Oh, is it mid bossing? or what?".into())]);
        // His clip at 02:29: a reply's first word over the last 0.01 s of his still ends his
        // line, so his next words start a line of their own.
        let words = vec![(w("it,", 150.59, 150.94), "Me".to_string()), (w("Oh,", 150.93, 150.96), "Voice 1".into()), (w("sick,", 151.41, 151.71), "Voice 1".into()), (w("yeah", 152.0, 152.3), "Me".into())];
        let lines: Vec<String> = turns(words, &HashMap::new()).into_iter().map(|t| t.text).collect();
        assert_eq!(lines, ["it,", "Oh, sick,", "yeah"]);
    }

    #[test]
    fn a_reply_closes_the_line_before_it() {
        // His clip at 02:29: "hm", a reply alone, then the first voice again: three lines.
        let segs = [(0.0, 10.0, 3), (10.0, 20.0, 4), (20.0, 30.0, 3)];
        let (named, talk) = name_voices(vec![said("hm", 2.0, 1), said("sick", 12.0, 2), said("cool", 22.0, 1)], &segs);
        let lines: Vec<String> = turns(named, &talk).iter().map(|t| format!("{} {}", t.voice, t.text)).collect();
        assert_eq!(lines, ["Voice 1 hm", "Voice 2 sick", "Voice 1 cool"]);
    }

    #[test]
    fn a_label_goes_to_its_main_voice_and_blips_win_none() {
        // A 6-second voice (9) under one word of label 1: label 1 still goes to voice 4; a
        // word with no label goes by its time.
        let segs = [(0.0, 100.0, 4), (30.0, 36.0, 9)];
        let (named, _) = name_voices(vec![said("a", 10.0, 1), said("b", 32.0, 1), said("c", 60.0, 1), w("d", 35.0, 35.3)], &segs);
        let voices: Vec<&str> = named.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(voices, ["Voice 1", "Voice 1", "Voice 1", "Voice 2"]);
    }

    #[test]
    fn a_stray_is_no_voice() {
        // Voice 7 holds 1 s of 101 s of talk: its one word goes by its label, tied to the
        // voice nearest, and no third voice is made.
        let segs = [(0.0, 50.0, 4), (50.0, 51.0, 7), (51.0, 101.0, 2)];
        let (named, talk) = name_voices(vec![said("hi", 10.0, 1), said("sure", 50.3, 2), said("ok", 60.0, 3)], &segs);
        let voices: Vec<&str> = named.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(voices, ["Voice 1", "Voice 1", "Voice 2"]);
        assert_eq!(talk.len(), 2);
        // A quiet friend: 20 s of a 40-minute match's talk (under 1%) is still a voice.
        let segs = [(0.0, 1190.0, 4), (1200.0, 1220.0, 7), (1230.0, 2400.0, 2)];
        let (named, _) = name_voices(vec![said("hi", 10.0, 1), said("gg", 1210.0, 2), said("ok", 1300.0, 3)], &segs);
        let voices: Vec<&str> = named.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(voices, ["Voice 1", "Voice 2", "Voice 3"]);
    }

    #[test]
    fn a_voices_shown_words_are_the_ones_its_clip_plays() {
        // His clip at 00:26: "Don't", then "really" 20 s later on the same line; the clip
        // stops at `CLIP`, so "really" is not shown.
        let all = vec![(w("Don't", 26.0, 26.3), "Voice 1".to_string()), (w("hi", 30.0, 30.2), "Me".into()), (w("really", 46.0, 46.4), "Voice 1".into())];
        let line = Turn { voice: "Voice 1".into(), start: 26.0, end: 46.4, text: "Don't really".into() };
        let kept: Vec<&str> = in_clip(&all, &line).iter().map(|w| w.text.as_str()).collect();
        assert_eq!(kept, ["Don't"]);
    }

    #[test]
    fn voices_are_numbered_as_they_first_speak() {
        let segs = [(0.0, 10.0, 4), (10.0, 20.0, 2), (20.0, 30.0, 4)];
        let (named, _) = name_voices(vec![w("a", 1.0, 1.5), w("b", 11.0, 11.5), w("c", 21.0, 21.5)], &segs);
        let voices: Vec<&str> = named.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(voices, ["Voice 1", "Voice 2", "Voice 1"]);
    }

    #[test]
    fn a_turn_ends_at_another_voice_or_a_pause() {
        let me = |t: &str, s: f64| (w(t, s, s + 0.3), "Me".to_string());
        let got = turns(vec![me("one", 0.0), me("two", 0.5), (w("hey", 1.0, 1.2), "Voice 1".into()), me("three", 1.5), me("four", 5.0)], &HashMap::new());
        let texts: Vec<(&str, &str)> = got.iter().map(|t| (t.voice.as_str(), t.text.as_str())).collect();
        assert_eq!(texts, [("Me", "one two"), ("Voice 1", "hey"), ("Me", "three"), ("Me", "four")]);
        assert_eq!(got[3].start, 5.0);
    }

    #[test]
    fn only_talk_is_sent_in_pieces_of_at_most_thirty_seconds() {
        // 100 s of sound, loud but for a dip at 50.0-50.1 s.
        let mut pcm: Vec<u8> = (0..1_600_000).flat_map(|i| i16::to_le_bytes(if i % 2 == 0 { 9000 } else { -9000 })).collect();
        pcm[50 * 32000..50 * 32000 + 3200].fill(0);
        assert!(pieces(&[], &pcm).is_empty());
        // Padded, and talk a second apart joined; five seconds apart kept apart.
        assert_eq!(pieces(&[(10.0, 12.0, 1), (13.0, 14.0, 2), (19.0, 20.0, 1)], &pcm), vec![(9.75, 14.25), (18.75, 20.25)]);
        // Joining would pass 30 s: the next piece starts where the last ends.
        assert_eq!(pieces(&[(0.0, 20.0, 1), (21.0, 35.0, 2)], &pcm), vec![(0.0, 20.25), (20.25, 35.25)]);
        // One voice talking 75 s: cut at the dip (its middle, 50.05 s); with none, at the
        // first of the quietest spots in the last third.
        assert_eq!(pieces(&[(25.0, 99.0, 1)], &pcm), vec![(24.75, 50.05), (50.05, 70.1), (70.1, 99.25)]);
    }

    #[test]
    fn pieces_cut_inside_talk_share_its_sound() {
        // 0-30 and 30-55 met at a cut inside talk; 60-70 stands alone.
        let got = overlapped(&[(0.0, 30.0), (30.0, 55.0), (60.0, 70.0)]);
        let (lo, hi) = (f64::NEG_INFINITY, f64::INFINITY);
        assert_eq!(got, vec![((0.0, 32.0), (lo, 30.0)), ((28.0, 55.0), (30.0, hi)), ((60.0, 70.0), (lo, hi))]);
        // A neighbour shorter than the overlap lends only what it has.
        assert_eq!(overlapped(&[(0.0, 1.0), (1.0, 20.0)])[1].0, (0.0, 20.0));
    }

    #[test]
    fn the_sound_is_found_after_any_other_chunk() {
        let mut wav = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0".to_vec();
        wav.extend(b"data\x04\0\0\0\x01\x02\x03\x04junk");
        assert_eq!(samples(&wav), Some(&[1u8, 2, 3, 4][..]));
        assert_eq!(samples(b"RIFF\0\0\0\0WAVE"), None);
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
        let all = f64::NEG_INFINITY..f64::INFINITY;
        let piece = |n: usize, start, end| Piece { file: format!("mic-00{n}.wav"), start, end, keep: (all.start, all.end) };
        let got = track_words(&[piece(0, 0.0, 600.512), piece(1, 600.512, 700.0), piece(2, 700.0, 710.0)], &dir).unwrap();
        let labelled = |t, s, e, n| Word { who: Some((n, 1)), ..w(t, s, e) };
        assert_eq!(got, vec![labelled("a", 1.0, 1.5, 0), labelled("b", 602.512, 603.012, 1), w("c d", 700.0, 710.0)]);
        // Two pieces sharing 26-34 s around a cut at 30 s: "both" (29.0-29.5, 3.0 s into the
        // second) is heard by each and kept once, from the first.
        mp_save::save(dir.join("d-000.json"), one("both", 29.0)).unwrap();
        mp_save::save(dir.join("d-001.json"), one("both", 3.0)).unwrap();
        let shared = [Piece { file: "d-000.wav".into(), start: 0.0, end: 34.0, keep: (all.start, 30.0) }, Piece { file: "d-001.wav".into(), start: 26.0, end: 50.0, keep: (30.0, all.end) }];
        let got = track_words(&shared, &dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, vec![labelled("both", 29.0, 29.5, 0)]);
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
        let asked = read(&["ask", "r.mkv", "--instructions", "Recap.md"]).unwrap();
        assert_eq!(asked.claude(), Some(Ask { instructions: "Recap.md".into(), model: "claude-opus-5-5".into() }));
        let sonnet = read(&["run", "r.mkv", "--instructions", "i.md", "--model", "claude-sonnet-5-5"]).unwrap();
        assert_eq!(sonnet.claude().unwrap().model, "claude-sonnet-5-5");
        assert_eq!(read(&["run", "r.mkv"]).unwrap().claude(), None);
        for bad in [&["run"][..], &["go", "r.mkv"], &["run", "r.mkv", "--to"], &["run", "r.mkv", "--what", "x"], &["ask", "r.mkv"], &["ask", "r.mkv", "--instructions", "i.md", "--group", "g.md"]] {
            assert_eq!(read(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn claude_is_asked_with_the_names_and_the_words_alone() {
        let page = "---\ncreated: x\ngroup: \"Team\"\n---\n\n**[00:01] Me:** Push mid.\n";
        let names = ["Malthaiel".to_string(), "Rook".into(), "Ivy".into()];
        assert_eq!(prompt(&names, page), "The people talking: Malthaiel (the recording's own mic), Rook, Ivy.\n\nThe recording's words, a line a turn, timed from its start:\n\n**[00:01] Me:** Push mid.");
        assert!(prompt(&[], page).starts_with("The recording's words"));
    }

    #[test]
    fn claudes_reply_or_its_error() {
        let ok = std::process::ExitStatus::default();
        assert_eq!(reply(br#"{"is_error": false, "result": " Recap. "}"#, "", ok), Ok("Recap.".into()));
        assert_eq!(reply(br#"{"is_error": true, "result": "Not signed in"}"#, "", ok), Err("Claude: Not signed in".into()));
        assert_eq!(reply(br#"{"is_error": false, "result": ""}"#, "", ok), Err("Claude gave an empty answer".into()));
        assert_eq!(reply(b"", "", ok), Err("claude gave no answer".into()));
    }

    #[test]
    fn a_new_answer_never_writes_over_an_old_one() {
        let folder = std::env::temp_dir().join(format!("mp-scribe-free-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(free(&folder, "R - Recap"), folder.join("R - Recap.md"));
        mp_save::save(folder.join("R - Recap.md"), "").unwrap();
        assert_eq!(free(&folder, "R - Recap"), folder.join("R - Recap 2.md"));
        fs::remove_dir_all(&folder).unwrap();
    }
}
