//! M&P Notes (`mp-notes`, people see "Notes"; M&P Notes plan): our own Obsidian, built
//! from scratch with Obsidian as the reference. Any folder is a vault (`tree::vaults`);
//! its folders and pages in the side list on the left, the vault switcher at its foot,
//! Back / Forward and where the page sits along the top, the page on the right, drawn
//! as Obsidian's reading view (`page`, piece B), its links followed (`links`). A
//! folder or file right-clicked takes a picture (Iconize's, Notes Icons plan step 2:
//! `picker`), shown before its name in the side list, the page's name and links to it.
//! One window; a second start hands its file over (`bus`).

mod bus;
mod state;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Column, Id, column, container, image, mouse_area, operation, row, scrollable, space, stack, text};
use iced::{Alignment, ContentFit, Element, Length, Padding, Pixels, Point, Rectangle, Size, Subscription, Task, mouse, window};
use mp_ui::colours::{self, Colours};
use mp_ui::drop::{self, Item, Letter, Row};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::page::{self, doc, icons, links};
use mp_ui::pill::Highlight;
use mp_ui::seam::{self, Seam};
use mp_ui::style::{BODY, CORNER_MEDIUM, ICON, ICON_SM, PANEL_PAD, Role, SECTION_GAP, SPACE_50, SPACE_100, SPACE_150, SPACE_200, apple};
use mp_ui::{FONT_TTF, REGULAR, ask, card, empty, pic, rail, scroll, search, see, toolbar};

use links::{Dest, Index};
use mp_ui::page::vault as tree;
use page::reading::Reading;
use page::{Act, Page, Spot};
use state::State;
use tree::{Entry, Kind};

/// The window's name to niri.
const APP_ID: &str = "mp-notes";
/// Obsidian's side column (its app 1.15.1, read 2026-11-22): 300 at the start
/// (`this.size=300`), never under 200 nor over four fifths of the window
/// (`Math.clamp(d, 200, Math.max(200, width * .8))`).
const SIDE: f32 = 300.0;
const SIDE_MIN: f32 = 200.0;
const SIDE_MOST: f32 = 0.8;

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
        // Where he was is saved before the window goes (`Message::Closing`).
        .exit_on_close_request(false)
        .style(|s: &Notes, _| iced::theme::Style { background_color: s.colours.surface, text_color: s.colours.on_surface })
        .settings(iced::Settings { fonts: std::iter::once(FONT_TTF).chain(page::FONTS).map(Into::into).collect(), default_font: REGULAR, default_text_size: BODY.into(), ..Default::default() })
        // See-through (`transparent`): its grounds fade as windows do (`see::window`), its words stay whole.
        .window(window::Settings { transparent: true, platform_specific: window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() }, ..Default::default() })
        .run()
}

struct Pictures {
    back: Pair,
    forward: Pair,
    /// New note (Obsidian's square pen).
    new: Pair,
    shut: Pair,
    open: Pair,
    /// A folder (and a vault), a page, a picture: a side row's picture when none is picked.
    vault: Pair,
    page: Pair,
    image: Pair,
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
        let p = |data: &'static [u8], size: u32| Pair::new(data, size, c.on_surface, c.on_surface);
        let m = |data: &'static [u8], size: u32| Pair::new(data, size, c.on_surface_variant, c.on_surface);
        Self {
            back: p(pic!("bx-chevron-left"), ICON),
            forward: p(pic!("bx-chevron-right"), ICON),
            new: p(pic!("bx-edit"), ICON),
            shut: m(pic!("bx-chevron-right"), ICON_SM),
            open: m(pic!("bx-chevron-down"), ICON_SM),
            vault: p(pic!("bx-folder"), ICON),
            page: p(pic!("bx-file"), ICON),
            image: p(pic!("bx-image"), ICON),
            add: p(pic!("bx-folder-plus"), ICON),
            check: p(pic!("bx-check"), ICON),
            up: m(pic!("bx-chevron-up"), ICON_SM),
            tick: Pair::new(pic!("bx-check"), ICON, c.on_primary, c.on_primary),
            copy: Pair::new(pic!("bx-copy"), ICON, c.on_surface_variant, c.on_surface),
            copied: Pair::new(pic!("bx-check"), ICON, c.success, c.success),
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
    /// The pages Back and Forward go to, each with how far down it was left (Obsidian's
    /// history keeps each page's scroll; only while Notes runs, as Obsidian's).
    back: Vec<(PathBuf, f32)>,
    forward: Vec<(PathBuf, f32)>,
    /// How far down the page is scrolled now.
    scroll: f32,
    /// Each vault's last page and how far down it was (`state`).
    kept: HashMap<PathBuf, (PathBuf, f32)>,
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
    /// The page's code blocks pointed at and copied, its folds, its details' heading
    /// (`page::reading`, shared with the shell's right panel).
    reading: Reading,
    /// The pictures picked for folders and files.
    picks: icons::Picks,
    /// The right-click menu's folder or file, and where it opened.
    context: Option<(PathBuf, Point)>,
    picker: Option<Picker>,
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
    /// How far down, once the page is laid out (Back / Forward, a page reopened).
    At(f32),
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
    /// A new page in this folder (none: the vault's own, Obsidian's default).
    NewPage(Option<PathBuf>),
    /// How far down the page is scrolled.
    Scrolled(f32),
    /// The window asked to close: where he was saved first.
    Closing,
}

impl Notes {
    fn new(start: Option<PathBuf>) -> (Self, Task<Message>) {
        let c = see::window(colours::load());
        let vaults = tree::vaults();
        let was = State::load();
        let mut notes = Self {
            colours: c,
            pictures: Pictures::new(&c),
            names: vaults.iter().map(|v| tree::name(v)).collect(),
            vaults,
            root: None,
            tree: Vec::new(),
            open: was.open,
            page: None,
            shown: Shown::Nothing,
            back: Vec::new(),
            forward: Vec::new(),
            scroll: 0.0,
            kept: was.pages,
            // The window's first size keeps it under four fifths of it (`Message::Size`).
            seam: Seam::new(was.side.map_or(SIDE, |w| w.max(SIDE_MIN))),
            size: Size::ZERO,
            switch: Rectangle::default(),
            menu: false,
            note: None,
            index: Index::default(),
            spots: HashMap::new(),
            jump: None,
            reading: Reading::default(),
            picks: icons::Picks::load(),
            context: None,
            picker: None,
        };
        // A page named at the start opens at its top; else the vault he was in, at its page.
        match start {
            Some(p) => notes.go(p, true),
            None => {
                if let Some(v) = was.vault.filter(|v| notes.vaults.contains(v)).or_else(|| notes.vaults.first().cloned()) {
                    notes.open_vault(v);
                }
            }
        }
        let task = notes.after();
        (notes, task)
    }

    /// The side list read again.
    fn reread_tree(&mut self) {
        if let Some(root) = self.root.clone() {
            self.set_root(root);
        }
    }

    /// `open` keeps every vault's open folders (Obsidian's, per vault): only the shown
    /// one's are walked (`rows`).
    fn set_root(&mut self, root: PathBuf) {
        self.tree = tree::read(&root);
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
        if let Some(root) = tree::root(&self.vaults, &path)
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
        self.reading = Reading::default();
        self.jump = Some(Jump::Top);
        self.scroll = 0.0;
    }

    /// The vault `v` in the side list, its last page open where it was left (Obsidian
    /// reopens each vault as it was).
    fn open_vault(&mut self, v: PathBuf) {
        self.set_root(v.clone());
        if let Some((page, y)) = self.kept.get(&v).cloned()
            && page.is_file()
        {
            self.go(page, false);
            self.jump = Some(Jump::At(y));
        }
    }

    /// The page shown kept as its vault's last, with how far down it is.
    fn note_page(&mut self) {
        if let (Some(root), Some(page)) = (&self.root, &self.page)
            && self.vaults.contains(root)
        {
            self.kept.insert(root.clone(), (page.clone(), self.scroll));
        }
    }

    /// Where he is, saved (Obsidian saves its layout on each change): on a page, vault or
    /// folder change, the side edge let go, the window closing.
    // shortcut: a scroll alone is saved at the next of those, so a power cut loses it; save it a moment after the wheel stops if that matters.
    fn keep(&mut self) {
        self.note_page();
        let state = State {
            // A page from outside every vault: the vault before it stays the one to reopen.
            vault: self.root.clone().filter(|r| self.vaults.contains(r)).or_else(|| State::load().vault),
            side: Some(self.seam.to()),
            pages: self.kept.clone(),
            open: self.open.iter().filter(|f| f.is_dir()).cloned().collect(),
        };
        if let Err(e) = state.save() {
            eprintln!("mp-notes: where you were: {e}");
        }
    }

    /// A page drawn, a picture, or why it couldn't be read.
    fn read(&self, path: &Path) -> Shown {
        match tree::kind(path) {
            Some(Kind::Picture) => page::picture(path, None).map_or_else(|| Shown::Unread("This picture can't be read".into()), Shown::Picture),
            _ => match std::fs::read_to_string(path) {
                Ok(t) => Shown::Page(Box::new(Page::new(path, &t, &self.index, &self.picks, self.room()))),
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
            // After the window's first layout (an operation before it is lost); iced keeps a
            // spot past a page not yet laid out (`State::scroll_to` doesn't clamp).
            (Some(Jump::At(y)), _) => (self.size != Size::ZERO).then_some(*y),
            (Some(j), Shown::Page(p)) => {
                let spot = match j {
                    Jump::Heading(k) => p.doc.headings.iter().position(|h| h == k).map(Spot::Heading),
                    Jump::Note(n) => Some(Spot::Note(*n)),
                    Jump::Top | Jump::At(_) => None,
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
            self.scroll = y.max(0.0);
            tasks.push(operation::scroll_to(page_id(), scrollable::AbsoluteOffset { x: None, y: Some(self.scroll) }));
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
            self.back.push((now, self.scroll));
            self.forward.clear();
        }
        self.shown = Shown::Nothing;
    }

    fn side_max(&self) -> f32 {
        (self.size.width * SIDE_MOST).max(SIDE_MIN)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let was = (self.root.clone(), self.page.clone(), self.open.len());
        let task = self.step(message);
        let task = Task::batch([task, self.after()]);
        // A page, vault or folder changed, however it came: saved.
        if (&self.root, &self.page, self.open.len()) != (&was.0, &was.1, was.2) {
            self.keep();
        }
        task
    }

    fn step(&mut self, message: Message) -> Task<Message> {
        // Leaving a new page's name box any way but Esc keeps the name typed (Obsidian's).
        if self.reading.name().is_some()
            && matches!(message, Message::Bus(_) | Message::Pick(..) | Message::Back | Message::Forward | Message::Vault(_) | Message::NewPage(_) | Message::Page(Act::Down(_) | Act::Edit(_) | Act::EditEnd | Act::Link(_)))
        {
            self.rename();
        }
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
                if let Some((to, y)) = self.back.pop() {
                    self.forward.extend(self.page.take().map(|p| (p, self.scroll)));
                    self.go(to, false);
                    self.jump = Some(Jump::At(y));
                }
            }
            Message::Forward => {
                if let Some((to, y)) = self.forward.pop() {
                    self.back.extend(self.page.take().map(|p| (p, self.scroll)));
                    self.go(to, false);
                    self.jump = Some(Jump::At(y));
                }
            }
            Message::Changed => {
                // A key typed on the page saved it (each does): nothing else to read. It is
                // read again when typing ends.
                // shortcut: another change in the vault in that same moment waits for the next one.
                // It skips the side list too: a change we make to the vault's files (a new
                // page, a rename) reads the side list again itself (`reread_tree`), or a row
                // of a name gone stays (2026-12-05: a renamed new page, typed in at once).
                if self.page.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|disk| self.reading.ours(&disk)) {
                    return Task::none();
                }
                self.reread_tree();
                if let Some(page) = self.page.clone() {
                    self.shown = self.read(&page);
                    if let Shown::Page(p) = &self.shown {
                        self.reading.reread(p);
                    }
                }
            }
            Message::Page(act) => {
                let Shown::Page(p) = &mut self.shown else { return Task::none() };
                let (task, left) = self.reading.act(act, p, Message::CopyDone);
                match left {
                    Some(Act::Link(link)) => return Task::batch([task, self.follow(link)]),
                    // Enter in a new page's name: renamed, then typing in the page (Obsidian's).
                    Some(Act::Named) => {
                        if self.rename() {
                            return Task::batch([task, self.update(Message::Page(Act::EditEnd))]);
                        }
                    }
                    // Typing on it saved it: read again, the words typed in found on it.
                    Some(Act::Saved) => {
                        if let Some(page) = self.page.clone() {
                            self.shown = self.read(&page);
                            if let Shown::Page(p) = &self.shown {
                                self.reading.reread(p);
                            }
                        }
                    }
                    Some(Act::Spot(spot, r)) => {
                        self.spots.insert(spot, r.y);
                    }
                    _ => {}
                }
                return task;
            }
            Message::Frame(now) => self.reading.frame(now),
            Message::CopyDone(n) => self.reading.copy_done(n),
            Message::Colours => {
                self.colours = see::window(colours::load());
                self.pictures = Pictures::new(&self.colours);
            }
            Message::Seam(m) => match self.seam.update(m, SIDE_MIN, self.side_max()) {
                Some(seam::Outcome::Reset) => {
                    self.seam.go(SIDE);
                    self.keep();
                }
                Some(seam::Outcome::Let(_)) => self.keep(),
                _ => {}
            },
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
                    self.note_page();
                    self.leave();
                    self.open_vault(v);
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
                // A new page's name box shut, its name as made.
                self.reading.naming(None);
                self.reading.deselect();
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
            Message::Key(Key::Character(k), m) if m.command() && k.as_str().eq_ignore_ascii_case("n") => return self.update(Message::NewPage(None)),
            // The page's selection (no typing box has the keys: `events` hands on only
            // keys none took).
            Message::Key(Key::Character(k), m) if m.command() && k.as_str().eq_ignore_ascii_case("a") => {
                if let Shown::Page(p) = &self.shown {
                    self.reading.select_all(p);
                }
            }
            Message::Key(Key::Character(k), m) if m.command() && k.as_str().eq_ignore_ascii_case("c") => {
                if let Shown::Page(p) = &self.shown {
                    return self.reading.copy(p);
                }
            }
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
            Message::Scrolled(y) => self.scroll = y,
            Message::Closing => {
                self.keep();
                return iced::exit();
            }
            Message::NewPage(folder) => {
                self.context = None;
                let Some(folder) = folder.or_else(|| self.root.clone()) else { return Task::none() };
                let path = tree::untitled(&folder);
                if let Err(why) = mp_save::save(&path, page::vault::fresh(&mp_ui::time::now())) {
                    self.note = Some(("Could Not Make the Page".into(), why.to_string()));
                    return Task::none();
                }
                let name = tree::shown(&tree::name(&path), Kind::Page);
                self.go(path, true);
                self.reread_tree();
                // Its name picked, ready to type over (Obsidian's new note).
                self.reading.naming(Some(name));
                return Task::batch([operation::focus(page::name_box()), operation::select_all(page::name_box())]);
            }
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

    /// A new page's name box shut, its file renamed to the words typed there (Obsidian's
    /// inline title on a new note). False when it can't be: a note says why and the box
    /// stays. Only a new page's: nothing links to it yet, so no link breaks.
    fn rename(&mut self) -> bool {
        let (Some(words), Some(old)) = (self.reading.name().map(|w| w.trim().to_string()), self.page.clone()) else { return true };
        let made = old.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if words.is_empty() || words == made {
            self.reading.naming(None);
            return true;
        }
        let new = old.with_file_name(format!("{words}.md"));
        // Obsidian's: never these in a name, on any system; a dot first hides it.
        let why = if words.contains(['*', '"', '\\', '/', '<', '>', ':', '|', '?']) {
            Some("A name can't hold any of * \" \\ / < > : | ?".to_string())
        } else if words.starts_with('.') {
            Some("A name can't start with a dot.".to_string())
        } else if new.exists() {
            Some(format!("\u{201c}{words}\u{201d} is already in this folder."))
        } else {
            std::fs::rename(&old, &new).err().map(|e| e.to_string())
        };
        if let Some(why) = why {
            self.note = Some(("Could Not Rename".into(), why));
            return false;
        }
        for (p, _) in self.back.iter_mut().chain(self.forward.iter_mut()).filter(|(p, _)| *p == old) {
            p.clone_from(&new);
        }
        self.reading.naming(None);
        self.reread_tree();
        self.shown = self.read(&new);
        self.page = Some(new);
        true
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
        let mut all = vec![bus::calls().map(Message::Bus), colours::changes().map(|()| Message::Colours), self.seam.subscription().map(Message::Seam), iced::event::listen_with(events), window::close_requests().map(|_| Message::Closing)];
        if let Some(root) = &self.root {
            all.push(mp_ui::watch::changes((), tree::folders(root, &self.tree)).map(|()| Message::Changed));
        }
        // Frames only while a fold moves, and one past its end so it lands there.
        if self.reading.moving(iced::time::Instant::now()) {
            all.push(window::frames().map(Message::Frame));
        }
        Subscription::batch(all)
    }

    fn view(&self) -> Element<'_, Message> {
        let c = self.colours;
        // The top row and the page each on its own box on the frame, as the strip's menus
        // (his ask 2026-12-07), the side list bare on the frame (his ask 2026-12-08); as far
        // from the window's edge as the side panel's boxes from what shows (the same gaps).
        // The side list straight on the window's frame, no card (his ask 2026-12-08, every app's side list).
        let side = container(self.side()).width(self.seam.width()).height(Length::Fill);
        let top = card::section(container(self.top()).width(Length::Fill), &c);
        let page = card::section(container(self.page()).padding(scroll::margin()).width(Length::Fill).height(Length::Fill), &c);
        // Search's side list window (his pick 2026-12-09, every app's side list).
        let body = rail::beside(side, Some(self.seam.edge().map(Message::Seam)), column![top, page].spacing(SECTION_GAP).width(Length::Fill));
        let mut layers: Vec<Element<'_, Message>> = vec![body.into()];
        if self.menu {
            let items = self.menu_items();
            let at = Point::new(self.switch.x, self.switch.y - drop::height(&items) - SPACE_50);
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

    /// The side list: Apple's side rows in a tree (`rail::branch`, Apple Look step 6, his
    /// picks 2026-12-09), each level `rail::LEVEL` further in, a folder's arrow at its end
    /// (his ask 2026-12-09: pictures as far in as every side list's); every row a picture
    /// in Apple's secondary grey: its picked one (Iconize's)
    /// or, as Finder's, its kind's (folder, page, picture; his pick); the open page on the
    /// quiet patch, at once, as a Mac's (not pressable: a press would put it on Back's list
    /// again). Click opens, right-click its menu. The vault switcher at its foot.
    fn side<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let ink = c.secondary_label();
        let rows = Column::with_children(self.rows().into_iter().map(|e| {
            let arrow = (e.kind == Kind::Folder).then(|| if self.open.contains(&e.path) { &pic.open } else { &pic.shut });
            let picture: Element<'a, Message> = match self.picks.letter(&e.path) {
                Some(l) => text(l.to_string()).font(icons::FONT).size(rail::PICTURE as f32).line_height(Pixels(rail::PICTURE as f32)).color(ink).wrapping(text::Wrapping::None).into(),
                None => {
                    let kind = match e.kind {
                        Kind::Folder => &pic.vault,
                        Kind::Picture => &pic.image,
                        Kind::Page | Kind::Other => &pic.page,
                    };
                    image(kind.tinted(rail::PICTURE, ink)).width(rail::PICTURE as f32).height(rail::PICTURE as f32).into()
                }
            };
            let lit = self.page.as_ref() == Some(&e.path);
            let row = rail::branch(e.depth, arrow, picture, rail::label(e.name.as_str(), c.on_surface), lit, (!lit).then(|| Message::Pick(e.path.clone(), e.kind)), &c);
            mouse_area(row).on_right_press(Message::Context(Some(e.path.clone()))).into()
        }))
        .spacing(rail::APART);
        column![scroll::list(rows, c).height(Length::Fill), self.switcher()].spacing(SPACE_100).into()
    }

    /// The vault switcher (Obsidian's, at the side list's foot) as Apple's side row: the
    /// vault's name, an up arrow at its end; pressed, its menu opens above it. With no
    /// vault it opens a folder.
    fn switcher<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        let name = self.root.as_deref().map_or_else(|| "Open Folder as Vault".to_string(), tree::name);
        let picture = image(self.pictures.vault.tinted(rail::PICTURE, c.secondary_label())).width(rail::PICTURE as f32).height(rail::PICTURE as f32);
        let up = image(self.pictures.up.tinted(rail::PICTURE, rail::faint(&c))).width(rail::PICTURE as f32).height(rail::PICTURE as f32);
        let on = if self.root.is_some() { Message::Menu(!self.menu) } else { Message::AddVault };
        measured(rail::item(picture, rail::label(name, c.on_surface), Some(up.into()), false, Some(on), &c), Message::Switch).into()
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
        // A folder's New note first (Obsidian's folder menu).
        if path.is_dir() {
            rows.insert(0, (icons::NEW, "New note", Message::NewPage(Some(path.to_path_buf()))));
        }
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
        let inner = wide - 2.0 * ask::BARE_PAD;
        // Each tile the shared one (`tile::named`: its name on one line, cut at its edge,
        // his pick 2026-11-24 over Iconize's wrapped names), Iconize's room round it, the
        // whole cell pressable and taking the cursor as the pointer comes onto it.
        let words = inner / across as f32 - 2.0 * SPACE_100;
        let tile = |i: usize, lit: bool| -> Element<'a, Message> {
            let name = p.shown[i];
            let picture = container(text(icons::letter(name).map(String::from).unwrap_or_default()).font(icons::FONT).size(TILE_PICTURE).line_height(Pixels(TILE_PICTURE)).color(c.on_surface)).width(words).align_x(Alignment::Center);
            let cell = container(mp_ui::tile::named(picture, name, words, Message::PickerPick(Some(i)), &c)).padding([SPACE_200, SPACE_100]).width(Length::Fill);
            if lit {
                return cell.into();
            }
            let press = mouse_area(cell).on_press(Message::PickerPick(Some(i))).on_enter(Message::PickerOver(i)).interaction(mouse::Interaction::Pointer);
            if i == p.cursor { measured(press, Message::PickerTile).into() } else { press.into() }
        };
        let loaded = p.loaded.min(p.shown.len());
        // Every row as tall: the tile's height (`tile::height`) and its room.
        let high = 2.0 * SPACE_200 + mp_ui::tile::height(TILE_PICTURE);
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
            parts.push(Highlight::new(grid(false), grid(true), p.cursor.checked_sub(first).filter(|&i| i < count), None, &c).grid().corner(CORNER_MEDIUM).skip((count..room).collect()).into());
            parts.push(space().height(below).into());
        };
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        if p.recent > 0 {
            section(Some("Recently Used"), 0, p.recent, &mut parts);
            section(Some("All Icons"), p.recent, loaded, &mut parts);
        } else {
            section(None, 0, loaded, &mut parts);
        }
        let list =
            scroll::list(Column::with_children(parts), c).id(picker_list()).on_scroll(|v| Message::PickerScrolled(v.absolute_offset().y, v.absolute_offset().y + 2.0 * v.bounds().height >= v.content_bounds().height)).height(Length::Shrink);
        let field = search::field(picker_field(), "Search Icons", &p.query, Message::PickerType, Some(Message::PickerPick(None)), true, Length::Fill, &self.pictures.glass, None, &c);
        // Nothing found: the dino in the card's whole room under the field (out of the
        // scrolling list, which shrinks to its rows and would leave it none).
        let list: Element<'a, Message> = if p.shown.is_empty() { empty::view(empty::Kind::Nothing, "No results", &c) } else { measured(list, Message::PickerList).into() };
        let body = column![field, list].spacing(SPACE_150).width(inner);
        let card = ask::bare(container(body).max_height(self.size.height * PROMPT_HIGH - 2.0 * ask::BARE_PAD), &c);
        ask::over_at(card, (self.size.height * (1.0 - PROMPT_HIGH) / 2.0).round(), Message::PickerClose, &c)
    }

    /// Apple's toolbar (`mp_ui::toolbar`, Apple Look step 6, his picks 2026-12-09): Back and
    /// Forward (greyed with nowhere to go), the page's name over its folders (`Header -
    /// Title + Subtitle`: Title 3 bold over Subheadline in the secondary grey, its top 2
    /// into the title's line; at the vault's top the name alone), New note (Obsidian's
    /// square pen; Ctrl+N) at the end, Apple's place for a window's actions.
    fn top<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let history = row![toolbar::button(&pic.back, (!self.back.is_empty()).then_some(Message::Back), &c), toolbar::button(&pic.forward, (!self.forward.is_empty()).then_some(Message::Forward), &c)];
        let (folders, name) = self.place();
        let words = |w: String, r: Role, ink| text(w).size(r.size).line_height(Pixels(r.line)).font(r.font()).color(ink).wrapping(text::Wrapping::None);
        let mut head = column![words(name, apple::TITLE_3_EMPHASIZED, c.on_surface)];
        if !folders.is_empty() {
            head = head.push(container(words(folders, apple::SUBHEADLINE, c.secondary_label())).padding(Padding::default().top(-2.0)));
        }
        let new = toolbar::button(&pic.new, self.root.is_some().then_some(Message::NewPage(None)), &c);
        row![history, container(head).width(Length::Fill).clip(true), new].spacing(toolbar::GAP).padding([0.0, toolbar::GAP]).align_y(Alignment::Center).height(toolbar::TALL).into()
    }

    /// The open page's folders inside the vault ("Knowledge / Plans") and its name.
    fn place(&self) -> (String, String) {
        let (Some(root), Some(page)) = (&self.root, &self.page) else { return Default::default() };
        let inside = page.strip_prefix(root).unwrap_or(page);
        let folders = inside.parent().into_iter().flat_map(Path::iter).map(|f| f.to_string_lossy()).collect::<Vec<_>>().join(" / ");
        let file = tree::name(page);
        (folders, tree::kind(page).map_or_else(|| file.clone(), |k| tree::shown(&file, k)))
    }

    fn page<'a>(&'a self) -> Element<'a, Message> {
        let c = self.colours;
        if self.root.is_none() {
            return container(ask::choice("Open Folder as Vault", ask::Kind::Filled, Some(Message::AddVault), &c)).center(Length::Fill).into();
        }
        match &self.shown {
            Shown::Nothing => space().into(),
            Shown::Page(p) => {
                let look = self.reading.look(c, &self.pictures.tick, &self.pictures.copy, &self.pictures.copied);
                let drawn = container(p.view(&look).map(Message::Page)).padding([PANEL_PAD, SPACE_200]).width(Length::Fill).align_x(Alignment::Center);
                scroll::list(drawn, c).id(page_id()).on_scroll(|v| Message::Scrolled(v.absolute_offset().y)).height(Length::Fill).card(true).into()
            }
            Shown::Picture(h) => container(image(h.clone()).content_fit(ContentFit::ScaleDown)).center(Length::Fill).into(),
            Shown::Unread(why) => container(text(why.as_str()).size(BODY).color(c.on_surface_variant)).center(Length::Fill).into(),
        }
    }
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
