//! The File Explorer (`mp-files`, File Explorer plan step 1): GNOME Files 51.1's
//! window held to the Native UI rulebook. The left column of places, the top bar
//! (back and forward, the path as pieces), the watch face's tools, and the
//! folder as a grid of big pictures or as rows, only what's on screen built
//! (folders of 21,036 files). One program for every window; gone with the last.

mod acts;
mod bus;
mod folder;
mod kind;
mod ops;
mod pages;
mod places;
mod recents;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, column, container, image, mouse_area, operation, row, scrollable, space, stack, text};
use iced::{Alignment, Color, Element, Length, Pixels, Point, Rectangle, Size, Subscription, Task, border, mouse, window};
use mp_ui::bin;
use mp_ui::colours::{self, Colours};
use mp_ui::drop;
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::pic;
use mp_ui::seam::{self, Seam};
use mp_ui::style::{BODY, CORNER_LARGE, FADED, ICON, SPACE_50, apple};
use mp_ui::{FONT_TTF, REGULAR, card, see};
use mp_ui::{ask, field, press, rail, toolbar};

use folder::{Entry, Sort};
use kind::{KINDS, Kind};

/// GNOME's picture sizes (`nautilus-enums.h`, his OK 2026-11-03): the grid starts
/// at 96, rows at 32.
const GRID: [u32; 5] = [48, 64, 96, 168, 256];
/// The rows' pictures: Apple's list first (`Lists/Tables/x/Image`, 14), then GNOME's 32 and 64.
const ROWS: [u32; 3] = [14, 32, 64];
/// GNOME's window (`nautilus-window.blp`) and its sidebar: a fifth of the window,
/// libadwaita's 180-280 (`AdwOverlaySplitView`); 180 is Apple's side row too.
const WINDOW: Size = Size::new(890.0, 550.0);
const SIDE_MIN: f32 = 180.0;
const SIDE_MAX: f32 = 280.0;
/// The path's arrows between its pieces (a table's disclosure arrow, 9 high: Boxicons'
/// chevron draws half its box tall).
const PATH_ARROW: u32 = 18;
/// Apple's list (`Lists/Tables`): rows 20 tall and touching, their ground 10 in from the
/// list's start and 8 from its end, its ends round 5; the picture 17 in from the ground's
/// start, the name 6 after it, the other columns' words 5 in; the header 28 over a line.
const TABLE_ROW: f32 = 20.0;
const TABLE_IN: f32 = 10.0;
const TABLE_OUT: f32 = 8.0;
const TABLE_CORNER: f32 = 5.0;
const TABLE_PICTURE_IN: f32 = 17.0;
const TABLE_NAME_IN: f32 = 6.0;
const TABLE_CELL_IN: f32 = 5.0;
const TABLE_HEAD: f32 = 28.0;
/// A picked row's other columns: white at 55% (`Rows/Mid Column/Selected`), ours `on_primary`.
const TABLE_PICKED_SOFT: f32 = 0.55;
/// The grid (Finder's icon view; Apple's kit has none, so these are ours): the room round
/// a picture on its patch, the gap to its name, the room round the name on its pill, and
/// the name's most lines (Finder's 2).
const GRID_PATCH: f32 = 4.0;
const GRID_GAP: f32 = 4.0;
const GRID_NAME_ROOM: [f32; 2] = [1.0, 4.0];
const GRID_LINES: f32 = 2.0;
/// The rows' size and date columns.
const SIZE_W: f32 = 110.0;
const DATE_W: f32 = 130.0;
/// GTK's drag threshold (`gtk-dnd-drag-threshold`) and GNOME Files' rest before a
/// folder opens under a drag (`HOVER_TIMEOUT`); how solid a dragged thing's copy is
/// (Finder's see-through drag, Apple Look step 12: AppKit names no number, ours).
const DRAG_SLIP: f32 = 8.0;
const DRAG_REST: std::time::Duration = std::time::Duration::from_millis(500);
const DRAG_SEEN: f32 = 0.6;
/// GTK's list edge that scrolls under a drag or a dragged box (`SCROLL_EDGE_SIZE`):
/// a third of how deep the pointer is in it, a frame.
const EDGE: f32 = 30.0;

fn main() -> iced::Result {
    mp_ui::only_our_font();
    colours::hold();
    // SAFETY: plain C calls, before any thread starts. Big blocks go straight back to
    // the system and every thread shares one memory pile (M&P Chat's), so what a
    // folder's reading thread frees isn't kept apart (measured 2026-11-03: a
    // 21,036-file folder opened and shut left 12-14 MB more each time).
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 131_072);
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let service = args.iter().any(|a| a == "--bus");
    let first = args.iter().find(|a| !a.starts_with("--")).map(|a| mp_ui::portal::path(a)).unwrap_or_else(mp_ui::desktop::home);
    if bus::take().is_err() {
        if !service {
            bus::show(&first);
        }
        return Ok(());
    }
    let start = (!service).then_some(first);
    iced::daemon(move || Files::new(start.clone()), Files::update, Files::view)
        .title(Files::title)
        .subscription(Files::subscription)
        .style(|s: &Files, _| iced::theme::Style { background_color: s.colours.surface, text_color: s.colours.on_surface })
        .settings(iced::Settings { fonts: vec![FONT_TTF.into()], default_font: REGULAR, default_text_size: BODY.into(), ..Default::default() })
        .run()
}

struct Pictures {
    kinds: Vec<Pair>,
    places: Vec<Pair>,
    back: Pair,
    forward: Pair,
    grid: Pair,
    rows: Pair,
    bigger: Pair,
    smaller: Pair,
    sorts: [Pair; 6],
    eye: Pair,
    check: Pair,
    history: Pair,
    trash: Pair,
    trash_x: Pair,
    pinned: Pair,
    pin: Pair,
    unpin: Pair,
    open: Pair,
    cut: Pair,
    copy: Pair,
    paste: Pair,
    rename: Pair,
    folder_plus: Pair,
    file_plus: Pair,
    terminal: Pair,
    select_all: Pair,
    undo: Pair,
    stop: Pair,
    checkbox: Pair,
    checked: Pair,
}

impl Pictures {
    fn new(c: &Colours, size: u32) -> Self {
        let p = |data: &'static [u8]| Pair::new(data, ICON, c.on_surface, c.on_surface);
        let kinds = KINDS.iter().map(|&kind| kind_picture(kind, size, c)).collect();
        Self {
            kinds,
            places: vec![p(pic!("bx-home")), p(pic!("bx-file-detail")), p(pic!("bx-folder-down-arrow")), p(pic!("bx-music")), p(pic!("bx-image")), p(pic!("bx-film"))],
            back: p(pic!("bx-chevron-left")),
            forward: p(pic!("bx-chevron-right")),
            grid: p(pic!("bx-grid")),
            rows: p(pic!("bx-list-ul")),
            bigger: p(pic!("bx-plus-circle")),
            smaller: p(pic!("bx-minus-circle")),
            sorts: [p(pic!("bx-arrow-down-a-z")), p(pic!("bx-arrow-up-a-z")), p(pic!("bx-calendar")), p(pic!("bx-calendar-alt")), p(pic!("bx-layers")), p(pic!("bx-tag"))],
            eye: p(pic!("bx-eye")),
            check: p(pic!("bx-check")),
            history: p(pic!("bx-history")),
            trash: p(pic!("bx-trash")),
            trash_x: p(pic!("bx-trash-x")),
            pinned: p(pic!("bx-folder")),
            pin: p(pic!("bx-pin")),
            unpin: p(pic!("bx-pin-slash-alt")),
            open: p(pic!("bx-folder-open")),
            cut: p(pic!("bx-cut")),
            copy: p(pic!("bx-copy")),
            paste: p(pic!("bx-paste")),
            rename: p(pic!("bx-rename")),
            folder_plus: p(pic!("bx-folder-plus")),
            file_plus: p(pic!("bx-file-plus")),
            terminal: p(pic!("bx-terminal")),
            select_all: p(pic!("bx-select-all")),
            undo: p(pic!("bx-undo")),
            stop: p(pic!("bx-stop")),
            checkbox: p(pic!("bx-checkbox")),
            checked: p(pic!("bx-checkbox-checked")),
        }
    }
}

/// A kind's picture at `size`, in the list's colours.
fn kind_picture(kind: Kind, size: u32, c: &Colours) -> Pair {
    let data: &[u8] = match kind {
        Kind::Folder => pic!("bx-folder"),
        Kind::Text => pic!("bx-file-detail"),
        Kind::Code => pic!("bx-file-code"),
        Kind::Image => pic!("bx-image"),
        Kind::Audio => pic!("bx-music"),
        Kind::Video => pic!("bx-film"),
        Kind::Archive => pic!("bx-file-zip"),
        Kind::Book => pic!("bx-book"),
        Kind::Package => pic!("bx-package"),
        Kind::File => pic!("bx-file"),
    };
    Pair::new(data, size, c.on_surface_variant, c.on_surface)
}

const SORTS: [(Sort, &str); 6] = [(Sort::Az, "A-Z"), (Sort::Za, "Z-A"), (Sort::Newest, "Last Modified"), (Sort::Oldest, "First Modified"), (Sort::Size, "Size"), (Sort::Type, "Type")];

/// What a window shows: a folder, or one of the left column's two pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Folder,
    Recents,
    Bin,
}

/// A Recents line's height (Apple Look step 12, ours: he looks live): a toolbar button's,
/// so Apple's 22 push button (its Undo) sits 3 from each edge.
const RECENT_LINE: f32 = toolbar::BUTTON;

/// A box over the window (`mp_ui::ask`).
#[derive(Debug, Clone)]
enum Ask {
    Rename {
        old: String,
        text: String,
        error: Option<String>,
    },
    /// A new folder, or a file (`file`).
    New {
        file: bool,
        text: String,
        error: Option<String>,
    },
    Delete(Vec<PathBuf>),
    Forget(Vec<bin::Binned>),
    Empty,
    Clash {
        job: u64,
        to: PathBuf,
        dir: bool,
        /// A file onto a folder or the other way: Replace bins what's there.
        bins: bool,
        all: bool,
    },
    /// Opening the picks (path, folder) would make this many starts and windows.
    OpenAll(Vec<(PathBuf, bool)>, usize),
    /// A box that only tells (a title, its words): a click off it or Esc closes it.
    Note(String, String),
}

/// A box dragged on the empty part, in the list's own space; `base` what was
/// picked when it began (kept with Ctrl).
#[derive(Debug, Clone)]
struct Band {
    from: Point,
    to: Point,
    base: HashSet<String>,
}

impl Band {
    fn rect(a: Point, b: Point) -> Rectangle {
        Rectangle { x: a.x.min(b.x), y: a.y.min(b.y), width: (a.x - b.x).abs(), height: (a.y - b.y).abs() }
    }
}

/// A press on a thing in a folder: which, where, and whether picking it alone
/// waits for the release (it was one of several picked: they drag together).
#[derive(Debug, Clone, Copy)]
struct Press {
    at: usize,
    from: Point,
    later: bool,
}

/// Where a drag would land: a folder, or the Bin.
#[derive(Debug, Clone, PartialEq)]
enum Spot {
    Folder(PathBuf),
    Bin,
}

/// Things dragged inside the window (GNOME Files'): their paths and the folder they
/// came from, up to four pictures, the pointer, the spot it would land on, and
/// the rest that opens a folder (where it began, its number).
#[derive(Debug, Clone)]
struct Drag {
    paths: Vec<PathBuf>,
    from: PathBuf,
    items: Vec<Dragged>,
    at: Point,
    over: Option<Spot>,
    rest: (Point, u64),
}

/// A dragged thing as it sat in the window (Finder's drag, AppKit's "no formation": the
/// copies keep their places round the pointer; his pick 2026-12-09, Apple Look step 12):
/// its box's corner from the press, its box, its kind and name.
#[derive(Debug, Clone)]
struct Dragged {
    from: iced::Vector,
    size: Size,
    kind: Kind,
    name: String,
}

/// The keys that do `d` in `App::key`'s table, shown at its menu row's end (Apple's
/// shortcut column, Apple Look menus step, his pick 2026-12-09). Keep in step with that
/// table: a key changed there and not here shows the wrong one.
fn keys_of(d: &Do) -> &'static [&'static str] {
    match d {
        Do::All => &["Ctrl", "A"],
        Do::Copy => &["Ctrl", "C"],
        Do::Cut => &["Ctrl", "X"],
        Do::Paste => &["Ctrl", "V"],
        Do::NewFolder => &["Ctrl", "Shift", "N"],
        Do::Pin => &["Ctrl", "D"],
        Do::Rename => &["F2"],
        Do::Delete => &["Shift", "Delete"],
        Do::Bin => &["Delete"],
        _ => &[],
    }
}

/// The actions, from the keys and the right-click menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Do {
    Open,
    Cut,
    Copy,
    Paste,
    Rename,
    NewFolder,
    NewFile,
    All,
    Bin,
    Delete,
    Restore,
    Empty,
    Pin,
    /// Pin the folder shown, whatever is picked (the empty-space menu's Pin).
    PinHere,
    Unpin(usize),
    Undo,
    Redo,
}

/// What a right click was on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Picks,
    Here,
    Pin(usize),
    /// The watch face's sort tool.
    Sort,
}

struct Win {
    page: Page,
    folder: PathBuf,
    back: Vec<(Page, PathBuf)>,
    forward: Vec<(Page, PathBuf)>,
    /// Every entry, sorted; `shown` the ones the hidden switch lets through.
    entries: Vec<Entry>,
    shown: Vec<usize>,
    /// The picked things (a folder's names, the Bin's places; kept across a re-read),
    /// where Shift's run starts, and where the arrows are.
    picked: HashSet<String>,
    anchor: Option<String>,
    lead: Option<String>,
    band: Option<Band>,
    press: Option<Press>,
    drag: Option<Drag>,
    /// The left column's row or the path's piece under the pointer.
    spot: Option<Spot>,
    /// The left column's row held to drag a pin into a new place.
    lifted: Option<usize>,
    /// How far the list scrolls a frame while a drag or a box is at its edge.
    edge: f32,
    ask: Option<Ask>,
    field_id: Id,
    context: Option<(Point, Target)>,
    hover: Option<usize>,
    error: Option<String>,
    /// Which read is current: an older one's answer is dropped.
    read: u64,
    /// A new folder is being read: the last one stays shown until its names come
    /// (no "Folder is empty" flash, yazi's way), then the list starts at the top.
    loading: bool,
    /// The lead was picked before the folder was read: scroll to it once it's in.
    reveal: bool,
    list: Id,
    offset: f32,
    area: Rectangle,
    size: Size,
    seam: Seam,
    /// Ctrl+L: the address being typed in the panel over the folder; `bad` when
    /// Enter found nothing there (till the next letter).
    address: Option<String>,
    bad: bool,
    address_id: Id,
}

struct Files {
    colours: Colours,
    pictures: Pictures,
    places: Vec<places::Place>,
    windows: HashMap<window::Id, Win>,
    grid: bool,
    grid_zoom: usize,
    rows_zoom: usize,
    sort: Sort,
    hidden: bool,
    reads: u64,
    /// Ctrl / Shift / Alt as held now.
    held: Modifiers,
    clipboard: Option<(ops::Kind, Vec<PathBuf>)>,
    /// What was cut, drawn faded till it's pasted.
    cut: HashSet<PathBuf>,
    jobs: Vec<acts::Job>,
    jobs_made: u64,
    /// Deletes for ever still running off the drawing thread.
    deleting: usize,
    recents: Vec<recents::Line>,
    lines_made: u64,
    /// Per line, why its Undo / Redo can't be used now (none: it can), for a window
    /// on Recents.
    can: Vec<Option<String>>,
    /// Lines undone, newest last: Ctrl+Shift+Z redoes from the end.
    redo: Vec<u64>,
    binned: Vec<bin::Item>,
    pins: Vec<PathBuf>,
    rests: u64,
}

#[derive(Debug, Clone)]
enum Message {
    Bus(bus::Call),
    Opened,
    Closed(window::Id),
    Resized(window::Id, Size),
    Colours,
    Go(window::Id, PathBuf),
    Back(window::Id),
    Forward(window::Id),
    Listed(window::Id, u64, Result<Vec<Entry>, String>),
    Detailed(window::Id, u64, Vec<(std::ffi::OsString, folder::Details)>),
    Changed(window::Id),
    Pick(window::Id, usize),
    Open(window::Id, usize),
    Hover(window::Id, Option<usize>),
    Scrolled(window::Id, f32),
    Area(window::Id, Rectangle),
    Key(window::Id, Key, Modifiers),
    Mouse(window::Id, mouse::Button),
    Toggle,
    /// The watch face's sort tool: the six sorts at the pointer.
    SortMenu(window::Id),
    /// The watch face's terminal tool: a terminal in the shown folder.
    Terminal(window::Id),
    Zoom(i32),
    Sort(Sort),
    Hidden,
    Seam(window::Id, seam::Message),
    Typed(window::Id, String),
    Submit(window::Id),
    Pressed(window::Id),
    Focused(window::Id, bool),
    Page(window::Id, Page),
    Held(Modifiers),
    Right(window::Id, Option<usize>),
    PinMenu(window::Id, usize),
    Context(window::Id),
    Do(window::Id, Do),
    BandStart(window::Id),
    BandMove(window::Id, Point),
    BandEnd(window::Id),
    DragMove(window::Id, Point),
    DragEnd(window::Id),
    /// A drag rested this long on a folder (the rest's number).
    Rest(window::Id, u64),
    /// The pointer went onto (`true`) or off a left-column row or a path piece.
    Spot(window::Id, Spot, bool),
    /// A frame, while a list scrolls at its edge.
    Tick,
    /// A left-column row held up to drag (its place in the column).
    Lift(window::Id, usize),
    /// A pin let go: from, to, among the pins.
    MovePin(window::Id, usize, usize),
    /// A box closes (`false`) .
    Ask(window::Id),
    Field(window::Id, String),
    Confirm(window::Id),
    All(window::Id),
    Clash(window::Id, Option<ops::Pick>),
    Job(u64, ops::News),
    Stop(u64),
    /// Undo (`false`) or redo a Recents line.
    Line(window::Id, u64, bool),
    Logged(recents::Line),
    BinChanged,
    Nothing,
}

impl Files {
    fn new(start: Option<PathBuf>) -> (Self, Task<Message>) {
        let colours = see::window(colours::load());
        let mut recents = recents::load();
        for (i, l) in recents.iter_mut().rev().enumerate() {
            l.id = i as u64 + 1;
        }
        let lines_made = recents.len() as u64;
        let mut files = Self {
            pictures: Pictures::new(&colours, GRID[2]),
            colours,
            places: places::load(),
            windows: HashMap::new(),
            grid: true,
            grid_zoom: 2,
            rows_zoom: 0,
            sort: Sort::Az,
            hidden: false,
            reads: 0,
            held: Modifiers::empty(),
            clipboard: None,
            cut: HashSet::new(),
            jobs: Vec::new(),
            jobs_made: 0,
            deleting: 0,
            recents,
            lines_made,
            can: Vec::new(),
            redo: Vec::new(),
            binned: Vec::new(),
            pins: acts::pins_load(),
            rests: 0,
        };
        let task = start.map(|p| files.window(p, None)).unwrap_or_else(Task::none);
        (files, task)
    }

    fn title(&self, id: window::Id) -> String {
        match self.windows.get(&id) {
            Some(w) if w.page == Page::Recents => "Recents".into(),
            Some(w) if w.page == Page::Bin => "Bin".into(),
            Some(w) => show_name(&w.folder),
            None => "File Explorer".into(),
        }
    }

    fn picture_size(&self) -> u32 {
        if self.grid { GRID[self.grid_zoom] } else { ROWS[self.rows_zoom] }
    }

    /// A new window on `folder`, `pick` (a name in it) picked and scrolled to.
    fn window(&mut self, folder: PathBuf, pick: Option<String>) -> Task<Message> {
        // See-through (`transparent`): its grounds fade as windows do (`see::window`), its words stay whole.
        let settings = window::Settings { size: WINDOW, transparent: true, platform_specific: window::settings::PlatformSpecific { application_id: "mp-files".into(), ..Default::default() }, ..Default::default() };
        let (id, open) = window::open(settings);
        let side = (WINDOW.width * 0.2).clamp(SIDE_MIN, SIDE_MAX);
        let win = Win {
            page: Page::Folder,
            folder: folder.clone(),
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            shown: Vec::new(),
            picked: pick.iter().cloned().collect(),
            anchor: pick.clone(),
            reveal: pick.is_some(),
            lead: pick,
            band: None,
            press: None,
            drag: None,
            spot: None,
            lifted: None,
            edge: 0.0,
            ask: None,
            field_id: Id::unique(),
            context: None,
            hover: None,
            error: None,
            read: 0,
            loading: true,
            list: Id::unique(),
            offset: 0.0,
            area: Rectangle::default(),
            size: WINDOW,
            seam: Seam::new(side),
            address: None,
            bad: false,
            address_id: Id::unique(),
        };
        self.windows.insert(id, win);
        Task::batch([open.map(|_| Message::Opened), self.read(id)])
    }

    /// Reads the window's folder: the names, then (a second message) the details.
    fn read(&mut self, id: window::Id) -> Task<Message> {
        let Some(w) = self.windows.get_mut(&id) else { return Task::none() };
        self.reads += 1;
        w.read = self.reads;
        let (n, folder) = (self.reads, w.folder.clone());
        mp_ui::off(move || folder::list(&folder), move |r| Message::Listed(id, n, r.expect("the reading thread ended")))
    }

    fn refilter(&mut self, id: window::Id) {
        let (sort, hidden) = (self.sort, self.hidden);
        let Some(w) = self.windows.get_mut(&id) else { return };
        folder::order(&mut w.entries, sort);
        w.shown = (0..w.entries.len()).filter(|&i| hidden || !w.entries[i].hidden).collect();
        w.hover = None;
    }

    fn go(&mut self, id: window::Id, to: PathBuf, history: bool) -> Task<Message> {
        self.show(id, Page::Folder, to, history)
    }

    /// Shows a folder or a page; a new folder is read (the last one stays on screen
    /// till its names come), a page starts at the top.
    fn show(&mut self, id: window::Id, page: Page, to: PathBuf, history: bool) -> Task<Message> {
        let Some(w) = self.windows.get_mut(&id) else { return Task::none() };
        if page == w.page && to == w.folder {
            return Task::none();
        }
        if history {
            w.back.push((w.page, w.folder.clone()));
            w.forward.clear();
        }
        let new = to != w.folder;
        (w.page, w.folder) = (page, to);
        (w.picked, w.anchor, w.lead, w.band, w.context, w.address) = (HashSet::new(), None, None, None, None, None);
        // A drag goes on in the new folder; a press waiting to pick doesn't.
        w.press = None;
        if page == Page::Folder && new {
            w.loading = true;
            return self.read(id);
        }
        (w.offset, w.hover) = (0.0, None);
        let top = operation::scroll_to(w.list.clone(), scrollable::AbsoluteOffset { x: None, y: Some(0.0) });
        self.refresh_can();
        self.refresh_bin();
        top
    }

    fn open(&mut self, id: window::Id, at: usize) -> Task<Message> {
        let Some(w) = self.windows.get_mut(&id).filter(|w| w.page == Page::Folder) else { return Task::none() };
        let Some(e) = w.shown.get(at).map(|&i| &w.entries[i]) else { return Task::none() };
        let one = vec![(w.folder.join(&e.os), e.dir)];
        self.open_all(id, one, false)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Bus(bus::Call::Folders(paths)) => return Task::batch(paths.into_iter().map(|p| self.window(p, None))),
            Message::Bus(bus::Call::Items(paths)) => {
                let tasks: Vec<Task<Message>> = paths
                    .into_iter()
                    .map(|p| {
                        let parent = p.parent().map(Path::to_path_buf).unwrap_or_else(mp_ui::desktop::home);
                        self.window(parent, p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    })
                    .collect();
                return Task::batch(tasks);
            }
            Message::Opened => {}
            Message::Closed(id) => {
                // A clash box shut with its window is asked again in another.
                if let Some(ask @ Ask::Clash { .. }) = self.windows.remove(&id).and_then(|w| w.ask) {
                    self.ask_clash(ask);
                }
                return self.leave();
            }
            Message::Resized(id, size) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.size = size;
                    let max = (size.width * 0.5).max(SIDE_MIN);
                    if w.seam.to() > max {
                        w.seam.go(max);
                    }
                }
            }
            Message::Colours => {
                self.colours = see::window(colours::load());
                self.pictures = Pictures::new(&self.colours, self.picture_size());
            }
            Message::Go(id, to) => return self.go(id, to, true),
            Message::Back(id) => {
                if let Some(w) = self.windows.get_mut(&id)
                    && let Some(to) = w.back.pop()
                {
                    w.forward.push((w.page, w.folder.clone()));
                    return self.show(id, to.0, to.1, false);
                }
            }
            Message::Forward(id) => {
                if let Some(w) = self.windows.get_mut(&id)
                    && let Some(to) = w.forward.pop()
                {
                    w.back.push((w.page, w.folder.clone()));
                    return self.show(id, to.0, to.1, false);
                }
            }
            Message::Listed(id, n, result) => {
                let Some(w) = self.windows.get_mut(&id).filter(|w| w.read == n) else { return Task::none() };
                match result {
                    Ok(entries) => {
                        let keep: HashMap<std::ffi::OsString, folder::Details> = w.entries.iter().filter_map(|e| Some((e.os.clone(), e.details?))).collect();
                        w.entries = entries;
                        // A re-read of the same folder keeps the sizes it had till the new ones come.
                        if !w.loading {
                            for e in &mut w.entries {
                                e.details = keep.get(&e.os).copied();
                            }
                        }
                        w.error = None;
                    }
                    Err(e) => (w.entries, w.error) = (Vec::new(), Some(e)),
                }
                let top = if std::mem::take(&mut w.loading) {
                    (w.offset, w.hover) = (0.0, None);
                    operation::scroll_to(w.list.clone(), scrollable::AbsoluteOffset { x: None, y: Some(0.0) })
                } else {
                    Task::none()
                };
                let (folder, names): (PathBuf, Vec<(std::ffi::OsString, bool)>) = (w.folder.clone(), w.entries.iter().map(|e| (e.os.clone(), e.dir)).collect());
                self.refilter(id);
                // The list starts at the top, or where a thing picked ahead shows.
                let top = self.reveal(id).unwrap_or(top);
                return Task::batch([top, mp_ui::off(move || folder::details(&folder, names), move |d| Message::Detailed(id, n, d.expect("the reading thread ended")))]);
            }
            Message::Detailed(id, n, details) => {
                let Some(w) = self.windows.get_mut(&id).filter(|w| w.read == n) else { return Task::none() };
                folder::fill(&mut w.entries, details);
                self.refilter(id);
            }
            Message::Changed(id) => return self.read(id),
            Message::Pick(id, at) => self.press(id, at),
            Message::Open(id, at) => return self.open(id, at),
            Message::Hover(id, at) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.hover = at;
                }
            }
            Message::Scrolled(id, y) => {
                let Some(w) = self.windows.get_mut(&id) else { return Task::none() };
                w.offset = y;
                // A box or a drag at the edge: what's under the pointer has moved.
                if w.band.is_some() {
                    self.band_move(id, drop::pointer());
                } else if w.drag.is_some() {
                    return self.drag_move(id, drop::pointer());
                }
            }
            Message::Area(id, r) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.area = r;
                }
                return self.reveal(id).unwrap_or_else(Task::none);
            }
            Message::Key(id, key, keys) => return self.key(id, key, keys),
            Message::Mouse(id, mouse::Button::Back) => return self.update(Message::Back(id)),
            Message::Mouse(id, mouse::Button::Forward) => return self.update(Message::Forward(id)),
            Message::Mouse(..) => {}
            Message::Toggle => {
                self.grid = !self.grid;
                self.pictures = Pictures::new(&self.colours, self.picture_size());
            }
            Message::SortMenu(id) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.context = Some((drop::pointer(), Target::Sort));
                }
            }
            Message::Terminal(id) => {
                if let Some(w) = self.windows.get_mut(&id)
                    && let Err(e) = mp_ui::open::terminal(&w.folder)
                {
                    w.ask = Some(Ask::Note("Could Not Open a Terminal".into(), e));
                }
            }
            Message::Zoom(by) => {
                let (zoom, most) = if self.grid { (&mut self.grid_zoom, GRID.len() - 1) } else { (&mut self.rows_zoom, ROWS.len() - 1) };
                *zoom = (*zoom as i32 + by).clamp(0, most as i32) as usize;
                self.pictures = Pictures::new(&self.colours, self.picture_size());
            }
            Message::Sort(sort) => {
                self.sort = sort;
                let ids: Vec<window::Id> = self.windows.keys().copied().collect();
                ids.into_iter().for_each(|id| self.refilter(id));
            }
            Message::Hidden => {
                self.hidden = !self.hidden;
                let ids: Vec<window::Id> = self.windows.keys().copied().collect();
                ids.into_iter().for_each(|id| self.refilter(id));
            }
            Message::Seam(id, m) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    let max = (w.size.width * 0.5).max(SIDE_MIN);
                    w.seam.update(m, SIDE_MIN, max);
                }
            }
            Message::Typed(id, t) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    (w.address, w.bad) = (Some(t), false);
                }
            }
            Message::Submit(id) => return self.submit(id),
            // A click off the box (it lets go of the keys): back to the pieces.
            Message::Pressed(id) => {
                if let Some(w) = self.windows.get(&id).filter(|w| w.address.is_some()) {
                    return field::focused(w.address_id.clone()).map(move |on| Message::Focused(id, on));
                }
            }
            Message::Focused(id, on) => {
                if let Some(w) = self.windows.get_mut(&id).filter(|_| !on) {
                    w.address = None;
                }
            }
            Message::Page(id, page) => {
                let folder = self.windows.get(&id).map(|w| w.folder.clone()).unwrap_or_else(mp_ui::desktop::home);
                return self.show(id, page, folder, true);
            }
            Message::Held(m) => self.held = m,
            Message::Right(id, at) => self.right(id, at),
            Message::PinMenu(id, i) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.context = Some((drop::pointer(), Target::Pin(i)));
                }
            }
            Message::Context(id) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.context = None;
                }
            }
            Message::Do(id, d) => return self.act(id, d),
            Message::BandStart(id) => self.band_start(id),
            Message::BandMove(id, p) => self.band_move(id, p),
            Message::BandEnd(id) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    (w.band, w.edge) = (None, 0.0);
                }
            }
            Message::DragMove(id, p) => return self.drag_move(id, p),
            Message::DragEnd(id) => return self.drag_end(id),
            Message::Rest(id, n) => return self.rest(id, n),
            Message::Spot(id, spot, on) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    // Off one row onto the next can come in either order.
                    if on {
                        w.spot = Some(spot);
                    } else if w.spot.as_ref() == Some(&spot) {
                        w.spot = None;
                    }
                }
            }
            Message::Tick => {
                return Task::batch(self.windows.values().filter(|w| w.edge != 0.0).map(|w| operation::scroll_by(w.list.clone(), scrollable::AbsoluteOffset { x: 0.0, y: w.edge })));
            }
            Message::Lift(id, i) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.lifted = Some(i);
                }
            }
            Message::MovePin(id, from, to) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.lifted = None;
                }
                if from != to && from < self.pins.len() && to < self.pins.len() {
                    let pin = self.pins.remove(from);
                    self.pins.insert(to, pin);
                    self.save_pins();
                }
            }
            Message::Ask(id) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    if matches!(w.ask, Some(Ask::Clash { .. })) {
                        self.answer(id, None);
                    } else {
                        w.ask = None;
                    }
                }
            }
            Message::Field(id, t) => {
                if let Some(w) = self.windows.get_mut(&id)
                    && let Some(Ask::Rename { text, error, .. } | Ask::New { text, error, .. }) = &mut w.ask
                {
                    (*text, *error) = (t, None);
                }
            }
            Message::Confirm(id) => return self.confirm(id),
            Message::All(id) => {
                if let Some(Ask::Clash { all, .. }) = self.windows.get_mut(&id).and_then(|w| w.ask.as_mut()) {
                    *all = !*all;
                }
            }
            Message::Clash(id, pick) => self.answer(id, pick),
            Message::Job(n, news) => return self.job_news(n, news),
            Message::Stop(n) => {
                if let Some(j) = self.jobs.iter().find(|j| j.id == n) {
                    j.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                for w in self.windows.values_mut() {
                    if matches!(&w.ask, Some(Ask::Clash { job, .. }) if *job == n) {
                        w.ask = None;
                    }
                }
            }
            Message::Line(id, line, redo) => return self.undo_line(id, line, redo),
            Message::Logged(line) => {
                self.deleting = self.deleting.saturating_sub(1);
                self.log(line);
                return self.leave();
            }
            Message::BinChanged => self.refresh_bin(),
            Message::Nothing => {}
        }
        Task::none()
    }

    /// GNOME Files' keys: arrows move the pick, Enter opens it, Backspace and Alt+Up
    /// go up, Alt+Left / Right back and forward, Ctrl+H hidden files, Ctrl+plus and
    /// Ctrl+minus the picture size, Esc closes a menu.
    fn key(&mut self, id: window::Id, key: Key, keys: Modifiers) -> Task<Message> {
        let up = |s: &Self| s.windows.get(&id).filter(|w| w.page == Page::Folder).and_then(|w| w.folder.parent().map(Path::to_path_buf));
        let Some(w) = self.windows.get(&id) else { return Task::none() };
        // A box open: Esc closes it, Enter takes a box with no text box in it.
        if let Some(a) = &w.ask {
            return match key.as_ref() {
                Key::Named(Named::Escape) => self.update(Message::Ask(id)),
                Key::Named(Named::Enter) if matches!(a, Ask::Delete(_) | Ask::Forget(_) | Ask::Empty | Ask::OpenAll(..) | Ask::Note(..)) => self.confirm(id),
                _ => Task::none(),
            };
        }
        let typing = w.address.is_some();
        let ch = match key.as_ref() {
            Key::Character(c) if !typing => Some(c.to_lowercase()),
            _ => None,
        };
        // GNOME Files' action keys; a menu row shows them (`keys_of`: change both together).
        let act = match (key.as_ref(), ch.as_deref()) {
            (_, Some("a")) if keys.control() => Some(Do::All),
            (_, Some("c")) if keys.control() => Some(Do::Copy),
            (_, Some("x")) if keys.control() => Some(Do::Cut),
            (_, Some("v")) if keys.control() => Some(Do::Paste),
            (_, Some("z")) if keys.control() && keys.shift() => Some(Do::Redo),
            (_, Some("z")) if keys.control() => Some(Do::Undo),
            (_, Some("n")) if keys.control() && keys.shift() => Some(Do::NewFolder),
            (_, Some("d")) if keys.control() => Some(Do::Pin),
            (Key::Named(Named::F2), _) if !typing => Some(Do::Rename),
            (Key::Named(Named::Delete), _) if !typing && keys.shift() => Some(Do::Delete),
            (Key::Named(Named::Delete), _) if !typing => Some(Do::Bin),
            _ => None,
        };
        if let Some(d) = act {
            return self.act(id, d);
        }
        match key.as_ref() {
            Key::Named(Named::ArrowLeft) if keys.alt() => self.update(Message::Back(id)),
            Key::Named(Named::ArrowRight) if keys.alt() => self.update(Message::Forward(id)),
            Key::Named(Named::ArrowUp) if keys.alt() => up(self).map(|p| self.go(id, p, true)).unwrap_or_else(Task::none),
            Key::Named(Named::Backspace) => up(self).map(|p| self.go(id, p, true)).unwrap_or_else(Task::none),
            Key::Named(Named::ArrowLeft) => self.step(id, -1),
            Key::Named(Named::ArrowRight) => self.step(id, 1),
            Key::Named(Named::ArrowUp) => self.step(id, if self.grid { -2 } else { -1 }),
            Key::Named(Named::ArrowDown) => self.step(id, if self.grid { 2 } else { 1 }),
            Key::Named(Named::Enter) => self.act(id, Do::Open),
            Key::Named(Named::Escape) => {
                if let Some(w) = self.windows.get_mut(&id) {
                    (w.address, w.context, w.band, w.press, w.drag, w.edge) = (None, None, None, None, None, 0.0);
                }
                Task::none()
            }
            Key::Character("l") if keys.control() => self.address(id, None),
            // GNOME: typing a path's start opens the box with it.
            Key::Character(c @ ("/" | "~")) if !keys.control() && !keys.alt() => self.address(id, Some(c.to_string())),
            Key::Character("h") if keys.control() => self.update(Message::Hidden),
            Key::Character("=" | "+") if keys.control() => self.update(Message::Zoom(1)),
            Key::Character("-") if keys.control() => self.update(Message::Zoom(-1)),
            _ => Task::none(),
        }
    }

    /// Opens the address box: the shown folder's path, all of it picked so typing
    /// replaces it, or `start` typed already (the caret after it).
    fn address(&mut self, id: window::Id, start: Option<String>) -> Task<Message> {
        let Some(w) = self.windows.get_mut(&id) else { return Task::none() };
        let select = start.is_none();
        w.address = Some(start.unwrap_or_else(|| w.folder.to_string_lossy().into_owned()));
        w.bad = false;
        let target = w.address_id.clone();
        let place = if select { operation::select_all(target.clone()) } else { operation::move_cursor_to_end(target.clone()) };
        Task::batch([operation::focus(target), place])
    }

    /// Enter in the address box: a folder opens, a file's folder opens with it
    /// picked; nothing there turns the box the error colour.
    fn submit(&mut self, id: window::Id) -> Task<Message> {
        let Some(w) = self.windows.get_mut(&id) else { return Task::none() };
        let Some(t) = w.address.as_deref() else { return Task::none() };
        let to = folder::typed(t, &w.folder, &mp_ui::desktop::home());
        let (folder, pick) = match std::fs::metadata(&to) {
            Ok(m) if m.is_dir() => (to, None),
            Ok(_) => match (to.parent(), to.file_name()) {
                (Some(parent), Some(name)) => (parent.to_path_buf(), Some(name.to_string_lossy().into_owned())),
                _ => (to, None),
            },
            Err(_) => {
                w.bad = true;
                return Task::none();
            }
        };
        w.address = None;
        let task = self.go(id, folder, true);
        if let Some(w) = self.windows.get_mut(&id).filter(|_| pick.is_some()) {
            w.picked = pick.iter().cloned().collect();
            (w.anchor, w.lead, w.reveal) = (pick.clone(), pick, true);
        }
        task
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut all = vec![
            bus::calls().map(Message::Bus),
            window::close_events().map(Message::Closed),
            window::resize_events().map(|(id, size)| Message::Resized(id, size)),
            colours::changes().map(|()| Message::Colours),
            iced::event::listen_with(events),
        ];
        // A dragged box follows the pointer till the button comes up.
        if self.windows.values().any(|w| w.band.is_some()) {
            all.push(iced::event::listen_with(|event, _, id| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::BandMove(id, position)),
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::BandEnd(id)),
                _ => None,
            }));
        }
        // A press on a thing, or its drag, follows the pointer till the button comes up.
        if self.windows.values().any(|w| w.press.is_some() || w.drag.is_some()) {
            all.push(iced::event::listen_with(|event, _, id| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::DragMove(id, position)),
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::DragEnd(id)),
                _ => None,
            }));
        }
        if self.windows.values().any(|w| w.edge != 0.0) {
            all.push(window::frames().map(|_| Message::Tick));
        }
        // The Bin's own folder watched while a window shows it.
        if let Some((&id, _)) = self.windows.iter().find(|(_, w)| w.page == Page::Bin) {
            all.push(mp_ui::watch::changes(id, vec![bin::home_bin().join("info")]).map(|_| Message::BinChanged));
        }
        for (&id, w) in &self.windows {
            all.push(mp_ui::watch::changes(id, vec![w.folder.clone()]).map(Message::Changed));
            all.push(w.seam.subscription().with(id).map(|(id, m)| Message::Seam(id, m)));
        }
        Subscription::batch(all)
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let Some(w) = self.windows.get(&id) else { return space().into() };
        let c = self.colours;
        // The page on its own card on the frame, the toolbar inside it at its top, as the
        // strip's menus (his asks 2026-12-07); the side list straight on the frame (his ask
        // 2026-12-07: no card behind it).
        let side = container(self.side(id, w)).width(w.seam.width()).height(Length::Fill);
        // Search's side list window (his pick 2026-12-09, every app's side list).
        let body = rail::beside(side, Some(w.seam.edge().map(move |m| Message::Seam(id, m))), self.page(id, w));
        let mut layers: Vec<Element<'_, Message>> = vec![body.into()];
        if let Some((at, target)) = w.context {
            let items = self.context_items(id, w, target);
            if !items.is_empty() {
                let place = drop::at_pointer(&items, at, w.size);
                // The sort list ticks the sort in use, the empty-space menu Show Hidden Files.
                let tick = matches!(target, Target::Sort | Target::Here).then_some(&self.pictures.check);
                layers.push(drop::layer(items, tick, c, place, w.size, Message::Context(id)));
            }
        }
        if let Some(b) = &w.band {
            let r = Band::rect(b.from, b.to);
            // Finder's drag box (Apple Look step 12, his pick 2026-12-09): a faint grey fill, a
            // thin grey edge, square; Apple's kit has none, so the two greys are ours.
            let (fill, edge) = (c.grey(colours::apple::FILL_PRIMARY), c.grey(colours::apple::TERTIARY_LABEL));
            let shape = container(space().width(r.width).height(r.height)).style(move |_| container::Style { background: Some(fill.into()), border: border::width(1).color(edge), ..Default::default() });
            let placed = container(shape).padding(iced::Padding { left: r.x + w.area.x, top: r.y + w.area.y - w.offset, ..iced::Padding::ZERO });
            layers.push(container(placed).width(Length::Fill).height(Length::Fill).into());
        }
        if let Some(d) = &w.drag {
            layers.push(self.drag_view(d));
        }
        if let Some(a) = &w.ask {
            layers.push(self.ask_view(id, w, a));
        }
        if let Some(l) = w.seam.layer() {
            layers.push(l.map(move |m| Message::Seam(id, m)));
        }
        stack(layers).width(Length::Fill).height(Length::Fill).into()
    }

    /// Apple's toolbar (Apple Look step 5, his picks 2026-12-09): Back and Forward, the path
    /// as Finder's path bar (parents grey in Body, the shown folder in Headline, an arrow
    /// between, each piece a quiet press that opens it and takes a drop), then the view swap
    /// and Sort at its end (two of the watch face's tools; the rest went to the right-click
    /// menu, Finder's way).
    fn top<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        // Nowhere to go: greyed out.
        let history = row![toolbar::button(&pic.back, (!w.back.is_empty()).then_some(Message::Back(id)), &c), toolbar::button(&pic.forward, (!w.forward.is_empty()).then_some(Message::Forward(id)), &c)];
        // The path: Home and what's inside it, or the disk's top ("/") down.
        let home = mp_ui::desktop::home();
        let mut pieces: Vec<(String, PathBuf)> = Vec::new();
        let (start, rest) = match w.folder.strip_prefix(&home) {
            _ if w.page == Page::Recents => (("Recents".to_string(), w.folder.clone()), PathBuf::new()),
            _ if w.page == Page::Bin => (("Bin".to_string(), w.folder.clone()), PathBuf::new()),
            Ok(rest) => (("Home".to_string(), home.clone()), rest.to_path_buf()),
            Err(_) => (("/".to_string(), PathBuf::from("/")), w.folder.strip_prefix("/").map(Path::to_path_buf).unwrap_or_default()),
        };
        pieces.push(start.clone());
        let mut at = start.1;
        for part in rest.iter() {
            at = at.join(part);
            pieces.push((part.to_string_lossy().into_owned(), at.clone()));
        }
        let last = pieces.len() - 1;
        let arrow = pic.forward.tinted(PATH_ARROW, c.secondary_label());
        let mut line = row![].align_y(Alignment::Center);
        for (i, (name, path)) in pieces.into_iter().enumerate() {
            if i > 0 {
                line = line.push(image(arrow.clone()).width(PATH_ARROW as f32).height(PATH_ARROW as f32));
            }
            let (role, ink) = if i == last { (apple::HEADLINE, c.on_surface) } else { (apple::BODY, c.secondary_label()) };
            let words = text(name).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(ink).wrapping(text::Wrapping::None);
            let piece: Element<'a, Message> =
                press::button(words, rail::look(Color::TRANSPARENT, rail::CORNER, &c), Some(Message::Go(id, path.clone()))).width(press::Width::Shrink).height(toolbar::BUTTON).padding([0.0, TABLE_CELL_IN]).into();
            // A drop on a piece moves the dragged files into that folder.
            line = line.push(match (w.page == Page::Folder).then_some(Spot::Folder(path)) {
                Some(s) => mouse_area(piece).on_enter(Message::Spot(id, s.clone(), true)).on_exit(Message::Spot(id, s, false)).into(),
                None => piece,
            });
        }
        let path = container(line).width(Length::Fill).clip(true);
        let sort = SORTS.iter().position(|(s, _)| *s == self.sort).unwrap_or(0);
        let mut top = row![history, path].spacing(toolbar::GAP).align_y(Alignment::Center);
        if w.page == Page::Bin {
            // Finder's Trash: a plain push button (his pick 2026-12-09, Apple Look step 12).
            top = top.push(ask::choice("Empty Bin", ask::Kind::Tonal, (!self.binned.is_empty()).then_some(Message::Do(id, Do::Empty)), &c));
        }
        let ends = row![toolbar::button(if self.grid { &pic.rows } else { &pic.grid }, Some(Message::Toggle), &c), toolbar::button(&pic.sorts[sort], Some(Message::SortMenu(id)), &c)];
        top.push(ends).padding([0.0, toolbar::GAP]).height(toolbar::TALL).into()
    }

    /// The address box (Ctrl+L): Finder's Go to Folder floating over the folder's card
    /// (his pick 2026-12-09, Apple Look step 12), the browser's address panel
    /// (`field::panel`), its words `error` while Enter has found nothing.
    fn address_box<'a>(&'a self, id: window::Id, w: &'a Win, typed: &'a str) -> Element<'a, Message> {
        let panel = field::panel(w.address_id.clone(), "", typed, move |t| Message::Typed(id, t), Message::Submit(id), w.bad, &self.colours);
        container(panel).padding(iced::Padding { bottom: field::PANEL_LIFT, ..iced::Padding::ZERO }).center_x(Length::Fill).center_y(Length::Fill).into()
    }

    /// The folder: the window's page card (`card::page`, Settings' and the browser's: his
    /// pick 2026-12-09, Apple Look step 12) holding the top bar, then the grid or the rows,
    /// only what's on screen built; a word when it's empty or can't be read; the address
    /// box over it while typing.
    fn page<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        // Nothing to show: the dino, or for an error the alert circle (`mp_ui::empty`,
        // Material Look step 12, his asks 2026-12-03).
        let note = |kind, s: String| -> Element<'a, Message> { mp_ui::empty::view(kind, s, &c) };
        let inside: Element<'a, Message> = if w.page == Page::Recents {
            self.recents_view(id, w)
        } else if w.page == Page::Bin {
            self.bin_view(id, w)
        } else if let Some(e) = &w.error {
            note(mp_ui::empty::Kind::Error, e.clone())
        } else if w.shown.is_empty() && !w.loading {
            note(mp_ui::empty::Kind::Nothing, "Folder is empty".into())
        } else if self.grid {
            self.grid_view(id, w)
        } else {
            self.rows_view(id, w)
        };
        // A press on the empty part starts a box; a right click there, its menu.
        let inside = mouse_area(inside).on_press(Message::BandStart(id)).on_right_press(Message::Right(id, None));
        // The toolbar inside the card at its top (his ask 2026-12-07).
        let inside = column![self.top(id, w), inside];
        // A drag would land in the shown folder itself: the whole box is outlined.
        let whole = w.drag.as_ref().is_some_and(|d| d.over.as_ref() == Some(&Spot::Folder(w.folder.clone())));
        let outline = container(inside).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { border: iced::Border { radius: card::PAGE_CORNER.into(), ..landing(whole, c) }, ..Default::default() });
        let mut layers = stack![outline];
        if let Some(t) = &w.address {
            layers = layers.push(self.address_box(id, w, t));
        }
        card::page(container(layers), &c).width(Length::Fill).height(Length::Fill).into()
    }

    /// The folder in this window's list a drag would land on, by name.
    fn landing_name<'a>(&self, w: &'a Win) -> Option<&'a std::ffi::OsStr> {
        match w.drag.as_ref().and_then(|d| d.over.as_ref()) {
            Some(Spot::Folder(f)) if f.parent() == Some(w.folder.as_path()) => f.file_name(),
            _ => None,
        }
    }

    /// A scrolling list of `lines` lines, `line` tall, only those in sight (plus one
    /// each side) built; the rest are empty room.
    fn long<'a>(&'a self, id: window::Id, w: &'a Win, lines: usize, line: f32, draw: impl Fn(usize) -> Element<'a, Message>) -> Element<'a, Message> {
        let first = ((w.offset / line).floor() as usize).saturating_sub(1).min(lines);
        let seen = ((w.area.height.max(w.size.height) / line).ceil() as usize + 3).min(lines - first);
        let mut parts: Vec<Element<'a, Message>> = vec![space().height(first as f32 * line).into()];
        parts.extend((first..first + seen).map(draw));
        parts.push(space().height((lines - first - seen) as f32 * line).into());
        let list = mp_ui::scroll::list(column(parts).width(Length::Fill), self.colours).id(w.list.clone()).on_scroll(move |v| Message::Scrolled(id, v.absolute_offset().y)).width(Length::Fill).height(Length::Fill);
        measured(list, move |r| Message::Area(id, r)).into()
    }

    /// A cut thing's picture fades till it's pasted (GNOME's).
    fn faded(&self, w: &Win, e: &Entry) -> f32 {
        if !self.cut.is_empty() && self.cut.contains(&w.folder.join(&e.os)) { FADED } else { 1.0 }
    }

    fn cell<'a>(&'a self, id: window::Id, at: usize, inside: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
        mouse_area(inside).on_press(Message::Pick(id, at)).on_double_click(Message::Open(id, at)).on_right_press(Message::Right(id, Some(at))).on_enter(Message::Hover(id, Some(at))).on_exit(Message::Hover(id, None)).into()
    }

    fn grid_view<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let over = self.landing_name(w);
        self.grid(id, w, w.shown.len(), move |at| {
            let e = &w.entries[w.shown[at]];
            (e.kind, e.name.clone(), w.picked.contains(&e.name), self.faded(w, e), over == Some(e.os.as_os_str()))
        })
    }

    /// The grid of `n` things, only the lines in sight built: each thing's kind, name,
    /// whether it's picked, its picture's opacity and whether a drag lands on it.
    pub(crate) fn grid<'a>(&'a self, id: window::Id, w: &'a Win, n: usize, thing: impl Fn(usize) -> (Kind, String, bool, f32, bool) + 'a) -> Element<'a, Message> {
        let (columns, cell_w, line) = grid_cells(w.area.width, GRID[self.grid_zoom]);
        let size = Size::new(cell_w - SPACE_50, line - SPACE_50);
        self.long(id, w, n.div_ceil(columns), line, move |l| {
            let cells = (l * columns..((l + 1) * columns).min(n)).map(|at| self.cell(id, at, self.grid_thing(thing(at), w.hover == Some(at), 1.0, size)));
            row(cells).spacing(SPACE_50).padding([0.0, SPACE_50]).height(line).into()
        })
    }

    /// One grid thing in a `size` cell, `seen` its strength (a drag's copy). Finder's icon
    /// view (Apple Look step 12, his picks 2026-12-09; GNOME's cells before): the picture on
    /// a patch only while picked (`rail::patch`) or `pointed` at (Fills Tertiary, the list
    /// rows' pointer patch), outlined where a drag would land; the name under it in Callout
    /// (Finder's 12), at most `GRID_LINES` lines, on an accent pill with `on_primary` words
    /// while picked. Apple's kit has no icon view: `GRID_PATCH`, `GRID_GAP` and
    /// `GRID_NAME_ROOM` are ours.
    pub(crate) fn grid_thing<'a>(&self, (kind, name, picked, opacity, target): (Kind, String, bool, f32, bool), pointed: bool, seen: f32, size: Size) -> Element<'a, Message> {
        let c = self.colours;
        let side = GRID[self.grid_zoom] as f32;
        let role = apple::CALLOUT;
        let picture = image(self.pictures.kinds[kind as usize].get(picked)).width(side).height(side).opacity(opacity * seen);
        let patch = if picked {
            Some(rail::patch(&c))
        } else if pointed {
            Some(c.grey(colours::apple::FILL_TERTIARY))
        } else {
            None
        };
        let edge = iced::Border { radius: rail::CORNER.into(), ..landing(target, c) };
        let picture = container(picture).padding(GRID_PATCH).style(move |_| container::Style { background: patch.map(Into::into), border: edge, ..Default::default() });
        let (ink, pill) = if picked { (c.on_primary, Some(c.primary)) } else { (c.grey(colours::apple::LABEL), None) };
        let words = text(name).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(ink.scale_alpha(seen)).align_x(Alignment::Center).wrapping(text::Wrapping::WordOrGlyph);
        let words = container(words).padding(GRID_NAME_ROOM).style(move |_| container::Style { background: pill.map(Into::into), border: border::rounded(TABLE_CORNER), ..Default::default() });
        let name = container(words).width(Length::Fill).height(GRID_LINES * role.line + 2.0 * GRID_NAME_ROOM[0]).clip(true).align_x(Alignment::Center);
        container(column![picture, name].spacing(GRID_GAP).align_x(Alignment::Center).padding(SPACE_50)).width(size.width).height(size.height).into()
    }

    fn rows_view<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let side = ROWS[self.rows_zoom];
        let line = row_height(side);
        let over = self.landing_name(w);
        let picked_at = move |i: usize| w.shown.get(i).is_some_and(|&e| w.picked.contains(&w.entries[e].name));
        let list = self.long(id, w, w.shown.len(), line, move |at| {
            let e = &w.entries[w.shown[at]];
            let (size, date) = match e.details {
                Some(d) => (folder::size(&d, e.dir), d.modified.map(folder::date).unwrap_or_default()),
                None => (String::new(), String::new()),
            };
            let row = Table {
                at,
                kind: e.kind,
                faded: self.faded(w, e),
                name: e.name.clone(),
                rest: [(size, SIZE_W), (date, DATE_W)],
                picked: picked_at(at),
                above: at > 0 && picked_at(at - 1),
                below: picked_at(at + 1),
                target: over == Some(e.os.as_os_str()),
            };
            self.table_row(id, w, line, row)
        });
        column![self.table_head(side, [("Size", SIZE_W), ("Modified", DATE_W)]), list].into()
    }

    /// Apple's list header (`Lists/Tables/Header`): each column's name in Subheadline in the
    /// secondary grey, the first where the rows' names start, the others 5 in; a line under
    /// it (Fills Quaternary). Its names don't sort (Sort is the toolbar's).
    pub(crate) fn table_head<'a>(&self, side: u32, rest: [(&'static str, f32); 2]) -> Element<'a, Message> {
        let c = self.colours;
        let role = apple::SUBHEADLINE;
        let head = |s: &'static str| text(s).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(c.secondary_label()).wrapping(text::Wrapping::None);
        let mut names = row![space().width(TABLE_IN + TABLE_PICTURE_IN + side as f32 + TABLE_NAME_IN), container(head("Name")).width(Length::Fill).clip(true)];
        for (s, width) in rest {
            names = names.push(container(head(s)).padding(iced::Padding { left: TABLE_CELL_IN, ..iced::Padding::ZERO }).width(width).clip(true));
        }
        let names = names.push(space().width(TABLE_OUT)).height(TABLE_HEAD).align_y(Alignment::Center);
        let rule = c.grey(colours::apple::FILL_QUATERNARY);
        let rule = container(space().height(1.0)).width(Length::Fill).style(move |_| container::Style { background: Some(rule.into()), ..Default::default() });
        column![names, rule].into()
    }

    /// Apple's list row (`Lists/Tables/Rows`, Apple Look step 5): the kind's picture, the
    /// name, the other columns in the secondary grey; every other row on Fills Quinary, the
    /// pointed one on the side rows' pointer patch (Fills Tertiary, his pick 2026-12-09), a
    /// picked one on the accent with `on_primary` words (`Selected`), a run of picked rows
    /// one block, round only at its ends; a drop spot outlined (GTK's).
    pub(crate) fn table_row<'a>(&'a self, id: window::Id, w: &Win, line: f32, t: Table) -> Element<'a, Message> {
        let c = self.colours;
        let side = ROWS[self.rows_zoom];
        let (strong, soft) = if t.picked { (c.on_primary, c.on_primary.scale_alpha(TABLE_PICKED_SOFT)) } else { (c.on_surface, c.secondary_label()) };
        let body = |s: String, colour: Color| text(s).size(apple::BODY.size).line_height(Pixels(apple::BODY.line)).font(apple::BODY.font()).color(colour).wrapping(text::Wrapping::None);
        let kind = &self.pictures.kinds[t.kind as usize];
        let picture = if t.picked { kind.tinted(side, c.on_primary) } else { kind.get(false) };
        let mut inside = row![space().width(TABLE_PICTURE_IN), image(picture).width(side as f32).height(side as f32).opacity(t.faded), space().width(TABLE_NAME_IN), container(body(t.name, strong)).width(Length::Fill).clip(true)]
            .align_y(Alignment::Center);
        for (s, width) in t.rest {
            inside = inside.push(container(body(s, soft)).padding(iced::Padding { left: TABLE_CELL_IN, ..iced::Padding::ZERO }).width(width).clip(true));
        }
        let ground = if t.picked {
            Some(c.primary)
        } else if w.hover == Some(t.at) {
            Some(c.grey(colours::apple::FILL_TERTIARY))
        } else {
            (t.at % 2 == 1).then(|| c.grey(colours::apple::FILL_QUINARY))
        };
        let (top, bottom) = (if t.picked && t.above { 0.0 } else { TABLE_CORNER }, if t.picked && t.below { 0.0 } else { TABLE_CORNER });
        let radius = border::Radius { top_left: top, top_right: top, bottom_right: bottom, bottom_left: bottom };
        let edge = iced::Border { radius, ..landing(t.target, c) };
        let face = container(inside).width(Length::Fill).height(line).align_y(Alignment::Center).style(move |_| container::Style { background: ground.map(Into::into), border: edge, ..Default::default() });
        container(self.cell(id, t.at, face)).padding(iced::Padding { left: TABLE_IN, right: TABLE_OUT, ..iced::Padding::ZERO }).height(line).into()
    }
}

/// One of Apple's list rows: which, its kind and picture's opacity, its name and other
/// columns (words, width), whether it and its neighbours are picked, whether a drag lands on it.
pub(crate) struct Table {
    pub(crate) at: usize,
    pub(crate) kind: Kind,
    pub(crate) faded: f32,
    pub(crate) name: String,
    pub(crate) rest: [(String, f32); 2],
    pub(crate) picked: bool,
    pub(crate) above: bool,
    pub(crate) below: bool,
    pub(crate) target: bool,
}

/// Columns, each cell's width and a line's height for a grid `width` wide: as many
/// cells as fit at their least width, stretched to fill the line (GTK's grid view); a
/// line holds the picture on its patch, the gap and the name's lines, `SPACE_50` round
/// them and under the cell.
fn grid_cells(width: f32, side: u32) -> (usize, f32, f32) {
    let least = (side as f32 + 48.0).max(112.0);
    let room = (width - 2.0 * SPACE_50).max(least);
    let columns = ((room / least).floor() as usize).max(1);
    let name = GRID_LINES * apple::CALLOUT.line + 2.0 * GRID_NAME_ROOM[0];
    let line = side as f32 + 2.0 * GRID_PATCH + GRID_GAP + name + 3.0 * SPACE_50;
    (columns, room / columns as f32, line)
}

/// The corner, with an `ink` line round it where a drag would land (GTK's drop
/// look, 2 px).
fn landing(on: bool, c: Colours) -> iced::Border {
    border::rounded(CORNER_LARGE).width(if on { 2.0 } else { 0.0 }).color(c.on_surface)
}

/// A list row: Apple's 20 (its 14 picture 3 from each edge), or the picture's and the
/// same room when it's taller (GNOME's 32 and 64).
fn row_height(side: u32) -> f32 {
    TABLE_ROW.max(side as f32 + TABLE_ROW - ROWS[0] as f32)
}

fn show_name(folder: &Path) -> String {
    if folder == mp_ui::desktop::home() {
        return "Home".into();
    }
    folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into())
}

/// Keys the window didn't take, the mouse's back / forward buttons, and where the
/// pointer is (kept for menus, no message).
fn events(event: iced::Event, status: iced::event::Status, id: window::Id) -> Option<Message> {
    match event {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
            drop::keep_pointer(position);
            None
        }
        iced::Event::Mouse(mouse::Event::ButtonPressed(b @ (mouse::Button::Back | mouse::Button::Forward))) => Some(Message::Mouse(id, b)),
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Message::Pressed(id)),
        iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(m)) => Some(Message::Held(m)),
        // Esc even when the address box took it (iced's text box keeps Esc).
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: key @ Key::Named(Named::Escape), modifiers, .. }) => Some(Message::Key(id, key, modifiers)),
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) if status == iced::event::Status::Ignored => Some(Message::Key(id, key, modifiers)),
        _ => None,
    }
}
