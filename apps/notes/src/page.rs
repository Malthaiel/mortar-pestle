//! The drawn page (M&P Notes plan, step 1 piece B; the approved new part): a page read
//! by `doc`, its links found by `links`, drawn as Obsidian's reading view lays it out,
//! held to the rulebook. Obsidian's own numbers (its 1.15.1 `app.css`, read 2026-11-22)
//! where the plan takes them: the heading ladder (1.618 / 1.462 / 1.318 / 1.188 /
//! 1.076 / 1 of the text, bold), 16 between blocks and 2.5 times that over a heading
//! after words, a list's 3ch then 2.25em in, the 700 line width, code at 0.875 of its
//! text, a missing link at 0.7. Colours the theme's (his picks 2026-11-22): links,
//! footnote numbers and tags `accent` (tags on the accent at 10%), highlights `on_accent`
//! on `accent`, code on `raised` (Obsidian's faint step) in the terminal's letters (Noto Sans Mono), slanted
//! words Rubik's own italic, ticks `mp_ui::switch::tick`, ticked lines `muted` struck
//! through (Obsidian's), lines `hairline`.

use std::collections::HashMap;
use std::path::Path;

use iced::advanced::text::Paragraph as _;
use iced::font::{Family, Style, Weight};
use iced::widget::text::{Span, Wrapping};
use iced::widget::{Column, column, container, image, mouse_area, row, space, stack, text};
use iced::{Alignment, Color, Element, Font, Length, Padding, Pixels, Rectangle, Renderer, Size, border, mouse};
use mp_ui::colours::Colours;
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::style::{BODY, GAP_1, GAP_2, GAP_3, GAP_4, LINE, LINE_TIGHT, ROUND_FULL, ROUND_XS, STROKE, TITLE};
use mp_ui::{BOLD, MEDIUM};

use crate::doc::{self, Alignment as Align, Block, Doc, Inline, Item, Run};
use crate::links::{Dest, Index};
use crate::tree::{self, Kind};

/// The terminal's letters (`fc-match monospace` on this PC), linked into the apps' font
/// folder by dots' `install.sh`; Regular, so it never stands in for Rubik's 500 / 700.
pub const MONO: Font = Font { family: Family::Name("Noto Sans Mono"), weight: Weight::Normal, ..Font::DEFAULT };
const ITALIC: Font = Font { style: Style::Italic, ..MEDIUM };
/// Obsidian's readable line width (`--file-line-width`).
pub const LINE_WIDTH: f32 = 700.0;
/// The page's line height: Obsidian's (`--line-height-normal`), its lines 24 apart at
/// 16 (his ask 2026-11-22: two code rows sat 2 apart, Obsidian's 4; the rulebook's
/// 1.45 before).
const WORDS: f32 = 1.5;
/// Obsidian's heading sizes, of the page's text, and their line heights
/// (`--h1-line-height` ... `--h6-line-height`; the page's name takes h1's).
const LADDER: [f32; 6] = [1.618, 1.462, 1.318, 1.188, 1.076, 1.0];
const LADDER_LINE: [f32; 6] = [1.2, 1.2, 1.3, 1.4, 1.5, 1.5];
/// The room under the page's name, of its size (`--inline-title-margin-bottom`).
const NAME_GAP: f32 = 0.5;
/// Iconize's room after a picked picture: before the page's name 8 (`.iconize-title-icon`
/// `margin-right: var(--size-4-2)`), before a link's words 4 (`.iconize-icon-in-link`,
/// `--size-2-2`).
const NAME_PICTURE_GAP: f32 = 8.0;
const LINK_PICTURE_GAP: f32 = 4.0;
/// Obsidian's code and tag size, of the words round them (`--font-smaller`).
const SMALLER: f32 = 0.875;
/// A missing link's strength (`--link-unresolved-opacity`).
const MISSING: f32 = 0.7;
/// Obsidian's step in for a list (`li` margin 3ch: three of its Inter noughts, its
/// words 30 in at 16 on a photo here; Rubik's noughts are 31, 2026-11-23), and for a
/// list inside a list of its own kind (`--list-indent`: 0.5625em x 4; `ul ul > li`,
/// `ol ol > li`). Footnote numbers stand in the first.
const STEP: f32 = 1.875;
const NEST: f32 = 2.25;
/// Obsidian's room over and under each list item, of the words' size
/// (`--list-spacing`, `li` padding): items 26.4 apart at 16.
const ITEM_ROOM: f32 = 0.075;
/// Obsidian's bullet (`--list-bullet-size`) and where its middle sits before the
/// item's words (`.list-bullet` margin -.8em), of the words' size.
const BULLET: f32 = 0.3;
const BULLET_AT: f32 = 0.8;
/// Obsidian's room either side of inline code (`padding: .15em .3em`, corner
/// `--radius-s` 4) and of a tag (`--tag-padding-x: .65em`), of their letters' size.
const CODE_SIDE: f32 = 0.3;
const TAG_SIDE: f32 = 0.65;
/// Each face's top and bottom from the middle of its line, of the words' size, set
/// where Obsidian's sit round its letters on photos here (2026-11-23): at 16, code 20
/// high (15 over the letters' foot, 5 under), a tag 24 (17 / 7) and a highlight 20
/// (16 / 4; his ask: as wide as its letters, as Obsidian's), so a code face over a tag
/// on the line under leaves Obsidian's 2 between them.
const CODE_FACE: [f32; 2] = [-0.625, 0.625];
const TAG_FACE: [f32; 2] = [-0.75, 0.75];
const MARK_FACE: [f32; 2] = [-0.6875, 0.5625];
/// A tag's face: the accent at Obsidian's 10% (`--tag-background`), over the page.
const TAG_TINT: f32 = 0.1;
/// The picture after a web link, of the words' size: Obsidian's `background-size:
/// .825em`, its drawing 28 of its 32 box (`public/external-link.svg`: a path 3 to 28,
/// a stroke 3), Boxicons' arrow 18 of its 24 (measured on the font), so the two draw
/// as wide. Its gap before is Boxicons' own 3 in 24 (Obsidian's: 0.11em).
const WEB_SIZE: f32 = 0.825 * (28.0 / 32.0) / (18.0 / 24.0);

/// What the page tells the window.
#[derive(Debug, Clone)]
pub enum Act {
    Link(usize),
    Copy(usize),
    /// The pointer came onto (or off) a code block.
    CodeIn(Option<usize>),
    Spot(Spot, Rectangle),
}

/// A measured place on the page, for a jump to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    /// The page's column: its top and the room its words have.
    Top,
    Heading(usize),
    Note(usize),
}

/// What the window lends a page to draw it.
pub struct Look<'a> {
    pub c: Colours,
    pub check: &'a Pair,
    pub copy: &'a Pair,
    pub copied: &'a Pair,
    /// The code block under the pointer, and the one just copied.
    pub hover: Option<usize>,
    pub done: Option<usize>,
}

pub struct Page {
    pub title: String,
    /// The picture picked for the page (`icons::Picks`), and for each link's page.
    picture: Option<char>,
    link_pictures: HashMap<usize, char>,
    pub doc: Doc,
    pub dests: Vec<Dest>,
    /// Each picture shown on the page, by its link.
    pictures: HashMap<usize, image::Handle>,
    /// Each table's columns (by its count): their narrowest and widest words, measured once.
    columns: HashMap<usize, Vec<(f32, f32)>>,
    /// The room the words have (the page's column, measured; the line width until then).
    pub room: f32,
    /// Where each line's code is cut where it wraps (`code_cuts`), by the line, its part
    /// (pictures part it) and its room: found once, not on every redraw.
    cuts: std::cell::RefCell<HashMap<(usize, usize, u32), Vec<(usize, usize)>>>,
}

impl Page {
    pub fn new(path: &Path, source: &str, index: &Index, picks: &crate::icons::Picks, room: f32, c: &Colours) -> Self {
        let doc = doc::read(source);
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let dests = index.dests(&doc.links, path);
        let link_pictures = dests.iter().enumerate().filter_map(|(i, d)| if let Dest::File(p, _) = d { Some((i, picks.letter(p)?)) } else { None }).collect();
        let mut page = Self { title, picture: picks.letter(path), link_pictures, dests, doc, pictures: HashMap::new(), columns: HashMap::new(), room, cuts: Default::default() };
        page.found(c);
        page
    }

    fn found(&mut self, c: &Colours) {
        let mut shown = Vec::new();
        std::iter::once(&self.doc.blocks).chain(&self.doc.notes).for_each(|b| walk(b, &mut |l| shown.extend(l.iter().filter_map(|i| if let Inline::Picture { link, .. } = i { Some(*link) } else { None }))));
        self.pictures = shown.into_iter().filter_map(|link| Some((link, picture(self.dest_path(link)?, Some(self.room as u32))?))).collect();
        let mut columns = HashMap::new();
        for blocks in std::iter::once(&self.doc.blocks).chain(&self.doc.notes) {
            walk_tables(blocks, &mut |at, head, rows| {
                columns.insert(at, (0..head.len()).map(|i| std::iter::once(&head[i]).chain(rows.iter().filter_map(|r| r.get(i))).map(|cell| self.natural(cell, c)).fold((0.0f32, 0.0f32), |(a, b), (x, y)| (a.max(x), b.max(y)))).collect());
            });
        }
        self.columns = columns;
    }

    fn dest_path(&self, link: usize) -> Option<&Path> {
        match self.dests.get(link)? {
            Dest::File(p, _) if tree::kind(p) == Some(Kind::Picture) => Some(p),
            _ => None,
        }
    }

    /// A cell's narrowest (its longest word) and widest (one line) width.
    fn natural(&self, cell: &[Inline], c: &Colours) -> (f32, f32) {
        let mut spans = Vec::new();
        cell.iter().for_each(|i| place(&mut spans, self.inline_words(i, MEDIUM, TITLE, high(TITLE, WORDS), false, c)));
        let lay = |w: f32| {
            <Renderer as iced::advanced::text::Renderer>::Paragraph::with_spans(iced::advanced::text::Text {
                content: &spans[..],
                bounds: Size::new(w, f32::INFINITY),
                size: Pixels(TITLE),
                line_height: WORDS.into(),
                font: MEDIUM,
                align_x: iced::advanced::text::Alignment::Left,
                align_y: iced::alignment::Vertical::Top,
                shaping: iced::advanced::text::Shaping::Advanced,
                wrapping: Wrapping::Word,
            })
            .min_width()
        };
        (lay(1.0).ceil(), lay(f32::INFINITY).ceil())
    }

    pub fn view<'a>(&'a self, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        let name = |words: String, font: Font| text(words).font(font).size(size(0)).line_height(Pixels(high(size(0), LADDER_LINE[0]))).color(c.ink);
        // A picked picture before it, on its first line (Iconize's flex row: a long name
        // wraps beside the picture, not under it).
        let title: Element<'a, Act> = match self.picture {
            Some(p) => row![name(p.to_string(), crate::icons::FONT), name(self.title.clone(), BOLD)].spacing(NAME_PICTURE_GAP).into(),
            None => name(self.title.clone(), BOLD).into(),
        };
        let mut page = column![container(title).padding(Padding::default().bottom((size(0) * NAME_GAP).round())), self.blocks(&self.doc.blocks, self.room, l, false, Inside::default())];
        if !self.doc.notes.is_empty() {
            let notes = Column::with_children(self.doc.notes.iter().enumerate().map(|(n, blocks)| {
                let number = container(text(format!("{}.", n + 1)).size(TITLE).line_height(Pixels(high(TITLE, WORDS))).color(c.faint)).width((TITLE * STEP).round()).padding(Padding::default().right(GAP_2)).align_x(Alignment::End);
                measured(row![number, self.blocks(blocks, self.room - (TITLE * STEP).round(), l, false, Inside { item: true, ..Inside::default() })], move |r| Act::Spot(Spot::Note(n), r)).into()
            }));
            page = page.push(container(column![rule(c), notes].spacing(GAP_4)).padding(Padding::default().top(GAP_4)));
        }
        measured(container(page.padding(Padding::default().bottom(GAP_4 * 2.0))).max_width(LINE_WIDTH).width(Length::Fill), |r| Act::Spot(Spot::Top, r)).into()
    }

    /// Blocks one under another, 16 apart (2.5 times that over a heading after words);
    /// in a list item: touching, but paragraph to paragraph.
    fn blocks<'a>(&'a self, blocks: &'a [Block], room: f32, l: &Look<'a>, done: bool, inside: Inside) -> Element<'a, Act> {
        let mut out = Column::new();
        let mut before: Option<&Block> = None;
        for b in blocks {
            let gap = match (before, b) {
                (None, _) => 0.0,
                (Some(Block::Para(_) | Block::Code { .. } | Block::Table { .. } | Block::List { .. }), Block::Heading { .. }) => GAP_4 * 2.5,
                (Some(Block::Para(_)), Block::Para(_)) => GAP_4,
                _ if inside.item => 0.0,
                _ => GAP_4,
            };
            out = out.push(container(self.block(b, room, l, done, inside)).padding(Padding::default().top(gap)));
            before = Some(b);
        }
        out.into()
    }

    fn block<'a>(&'a self, b: &'a Block, room: f32, l: &Look<'a>, done: bool, inside: Inside) -> Element<'a, Act> {
        let c = l.c;
        match b {
            Block::Para(line) => self.line(line, MEDIUM, (TITLE, high(TITLE, WORDS)), room, done, l),
            Block::Heading { level, line, at } => {
                let at = *at;
                let step = (*level as usize).clamp(1, 6) - 1;
                measured(self.line(line, BOLD, (size(step), high(size(step), LADDER_LINE[step])), room, false, l), move |r| Act::Spot(Spot::Heading(at), r)).into()
            }
            Block::List { start, items } => self.list(*start, items, room, l, inside),
            Block::Quote(blocks) => {
                let bar = container(space()).width(STROKE).height(Length::Fill).style(move |_| container::Style { background: Some(c.hairline.into()), ..Default::default() });
                row![bar, container(self.blocks(blocks, room - GAP_4 - STROKE, l, done, Inside { item: false, ..inside })).padding(Padding::default().left(GAP_4))].height(Length::Shrink).into()
            }
            Block::Code { text: words, at } => self.code(words, *at, l),
            Block::Table { align, head, rows, at } => self.table(align, head, rows, *at, room, l),
            Block::Rule => rule(c),
        }
    }

    /// A line of words `room` wide (`done`: a ticked line's, `muted` and struck through),
    /// in letters `size`, each line `tall` (whole pixels: `high`); a picture in it stands on its own line.
    fn line<'a>(&'a self, line: &'a [Inline], font: Font, (size, tall): (f32, f32), room: f32, done: bool, l: &Look<'a>) -> Element<'a, Act> {
        let ink = if done { l.c.muted } else { l.c.ink };
        let mut parts: Vec<Element<'a, Act>> = Vec::new();
        let mut spans: Vec<Span<'a, usize>> = Vec::new();
        // A word longer than the line breaks at its edge (Obsidian's).
        let words = |mut spans: Vec<Span<'a, usize>>, part: usize| -> Element<'a, Act> {
            // Code that wraps, cut where it wraps (`code_cuts`), kept per line and room.
            let key = (line.as_ptr() as usize, part, room.to_bits());
            let cuts = self.cuts.borrow_mut().entry(key).or_insert_with(|| code_cuts(spans.clone(), size, tall, font, room)).clone();
            for (at, cut) in cuts {
                cut_code(&mut spans, at, cut);
            }
            mp_ui::rich(spans, size).font(font).line_height(Pixels(tall)).color(ink).wrapping(Wrapping::WordOrGlyph).on_link_click(Act::Link).into()
        };
        for (k, i) in line.iter().enumerate() {
            match i {
                Inline::Picture { link, width, .. } if self.pictures.contains_key(link) => {
                    if !spans.is_empty() {
                        parts.push(words(std::mem::take(&mut spans), parts.len()));
                    }
                    let mut p = image(self.pictures[link].clone());
                    if let Some(w) = width {
                        p = p.width(*w);
                    }
                    parts.push(p.into());
                }
                _ => {
                    if let Some(p) = self.link_picture(line, k, &l.c) {
                        spans.extend([p, self::room(LINK_PICTURE_GAP)]);
                    }
                    place(&mut spans, self.inline_words(i, font, size, tall, done, &l.c));
                    if let Some(arrow) = self.web_end(line, k, size, &l.c) {
                        spans.push(arrow);
                    }
                }
            }
        }
        if !spans.is_empty() {
            parts.push(words(spans, parts.len()));
        }
        if parts.len() == 1 { parts.pop().unwrap_or_else(|| space().into()) } else { Column::with_children(parts).spacing(GAP_1).into() }
    }

    /// A run (or a picture that isn't one: `![[Note]]`, a link for now) as a span, with
    /// the room it wants either side (code and tags).
    fn inline_words<'a>(&'a self, i: &'a Inline, font: Font, size: f32, tall: f32, done: bool, c: &Colours) -> (Span<'a, usize>, f32) {
        match i {
            Inline::Run(r) => self.span(r, font, size, tall, done, c),
            Inline::Picture { link, words, .. } => (self.span_link(Span::new(words.as_str()), *link, c), 0.0),
        }
    }

    fn span<'a>(&'a self, r: &'a Run, font: Font, size: f32, tall: f32, done: bool, c: &Colours) -> (Span<'a, usize>, f32) {
        let m = r.marks;
        let ink = if done { c.muted } else { c.ink };
        // Code and tags as tall as the words' line, so a line of only code is as tall as
        // any (Chromium's strut); their faces cut from it (`face`).
        let line = Pixels(tall);
        let mut f = if m.bold { BOLD } else { font };
        if m.italic {
            f.style = Style::Italic;
            f = Font { weight: f.weight, ..ITALIC };
        }
        let small = (size * SMALLER).round();
        let mut s = Span::new(r.text.as_str()).font(f).color(ink).strikethrough(m.strike || done);
        let mut side = 0.0;
        if m.code {
            side = small * CODE_SIDE;
            s = s.font(MONO).size(small).line_height(line).background(c.raised).border(border::rounded(ROUND_XS)).padding(face(tall, size, CODE_FACE, side));
        }
        if m.mark {
            s = s.background(c.accent).color(c.on_accent).padding(face(tall, size, MARK_FACE, 0.0));
        }
        if m.tag {
            side = small * TAG_SIDE;
            s = s.size(small).line_height(line).color(c.accent).background(Color { a: TAG_TINT, ..c.accent }).border(border::rounded(ROUND_FULL)).padding(face(tall, size, TAG_FACE, side));
        }
        if m.note {
            s = s.size(small);
        }
        if m.icon {
            s = s.font(crate::icons::FONT);
        }
        let s = match r.link {
            Some(link) => self.span_link(s, link, c),
            None => s,
        };
        (s, side)
    }

    /// Obsidian's picture after a web link (`.external-link`), when `line[k]` is the
    /// link's last run: a box with an arrow out of it, as wide drawn as Obsidian's
    /// (`WEB_SIZE`), pressable as the link, no line; `ink` like every other picture in
    /// the words (his ask 2026-11-23: "white like the rest of the icons"; Obsidian's is
    /// a fixed grey).
    fn web_end<'a>(&self, line: &[Inline], k: usize, size: f32, c: &Colours) -> Option<Span<'a, usize>> {
        let Some(Inline::Run(Run { link: Some(link), .. })) = line.get(k) else { return None };
        let Some(Dest::Web(_)) = self.dests.get(*link) else { return None };
        if matches!(line.get(k + 1), Some(Inline::Run(n)) if n.link == Some(*link)) {
            return None;
        }
        let arrow = crate::icons::letter(crate::icons::WEB)?;
        Some(Span::new(arrow.to_string()).font(crate::icons::FONT).size(size * WEB_SIZE).color(c.ink).link(*link))
    }

    /// The picture picked for the page a link goes to, when `line[k]` is the link's first
    /// run (Iconize's `.iconize-icon-in-link`): the words' size, the link's colour,
    /// pressable as it, no line under it.
    fn link_picture<'a>(&self, line: &[Inline], k: usize, c: &Colours) -> Option<Span<'a, usize>> {
        let link = match line.get(k)? {
            Inline::Run(Run { link: Some(link), .. }) => *link,
            Inline::Picture { link, .. } => *link,
            Inline::Run(_) => return None,
        };
        let before = k.checked_sub(1).and_then(|j| line.get(j));
        if matches!(before, Some(Inline::Run(r)) if r.link == Some(link)) {
            return None;
        }
        let p = self.link_pictures.get(&link)?;
        Some(Span::new(p.to_string()).font(crate::icons::FONT).color(c.accent).link(link))
    }

    /// Words made a link: `accent`, underlined; dimmed and not pressable when it goes nowhere.
    fn span_link<'a>(&self, s: Span<'a, usize>, link: usize, c: &Colours) -> Span<'a, usize> {
        match self.dests.get(link) {
            Some(Dest::Missing) | None => s.color(Color { a: MISSING, ..c.accent }).underline(true),
            Some(Dest::Note(_)) => s.color(c.accent).link(link),
            Some(_) => s.color(c.accent).underline(true).link(link),
        }
    }

    fn list<'a>(&'a self, start: Option<u64>, items: &'a [Item], room: f32, l: &Look<'a>, inside: Inside) -> Element<'a, Act> {
        let c = l.c;
        let numbered = start.is_some();
        let step = if (numbered && inside.numbers) || (!numbered && inside.bullets) { (TITLE * NEST).round() } else { (TITLE * STEP).round() };
        let within = Inside { item: true, bullets: inside.bullets || !numbered, numbers: inside.numbers || numbered };
        let line = high(TITLE, WORDS);
        let bullet = (BULLET * TITLE).round();
        // Each item's room over and under, adding up on whole pixels as Obsidian's does.
        let at = |k: usize| (k as f32 * ITEM_ROOM * TITLE).round();
        Column::with_children(items.iter().enumerate().map(|(n, item)| {
            let (mark, gap): (Element<'a, Act>, f32) = match (item.tick, start) {
                (Some(done), _) => (mp_ui::switch::tick(done, l.check, &c), GAP_2),
                (None, Some(first)) => (text(format!("{}.", first + n as u64)).size(TITLE).line_height(Pixels(line)).color(c.faint).into(), GAP_2),
                (None, None) => {
                    let dot = container(space()).width(bullet).height(bullet).style(move |_| container::Style { background: Some(c.faint.into()), border: border::rounded(ROUND_FULL), ..Default::default() });
                    (dot.into(), (BULLET_AT * TITLE - bullet / 2.0).round())
                }
            };
            let mark = container(mark).width(step).height(line).padding(Padding::default().right(gap)).align_x(Alignment::End).align_y(Alignment::Center);
            let room_over = Padding::default().top(at(2 * n + 1) - at(2 * n)).bottom(at(2 * n + 2) - at(2 * n + 1));
            container(row![mark, self.blocks(&item.blocks, room - step, l, item.tick == Some(true), within)]).padding(room_over).into()
        }))
        .into()
    }

    /// A code block on `raised`, its copy picture top right while the pointer is on it
    /// (a green check for a second once pressed: Obsidian's).
    fn code<'a>(&'a self, words: &'a str, at: usize, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        let face = container(text(words).font(MONO).size(BODY).line_height(WORDS).color(c.ink))
            .padding([GAP_3, GAP_4])
            .width(Length::Fill)
            .style(move |_| container::Style { background: Some(c.raised.into()), border: border::rounded(ROUND_XS), ..Default::default() });
        let mut layers = stack![face];
        if l.hover == Some(at) || l.done == Some(at) {
            let pic = if l.done == Some(at) { l.copied } else { l.copy };
            let button = mouse_area(image(pic.get(false)).width(mp_ui::style::ICON as f32).height(mp_ui::style::ICON as f32)).on_press(Act::Copy(at)).interaction(mouse::Interaction::Pointer);
            layers = layers.push(container(button).width(Length::Fill).align_x(Alignment::End).padding(GAP_3));
        }
        mouse_area(layers).on_enter(Act::CodeIn(Some(at))).on_exit(Act::CodeIn(None)).into()
    }

    /// A table: each column as wide as its words want, shared out when they want more
    /// than the room (a browser's way); `hairline` between and round the cells (our own
    /// rows: iced 0.14's `table` draws its lines only in its theme's grey).
    fn table<'a>(&'a self, align: &'a [Align], head: &'a [doc::Line], rows: &'a [Vec<doc::Line>], at: usize, room: f32, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        let Some(natural) = self.columns.get(&at) else { return space().into() };
        let n = natural.len();
        let spare = (room - n as f32 * 2.0 * GAP_2 - (n as f32 + 1.0) * STROKE).max(n as f32);
        let (least, most): (f32, f32) = natural.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        let widths: Vec<f32> = natural
            .iter()
            .map(|&(x, y)| {
                if most <= spare {
                    y
                } else if least >= spare {
                    x * spare / least
                } else {
                    x + (y - x) * (spare - least) / (most - least)
                }
            })
            .map(f32::floor)
            .collect();
        let line = move |w: Length, h: Length| -> Element<'a, Act> { container(space()).width(w).height(h).style(move |_| container::Style { background: Some(c.hairline.into()), ..Default::default() }).into() };
        let row_of = |cells: &'a [doc::Line], font: Font, tall: f32| -> Element<'a, Act> {
            let mut r = iced::widget::Row::new().push(line(Length::Fixed(STROKE), Length::Fill));
            for (i, w) in widths.iter().enumerate() {
                let x = match align.get(i) {
                    Some(Align::Center) => Alignment::Center,
                    Some(Align::Right) => Alignment::End,
                    _ => Alignment::Start,
                };
                let inside: Element<'a, Act> = match cells.get(i) {
                    Some(words) => self.line(words, font, (TITLE, tall), *w, false, l),
                    None => space().into(),
                };
                r = r.push(container(inside).width(w + 2.0 * GAP_2).padding([GAP_1, GAP_2]).align_x(x)).push(line(Length::Fixed(STROKE), Length::Fill));
            }
            r.height(Length::Shrink).into()
        };
        let mut grid = column![line(Length::Fill, Length::Fixed(STROKE)), row_of(head, BOLD, high(TITLE, LINE_TIGHT)), line(Length::Fill, Length::Fixed(STROKE))];
        for r in rows {
            grid = grid.push(row_of(r, MEDIUM, high(TITLE, WORDS))).push(line(Length::Fill, Length::Fixed(STROKE)));
        }
        grid.width(Length::Shrink).into()
    }
}

/// Where blocks sit: in a list item (touching, but paragraph to paragraph), and inside
/// which kinds of list (a list steps in 2.25em only inside its own kind: Obsidian's).
#[derive(Debug, Clone, Copy, Default)]
struct Inside {
    item: bool,
    bullets: bool,
    numbers: bool,
}

/// A line's height on whole pixels. Every block's height is whole, so each line, face
/// and underline lands on whole pixels as Obsidian paints them (a page whose lines sat
/// at part pixels drew its code faces, tags and underlines soft, half a pixel over two
/// rows: 2026-11-23).
fn high(size: f32, ratio: f32) -> f32 {
    (size * ratio).round()
}

/// A face cut from its line (`tall`): `[top, bottom]` from the line's middle, of the
/// words' `size` (`CODE_FACE`), `side` across. iced paints a span's face over its
/// line's box grown by its padding, so the padding is the face less the line.
fn face(tall: f32, size: f32, [top, bottom]: [f32; 2], side: f32) -> Padding {
    let mid = tall / 2.0;
    Padding { top: -(mid + top * size).round(), bottom: (mid + bottom * size).round() - tall, left: side, right: side }
}

/// A span onto the line, with its room either side when it wants some.
fn place<'a>(spans: &mut Vec<Span<'a, usize>>, (s, side): (Span<'a, usize>, f32)) {
    if side > 0.0 {
        spans.extend([room(side), s, room(side)]);
    } else {
        spans.push(s);
    }
}

/// Room `wide` across beside code or a tag. A span's padding only paints (iced 0.14
/// `Span::padding`: "it only affects the bounds of the highlight"), so the room is
/// letters: two no-break spaces in the code letters (each of its spaces is one letter
/// wide; Rubik has no narrow ones), together `wide`. Two, not one: the code letters
/// reach higher over their foot than Rubik's, and a tag's room as one space (0.95 of
/// the words' size) lifted the line's highest letter, so each line holding a tag sat
/// its words 1 lower than the lines round it (2026-11-23, his find: the gaps over and
/// under a tag's line differed). Half that never reaches the words' height.
fn room<'a>(wide: f32) -> Span<'a, usize> {
    Span::new("\u{a0}\u{a0}").font(MONO).size(wide / 2.0 / letter())
}

/// Where code that wraps is cut, as Obsidian draws it (`box-decoration-break: clone`):
/// each line's piece starts with its room and its face ends inside the column. An iced
/// span's padding only paints, so a wrapped piece's face poked 4 out of the column at
/// 16 with its letters at the edge (2026-11-23, his ask). The line laid out `room` wide;
/// each cut found on the layout before it (code letters are all one width), at most 8.
fn code_cuts(mut spans: Vec<Span<'_, usize>>, size: f32, tall: f32, font: Font, room: f32) -> Vec<(usize, usize)> {
    spans.iter_mut().filter(|s| s.size.is_none()).for_each(|s| s.size = Some(Pixels(size)));
    let mut cuts = Vec::new();
    for _ in 0..8 {
        let p = <Renderer as iced::advanced::text::Renderer>::Paragraph::with_spans(iced::advanced::text::Text {
            content: &spans[..],
            bounds: Size::new(room, f32::INFINITY),
            size: Pixels(size),
            line_height: Pixels(tall).into(),
            font,
            align_x: iced::advanced::text::Alignment::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: iced::advanced::text::Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        });
        let next = spans.iter().enumerate().find_map(|(i, s)| {
            let lines = (s.font == Some(MONO) && s.highlight.is_some()).then(|| p.span_bounds(i))?;
            let (first, step) = (lines.first()?, letter() * s.size?.0);
            (lines.len() > 1).then(|| (i, ((room - first.x - s.padding.right) / step).floor().min((first.width / step).round()).max(1.0) as usize))
        });
        match next {
            Some((at, cut)) if cut_code(&mut spans, at, cut) => cuts.push((at, cut)),
            _ => break,
        }
    }
    cuts
}

/// Code span `at` cut after `cut` letters (word joiners don't count): its first piece,
/// a zero-wide break, the room, the rest. False when there is nothing to cut.
fn cut_code(spans: &mut Vec<Span<'_, usize>>, at: usize, cut: usize) -> bool {
    let Some(s) = spans.get(at).cloned() else { return false };
    let std::borrow::Cow::Borrowed(text) = s.text else { return false };
    let Some(byte) = text.char_indices().filter(|(_, c)| *c != doc::JOIN).nth(cut).map(|(b, _)| b) else { return false };
    let (a, b) = text.split_at(byte);
    let side = s.padding.left;
    let (mut first, mut rest) = (s.clone(), s);
    first.text = a.trim_end_matches(doc::JOIN).into();
    rest.text = b.trim_start_matches(doc::JOIN).into();
    spans.splice(at..=at, [first, Span::new("\u{200b}").font(MONO), room(side), rest]);
    true
}

/// One code letter's width at size 1, measured once (`0 0` less `00`).
fn letter() -> f32 {
    static WIDE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *WIDE.get_or_init(|| {
        let lay = |s: &str| {
            <Renderer as iced::advanced::text::Renderer>::Paragraph::with_text(iced::advanced::text::Text {
                content: s,
                bounds: Size::INFINITE,
                size: Pixels(100.0),
                line_height: LINE.into(),
                font: MONO,
                align_x: iced::advanced::text::Alignment::Left,
                align_y: iced::alignment::Vertical::Top,
                shaping: iced::advanced::text::Shaping::Advanced,
                wrapping: Wrapping::None,
            })
            .min_width()
        };
        ((lay("0\u{a0}0") - lay("00")) / 100.0).max(0.1)
    })
}

/// A heading's text size (0 = h1, the page's name's too), on whole pixels.
fn size(level: usize) -> f32 {
    (TITLE * LADDER[level.min(5)]).round()
}

fn rule<'a>(c: Colours) -> Element<'a, Act> {
    container(space()).width(Length::Fill).height(STROKE).style(move |_| container::Style { background: Some(c.hairline.into()), ..Default::default() }).into()
}

/// A picture file drawn: PNG / JPEG as they are, SVG in its own colours, never wider
/// than `most`.
pub fn picture(path: &Path, most: Option<u32>) -> Option<image::Handle> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        mp_ui::icon::drawing(&std::fs::read(path).ok()?, most)
    } else {
        Some(image::Handle::from_path(path))
    }
}

/// Every line of words on the page, lists, quotes and tables too.
fn walk(blocks: &[Block], f: &mut impl FnMut(&[Inline])) {
    for b in blocks {
        match b {
            Block::Para(l) | Block::Heading { line: l, .. } => f(l),
            Block::List { items, .. } => items.iter().for_each(|i| walk(&i.blocks, f)),
            Block::Quote(b) => walk(b, f),
            Block::Table { head, rows, .. } => head.iter().chain(rows.iter().flatten()).for_each(|l| f(l)),
            Block::Code { .. } | Block::Rule => {}
        }
    }
}

/// Every table, with the count `doc` gave it.
fn walk_tables(blocks: &[Block], f: &mut impl FnMut(usize, &[doc::Line], &[Vec<doc::Line>])) {
    for b in blocks {
        match b {
            Block::Table { head, rows, at, .. } => f(*at, head, rows),
            Block::List { items, .. } => items.iter().for_each(|i| walk_tables(&i.blocks, f)),
            Block::Quote(b) => walk_tables(b, f),
            _ => {}
        }
    }
}
