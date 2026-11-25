//! M&P Notes (`mp-notes`, people see "Notes"; M&P Notes plan): our own Obsidian, built
//! from scratch with Obsidian as the reference. Any folder is a vault (`tree::vaults`);
//! its folders and pages in the side list on the left, the vault switcher at its foot,
//! Back / Forward and where the page sits along the top, the page on the right, drawn
//! as Obsidian's reading view (`page`, piece B), its links followed (`links`). A
//! folder or file right-clicked takes a picture (Iconize's, Notes Icons plan step 2:
//! `picker`), shown before its name in the side list, the page's name and links to it.
//! One window; a second start hands its file over (`bus`).

mod bus;
mod doc;
mod fold;
mod icons;
mod links;
mod page;
mod props;
mod tree;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Column, Id, column, container, image, mouse_area, operation, row, scrollable, space, stack, text};
use iced::{Alignment, ContentFit, Element, Length, Pixels, Point, Rectangle, Size, Subscription, Task, mouse, window};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::drop::{self, Item, Letter, Row};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::pill::Highlight;
use mp_ui::seam::{self, Seam};
use mp_ui::style::{BODY, CONTROL, GAP_1, GAP_2, GAP_3, GAP_4, ICON, ICON_SM, LINE_TIGHT, ROUND_MEDIUM};
use mp_ui::{FONT_TTF, MEDIUM, ask, pic, scroll, search};

use links::{Dest, Index};
use page::{Act, Fold, Look, Page, Spot};
use tree::{Entry, Kind};

/// The window's name to niri.
const APP_ID: &str = "mp-notes";
/// Obsidian's side column (its app 1.15.1, read 2026-11-22): 300 at the start
/// (`this.size=300`), never under 200 nor over four fifths of the window
/// (`Math.clamp(d, 200, Math.max(200, width * .8))`).
const SIDE: f32 = 300.0;
const SIDE_MIN: f32 = 200.0;
const SIDE_MOST: f32 = 0.8;
/// Rubik's own slanted letters, trimmed to the Latin ones (`assets/README.md`), Notes only.
const ITALIC_TTF: &[u8] = include_bytes!("../assets/RubikItalic.ttf");
/// Obsidian's copy button shows its check this long (`setTimeout(..., 1e3)`).
const COPIED: std::time::Duration = std::time::Duration::from_secs(1);

/// Obsidian's prompt, which Iconize's picker is: 700 wide, at most four fifths of the
/// window, at most 70% of it high (`--prompt-width`, `--prompt-max-width`,
/// `--prompt-max-height`); tiles 5 across, 3 in a window 640 wide or less (Iconize's
/// `styles.css`), a picture 24 over its name (`.iconize-icon-preview svg`).
const PROMPT: f32 = 700.0;
const PROMPT_MOST: f32 = 0.8;
const PROMPT_HIGH: f32 = 0.7;
const NARROW: f32 = 640.0;
const TILE_PICTURE: f32 = 24.0;

fn page_id() -> Id {
    Id::new("page")
}

fn picker_field() -> Id {
    Id::new("picker-field")
}

fn picker_list() -> Id {
    Id::new("picker-list")
}

fn main() -> iced::Result {
    mp_ui::only_our_font();
    colours::hold();
    let start = std::env::args().nth(1).map(|a| {
        let p = mp_ui::portal::path(&a);
        std::path::absolute(&p).unwrap_or(p)
    });
    if bus::take().is_err() {
        if let Some(file) = &start {
            bus::open(file);
        }
        mp_ui::niri::focus(APP_ID);
        return Ok(());
    }
    iced::application(move || Notes::new(start.clone()), Notes::update, Notes::view)
        .title(|_: &Notes| "Notes".to_string())
        .subscription(Notes::subscription)
        .style(|s: &Notes, _| iced::theme::Style { background_color: s.colours.ground, text_color: s.colours.ink })
        .settings(iced::Settings { fonts: vec![FONT_TTF.into(), ITALIC_TTF.into(), icons::FONT_TTF.into()], default_font: MEDIUM, default_text_size: BODY.into(), ..Default::default() })
        .window(window::Settings { platform_specific: window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() }, ..Default::default() })
        .run()
}

struct Pictures {
    back: Pair,
    forward: Pair,
    shut: Pair,
    open: Pair,
    vault: Pair,
    add: Pair,
    check: Pair,
    up: Pair,
    /// The round tick's check (`on_accent`), the code block's copy picture and its check.
    tick: Pair,
    copy: Pair,
    copied: Pair,
    /// The picker's search glass.
    glass: Pair,
}

impl Pictures {
    fn new(c: &Colours) -> Self {
        // Buttons `ink`; the small marks (a folder's arrow, the switcher's) `muted`.
        let p = |data: &[u8], size: u32| Pair::new(data, size, c.ink, c.ink);
        let m = |data: &[u8], size: u32| Pair::new(data, size, c.muted, c.ink);
        Self {
            back: p(pic!("bx-chevron-left"), ICON),
            forward: p(pic!("bx-chevron-right"), ICON),
            shut: m(pic!("bx-chevron-right"), ICON_SM),
            open: m(pic!("bx-chevron-down"), ICON_SM),
            vault: p(pic!("bx-folder"), ICON),
            add: p(pic!("bx-folder-plus"), ICON),
            check: p(pic!("bx-check"), ICON),
            up: m(pic!("bx-chevron-up"), ICON_SM),
            tick: Pair::new(pic!("bx-check"), ICON, c.on_accent, c.on_accent),
            copy: Pair::new(pic!("bx-copy"), ICON, c.muted, c.ink),
            copied: Pair::new(pic!("bx-check"), ICON, c.safe, c.safe),
            glass: search::glass(c),
        }
    }
}

/// What the page area holds.
enum Shown {
    Nothing,
    Page(Box<Page>),
    Picture(image::Handle),
    /// It couldn't be read: why.
    Unread(String),
}

struct Notes {
    colours: Colours,
    pictures: Pictures,
    vaults: Vec<PathBuf>,
    /// Each vault's name, for the switcher's menu.
    names: Vec<String>,
    /// The folder the side list shows: a vault, or the folder of a page from outside them all.
    root: Option<PathBuf>,
    tree: Vec<Entry>,
    open: HashSet<PathBuf>,
    page: Option<PathBuf>,
    shown: Shown,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    seam: Seam,
    size: Size,
    switch: Rectangle,
    menu: bool,
    /// A box that only tells (a PDF with no app): its title and words.
    note: Option<(String, String)>,
    /// Where the vault's links go.
    index: Index,
    /// The page's measured places (`page::Spot`): their tops.
    spots: HashMap<Spot, f32>,
    /// Where to scroll once the place is measured.
    jump: Option<Jump>,
    /// The code block under the pointer; the one just copied (and which copy).
    code_in: Option<usize>,
    copied: Option<(usize, u64)>,
    copies: u64,
    /// The pictures picked for folders and files.
    picks: icons::Picks,
    /// The right-click menu's folder or file, and where it opened.
    context: Option<(PathBuf, Point)>,
    picker: Option<Picker>,
    /// Each fold pressed on the page (piece C) moving open or shut, and how open each
    /// is at the last frame (what the page draws); the pointer on the details' heading.
    folds: HashMap<Fold, mp_ui::motion::Tween>,
    unfolded: HashMap<Fold, f32>,
    details_over: bool,
}

/// The picture picker for `path` (Iconize's: Obsidian's prompt holding a grid of tiles).
struct Picker {
    path: PathBuf,
    query: String,
    /// The tiles (`icons::find`), the first `recent` of them "Recently Used"; the first
    /// `loaded` of them in the list, `icons::MOST` more as it nears its end.
    shown: Vec<&'static str>,
    recent: usize,
    loaded: usize,
    /// The tile the keys and the pointer are on.
    cursor: usize,
    /// The list's place and how far it is scrolled, the cursor's tile (measured);
    /// `reveal`: a key moved the cursor, so its tile is scrolled into view once measured.
    list: Rectangle,
    scrolled: f32,
    reveal: bool,
}

impl Picker {
    fn new(path: PathBuf, picks: &icons::Picks) -> Self {
        let (shown, recent) = icons::find("", &picks.recent());
        Self { path, query: String::new(), shown, recent, loaded: icons::MOST, cursor: 0, list: Rectangle::default(), scrolled: 0.0, reveal: false }
    }

    /// `icons::MOST` more tiles in the list.
    fn more(&mut self) {
        self.loaded = (self.loaded + icons::MOST).min(self.shown.len());
    }
}

/// A scroll waiting for the page's layout.
#[derive(Debug, Clone, PartialEq)]
enum Jump {
    Top,
    /// A heading's words (`doc::key`).
    Heading(String),
    Note(usize),
}

#[derive(Debug, Clone)]
enum Message {
    Bus(PathBuf),
    Pick(PathBuf, Kind),
    Back,
    Forward,
    Changed,
    Colours,
    Seam(seam::Message),
    Size(Rectangle),
    Switch(Rectangle),
    Menu(bool),
    Vault(usize),
    AddVault,
    Added(Option<PathBuf>),
    Key(Key, Modifiers),
    Mouse(mouse::Button),
    CloseNote,
    Page(Act),
    CopyDone(u64),
    /// A side list row right-clicked (none: its menu closed).
    Context(Option<PathBuf>),
    ChangeIcon,
    RemoveIcon,
    PickerType(String),
    /// The pointer onto a tile.
    PickerOver(usize),
    /// A tile picked (none: the cursor's, Enter).
    PickerPick(Option<usize>),
    PickerClose,
    PickerList(Rectangle),
    /// How far the list is scrolled, and whether it is near its end.
    PickerScrolled(f32, bool),
    PickerTile(Rectangle),
    /// A frame while a fold moves.
    Frame(iced::time::Instant),
}

impl Notes {
    fn new(start: Option<PathBuf>) -> (Self, Task<Message>) {
        let c = colours::load();
        let vaults = tree::vaults();
        let mut notes = Self {
            colours: c,
            pictures: Pictures::new(&c),
            names: vaults.iter().map(|v| tree::name(v)).collect(),
            vaults,
            root: None,
            tree: Vec::new(),
            open: HashSet::new(),
            page: None,
            shown: Shown::Nothing,
            back: Vec::new(),
            forward: Vec::new(),
            seam: Seam::new(SIDE),
            size: Size::ZERO,
            switch: Rectangle::default(),
            menu: false,
            note: None,
            index: Index::default(),
            spots: HashMap::new(),
            jump: None,
            code_in: None,
            copied: None,
            copies: 0,
            picks: icons::Picks::load(),
            context: None,
            picker: None,
            folds: HashMap::new(),
            unfolded: HashMap::new(),
            details_over: false,
        };
        match start {
            Some(p) => notes.go(p, true),
            None => {
                if let Some(v) = notes.vaults.first().cloned() {
                    notes.set_root(v);
                }
            }
        }
        let task = notes.after();
        (notes, task)
    }

    fn set_root(&mut self, root: PathBuf) {
        self.tree = tree::read(&root);
        self.open.clear();
        self.index = Index::new(&root, self.tree.iter().filter(|e| e.kind != Kind::Folder).map(|e| e.path.clone()));
        self.root = Some(root);
    }

    /// Shows `path`: a folder as the vault, a page or picture in the page area, its
    /// folders opened in the side list; `record` keeps the page left on Back's list.
    fn go(&mut self, path: PathBuf, record: bool) {
        if path.is_dir() {
            self.leave();
            self.set_root(path);
            return;
        }
        // The vault holding it (the deepest, for one inside another), else its own folder.
        let root = self.vaults.iter().filter(|v| path.starts_with(v)).max_by_key(|v| v.as_os_str().len()).cloned().or_else(|| path.parent().map(Path::to_path_buf));
        if let Some(root) = root
            && self.root.as_ref() != Some(&root)
        {
            self.set_root(root);
        }
        if let Some(r) = &self.root {
            for folder in path.ancestors().skip(1).take_while(|a| a.starts_with(r) && a != r) {
                self.open.insert(folder.to_path_buf());
            }
        }
        if record && self.page.as_ref() != Some(&path) {
            self.leave();
        }
        self.shown = self.read(&path);
        self.page = Some(path);
        self.spots.clear();
        self.folds.clear();
        self.unfolded.clear();
        self.details_over = false;
        self.jump = Some(Jump::Top);
    }

    /// A page drawn, a picture, or why it couldn't be read.
    fn read(&self, path: &Path) -> Shown {
        match tree::kind(path) {
            Some(Kind::Picture) => page::picture(path, None).map_or_else(|| Shown::Unread("This picture can't be read".into()), Shown::Picture),
            _ => match std::fs::read_to_string(path) {
                Ok(t) => Shown::Page(Box::new(Page::new(path, &t, &self.index, &self.picks, self.room(), &self.colours))),
                Err(e) => Shown::Unread(e.to_string()),
            },
        }
    }

    /// The room the page's words had last (measured), else Obsidian's line width.
    fn room(&self) -> f32 {
        match &self.shown {
            Shown::Page(p) => p.room,
            _ => page::LINE_WIDTH,
        }
    }

    /// What waits on the page's layout or a reading off the window's thread.
    fn after(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        let to = match (&self.jump, &self.shown) {
            (Some(Jump::Top), _) => Some(0.0),
            (Some(j), Shown::Page(p)) => {
                let spot = match j {
                    Jump::Heading(k) => p.doc.headings.iter().position(|h| h == k).map(Spot::Heading),
                    Jump::Note(n) => Some(Spot::Note(*n)),
                    Jump::Top => None,
                };
                match spot {
                    // Not on the page: stay at its top.
                    None => Some(0.0),
                    Some(s) => self.spots.get(&s).zip(self.spots.get(&Spot::Top)).map(|(y, top)| y - top),
                }
            }
            _ => None,
        };
        if let Some(y) = to {
            self.jump = None;
            tasks.push(operation::scroll_to(page_id(), scrollable::AbsoluteOffset { x: None, y: Some(y.max(0.0)) }));
        }
        Task::batch(tasks)
    }

    /// A link on the page followed.
    fn follow(&mut self, link: usize) -> Task<Message> {
        let Shown::Page(p) = &self.shown else { return Task::none() };
        match p.dests.get(link).cloned() {
            Some(Dest::File(path, heading)) => match tree::kind(&path) {
                Some(Kind::Page | Kind::Picture) => {
                    self.go(path, true);
                    if let Some(h) = heading {
                        self.jump = Some(Jump::Heading(doc::key(&h)));
                    }
                }
                _ => return self.update(Message::Pick(path, Kind::Other)),
            },
            Some(Dest::Here(h)) => self.jump = Some(Jump::Heading(doc::key(&h))),
            Some(Dest::Note(n)) => self.jump = Some(Jump::Note(n)),
            Some(Dest::Web(a)) => {
                if let Err(why) = mp_ui::open::web(&a) {
                    self.note = Some((format!("Could Not Open \u{201c}{a}\u{201d}"), why));
                }
            }
            Some(Dest::Missing) | None => {}
        }
        Task::none()
    }

    /// The page shown goes onto Back's list, Forward's list emptied.
    fn leave(&mut self) {
        if let Some(now) = self.page.take() {
            self.back.push(now);
            self.forward.clear();
        }
        self.shown = Shown::Nothing;
    }

    fn side_max(&self) -> f32 {
        (self.size.width * SIDE_MOST).max(SIDE_MIN)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.step(message);
        Task::batch([task, self.after()])
    }

    fn step(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Bus(path) => self.go(path, true),
            Message::Pick(path, kind) => match kind {
                Kind::Folder => {
                    if !self.open.remove(&path) {
                        self.open.insert(path);
                    }
                }
                Kind::Page | Kind::Picture => self.go(path, true),
                Kind::Other => {
                    let (groups, mut errors) = mp_ui::open::group(std::slice::from_ref(&path));
                    errors.extend(mp_ui::open::start(groups));
                    if let Some((name, why)) = errors.into_iter().next() {
                        self.note = Some((format!("Could Not Open \u{201c}{name}\u{201d}"), why));
                    }
                }
            },
            Message::Back => {
                if let Some(to) = self.back.pop() {
                    self.forward.extend(self.page.take());
                    self.go(to, false);
                }
            }
            Message::Forward => {
                if let Some(to) = self.forward.pop() {
                    self.back.extend(self.page.take());
                    self.go(to, false);
                }
            }
            Message::Changed => {
                if let Some(root) = self.root.clone() {
                    let open = std::mem::take(&mut self.open);
                    self.set_root(root);
                    self.open = open;
                }
                if let Some(page) = self.page.clone() {
                    self.shown = self.read(&page);
                }
            }
            Message::Page(Act::Link(link)) => return self.follow(link),
            Message::Page(Act::CodeIn(at)) => self.code_in = at,
            Message::Page(Act::DetailsOver(over)) => self.details_over = over,
            Message::Page(Act::Fold(f, was_open)) => {
                let now = iced::time::Instant::now();
                let (to, motion) = if was_open { (0.0, fold::SHUT) } else { (1.0, fold::OPEN) };
                let t = self.folds.entry(f).or_insert_with(|| mp_ui::motion::Tween::new(if was_open { 1.0 } else { 0.0 }, motion));
                t.go_with(to, now, motion);
                self.unfolded.insert(f, t.value(now));
            }
            Message::Frame(now) => {
                for (f, t) in &self.folds {
                    self.unfolded.insert(*f, t.value(now));
                }
            }
            Message::Page(Act::Copy(at)) => {
                let Shown::Page(p) = &self.shown else { return Task::none() };
                let words = code_text(&p.doc.blocks, at).unwrap_or_default();
                self.copies += 1;
                self.copied = Some((at, self.copies));
                let n = self.copies;
                return Task::batch([iced::clipboard::write(words), mp_ui::off(move || std::thread::sleep(COPIED), move |_| Message::CopyDone(n))]);
            }
            Message::CopyDone(n) => {
                if self.copied.is_some_and(|(_, c)| c == n) {
                    self.copied = None;
                }
            }
            Message::Page(Act::Spot(spot, r)) => {
                self.spots.insert(spot, r.y);
                if let (Spot::Top, Shown::Page(p)) = (spot, &mut self.shown)
                    && (p.room - r.width).abs() >= 1.0
                {
                    p.room = r.width;
                }
            }
            Message::Colours => {
                self.colours = colours::load();
                self.pictures = Pictures::new(&self.colours);
            }
            Message::Seam(m) => {
                if let Some(seam::Outcome::Reset) = self.seam.update(m, SIDE_MIN, self.side_max()) {
                    self.seam.go(SIDE);
                }
            }
            Message::Size(r) => {
                self.size = r.size();
                if self.seam.to() > self.side_max() {
                    self.seam.go(self.side_max());
                }
            }
            Message::Switch(r) => self.switch = r,
            Message::Menu(open) => self.menu = open,
            Message::Vault(i) => {
                self.menu = false;
                if let Some(v) = self.vaults.get(i).cloned()
                    && self.root.as_ref() != Some(&v)
                {
                    self.leave();
                    self.set_root(v);
                }
            }
            Message::AddVault => {
                self.menu = false;
                return mp_ui::off(|| mp_ui::portal::folder("Open Folder as Vault"), |picked| Message::Added(picked.flatten()));
            }
            Message::Added(Some(folder)) => {
                let at = match self.vaults.iter().position(|v| *v == folder) {
                    Some(at) => at,
                    None => {
                        if let Err(e) = tree::add(&folder) {
                            eprintln!("mp-notes: the vault list: {e}");
                        }
                        self.names.push(tree::name(&folder));
                        self.vaults.push(folder);
                        self.vaults.len() - 1
                    }
                };
                return self.update(Message::Vault(at));
            }
            Message::Added(None) => {}
            Message::Key(Key::Named(Named::Escape), _) => {
                self.menu = false;
                self.note = None;
                self.context = None;
                self.picker = None;
            }
            // Obsidian's prompt: Up and Down step one tile.
            Message::Key(Key::Named(k @ (Named::ArrowUp | Named::ArrowDown)), _) if self.picker.is_some() => {
                if let Some(p) = &mut self.picker {
                    let last = p.shown.len().saturating_sub(1);
                    p.cursor = if k == Named::ArrowUp { p.cursor.saturating_sub(1) } else { (p.cursor + 1).min(last) };
                    p.reveal = true;
                    if p.cursor + 1 >= p.loaded {
                        p.more();
                    }
                }
            }
            Message::Key(Key::Named(Named::ArrowLeft), m) if m.alt() => return self.update(Message::Back),
            Message::Key(Key::Named(Named::ArrowRight), m) if m.alt() => return self.update(Message::Forward),
            Message::Key(..) => {}
            Message::Mouse(mouse::Button::Back) => return self.update(Message::Back),
            Message::Mouse(mouse::Button::Forward) => return self.update(Message::Forward),
            Message::Mouse(_) => {}
            Message::CloseNote => self.note = None,
            Message::Context(path) => self.context = path.map(|p| (p, drop::pointer())),
            Message::ChangeIcon => {
                if let Some((path, _)) = self.context.take() {
                    self.picker = Some(Picker::new(path, &self.picks));
                    return operation::focus(picker_field());
                }
            }
            Message::RemoveIcon => {
                if let Some((path, _)) = self.context.take() {
                    let saved = self.picks.remove(&path);
                    self.picked(saved);
                }
            }
            Message::PickerType(q) => {
                if let Some(p) = &mut self.picker {
                    (p.shown, p.recent) = icons::find(&q, &self.picks.recent());
                    p.loaded = icons::MOST.min(p.shown.len());
                    p.query = q;
                    p.cursor = 0;
                    p.scrolled = 0.0;
                    return operation::scroll_to(picker_list(), scrollable::AbsoluteOffset { x: None, y: Some(0.0) });
                }
            }
            Message::PickerOver(i) => {
                if let Some(p) = &mut self.picker {
                    p.cursor = i;
                }
            }
            Message::PickerPick(at) => {
                if let Some(p) = self.picker.take() {
                    match p.shown.get(at.unwrap_or(p.cursor)) {
                        Some(name) => {
                            let saved = self.picks.pick(name, &p.path);
                            self.picked(saved);
                        }
                        // Enter with nothing found: it stays.
                        None => self.picker = Some(p),
                    }
                }
            }
            Message::PickerClose => self.picker = None,
            Message::PickerList(r) => {
                if let Some(p) = &mut self.picker {
                    p.list = r;
                }
            }
            // Within a list's height of its end: more tiles.
            Message::PickerScrolled(y, near) => {
                if let Some(p) = &mut self.picker {
                    p.scrolled = y;
                    if near {
                        p.more();
                    }
                }
            }
            // The cursor's tile, measured: scrolled just into view after a key moved it
            // (Obsidian's `scrollIntoView({ block: "nearest" })`).
            Message::PickerTile(t) => {
                if let Some(p) = &mut self.picker
                    && std::mem::take(&mut p.reveal)
                {
                    let top = t.y - p.list.y;
                    let to = if top < p.scrolled { Some(top) } else { (top + t.height > p.scrolled + p.list.height).then_some(top + t.height - p.list.height) };
                    if let Some(y) = to {
                        p.scrolled = y;
                        return operation::scroll_to(picker_list(), scrollable::AbsoluteOffset { x: None, y: Some(y) });
                    }
                }
            }
        }
        Task::none()
    }

    /// A picture picked or taken off: the page drawn again with it (its name, its links),
    /// or why it couldn't be kept.
    fn picked(&mut self, saved: std::io::Result<()>) {
        if let Err(why) = saved {
            self.note = Some(("Could Not Keep the Picture".into(), why.to_string()));
        }
        if let (Some(page), Shown::Page(_)) = (self.page.clone(), &self.shown) {
            self.shown = self.read(&page);
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut all = vec![bus::calls().map(Message::Bus), colours::changes().map(|()| Message::Colours), self.seam.subscription().map(Message::Seam), iced::event::listen_with(events)];
        if let Some(root) = &self.root {
            all.push(mp_ui::watch::changes((), tree::folders(root, &self.tree)).map(|()| Message::Changed));
        }
        // Frames only while a fold moves, and one past its end so it lands there.
        if self.folds.iter().any(|(f, t)| t.moving(iced::time::Instant::now()) || self.unfolded.get(f) != Some(&t.value(iced::time::Instant::now()))) {
            all.push(window::frames().map(Message::Frame));
        }
        Subscription::batch(all)
    }

    fn view(&self) -> Element<'_, Message> {
        let c = self.colours;
        let body = row![container(self.side()).width(self.seam.width()).height(Length::Fill), self.seam.edge().map(Message::Seam), column![self.top(), self.page()].spacing(GAP_2).width(Length::Fill)].padding(GAP_2);
        let mut layers: Vec<Element<'_, Message>> = vec![body.into()];
        if self.menu {
            let items = self.menu_items();
            let at = Point::new(self.switch.x, self.switch.y - drop::height(&items) - GAP_1);
            layers.push(drop::layer(items, Some(&self.pictures.check), c, at, self.size, Message::Menu(false)));
        }
        if let Some((path, at)) = &self.context {
            let items = self.context_items(path);
            let at = drop::at_pointer(&items, *at, self.size);
            layers.push(drop::layer(items, None, c, at, self.size, Message::Context(None)));
        }
        if let Some(p) = &self.picker {
            layers.push(self.picker(p));
        }
        if let Some((title, words)) = &self.note {
            layers.push(ask::over(ask::card(title.as_str(), Some(words.clone()), None, Vec::new(), &c), Message::CloseNote, &c));
        }
        if let Some(l) = self.seam.layer() {
            layers.push(l.map(Message::Seam));
        }
        measured(stack(layers).width(Length::Fill).height(Length::Fill), Message::Size).into()
    }

    /// The side list's rows: every entry not inside a shut folder.
    fn rows(&self) -> Vec<&Entry> {
        let mut out = Vec::new();
        let mut shut: Option<usize> = None;
        for e in &self.tree {
            if let Some(depth) = shut {
                if e.depth > depth {
                    continue;
                }
                shut = None;
            }
            out.push(e);
            if e.kind == Kind::Folder && !self.open.contains(&e.path) {
                shut = Some(e.depth);
            }
        }
        out
    }

    /// The side list (the File Explorer's and Settings' row: 38 tall, 12 in, on the
    /// accent pill resting on the open page), each level one step in (Obsidian's 12 + 4),
    /// a folder's arrow before its name; the vault switcher at its foot.
    fn side<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let rows = self.rows();
        let here = self.page.as_ref().and_then(|p| rows.iter().position(|e| &e.path == p));
        let draw = |lit: bool| -> Element<'a, Message> {
            Column::with_children(rows.iter().map(|&e| {
                let arrow: Element<'a, Message> = match e.kind {
                    Kind::Folder => image(if self.open.contains(&e.path) { pic.open.get(lit) } else { pic.shut.get(lit) }).width(ICON_SM as f32).height(ICON_SM as f32).into(),
                    _ => space().width(ICON_SM as f32).into(),
                };
                // Its picked picture, after the arrow and before the name (Iconize's).
                let picture = self.picks.letter(&e.path).map(|l| text(l.to_string()).font(icons::FONT).size(ICON as f32).line_height(Pixels(ICON as f32)).color(c.ink).wrapping(text::Wrapping::None));
                let line = row![space().width(e.depth as f32 * GAP_4), arrow].push(picture).push(text(e.name.as_str()).size(BODY).line_height(LINE_TIGHT).color(c.ink).wrapping(text::Wrapping::None)).spacing(GAP_1).align_y(Alignment::Center);
                let cell = container(line).padding([0.0, GAP_3]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center).clip(true);
                if lit { cell.into() } else { mouse_area(cell).on_press(Message::Pick(e.path.clone(), e.kind)).on_right_press(Message::Context(Some(e.path.clone()))).interaction(mouse::Interaction::Pointer).into() }
            }))
            .into()
        };
        let list = scroll::list(Highlight::new(draw(false), draw(true), here, None, &c), c).height(Length::Fill);
        column![list, self.switcher()].spacing(GAP_2).into()
    }

    /// The vault switcher (Obsidian's, at the side list's foot): the vault's name on the
    /// hover patch; pressed, its menu opens above it. With no vault it opens a folder.
    fn switcher<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        let name = self.root.as_deref().map_or_else(|| "Open Folder as Vault".to_string(), tree::name);
        let line = row![
            image(self.pictures.vault.get(false)).width(ICON as f32).height(ICON as f32),
            text(name).size(BODY).line_height(LINE_TIGHT).color(c.ink).wrapping(text::Wrapping::None),
            space::horizontal(),
            image(self.pictures.up.get(false)).width(ICON_SM as f32).height(ICON_SM as f32)
        ]
        .spacing(GAP_3)
        .align_y(Alignment::Center);
        let cell = container(line).padding([0.0, GAP_3]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center).clip(true);
        let press = mouse_area(cell).on_press(if self.root.is_some() { Message::Menu(!self.menu) } else { Message::AddVault }).interaction(mouse::Interaction::Pointer);
        measured(Highlight::hover(column![press], &c), Message::Switch).into()
    }

    /// Each vault (a check on the one shown), then Open Folder as Vault.
    fn menu_items(&self) -> Vec<Item<'_, Message>> {
        let mut items: Vec<Item<'_, Message>> = self
            .vaults
            .iter()
            .zip(&self.names)
            .enumerate()
            .map(|(i, (v, name))| Item::Row(Row { icon: self.pictures.vault.clone(), label: name.as_str(), after: None, picked: self.root.as_ref() == Some(v), pick: Message::Vault(i) }))
            .collect();
        items.push(Item::Row(Row { icon: self.pictures.add.clone(), label: "Open Folder as Vault", after: None, picked: false, pick: Message::AddVault }));
        items
    }

    /// A side list row's right-click menu (Iconize's): Change Icon, and Remove Icon when
    /// it has one.
    fn context_items(&self, path: &Path) -> Vec<Item<'_, Message>> {
        let mut rows = vec![(icons::CHANGE, "Change Icon", Message::ChangeIcon)];
        if self.picks.letter(path).is_some() {
            rows.push((icons::REMOVE, "Remove Icon", Message::RemoveIcon));
        }
        rows.into_iter().filter_map(|(name, label, pick)| Some(Item::Letter(Letter { letter: icons::letter(name)?, font: icons::FONT, label, pick }))).collect()
    }

    /// The picture picker (Iconize's): Obsidian's prompt, 15% down the window, the
    /// search field over a grid of tiles, each a picture over its name; "Recently Used"
    /// and "All Icons" while nothing is typed. The accent pill on the cursor's tile.
    fn picker<'a>(&'a self, p: &'a Picker) -> Element<'a, Message> {
        let c = self.colours;
        let wide = (self.size.width * PROMPT_MOST).min(PROMPT);
        let across = if self.size.width <= NARROW { 3 } else { 5 };
        let inner = wide - 2.0 * GAP_3;
        // Each tile the shared one (`tile::named`: its name on one line, cut at its edge,
        // his pick 2026-11-24 over Iconize's wrapped names), Iconize's room round it, the
        // whole cell pressable and taking the cursor as the pointer comes onto it.
        let words = inner / across as f32 - 2.0 * GAP_2;
        let tile = |i: usize, lit: bool| -> Element<'a, Message> {
            let name = p.shown[i];
            let picture = container(text(icons::letter(name).map(String::from).unwrap_or_default()).font(icons::FONT).size(TILE_PICTURE).line_height(Pixels(TILE_PICTURE)).color(c.ink)).width(words).align_x(Alignment::Center);
            let cell = container(mp_ui::tile::named(picture, name, words, Message::PickerPick(Some(i)), &c)).padding([GAP_4, GAP_2]).width(Length::Fill);
            if lit {
                return cell.into();
            }
            let press = mouse_area(cell).on_press(Message::PickerPick(Some(i))).on_enter(Message::PickerOver(i)).interaction(mouse::Interaction::Pointer);
            if i == p.cursor { measured(press, Message::PickerTile).into() } else { press.into() }
        };
        let loaded = p.loaded.min(p.shown.len());
        // Every row as tall: the tile's height (`tile::height`) and its room.
        let high = 2.0 * GAP_4 + mp_ui::tile::height(TILE_PICTURE);
        // Only rows within a list's height of what shows are tiles; the rest are room as
        // tall (his ask 2026-11-24: "they all shouldnt load at once"), so a long list costs
        // what a short one does. Each section's room above and below always there, so the
        // pill's widget keeps its place (and its slide) as rows come and go.
        let (near, far) = (p.scrolled - p.list.height, p.scrolled + 2.0 * p.list.height);
        let mut y = 0.0;
        let mut section = |head: Option<&'static str>, from: usize, to: usize, parts: &mut Vec<Element<'a, Message>>| {
            if let Some(h) = head {
                parts.push(drop::header(h, &c));
                y += drop::HEADER;
            }
            let mut rows = Vec::new();
            let (mut above, mut below) = (0.0, 0.0);
            for start in (from..to).step_by(across) {
                let end = (start + across).min(to);
                if y + high < near {
                    above += high;
                } else if y > far {
                    below += high;
                } else {
                    rows.push((start, end));
                }
                y += high;
            }
            parts.push(space().height(above).into());
            let first = rows.first().map_or(from, |r| r.0);
            let grid = |lit: bool| -> Element<'a, Message> {
                Column::with_children(rows.iter().map(|&(start, end)| iced::widget::Row::with_children((start..start + across).map(|i| if i < end { tile(i, lit) } else { space().width(Length::Fill).into() })).width(Length::Fill).into()))
                .into()
            };
            let count = rows.last().map_or(0, |r| r.1) - first;
            let room = rows.len() * across;
            parts.push(Highlight::new(grid(false), grid(true), p.cursor.checked_sub(first).filter(|&i| i < count), None, &c).grid().corner(ROUND_MEDIUM).skip((count..room).collect()).into());
            parts.push(space().height(below).into());
        };
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        if p.shown.is_empty() {
            parts.push(container(text("No results").size(BODY).line_height(LINE_TIGHT).color(c.muted)).padding([GAP_4, GAP_2]).into());
        } else if p.recent > 0 {
            section(Some("Recently Used"), 0, p.recent, &mut parts);
            section(Some("All Icons"), p.recent, loaded, &mut parts);
        } else {
            section(None, 0, loaded, &mut parts);
        }
        let list = scroll::list(Column::with_children(parts), c).id(picker_list()).on_scroll(|v| Message::PickerScrolled(v.absolute_offset().y, v.absolute_offset().y + 2.0 * v.bounds().height >= v.content_bounds().height)).height(Length::Shrink);
        let field = search::field(picker_field(), "Search Icons", &p.query, Message::PickerType, Some(Message::PickerPick(None)), true, Length::Fill, &self.pictures.glass, &c);
        let body = column![field, measured(list, Message::PickerList)].spacing(GAP_3).width(inner);
        let card = ask::bare(container(body).max_height(self.size.height * PROMPT_HIGH - 2.0 * GAP_3), &c);
        ask::over_at(card, (self.size.height * (1.0 - PROMPT_HIGH) / 2.0).round(), Message::PickerClose, &c)
    }

    /// Back and Forward on the default button bar (greyed with nowhere to go), then
    /// where the page sits: its folders `muted`, its name `ink`.
    fn top<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let button = |p: &Pair, m: Message, on: bool| -> Element<'a, Message> { if on { mouse_area(bar::icon(p.get(false))).on_press(m).interaction(mouse::Interaction::Pointer).into() } else { bar::faded(p.get(false)) } };
        let skip = [self.back.is_empty(), self.forward.is_empty()].iter().enumerate().filter(|(_, none)| **none).map(|(i, _)| i).collect();
        let history = Bar::new(
            vec![button(&pic.back, Message::Back, !self.back.is_empty()), button(&pic.forward, Message::Forward, !self.forward.is_empty())],
            vec![bar::icon(pic.back.get(true)), bar::icon(pic.forward.get(true))],
            None,
            None,
            &c,
        )
        .across()
        .skip(skip);
        let (folders, name) = self.place();
        let place = row![text(folders).size(BODY).line_height(LINE_TIGHT).color(c.muted).wrapping(text::Wrapping::None), text(name).size(BODY).line_height(LINE_TIGHT).color(c.ink).wrapping(text::Wrapping::None)];
        row![history, container(place).clip(true)].spacing(GAP_3).align_y(Alignment::Center).height(bar::THICK).into()
    }

    /// The open page's folders inside the vault ("Knowledge / Plans / ") and its name.
    fn place(&self) -> (String, String) {
        let (Some(root), Some(page)) = (&self.root, &self.page) else { return Default::default() };
        let inside = page.strip_prefix(root).unwrap_or(page);
        let folders = inside.parent().into_iter().flat_map(Path::iter).map(|f| format!("{} / ", f.to_string_lossy())).collect();
        let file = tree::name(page);
        (folders, tree::kind(page).map_or_else(|| file.clone(), |k| tree::shown(&file, k)))
    }

    fn page<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        if self.root.is_none() {
            return container(ask::choice("Open Folder as Vault", c.accent, c.on_accent, Message::AddVault)).center(Length::Fill).into();
        }
        match &self.shown {
            Shown::Nothing => space().into(),
            Shown::Page(p) => {
                let look = Look { c, check: &self.pictures.tick, copy: &self.pictures.copy, copied: &self.pictures.copied, hover: self.code_in, done: self.copied.map(|(at, _)| at), open: &self.unfolded, details_over: self.details_over };
                let drawn = container(p.view(&look).map(Message::Page)).padding([0.0, GAP_4]).width(Length::Fill).align_x(Alignment::Center);
                scroll::list(drawn, c).id(page_id()).height(Length::Fill).into()
            }
            Shown::Picture(h) => container(image(h.clone()).content_fit(ContentFit::ScaleDown)).center(Length::Fill).into(),
            Shown::Unread(why) => container(text(why.as_str()).size(BODY).color(c.muted)).center(Length::Fill).into(),
        }
    }
}

/// The words of the page's code block `at` (counted as `doc` counts them).
fn code_text(blocks: &[doc::Block], at: usize) -> Option<String> {
    blocks.iter().find_map(|b| match b {
        doc::Block::Code { text, at: a } if *a == at => Some(text.clone()),
        doc::Block::Quote(inner) | doc::Block::Callout { blocks: inner, .. } => code_text(inner, at),
        doc::Block::List { items, .. } => items.iter().find_map(|i| code_text(&i.blocks, at)),
        _ => None,
    })
}

/// Keys the window didn't take, the mouse's back / forward buttons, and where the
/// pointer is (kept for the side column's edge, no message).
fn events(event: iced::Event, status: iced::event::Status, _: window::Id) -> Option<Message> {
    match event {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
            drop::keep_pointer(position);
            None
        }
        iced::Event::Mouse(mouse::Event::ButtonPressed(b @ (mouse::Button::Back | mouse::Button::Forward))) => Some(Message::Mouse(b)),
        // Esc even when the picker's search field took it (iced's text box keeps Esc).
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: key @ Key::Named(Named::Escape), modifiers, .. }) => Some(Message::Key(key, modifiers)),
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) if status == iced::event::Status::Ignored => Some(Message::Key(key, modifiers)),
        _ => None,
    }
}
