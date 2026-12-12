//! A page read into what Notes draws (M&P Notes plan, step 1 piece B): pulldown-cmark
//! 0.13 (CommonMark, GitHub's tables, ticks, strike and footnotes, Obsidian's
//! `[[links]]`, maths kept as written) plus Obsidian's own marks done here:
//! `==highlights==`, `#tags`, `%%comments%%` (hidden), and a single line break kept as
//! one (Obsidian's "strict line breaks" is off by default). Raw HTML, maths and mermaid
//! stay their plain text, in code. `page` draws what this reads.

use std::collections::HashMap;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use crate::page::props;

pub use pulldown_cmark::Alignment;

/// How a stretch of words looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    /// Inline code; also raw HTML and maths, shown as written.
    pub code: bool,
    /// `==highlighted==`.
    pub mark: bool,
    pub tag: bool,
    /// A footnote's number.
    pub note: bool,
    /// A picture typed as `:name:`: its text is the picture's letter (`icons`).
    pub icon: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub marks: Marks,
    /// Its place in `Doc::links`.
    pub link: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Run(Run),
    /// `![[a.png|300]]`, `![a](a.png)`: its link, the width asked, its words (the name
    /// as written: what shows while it is a page, `![[Note]]`, not a picture).
    Picture {
        link: usize,
        width: Option<f32>,
        words: String,
    },
}

pub type Line = Vec<Inline>;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Para(Line),
    /// `at`: the page's headings counted in order (`Doc::headings`).
    Heading {
        level: u8,
        line: Line,
        at: usize,
    },
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Quote(Vec<Block>),
    /// `at`: the page's code blocks counted in order (the copy button's).
    Code {
        text: String,
        at: usize,
    },
    /// `at`: the page's tables counted in order.
    Table {
        align: Vec<Alignment>,
        head: Vec<Line>,
        rows: Vec<Vec<Line>>,
        at: usize,
    },
    Rule,
    /// `> [!kind]+ Title` (piece C): its kind as Obsidian keys it (lower case, spaces as
    /// `-`), its title, whether it folds (`+` open, `-` shut) and its blocks; `at`: the
    /// page's callouts counted in order (its fold's).
    Callout {
        kind: String,
        title: Line,
        fold: Option<bool>,
        blocks: Vec<Block>,
        at: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// A tick: ticked, and the byte of its letter between the brackets in the page's own
    /// words (what a press flips: `reading`).
    pub tick: Option<(bool, usize)>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// `[[page#heading]]`, `[a](page.md#heading)`: the page as written (empty: this page).
    Page { page: String, heading: Option<String> },
    /// A web address (`https:`, `mailto:`).
    Web(String),
    /// A footnote, by its place in `Doc::notes`.
    Note(usize),
}

#[derive(Debug, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub links: Vec<Target>,
    /// Each heading's words made a key (`key`), in order.
    pub headings: Vec<String>,
    /// The footnotes in the order first referred to.
    pub notes: Vec<Vec<Block>>,
    /// The page's details (its frontmatter, piece C), in order.
    pub details: Vec<Detail>,
    /// Each of `blocks`' place in the page's words as given (bytes): the block a click
    /// turns into its words to type in (his ask 2026-11-26, typing on the page).
    pub spans: Vec<std::ops::Range<usize>>,
}

/// A page detail as drawn: its key, its kind, its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub key: String,
    pub kind: props::Kind,
    pub value: Shown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    /// Nothing written: Obsidian's faint "Empty".
    Empty,
    /// Words (a whole `[[link]]` or web address a link), or a list's items, one line each.
    Lines(Vec<Line>),
    Tick(bool),
    /// What Obsidian can't draw, as it writes it, in its warning colour.
    Warn(String),
}

/// Where a block goes while it is read: a level's own blocks, or a list's items.
enum Level {
    Quote(Vec<Block>),
    List(Option<u64>, Vec<Item>),
    Item(Option<(bool, usize)>, Vec<Block>),
    Note(String, Vec<Block>),
}

struct Table {
    align: Vec<Alignment>,
    head: Vec<Line>,
    rows: Vec<Vec<Line>>,
    row: Vec<Line>,
}

#[derive(Default)]
struct Reader {
    doc: Doc,
    levels: Vec<Level>,
    line: Option<Line>,
    bold: u32,
    italic: u32,
    strike: u32,
    mark: bool,
    link: Option<usize>,
    /// Inside `[[a#b]]` with no `|`: its words are the link as written.
    plain_wiki: bool,
    /// Inside a picture: its link and words.
    picture: Option<(usize, String)>,
    code: Option<String>,
    codes: usize,
    tables: usize,
    table: Option<Table>,
    meta: bool,
    /// The frontmatter's words, and the callouts so far.
    yaml: String,
    callouts: usize,
    numbers: HashMap<String, usize>,
    defined: HashMap<String, Vec<Block>>,
    /// The page-level block being read: its place in the words read (`spans`).
    at: std::ops::Range<usize>,
    /// The tick being read: its letter's byte in the page's own words.
    tick_at: usize,
    /// A tick of Obsidian's own (`[~]`, `custom_tick`) opens the next item: its letter's
    /// byte; and the words read up to `cut` are the tick's, not the item's.
    custom: Option<usize>,
    cut: usize,
}

/// A page's words read.
pub fn read(source: &str) -> Doc {
    let (text, moved) = uncomment(source);
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS | Options::ENABLE_MATH | Options::ENABLE_WIKILINKS;
    let mut r = Reader::default();
    let mut depth = 0usize;
    for (mut event, range) in Parser::new_ext(&text, options).into_offset_iter() {
        // A page-level block starts (or a rule stands alone): the place its block takes.
        if depth == 0 && !matches!(event, Event::End(_)) {
            r.at = range.clone();
        }
        match &mut event {
            // `[ ]`, after up to 3 spaces.
            Event::TaskListMarker(_) => r.tick_at = place(&moved, range.start + text[range.clone()].find('[').unwrap_or(0) + 1),
            Event::Start(Tag::Item) => {
                if let Some((letter, cut)) = custom_tick(&text[range.start..]) {
                    r.custom = Some(place(&moved, range.start + letter));
                    r.cut = range.start + cut;
                }
            }
            Event::Text(t) if range.start < r.cut => {
                if range.end <= r.cut {
                    continue;
                }
                *t = t.get(r.cut - range.start..).unwrap_or_default().to_string().into();
            }
            _ => {}
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
        r.event(event);
    }
    r.flush();
    let mut doc = r.doc;
    // Back to the page's own words, past its hidden comments (an end is the byte after
    // its last, so a comment right after a block stays out of it).
    for span in &mut doc.spans {
        let end = if span.end > span.start { place(&moved, span.end - 1) + 1 } else { place(&moved, span.end) };
        *span = place(&moved, span.start)..end;
    }
    let mut notes: Vec<(usize, Vec<Block>)> = r.defined.into_iter().map(|(label, blocks)| (r.numbers.get(&label).copied().unwrap_or(usize::MAX), blocks)).collect();
    notes.sort_by_key(|(n, _)| *n);
    doc.notes = notes.into_iter().map(|(_, b)| b).collect();
    doc.details = props::read(&r.yaml).into_iter().map(|p| detail(p, &mut doc.links)).collect();
    doc
}

/// A detail's value made what is drawn, its links added to `links`.
fn detail(p: props::Prop, links: &mut Vec<Target>) -> Detail {
    use props::{Kind, Value};
    let kind = props::kind(&p.key, &p.value);
    let words = |t: String| vec![Inline::Run(Run { text: t, marks: Marks::default(), link: None })];
    let items: Vec<Value> = match p.value {
        Value::List(items) => items,
        Value::Null => Vec::new(),
        // A tag list written as words: `tags: a, b` or `tags: a b`.
        Value::Text(t) if kind == Kind::Tags => t.split([',', ' ']).filter(|w| !w.is_empty()).map(|w| Value::Text(w.into())).collect(),
        v => vec![v],
    };
    let text = |v: &Value| match v {
        Value::Text(t) | Value::Number(t) => t.clone(),
        other => props::json(other),
    };
    let value = match (kind, &items[..]) {
        (_, []) => Shown::Empty,
        (Kind::Unknown, _) => Shown::Warn(match &items[..] {
            [one] => props::json(one),
            all => props::json(&Value::List(all.to_vec())),
        }),
        (Kind::Checkbox, [Value::Bool(b)]) => Shown::Tick(*b),
        (Kind::Date | Kind::DateTime, [v]) => Shown::Lines(vec![words(props::shown_date(&text(v)))]),
        // Obsidian's tag pills show the name without its `#`.
        (Kind::Tags, all) => Shown::Lines(all.iter().map(|v| words(text(v).trim_start_matches('#').to_string())).collect()),
        (_, all) => Shown::Lines(all.iter().map(|v| value_line(&text(v), links)).collect()),
    };
    Detail { key: p.key, kind, value }
}

/// A detail's words: a whole `[[link]]` or web address a link (Obsidian's), else as written.
fn value_line(t: &str, links: &mut Vec<Target>) -> Line {
    let (shown, target) = if let Some(inside) = t.strip_prefix("[[").and_then(|r| r.strip_suffix("]]")).filter(|i| !i.contains("]]")) {
        let (dest, alias) = inside.split_once('|').map_or((inside, None), |(d, a)| (d, Some(a)));
        let shown = alias.map(str::to_string).unwrap_or_else(|| match dest.split_once('#') {
            Some(("", h)) => h.to_string(),
            Some((page, h)) => format!("{page} > {}", h.replace('#', " > ")),
            None => dest.to_string(),
        });
        (shown, Some(target(dest, LinkType::WikiLink { has_pothole: alias.is_some() })))
    } else if let Some((len, address)) = web(t).filter(|(len, _)| *len == t.len()) {
        (t[..len].to_string(), Some(Target::Web(address)))
    } else {
        (t.to_string(), None)
    };
    let link = target.map(|t| {
        links.push(t);
        links.len() - 1
    });
    vec![Inline::Run(Run { text: glue(&shown, false), marks: Marks::default(), link })]
}

/// A quote whose first words are `[!kind]`, `[!kind]+` or `[!kind]-` (then a space or the
/// line's end) made a callout, as Obsidian 1.15.1 reads one (`Kue` and `rfe` in its
/// `app.js`): the kind up to a `|`, the rest of that first line its title (none: the
/// kind's name, `-` as spaces, its first letter capital), the rest its blocks.
fn callout(mut blocks: Vec<Block>, count: &mut usize) -> Block {
    let Some(Block::Para(line)) = blocks.first() else { return Block::Quote(blocks) };
    let Some(Inline::Run(first)) = line.first().filter(|i| matches!(i, Inline::Run(r) if !r.marks.code && r.link.is_none())) else { return Block::Quote(blocks) };
    let Some((inner, after)) = first.text.strip_prefix("[!").and_then(|r| r.split_once(']')) else { return Block::Quote(blocks) };
    let (fold, rest) = match after.chars().next() {
        Some('+') => (Some(true), &after[1..]),
        Some('-') => (Some(false), &after[1..]),
        _ => (None, after),
    };
    if inner.is_empty() || !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return Block::Quote(blocks);
    }
    let kind = inner.split('|').next().unwrap_or_default().trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
    let rest = rest.to_string();
    let Block::Para(mut line) = blocks.remove(0) else { return Block::Quote(blocks) };
    if let Some(Inline::Run(r)) = line.first_mut() {
        r.text = rest;
    }
    // The title: the words up to the first line's end; what follows starts the blocks.
    let cut = line.iter().position(|i| matches!(i, Inline::Run(r) if r.text.contains('\n'))).unwrap_or(line.len());
    let mut after: Line = line.split_off(cut);
    if let Some(Inline::Run(r)) = after.first_mut()
        && let Some((head, tail)) = r.text.split_once('\n')
    {
        let head = head.to_string();
        r.text = tail.to_string();
        line.push(Inline::Run(Run { text: head, ..r.clone() }));
    }
    if let Some(Inline::Run(r)) = line.first_mut() {
        r.text = r.text.trim_start().to_string();
    }
    line.retain(|i| !matches!(i, Inline::Run(r) if r.text.is_empty()));
    after.retain(|i| !matches!(i, Inline::Run(r) if r.text.is_empty()));
    if !after.is_empty() {
        blocks.insert(0, Block::Para(after));
    }
    let title = if line.is_empty() {
        let name = kind.replace('-', " ");
        let mut c = name.chars();
        let name = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        vec![Inline::Run(Run { text: name, marks: Marks::default(), link: None })]
    } else {
        line
    };
    *count += 1;
    Block::Callout { kind, title, fold, blocks, at: *count - 1 }
}

impl Reader {
    fn event(&mut self, event: Event) {
        if self.meta {
            match event {
                Event::End(TagEnd::MetadataBlock(_)) => self.meta = false,
                Event::Text(t) => self.yaml.push_str(&t),
                _ => {}
            }
            return;
        }
        if let Some(code) = &mut self.code {
            match event {
                Event::Text(t) | Event::Html(t) => code.push_str(&t),
                Event::End(TagEnd::CodeBlock | TagEnd::HtmlBlock) => {
                    let mut text = self.code.take().unwrap_or_default();
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    self.codes += 1;
                    self.push(Block::Code { text, at: self.codes - 1 });
                }
                _ => {}
            }
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(end) => self.end(end),
            Event::Text(t) => {
                if let Some((_, words)) = &mut self.picture {
                    words.push_str(&t);
                } else if self.plain_wiki {
                    // `[[Page#Heading]]` reads "Page > Heading", Obsidian's way.
                    let t = t.trim_end_matches('\\');
                    let shown = match t.split_once('#') {
                        Some(("", h)) => h.to_string(),
                        Some((p, h)) => format!("{p} > {}", h.replace('#', " > ")),
                        None => t.to_string(),
                    };
                    self.words(&shown, Marks::default());
                } else {
                    self.words(&t, Marks::default());
                }
            }
            Event::Code(t) | Event::InlineMath(t) => self.words(&t, Marks { code: true, ..Default::default() }),
            Event::DisplayMath(t) => self.words(&t, Marks { code: true, ..Default::default() }),
            Event::Html(t) | Event::InlineHtml(t) => {
                let tag = t.trim().to_ascii_lowercase();
                match tag.as_str() {
                    "<br>" | "<br/>" | "<br />" => self.words("\n", Marks::default()),
                    "<mark>" => self.mark = true,
                    "</mark>" => self.mark = false,
                    _ => self.words(t.trim_end_matches('\n'), Marks { code: true, ..Default::default() }),
                }
            }
            Event::SoftBreak | Event::HardBreak => self.words("\n", Marks::default()),
            Event::Rule => {
                self.flush();
                self.push(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some(Level::Item(tick, _)) = self.levels.iter_mut().rev().find(|l| matches!(l, Level::Item(..))) {
                    *tick = Some((done, self.tick_at));
                }
            }
            Event::FootnoteReference(label) => {
                let next = self.numbers.len();
                let n = *self.numbers.entry(label.to_string()).or_insert(next);
                let link = self.target(Target::Note(n));
                self.line.get_or_insert_with(Vec::new).push(Inline::Run(Run { text: format!("[{}]", n + 1), marks: Marks { note: true, ..Default::default() }, link: Some(link) }));
            }
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::Heading { .. } => {
                self.flush();
                self.line = Some(Vec::new());
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.levels.push(Level::Quote(Vec::new()));
            }
            Tag::CodeBlock(_) | Tag::HtmlBlock => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                self.flush();
                self.levels.push(Level::List(start, Vec::new()));
            }
            // Obsidian's own tick (`custom_tick`), found by `read`: ticked.
            Tag::Item => {
                let tick = self.custom.take().map(|at| (true, at));
                self.levels.push(Level::Item(tick, Vec::new()));
            }
            Tag::FootnoteDefinition(label) => {
                self.flush();
                self.levels.push(Level::Note(label.to_string(), Vec::new()));
            }
            Tag::Table(align) => {
                self.flush();
                self.table = Some(Table { align, head: Vec::new(), rows: Vec::new(), row: Vec::new() });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(t) = &mut self.table {
                    t.row.clear();
                }
            }
            Tag::TableCell => self.line = Some(Vec::new()),
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { link_type, dest_url, .. } => {
                let target = target(&dest_url, link_type);
                self.link = Some(self.target(target));
                self.plain_wiki = matches!(link_type, LinkType::WikiLink { has_pothole: false });
            }
            Tag::Image { link_type, dest_url, .. } => {
                let target = target(&dest_url, link_type);
                let link = self.target(target);
                let words = if matches!(link_type, LinkType::WikiLink { has_pothole: true }) { String::new() } else { dest_url.to_string() };
                // A wiki picture's words are its size (`![[a.png|300]]`); its name shows.
                self.picture = Some((link, if matches!(link_type, LinkType::WikiLink { .. }) { String::new() } else { words }));
                if let LinkType::WikiLink { .. } = link_type {
                    self.picture = Some((link, format!("{}\u{0}", dest_url.trim_end_matches('\\'))));
                }
            }
            Tag::MetadataBlock(_) => self.meta = true,
            Tag::Superscript | Tag::Subscript | Tag::DefinitionList | Tag::DefinitionListTitle | Tag::DefinitionListDefinition => {}
        }
    }

    fn end(&mut self, end: TagEnd) {
        match end {
            TagEnd::Paragraph => {
                if let Some(line) = self.line.take() {
                    let line = finish(line, &mut self.doc.links);
                    if !line.is_empty() {
                        self.push(Block::Para(line));
                    }
                }
            }
            TagEnd::Heading(level) => {
                let line = finish(self.line.take().unwrap_or_default(), &mut self.doc.links);
                let words: String = line.iter().filter_map(|i| if let Inline::Run(r) = i { Some(r.text.as_str()) } else { None }).collect();
                self.doc.headings.push(key(&words));
                self.push(Block::Heading { level: level as u8, line, at: self.doc.headings.len() - 1 });
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                if let Some(Level::Quote(blocks)) = self.levels.pop() {
                    let b = callout(blocks, &mut self.callouts);
                    self.push(b);
                }
            }
            TagEnd::List(_) => {
                self.flush();
                if let Some(Level::List(start, items)) = self.levels.pop() {
                    self.push(Block::List { start, items });
                }
            }
            TagEnd::Item => {
                self.flush();
                if let Some(Level::Item(tick, blocks)) = self.levels.pop()
                    && let Some(Level::List(_, items)) = self.levels.last_mut()
                {
                    items.push(Item { tick, blocks });
                }
            }
            TagEnd::FootnoteDefinition => {
                self.flush();
                if let Some(Level::Note(label, blocks)) = self.levels.pop() {
                    self.defined.insert(label, blocks);
                }
            }
            TagEnd::TableCell => {
                let line = finish(self.line.take().unwrap_or_default(), &mut self.doc.links);
                if let Some(t) = &mut self.table {
                    t.row.push(line);
                }
            }
            TagEnd::TableHead => {
                if let Some(t) = &mut self.table {
                    t.head = std::mem::take(&mut t.row);
                }
            }
            TagEnd::TableRow => {
                if let Some(t) = &mut self.table {
                    let row = std::mem::take(&mut t.row);
                    t.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(t) = self.table.take() {
                    self.tables += 1;
                    self.push(Block::Table { align: t.align, head: t.head, rows: t.rows, at: self.tables - 1 });
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.link = None;
                self.plain_wiki = false;
            }
            TagEnd::Image => {
                if let Some((link, words)) = self.picture.take() {
                    // Wiki: "name\0size"; markdown: "alt|size" or the address.
                    let (name, size) = match words.split_once('\u{0}') {
                        Some((name, size)) => (name.to_string(), size.to_string()),
                        None => (words.clone(), words.rsplit('|').next().unwrap_or("").to_string()),
                    };
                    let width = size.split('x').next().and_then(|w| w.trim().parse::<f32>().ok());
                    self.line.get_or_insert_with(Vec::new).push(Inline::Picture { link, width, words: name });
                }
            }
            _ => {}
        }
    }

    fn target(&mut self, t: Target) -> usize {
        self.doc.links.push(t);
        self.doc.links.len() - 1
    }

    /// Words onto the line being read (a tight list item's start one), joining the run
    /// before when it looks the same.
    fn words(&mut self, text: &str, extra: Marks) {
        if let Some((_, words)) = &mut self.picture {
            // A wiki picture's size words come after the name's `\0`.
            words.push_str(text);
            return;
        }
        let marks = Marks { bold: self.bold > 0, italic: self.italic > 0, strike: self.strike > 0, mark: self.mark, code: extra.code, ..Default::default() };
        let line = self.line.get_or_insert_with(Vec::new);
        if let Some(Inline::Run(last)) = line.last_mut()
            && last.marks == marks
            && last.link == self.link
        {
            last.text.push_str(text);
            return;
        }
        line.push(Inline::Run(Run { text: text.to_string(), marks, link: self.link }));
    }

    /// Words left over (a tight list item's) made a paragraph.
    fn flush(&mut self) {
        if let Some(line) = self.line.take() {
            let line = finish(line, &mut self.doc.links);
            if !line.is_empty() {
                self.push(Block::Para(line));
            }
        }
    }

    fn push(&mut self, block: Block) {
        match self.levels.last_mut() {
            Some(Level::Quote(b) | Level::Item(_, b) | Level::Note(_, b)) => b.push(block),
            Some(Level::List(..)) | None => {
                self.doc.blocks.push(block);
                self.doc.spans.push(self.at.clone());
            }
        }
    }
}

/// What a link's address names.
fn target(dest: &str, kind: LinkType) -> Target {
    let dest = dest.trim().trim_end_matches('\\');
    let split = |s: &str| -> (String, Option<String>) {
        match s.split_once('#') {
            // `[[Page#H1#H2]]`: the last heading; `#^id` (a block): the page's top.
            Some((p, h)) => (p.trim().to_string(), h.rsplit('#').next().filter(|h| !h.starts_with('^') && !h.is_empty()).map(str::to_string)),
            None => (s.to_string(), None),
        }
    };
    match kind {
        LinkType::WikiLink { .. } => {
            let (page, heading) = split(dest);
            Target::Page { page, heading }
        }
        LinkType::Email => Target::Web(format!("mailto:{dest}")),
        _ if scheme(dest) => Target::Web(dest.to_string()),
        _ => {
            let (page, heading) = split(&crate::portal::unescape(dest));
            Target::Page { page, heading }
        }
    }
}

/// `https:`, `mailto:`, `obsidian:`: a scheme before a colon (not a lone drive letter).
fn scheme(s: &str) -> bool {
    s.split_once(':').is_some_and(|(sc, _)| sc.len() > 1 && sc.starts_with(|c: char| c.is_ascii_alphabetic()) && sc.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)))
}

/// A heading's words as links name it: lower case, letters and digits, one space
/// between words (`[[Page#Step 1 — Reading view]]` finds "Step 1 - Reading View").
pub fn key(words: &str) -> String {
    words.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A line's `==highlights==`, `:pictures:`, bare web addresses and `#tags` found, its
/// lone footnote marks bared (`lone_notes`), its words glued where Obsidian doesn't
/// break them (`glue`); empty runs dropped.
fn finish(line: Line, links: &mut Vec<Target>) -> Line {
    tags(webs(pictures(highlights(lone_notes(line))), links))
        .into_iter()
        .filter_map(|i| match i {
            Inline::Run(r) if r.text.is_empty() => None,
            Inline::Run(mut r) => {
                r.text = glue(&r.text, r.marks.code);
                Some(Inline::Run(r))
            }
            other => Some(other),
        })
        .collect()
}

/// The word joiner: zero wide (in the code letters and the words font's fallback), no line may
/// break either side of it. Selecting and copying (piece D) must take them out again.
pub const JOIN: char = '\u{2060}';

/// `text` with a joiner wherever our line breaker (UAX 14) would break and Obsidian's
/// (Chromium's) doesn't, as seen on Obsidian 1.15.1 here (2026-11-22): never after a
/// `/` (a path, a link's `Plans/Page`, a `#nested/tag` moves down whole), and code only
/// at a space or after a `-` (`C:\Users\...` moves down whole; ours broke after `C:`).
fn glue(text: &str, code: bool) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        let held = if code { !c.is_whitespace() && c != '-' } else { c == '/' };
        if held && chars.peek().is_some_and(|n| !n.is_whitespace()) {
            out.push(JOIN);
        }
    }
    out
}

/// Bare web addresses made links, GitHub's autolinks as Obsidian draws them (checked on
/// its screen, 2026-11-22): `https://` / `http://` / `www.` (opened as `https://`) or a
/// mail address, from a word's start (or after `*_~(`) to a space or `<`, less what ends
/// a sentence (`?!.,:*_~'"`) and a `)` with no `(` before it in the address.
fn webs(line: Line, links: &mut Vec<Target>) -> Line {
    let mut out = Vec::new();
    for inline in line {
        let Inline::Run(r) = inline else {
            out.push(inline);
            continue;
        };
        if r.marks.code || r.link.is_some() || !(r.text.contains("://") || r.text.contains("www.") || r.text.contains('@')) {
            out.push(Inline::Run(r));
            continue;
        }
        let (mut from, mut at) = (0, 0);
        while let Some(c) = r.text[at..].chars().next() {
            let start = r.text[..at].chars().next_back().is_none_or(|b| b.is_whitespace() || "*_~(".contains(b));
            if start && let Some((len, address)) = web(&r.text[at..]) {
                out.push(Inline::Run(Run { text: r.text[from..at].to_string(), ..r.clone() }));
                links.push(Target::Web(address));
                out.push(Inline::Run(Run { text: r.text[at..at + len].to_string(), marks: r.marks, link: Some(links.len() - 1) }));
                at += len;
                from = at;
            } else {
                at += c.len_utf8();
            }
        }
        out.push(Inline::Run(Run { text: r.text[from..].to_string(), ..r }));
    }
    out
}

/// The bare address `s` starts with: its length and where it goes.
fn web(s: &str) -> Option<(usize, String)> {
    let mut word = &s[..s.find(|c: char| c.is_whitespace() || c == '<').unwrap_or(s.len())];
    loop {
        let mut cut = word.trim_end_matches(|c| "?!.,:*_~'\"".contains(c));
        if cut.ends_with(')') && cut.matches(')').count() > cut.matches('(').count() {
            cut = &cut[..cut.len() - 1];
        }
        if cut.len() == word.len() {
            break;
        }
        word = cut;
    }
    let lead = |p: &str| word.get(..p.len()).is_some_and(|w| w.eq_ignore_ascii_case(p));
    // A domain: letters, digits, `-`, `_`, with a dot in it.
    let domain = |d: &str| d.contains('.') && !d.starts_with('.') && d.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    let host = |rest: &str| rest.split(['/', '?', '#']).next().unwrap_or_default().to_string();
    if let Some(p) = ["https://", "http://"].into_iter().find(|p| lead(p)) {
        return domain(&host(&word[p.len()..])).then(|| (word.len(), word.to_string()));
    }
    if lead("www.") {
        return domain(&host(word)).then(|| (word.len(), format!("https://{word}")));
    }
    let (name, at) = word.split_once('@')?;
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || ".+-_".contains(c)) && domain(at) && !at.ends_with(['-', '_'])).then(|| (word.len(), format!("mailto:{word}")))
}

/// `[^label]` with no footnote written for it: pulldown-cmark leaves it as written,
/// Obsidian shows the label alone, in the words' own look (`here[^1]` reads "here1",
/// seen on its screen 2026-11-23). Not in code.
fn lone_notes(line: Line) -> Line {
    line.into_iter()
        .map(|i| match i {
            Inline::Run(mut r) if !r.marks.code && r.text.contains("[^") => {
                let mut out = String::with_capacity(r.text.len());
                let mut rest = r.text.as_str();
                while let Some(at) = rest.find("[^") {
                    let after = &rest[at + 2..];
                    match after.find(']') {
                        Some(end) if end > 0 && !after[..end].contains(|c: char| c.is_whitespace() || c == '[') => {
                            out.push_str(&rest[..at]);
                            out.push_str(&after[..end]);
                            rest = &after[end + 1..];
                        }
                        _ => {
                            out.push_str(&rest[..at + 2]);
                            rest = after;
                        }
                    }
                }
                out.push_str(rest);
                r.text = out;
                Inline::Run(r)
            }
            other => other,
        })
        .collect()
}

/// `==` pairs across the line's runs (not in code): an opener has words after it, a
/// closer words before it (Obsidian's); a lone `==` stays as written.
fn highlights(line: Line) -> Line {
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    // The letters either side of a `==` may sit in the runs either side (`==**a**==`).
    let first = |i: usize| match line.get(i) {
        Some(Inline::Run(r)) => r.text.chars().next(),
        _ => None,
    };
    let mut last: Option<char> = None;
    for (i, inline) in line.iter().enumerate() {
        let Inline::Run(r) = inline else {
            last = None;
            continue;
        };
        if r.marks.code {
            last = r.text.chars().next_back();
            continue;
        }
        let mut from = 0;
        while let Some(at) = r.text[from..].find("==").map(|a| a + from) {
            let after = r.text[at + 2..].chars().next().or_else(|| first(i + 1));
            let before = r.text[..at].chars().next_back().or(last);
            match open {
                None if after.is_some_and(|c| !c.is_whitespace() && c != '=') => open = Some((i, at)),
                Some(o) if before.is_some_and(|c| !c.is_whitespace() && c != '=') => {
                    cuts.push(o);
                    cuts.push((i, at));
                    open = None;
                }
                _ => {}
            }
            from = at + 2;
        }
        last = r.text.chars().next_back().or(last);
    }
    if cuts.is_empty() {
        return line;
    }
    let mut out = Vec::new();
    let mut on = false;
    for (i, inline) in line.into_iter().enumerate() {
        let Inline::Run(r) = inline else {
            out.push(inline);
            continue;
        };
        let mut from = 0;
        for &(_, at) in cuts.iter().filter(|(c, _)| *c == i) {
            out.push(Inline::Run(Run { text: r.text[from..at].to_string(), marks: Marks { mark: r.marks.mark || on, ..r.marks }, link: r.link }));
            on = !on;
            from = at + 2;
        }
        out.push(Inline::Run(Run { text: r.text[from..].to_string(), marks: Marks { mark: r.marks.mark || on, ..r.marks }, link: r.link }));
    }
    out
}

/// `:name:` in words made that picture (Notes Icons plan, his ask 2026-11-23: "add
/// icons wherever i want ... a cozy fire (fire-icon)", the code his pick): the word
/// between two colons, when Boxicons has a picture of that name, becomes its one letter
/// in the picture font, in the look of the words round it (a link's, a highlight's);
/// anything else stays as written (`10:30:45`). Not in code or a footnote's number.
/// Before `webs`, so an address's own colons are never read as a code's.
fn pictures(line: Line) -> Line {
    let mut out = Vec::new();
    for inline in line {
        let Inline::Run(r) = inline else {
            out.push(inline);
            continue;
        };
        if r.marks.code || r.marks.note || r.text.matches(':').count() < 2 {
            out.push(Inline::Run(r));
            continue;
        }
        let (mut from, mut scan) = (0, 0);
        while let Some(open) = r.text[scan..].find(':').map(|a| a + scan) {
            let Some(close) = r.text[open + 1..].find(':').map(|a| a + open + 1) else { break };
            match crate::page::icons::letter(&r.text[open + 1..close]) {
                Some(letter) => {
                    out.push(Inline::Run(Run { text: r.text[from..open].to_string(), ..r.clone() }));
                    out.push(Inline::Run(Run { text: letter.to_string(), marks: Marks { icon: true, ..r.marks }, link: r.link }));
                    from = close + 1;
                    scan = close + 1;
                }
                // The closing colon may open the next code (`a:b:fire:`).
                None => scan = close,
            }
        }
        out.push(Inline::Run(Run { text: r.text[from..].to_string(), ..r }));
    }
    out
}

/// `#tags` cut out of plain words (not code or links): `#` at a word's start, then
/// letters, digits, `_`, `-`, `/`, not digits alone (Obsidian's).
fn tags(line: Line) -> Line {
    let mut out = Vec::new();
    for inline in line {
        let Inline::Run(r) = inline else {
            out.push(inline);
            continue;
        };
        if r.marks.code || r.link.is_some() || r.marks.note || !r.text.contains('#') {
            out.push(Inline::Run(r));
            continue;
        }
        let mut from = 0;
        let mut scan = 0;
        while let Some(at) = r.text[scan..].find('#').map(|a| a + scan) {
            let start = r.text[..at].chars().next_back().is_none_or(char::is_whitespace);
            let len: usize = r.text[at + 1..].chars().take_while(|c| c.is_alphanumeric() || "_-/".contains(*c)).map(char::len_utf8).sum();
            let name = &r.text[at + 1..at + 1 + len];
            if start && len > 0 && !name.chars().all(|c| c.is_ascii_digit()) {
                out.push(Inline::Run(Run { text: r.text[from..at].to_string(), ..r.clone() }));
                out.push(Inline::Run(Run { text: r.text[at..at + 1 + len].to_string(), marks: Marks { tag: true, ..r.marks }, link: None }));
                from = at + 1 + len;
            }
            scan = at + 1 + len;
        }
        out.push(Inline::Run(Run { text: r.text[from..].to_string(), ..r }));
    }
    out
}

/// The page with its `%%comments%%` taken out (they may run over lines), outside
/// fenced code and `inline code`.
fn uncomment(source: &str) -> (std::borrow::Cow<'_, str>, Vec<(usize, usize)>) {
    if !source.contains("%%") {
        return (source.into(), Vec::new());
    }
    let mut out = String::with_capacity(source.len());
    // Where each run of kept words starts, in `out` and in `source` (`place`).
    let mut moved: Vec<(usize, usize)> = Vec::new();
    let keep = |out: &mut String, moved: &mut Vec<(usize, usize)>, at: usize, words: &str| {
        if moved.last().is_none_or(|&(o, s)| s + (out.len() - o) != at) {
            moved.push((out.len(), at));
        }
        out.push_str(words);
    };
    let (mut hidden, mut fence) = (false, false);
    let mut start = 0;
    for line in source.split_inclusive('\n') {
        let line_at = start;
        start += line.len();
        let t = line.trim_start();
        if !hidden && (t.starts_with("```") || t.starts_with("~~~")) {
            fence = !fence;
        }
        if fence {
            keep(&mut out, &mut moved, line_at, line);
            continue;
        }
        let mut chars = line.char_indices().peekable();
        let mut tick = false;
        while let Some((i, c)) = chars.next() {
            if c == '`' && !hidden {
                tick = !tick;
            } else if c == '%' && !tick && line[i + 1..].starts_with('%') {
                chars.next();
                hidden = !hidden;
                continue;
            }
            if !hidden || c == '\n' {
                keep(&mut out, &mut moved, line_at + i, c.encode_utf8(&mut [0; 4]));
            }
        }
    }
    (out.into(), moved)
}

/// A list item's first line opening with a tick of Obsidian's own: any one letter but a
/// space or `x` (pulldown-cmark reads those) in the brackets, "marks it as complete"
/// (Obsidian's help, Task lists). Its letter's byte in `line`, and the byte after the
/// tick and the one space or tab past it. As pulldown-cmark's tick (`scan_task_list_marker`):
/// after the item's mark and its spaces, and ASCII whitespace after the `]`.
fn custom_tick(line: &str) -> Option<(usize, usize)> {
    let rest = line.trim_start_matches([' ', '\t']);
    let rest = match rest.strip_prefix(['-', '*', '+']) {
        Some(r) => r,
        None => {
            let d = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            if d.len() == rest.len() {
                return None;
            }
            d.strip_prefix(['.', ')'])?
        }
    };
    let after = rest.trim_start_matches([' ', '\t']);
    let mut chars = after.strip_prefix('[').filter(|_| after.len() < rest.len())?.chars();
    let letter = chars.next().filter(|c| !c.is_whitespace() && !matches!(c, 'x' | 'X' | ']'))?;
    let past = chars.as_str().strip_prefix(']')?;
    let end = past.chars().next().filter(char::is_ascii_whitespace)?;
    let at = line.len() - after.len() + 1;
    let cut = at + letter.len_utf8() + 1 + if matches!(end, ' ' | '\t') { 1 } else { 0 };
    Some((at, cut))
}

/// A place in the words read (comments taken out, `uncomment`) as a place in the page's own.
fn place(moved: &[(usize, usize)], at: usize) -> usize {
    match moved.partition_point(|&(o, _)| o <= at) {
        0 => at,
        i => moved[i - 1].1 + (at - moved[i - 1].0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_block_knows_its_words_on_the_page() {
        let page = "# Head\n\n%% hidden %%para one\n\n- a\n- b\n\n---\n";
        let doc = read(page);
        assert_eq!(doc.spans.len(), doc.blocks.len());
        let words: Vec<&str> = doc.spans.iter().map(|s| page[s.clone()].trim_end()).collect();
        // A hidden comment before a block's words stays out of them: kept on the page,
        // never touched by typing in the block.
        assert_eq!(words, ["# Head", "para one", "- a\n- b", "---"]);
    }

    fn runs(b: &Block) -> Vec<(String, Marks, Option<usize>)> {
        let line = match b {
            Block::Para(l) | Block::Heading { line: l, .. } => l,
            _ => panic!("not words: {b:?}"),
        };
        line.iter().filter_map(|i| if let Inline::Run(r) = i { Some((r.text.clone(), r.marks, r.link)) } else { None }).collect()
    }

    #[test]
    fn marks_tags_comments() {
        let d = read("---\naliases: [x]\n---\n# Top\nA ==lit **bold**== b #todo c#no #12 %%gone%% end `==not==`\n");
        assert_eq!(d.headings, ["top"]);
        let r = runs(&d.blocks[1]);
        let lit = Marks { mark: true, ..Default::default() };
        assert_eq!(r[0], ("A ".into(), Marks::default(), None));
        assert_eq!(r[1], ("lit ".into(), lit, None));
        assert_eq!(r[2], ("bold".into(), Marks { bold: true, ..lit }, None));
        assert_eq!(r[4].0, "#todo");
        assert!(r[4].1.tag);
        let rest: String = r[5..].iter().map(|x| x.0.replace(JOIN, "")).collect();
        assert_eq!(rest, " c#no #12  end ==not==");
    }

    #[test]
    fn links_and_lines() {
        let d = read("[[Plans/A#Step 1|go]] [[B#C]] [[#Here]] [w](https://x.org) [f](My%20Page.md#Top)\nnext\n\n| a | b |\n|---|---|\n| [[T\\|t]] | 2 |\n");
        assert_eq!(d.links[0], Target::Page { page: "Plans/A".into(), heading: Some("Step 1".into()) });
        assert_eq!(d.links[1], Target::Page { page: "B".into(), heading: Some("C".into()) });
        assert_eq!(d.links[2], Target::Page { page: "".into(), heading: Some("Here".into()) });
        assert_eq!(d.links[3], Target::Web("https://x.org".into()));
        assert_eq!(d.links[4], Target::Page { page: "My Page.md".into(), heading: Some("Top".into()) });
        assert_eq!(d.links[5], Target::Page { page: "T".into(), heading: None });
        let words: String = runs(&d.blocks[0]).iter().map(|x| x.0.as_str()).collect();
        assert_eq!(words, "go B > C Here w f\nnext");
        let Block::Table { rows, .. } = &d.blocks[1] else { panic!() };
        assert!(matches!(&rows[0][0][0], Inline::Run(r) if r.text == "t" && r.link == Some(5)));
    }

    #[test]
    fn ticks_know_their_letter() {
        let page = "- [ ] open\n%%a hidden note%%\n\n1. [X] big\n   - [x] in\n\n> - [~] squiggle\n\n- [✓] mark\n- [~]word\n- [?]\n";
        let d = read(page);
        let mut ticks = Vec::new();
        fn walk(blocks: &[Block], out: &mut Vec<(bool, usize, String)>) {
            for b in blocks {
                match b {
                    Block::List { items, .. } => {
                        for i in items {
                            let first = i.blocks.first().map(|b| runs(b).iter().map(|x| x.0.clone()).collect()).unwrap_or_default();
                            if let Some((done, at)) = i.tick {
                                out.push((done, at, first));
                            }
                            walk(&i.blocks, out);
                        }
                    }
                    Block::Quote(inner) | Block::Callout { blocks: inner, .. } => walk(inner, out),
                    _ => {}
                }
            }
        }
        walk(&d.blocks, &mut ticks);
        let letters: Vec<(bool, char, &str)> = ticks.iter().map(|(done, at, words)| (*done, page[*at..].chars().next().unwrap(), words.as_str())).collect();
        assert_eq!(letters, [(false, ' ', "open"), (true, 'X', "big"), (true, 'x', "in"), (true, '~', "squiggle"), (true, '✓', "mark"), (true, '?', "")]);
        // `[~]word`: no space after it, so no tick: words.
        let Block::List { items, .. } = &d.blocks[3] else { panic!() };
        assert_eq!(items[1].tick, None);
        assert_eq!(runs(&items[1].blocks[0])[0].0, "[~]word");
    }

    #[test]
    fn lists_ticks_code_notes_pictures() {
        let d = read("- [x] done\n- [ ] open\n  - inner\n\n```rust\nfn a() {}\n```\nA note[^n].\n\n[^n]: The note.\n\n![[pic.png|300]] ![[Note]]\n");
        let Block::List { items, .. } = &d.blocks[0] else { panic!() };
        assert_eq!((items[0].tick, items[1].tick), (Some((true, 3)), Some((false, 14))));
        assert!(matches!(items[1].blocks[1], Block::List { .. }));
        assert_eq!(d.blocks[1], Block::Code { text: "fn a() {}".into(), at: 0 });
        assert_eq!(d.notes.len(), 1);
        let lone = read("here[^1] and[^two]. `[^3]` [^ x] [^]\n");
        let words: String = runs(&lone.blocks[0]).iter().map(|x| x.0.replace(JOIN, "")).collect();
        assert_eq!(words, "here1 andtwo. [^3] [^ x] [^]");
        let Block::Para(l) = &d.blocks[3] else { panic!() };
        assert!(matches!(&l[0], Inline::Picture { width: Some(w), words, .. } if *w == 300.0 && words == "pic.png"));
        assert!(matches!(&l[2], Inline::Picture { width: None, words, .. } if words == "Note"));
    }

    /// Obsidian 1.15.1's own drawing of these, seen 2026-11-22.
    #[test]
    fn bare_addresses_and_slashes() {
        let d = read("See www.a.org. (https://b.com/x_(y)) and http://c.net/p?q=1, me@d.io too; not http://localhost or a@b\n`C:\\x/y a-b` #n/t\n");
        let r = runs(&d.blocks[0]);
        let linked: Vec<(String, Target)> = r.iter().filter_map(|x| Some((x.0.replace(JOIN, ""), d.links[x.2?].clone()))).collect();
        assert_eq!(
            linked,
            [
                ("www.a.org".into(), Target::Web("https://www.a.org".into())),
                ("https://b.com/x_(y)".into(), Target::Web("https://b.com/x_(y)".into())),
                ("http://c.net/p?q=1".into(), Target::Web("http://c.net/p?q=1".into())),
                ("me@d.io".into(), Target::Web("mailto:me@d.io".into())),
            ]
        );
        assert!(r.iter().any(|x| x.1.code && x.0 == "C\u{2060}:\u{2060}\\\u{2060}x\u{2060}/\u{2060}y a\u{2060}-b"));
        assert!(r.iter().any(|x| x.1.tag && x.0 == "#n/\u{2060}t"));
    }

    /// Callouts as Obsidian 1.15.1 reads them (its screen, 2026-11-24).
    #[test]
    fn callouts() {
        let d = read("> [!note]\n> Body **b**.\n\n> [!My Own type]- Shut *t*\n> More\n>\n> Second.\n\n> [!tip] Title only\n\n> [!info]\n> > [!bug]+\n> > In.\n\n> [!x]y\n\n> Plain.\n");
        let title = |b: &Block| match b {
            Block::Callout { title, .. } => title.iter().map(|i| if let Inline::Run(r) = i { r.text.as_str() } else { "" }).collect::<String>(),
            _ => panic!("not a callout: {b:?}"),
        };
        let Block::Callout { kind, fold, blocks, at, .. } = &d.blocks[0] else { panic!() };
        assert_eq!((kind.as_str(), *fold, blocks.len(), *at, title(&d.blocks[0])), ("note", None, 1, 0, "Note".into()));
        let Block::Callout { kind, fold, blocks, .. } = &d.blocks[1] else { panic!() };
        assert_eq!((kind.as_str(), *fold, blocks.len(), title(&d.blocks[1])), ("my-own-type", Some(false), 2, "Shut t".into()));
        assert_eq!(runs(&blocks[0])[0].0, "More");
        let Block::Callout { blocks, .. } = &d.blocks[2] else { panic!() };
        assert!(blocks.is_empty());
        assert_eq!(title(&d.blocks[2]), "Title only");
        let Block::Callout { blocks, .. } = &d.blocks[3] else { panic!() };
        assert!(matches!(&blocks[0], Block::Callout { kind, fold: Some(true), at: 3, .. } if kind == "bug"));
        assert!(matches!(&d.blocks[4], Block::Quote(_)));
        assert!(matches!(&d.blocks[5], Block::Quote(_)));
    }

    #[test]
    fn details() {
        let d = read("---\naliases: [A]\ntags: [x, '#y']\nDone: true\nCreated: 2026-11-22\nSource: \"[[P#H]]\"\nWeb: https://e.org\nNested:\n  a: 1\nEmpty:\n---\nWords\n");
        let words = |s: &Shown| match s {
            Shown::Lines(l) => l.iter().map(|line| line.iter().map(|i| if let Inline::Run(r) = i { r.text.replace(JOIN, "") } else { String::new() }).collect::<String>()).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        assert_eq!(words(&d.details[1].value), ["x", "y"]);
        assert_eq!(d.details[2].value, Shown::Tick(true));
        assert_eq!(words(&d.details[3].value), ["11/22/2026"]);
        assert_eq!(words(&d.details[4].value), ["P > H"]);
        assert_eq!(d.links, [Target::Page { page: "P".into(), heading: Some("H".into()) }, Target::Web("https://e.org".into())]);
        assert_eq!(d.details[6].value, Shown::Warn(r#"{"a":1}"#.into()));
        assert_eq!(d.details[7].value, Shown::Empty);
        assert_eq!(d.blocks.len(), 1);
    }

    /// `:name:` codes (Notes Icons plan): a Boxicon's name becomes its letter in the
    /// words' look; the rest, code, times and addresses stay as written.
    #[test]
    fn picture_codes() {
        let fire = crate::page::icons::letter("fire").unwrap().to_string();
        let d = read("a cozy fire :fire: at 10:30:45, x:no-such:fire: **:fire:** ==:fire:== [go :fire:](https://e.org:8080/a:b) `:fire:` :Fire:\n");
        let r = runs(&d.blocks[0]);
        let shown: Vec<(String, Marks, Option<usize>)> = r.iter().filter(|x| x.1.icon).cloned().collect();
        let i = Marks { icon: true, ..Default::default() };
        assert_eq!(shown, [(fire.clone(), i, None), (fire.clone(), i, None), (fire.clone(), Marks { bold: true, ..i }, None), (fire.clone(), Marks { mark: true, ..i }, None), (fire.clone(), i, Some(0))]);
        let words: String = r.iter().map(|x| if x.1.icon { "*".into() } else { x.0.replace(JOIN, "") }).collect();
        assert_eq!(words, "a cozy fire * at 10:30:45, x:no-such* * * go * :fire: :Fire:");
        assert_eq!(d.links, [Target::Web("https://e.org:8080/a:b".into())]);
    }
}

/// Every page under `NOTES_SWEEP` read, none may stop the reader (a crash check on a
/// real vault: `NOTES_SWEEP=~/Documents/Citadel cargo test -p mp-notes -- --ignored`).
#[cfg(test)]
#[test]
#[ignore]
fn sweep() {
    sweep_in(std::path::Path::new(&std::env::var("NOTES_SWEEP").expect("NOTES_SWEEP")));
}

/// Every page of Notes' test vault read (every Notes test page lives there, his ask
/// 2026-12-04: one page per part).
#[cfg(test)]
#[test]
fn test_vault() {
    assert!(sweep_in(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/notes/Notes Test Vault"))) > 0);
}

/// Reads every page under `d`, its pages counted.
#[cfg(test)]
fn sweep_in(d: &std::path::Path) -> usize {
    fn pages(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                pages(&p, out);
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p);
            }
        }
    }
    let mut all = Vec::new();
    pages(d, &mut all);
    let t = std::time::Instant::now();
    let blocks: usize = all.iter().map(|p| read(&std::fs::read_to_string(p).unwrap_or_default()).blocks.len()).sum();
    eprintln!("{} pages, {blocks} blocks, {:?}", all.len(), t.elapsed());
    all.len()
}
