//! mp-scribe: Scribe's job runner (Scribe plan). `mp-scribe run <recording>` turns a Scribe
//! recording (three sound tracks: his mic, Discord, everything but Discord) into a words
//! page beside it, `<recording> - Words.md`: one line per turn, timed from the recording's
//! start, its voice named: "Me" for the mic, and Discord's voices "Voice 1", "Voice 2"...
//! in the order they first speak (plan step 4 puts names on them). The game track is never
//! turned into words.
//!
//! The work is NVIDIA's NeMo-Speech.cpp command line (`nemo/fetch.sh`), run as a child and
//! its JSON read back: ffmpeg first pulls the mic and Discord tracks out as 16 kHz WAVs (the
//! only sound it reads) into `$XDG_CACHE_HOME/mp-scribe/<recording>/`, removed after; its
//! own voice model then hears each whole track once (`diarize`); ffmpeg cuts each track
//! into pieces of at most 10 minutes at quiet spots; the words of every piece, each with
//! the big model's own speaker label, come in one more run that loads it once (`name_voices`
//! ties those labels to the voice model's voices). Its models live in
//! `$XDG_DATA_HOME/mp-scribe` (`NEMO_SPEECH_MODEL_DIR`); a missing one it downloads itself,
//! checked against its pinned size and SHA-256.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
/// The longest piece of sound the model gets at once, in seconds. A 9.8 min track came
/// back whole; a 59 min one lost 4 words in 5, and its word times ran out of card memory
/// (measured 2026-12-05). Every piece goes through one load, so more pieces cost no wait.
const PIECE: f64 = 600.0;
/// The recording's sound tracks, in order, that become words: the mic, then Discord (the
/// third, everything but Discord, never does).
const TRACKS: [&str; 2] = ["mic", "discord"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.as_slice() {
        [run, recording] if run == "run" => run_job(Path::new(recording)),
        _ => Err("usage: mp-scribe run <recording>".into()),
    };
    match done {
        Ok(page) => println!("{}", page.display()),
        Err(e) => {
            eprintln!("mp-scribe: {e}");
            std::process::exit(1);
        }
    }
}

fn xdg(var: &str, default: &str) -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(default);
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(home)
}

/// Writes the words page for `recording` and gives its path.
fn run_job(recording: &Path) -> Result<PathBuf, String> {
    let stem = recording.file_stem().ok_or_else(|| format!("{}: not a file", recording.display()))?.to_string_lossy();
    let work = xdg("XDG_CACHE_HOME", ".cache").join("mp-scribe").join(&*stem);
    let turns = words(recording, &work);
    let _ = fs::remove_dir_all(&work);
    let page = recording.with_file_name(format!("{stem} - Words.md"));
    mp_save::save(&page, page_text(recording, &turns?, &mp_time::now())).map_err(|e| format!("{}: {e}", page.display()))?;
    Ok(page)
}

/// Every turn of both tracks, in time order.
fn words(recording: &Path, work: &Path) -> Result<Vec<Turn>, String> {
    let (full, wav) = (work.join("full"), work.join("wav"));
    for dir in [&full, &wav] {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut pull = Command::new("ffmpeg");
    pull.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(recording);
    for (n, track) in TRACKS.iter().enumerate() {
        pull.args(["-map", &format!("0:a:{n}"), "-ac", "1", "-ar", "16000"]).arg(full.join(format!("{track}.wav")));
    }
    exec("ffmpeg", &mut pull)?;
    // The voice model hears each whole track: Discord's voices keep one number all through,
    // and the mic's quiet spots are found too, where its pieces are cut.
    let voices = work.join("voices");
    exec("nemo-speech diarize", nemo().arg("diarize").arg(&full).args(["--format", "json", "--force", "--output-dir"]).arg(&voices))?;
    let mut spoken = Vec::new();
    for track in TRACKS {
        let segments = read_segments(&json(&voices.join(format!("{track}.json")))?);
        let whole = full.join(format!("{track}.wav"));
        // 16 kHz, one channel, 16 bits: 32000 bytes a second (its 78-byte header is 2 ms).
        let length = fs::metadata(&whole).map_err(|e| format!("{}: {e}", whole.display()))?.len() as f64 / 32000.0;
        let list = work.join(format!("{track}.csv"));
        let mut cut = Command::new("ffmpeg");
        cut.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(&whole).args(["-f", "segment", "-c", "copy", "-segment_list_type", "csv", "-segment_list"]).arg(&list);
        let at = cuts(&segments, length);
        // With no cut times ffmpeg's cutter makes a piece every 2 s (its `segment_time`
        // default): one piece longer than the track instead. Both at once it refuses.
        match at.iter().map(|c| format!("{c:.3}")).collect::<Vec<_>>().join(",") {
            none if none.is_empty() => cut.args(["-segment_time", &format!("{}", length.ceil() + 1.0)]),
            times => cut.args(["-segment_times", &times]),
        };
        exec("ffmpeg", cut.arg(wav.join(format!("{track}-%03d.wav"))))?;
        let made = fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?.lines().filter(|l| !l.trim().is_empty()).count();
        if made != at.len() + 1 {
            return Err(format!("ffmpeg cut the {track} track into {made} pieces, not {}", at.len() + 1));
        }
        spoken.push((segments, list));
    }
    // One load of the big model for every piece of both tracks.
    let out = work.join("words");
    exec("nemo-speech transcribe", nemo().arg("transcribe").arg(&wav).args(["--model", MODEL, "--format", "json", "--word-times", "--diarize", "--force", "--output-dir"]).arg(&out).args(SETTINGS).args(["--instruction", INSTRUCTION]))?;
    let [(mic_voices, mic_list), (discord_voices, discord_list)] = <[_; 2]>::try_from(spoken).map_err(|_| "two tracks")?;
    let (mut all, mut talk) = name_voices(track_words(&discord_list, &out)?, &discord_voices);
    // Whatever the voice model hears on the mic track is him.
    talk.insert("Me".to_string(), mic_voices.iter().map(|&(s, e, _)| (s, e)).collect());
    all.extend(track_words(&mic_list, &out)?.into_iter().map(|w| (w, "Me".to_string())));
    Ok(turns(all, &talk))
}

/// A track's words from its pieces, each piece's times moved by where it starts and its
/// labels marked with its number (each piece numbers its speakers afresh). `list` is
/// ffmpeg's piece list: `mic-001.wav,600.512000,1201.024000` a line. A piece whose words
/// could not be timed (the engine still gives its words: docs/salm/README.md) keeps them as
/// one word at its start, never dropped.
fn track_words(list: &Path, out: &Path) -> Result<Vec<Word>, String> {
    let text = fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    let mut words = Vec::new();
    for (n, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let mut cells = line.split(',');
        let (Some(file), Some(Ok(start)), Some(Ok(end))) = (cells.next(), cells.next().map(str::parse::<f64>), cells.next().map(str::parse::<f64>)) else {
            return Err(format!("{}: {line}: not a piece", list.display()));
        };
        let piece = Path::new(file).with_extension("json");
        let found = json(&out.join(piece.file_name().unwrap_or_default()))?;
        let timed = read_words(&found);
        let said = found["text"].as_str().unwrap_or_default().trim();
        if timed.is_empty() && !said.is_empty() {
            words.push(Word { text: said.to_string(), start, end, who: None });
        }
        words.extend(timed.into_iter().map(|w| Word { start: w.start + start, end: w.end + start, who: w.who.map(|(_, l)| (n, l)), ..w }));
    }
    Ok(words)
}

/// Where to cut a track `length` seconds long so no piece passes `PIECE`: each cut in the
/// middle of the last quiet spot between the voice model's `segments` in a piece's second
/// half, so no word is cut in two; a piece with no quiet spot there is cut at `PIECE`.
fn cuts(segments: &[(f64, f64, u64)], length: f64) -> Vec<f64> {
    let mut spans: Vec<(f64, f64)> = segments.iter().map(|&(s, e, _)| (s, e)).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut quiet = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for (s, e) in spans {
        if s > end && end.is_finite() {
            quiet.push((end + s) / 2.0);
        }
        end = end.max(e);
    }
    let mut out = Vec::new();
    let mut from = 0.0;
    while length - from > PIECE {
        let cut = quiet.iter().copied().rfind(|&q| q > from + PIECE / 2.0 && q <= from + PIECE).unwrap_or(from + PIECE);
        out.push(cut);
        from = cut;
    }
    out
}

/// nemo-speech with its models in our folder.
fn nemo() -> Command {
    let mut c = Command::new(NEMO);
    c.env("NEMO_SPEECH_MODEL_DIR", xdg("XDG_DATA_HOME", ".local/share").join("mp-scribe"));
    c
}

/// Runs `cmd` to its end, saying how long it took; a failure gives its last line said.
fn exec(what: &str, cmd: &mut Command) -> Result<(), String> {
    let began = std::time::Instant::now();
    let out = mp_child::child(cmd).output().map_err(|e| format!("{what}: {e}"))?;
    eprintln!("mp-scribe: {what}: {:.1} s", began.elapsed().as_secs_f64());
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message");
    Err(format!("{what} failed ({}): {last}", out.status))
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

/// Each Discord word with its voice, "Voice 1", "Voice 2"... in the order they first speak
/// (the voice model's own numbers skip a voice that said no word). Who said a word is the
/// big model's label: it splits two friends talking at once, where timing each word against
/// the voice model's turns gave both to one (his find 2026-12-05, "lines get mixed"). Each
/// label is tied to the voice model's voice most of its words' times fall in, so a friend
/// keeps one number across pieces and the voice model's 2-second blips win no label; a word
/// with no label goes by its own time. Also gives when each voice talks, by the voice model.
fn name_voices(words: Vec<Word>, segments: &[(f64, f64, u64)]) -> (Vec<(Word, String)>, HashMap<String, Vec<(f64, f64)>>) {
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
            let voice = match w.who.and_then(|who| tied.get(&who).copied()).or_else(|| speaker_of(&w, segments)) {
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
/// talking at once (the voice model hears both, `talk`, at that word) each keep their own
/// line, not a word-by-word weave (his finds 2026-12-05: a weave, then a reply glued onto
/// the line before the question); a voice's pause past `PAUSE` closes its own.
fn turns(mut words: Vec<(Word, String)>, talk: &HashMap<String, Vec<(f64, f64)>>) -> Vec<Turn> {
    words.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    let talking = |voice: &str, t: f64| talk.get(voice).is_some_and(|spans| spans.iter().any(|&(s, e)| s <= t && t <= e));
    let mut out: Vec<Turn> = Vec::new();
    // Each voice's open turn (its place in `out`) and where its last word ended.
    let mut open: HashMap<String, (usize, f64)> = HashMap::new();
    for (w, voice) in words {
        let mid = (w.start + w.end) / 2.0;
        open.retain(|other, _| *other == voice || talking(other, mid) && talking(&voice, mid));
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

/// A time from the recording's start: `12:04`, or `1:02:04` past an hour.
fn stamp(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

/// The page: front matter (when it was made, as Obsidian writes it, and the recording),
/// then a line a turn.
fn page_text(recording: &Path, turns: &[Turn], at: &libc::tm) -> String {
    // A JSON string is a YAML double-quoted one: spaces, colons and quotes stay safe.
    let mut page = format!("---\ncreated: {}\nrecording: {}\n---\n", mp_time::written(at), Value::from(recording.display().to_string()));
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
    fn cuts_land_in_quiet_spots_and_no_piece_passes_ten_minutes() {
        assert!(cuts(&[(1.0, 500.0, 1)], 590.0).is_empty());
        // Quiet at 450 and 550 (the last in the second half wins), then none: cut at 1150.
        let segs = [(0.0, 440.0, 1), (460.0, 540.0, 2), (560.0, 1500.0, 1)];
        assert_eq!(cuts(&segs, 1500.0), vec![550.0, 1150.0]);
        // A quiet spot in a piece's first half is too early: cut at 600.
        assert_eq!(cuts(&[(0.0, 100.0, 1), (120.0, 900.0, 2)], 900.0), vec![600.0]);
        // Overlapping voices are one stretch of talk: no quiet spot inside it.
        assert_eq!(cuts(&[(0.0, 400.0, 1), (350.0, 700.0, 2), (720.0, 800.0, 1)], 800.0), vec![600.0]);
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
        let got = track_words(&dir.join("mic.csv"), &dir).unwrap();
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
        let page = page_text(Path::new("/r/A \"b\": c.mkv"), &[Turn { voice: "Me".into(), start: 3.0, text: "Hi.".into() }], &at);
        assert_eq!(page, "---\ncreated: 2026-12-05T19:31\nrecording: \"/r/A \\\"b\\\": c.mkv\"\n---\n\n**[00:03] Me:** Hi.\n");
    }
}
