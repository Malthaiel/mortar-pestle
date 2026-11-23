//! Where a page's links go (M&P Notes plan, step 1 piece B): a `[[link]]` or a page
//! link by its path in the vault (from the vault's top, from the page's own folder,
//! then the end of a longer path), then by a page's name (the nearest when several
//! share it), then by an alias in a page's frontmatter (the plan's order); case not
//! minded, a page's `.md` optional, as Obsidian matches them.

use std::collections::HashMap;
use std::io::BufRead;
use std::path::{Component, Path, PathBuf};

use crate::doc::Target;

#[derive(Default)]
pub struct Index {
    root: PathBuf,
    /// The path from the vault's top, lower case, `/` between, a page without `.md`.
    paths: HashMap<String, PathBuf>,
    /// A page's name (a file's with its end).
    names: HashMap<String, Vec<PathBuf>>,
    aliases: HashMap<String, PathBuf>,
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

    /// Each page's frontmatter aliases added (`aliases` reads them, off the window's thread).
    pub fn set_aliases(&mut self, aliases: Vec<(String, PathBuf)>) {
        self.aliases = aliases.into_iter().map(|(a, p)| (a.to_lowercase(), p)).collect();
    }

    /// The pages, for `aliases`.
    pub fn pages(&self) -> Vec<PathBuf> {
        self.paths.values().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))).cloned().collect()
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
            return self.paths.iter().filter(|(p, _)| p.ends_with(&end)).min_by_key(|(p, _)| p.len()).map(|(_, f)| f.clone()).or_else(|| self.aliases.get(&k).cloned());
        }
        if let Some(found) = self.names.get(&k) {
            // Several of one name: the one beside the page, else the shortest path.
            let here = from.parent();
            return found.iter().find(|f| f.parent() == here).or_else(|| found.iter().min_by_key(|f| f.as_os_str().len())).cloned();
        }
        self.aliases.get(&k).cloned()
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

/// Every page's aliases, read from its frontmatter only (a few lines a page).
pub fn aliases(pages: Vec<PathBuf>) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for p in pages {
        let Ok(f) = std::fs::File::open(&p) else { continue };
        let mut lines = std::io::BufReader::new(f).lines().map_while(Result::ok);
        if lines.next().as_deref().map(str::trim_end) != Some("---") {
            continue;
        }
        let front: Vec<String> = lines.take_while(|l| !matches!(l.trim_end(), "---" | "...")).collect();
        out.extend(frontmatter_aliases(&front).into_iter().map(|a| (a, p.clone())));
    }
    out
}

/// `aliases:` (or Obsidian's old `alias:`) as a list under it, `[a, b]`, or one word.
fn frontmatter_aliases(front: &[String]) -> Vec<String> {
    let unquote = |s: &str| s.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
    let mut out = Vec::new();
    let mut list = false;
    for l in front {
        if list {
            if let Some(item) = l.trim_start().strip_prefix("- ") {
                out.push(unquote(item));
                continue;
            }
            list = false;
        }
        let Some(v) = l.strip_prefix("aliases:").or_else(|| l.strip_prefix("alias:")) else { continue };
        let v = v.trim();
        match v.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            _ if v.is_empty() => list = true,
            Some(inner) => out.extend(inner.split(',').map(unquote)),
            None => out.push(unquote(v)),
        }
    }
    out.retain(|a| !a.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_path_name_alias() {
        let root = Path::new("/v");
        let files = ["/v/Knowledge/Plans/Linux Native Apps.md", "/v/Knowledge/Plans/A.md", "/v/Other/A.md", "/v/CLAUDE.md", "/v/pics/image.png"];
        let mut ix = Index::new(root, files.map(PathBuf::from));
        ix.set_aliases(vec![("Native Apps".into(), PathBuf::from(files[0]))]);
        let from = Path::new("/v/Other/Page.md");
        let f = |t: &str| ix.find(t, from).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(f("Knowledge/Plans/Linux Native Apps").as_deref(), Some(files[0]));
        assert_eq!(f("knowledge/plans/linux native apps.md").as_deref(), Some(files[0]), "case and .md");
        assert_eq!(f("Plans/Linux Native Apps").as_deref(), Some(files[0]), "a path's end");
        assert_eq!(f("../Knowledge/Plans/A").as_deref(), Some(files[1]), "from the page's folder");
        assert_eq!(f("A").as_deref(), Some(files[2]), "the one beside the page");
        assert_eq!(f("Linux Native Apps").as_deref(), Some(files[0]), "by name");
        assert_eq!(f("native apps").as_deref(), Some(files[0]), "by alias");
        assert_eq!(f("image.png").as_deref(), Some(files[4]));
        assert_eq!(f("Nowhere"), None);
        let d = ix.dests(&[Target::Page { page: "".into(), heading: Some("Top".into()) }, Target::Page { page: "CLAUDE".into(), heading: Some("Vault".into()) }], from);
        assert_eq!(d, [Dest::Here("Top".into()), Dest::File(PathBuf::from("/v/CLAUDE.md"), Some("Vault".into()))]);
    }

    #[test]
    fn frontmatter_alias_shapes() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(frontmatter_aliases(&s(&["Type: Plan", "aliases:", "  - \"M&P Notes\"", "  - md viewer", "Source: x"])), ["M&P Notes", "md viewer"]);
        assert_eq!(frontmatter_aliases(&s(&["aliases: [a, 'b']"])), ["a", "b"]);
        assert_eq!(frontmatter_aliases(&s(&["alias: one"])), ["one"]);
    }
}
