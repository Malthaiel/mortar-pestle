//! Asking the internet, through curl: one way for every app (the music box's lookups and
//! the bar's weather, moved here from `apps/shell/src/music/web.rs` when Settings'
//! Language & region page needed it too, 2026-12-02). It blocks: run it off the window's
//! thread (`mp_ui::off`).

use std::process::Command;

/// What `json` gives: an app reads it without a serde_json of its own.
pub use serde_json::Value;

/// Who asks, as MusicBrainz wants it said: the program and where it lives, never
/// a person's address.
pub const AGENT: &str = "MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )";

/// Runs curl and gives what it printed, or none when it failed or the server refused.
pub fn curl(args: &[&str]) -> Option<Vec<u8>> {
    answered(args).ok()
}

/// `curl`'s answer read as JSON; none when it failed or isn't JSON.
pub fn json(args: &[&str]) -> Option<Value> {
    serde_json::from_slice(&curl(args)?).ok()
}

/// `curl`, telling a refusal from no answer: `Err(true)` when the server answered
/// with an error (curl's exit 22 under `-f`, a 404), `Err(false)` when it never
/// answered (offline, timed out). Only a refusal may be kept as "none" for good.
pub fn answered(args: &[&str]) -> Result<Vec<u8>, bool> {
    let out = Command::new("curl").args(["-sSLf", "--max-time", "15", "-A", AGENT]).args(args).output().map_err(|_| false)?;
    if out.status.success() { Ok(out.stdout) } else { Err(out.status.code() == Some(22)) }
}

#[cfg(test)]
mod tests {
    /// Ponytail Audit fix 6: no answer (nothing listens on port 1) is never a refusal,
    /// so it can't be kept as an artist's "none" for good.
    #[test]
    fn no_answer_is_not_a_refusal() {
        assert_eq!(super::answered(&["http://127.0.0.1:1/"]), Err(false));
    }
}
