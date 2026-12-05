//! A vault's folders and pages as Obsidian's side list shows them: folders first, then
//! the files, each A to Z as people count (`crate::sort::natural`); `.md` pages (shown
//! without their end), pictures and PDFs; dot-folders (`.obsidian`, `.trash`) and every
//! other file left out. The list of vaults: `~/.config/mp-notes/vaults`, one folder a
//! line (nothing personal in the code). Moved here from Notes (Right Panel Split step 3,
//! 2026-11-26): the shell's right panel finds a page's vault and its links the same way.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a file is.
pub use super::{Kind, kind};

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub kind: Kind,
}

/// A file's name as the side list shows it: a page without its `.md`.
pub fn shown(name: &str, kind: Kind) -> String {
    match kind {
        Kind::Page => name[..name.len() - 3].to_string(),
        _ => name.to_string(),
    }
}

/// A folder's own name (a vault's in the switcher).
pub fn name(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}

/// Every folder and file under `root`, depth first, in the side list's order.
pub fn read(root: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    walk(root, 0, &mut out, &mut HashSet::new());
    out
}

fn walk(folder: &Path, depth: usize, out: &mut Vec<Entry>, seen: &mut HashSet<PathBuf>) {
    // A linked folder met before (a link back up) is listed, not read again.
    if !seen.insert(std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())) {
        return;
    }
    let Ok(read) = std::fs::read_dir(folder) else { return };
    let mut here: Vec<(String, Entry)> = read
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let path = e.path();
            let dir = match e.file_type() {
                Ok(t) if t.is_symlink() => path.is_dir(),
                Ok(t) => t.is_dir(),
                Err(_) => false,
            };
            let kind = if dir { Kind::Folder } else { kind(&path)? };
            Some((name.to_lowercase(), Entry { name: shown(&name, kind), path, depth, kind }))
        })
        .collect();
    here.sort_by(|(a, x), (b, y)| (y.kind == Kind::Folder).cmp(&(x.kind == Kind::Folder)).then_with(|| crate::sort::natural(a, b)));
    for (_, e) in here {
        let sub = (e.kind == Kind::Folder).then(|| e.path.clone());
        out.push(e);
        if let Some(sub) = sub {
            walk(&sub, depth + 1, out, seen);
        }
    }
}

/// A new page's file in `folder`: Obsidian's first free name, "Untitled", "Untitled 1",
/// "Untitled 2"...
pub fn untitled(folder: &Path) -> PathBuf {
    (0..).map(|n| folder.join(if n == 0 { "Untitled.md".to_string() } else { format!("Untitled {n}.md") })).find(|p| !p.exists()).unwrap_or_else(|| folder.join("Untitled.md"))
}

/// What a new page starts with (his asks 2026-12-05: every page made gets properties, so
/// the right panel's top box always has some): Obsidian's front matter with `created`, `at`
/// written as Obsidian writes a date and time (`2026-12-05T13:45`), and Obsidian's own
/// `tags` and `aliases`, empty. No file place: it would go stale when the file moves.
pub fn fresh(at: &libc::tm) -> String {
    format!("---\ncreated: {:04}-{:02}-{:02}T{:02}:{:02}\ntags: []\naliases: []\n---\n", at.tm_year + 1900, at.tm_mon + 1, at.tm_mday, at.tm_hour, at.tm_min)
}

/// What is watched: the vault's own folder and every folder in it.
pub fn folders(root: &Path, tree: &[Entry]) -> Vec<PathBuf> {
    std::iter::once(root.to_path_buf()).chain(tree.iter().filter(|e| e.kind == Kind::Folder).map(|e| e.path.clone())).collect()
}

fn list_file() -> PathBuf {
    crate::colours::config_dir().join("mp-notes/vaults")
}

/// The vaults, in the list's order.
pub fn vaults() -> Vec<PathBuf> {
    std::fs::read_to_string(list_file()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(PathBuf::from).collect()).unwrap_or_default()
}

/// The vault holding `path` (the deepest, for one inside another), else its own folder.
pub fn root(vaults: &[PathBuf], path: &Path) -> Option<PathBuf> {
    vaults.iter().filter(|v| path.starts_with(v)).max_by_key(|v| v.as_os_str().len()).cloned().or_else(|| path.parent().map(Path::to_path_buf))
}

/// A new vault at the list's end.
pub fn add(folder: &Path) -> std::io::Result<()> {
    let file = list_file();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let open = std::fs::read_to_string(&file).is_ok_and(|t| !t.is_empty() && !t.ends_with('\n'));
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(f, "{}{}", if open { "\n" } else { "" }, folder.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_list_order() {
        let d = std::env::temp_dir().join(format!("mp-notes-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for f in ["b", "a/z", ".obsidian", "folder10", "folder2"] {
            std::fs::create_dir_all(d.join(f)).unwrap();
        }
        for f in ["page10.md", "page2.md", "Photo.PNG", "paper.pdf", "notes.txt", ".hidden.md", "a/z/deep.md", ".obsidian/app.md"] {
            std::fs::write(d.join(f), "").unwrap();
        }
        let got: Vec<(usize, String, Kind)> = read(&d).into_iter().map(|e| (e.depth, e.name, e.kind)).collect();
        let want = [
            (0, "a", Kind::Folder),
            (1, "z", Kind::Folder),
            (2, "deep", Kind::Page),
            (0, "b", Kind::Folder),
            (0, "folder2", Kind::Folder),
            (0, "folder10", Kind::Folder),
            (0, "page2", Kind::Page),
            (0, "page10", Kind::Page),
            (0, "paper.pdf", Kind::Other),
            (0, "Photo.PNG", Kind::Picture),
        ];
        assert_eq!(got, want.map(|(d, n, k)| (d, n.to_string(), k)));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_new_page_reads_its_created_as_a_date_and_time() {
        // SAFETY: a zeroed tm is a valid plain struct; only the fields read are set.
        let mut at: libc::tm = unsafe { std::mem::zeroed() };
        (at.tm_year, at.tm_mon, at.tm_mday, at.tm_hour, at.tm_min) = (126, 11, 5, 9, 7);
        let doc = crate::page::doc::read(&fresh(&at));
        let keys: Vec<_> = doc.details.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, ["created", "tags", "aliases"]);
        assert_eq!(doc.details[1].kind, crate::page::props::Kind::Tags);
        assert_eq!(doc.details[2].kind, crate::page::props::Kind::Aliases);
        assert_eq!(doc.details[0].kind, crate::page::props::Kind::DateTime, "{}", fresh(&at));
        assert!(doc.blocks.is_empty(), "the front matter is not words on the page");
    }

    #[test]
    fn untitled_names() {
        let d = std::env::temp_dir().join(format!("mp-notes-untitled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(untitled(&d), d.join("Untitled.md"));
        std::fs::write(d.join("Untitled.md"), "").unwrap();
        std::fs::write(d.join("Untitled 2.md"), "").unwrap();
        assert_eq!(untitled(&d), d.join("Untitled 1.md"));
        std::fs::write(d.join("Untitled 1.md"), "").unwrap();
        assert_eq!(untitled(&d), d.join("Untitled 3.md"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
