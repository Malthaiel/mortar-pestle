//! The page's ad blockers (M&P Browser plan, step 2): the makers' own Chromium add-ons,
//! loaded as they are (`load-extension`, engine.c), never blocking rules of ours (his
//! rule 2026-11-12): uBlock Origin Lite for every site, Purple AdBlock for Twitch (his
//! pick 2026-12-07; vaft, the 2026-11-12 test's Twitch script, was archived 2026-03-05).
//! Measured 2026-12-07 on Arch's `cef` 156: off-screen pages run them, network rules
//! and page scripts alike. Fetched from each maker's GitHub releases into the data
//! folder, checked against GitHub's SHA-256, never committed (uBOL is GPLv3). A new
//! version lands in `<name>.new` while the browser runs and goes in at the next start,
//! never under a running engine. Part of the seam: a future engine replaces this too.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

/// Folder, GitHub repo, the release file's ending.
const FROM: [(&str, &str, &str); 2] = [("ubol", "uBlockOrigin/uBOL-home", ".chromium.zip"), ("purple", "arthurbolsoni/Purple-adblock", "-chromium.zip")];
/// Our own add-on, built in: it hides a page's main scroll bar, as the window draws
/// every list's bar over the page instead (his pick 2026-12-07), and tells the browser
/// when a frame plays sound (step 3: such a tab never sleeps).
const PAGE: [(&str, &str); 3] = [("manifest.json", include_str!("../../addon/manifest.json")), ("page.css", include_str!("../../addon/page.css")), ("sound.js", include_str!("../../addon/sound.js"))];
/// GitHub's release name of the copy a folder holds.
const TAG: &str = ".tag";
/// How often `update` asks GitHub (two asks; its limit without a log-in is 60 an hour).
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Before the engine starts: puts in what `update` fetched, fetches any add-on still
/// missing (the very first start: so the first page is already covered; offline, the
/// next start tries again) and gives the folders to load, comma-separated.
pub fn ready(data: &Path) -> String {
    let dir = data.join("addons");
    for (file, text) in PAGE {
        let at = dir.join("page").join(file);
        if std::fs::read_to_string(&at).ok().as_deref() != Some(text) {
            let _ = mp_save::save(&at, text);
        }
    }
    for (name, repo, end) in FROM {
        swap(&dir, name);
        if !dir.join(name).join("manifest.json").exists() && fetch(&dir, name, repo, end) {
            swap(&dir, name);
        }
    }
    loadable(&dir)
}

/// At most once a day, off the window's thread: fetches each add-on's newer release.
pub fn update(data: &Path) {
    let dir = data.join("addons");
    let stamp = dir.join("checked");
    let age = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok());
    if age.is_some_and(|a| a < DAY) || std::fs::create_dir_all(&dir).is_err() || mp_save::save(&stamp, b"").is_err() {
        return;
    }
    for (name, repo, end) in FROM {
        fetch(&dir, name, repo, end);
    }
}

/// The latest release into `<name>.new`, unless that copy is already here; false when
/// nothing new landed (same release, offline, or a file that failed its check).
fn fetch(dir: &Path, name: &str, repo: &str, end: &str) -> bool {
    let Some(release) = mp_ui::web::json(&[&format!("https://api.github.com/repos/{repo}/releases/latest")]) else { return false };
    let Some(tag) = release["tag_name"].as_str() else { return false };
    let new = dir.join(format!("{name}.new"));
    let held = |at: &Path| std::fs::read_to_string(at.join(TAG)).is_ok_and(|t| t == tag);
    if held(&dir.join(name)) || held(&new) {
        return false;
    }
    let asset = release["assets"].as_array().and_then(|all| all.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(end))));
    let (Some(url), Some(sum)) = (asset.and_then(|a| a["browser_download_url"].as_str()), asset.and_then(|a| a["digest"].as_str()?.strip_prefix("sha256:"))) else {
        eprintln!("mp-browser: {repo} {tag} has no {end} with a checksum");
        return false;
    };
    let zip = dir.join(format!("{name}.zip"));
    let _ = std::fs::remove_dir_all(&new);
    let got = std::fs::create_dir_all(&new).is_ok()
        && mp_ui::web::curl(&["--max-time", "120", "-o", &zip.to_string_lossy(), url]).is_some()
        && sha256(&zip).is_some_and(|s| s == sum)
        && Command::new("bsdtar").arg("-xf").arg(&zip).arg("-C").arg(&new).status().is_ok_and(|s| s.success())
        && new.join("manifest.json").exists()
        && mp_save::save(new.join(TAG), tag).is_ok();
    let _ = std::fs::remove_file(&zip);
    if !got {
        eprintln!("mp-browser: {repo} {tag} did not download, unpack or match its checksum: kept the old copy");
        let _ = std::fs::remove_dir_all(&new);
    }
    got
}

/// coreutils' `sha256sum` of a file, the 64 hex letters.
fn sha256(file: &Path) -> Option<String> {
    let out = Command::new("sha256sum").arg(file).output().ok().filter(|o| o.status.success())?;
    String::from_utf8_lossy(&out.stdout).split_whitespace().next().map(str::to_owned)
}

/// A fetched `<name>.new` takes the place of the old copy (the path stays, so Chromium
/// keeps the add-on's own saved settings).
fn swap(dir: &Path, name: &str) {
    let new = dir.join(format!("{name}.new"));
    if new.join(TAG).exists() {
        let _ = std::fs::remove_dir_all(dir.join(name));
        let _ = std::fs::rename(&new, dir.join(name));
    }
}

/// The add-on folders Chromium can load (each has its `manifest.json`), comma-separated.
fn loadable(dir: &Path) -> String {
    let ok = FROM.iter().map(|(name, ..)| *name).chain(["page"]).map(|name| dir.join(name)).filter(|d| d.join("manifest.json").exists());
    ok.map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fetched copy goes in at the next start, and only folders with a manifest load.
    #[test]
    fn swaps_in_and_lists_only_whole_addons() {
        let dir = std::env::temp_dir().join(format!("mp-browser-addons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ubol")).unwrap();
        std::fs::write(dir.join("ubol/manifest.json"), "old").unwrap();
        std::fs::create_dir_all(dir.join("ubol.new")).unwrap();
        std::fs::write(dir.join("ubol.new/manifest.json"), "new").unwrap();
        std::fs::write(dir.join("ubol.new").join(TAG), "2026.1204.2038").unwrap();
        std::fs::create_dir_all(dir.join("purple")).unwrap(); // no manifest: half a copy
        swap(&dir, "ubol");
        swap(&dir, "purple");
        assert_eq!(std::fs::read_to_string(dir.join("ubol/manifest.json")).unwrap(), "new");
        assert!(!dir.join("ubol.new").exists());
        assert_eq!(loadable(&dir), dir.join("ubol").to_string_lossy());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
