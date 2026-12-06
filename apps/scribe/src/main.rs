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

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use mp_job::scribe::{self, Job};
use mp_job::xdg;
use serde_json::Value;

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

const USAGE: &str = "usage: mp-scribe run <recording> [--to <folder>] [--group <page>] [--detail <file>]";

fn main() {
    let list: Vec<String> = std::env::args().skip(1).collect();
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
        Ok(page) => {
            println!("{}", page.display());
            report.put(&Job::Done(page));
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

/// Writes the words page and gives its path. `detail`, the test set's (`score.py`): each
/// word with its time and voice, and when each voice talks, as JSON.
fn run_job(args: &Args, report: &Report) -> Result<PathBuf, String> {
    let recording = args.recording.as_path();
    let stem = recording.file_stem().ok_or_else(|| format!("{}: not a file", recording.display()))?.to_string_lossy();
    // The group: its page's name, and its first name the mic's voice.
    let group = match &args.group {
        Some(page) => {
            let text = fs::read_to_string(page).map_err(|e| format!("group {}: {e}", page.display()))?;
            Some((page.file_stem().unwrap_or_default().to_string_lossy().into_owned(), mp_job::entries(&text).into_iter().next()))
        }
        None => None,
    };
    let me = group.as_ref().and_then(|g| g.1.as_deref()).unwrap_or("Me");
    let work = xdg("XDG_CACHE_HOME", ".cache").join("mp-scribe").join(&*stem);
    let found = words(recording, &work, me, report);
    let _ = fs::remove_dir_all(&work);
    let (all, talk) = found?;
    if let Some(file) = &args.detail {
        let list: Vec<Value> = all.iter().map(|(w, voice)| serde_json::json!({"word": w.text, "start": w.start, "end": w.end, "voice": voice})).collect();
        mp_save::save(file, serde_json::json!({"words": list, "talk": talk}).to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let folder = args.to.as_deref().or(recording.parent()).unwrap_or(Path::new("."));
    let page = folder.join(format!("{stem} - Words.md"));
    mp_save::save(&page, page_text(recording, group.as_ref().map(|g| g.0.as_str()), &turns(all), &mp_time::now())).map_err(|e| format!("{}: {e}", page.display()))?;
    Ok(page)
}

/// Every word of both tracks with its voice (`me` the mic's), and when each voice talks (the
/// voice model's).
fn words(recording: &Path, work: &Path, me: &str, report: &Report) -> Result<(Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>), String> {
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
    // Whatever the voice model hears on the mic track is him.
    talk.insert(me.to_string(), segments("mic")?.iter().map(|&(s, e, _)| (s, e)).collect());
    all.extend(track_words(&mic, &out)?.into_iter().map(|w| (w, me.to_string())));
    Ok((all, talk))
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
            }
            _ => out.push(Turn { voice, start: w.start, text: w.text }),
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
        let page = page_text(Path::new("/r/A \"b\": c.mkv"), None, &[Turn { voice: "Me".into(), start: 3.0, text: "Hi.".into() }], &at);
        assert_eq!(page, "---\ncreated: 2026-12-05T19:31\nrecording: \"/r/A \\\"b\\\": c.mkv\"\n---\n\n**[00:03] Me:** Hi.\n");
        let page = page_text(Path::new("/r/c.mkv"), Some("Team"), &[], &at);
        assert_eq!(page, "---\ncreated: 2026-12-05T19:31\nrecording: \"/r/c.mkv\"\ngroup: \"Team\"\n---\n");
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
