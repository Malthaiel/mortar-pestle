//! Site logos in one colour, as every other picture of ours (his asks 2026-12-08): a tab's
//! address to a logo from Boxicons' brands or Simple Icons (`brands/fetch.sh`, the table
//! `build.rs` writes). Neither pack says which site a logo is for, so the site's name is
//! tried in the packs' own naming: `music.youtube.com` youtubemusic, `claude.ai` claudeai,
//! `booking.com` bookingdotcom, then the bare name. A site in neither keeps its own logo.
include!(concat!(env!("OUT_DIR"), "/brands.rs"));

/// Sites whose names miss their logo's.
const ODD: &[(&str, &str)] = &[
    ("youtu.be", "youtube"),
    ("x.com", "twitterx"),
    ("chatgpt.com", "openai"),
    ("mail.google.com", "gmail"),
    ("bsky.app", "bluesky"),
    ("steamcommunity.com", "steam"),
    ("store.steampowered.com", "steam"),
    ("news.ycombinator.com", "ycombinator"),
];

/// A second-last label that makes a two-part ending (`co.uk`, `com.au`).
const SECOND: &[&str] = &["co", "com", "org", "net", "gov", "ac", "edu"];

fn get(key: &str) -> Option<&'static [u8]> {
    BRANDS.binary_search_by(|(k, _)| (*k).cmp(key)).ok().map(|i| BRANDS[i].1)
}

/// The logo for a page at `address`, if either pack has it.
pub fn find(address: &str) -> Option<&'static [u8]> {
    let host = address.split("://").nth(1)?.split(['/', '?', '#', ':']).next()?.to_lowercase();
    let host = ["www.", "m.", "mobile."].iter().find_map(|p| host.strip_prefix(p)).unwrap_or(&host);
    if let Some((_, key)) = ODD.iter().find(|(h, _)| *h == host) {
        return get(key);
    }
    let labels: Vec<&str> = host.split('.').collect();
    let cut = if labels.len() >= 3 && SECOND.contains(&labels[labels.len() - 2]) { 2 } else { 1 };
    let (rest, ending) = labels.split_at(labels.len().checked_sub(cut)?);
    let (name, subs) = rest.split_last()?;
    let (name, ending) = (name.replace('-', ""), ending.concat());
    let tries = subs.iter().rev().map(|s| format!("{name}{}", s.replace('-', ""))).chain([format!("{name}{ending}"), format!("{name}dot{ending}"), name.clone()]);
    tries.into_iter().find_map(|k| get(&k))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(address: &str) -> Option<&'static str> {
        let data = find(address)?;
        BRANDS.iter().find(|(_, d)| std::ptr::eq(*d, data)).map(|(k, _)| *k)
    }

    #[test]
    fn sites_find_their_logos() {
        for (address, key) in [
            ("https://www.youtube.com/watch?v=1", "youtube"),
            ("https://music.youtube.com/", "youtubemusic"),
            ("https://youtu.be/x", "youtube"),
            ("https://x.com/home", "twitterx"),
            ("https://mail.google.com/mail/u/0", "gmail"),
            ("https://drive.google.com/", "googledrive"),
            ("https://www.booking.com/", "bookingdotcom"),
            ("https://www.last.fm/user/a", "lastdotfm"),
            ("https://www.google.co.uk/", "google"),
            ("https://claude.ai/new", "claudeai"),
            ("https://www.chess.com/", "chesscom"),
            ("https://www.netflix.com/browse", "netflix"),
        ] {
            assert_eq!(name(address), Some(key), "{address}");
        }
        assert_eq!(find("https://heir.gg/"), None);
        assert_eq!(find("about:blank"), None);
    }

    #[test]
    fn every_logo_draws() {
        for (key, data) in BRANDS {
            assert!(std::panic::catch_unwind(|| mp_ui::icon::svg(data, 20, iced::Color::WHITE)).is_ok(), "{key}");
        }
        assert_eq!(BRANDS.len(), 3563, "both packs, a name in both once");
    }
}
