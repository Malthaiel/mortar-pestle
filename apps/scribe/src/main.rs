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
    mp_save::save(&page, page_text(recording, group.as_ref().map(|g| g.0.as_str()), &turns(all, &talk), &mp_time::now())).map_err(|e| format!("{}: {e}", page.display()))?;
    Ok(page)
}

/// Every word of both tracks with its voice (`me` the mic's), and when each voice talks (the
/// voice model's).
fn words(recording: &Path, work: &Path, me: &str, report: &Report) -> Result<(Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>), String> {
    let (full, wav) = (work.join("full"), work.join("wav"));
    for dir in [&full, &wav] {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut pull = Command::new("ffmpeg");
    pull.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(recording);
    for (n, track) in TRACKS.iter().enumerate() {
        pull.args(["-map", &format!("0:a:{n}"), "-ac", "1", "-ar", "16000"]).arg(full.join(format!("{track}.wav")));
    }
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
        // 16 kHz, one channel, 16 bits: 32000 bytes a second.
        let length = pcm.len() as f64 / 32000.0;
        let talk = pieces(&segments, pcm);
        // A cut at each piece's start and end: talk and the stretches between take turns.
        let mut at: Vec<f64> = talk.iter().flat_map(|&(s, e)| [s, e]).filter(|&t| t > 0.0 && t < length).collect();
        at.dedup();
        let list = work.join(format!("{track}.csv"));
        let mut cut = Command::new("ffmpeg");
        cut.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(&whole).args(["-f", "segment", "-c", "copy", "-segment_list_type", "csv", "-segment_list"]).arg(&list);
        // With no cut times ffmpeg's cutter makes a piece every 2 s (its `segment_time`
        // default): one piece longer than the track instead. Both at once it refuses.
        match at.iter().map(|c| format!("{c:.3}")).collect::<Vec<_>>().join(",") {
            none if none.is_empty() => cut.args(["-segment_time", &format!("{}", length.ceil() + 1.0)]),
            times => cut.args(["-segment_times", &times]),
        };
        exec("ffmpeg", cut.arg(wav.join(format!("{track}-%03d.wav"))))?;
        let made = read_list(&list)?;
        if made.len() != at.len() + 1 {
            return Err(format!("ffmpeg cut the {track} track into {} pieces, not {}", made.len(), at.len() + 1));
        }
        let (sent, between): (Vec<_>, Vec<_>) = made.into_iter().partition(|(_, s, e)| talk.iter().any(|&(a, b)| a <= (s + e) / 2.0 && (s + e) / 2.0 <= b));
        for (file, _, _) in between {
            fs::remove_file(wav.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        }
        spoken.push((segments, sent));
    }
    // One load of the big model for every piece of both tracks (none when no one talks).
    let out = work.join("words");
    let of = spoken.iter().map(|(_, sent)| sent.len()).sum();
    if of > 0 {
        report.step("Loading the Model", 0, of);
        transcribe(nemo().arg("transcribe").arg(&wav).args(["--model", MODEL, "--format", "json", "--word-times", "--diarize", "--force", "--output-dir"]).arg(&out).args(SETTINGS).args(["--instruction", INSTRUCTION]), &out, of, report)?;
    }
    let [(mic_voices, mic_list), (discord_voices, discord_list)] = <[_; 2]>::try_from(spoken).map_err(|_| "two tracks")?;
    let (mut all, mut talk) = name_voices(track_words(&discord_list, &out)?, &discord_voices);
    // Whatever the voice model hears on the mic track is him.
    talk.insert(me.to_string(), mic_voices.iter().map(|&(s, e, _)| (s, e)).collect());
    all.extend(track_words(&mic_list, &out)?.into_iter().map(|w| (w, me.to_string())));
    Ok((all, talk))
}

/// ffmpeg's piece list, `mic-001.wav,600.512000,1201.024000` a line: each piece's file,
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

/// A track's words from the pieces sent, each piece's times moved by where it starts and its
/// labels marked with its number (each piece numbers its speakers afresh). A piece whose words
/// could not be timed (the engine still gives its words: docs/salm/README.md) keeps them as
/// one word at its start, never dropped.
fn track_words(pieces: &[(String, f64, f64)], out: &Path) -> Result<Vec<Word>, String> {
    let mut words = Vec::new();
    for (n, (file, start, end)) in pieces.iter().enumerate() {
        let (start, end) = (*start, *end);
        let found = json(&out.join(Path::new(file).with_extension("json")))?;
        let timed = read_words(&found);
        let said = found["text"].as_str().unwrap_or_default().trim();
        if timed.is_empty() && !said.is_empty() {
            words.push(Word { text: said.to_string(), start, end, who: None });
        }
        words.extend(timed.into_iter().map(|w| Word { start: w.start + start, end: w.end + start, who: w.who.map(|(_, l)| (n, l)), ..w }));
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

/// A voice the voice model hears for less than this share of a track's talk is a stray (a
/// cough, a sound it took for a person), never a voice of its own: on his clip two held 0.5%
/// and 0.8%, where every real voice in the test set held 5% or more. With 30 s pieces a
/// one-word label in a stray's turn made a voice of it (2026-12-05).
const STRAY: f64 = 0.02;

/// Each Discord word with its voice, "Voice 1", "Voice 2"... in the order they first speak
/// (the voice model's own numbers skip a voice that said no word). Who said a word is the
/// big model's label: it splits two friends talking at once, where timing each word against
/// the voice model's turns gave both to one (his find 2026-12-05, "lines get mixed"). Each
/// label is tied to the voice model's voice most of its words' times fall in, so a friend
/// keeps one number across pieces; a word with no label goes by its own time. Tried on the
/// test set (2026-12-05): the voice model deciding wherever it hears one voice put more words
/// on a wrong voice (EN2001e 7.9% against 7.0%). Also gives when each voice talks.
fn name_voices(words: Vec<Word>, segments: &[(f64, f64, u64)]) -> (Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>) {
    let mut held: HashMap<u64, f64> = HashMap::new();
    for &(s, e, n) in segments {
        *held.entry(n).or_default() += e - s;
    }
    let all: f64 = held.values().sum();
    let segments: Vec<(f64, f64, u64)> = segments.iter().copied().filter(|&(_, _, n)| held[&n] >= STRAY * all).collect();
    let segments = segments.as_slice();
    let mut votes: HashMap<(usize, u64), HashMap<u64, usize>> = HashMap::new();
    for w in &words {
        if let (Some(who), Some(n)) = (w.who, speaker_of(w, segments)) {
            *votes.entry(who).or_default().entry(n).or_default() += 1;
        }
    }
    // Most votes; a tie to the lower number, so a run reads the same each time.
    let tied: HashMap<(usize, u64), u64> = votes.into_iter().filter_map(|(who, v)| v.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(n, _)| (who, n))).collect();
    let mut names: HashMap<u64, String> = HashMap::new();
    let named = words
        .into_iter()
        .map(|w| {
            let who = w.who.and_then(|who| tied.get(&who).copied()).or_else(|| speaker_of(&w, segments));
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
                *end = w.end;
            }
            _ => {
                open.insert(voice.clone(), (out.len(), w.end));
                out.push(Turn { voice, start: w.start, text: w.text });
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
        let segs = [(0.0, 1.0, 3), (1.0, 2.0, 4), (2.0, 3.0, 3)];
        let (named, talk) = name_voices(vec![said("hm", 0.2, 1), said("sick", 1.2, 2), said("cool", 2.2, 1)], &segs);
        let lines: Vec<String> = turns(named, &talk).iter().map(|t| format!("{} {}", t.voice, t.text)).collect();
        assert_eq!(lines, ["Voice 1 hm", "Voice 2 sick", "Voice 1 cool"]);
    }

    #[test]
    fn a_label_goes_to_its_main_voice_and_blips_win_none() {
        // A 1-second blip (voice 9) under one word of label 1: label 1 still goes to voice 4.
        let segs = [(0.0, 10.0, 4), (3.0, 4.0, 9)];
        let (named, _) = name_voices(vec![said("a", 1.0, 1), said("b", 3.2, 1), said("c", 6.0, 1), w("d", 3.5, 3.8)], &segs);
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
    }

    #[test]
    fn voices_are_numbered_as_they_first_speak() {
        let segs = [(0.0, 1.0, 4), (1.0, 2.0, 2), (2.0, 3.0, 4)];
        let (named, _) = name_voices(vec![w("a", 0.1, 0.5), w("b", 1.1, 1.5), w("c", 2.1, 2.5)], &segs);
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
        mp_save::save(dir.join("mic.csv"), "mic-000.wav,0.000000,600.512000\nmic-001.wav,600.512000,700.000000\nmic-002.wav,700.000000,710.000000\n").unwrap();
        let got = track_words(&read_list(&dir.join("mic.csv")).unwrap(), &dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let labelled = |t, s, e, n| Word { who: Some((n, 1)), ..w(t, s, e) };
        assert_eq!(got, vec![labelled("a", 1.0, 1.5, 0), labelled("b", 602.512, 603.012, 1), w("c d", 700.0, 710.0)]);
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
