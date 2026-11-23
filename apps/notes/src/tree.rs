//! A vault's folders and pages as Obsidian's side list shows them: folders first, then
//! the files, each A to Z as people count (`mp_ui::sort::natural`); `.md` pages (shown
//! without their end), pictures and PDFs; dot-folders (`.obsidian`, `.trash`) and every
//! other file left out. The list of vaults: `~/.config/mp-notes/vaults`, one folder a
//! line (nothing personal in the code).

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Page,
    /// A picture Notes draws itself (PNG, JPEG, SVG).
    Picture,
    /// A file its usual app opens (a PDF, other pictures).
    Other,
}

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub kind: Kind,
}

/// What a file is by its end; none: not shown.
pub fn kind(path: &Path) -> Option<Kind> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "md" => Some(Kind::Page),
        "png" | "jpg" | "jpeg" | "svg" => Some(Kind::Picture),
        "pdf" | "gif" | "webp" | "bmp" | "avif" => Some(Kind::Other),
        _ => None,
    }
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
    here.sort_by(|(a, x), (b, y)| (y.kind == Kind::Folder).cmp(&(x.kind == Kind::Folder)).then_with(|| mp_ui::sort::natural(a, b)));
    for (_, e) in here {
        let sub = (e.kind == Kind::Folder).then(|| e.path.clone());
        out.push(e);
        if let Some(sub) = sub {
            walk(&sub, depth + 1, out, seen);
        }
    }
}

/// What is watched: the vault's own folder and every folder in it.
pub fn folders(root: &Path, tree: &[Entry]) -> Vec<PathBuf> {
    std::iter::once(root.to_path_buf()).chain(tree.iter().filter(|e| e.kind == Kind::Folder).map(|e| e.path.clone())).collect()
}

fn list_file() -> PathBuf {
    mp_ui::colours::config_dir().join("mp-notes/vaults")
}

/// The vaults, in the list's order.
pub fn vaults() -> Vec<PathBuf> {
    std::fs::read_to_string(list_file()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(PathBuf::from).collect()).unwrap_or_default()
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
}
