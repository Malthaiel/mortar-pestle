//! Voice prints (Scribe plan step 4): sherpa-onnx's speaker-embedding extractor, through its
//! C API (`sherpa/fetch.sh`, `build.rs`), running 3D-Speaker's ERes2Net on the processor
//! (the fewest mistakes on his Discord sound, measured: `sherpa/fetch.sh`). A voice's talk goes
//! in, a list of numbers comes out that lies close to the same person's from another day
//! (`cosine`), so a friend named once is named again by themselves.

use std::ffi::{CString, c_char};

/// The voice model, unpacked by sherpa/fetch.sh.
// shortcut: found in this checkout by its full path; a package puts it beside the program instead.
const MODEL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/sherpa/out/3dspeaker_speech_eres2net_sv_en_voxceleb_16k.onnx");
/// The samples a second it takes (the tracks are pulled out at this rate).
pub const RATE: i32 = 16000;

/// `SherpaOnnxSpeakerEmbeddingExtractorConfig` (c-api.h, v2.0.3).
#[repr(C)]
struct Config {
    model: *const c_char,
    num_threads: i32,
    debug: i32,
    provider: *const c_char,
}

/// The library's own handles, only ever behind its pointers.
#[repr(C)]
struct Extractor([u8; 0]);
#[repr(C)]
struct Stream([u8; 0]);

unsafe extern "C" {
    fn SherpaOnnxCreateSpeakerEmbeddingExtractor(config: *const Config) -> *const Extractor;
    fn SherpaOnnxDestroySpeakerEmbeddingExtractor(p: *const Extractor);
    fn SherpaOnnxSpeakerEmbeddingExtractorDim(p: *const Extractor) -> i32;
    fn SherpaOnnxSpeakerEmbeddingExtractorCreateStream(p: *const Extractor) -> *const Stream;
    fn SherpaOnnxSpeakerEmbeddingExtractorIsReady(p: *const Extractor, s: *const Stream) -> i32;
    fn SherpaOnnxSpeakerEmbeddingExtractorComputeEmbedding(p: *const Extractor, s: *const Stream) -> *const f32;
    fn SherpaOnnxSpeakerEmbeddingExtractorDestroyEmbedding(v: *const f32);
    fn SherpaOnnxOnlineStreamAcceptWaveform(s: *const Stream, sample_rate: i32, samples: *const f32, n: i32);
    fn SherpaOnnxOnlineStreamInputFinished(s: *const Stream);
    fn SherpaOnnxDestroyOnlineStream(s: *const Stream);
}

/// The voice model, loaded.
pub struct Printer(*const Extractor);

impl Printer {
    pub fn new() -> Result<Self, String> {
        let (model, cpu) = (CString::new(MODEL).map_err(|e| e.to_string())?, c"cpu");
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as i32;
        let config = Config { model: model.as_ptr(), num_threads: threads, debug: 0, provider: cpu.as_ptr() };
        // SAFETY: the config and its strings live through the call; the library copies them.
        let p = unsafe { SherpaOnnxCreateSpeakerEmbeddingExtractor(&config) };
        if p.is_null() { Err(format!("{MODEL}: the voice model did not load (run apps/scribe/sherpa/fetch.sh)")) } else { Ok(Self(p)) }
    }

    /// `samples` (`RATE` a second, -1 to 1) as a print; none when too short for the model.
    pub fn print(&self, samples: &[f32]) -> Option<Vec<f32>> {
        let n = i32::try_from(samples.len()).ok()?;
        // SAFETY: our own handle; the stream is made, fed (the library copies the samples),
        // read and freed here; the print is copied out before it is freed.
        unsafe {
            let s = SherpaOnnxSpeakerEmbeddingExtractorCreateStream(self.0);
            if s.is_null() {
                return None;
            }
            SherpaOnnxOnlineStreamAcceptWaveform(s, RATE, samples.as_ptr(), n);
            SherpaOnnxOnlineStreamInputFinished(s);
            let mut print = None;
            if SherpaOnnxSpeakerEmbeddingExtractorIsReady(self.0, s) != 0 {
                let v = SherpaOnnxSpeakerEmbeddingExtractorComputeEmbedding(self.0, s);
                if !v.is_null() {
                    print = Some(std::slice::from_raw_parts(v, SherpaOnnxSpeakerEmbeddingExtractorDim(self.0) as usize).to_vec());
                    SherpaOnnxSpeakerEmbeddingExtractorDestroyEmbedding(v);
                }
            }
            SherpaOnnxDestroyOnlineStream(s);
            print
        }
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        // SAFETY: our own handle, freed once.
        unsafe { SherpaOnnxDestroySpeakerEmbeddingExtractor(self.0) }
    }
}

/// How alike two prints are: 1 the same direction, 0 nothing alike. Prints of two voice
/// models (a saved one from before a model change) differ in length: never alike.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
    let size = (dot(a, a) * dot(b, b)).sqrt();
    if size > 0.0 { dot(a, b) / size } else { 0.0 }
}

/// A print as a file's bytes (little-endian floats) and back.
pub fn bytes(print: &[f32]) -> Vec<u8> {
    print.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub fn from_bytes(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_compare_and_keep() {
        assert!((cosine(&[1.0, 0.0], &[2.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 3.0]).abs() < 1e-6);
        assert_eq!(cosine(&[0.0, 0.0], &[1.0, 0.0]), 0.0);
        assert_eq!(cosine(&[1.0, 0.0], &[1.0, 0.0, 0.0]), 0.0);
        assert_eq!(from_bytes(&bytes(&[0.5, -1.25])), vec![0.5, -1.25]);
    }
}
