//! Moonshine's C API: only the calls mp-voice makes, declared from the pinned release's
//! header (`moonshine/out/include/moonshine-c-api.h`, v0.1.6, commit d8d8fa29), and one
//! stream that owns its transcriber.

use std::ffi::{CStr, CString, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

/// The header these were read from (`MOONSHINE_HEADER_VERSION`): a newer library acts as it.
const HEADER_VERSION: i32 = 30_000;
/// The sound Moonshine works on: 16 kHz, one channel, floats from -1 to 1.
pub const RATE: i32 = 16_000;

#[repr(C)]
struct Opt {
    name: *const c_char,
    value: *const c_char,
}

/// `transcript_line_t`: every field in the header's order, so the array's stride matches.
#[repr(C)]
#[allow(dead_code, reason = "the header's layout; only the words are read")]
struct Line {
    text: *const c_char,
    audio_data: *const f32,
    audio_data_count: usize,
    start_time: f32,
    duration: f32,
    id: u64,
    is_complete: i8,
    is_updated: i8,
    is_new: i8,
    has_text_changed: i8,
    have_speakers_changed: i8,
    speaker_spans: *const c_void,
    speaker_span_count: u64,
    last_transcription_latency_ms: u32,
    words: *const c_void,
    word_count: u64,
}

#[repr(C)]
struct Transcript {
    lines: *const Line,
    line_count: u64,
}

unsafe extern "C" {
    fn moonshine_error_to_string(error: i32) -> *const c_char;
    fn moonshine_load_transcriber_from_files(path: *const c_char, model_arch: u32, options: *const Opt, options_count: u64, moonshine_version: i32) -> i32;
    fn moonshine_create_stream(transcriber: i32, flags: u32) -> i32;
    fn moonshine_start_stream(transcriber: i32, stream: i32) -> i32;
    fn moonshine_stop_stream(transcriber: i32, stream: i32) -> i32;
    fn moonshine_transcribe_add_audio_to_stream(transcriber: i32, stream: i32, audio: *const f32, length: u64, sample_rate: i32, flags: u32) -> i32;
    fn moonshine_transcribe_stream(transcriber: i32, stream: i32, flags: u32, out: *mut *mut Transcript) -> i32;
    fn moonshine_get_stt_dependencies(language: *const c_char, options: *const Opt, options_count: u64, out: *mut *mut c_char) -> i32;
}

/// What the library says a code means.
fn said(code: i32) -> String {
    // SAFETY: takes any code; returns a static string or null.
    let s = unsafe { moonshine_error_to_string(code) };
    if s.is_null() {
        return format!("Moonshine error {code}");
    }
    // SAFETY: a NUL-ended string the library keeps.
    unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
}

/// A handle (0 or more), or the error a negative one names.
fn handle(code: i32) -> Result<i32, String> {
    if code < 0 { Err(said(code)) } else { Ok(code) }
}

/// A call's 0, or the error any other number names.
fn done(code: i32) -> Result<(), String> {
    if code == 0 { Ok(()) } else { Err(said(code)) }
}

/// The C options for `pairs`; the strings come back too, to live through the call.
fn options(pairs: &[(&str, &str)]) -> Result<(Vec<CString>, Vec<Opt>), String> {
    let mut strings = Vec::new();
    for (k, v) in pairs {
        strings.push(CString::new(*k).map_err(|e| e.to_string())?);
        strings.push(CString::new(*v).map_err(|e| e.to_string())?);
    }
    let opts = strings.as_chunks::<2>().0.iter().map(|[k, v]| Opt { name: k.as_ptr(), value: v.as_ptr() }).collect();
    Ok((strings, opts))
}

/// One stream on its own transcriber; the program's end frees both.
pub struct Stream {
    t: i32,
    s: i32,
}

impl Stream {
    /// Loads the model in `dir` (`arch` one of the header's MOONSHINE_MODEL_ARCH_*) and
    /// starts a stream on it.
    pub fn open(dir: &Path, arch: u32, pairs: &[(&str, &str)]) -> Result<Self, String> {
        let path = CString::new(dir.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        let (_strings, opts) = options(pairs)?;
        // SAFETY: the path and options live through the call.
        let t = handle(unsafe { moonshine_load_transcriber_from_files(path.as_ptr(), arch, opts.as_ptr(), opts.len() as u64, HEADER_VERSION) })?;
        // SAFETY: `t` was just made.
        let s = handle(unsafe { moonshine_create_stream(t, 0) })?;
        // SAFETY: both were just made.
        done(unsafe { moonshine_start_stream(t, s) })?;
        Ok(Self { t, s })
    }

    /// Hands it sound as it comes; kept until `update` or `finish` works on it.
    pub fn add(&self, audio: &[f32]) -> Result<(), String> {
        // SAFETY: the library copies `audio.len()` floats from our slice.
        done(unsafe { moonshine_transcribe_add_audio_to_stream(self.t, self.s, audio.as_ptr(), audio.len() as u64, RATE, 0) })
    }

    /// Works out what has come so far (the library skips it under 200 ms of new sound), so
    /// little is left for `finish`.
    pub fn update(&self) -> Result<(), String> {
        let mut out = null_mut();
        // SAFETY: `out` is ours to fill; the transcript stays the library's.
        done(unsafe { moonshine_transcribe_stream(self.t, self.s, 0, &mut out) })
    }

    /// Ends the stream and returns every line's words, joined by spaces.
    pub fn finish(&self) -> Result<String, String> {
        // SAFETY: our own handles.
        done(unsafe { moonshine_stop_stream(self.t, self.s) })?;
        let mut out = null_mut();
        // SAFETY: as in `update`.
        done(unsafe { moonshine_transcribe_stream(self.t, self.s, 0, &mut out) })?;
        if out.is_null() {
            return Ok(String::new());
        }
        // SAFETY: the transcript just returned, valid until the library's next call.
        let t = unsafe { &*out };
        let lines = if t.lines.is_null() {
            &[][..]
        } else {
            // SAFETY: `line_count` lines at `lines`, laid out as `Line`.
            unsafe { std::slice::from_raw_parts(t.lines, t.line_count as usize) }
        };
        let words: Vec<String> = lines
            .iter()
            .filter(|l| !l.text.is_null())
            // SAFETY: each line's NUL-ended words.
            .map(|l| unsafe { CStr::from_ptr(l.text) }.to_string_lossy().trim().to_owned())
            .filter(|w| !w.is_empty())
            .collect();
        Ok(tidy(&words.join(" ")))
    }
}

/// Moonshine sometimes writes a comma twice ("or, however it goes,, I forget", every size
/// on his 30 s clip, 2026-11-26): one is kept.
fn tidy(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for c in words.chars() {
        if !(c == ',' && out.ends_with(',')) {
            out.push(c);
        }
    }
    out
}

/// A model's files as the library lists them (it knows its own models): name, web address
/// and size in bytes when known.
pub fn files(arch: u32) -> Result<Vec<(String, String, Option<u64>)>, String> {
    let arch = arch.to_string();
    let (_strings, opts) = options(&[("model_arch", &arch)])?;
    let mut out: *mut c_char = null_mut();
    // SAFETY: the options live through the call; `out` is ours to fill.
    done(unsafe { moonshine_get_stt_dependencies(c"en".as_ptr(), opts.as_ptr(), opts.len() as u64, &mut out) })?;
    // SAFETY: a NUL-ended string the library made with malloc, ours to free once read.
    let text = unsafe { CStr::from_ptr(out) }.to_string_lossy().into_owned();
    // SAFETY: as above, freed once.
    unsafe { libc::free(out.cast()) };
    let list: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("Moonshine's file list: {e}"))?;
    let files = list["groups"][0]["files"].as_array().ok_or("Moonshine's file list is empty")?;
    Ok(files.iter().filter_map(|f| Some((f["name"].as_str()?.to_owned(), f["url"].as_str()?.to_owned(), f["size"].as_u64()))).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_doubled_comma_is_written_once() {
        assert_eq!(super::tidy("or, however it goes,, I forget. Um,, The"), "or, however it goes, I forget. Um, The");
    }

    /// The dictionary's words reach the model: it takes `keyterms` on our streaming sizes
    /// (it refuses them on the others). Needs a model on the drive; skipped without one.
    #[test]
    fn a_model_takes_a_dictionary() {
        let dir = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/mp-voice/tiny");
        if !dir.is_dir() {
            eprintln!("no tiny model on the drive: skipped");
            return;
        }
        let stream = super::Stream::open(&dir, 2, &[("decode_incomplete_lines", "false"), ("keyterms", "Lady Geist,Mo & Krill,McGinnis")]).unwrap();
        stream.add(&[0.0; super::RATE as usize]).unwrap();
        assert_eq!(stream.finish().unwrap(), "");
    }

    #[test]
    fn the_library_lists_a_models_files() {
        let files = super::files(4).unwrap();
        assert!(files.iter().any(|f| f.0 == "tokenizer.bin"));
        assert!(files.iter().all(|f| f.1.starts_with("https://") && f.1.ends_with(&f.0) && f.2.is_some()));
    }
}
