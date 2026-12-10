//! The page's ad blockers (M&P Browser plan, step 2): the makers' own Chromium add-ons,
//! loaded as they are (`load-extension`, engine.c), never blocking rules of ours (his
//! rule 2026-11-12): uBlock Origin Lite for every site, Purple AdBlock for Twitch (his
//! pick 2026-12-07; vaft, the 2026-11-12 test's Twitch script, was archived 2026-03-05).
//! Measured 2026-12-07 on Arch's `cef` 156: off-screen pages run them, network rules
//! and page scripts alike. Fetched from each maker's GitHub releases into the data
//! folder, checked against GitHub's SHA-256, never committed (uBOL is GPLv3). A new
//! version lands in `<name>.new` while the browser runs and goes in at the next start,
//! never under a running engine. Part of the seam: a future engine replaces this too.
//!
//! Their switch on one site (`Blockers`, his pick 2026-12-09): the tab column's foot
//! button turns both off on the shown tab's site, or on again. Neither add-on takes word
//! from another program (no `externally_connectable`), so each change runs in one of the
//! add-ons' own pages, opened hidden for it and closed with its answer: uBlock's per-site
//! "no filtering" through the messages its own popup sends (`js/background.js`
//! `setFilteringMode`): NOT a public door, an update may change them (his pick, told);
//! the button then greys and the log says why. Purple only acts on Twitch, so it goes
//! off or on as a whole (`chrome.management`, from our page add-on) as uBlock stands on
//! Twitch.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use super::{Event, Id};

/// Folder, GitHub repo, the release file's ending.
const FROM: [(&str, &str, &str); 2] = [("ubol", "uBlockOrigin/uBOL-home", ".chromium.zip"), ("purple", "arthurbolsoni/Purple-adblock", "-chromium.zip")];
/// Our own add-on, built in: it hides a page's main scroll bar, as the window draws
/// every list's bar over the page instead (his pick 2026-12-07), and tells the browser
/// when a frame plays sound (step 3: such a tab never sleeps).
/// `blank.html`: the page `Blockers` runs Purple's switch in (it has our add-on's rights).
const PAGE: [(&str, &str); 4] =
    [("manifest.json", include_str!("../../addon/manifest.json")), ("page.css", include_str!("../../addon/page.css")), ("sound.js", include_str!("../../addon/sound.js")), ("blank.html", include_str!("../../addon/blank.html"))];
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
    let id = |name: &str| id_for(&dir.join(name)).unwrap_or_default();
    BLOCKERS.with_borrow_mut(|b| b.ids = [id("ubol"), id("purple"), id("page")]);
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

/// Chromium's id for the add-on loaded from `dir` (`crx_file::id_util::GenerateIdForPath`):
/// the SHA-256 of its full path, the first 32 hex letters moved from 0-f to a-p.
fn id_for(dir: &Path) -> Option<String> {
    let path = std::fs::canonicalize(dir).ok()?;
    let mut sum = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
    sum.stdin.take()?.write_all(path.as_os_str().as_encoded_bytes()).ok()?;
    let hex = String::from_utf8(sum.wait_with_output().ok()?.stdout).ok()?;
    hex.chars().take(32).map(|c| Some((b'a' + c.to_digit(16)? as u8) as char)).collect()
}

/// The add-on folders Chromium can load (each has its `manifest.json`), comma-separated.
fn loadable(dir: &Path) -> String {
    let ok = FROM.iter().map(|(name, ..)| *name).chain(["page"]).map(|name| dir.join(name)).filter(|d| d.join("manifest.json").exists());
    ok.map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>().join(",")
}

/// The longest a hidden page may take to answer before it is given up (logged).
const WAIT: Duration = Duration::from_secs(10);
/// The host Purple's state follows: Twitch's own.
const TWITCH: &str = "www.twitch.tv";

thread_local! {
    static BLOCKERS: RefCell<Blockers> = RefCell::default();
}

/// The switch's state (see the top of this file).
#[derive(Default)]
struct Blockers {
    /// Chromium's ids of uBlock, Purple and our page add-on.
    ids: [String; 3],
    /// uBlock's hosts at each level (none, basic, optimal, complete), as it last said.
    modes: Option<[Vec<String>; 4]>,
    /// The hidden page at work: its id, its job, when it opened, whether its script ran.
    busy: Option<(Id, Job, Instant, bool)>,
    waiting: VecDeque<Job>,
    /// What Purple was last set to this run.
    purple: Option<bool>,
}

/// A hidden page's errand: read uBlock's levels, flip one host (then read), set Purple
/// (then tell the app of the host flipped, if one was).
#[derive(Clone)]
enum Job {
    Read,
    Flip(String),
    Purple(bool, Option<String>),
}

/// The ad blockers work on `host`; `None` before uBlock has answered.
pub fn blocking(host: &str) -> Option<bool> {
    BLOCKERS.with_borrow(|b| b.modes.as_ref().map(|m| level(m, host) > 0))
}

/// Both blockers off on `host`, or on again (`Event::Flipped` when done).
pub fn flip(host: &str) {
    // Only a plain host goes into the script (it is written into its words).
    if !host.is_empty() && host.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-') {
        BLOCKERS.with_borrow_mut(|b| b.waiting.push_back(Job::Flip(host.to_ascii_lowercase())));
    }
}

/// The engine's news (`super::work`): uBlock is read once the engine is ready; a hidden
/// page that has loaded runs its script, its answer is taken and the page closes; the
/// next errand starts.
pub fn heard(events: &mut Vec<Event>, ran: Vec<(Id, String)>) {
    BLOCKERS.with_borrow_mut(|b| {
        if events.iter().any(|e| matches!(e, Event::Ready)) {
            b.waiting.push_front(Job::Read);
        }
        if let Some((id, job, at, sent)) = b.busy.clone() {
            if let Some((_, text)) = ran.into_iter().find(|(i, _)| *i == id) {
                b.busy = None;
                super::close(id);
                b.answered(job, &text, events);
            } else if at.elapsed() > WAIT || events.iter().any(|e| matches!(e, Event::Closed(i) if *i == id)) {
                eprintln!("mp-browser: an ad blocker's page gave no answer");
                b.busy = None;
                super::close(id);
            } else if !sent && events.iter().any(|e| matches!(e, Event::Loading { id: i, share } if *i == id && *share >= 1.0)) {
                super::run(id, &script(&b.ids, &job));
                b.busy = Some((id, job, at, true));
            }
        }
        b.next();
    });
}

impl Blockers {
    /// What a hidden page said back for `job`.
    fn answered(&mut self, job: Job, text: &str, events: &mut Vec<Event>) {
        if let Job::Purple(on, flipped) = job {
            if text == "ok" {
                self.purple = Some(on);
            } else {
                eprintln!("mp-browser: Purple did not switch: {text}");
            }
            events.extend(flipped.map(Event::Flipped));
            return;
        }
        self.modes = modes(text);
        let Some(m) = &self.modes else {
            eprintln!("mp-browser: uBlock did not answer as it used to: {text}");
            return;
        };
        let flipped = if let Job::Flip(host) = job { Some(host) } else { None };
        let twitch = level(m, TWITCH) > 0;
        if self.purple != Some(twitch) {
            self.waiting.push_front(Job::Purple(twitch, flipped));
        } else {
            events.extend(flipped.map(Event::Flipped));
        }
    }

    /// The next errand's hidden page, when none is at work.
    fn next(&mut self) {
        if self.busy.is_some() || self.ids[0].is_empty() {
            return;
        }
        let Some(job) = self.waiting.pop_front() else { return };
        let url = match job {
            Job::Purple(..) => format!("chrome-extension://{}/blank.html", self.ids[2]),
            _ => format!("chrome-extension://{}/matched-rules.html", self.ids[0]),
        };
        match super::open(&url) {
            Some(id) => self.busy = Some((id, job, Instant::now(), false)),
            None => self.waiting.push_front(job), // the engine is not ready yet
        }
    }
}

/// `job`'s script, for the page `next` opened for it (`ids` as `Blockers` keeps them). A
/// flip reads uBlock's level on the host there and then, and goes to none, or back to
/// uBlock's usual level (basic, if its usual is none).
fn script(ids: &[String; 3], job: &Job) -> String {
    let answer = ".then(a => console.log('mp-ran ' + a), e => console.log('mp-ran !' + e))";
    match job {
        Job::Purple(on, _) => format!("chrome.management.setEnabled('{}', {on}).then(() => 'ok'){answer}", ids[1]),
        Job::Read | Job::Flip(_) => {
            let host = if let Job::Flip(h) = job { h.as_str() } else { "" };
            format!(
                "(async () => {{
                        const send = m => chrome.runtime.sendMessage(m);
                        const host = '{host}';
                        if (host) {{
                            const now = await send({{ what: 'getFilteringMode', hostname: host }});
                            const usual = await send({{ what: 'getDefaultFilteringMode' }});
                            await send({{ what: 'setFilteringMode', hostname: host, level: now === 0 ? (usual || 1) : 0 }});
                        }}
                        return JSON.stringify(await send({{ what: 'getFilteringModeDetails' }}));
                    }})(){answer}"
            )
        }
    }
}

/// uBlock's `getFilteringModeDetails` answer: its hosts at each level.
fn modes(json: &str) -> Option<[Vec<String>; 4]> {
    let v = json.parse::<mp_ui::web::Value>().ok()?;
    let list = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|h| h.as_str().map(str::to_owned)).collect::<Vec<_>>());
    Some([list("none")?, list("basic")?, list("optimal")?, list("complete")?])
}

/// uBlock's level on `host`, 0 none to 3 complete: its own `lookupFilteringMode`
/// (`js/mode-manager.js`, read 2026-12-09 at 2026.1204.2038): the host, then a parent
/// (unless that level holds "all-urls"), level by level; else the level holding
/// "all-urls", else basic.
fn level(modes: &[Vec<String>; 4], host: &str) -> usize {
    const ALL: &str = "all-urls";
    let parent = |list: &Vec<String>| list.iter().any(|h| host.strip_suffix(h.as_str()).is_some_and(|s| s.ends_with('.')));
    let at = modes.iter().position(|list| list.iter().any(|h| h == host) || (!list.iter().any(|h| h == ALL) && parent(list)));
    at.or_else(|| modes.iter().position(|list| list.iter().any(|h| h == ALL))).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// uBlock's own lookups: a host, its parent, a level holding "all-urls", the default.
    #[test]
    fn levels_as_ublock_reads_them() {
        let v = |hosts: &[&str]| hosts.iter().map(|h| h.to_string()).collect::<Vec<_>>();
        let m = [v(&["www.youtube.com", "twitch.tv"]), v(&[]), v(&["all-urls"]), v(&["example.com"])];
        assert_eq!(level(&m, "www.youtube.com"), 0);
        assert_eq!(level(&m, "music.youtube.com"), 2);
        assert_eq!(level(&m, "www.twitch.tv"), 0);
        assert_eq!(level(&m, "nottwitch.tv"), 2);
        assert_eq!(level(&m, "a.example.com"), 3);
        let all_off = [v(&["all-urls"]), v(&["github.com"]), v(&[]), v(&[])];
        assert_eq!(level(&all_off, "x.github.com"), 1);
        assert_eq!(level(&all_off, "youtube.com"), 0);
        assert_eq!(level(&[v(&[]), v(&[]), v(&[]), v(&[])], "a.b"), 1);
        assert_eq!(modes(r#"{"none":["a.b"],"basic":[],"optimal":["all-urls"],"complete":[]}"#).map(|m| level(&m, "a.b")), Some(0));
        assert_eq!(modes("!Error: no"), None);
    }

    /// Chromium's id for a folder: checked 2026-12-09 against its saved list.
    #[test]
    fn ids_as_chromium_makes_them() {
        let dir = std::env::temp_dir();
        let id = id_for(&dir).unwrap();
        assert_eq!(id.len(), 32);
        assert!(id.bytes().all(|c| (b'a'..=b'p').contains(&c)));
    }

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
