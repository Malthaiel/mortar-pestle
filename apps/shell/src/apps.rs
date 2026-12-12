//! The programs the Start menu lists (M&P Shell plan, step 3): the desktop
//! entries (freedesktop Desktop Entry spec 1.5, read by `mp_ui::desktop`) a menu
//! shows, each one's picture from the icon theme, how it starts and how often it was
//! started. Read on every open and dropped on close; nothing is kept between.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

use iced::widget::image;
use mp_ui::desktop::{self, Entry};
use resvg::tiny_skia::{FillRule, FilterQuality, Mask, PathBuilder, Pixmap, PixmapPaint, Transform};
use resvg::usvg;

pub struct App {
    /// The desktop id (`firefox.desktop`), which the launch counts go by.
    pub id: String,
    pub name: String,
    /// `Comment`, else `GenericName` (Windows' grey line).
    pub about: String,
    /// The words that start it (`Entry::command`, no files), inside foot for a
    /// terminal program.
    pub command: Vec<String>,
    /// In full colour, `side` square; none found = the menu's fallback.
    pub picture: Option<image::Handle>,
}

/// Every program a menu shows, most launched first, then A-Z (Windows'
/// `getSortedApps`), pictures drawn `side` square.
pub fn load(side: u32) -> Vec<App> {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let ours = |list: &str| list.split(';').any(|d| !d.is_empty() && desktop.split(':').any(|c| c == d));
    let icons = Icons::read();
    let mut apps = Vec::new();
    for (id, file, text) in read_entries() {
        let keys = desktop::group(&text, "Desktop Entry");
        if keys.get("NoDisplay") == Some(&"true") || keys.get("OnlyShowIn").is_some_and(|l| !ours(l)) || keys.get("NotShowIn").is_some_and(|l| ours(l)) || keys.get("Name").is_some_and(|n| hidden_name(&desktop::unescape(n))) {
            continue;
        }
        apps.extend(app(id, file, &keys, &icons, side));
    }
    let counts = counts();
    let count = |a: &App| counts.get(&a.id).copied().unwrap_or(0);
    apps.sort_by(|a, b| count(b).cmp(&count(a)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    apps
}

/// Every desktop entry's id, file and text (`mp_ui::desktop::entries`: the first of
/// an id wins, even a hidden one).
fn read_entries() -> Vec<(String, PathBuf, String)> {
    desktop::entries().into_iter().filter_map(|(id, file)| Some((id, file.clone(), fs::read_to_string(file).ok()?))).collect()
}

/// An entry's program, if it is one that runs (an Application, not Hidden, its
/// TryExec found, a name and a command), its picture drawn `side` square.
fn app(id: String, file: PathBuf, keys: &HashMap<&str, &str>, icons: &Icons, side: u32) -> Option<App> {
    if keys.get("Type") != Some(&"Application") || keys.get("TryExec").is_some_and(|t| !on_path(t)) {
        return None;
    }
    let entry = Entry::from_keys(file, keys)?;
    let command = entry.command(&[]);
    if entry.name.is_empty() || command.is_empty() {
        return None;
    }
    let get = |k| keys.get(k).map(|v| desktop::unescape(v)).unwrap_or_default();
    let about = Some(get("Comment")).filter(|c| !c.is_empty()).unwrap_or_else(|| get("GenericName"));
    let picture = icons.find(&entry.icon, side).and_then(|p| draw(&p, side));
    Some(App { id, name: entry.name, about, command, picture })
}

/// Each window program's `Categories` (`System;TerminalEmulator;`) and `Name` (the bar's
/// name item), by its niri `app_id`,
/// found as Caelestia finds it (Quickshell's `heuristicLookup`): the entry named
/// `<app_id>.desktop`, then that name in any case, then one whose `StartupWMClass` is
/// the `app_id`, then that in any case; "" when none. One read for them all.
pub fn categories(ids: &[&str]) -> Vec<(String, String, String)> {
    let files = read_entries();
    let entries: Vec<(&str, HashMap<&str, &str>)> = files.iter().map(|(id, _, text)| (id.strip_suffix(".desktop").unwrap_or(id), desktop::group(text, "Desktop Entry"))).collect();
    let find = |app_id: &str| {
        let rank = |stem: &str, keys: &HashMap<&str, &str>| {
            let class = keys.get("StartupWMClass").copied().unwrap_or("");
            match () {
                _ if stem == app_id => Some(0),
                _ if stem.eq_ignore_ascii_case(app_id) => Some(1),
                _ if class == app_id => Some(2),
                _ if class.eq_ignore_ascii_case(app_id) => Some(3),
                _ => None,
            }
        };
        let found = entries.iter().filter_map(|(stem, keys)| Some((rank(stem, keys)?, keys))).min_by_key(|f| f.0);
        let get = |key| found.and_then(|(_, keys)| keys.get(key)).map(|c| desktop::unescape(c)).unwrap_or_default();
        (get("Categories"), get("Name"))
    };
    ids.iter()
        .map(|&id| {
            let (categories, name) = if id.is_empty() { Default::default() } else { find(id) };
            (id.to_string(), categories, name)
        })
        .collect()
}

/// `TryExec`: a path, or a name found on `$PATH`.
fn on_path(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    env::var_os("PATH").is_some_and(|path| env::split_paths(&path).any(|d| d.join(program).is_file()))
}

/// Windows' filter (`Launcher.jsx` `HIDE`): uninstallers, and help, docs and
/// web pages, by whole words of the name.
fn hidden_name(name: &str) -> bool {
    const ONE: [&str; 6] = ["help", "documentation", "docs", "readme", "website", "manual"];
    const TWO: [[&str; 2]; 4] = [["read", "me"], ["web", "site"], ["release", "notes"], ["support", "center"]];
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
    (lower.starts_with("uninstall") && words.first() == Some(&"uninstall")) || words.iter().any(|w| ONE.contains(w)) || words.windows(2).any(|pair| TWO.iter().any(|t| pair == t))
}

/// One of the shell's own notes, in `$XDG_STATE_HOME/mp-shell`.
pub fn state(name: &str) -> PathBuf {
    desktop::xdg("XDG_STATE_HOME", ".local/state").join("mp-shell").join(name)
}

/// Writes a note whole or not at all (`mp_save`), its folder made first.
pub fn save(path: &Path, text: String) {
    if let Err(e) = mp_save::save(path, text) {
        eprintln!("mp-shell: {}: {e}", path.display());
    }
}

/// The launch counts: `launches`, a `count<TAB>id` line each (Windows'
/// `launcher:counts:v1`).
fn counts_file() -> PathBuf {
    state("launches")
}

fn counts() -> HashMap<String, u32> {
    let file = fs::read_to_string(counts_file()).unwrap_or_default();
    file.lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, id)| Some((id.to_string(), n.parse().ok()?))).collect()
}

/// One more launch of `id`.
pub fn count(id: &str) {
    let mut all = counts();
    *all.entry(id.to_string()).or_default() += 1;
    save(&counts_file(), all.iter().map(|(id, n)| format!("{n}\t{id}\n")).collect());
}

/// The icon theme's program pictures, one folder listing each, read once per
/// open: hicolor (no theme is set here, so the spec's fallback is the theme) in
/// `~/.icons` and each data dir's `icons`, by name; then `/usr/share/pixmaps`.
struct Icons {
    /// A name's files, each with its folder's size (None: `scalable`).
    files: HashMap<String, Vec<(Option<u32>, PathBuf)>>,
}

impl Icons {
    fn read() -> Self {
        let mut files: HashMap<String, Vec<(Option<u32>, PathBuf)>> = HashMap::new();
        let bases = std::iter::once(desktop::home().join(".icons")).chain(desktop::data_dirs().into_iter().map(|d| d.join("icons")));
        for theme in bases.map(|b| b.join("hicolor")) {
            for e in fs::read_dir(&theme).into_iter().flatten().flatten() {
                let dir = e.file_name().to_string_lossy().into_owned();
                // `24x24`, `scalable`; not `24x24@2` (a scaled screen's), not `symbolic`.
                let size = match dir.split_once('x') {
                    Some((n, _)) if !dir.contains('@') => n.parse().ok(),
                    _ if dir == "scalable" => None,
                    _ => continue,
                };
                for f in fs::read_dir(e.path().join("apps")).into_iter().flatten().flatten() {
                    let path = f.path();
                    if let (Some(name), Some("png" | "svg")) = (path.file_stem(), path.extension().and_then(|x| x.to_str())) {
                        files.entry(name.to_string_lossy().into_owned()).or_default().push((size, path));
                    }
                }
            }
        }
        Self { files }
    }

    /// `Icon=`'s file for `side`: a path as it is; else the theme's closest (an
    /// exact size, else an SVG, else the smallest PNG over the size, else one of
    /// unknown size, else the largest under); else `/usr/share/pixmaps`.
    fn find(&self, icon: &str, side: u32) -> Option<PathBuf> {
        if icon.starts_with('/') {
            return Some(PathBuf::from(icon));
        }
        let rank = |(size, path): &&(Option<u32>, PathBuf)| {
            let svg = path.extension().is_some_and(|x| x == "svg");
            match *size {
                Some(s) if s == side => (0, 0),
                _ if svg => (1, 0),
                Some(s) if s > side => (2, s),
                None => (3, 0),
                Some(s) => (4, u32::MAX - s),
            }
        };
        if let Some(best) = self.files.get(icon).and_then(|f| f.iter().min_by_key(rank)) {
            return Some(best.1.clone());
        }
        ["svg", "png"].iter().map(|x| Path::new("/usr/share/pixmaps").join(format!("{icon}.{x}"))).find(|p| p.is_file())
    }
}

/// A program's picture by its icon name or file (a notice's `app_icon`), `side`
/// square and cut round: the theme looked up on each call, and the file it found.
pub fn picture(icon: &str, side: u32) -> Option<(PathBuf, image::Handle)> {
    let icon = icon.strip_prefix("file://").unwrap_or(icon);
    if icon.is_empty() {
        return None;
    }
    let path = Icons::read().find(icon, side)?;
    let picture = draw(&path, side)?;
    Some((path, picture))
}

/// A picture file drawn once, `side` square and centred, in its own colours, cut
/// into a circle (his call 2026-10-30, strip and Start menu: as the round pills).
pub fn draw(path: &Path, side: u32) -> Option<image::Handle> {
    let data = fs::read(path).ok()?;
    let mut out = Pixmap::new(side, side)?;
    let fit = |w: f32, h: f32| {
        let scale = side as f32 / w.max(h);
        Transform::from_scale(scale, scale).post_translate((side as f32 - w * scale) / 2.0, (side as f32 - h * scale) / 2.0)
    };
    if path.extension().is_some_and(|x| x == "svg") {
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
        resvg::render(&tree, fit(tree.size().width(), tree.size().height()), &mut out.as_mut());
    } else {
        let mut png = Pixmap::decode_png(&data).ok()?;
        // Halved while over twice the size: one big step down skips pixels.
        while png.width() >= 2 * side && png.height() >= 2 * side {
            let mut half = Pixmap::new(png.width() / 2, png.height() / 2)?;
            let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
            half.draw_pixmap(0, 0, png.as_ref(), &paint, Transform::from_scale(0.5, 0.5), None);
            png = half;
        }
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        out.draw_pixmap(0, 0, png.as_ref(), &paint, fit(png.width() as f32, png.height() as f32), None);
    }
    let half = side as f32 / 2.0;
    let mut round = Mask::new(side, side)?;
    round.fill_path(&PathBuilder::from_circle(half, half, half)?, FillRule::Winding, true, Transform::identity());
    out.apply_mask(&round);
    let pixels = out.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Some(image::Handle::from_rgba(side, side, pixels.collect::<Vec<u8>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_names() {
        assert!(hidden_name("Uninstall Steam"));
        assert!(hidden_name("GIMP Help"));
        assert!(hidden_name("Read Me"));
        assert!(!hidden_name("Helper"));
        assert!(!hidden_name("Firefox"));
    }
}
