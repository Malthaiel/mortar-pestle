//! freedesktop's shared files, read the specs' way: the base folders (XDG Base
//! Directory 0.8), and the desktop entries (Desktop Entry 1.5) the programs bring:
//! where they live and each one's id, a group's keys, the string escapes, and the
//! `Exec` line made the words that start the program, with files or without. The
//! Start menu's reader (`apps/shell/src/apps.rs`) and the File Explorer's (`open`)
//! made one (M&P Notes plan step 1, his pick "Fix in this chat", 2026-11-22).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::portal;

/// `$HOME` (`/` when unset).
pub fn home() -> PathBuf {
    std::env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// `$XDG_<…>` when set, else `~/<default>` (`xdg("XDG_STATE_HOME", ".local/state")`).
pub fn xdg(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(default))
}

/// `$XDG_RUNTIME_DIR` (`/tmp` when unset): notes that go at log-out. `mp-tap` and the
/// replay engine read it themselves: they don't link mp-ui (no window kit in the player).
pub fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// `$XDG_DATA_HOME`, then `$XDG_DATA_DIRS` (the spec's default when unset): where
/// desktop entries, icon themes and the type files live, the user's first.
pub fn data_dirs() -> Vec<PathBuf> {
    let rest = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(xdg("XDG_DATA_HOME", ".local/share")).chain(rest.split(':').filter(|d| !d.is_empty()).map(PathBuf::from)).collect()
}

/// Every desktop entry with its id (`firefox.desktop`; one in a sub-folder joins the
/// folder with `-`), the first of an id winning, even a Hidden one (it hides the rest).
pub fn entries() -> Vec<(String, PathBuf)> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for dir in data_dirs() {
        let mut walk = vec![(dir.join("applications"), String::new())];
        while let Some((dir, prefix)) = walk.pop() {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = e.path();
                if path.is_dir() {
                    walk.push((path, format!("{prefix}{name}-")));
                } else if name.ends_with(".desktop") && seen.insert(prefix.clone() + &name) {
                    found.push((prefix.clone() + &name, path));
                }
            }
        }
    }
    found
}

/// One `[group]`'s keys of an ini-style text (`Desktop Entry`, `mimeapps.list`'s
/// `Default Applications`): the first of a key wins, `#` lines are skipped, locale
/// variants keep their `[xx]` (and go unused).
pub fn group<'a>(text: &'a str, name: &str) -> HashMap<&'a str, &'a str> {
    let mut keys = HashMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if let Some(g) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = g == name;
        } else if inside
            && !line.starts_with('#')
            && let Some((k, v)) = line.split_once('=')
        {
            keys.entry(k.trim()).or_insert(v.trim());
        }
    }
    keys
}

/// A string value's escapes: `\s \n \t \r \\`.
pub fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.extend(chars.next().map(|e| match e {
            's' => ' ',
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            other => other,
        }));
    }
    out
}

/// What starts an entry's program.
pub struct Entry {
    pub file: PathBuf,
    pub exec: String,
    pub name: String,
    pub icon: String,
    pub terminal: bool,
}

impl Entry {
    /// An entry's program from its `[Desktop Entry]` keys: none when it is Hidden or
    /// has no `Exec`.
    pub fn from_keys(file: PathBuf, keys: &HashMap<&str, &str>) -> Option<Self> {
        if keys.get("Hidden") == Some(&"true") {
            return None;
        }
        let exec = unescape(keys.get("Exec").filter(|e| !e.is_empty())?);
        let get = |k: &str| keys.get(k).map(|v| unescape(v)).unwrap_or_default();
        Some(Self { exec, name: get("Name"), icon: get("Icon"), terminal: keys.get("Terminal") == Some(&"true"), file })
    }

    /// The entry with id `id` (`firefox.desktop`) read, from the list `entries` gave.
    pub fn find(id: &str, among: &[(String, PathBuf)]) -> Option<Self> {
        let (_, file) = among.iter().find(|(i, _)| i == id)?;
        let text = std::fs::read_to_string(file).ok()?;
        Self::from_keys(file.clone(), &group(&text, "Desktop Entry"))
    }

    /// Its `Exec` takes several files at once (`%F`, `%U`).
    pub fn takes_many(&self) -> bool {
        let mut many = false;
        words(&self.exec, |code| {
            many |= matches!(code, 'F' | 'U');
            Vec::new()
        });
        many
    }

    /// The words that start it on `files` (none: the program alone, the Start
    /// menu's start): `%f` / `%u` the first file (its path / `file://` address), `%F`
    /// / `%U` every file, `%i` the icon (`--icon <name>`), `%c` its name, `%k` its
    /// own file, other codes nothing; the files at the end when no code takes them
    /// (GIO's way); inside foot when `Terminal=true`.
    pub fn command(&self, files: &[PathBuf]) -> Vec<String> {
        let paths = files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        self.fill(paths, files.iter().map(|p| portal::address(p)).collect())
    }

    /// The words that start it on one web address (`https:`, `mailto:`): every file
    /// code takes the address as it is, as GIO hands a browser a link (Notes' links,
    /// M&P Notes step 1 piece B).
    pub fn command_address(&self, address: &str) -> Vec<String> {
        self.fill(vec![address.into()], vec![address.into()])
    }

    /// `command`'s words: `paths` for `%f` / `%F`, `addresses` for `%u` / `%U`.
    fn fill(&self, paths: Vec<String>, addresses: Vec<String>) -> Vec<String> {
        let mut taken = false;
        let mut out = words(&self.exec, |code| match code {
            'f' | 'F' | 'u' | 'U' => {
                taken = true;
                let n = if matches!(code, 'f' | 'u') { 1 } else { paths.len() };
                if matches!(code, 'f' | 'F') { paths.iter().take(n).cloned().collect() } else { addresses.iter().take(n).cloned().collect() }
            }
            'i' if !self.icon.is_empty() => vec!["--icon".into(), self.icon.clone()],
            'c' => vec![self.name.clone()],
            'k' => vec![self.file.to_string_lossy().into_owned()],
            _ => Vec::new(),
        });
        if !taken {
            out.extend(paths);
        }
        if self.terminal {
            out.insert(0, "foot".into());
        }
        out
    }
}

/// `Exec` split by the spec's quoting: spaces part the words, "double quotes" keep
/// spaces (a backslash in them keeps the next character, a `%` in them is a `%`);
/// outside quotes `%%` is a `%` and each other field code is what `code` gives for
/// it, its first word joining the word it sits in, the rest words of their own.
fn words(line: &str, mut code: impl FnMut(char) -> Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut any) = (false, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => word.extend(chars.next()),
            ' ' | '\t' if !quoted => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            '%' if !quoted => match chars.next() {
                Some('%') => word.push('%'),
                Some(c) => {
                    let mut given = code(c).into_iter();
                    word.extend(given.next());
                    for w in given {
                        out.push(std::mem::replace(&mut word, w));
                    }
                }
                None => {}
            },
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(exec: &str) -> Entry {
        Entry { file: PathBuf::from("/x.desktop"), exec: exec.into(), name: "X".into(), icon: String::new(), terminal: false }
    }

    #[test]
    fn started_alone() {
        assert_eq!(entry("/usr/lib/firefox/firefox %u").command(&[]), ["/usr/lib/firefox/firefox"]);
        assert_eq!(entry("foot --server").command(&[]), ["foot", "--server"]);
        assert_eq!(entry(r#"sh -c "echo \"a b\" \$HOME" %F"#).command(&[]), ["sh", "-c", r#"echo "a b" $HOME"#]);
        assert_eq!(entry("app --file=%f 100%%").command(&[]), ["app", "--file=", "100%"]);
        assert_eq!(entry(r#"app "" x "50%""#).command(&[]), ["app", "", "x", "50%"]);
        assert_eq!(entry("app %c %k %i").command(&[]), ["app", "X", "/x.desktop"]);
        assert_eq!(Entry { icon: "app".into(), ..entry("app %i") }.command(&[]), ["app", "--icon", "app"]);
    }

    #[test]
    fn started_on_files() {
        let d = entry("mpv --player-operation-mode=pseudo-gui -- %U");
        assert_eq!(d.command(&["/a b.mkv".into()]), ["mpv", "--player-operation-mode=pseudo-gui", "--", "file:///a%20b.mkv"]);
        assert!(d.takes_many());
        assert_eq!(d.command(&["/a.mkv".into(), "/b.mkv".into()])[3..], ["file:///a.mkv", "file:///b.mkv"]);
        let d = entry("viewer %f");
        assert!(!d.takes_many());
        assert_eq!(d.command(&["/a.png".into(), "/b.png".into()]), ["viewer", "/a.png"]);
        assert_eq!(entry("app --in=%F").command(&["/a".into(), "/b".into()]), ["app", "--in=/a", "/b"]);
        assert_eq!(Entry { terminal: true, ..entry("vim") }.command(&["/n.txt".into()]), ["foot", "vim", "/n.txt"]);
    }

    #[test]
    fn entry_group() {
        let file = "[Desktop Entry]\nName=Foot\nName[de]=Fuß\nComment=A\\sterminal\n# x=y\n[Desktop Action new]\nName=New\n";
        let keys = group(file, "Desktop Entry");
        assert_eq!(keys.get("Name"), Some(&"Foot"));
        assert_eq!(unescape(keys["Comment"]), "A terminal");
        assert!(!keys.contains_key("# x"));
        assert_eq!(group(file, "Desktop Action new").get("Name"), Some(&"New"));
    }
}
