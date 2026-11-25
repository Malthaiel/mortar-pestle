//! What the music box (mp-shell) and the music player hand each other for a song off
//! YouTube: the format looked up, the lines a look-up prints, and how long the address
//! works. Each program held its own copy until 2026-11-24 (Ponytail Audit, his pick):
//! one changed alone and the player could no longer read what the music box hands it.

use std::time::{SystemTime, UNIX_EPOCH};

/// YouTube's Opus: the music box's look-ups and downloads, and the player's look-ups.
pub const FORMAT: &str = "bestaudio[ext=webm][acodec=opus]/bestaudio";

/// What a look-up prints, a line each, in this order (one `--print` each). The music box
/// looks ahead and hands the player these lines; the player's own look-up asks the same,
/// and the music box's helper (`look.py`, `lines`) answers in this order too.
pub const PRINT: [&str; 5] = ["url", "duration", "id", "title", "%(channel,uploader)s"];

/// An address still good: it stops working at its `expire` (about 6 h after the
/// look-up), and within 10 min of that both programs look it up again. The first line
/// is read, so a whole handed-over answer works too.
pub fn fresh(address: &str) -> bool {
    let url = address.lines().next().unwrap_or_default();
    let expire = url.split(['?', '&']).find_map(|p| p.strip_prefix("expire=")).and_then(|s| s.parse::<u64>().ok());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    expire.is_some_and(|e| now + 600 < e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_fresh_until_ten_minutes_before_it_ends() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert!(fresh(&format!("https://x/videoplayback?expire={}&id=1\n185", now + 3600)));
        assert!(!fresh(&format!("https://x/videoplayback?id=1&expire={}", now + 300)));
        assert!(!fresh("https://x/v?expire=99&clen=25000000&a=1\n212.5"));
        assert!(!fresh("https://x/videoplayback"));
        assert!(!fresh(""));
    }
}
