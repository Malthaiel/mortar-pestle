//! Where a page's links go (M&P Notes plan, step 1 piece B): a `[[link]]` or a page
//! link by its path in the vault (from the vault's top, from the page's own folder,
//! then the end of a longer path), then by a page's name (the nearest when several
//! share it); case not minded, a page's `.md` optional, as Obsidian matches them. Not
//! by a frontmatter alias: Obsidian draws `[[an alias]]` as a missing link (seen on
//! 1.15.1, 2026-11-22, his call to match it).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use crate::page::doc::Target;

#[derive(Default)]
pub struct Index {
    root: PathBuf,
    /// The path from the vault's top, lower case, `/` between, a page without `.md`.
    paths: HashMap<String, PathBuf>,
    /// A page's name (a file's with its end).
    names: HashMap<String, Vec<PathBuf>>,
}

/// Where a link goes, as the page draws and follows it.
#[derive(Debug, Clone, PartialEq)]
pub enum Dest {
    /// A page (or picture, or other file) in the vault, a heading in it.
    File(PathBuf, Option<String>),
    /// This page's heading.
    Here(String),
    Web(String),
    Note(usize),
    /// Nowhere: drawn dimmed, not pressable.
    Missing,
}

fn key(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/").to_lowercase();
    s.strip_suffix(".md").map(str::to_string).unwrap_or(s)
}

impl Index {
    /// The vault's files (the side list's), by path and name.
    pub fn new(root: &Path, files: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut ix = Self { root: root.to_path_buf(), ..Default::default() };
        for f in files {
            let Ok(inside) = f.strip_prefix(root) else { continue };
            ix.paths.insert(key(inside), f.clone());
            if let Some(name) = f.file_name() {
                ix.names.entry(key(Path::new(name))).or_default().push(f.clone());
            }
        }
        ix
    }

    /// Where `target`, written on the page `from`, goes.
    pub fn find(&self, target: &str, from: &Path) -> Option<PathBuf> {
        let t = target.trim().trim_start_matches("./").replace('\\', "/");
        let k = key(Path::new(&t));
        if k.is_empty() {
            return None;
        }
        if let Some(p) = self.paths.get(&k) {
            return Some(p.clone());
        }
        // From the page's own folder (`../Plans/X`, `sub/X`).
        if let Some(dir) = from.parent().and_then(|d| d.strip_prefix(&self.root).ok()) {
            let mut joined = PathBuf::new();
            for c in dir.join(&t).components() {
                match c {
                    Component::ParentDir => {
                        joined.pop();
                    }
                    Component::Normal(n) => joined.push(n),
                    _ => {}
                }
            }
            if let Some(p) = self.paths.get(&key(&joined)) {
                return Some(p.clone());
            }
        }
        if k.contains('/') {
            let end = format!("/{k}");
            return self.paths.iter().filter(|(p, _)| p.ends_with(&end)).min_by_key(|(p, _)| p.len()).map(|(_, f)| f.clone());
        }
        // Several of one name: the one beside the page, else the shortest path.
        let found = self.names.get(&k)?;
        let here = from.parent();
        found.iter().find(|f| f.parent() == here).or_else(|| found.iter().min_by_key(|f| f.as_os_str().len())).cloned()
    }

    /// Each link of a page made a place to go.
    pub fn dests(&self, links: &[Target], from: &Path) -> Vec<Dest> {
        links
            .iter()
            .map(|t| match t {
                Target::Web(a) => Dest::Web(a.clone()),
                Target::Note(n) => Dest::Note(*n),
                Target::Page { page, heading } if page.is_empty() => heading.clone().map_or(Dest::Missing, Dest::Here),
                Target::Page { page, heading } => self.find(page, from).map_or(Dest::Missing, |p| Dest::File(p, heading.clone())),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_path_and_name() {
        let root = Path::new("/v");
        let files = ["/v/Knowledge/Plans/Linux Native Apps.md", "/v/Knowledge/Plans/A.md", "/v/Other/A.md", "/v/CLAUDE.md", "/v/pics/image.png"];
        let ix = Index::new(root, files.map(PathBuf::from));
        let from = Path::new("/v/Other/Page.md");
        let f = |t: &str| ix.find(t, from).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(f("Knowledge/Plans/Linux Native Apps").as_deref(), Some(files[0]));
        assert_eq!(f("knowledge/plans/linux native apps.md").as_deref(), Some(files[0]), "case and .md");
        assert_eq!(f("Plans/Linux Native Apps").as_deref(), Some(files[0]), "a path's end");
        assert_eq!(f("../Knowledge/Plans/A").as_deref(), Some(files[1]), "from the page's folder");
        assert_eq!(f("A").as_deref(), Some(files[2]), "the one beside the page");
        assert_eq!(f("Linux Native Apps").as_deref(), Some(files[0]), "by name");
        assert_eq!(f("Native Apps"), None, "not by an alias (Obsidian's)");
        assert_eq!(f("image.png").as_deref(), Some(files[4]));
        assert_eq!(f("Nowhere"), None);
        let d = ix.dests(&[Target::Page { page: "".into(), heading: Some("Top".into()) }, Target::Page { page: "CLAUDE".into(), heading: Some("Vault".into()) }], from);
        assert_eq!(d, [Dest::Here("Top".into()), Dest::File(PathBuf::from("/v/CLAUDE.md"), Some("Vault".into()))]);
    }
}
