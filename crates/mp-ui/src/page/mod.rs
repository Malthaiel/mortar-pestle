//! The drawn page (M&P Notes plan, step 1 piece B; the approved new part): a page read
//! by `doc`, its links found by `links`, drawn as Obsidian's reading view lays it out,
//! held to the rulebook. Obsidian's own numbers (its 1.15.1 `app.css`, read 2026-11-22)
//! where the plan takes them: the heading ladder (1.618 / 1.462 / 1.318 / 1.188 /
//! 1.076 / 1 of the text, bold), 16 between blocks and 2.5 times that over a heading
//! after words, a list's 3ch then 2.25em in, the 700 line width, code at 0.875 of its
//! text, a missing link at 0.7. Colours the theme's (his picks 2026-11-22): links,
//! footnote numbers and tags `accent` (tags on the accent at 10%), highlights `on_accent`
//! on `accent`, code on `raised` (Obsidian's faint step) in the terminal's letters (Noto Sans Mono), slanted
//! words Onest tilted, ticks `mp_ui::switch::tick`, ticked lines `muted` struck
//! through (Obsidian's), lines `hairline`.
//!
//! Material Look step 18 (2026-12-03, his call: "keep everything the same as today
//! actually. i like todays look"): the page keeps Obsidian's ladder, bold headings, its
//! Medium 16 words and gaps, over Google's two Markdown mappings onto Material's type
//! scale (flutter_markdown `fromTheme` / `largeFromTheme`, its last commit `860ecde`).
//! Don't re-offer them.
//!
//! Apple Look step 6 (his picks 2026-12-09): the words and headings Apple's iPhone text
//! styles at their default size, Body 17 on 22, headings bold (`TEXT`, `HEADINGS`; the
//! Mac's Body 13 was "too small and hard to read"), here and in the strip's notes panel
//! alike; Obsidian's ratios (a list's step, faces, code at 0.875) and set gaps kept.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::colours::Colours;
use crate::icon::Pair;
use crate::measured::measured;
use crate::style::{CORNER_EXTRA_SMALL, CORNER_FULL, ICON, ICON_SM, LINE_TIGHT, Role, SELECTION, SPACE_50, SPACE_100, SPACE_150, SPACE_200, STROKE};
use crate::{BOLD, REGULAR};
use iced::advanced::text::Paragraph as _;
use iced::font::{Family, Style, Weight};
use iced::widget::text::{Span, Wrapping};
use iced::widget::{Column, column, container, image, mouse_area, row, space, stack, text, text_editor};
use iced::{Alignment, Color, Element, Font, Length, Padding, Pixels, Rectangle, Renderer, Size, border, mouse};

use doc::{Alignment as Align, Block, Doc, Inline, Item, Run};
use links::{Dest, Index};

pub mod doc;
pub mod fold;
pub mod icons;
pub mod links;
pub mod props;
pub mod reading;
pub mod vault;

/// The fonts a page needs past Onest, for an app to load before it draws one (iced
/// copies each into the heap). Slanted words are Onest tilted (his pick 2026-12-09,
/// Apple Look step 2: Onest has no slanted letters; Rubik's own before).
pub const FONTS: [&[u8]; 1] = [icons::FONT_TTF];

/// What a file in a vault is, by its end (Notes' side list, a link's page).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Page,
    /// A picture Notes draws itself (PNG, JPEG, SVG).
    Picture,
    /// A file its usual app opens (a PDF, other pictures).
    Other,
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

/// The terminal's letters (`fc-match monospace` on this PC), linked into the apps' font
/// folder by dots' `install.sh`; a 400 face, so it never stands in for Onest's 454 / 700.
pub const MONO: Font = Font { family: Family::Name("Noto Sans Mono"), weight: Weight::Normal, ..Font::DEFAULT };
/// Obsidian's readable line width (`--file-line-width`).
pub const LINE_WIDTH: f32 = 700.0;
/// The page's words and headings h1 to h6 (the page's name takes h1's): Apple's iPhone
/// and iPad text styles at their default size (the HIG's Typography, "iOS, iPadOS Dynamic
/// Type sizes", Large (default); his pick 2026-12-09 after the Mac's Body 13 was "too small
/// and hard to read"; Obsidian's 16 at 1.5 before that): Body 17 on 22; Large Title 34 /
/// 41, Title 1 28 / 34, Title 2 22 / 28, Title 3 20 / 25, Headline 17 / 22, Body 17 / 22,
/// each its emphasized weight (his pick: bold headings); SF Pro's tracking by size (the
/// Apple Sheet's Tracking). Every room the page reckons in its words' size (a list's
/// step, a bullet, a face, a callout's line) follows it; Obsidian's set gaps (16 between
/// blocks) stay.
const TEXT: Role = Role { size: 17.0, line: 22.0, weight: Weight::Normal, tracking: -0.43 };
const SIZE: f32 = TEXT.size;
const WORDS: f32 = TEXT.line / TEXT.size;
const HEADINGS: [Role; 6] = [
    Role { size: 34.0, line: 41.0, weight: Weight::Bold, tracking: 0.40 },
    Role { size: 28.0, line: 34.0, weight: Weight::Bold, tracking: 0.38 },
    Role { size: 22.0, line: 28.0, weight: Weight::Bold, tracking: -0.26 },
    Role { size: 20.0, line: 25.0, weight: Weight::Semibold, tracking: -0.45 },
    Role { size: 17.0, line: 22.0, weight: Weight::Semibold, tracking: -0.43 },
    Role { size: 17.0, line: 22.0, weight: Weight::Semibold, tracking: -0.43 },
];
/// The details box's words: Apple's Subhead on the same set (15 on 20), under the page's
/// as Obsidian's 14 sit under its 16.
const DETAIL: Role = Role { size: 15.0, line: 20.0, weight: Weight::Normal, tracking: -0.23 };
/// The room under the page's name, of its size (`--inline-title-margin-bottom`).
const NAME_GAP: f32 = 0.5;
/// Iconize's room after a picked picture: before the page's name 8 (`.iconize-title-icon`
/// `margin-right: var(--size-4-2)`), before a link's words 4 (`.iconize-icon-in-link`,
/// `--size-2-2`).
const NAME_PICTURE_GAP: f32 = 8.0;
const LINK_PICTURE_GAP: f32 = 4.0;
/// Obsidian's code and tag size, of the words round them (`--font-smaller`).
const SMALLER: f32 = 0.875;
/// The room under a page's last block a click writes in (a new block at its end).
const END_ROOM: f32 = 96.0;
/// A missing link's strength (`--link-unresolved-opacity`).
const MISSING: f32 = 0.7;
/// Obsidian's step in for a list (`li` margin 3ch: three of its Inter noughts, its
/// words 30 in at 16 on a photo here; Rubik's noughts were 31, 2026-11-23), and for a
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

/// Obsidian's tight line (`--line-height-tight`: callout titles).
const TIGHT: f32 = 1.3;
/// A callout's room (his ask 2026-12-04, "make the spacing even everywhere"; was
/// Obsidian's 12 round and 24 on the left): 16 from its face's edge to the ink on every
/// side, a box inside it 16 from each side; and 20 over a callout first inside it
/// (Obsidian's `.callout-content .callout`).
const CALLOUT_ROOM: f32 = SPACE_200;
const CALLOUT_NEST: f32 = 20.0;
/// The details box (Obsidian's `.metadata-*`): its rows' least height
/// (`--metadata-input-height`, 1.75 of 16) and gap (`--metadata-gap`), its key column
/// (9em, less the 4 the box sits left of the words), a pill's room over and under it
/// (.25em), and the fold arrow's slot left of the heading (its `inset-inline-start:
/// -22px` and padding 6, in our 16 margin). The heading the page's words, the rows
/// `DETAIL`, each on Apple's line (Apple Look step 6; Obsidian's 1.2 of 16, 1.5 and 1.3
/// of 14 before).
const DETAILS_HEAD: f32 = TEXT.line;
const DETAILS_ROW: f32 = 28.0;
const DETAILS_GAP: f32 = 3.0;
const DETAILS_LINE: f32 = DETAIL.line;
const DETAILS_KEY: f32 = 140.0;
const PILL_LINE: f32 = DETAIL.line;
const PILL_ROOM: f32 = 3.0;
const DETAILS_ARROW: f32 = 20.0;

/// A callout kind's picture (Boxicons' nearest to Obsidian's Lucide one) and whether it
/// takes `warn` (Obsidian's red kinds), by its names and their aliases; any other kind
/// is a note.
fn callout_look(kind: &str) -> (&'static str, bool) {
    match kind {
        "abstract" | "summary" | "tldr" => ("clipboard-detail", false),
        "info" => ("info-circle", false),
        "todo" => ("check-circle", false),
        "tip" | "hint" | "important" => ("flame", false),
        "success" | "check" | "done" => ("check", false),
        "question" | "help" | "faq" => ("help-circle", false),
        "warning" | "caution" | "attention" => ("alert-triangle", false),
        "failure" | "fail" | "missing" => ("x", true),
        "danger" | "error" => ("bolt", true),
        "bug" => ("bug", true),
        "example" => ("list-ul", false),
        "quote" | "cite" => ("quote-left", false),
        _ => ("pencil", false),
    }
}

/// A detail kind's picture (Boxicons' nearest to Obsidian's for its property types).
fn detail_picture(kind: props::Kind) -> &'static str {
    match kind {
        props::Kind::Text => "align-left",
        props::Kind::List => "list-ul",
        props::Kind::Tags => "tag",
        props::Kind::Aliases => "redo",
        props::Kind::Number => "hashtag",
        props::Kind::Checkbox => "check-square",
        props::Kind::Date => "calendar",
        props::Kind::DateTime => "clock",
        props::Kind::Unknown => "help-circle",
    }
}

/// What the page tells the window.
#[derive(Debug, Clone)]
pub enum Act {
    Link(usize),
    Copy(usize),
    /// The pointer came onto (or off) a code block.
    CodeIn(Option<usize>),
    Spot(Spot, Rectangle),
    /// A fold pressed: which, and whether it was open.
    Fold(Fold, bool),
    /// The pointer onto (or off) the page details' heading.
    DetailsOver(bool),
    /// Typing on the page (his ask 2026-11-26): a page-level block clicked (its words to
    /// type in), the room under the last one clicked (a new block at the end), a key in
    /// the words, Esc; `Saved`, handed back to the window: the page changed on the drive,
    /// read it again (`reading::Reading::reread` after).
    Edit(usize),
    EditEnd,
    Type(text_editor::Action),
    Leave,
    Saved,
    /// A new page's name being typed (Obsidian's picked "Untitled"), and Enter on it:
    /// handed back to the window, which renames the file.
    Name(String),
    Named,
    /// Selecting the drawn words (his ask 2026-12-04): the byte under the pointer in
    /// selectable text `n` (counted in draw order, `Page::texts`), on a press over it
    /// (`true`) or as a held press moves over it; a press on the page (on a page-level
    /// block, or on the name or the footnotes: `None`, a click there types nowhere), and
    /// its let go over one of them.
    Point(usize, usize, bool),
    Down(Option<usize>),
    Up,
    /// A list item's tick pressed: its letter's byte in `Page::source` (`reading` flips it
    /// in the file).
    Tick(usize),
}

/// A place in the drawn words: the selectable text (draw order) and the byte in it.
pub type Mark = (usize, usize);

/// What folds on a page (piece C): its details box, a callout by its count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fold {
    Details,
    Callout(usize),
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
    /// How open each fold the window has moved is now (0 shut, 1 open); the rest rest
    /// as the page wrote them.
    pub open: &'a HashMap<Fold, f32>,
    /// The pointer on the details' heading (its fold arrow shows).
    pub details_over: bool,
    /// The words being typed in, and where on the page they stand (in its words as read):
    /// the blocks there are drawn as these words.
    pub edit: Option<(Range<usize>, &'a text_editor::Content)>,
    /// A new page's name in its box, where the page's name stands (`name_box`).
    pub name: Option<&'a str>,
    /// The words selected, first mark first.
    pub select: Option<(Mark, Mark)>,
}

/// A new page's name box: one at a time, so one name (its keys asked for as it opens).
pub fn name_box() -> iced::widget::Id {
    iced::widget::Id::new("mp-ui-page-name")
}

pub struct Page {
    pub title: String,
    /// The page's file and its words as read (typing on it splices them).
    pub path: PathBuf,
    pub source: String,
    /// The picture picked for the page (`icons::Picks`), and for each link's page.
    picture: Option<char>,
    link_pictures: HashMap<usize, char>,
    pub doc: Doc,
    pub dests: Vec<Dest>,
    /// Each picture shown on the page, by its link.
    pictures: HashMap<usize, image::Handle>,
    /// Each table's columns (by its count): their narrowest and widest words, measured once,
    /// on the table's first draw: a page made before the window's fonts load (an app's first
    /// page: iced loads them as its first window opens) measured another font, and its
    /// columns broke their words ("Size" as "Siz" / "e", 2026-11-26).
    columns: std::cell::RefCell<HashMap<usize, Vec<(f32, f32)>>>,
    /// The room the words have (the page's column, measured; the line width until then).
    pub room: f32,
    /// Where each line's code is cut where it wraps (`code_cuts`), by the line, its part
    /// (pictures part it) and its room: found once, not on every redraw.
    cuts: std::cell::RefCell<HashMap<(usize, usize, u32), Vec<(usize, usize)>>>,
    /// The selectable texts as last drawn (`view` counts them again), for a copy.
    pub(crate) texts: std::cell::RefCell<Texts>,
}

/// The selectable texts drawn, in draw order: each text's words, and the gap a copy
/// puts before the next one (the widest asked since the last text).
#[derive(Default)]
pub(crate) struct Texts {
    pub list: Vec<Drawn>,
    gap: &'static str,
    /// Off while the details box draws (not selectable in this step).
    off: bool,
}

/// A selectable text as drawn: its words (every span's, in order: the bytes `Act::Point`
/// counts in), the bytes a copy leaves out (`shown_only`), and what a copy puts between
/// it and the text before it.
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    pub words: String,
    skip: Vec<Range<usize>>,
    gap: &'static str,
}

/// What a copy puts between two texts, least first: a table's cells, a list's items
/// and a table's rows (and a line a picture parts), blocks.
const GAPS: [&str; 4] = ["", "\t", "\n", "\n\n"];

impl Page {
    pub fn new(path: &Path, source: &str, index: &Index, picks: &crate::page::icons::Picks, room: f32) -> Self {
        let doc = doc::read(source);
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let dests = index.dests(&doc.links, path);
        let link_pictures = dests.iter().enumerate().filter_map(|(i, d)| if let Dest::File(p, _) = d { Some((i, picks.letter(p)?)) } else { None }).collect();
        let mut page = Self {
            title,
            path: path.to_path_buf(),
            source: source.to_string(),
            picture: picks.letter(path),
            link_pictures,
            dests,
            doc,
            pictures: HashMap::new(),
            columns: Default::default(),
            room,
            cuts: Default::default(),
            texts: Default::default(),
        };
        page.found();
        page
    }

    fn found(&mut self) {
        let mut shown = Vec::new();
        std::iter::once(&self.doc.blocks).chain(&self.doc.notes).for_each(|b| walk(b, &mut |l| shown.extend(l.iter().filter_map(|i| if let Inline::Picture { link, .. } = i { Some(*link) } else { None }))));
        self.pictures = shown.into_iter().filter_map(|link| Some((link, picture(self.dest_path(link)?, Some(self.room as u32))?))).collect();
    }

    fn dest_path(&self, link: usize) -> Option<&Path> {
        match self.dests.get(link)? {
            Dest::File(p, _) if kind(p) == Some(Kind::Picture) => Some(p),
            _ => None,
        }
    }

    /// A cell's narrowest (its longest word) and widest (one line) width, in the letters
    /// it is drawn in (the heading row's are bold: measured in Medium, "Size" broke into
    /// "Siz" / "e", 2026-11-26).
    fn natural(&self, cell: &[Inline], font: Font, c: &Colours) -> (f32, f32) {
        let mut spans = Vec::new();
        cell.iter().for_each(|i| place(&mut spans, self.inline_words(i, font, SIZE, high(SIZE, WORDS), false, None, c)));
        let lay = |w: f32| {
            <Renderer as iced::advanced::text::Renderer>::Paragraph::with_spans(iced::advanced::text::Text {
                content: &spans[..],
                bounds: Size::new(w, f32::INFINITY),
                size: Pixels(SIZE),
                line_height: WORDS.into(),
                font,
                align_x: iced::advanced::text::Alignment::Left,
                align_y: iced::alignment::Vertical::Top,
                shaping: iced::advanced::text::Shaping::Advanced,
                wrapping: Wrapping::Word,
            })
            .min_width()
        };
        (lay(1.0).ceil(), lay(f32::INFINITY).ceil())
    }

    /// The whole page: its name, its details, its words.
    pub fn view<'a>(&'a self, l: &Look<'a>) -> Element<'a, Act> {
        self.draw(l, true)
    }

    /// The page less its name and details (the right panel shows those in a box of their
    /// own, `head`; his ask 2026-12-05).
    pub fn body<'a>(&'a self, l: &Look<'a>) -> Element<'a, Act> {
        self.draw(l, false)
    }

    /// The page's name over its details (if it has any), drawn as atop the page; the
    /// details fill what room the caller gives it, scrolling (`scroll::list`). Not
    /// selectable: `body` numbers the page's texts afresh.
    pub fn head<'a>(&'a self, l: &Look<'a>) -> Element<'a, Act> {
        self.texts.borrow_mut().off = true;
        let mut head = column![self.title(l)];
        if !self.doc.details.is_empty() {
            head = head.push(crate::scroll::list(self.details(l, false), l.c).height(Length::Fill));
        }
        self.texts.borrow_mut().off = false;
        head.into()
    }

    /// The name atop the page, its gap under it.
    fn title<'a>(&'a self, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        let h = heading(0);
        let tall = h.line;
        let picture = |p: char| text(p.to_string()).font(crate::page::icons::FONT).size(h.size).line_height(Pixels(tall)).color(c.on_surface);
        let name = || self.selectable(vec![Span::new(self.title.as_str())], h.size, l).font(h.font()).line_height(Pixels(tall)).color(c.on_surface);
        // A picked picture before it, on its first line (Iconize's flex row: a long name
        // wraps beside the picture, not under it).
        let title: Element<'a, Act> = match (l.name, self.picture) {
            // A new page's name typed where it stands, in its size and weight.
            (Some(words), _) => crate::field::bare("", words, &c).id(name_box()).size(h.size).font(h.font()).line_height(Pixels(tall)).on_input(Act::Name).on_submit(Act::Named).into(),
            (None, Some(p)) => pressed(row![picture(p), name()].spacing(NAME_PICTURE_GAP), None),
            (None, None) => pressed(name(), None),
        };
        container(title).padding(Padding::default().bottom((h.size * NAME_GAP).round())).into()
    }

    /// The page, with its name and details (`head`) or without.
    fn draw<'a>(&'a self, l: &Look<'a>, head: bool) -> Element<'a, Act> {
        let c = l.c;
        *self.texts.borrow_mut() = Texts::default();
        let mut page = column![];
        if head {
            page = page.push(self.title(l));
            if !self.doc.details.is_empty() {
                page = page.push(self.details(l, true));
            }
        }
        page = page.push(self.blocks(&self.doc.blocks, self.room, l, false, Inside { top: true, ..Inside::default() }));
        if !self.doc.notes.is_empty() {
            self.gap("\n\n");
            let notes = Column::with_children(self.doc.notes.iter().enumerate().map(|(n, blocks)| {
                let number = container(text(format!("{}.", n + 1)).size(SIZE).line_height(Pixels(high(SIZE, WORDS))).color(c.outline)).width((SIZE * STEP).round()).padding(Padding::default().right(SPACE_100)).align_x(Alignment::End);
                measured(pressed(row![number, self.blocks(blocks, self.room - (SIZE * STEP).round(), l, false, Inside { item: true, ..Inside::default() })], None), move |r| Act::Spot(Spot::Note(n), r)).into()
            }));
            page = page.push(container(column![rule(c), notes].spacing(SPACE_200)).padding(Padding::default().top(SPACE_200)));
        }
        // Under the last block, room a click writes a new one in (Obsidian's page ends in
        // room to click under it).
        let end = mouse_area(space().width(Length::Fill).height(END_ROOM)).on_press(Act::EditEnd).interaction(mouse::Interaction::Text);
        measured(container(page.push(end)).max_width(LINE_WIDTH).width(Length::Fill), |r| Act::Spot(Spot::Top, r)).into()
    }

    /// A selectable text (`spans` sized `size` as `crate::rich`): numbered in draw order
    /// and kept for a copy, the selection lit on it, the byte under a press and a held
    /// drag told (`Act::Point`). Plain while the details box draws.
    fn selectable<'a>(&self, spans: Vec<Span<'a, usize>>, size: f32, l: &Look<'a>) -> iced::widget::text::Rich<'a, usize, Act> {
        let mut texts = self.texts.borrow_mut();
        if texts.off {
            return crate::rich(spans, size);
        }
        let n = texts.list.len();
        let gap = std::mem::take(&mut texts.gap);
        texts.list.push(drawn(&spans, gap));
        let spans = match lit_range(l.select, n) {
            Some(r) => lit(spans, r, Color { a: SELECTION, ..l.c.primary }),
            None => spans,
        };
        crate::rich(spans, size).on_point(move |at, press| Act::Point(n, at, press))
    }

    /// A copy puts `gap` before the next text, unless a wider one was asked (`GAPS`).
    fn gap(&self, gap: &'static str) {
        let rank = |g: &str| GAPS.iter().position(|x| *x == g).unwrap_or(0);
        let mut texts = self.texts.borrow_mut();
        if rank(gap) > rank(texts.gap) {
            texts.gap = gap;
        }
    }

    /// Blocks one under another, 16 apart (2.5 times that over a heading after words);
    /// in a list item: touching, but paragraph to paragraph.
    fn blocks<'a>(&'a self, blocks: &'a [Block], room: f32, l: &Look<'a>, done: bool, inside: Inside) -> Element<'a, Act> {
        let mut out = Column::new();
        let mut before: Option<&Block> = None;
        // The page's own blocks: the one typed in drawn as its words (once, over all the
        // blocks its words now span), each other one a click away from it.
        let mut typed = false;
        for (i, b) in blocks.iter().enumerate() {
            let span = self.doc.spans.get(i).cloned().unwrap_or_default();
            if let Some((at, content)) = l.edit.clone().filter(|_| inside.top)
                && (span.start < at.end && at.start < span.end || at.is_empty() && span.start >= at.start)
            {
                if !typed {
                    let gap = if before.is_some() { SPACE_200 } else { 0.0 };
                    out = out.push(container(self.typing(content, room, l)).padding(Padding::default().top(gap)));
                    typed = true;
                }
                if !at.is_empty() {
                    before = Some(b);
                    continue;
                }
            }
            let gap = match (before, b) {
                (None, _) => 0.0,
                (Some(Block::Para(_) | Block::Code { .. } | Block::Table { .. } | Block::List { .. }), Block::Heading { .. }) => SPACE_200 * 2.5,
                (Some(Block::Para(_)), Block::Para(_)) => SPACE_200,
                // `.callout-content .callout { margin-top: 20px }`, over the words' 16.
                (Some(_), Block::Callout { .. }) if inside.callout => CALLOUT_NEST,
                _ if inside.item => 0.0,
                _ => SPACE_200,
            };
            self.gap(if inside.item { "\n" } else { "\n\n" });
            let drawn = self.block(b, room, l, done, Inside { top: false, ..inside });
            // A click types in it; a press dragged selects (`reading`).
            let drawn: Element<'a, Act> = if inside.top { pressed(drawn, Some(i)) } else { drawn };
            out = out.push(container(drawn).padding(Padding::default().top(gap)));
            before = Some(b);
        }
        if let Some((_, content)) = l.edit.clone().filter(|_| inside.top && !typed) {
            let gap = if before.is_some() { SPACE_200 } else { 0.0 };
            out = out.push(container(self.typing(content, room, l)).padding(Padding::default().top(gap)));
        }
        out.into()
    }

    /// The words being typed in, in the page's words' size and lines (Obsidian's source
    /// view of that block); Esc leaves them.
    fn typing<'a>(&'a self, content: &'a text_editor::Content, room: f32, l: &Look<'a>) -> Element<'a, Act> {
        crate::field::area("", content, &l.c)
            .id(reading::typing())
            .size(SIZE)
            .line_height(Pixels(high(SIZE, WORDS)))
            .width(room)
            .on_action(Act::Type)
            .key_binding(|key| match key.key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => Some(text_editor::Binding::Custom(Act::Leave)),
                _ => text_editor::Binding::from_key_press(key),
            })
            .into()
    }

    fn block<'a>(&'a self, b: &'a Block, room: f32, l: &Look<'a>, done: bool, inside: Inside) -> Element<'a, Act> {
        let c = l.c;
        match b {
            Block::Para(line) => self.line(line, REGULAR, (SIZE, high(SIZE, WORDS)), room, done, l),
            Block::Heading { level, line, at } => {
                let at = *at;
                let step = (*level as usize).clamp(1, 6) - 1;
                let h = heading(step);
                measured(self.line(line, h.font(), (h.size, h.line), room, false, l), move |r| Act::Spot(Spot::Heading(at), r)).into()
            }
            Block::List { start, items } => self.list(*start, items, room, l, inside),
            Block::Quote(blocks) => {
                let bar = container(space()).width(STROKE).height(Length::Fill).style(move |_| container::Style { background: Some(c.outline_variant.into()), ..Default::default() });
                row![bar, container(self.blocks(blocks, room - SPACE_200 - STROKE, l, done, Inside { item: false, ..inside })).padding(Padding::default().left(SPACE_200))].height(Length::Shrink).into()
            }
            Block::Code { text: words, at } => self.code(words, *at, l),
            Block::Table { align, head, rows, at } => self.table(align, head, rows, *at, room, l),
            Block::Rule => rule(c),
            Block::Callout { kind, title, fold, blocks, at } => self.callout(kind, title, *fold, blocks, *at, room, l),
        }
    }

    /// A callout (Obsidian's, measured on its screen 2026-11-24): a box of its colour at
    /// 10% (`accent`, `warn` for danger, failure and bug: his picks), corner 4,
    /// `CALLOUT_ROOM` from its edge to the ink all round (the blank round the drawn
    /// letters read off the font, `words::blank`: over the title's picture and capitals,
    /// left of the picture, under the last line's letters' foot); its picture and bold
    /// title in its colour on a 1.3 line, 4 apart; its blocks 16 under the title (20 when
    /// they start with a callout). One that folds turns its arrow and slides its blocks
    /// (`fold`) when its title is pressed; shut, the room under its title takes over.
    #[allow(clippy::too_many_arguments)]
    fn callout<'a>(&'a self, kind: &str, title: &'a [Inline], fold: Option<bool>, blocks: &'a [Block], at: usize, room: f32, l: &Look<'a>) -> Element<'a, Act> {
        let (picture, warn) = callout_look(kind);
        let tint = if warn { l.c.error } else { l.c.primary };
        // On whole pixels (1.3 of 16 was 20.8: Obsidian's boxes are 100.8 tall on part
        // pixels and paint 100 or 101 by turns; 21 drifted least over a page).
        let tall = high(SIZE, TIGHT);
        let glyph = |name: &str| crate::page::icons::letter(name).map(String::from).unwrap_or_default();
        let letter = |name: &str| text(glyph(name)).font(crate::page::icons::FONT).size(SIZE).line_height(Pixels(tall)).color(tint);
        let open = fold.map_or(1.0, |f| l.open.get(&Fold::Callout(at)).copied().unwrap_or(if f { 1.0 } else { 0.0 }));
        // Over and under the title: from its capitals' top and its letters' foot, the same
        // in every box whatever its picture; the picture slides left by its own blank, so
        // its ink starts where the words' do, `CALLOUT_ROOM` in (a box inside too).
        let [_, cap_top, _, cap_foot] = crate::words::blank("H", SIZE, tall, BOLD);
        let (top, under_title) = ((CALLOUT_ROOM - cap_top).round(), (CALLOUT_ROOM - cap_foot).round());
        let pic_left = crate::words::blank(&glyph(picture), SIZE, tall, crate::page::icons::FONT)[0].round();
        let inner = room - 2.0 * CALLOUT_ROOM;
        let arrow = fold.map(|_| letter(if open > 0.5 { "chevron-down" } else { "chevron-right" }));
        let words = inner - SIZE + pic_left - SPACE_50 - arrow.as_ref().map_or(0.0, |_| SIZE + SPACE_50 + SPACE_100);
        let mut head = row![container(letter(picture)).padding(Padding::default().left(-pic_left)), container(self.tinted(title, BOLD, (SIZE, tall), words, false, Some(tint), l)).max_width(words)].spacing(SPACE_50);
        if let Some(a) = arrow {
            head = head.push(container(a).padding(Padding::default().right(SPACE_100)));
        }
        let head: Element<'a, Act> = match fold {
            Some(_) => mouse_area(head).on_press(Act::Fold(Fold::Callout(at), open > 0.5)).interaction(mouse::Interaction::Pointer).into(),
            None => head.into(),
        };
        let mut inside = column![head];
        // Shut (or with no blocks), the room under the title's ink is the box's foot; open,
        // the room under the last block's: the one fades into the other as the body slides.
        let mut shut = 1.0;
        if let Some(last) = blocks.last() {
            let gap = if matches!(blocks.first(), Some(Block::Callout { .. })) { CALLOUT_NEST } else { SPACE_200 };
            let under = (CALLOUT_ROOM - foot(last)).round();
            let body = container(self.blocks(blocks, inner, l, false, Inside { callout: true, ..Inside::default() })).padding(Padding::default().top(gap).bottom(under));
            inside = inside.push(if fold.is_some() { Element::from(crate::page::fold::reveal(body, open)) } else { body.into() });
            shut = 1.0 - open;
        }
        if shut > 0.0 {
            inside = inside.push(space().height(under_title * shut));
        }
        let face = Color { a: TAG_TINT, ..tint };
        container(inside)
            .padding(Padding { top, right: CALLOUT_ROOM, bottom: 0.0, left: CALLOUT_ROOM })
            .width(Length::Fill)
            .style(move |_| container::Style { background: Some(face.into()), border: border::rounded(CORNER_EXTRA_SMALL), ..Default::default() })
            .into()
    }

    /// The page's details (Obsidian's Properties, measured on its screen 2026-11-24): the
    /// heading "Properties" (16, `ink`) and a row a detail, 3 apart, each its kind's
    /// picture and key (`muted`, 14) in a 144 column, its value (`ink`, 14) after; 8 over
    /// and under, 32 to the page's words. Its heading pressed folds the rows; its fold
    /// arrow shows in the margin while pointed at or shut. Obsidian's editing parts (a
    /// value's `x`, Add property, the date picker) are not drawn: nothing is edited yet.
    /// `titled` false: the rows alone, no heading or fold (the right panel's box, his ask 2026-12-05).
    fn details<'a>(&'a self, l: &Look<'a>, titled: bool) -> Element<'a, Act> {
        self.texts.borrow_mut().off = true;
        let c = l.c;
        let open = l.open.get(&Fold::Details).copied().unwrap_or(1.0);
        let arrow: Element<'a, Act> = if l.details_over || open < 1.0 {
            let name = if open > 0.5 { "chevron-down" } else { "chevron-right" };
            text(crate::page::icons::letter(name).map(String::from).unwrap_or_default()).font(crate::page::icons::FONT).size(ICON_SM as f32).line_height(Pixels(DETAILS_HEAD)).color(if open < 1.0 { c.primary } else { c.outline }).into()
        } else {
            space().width(ICON_SM as f32).into()
        };
        let heading = row![container(arrow).width(DETAILS_ARROW), text("Properties").size(SIZE).line_height(Pixels(DETAILS_HEAD)).color(c.on_surface)];
        let heading = mouse_area(container(heading).padding(Padding { top: SPACE_50, bottom: SPACE_50, left: -DETAILS_ARROW, right: 0.0 }))
            .on_press(Act::Fold(Fold::Details, open > 0.5))
            .on_enter(Act::DetailsOver(true))
            .on_exit(Act::DetailsOver(false))
            .interaction(mouse::Interaction::Pointer);
        let words = self.room - DETAILS_KEY - 2.0 * SPACE_100;
        let rows = Column::with_children(self.doc.details.iter().map(|d| {
            let key = row![
                text(crate::page::icons::letter(detail_picture(d.kind)).map(String::from).unwrap_or_default()).font(crate::page::icons::FONT).size(ICON as f32).line_height(Pixels(ICON as f32)).color(c.on_surface_variant),
                text(d.key.as_str()).size(DETAIL.size).line_height(Pixels(DETAILS_LINE)).color(c.on_surface_variant).wrapping(Wrapping::None)
            ]
            .spacing(SPACE_100)
            .align_y(Alignment::Center);
            let key = container(key).width(DETAILS_KEY).height(DETAILS_ROW).align_y(Alignment::Center).clip(true);
            row![key, self.detail_value(d, words, l)].into()
        }))
        .spacing(DETAILS_GAP);
        if !titled {
            return rows.into();
        }
        let body = column![heading, crate::page::fold::reveal(container(rows).padding(Padding::default().top(SPACE_100)), open)];
        self.texts.borrow_mut().off = false;
        container(body).padding(Padding::default().top(SPACE_100).bottom(SPACE_100 + 2.0 * SPACE_200)).into()
    }

    /// A detail's value, `words` wide: words (three lines at most), pills for a list's
    /// items and tags, a tick, Obsidian's faint "Empty", or what can't be drawn in `warn`.
    fn detail_value<'a>(&'a self, d: &'a doc::Detail, words: f32, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        let plain = |t: &'a str, colour: Color| -> Element<'a, Act> { text(t).size(DETAIL.size).line_height(Pixels(DETAILS_LINE)).color(colour).into() };
        let pad = |e: Element<'a, Act>, top: f32| -> Element<'a, Act> { container(e).padding([top, SPACE_100]).width(Length::Fill).into() };
        // A line of words in the middle of its row, as the key beside it.
        let mid = (DETAILS_ROW - DETAILS_LINE) / 2.0;
        match &d.value {
            doc::Shown::Empty => pad(plain("Empty", c.outline), mid),
            doc::Shown::Warn(w) => pad(plain(w.as_str(), c.error), mid),
            doc::Shown::Tick(done) => pad(crate::switch::tick(*done, l.check, None, &c), (DETAILS_ROW - crate::switch::TICK) / 2.0),
            doc::Shown::Lines(lines) => match d.kind {
                props::Kind::List | props::Kind::Aliases | props::Kind::Tags => {
                    let tag = d.kind == props::Kind::Tags;
                    let pills = lines.iter().map(|line| {
                        let (face, ink) = if tag { (Color { a: TAG_TINT, ..c.primary }, c.primary) } else { (c.surface_container_high, c.on_surface) };
                        let side = (DETAIL.size * TAG_SIDE).round();
                        let inside = if tag { self.tinted(line, REGULAR, (DETAIL.size, PILL_LINE), words, false, Some(ink), l) } else { self.line(line, REGULAR, (DETAIL.size, PILL_LINE), words - 2.0 * side, false, l) };
                        container(inside).padding([PILL_ROOM, side]).style(move |_| container::Style { background: Some(face.into()), border: border::rounded(CORNER_FULL), ..Default::default() }).into()
                    });
                    pad(iced::widget::Row::with_children(pills).spacing(SPACE_50).wrap().into(), (DETAILS_ROW - PILL_LINE - 2.0 * PILL_ROOM) / 2.0)
                }
                // Obsidian's long words stop at three lines.
                _ => pad(container(Column::with_children(lines.iter().map(|line| self.line(line, REGULAR, (DETAIL.size, DETAILS_LINE), words, false, l)))).max_height(3.0 * DETAILS_LINE).clip(true).into(), mid),
            },
        }
    }

    /// A line of words `room` wide (`done`: a ticked line's, `muted` and struck through),
    /// in letters `size`, each line `tall` (whole pixels: `high`); a picture in it stands on its own line.
    fn line<'a>(&'a self, line: &'a [Inline], font: Font, (size, tall): (f32, f32), room: f32, done: bool, l: &Look<'a>) -> Element<'a, Act> {
        self.tinted(line, font, (size, tall), room, done, None, l)
    }

    /// `line` with its plain words in `tint` (a callout's title).
    #[allow(clippy::too_many_arguments)]
    fn tinted<'a>(&'a self, line: &'a [Inline], font: Font, (size, tall): (f32, f32), room: f32, done: bool, tint: Option<Color>, l: &Look<'a>) -> Element<'a, Act> {
        let ink = tint.unwrap_or(if done { l.c.on_surface_variant } else { l.c.on_surface });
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
            if part > 0 {
                self.gap("\n");
            }
            self.selectable(spans, size, l).font(font).line_height(Pixels(tall)).color(ink).wrapping(Wrapping::WordOrGlyph).on_link_click(Act::Link).into()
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
                    place(&mut spans, self.inline_words(i, font, size, tall, done, tint, &l.c));
                    if let Some(arrow) = self.web_end(line, k, size, &l.c) {
                        spans.push(arrow);
                    }
                }
            }
        }
        if !spans.is_empty() {
            parts.push(words(spans, parts.len()));
        }
        if parts.len() == 1 { parts.pop().unwrap_or_else(|| space().into()) } else { Column::with_children(parts).spacing(SPACE_50).into() }
    }

    /// A run (or a picture that isn't one: `![[Note]]`, a link for now) as a span, with
    /// the room it wants either side (code and tags).
    #[allow(clippy::too_many_arguments)]
    fn inline_words<'a>(&'a self, i: &'a Inline, font: Font, size: f32, tall: f32, done: bool, tint: Option<Color>, c: &Colours) -> (Span<'a, usize>, f32) {
        match i {
            Inline::Run(r) => self.span(r, font, size, tall, done, tint, c),
            Inline::Picture { link, words, .. } => (self.span_link(Span::new(words.as_str()), *link, c), 0.0),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn span<'a>(&'a self, r: &'a Run, font: Font, size: f32, tall: f32, done: bool, tint: Option<Color>, c: &Colours) -> (Span<'a, usize>, f32) {
        let m = r.marks;
        let ink = tint.unwrap_or(if done { c.on_surface_variant } else { c.on_surface });
        // Code and tags as tall as the words' line, so a line of only code is as tall as
        // any (Chromium's strut); their faces cut from it (`face`).
        let line = Pixels(tall);
        let mut f = if m.bold { BOLD } else { font };
        if m.italic {
            f.style = Style::Italic;
        }
        let small = (size * SMALLER).round();
        let mut s = Span::new(r.text.as_str()).font(f).color(ink).strikethrough(m.strike || done);
        let mut side = 0.0;
        if m.code {
            side = small * CODE_SIDE;
            s = s.font(MONO).size(small).line_height(line).background(c.surface_container_high).border(border::rounded(CORNER_EXTRA_SMALL)).padding(face(tall, size, CODE_FACE, side));
        }
        if m.mark {
            s = s.background(c.primary).color(c.on_primary).padding(face(tall, size, MARK_FACE, 0.0));
        }
        if m.tag {
            side = small * TAG_SIDE;
            s = s.size(small).line_height(line).color(c.primary).background(Color { a: TAG_TINT, ..c.primary }).border(border::rounded(CORNER_FULL)).padding(face(tall, size, TAG_FACE, side));
        }
        if m.note {
            s = s.size(small);
        }
        if m.icon {
            s = s.font(crate::page::icons::FONT);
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
        let arrow = crate::page::icons::letter(crate::page::icons::WEB)?;
        Some(Span::new(arrow.to_string()).font(crate::page::icons::FONT).size(size * WEB_SIZE).color(c.on_surface).link(*link))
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
        Some(Span::new(p.to_string()).font(crate::page::icons::FONT).color(c.primary).link(link))
    }

    /// Words made a link: `accent`, underlined; dimmed and not pressable when it goes nowhere.
    fn span_link<'a>(&self, s: Span<'a, usize>, link: usize, c: &Colours) -> Span<'a, usize> {
        match self.dests.get(link) {
            Some(Dest::Missing) | None => s.color(Color { a: MISSING, ..c.primary }).underline(true),
            Some(Dest::Note(_)) => s.color(c.primary).link(link),
            Some(_) => s.color(c.primary).underline(true).link(link),
        }
    }

    fn list<'a>(&'a self, start: Option<u64>, items: &'a [Item], room: f32, l: &Look<'a>, inside: Inside) -> Element<'a, Act> {
        let c = l.c;
        let numbered = start.is_some();
        let step = if (numbered && inside.numbers) || (!numbered && inside.bullets) { (SIZE * NEST).round() } else { (SIZE * STEP).round() };
        let within = Inside { item: true, bullets: inside.bullets || !numbered, numbers: inside.numbers || numbered, callout: inside.callout, top: false };
        let line = high(SIZE, WORDS);
        let bullet = (BULLET * SIZE).round();
        Column::with_children(items.iter().enumerate().map(|(n, item)| {
            self.gap("\n");
            let (mark, gap): (Element<'a, Act>, f32) = match (item.tick, start) {
                // Pressable within its own line: items stand closer than the tick's 40 room.
                (Some((done, at)), _) => (crate::switch::tick_room(done, l.check, Some(Act::Tick(at)), &c, line), SPACE_100),
                (None, Some(first)) => (text(format!("{}.", first + n as u64)).size(SIZE).line_height(Pixels(line)).color(c.outline).into(), SPACE_100),
                (None, None) => {
                    let dot = container(space()).width(bullet).height(bullet).style(move |_| container::Style { background: Some(c.outline.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
                    (dot.into(), (BULLET_AT * SIZE - bullet / 2.0).round())
                }
            };
            let mark = container(mark).width(step).height(line).padding(Padding::default().right(gap)).align_x(Alignment::End).align_y(Alignment::Center);
            let room_over = Padding::default().top(item_at(2 * n + 1) - item_at(2 * n)).bottom(item_at(2 * n + 2) - item_at(2 * n + 1));
            container(row![mark, self.blocks(&item.blocks, room - step, l, item.tick.is_some_and(|(done, _)| done), within)]).padding(room_over).into()
        }))
        .into()
    }

    /// A code block on `raised`, its copy picture top right while the pointer is on it
    /// (a green check for a second once pressed: Obsidian's).
    fn code<'a>(&'a self, words: &'a str, at: usize, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        // The letters set on the whole text, not its span: a copy leaves out code letters with no face (`shown_only`).
        let face = container(self.selectable(vec![Span::new(words)], SIZE * SMALLER, l).font(MONO).line_height(WORDS).color(c.on_surface)).padding([SPACE_150, SPACE_200]).width(Length::Fill).style(move |_| container::Style {
            background: Some(c.surface_container_high.into()),
            border: border::rounded(CORNER_EXTRA_SMALL),
            ..Default::default()
        });
        let mut layers = stack![face];
        if l.hover == Some(at) || l.done == Some(at) {
            let pic = if l.done == Some(at) { l.copied } else { l.copy };
            let button = mouse_area(image(pic.get(false)).width(crate::style::ICON as f32).height(crate::style::ICON as f32)).on_press(Act::Copy(at)).interaction(mouse::Interaction::Pointer);
            layers = layers.push(container(button).width(Length::Fill).align_x(Alignment::End).padding(SPACE_150));
        }
        mouse_area(layers).on_enter(Act::CodeIn(Some(at))).on_exit(Act::CodeIn(None)).into()
    }

    /// A table: each column as wide as its words want, shared out when they want more
    /// than the room (a browser's way); `hairline` between and round the cells (our own
    /// rows: iced 0.14's `table` draws its lines only in its theme's grey).
    fn table<'a>(&'a self, align: &'a [Align], head: &'a [doc::Line], rows: &'a [Vec<doc::Line>], at: usize, room: f32, l: &Look<'a>) -> Element<'a, Act> {
        let c = l.c;
        let natural = self
            .columns
            .borrow_mut()
            .entry(at)
            .or_insert_with(|| {
                (0..head.len())
                    .map(|i| std::iter::once(self.natural(&head[i], BOLD, &c)).chain(rows.iter().filter_map(|r| r.get(i)).map(|cell| self.natural(cell, REGULAR, &c))).fold((0.0f32, 0.0f32), |(a, b), (x, y)| (a.max(x), b.max(y))))
                    .collect()
            })
            .clone();
        let n = natural.len();
        let spare = (room - n as f32 * 2.0 * SPACE_100 - (n as f32 + 1.0) * STROKE).max(n as f32);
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
        let line = move |w: Length, h: Length| -> Element<'a, Act> { container(space()).width(w).height(h).style(move |_| container::Style { background: Some(c.outline_variant.into()), ..Default::default() }).into() };
        let row_of = |cells: &'a [doc::Line], font: Font, tall: f32| -> Element<'a, Act> {
            let mut r = iced::widget::Row::new().push(line(Length::Fixed(STROKE), Length::Fill));
            self.gap("\n");
            for (i, w) in widths.iter().enumerate() {
                if i > 0 {
                    self.gap("\t");
                }
                let x = match align.get(i) {
                    Some(Align::Center) => Alignment::Center,
                    Some(Align::Right) => Alignment::End,
                    _ => Alignment::Start,
                };
                let inside: Element<'a, Act> = match cells.get(i) {
                    Some(words) => self.line(words, font, (SIZE, tall), *w, false, l),
                    None => space().into(),
                };
                r = r.push(container(inside).width(w + 2.0 * SPACE_100).padding([SPACE_50, SPACE_100]).align_x(x)).push(line(Length::Fixed(STROKE), Length::Fill));
            }
            r.height(Length::Shrink).into()
        };
        let mut grid = column![line(Length::Fill, Length::Fixed(STROKE)), row_of(head, BOLD, high(SIZE, LINE_TIGHT)), line(Length::Fill, Length::Fixed(STROKE))];
        for r in rows {
            grid = grid.push(row_of(r, REGULAR, high(SIZE, WORDS))).push(line(Length::Fill, Length::Fixed(STROKE)));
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
    /// Inside a callout's blocks.
    callout: bool,
    /// The page's own blocks (typing on the page reaches these).
    top: bool,
}

/// A part of the page a press on selects from, and a click on types in (`block`, a
/// page-level block; none: the name, the footnotes).
fn pressed<'a>(e: impl Into<Element<'a, Act>>, block: Option<usize>) -> Element<'a, Act> {
    mouse_area(e).on_press(Act::Down(block)).on_release(Act::Up).interaction(mouse::Interaction::Text).into()
}

/// A text's spans as a copy reads them: their words, and the bytes it leaves out.
fn drawn(spans: &[Span<'_, usize>], gap: &'static str) -> Drawn {
    let mut d = Drawn { gap, ..Drawn::default() };
    for s in spans {
        let at = d.words.len();
        d.words.push_str(&s.text);
        if shown_only(s) {
            d.skip.push(at..d.words.len());
        }
    }
    d
}

/// A span drawn only for its look, left out of a copy: the room beside code and tags
/// and a wrapped code's cut (code letters with no face: `room`, `cut_code`), a picture
/// (the picture font: a link's page's, a web link's arrow, an icon in the words).
fn shown_only(s: &Span<'_, usize>) -> bool {
    s.font == Some(crate::page::icons::FONT) || (s.font == Some(MONO) && s.highlight.is_none())
}

/// The bytes of text `n` inside the selection `select` (first mark first), if any.
fn lit_range(select: Option<(Mark, Mark)>, n: usize) -> Option<Range<usize>> {
    let (a, b) = select?;
    (a.0..=b.0).contains(&n).then_some((if n == a.0 { a.1 } else { 0 })..(if n == b.0 { b.1 } else { usize::MAX }))
}

/// `spans` with the bytes `on` (of their words joined) on `face`, split where it starts
/// and ends. A lit piece is flat and has no padding, so every lit box is its line's
/// whole height and they meet edge to edge (a code face's padding kept, it was 20 tall
/// beside the words' 24 and overlapped the lit room beside it: two see-through faces
/// over each other drew lighter strips, his photo 2026-12-05); an unlit piece keeps its
/// padding only at its span's own ends.
fn lit(spans: Vec<Span<'_, usize>>, on: Range<usize>, face: Color) -> Vec<Span<'_, usize>> {
    let mut out = Vec::with_capacity(spans.len() + 2);
    let mut at = 0;
    for s in spans {
        let len = s.text.len();
        let (from, to) = (on.start.clamp(at, at + len) - at, on.end.clamp(at, at + len) - at);
        at += len;
        if from == to {
            out.push(s);
            continue;
        }
        for (r, lit) in [(0..from, false), (from..to, true), (to..len, false)] {
            if r.is_empty() {
                continue;
            }
            let mut piece = s.clone();
            piece.padding.left = if r.start == 0 && !lit { s.padding.left } else { 0.0 };
            piece.padding.right = if r.end == len && !lit { s.padding.right } else { 0.0 };
            if lit {
                (piece.padding.top, piece.padding.bottom) = (0.0, 0.0);
            }
            piece.text = match &s.text {
                std::borrow::Cow::Borrowed(t) => std::borrow::Cow::Borrowed(&t[r]),
                std::borrow::Cow::Owned(t) => std::borrow::Cow::Owned(t[r].to_string()),
            };
            if lit {
                piece.highlight = Some(iced::advanced::text::Highlight { background: face.into(), border: border::Border::default() });
            }
            out.push(piece);
        }
    }
    out
}

/// The words selected, first mark first, as a copy gives them: word joiners and
/// `shown_only` spans out, each text's gap before it.
pub(crate) fn copied(list: &[Drawn], (a, b): (Mark, Mark)) -> String {
    let mut out = String::new();
    for (n, d) in list.iter().enumerate().take(b.0 + 1).skip(a.0) {
        if n > a.0 {
            out.push_str(d.gap);
        }
        let on = lit_range(Some((a, b)), n).unwrap_or_default();
        out.extend(d.words.char_indices().filter(|&(i, ch)| on.contains(&i) && ch != doc::JOIN && !d.skip.iter().any(|r| r.contains(&i))).map(|(_, ch)| ch));
    }
    out
}

/// A line's height on whole pixels. Every block's height is whole, so each line, face
/// and underline lands on whole pixels as Obsidian paints them (a page whose lines sat
/// at part pixels drew its code faces, tags and underlines soft, half a pixel over two
/// rows: 2026-11-23).
fn high(size: f32, ratio: f32) -> f32 {
    (size * ratio).round()
}

/// A list item's room over and under, the first `k` halves added up on whole pixels as
/// Obsidian's do.
fn item_at(k: usize) -> f32 {
    (k as f32 * ITEM_ROOM * SIZE).round()
}

/// The blank under a block's last letters' foot as drawn (`words::blank`), so a box
/// round it sits its room from the ink; 0 under a face or line (code, a table, a rule,
/// a callout).
fn foot(b: &Block) -> f32 {
    let under = |size: f32, line: f32, font: Font| crate::words::blank("H", size, line, font)[3];
    match b {
        Block::Para(_) => under(SIZE, high(SIZE, WORDS), REGULAR),
        Block::Heading { level, .. } => {
            let h = heading((*level as usize).clamp(1, 6) - 1);
            under(h.size, h.line, h.font())
        }
        Block::List { items, .. } => match items.last() {
            Some(last) => item_at(2 * items.len()) - item_at(2 * items.len() - 1) + last.blocks.last().map_or(0.0, foot),
            None => 0.0,
        },
        Block::Quote(blocks) => blocks.last().map_or(0.0, foot),
        _ => 0.0,
    }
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
/// wide; Rubik, the font then, had no narrow ones), together `wide`. Two, not one: the code
/// letters reach higher over their foot than Rubik's did, and a tag's room as one space (0.95 of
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
        // Shaped as a page's spans are drawn (Advanced); a line's height changes no width.
        let lay = |s: &str| crate::words::bounds(iced::advanced::text::Text { font: MONO, shaping: iced::advanced::text::Shaping::Advanced, ..crate::words::text(s, 100.0, f32::INFINITY, false) }).width;
        ((lay("0\u{a0}0") - lay("00")) / 100.0).max(0.1)
    })
}

/// A heading's style (0 = h1, the page's name's too).
fn heading(level: usize) -> Role {
    HEADINGS[level.min(5)]
}

fn rule<'a>(c: Colours) -> Element<'a, Act> {
    container(space()).width(Length::Fill).height(STROKE).style(move |_| container::Style { background: Some(c.outline_variant.into()), ..Default::default() }).into()
}

/// A picture file drawn: PNG / JPEG as they are, SVG in its own colours, never wider
/// than `most`.
pub fn picture(path: &Path, most: Option<u32>) -> Option<image::Handle> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { crate::icon::drawing(&std::fs::read(path).ok()?, most) } else { Some(image::Handle::from_path(path)) }
}

/// Every line of words on the page, lists, quotes and tables too.
fn walk(blocks: &[Block], f: &mut impl FnMut(&[Inline])) {
    for b in blocks {
        match b {
            Block::Para(l) | Block::Heading { line: l, .. } => f(l),
            Block::List { items, .. } => items.iter().for_each(|i| walk(&i.blocks, f)),
            Block::Quote(b) => walk(b, f),
            Block::Table { head, rows, .. } => head.iter().chain(rows.iter().flatten()).for_each(|l| f(l)),
            Block::Callout { title, blocks, .. } => {
                f(title);
                walk(blocks, f);
            }
            Block::Code { .. } | Block::Rule => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code letters stay the terminal's though every `Normal` font is asked at 454
    /// (`patches/iced_graphics` `to_weight`), which the 400-only Noto Sans Mono lacks:
    /// an i is as wide as an M (Onest's i is a third of its M).
    #[test]
    fn code_letters_stay_one_wide() {
        let w = |s: &str| crate::words::width_in(s, 16.0, MONO);
        assert!((w("iiii") - w("MMMM")).abs() < 0.01, "i {} M {}", w("iiii"), w("MMMM"));
    }

    #[test]
    fn a_hit_counts_bytes_in_the_whole_text() {
        // The patched `hit_test`: the second line's first letter is byte 3, not 0.
        let spans = [Span::<usize>::new("ab\ncd")];
        let p = <Renderer as iced::advanced::text::Renderer>::Paragraph::with_spans(iced::advanced::text::Text {
            content: &spans[..],
            bounds: Size::new(500.0, f32::INFINITY),
            size: Pixels(16.0),
            line_height: Pixels(24.0).into(),
            font: Font::DEFAULT,
            align_x: iced::advanced::text::Alignment::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: iced::advanced::text::Shaping::Advanced,
            wrapping: Wrapping::Word,
        });
        assert_eq!(p.hit_test(iced::Point::new(1.0, 30.0)).map(iced::advanced::text::Hit::cursor), Some(3));
    }

    #[test]
    fn a_copy_gives_the_words_as_drawn() {
        let join = doc::JOIN.to_string();
        let code = Span::new("x").font(MONO).background(Color::BLACK);
        let first = [Span::new(format!("one{join}/two ")), room(4.0), code, room(4.0), Span::new(" end"), Span::new("\u{e000}").font(crate::page::icons::FONT)];
        let list = [drawn(&first, ""), drawn(&[Span::new("item")], "\n\n"), drawn(&[Span::new("cell")], "\t")];
        let len = |n: usize| list[n].words.len();
        assert_eq!(copied(&list, ((0, 0), (2, len(2)))), "one/two x end\n\nitem\tcell");
        // From inside the first text to inside the second.
        assert_eq!(copied(&list, ((0, 4 + join.len()), (1, 2))), "two x end\n\nit");
        // Inside one text.
        assert_eq!(copied(&list, ((1, 1), (1, 3))), "te");
    }

    #[test]
    fn a_selection_lights_its_texts_bytes() {
        let s = Some(((1, 5), (3, 2)));
        assert_eq!(lit_range(s, 0), None);
        assert_eq!(lit_range(s, 1), Some(5..usize::MAX));
        assert_eq!(lit_range(s, 2), Some(0..usize::MAX));
        assert_eq!(lit_range(s, 3), Some(0..2));
        assert_eq!(lit_range(s, 4), None);
        assert_eq!(lit_range(Some(((2, 1), (2, 4))), 2), Some(1..4));
    }

    #[test]
    fn a_lit_span_splits_and_keeps_its_padding_at_its_ends() {
        let face = Color::WHITE;
        let code = Span::new("abcd").padding(Padding { top: -2.0, left: 3.0, right: 3.0, bottom: -2.0 });
        let out = lit(vec![Span::new("12"), code.clone()], 3..5, face);
        let words: Vec<&str> = out.iter().map(|s| s.text.as_ref()).collect();
        assert_eq!(words, ["12", "a", "bc", "d"]);
        assert_eq!(out.iter().map(|s| s.highlight.is_some()).collect::<Vec<_>>(), [false, false, true, false]);
        assert_eq!(out.iter().map(|s| (s.padding.left, s.padding.right)).collect::<Vec<_>>(), [(0.0, 0.0), (3.0, 0.0), (0.0, 0.0), (0.0, 3.0)]);
        // Lit whole: no padding at all, so its box is its line's.
        let out = lit(vec![code], 0..usize::MAX, face);
        assert_eq!(out[0].padding, Padding::ZERO);
    }
}
