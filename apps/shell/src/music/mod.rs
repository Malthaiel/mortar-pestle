//! The music box, part of mp-shell: the Music panel of the one top drawer
//! (`mp_ui::drawer`), opened by Mod+Shift+D over the session bus (`bus.rs`) or the top
//! bar's page buttons; the strip lays its panels side by side in it (`Music::view`).
//! Its state is made on the first open and kept after the box shuts. Windows' Music
//! page (`modules/core/library/music/`) held to the rulebook: the cover wall and the
//! lists on the left page, the open record on the main page. Songs play in
//! `mp-player`, so shutting the box keeps the music going; songs not on this PC play
//! off the internet, each one's address looked up here as it is clicked.

pub(crate) mod bus;
mod cava;
mod cookie;
mod download;
mod import;
mod library;
mod lyrics;
mod main_page;
mod now;
mod page;
mod playlist;
mod release;
mod search;
mod seek;
mod sliding;
mod soldier;
mod stats;
pub(crate) mod web;
mod wavy;
mod words;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use iced::widget::{Id, column, container, image, mouse_area, operation, row, scrollable, space, stack, text, text_input};
use iced::{Alignment, Color, Element, Event, Length, Padding, Point, Rectangle, Subscription, Task, Vector, border, event, keyboard, mouse, window};
use iced_exwlshell::actions::{IcedXdgWindowSettings, RegionActionCB};
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption};
use iced_exwlshell::to_layer_message;
use mp_ui::bar::{self, Bar, SLOT};
use mp_ui::colours::{self, Colours};
use mp_ui::drag::Reorder;
use mp_ui::drawer::{self, MUSIC};
use mp_ui::measured::measured;
use mp_ui::pic;
use mp_ui::scroll::styled;
use mp_ui::style::{BODY, CONTROL, GAP_1, GAP_2, GAP_3, ICON, ICON_LG, ICON_SM, LINE_TIGHT, ROUND_XL};
use mp_ui::{MEDIUM, cover, turned};

use library::{Album, Playlist};
use mp_ui::drop::{self, Item, Pair};
use now::Now;
use playlist::Target;
use release::Release;
use web::{Artist, Group, Video};

/// The big window's name to niri (Music Window plan step 2), and to his window rules.
const APP_ID: &str = "mp-music";

/// Which of music's two surfaces a part is drawn on: the top drawer's box, or the big
/// window niri tiles (Music Window plan step 2). Both draw the one `Library`: what each
/// lays out (its buttons' places for their menus, its lists, its text boxes) is kept
/// apart; a menu or your typing shows on the one surface it began on (`Library::at`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Surface {
    Drawer,
    Window,
}

/// Where a surface's parts were laid out: the wall bar's cells, the content's top left,
/// the album bar's cells, the room its menus have.
#[derive(Default)]
struct Geo {
    cells: [Rectangle; CELLS],
    window: Rectangle,
    page_cells: [Rectangle; page::CELLS],
    room: Rectangle,
}

/// The big window's cover column: covers across (his pick).
pub(crate) const WINDOW_ACROSS: usize = 2;

/// A cover on the wall: Windows' smallest tile (`TILE_MIN` 93 -> 100, his call
/// 2026-10-31).
const SIDE: f32 = 100.0;
/// The gap between the box's sections (and its button bars, and its two pages as they
/// slide): Caelestia's dashboard's `Tokens.spacing.medium` (`modules/dashboard/Dash.qml`
/// at `0e6da61`), his pick 2026-11-21 (8 before). The big window's too (his pick).
pub(crate) const SECTION_GAP: f32 = GAP_3;
/// A section's corner: the box's 28 less the gap from its edge (`drawer::PAD`), so the
/// gap runs evenly round it (his even-gap rule; 20 while the edge was 8).
pub(crate) const SECTION_CORNER: f32 = ROUND_XL - drawer::PAD;

/// The wall's covers' box: the box's width less the up-and-down bar and the gap
/// between (Music Tab Redesign step 4).
const WALL: f32 = MUSIC - bar::THICK - SECTION_GAP;

/// Whether the pointer is on the top bar `bar` of the box's screen `output` (none: niri's
/// active one, the pointer's, so any bar).
fn on_bar(bar: &Option<String>, output: &Option<String>) -> bool {
    bar.as_ref().is_some_and(|b| output.as_ref().is_none_or(|o| o == b))
}

/// The wall's rows and their covers' side, whole pixels: of the most rows that fit the
/// page's height at `SIDE` and one more, the count whose side is nearer it, as many
/// times over as under; the rows fill the height, a gap-2 over, under and between, and
/// the wall scrolls sideways (his ask 2026-11-08: "so that i dont have to scroll up and
/// down"; until then the covers filled each row across, his ask as Spotify's library,
/// his pick over Windows' `minmax(100px, 1fr)`, whose one cover grew to 210 before a
/// second joined: "too big"). The part pixel left goes over and under.
fn wall() -> (usize, f32) {
    rows_in(main_page::PAGE)
}

/// An artist page's rows and covers' side: the wall's rule in the page less the
/// artist's name line and the gap-3 under it (his ask 2026-11-09: "Make it sideways
/// too"; the name stays put over the sliding covers, his pick).
pub(crate) fn artist_rows() -> (usize, f32) {
    rows_in(main_page::PAGE - mp_ui::style::TITLE * LINE_TIGHT - GAP_3)
}

/// The rows of covers, and their side, that fill `h` by `wall`'s rule.
fn rows_in(h: f32) -> (usize, f32) {
    let side = |n: usize| (h - (n + 1) as f32 * GAP_2) / n as f32;
    let n = (((h - GAP_2) / (SIDE + GAP_2)).floor() as usize).max(1);
    let n = if side(n + 1) > 0.0 && SIDE / side(n + 1) < side(n) / SIDE { n + 1 } else { n };
    (n, side(n).floor())
}

/// The box as it shows: the pages. Every panel of the top drawer is this size (the
/// strip's blanks, Top Strip plan step 3).
pub(crate) fn size() -> iced::Size {
    iced::Size::new(MUSIC, main_page::H)
}

/// One of the music box's boxes (the album, the songs, the playing bar, the wall, an
/// artist's page): a flat `ground` card on the drawer's `frame`, no line, no shadow
/// (Search Look step 4, his pick 10: Search's page on its frame), corner
/// `SECTION_CORNER`.
fn boxed<'a>(inside: container::Container<'a, Message>, c: Colours) -> Element<'a, Message> {
    let fill = move |_: &iced::Theme| container::Style { background: Some(c.ground.into()), border: border::rounded(SECTION_CORNER), ..Default::default() };
    inside.style(fill).into()
}

/// The box's content: the body (the taller Chat page went with M&P Chat, 2026-11-07).
fn content() -> iced::Size {
    iced::Size::new(MUSIC, BODY_HEIGHT)
}

/// A search box: as wide as its word, measured as a text box draws (the Library's rule).
fn search_width() -> f32 {
    drop::text_width("Search", iced::advanced::text::Shaping::Advanced).ceil() + 1.0
}

/// The part of the box's surface that takes the pointer.
fn input_region(id: window::Id, hit: Rectangle) -> Task<Message> {
    let region = RegionActionCB::new(move |region| {
        let _ = region.add(hit.x as i32, hit.y as i32, hit.width as i32, hit.height as i32);
    });
    Task::done(Message::SetInputRegion { id, callback: region })
}
/// The play button on a hovered cover: the control height (his call 2026-10-31;
/// Windows' 40, a quarter larger, was half a 100 cover).
const PLAY: f32 = CONTROL;
/// The button bar's cells after the search box: the Albums / Playlists / Both
/// switch, sort, filter, and the plus (New Playlist).
const CELLS: usize = 4;
const VIEW: usize = 0;
const SORT: usize = 1;
const FILTER: usize = 2;
const NEW: usize = 3;
/// Artist covers fetched at once (Windows' `streamCache` asks 3 at a time).
const THUMBS: usize = 3;
/// Marks a Discography being asked for in `Library::asking` (never a release id or key).
const DISCOGRAPHY: &str = "\0discography ";
/// Look-ups running at once: a name-only row's or an album song's search is a run of
/// yt-dlp each; the addresses come one at a time from the one helper (`web::held`).
const AHEAD: usize = 3;

/// The strip's hold on the box: its state and its own kinds of message stay in here.
pub(crate) struct Music(Library);

impl Music {
    pub(crate) fn new() -> (Self, Task<crate::Message>) {
        let (library, task) = Library::new();
        (Self(library), task.map(lift))
    }

    pub(crate) fn update(&mut self, Msg(message): Msg) -> Task<crate::Message> {
        self.0.update(message).map(lift)
    }

    /// The box's surface, while it shows.
    pub(crate) fn shows(&self, id: window::Id) -> bool {
        self.0.top.as_ref().is_some_and(|t| t.id == id)
    }

    /// The drawer is up and staying (not closing).
    pub(crate) fn open(&self) -> bool {
        self.0.top.as_ref().is_some_and(|t| t.open(self.0.hold()))
    }

    /// The screen the box shows on (none: niri's active one).
    pub(crate) fn screen(&self) -> Option<&str> {
        self.0.top.as_ref().and_then(|t| t.output.as_deref())
    }

    /// The drawer on a screen `screen` big: `pages` lays the panels out round this box's
    /// page (the strip's).
    pub(crate) fn view<'a>(&'a self, id: window::Id, screen: iced::Size, pages: impl FnOnce(Element<'a, crate::Message>) -> Element<'a, crate::Message>) -> Element<'a, crate::Message> {
        let l = &self.0;
        let Some(top) = l.top.as_ref().filter(|t| t.id == id) else { return space().into() };
        let over = Element::from(measured(l.over(Surface::Drawer), |at| Message::Room(Surface::Drawer, at))).map(lift);
        drawer::drawer(pages(l.page().map(lift)), top.open(l.hold()), screen, l.colours, |e| lift(Message::Drawer(e))).over(over).into()
    }

    /// The big window's surface, while it shows.
    pub(crate) fn shows_window(&self, id: window::Id) -> bool {
        self.0.big == Some(id)
    }

    /// The big window's name in its title strip (his pick: "Music").
    pub(crate) fn title(&self, id: window::Id) -> Option<String> {
        self.shows_window(id).then(|| "Music".into())
    }

    pub(crate) fn window_view(&self) -> Element<'_, crate::Message> {
        self.0.window_view().map(lift)
    }

    pub(crate) fn subscription(&self) -> Subscription<crate::Message> {
        self.0.subscription().map(lift)
    }
}

/// A message to the box, as the strip holds it.
#[derive(Debug, Clone)]
pub(crate) struct Msg(Message);

impl Msg {
    /// The panel pill or the shortcut.
    pub(crate) fn call(call: bus::Call) -> Self {
        Self(Message::Bus(call))
    }

    /// The drawer slid off the Music panel.
    pub(crate) fn away() -> Self {
        Self(Message::Away)
    }

    /// mp-theme wrote new colours (the strip hears its signal).
    pub(crate) fn colours() -> Self {
        Self(Message::Colours)
    }

    /// The screen whose music button the pointer is on now, if any.
    pub(crate) fn button(screen: Option<String>) -> Self {
        Self(Message::Button(screen))
    }

    /// Another bar button's menu grows: the box shuts (one menu at a time).
    pub(crate) fn shut() -> Self {
        Self(Message::Shut)
    }
}

/// The box's messages as the strip's: the runtime acts only on the program's own
/// message, so the layer asks the box makes become the strip's; the rest come back here.
fn lift(message: Message) -> crate::Message {
    match message {
        Message::NewLayerShell { settings, id } => crate::Message::NewLayerShell { settings, id },
        Message::LayoutChange { id, anchor, size } => crate::Message::LayoutChange { id, anchor, size },
        Message::KeyboardInteractivityChange { id, keyboard_interactivity } => crate::Message::KeyboardInteractivityChange { id, keyboard_interactivity },
        Message::SetInputRegion { id, callback } => crate::Message::SetInputRegion { id, callback },
        Message::NewBaseWindow { settings, id } => crate::Message::NewBaseWindow { settings, id },
        message => crate::Message::Music(Msg(message)),
    }
}

/// The box's surface while it shows, and the big window's: the strip's other surfaces'
/// clicks, keys and pointer moves are not music's. The surface the pointer moved on
/// last: a menu opens on it (a click there opened it).
static OPEN: Mutex<Option<window::Id>> = Mutex::new(None);
static BIG: Mutex<Option<window::Id>> = Mutex::new(None);
static HERE: Mutex<Surface> = Mutex::new(Surface::Drawer);

/// Which of music's surfaces `id` is.
fn surface_of(id: window::Id) -> Option<Surface> {
    if *OPEN.lock().unwrap() == Some(id) {
        Some(Surface::Drawer)
    } else if *BIG.lock().unwrap() == Some(id) {
        Some(Surface::Window)
    } else {
        None
    }
}

fn here() -> Surface {
    *HERE.lock().unwrap()
}

/// The surface's room: the pages (`main_page::H` tall) over the room
/// for their menus (a song's with your playlists outruns the page), which fit the
/// surface (his call, chat 57; the top area's 50 off it since it went, 2026-11-06).
const BODY_HEIGHT: f32 = 720.0;

/// The open box: its surface, why it is open (the shell's top bar's rules, Windows'
/// `useHoverIntent`), and the surface's state as last sent.
struct Top {
    id: window::Id,
    /// Opened by the shortcut: it stays until the shortcut or Esc, or until the
    /// pointer, once it came in, leaves (Windows' shortcut-to-hover handover).
    key: bool,
    entered: bool,
    over: bool,
    /// Its screen (none: niri's active one, the pointer's), and the pointer on that
    /// screen's music button: open, holding the keys (Caelestia Menus step 2, his pick 1,
    /// as the bar's menus open; until then the whole bar held it, his asks 2026-11-12).
    output: Option<String>,
    button: bool,
    /// Closed by the shortcut, Esc, a click outside while you type, or another bar
    /// button's menu: till the pointer next comes onto the music button.
    shut: bool,
    /// The keyboard held; the surface spanning the screen (while you type, so a click
    /// outside the box is heard); the whole surface taking the pointer (typing or a
    /// menu); the box's part of the surface.
    exclusive: bool,
    full: bool,
    whole: bool,
    hit: Option<Rectangle>,
    /// Not laid out yet: the lists' spots go back on its first layout.
    fresh: bool,
}

impl Top {
    /// Open while the pointer is on the box or the music button, or, opened by the
    /// shortcut or a click, till the pointer has come in and left; at once shut otherwise
    /// (Caelestia's, no grace since step 2). `hold`: you are typing in it, a menu shows,
    /// or the desktop's Open window is up.
    fn open(&self, hold: bool) -> bool {
        !self.shut && ((self.key && !self.entered) || self.over || self.button || hold)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Added,
    Artist,
    Year,
    Title,
    /// Your own order (his pick, chat 37): hold a tile and drag it; one order holds
    /// albums and playlists both; no direction (Windows').
    Custom,
}

impl Sort {
    const ALL: [Sort; 5] = [Sort::Added, Sort::Artist, Sort::Year, Sort::Title, Sort::Custom];

    fn label(self) -> &'static str {
        match self {
            Sort::Added => "Date Added",
            Sort::Artist => "Artist",
            Sort::Year => "Year",
            Sort::Title => "Title",
            Sort::Custom => "Custom",
        }
    }

    /// Windows' `defaultDir`: newest and latest first, names A to Z.
    fn descending(self) -> bool {
        matches!(self, Sort::Added | Sort::Year)
    }

    fn order(self, a: &Album, b: &Album) -> std::cmp::Ordering {
        match self {
            Sort::Added => a.added.cmp(&b.added),
            Sort::Artist => a.artist.to_lowercase().cmp(&b.artist.to_lowercase()),
            Sort::Year => a.year.cmp(&b.year),
            Sort::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            Sort::Custom => std::cmp::Ordering::Equal,
        }
    }

    /// Two tiles: albums by the sort; a playlist by when it was made or its name
    /// (only those two sorts put playlists among the albums).
    fn compare(self, a: &Tile, b: &Tile) -> std::cmp::Ordering {
        match (a, b) {
            (Tile::Album(x), Tile::Album(y)) => self.order(x, y),
            _ if self == Sort::Added => a.added().cmp(&b.added()),
            _ => a.name().to_lowercase().cmp(&b.name().to_lowercase()),
        }
    }
}

/// What the wall shows (his pick, Windows' `VIEW_OPTIONS`); Both at each open.
#[derive(Debug, Clone, Copy, PartialEq)]
enum View {
    Albums,
    Playlists,
    Both,
}

impl View {
    const ALL: [View; 3] = [View::Albums, View::Playlists, View::Both];

    fn label(self) -> &'static str {
        match self {
            View::Albums => "Albums",
            View::Playlists => "Playlists",
            View::Both => "Both",
        }
    }
}

/// A tile on the wall.
enum Tile<'a> {
    Downloaded,
    Album(&'a Album),
    Playlist(&'a Playlist),
}

impl Tile<'_> {
    fn added(&self) -> SystemTime {
        match self {
            Tile::Downloaded => SystemTime::UNIX_EPOCH,
            Tile::Album(a) => a.added,
            Tile::Playlist(p) => p.added,
        }
    }

    fn name(&self) -> &str {
        match self {
            Tile::Downloaded => playlist::NAME,
            Tile::Album(a) => &a.title,
            Tile::Playlist(p) => &p.name,
        }
    }

    /// Its key in the Custom order and for its hover: an album's folder key, '/' + a
    /// playlist's name.
    fn key(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Tile::Downloaded => playlist::NAME.into(),
            Tile::Album(a) => a.key.as_str().into(),
            Tile::Playlist(p) => playlist::tile_key(&p.name).into(),
        }
    }
}

/// What is held to drag (piece C): a row of the open playlist, or a tile on the
/// wall (Custom).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Row(usize),
    Tile,
}

/// Where the box is, a step the mouse's Back and Forward walk: the main page's record
/// and tab, the left page's list, the page shown.
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    place: Place,
    aside: Place,
    left: bool,
    tab: page::Tab,
}

/// A surface's own lists (the big box's, the wall, the search's, an artist's).
pub(crate) fn lists(s: Surface) -> [Id; 4] {
    match s {
        Surface::Drawer => [box_scroll(s), Id::new("music-wall"), Id::new("music-found"), Id::new("music-artist")],
        Surface::Window => [box_scroll(s), Id::new("window-wall"), Id::new("window-found"), Id::new("window-artist")],
    }
}

/// Reads where each of the box's lists is scrolled, off the live surface as it shuts;
/// the next open scrolls them back there (`drawer_event`).
struct Spots(Vec<(Id, Vector)>);

impl iced::advanced::widget::Operation<Vec<(Id, Vector)>> for Spots {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Vec<(Id, Vector)>>)) {
        operate(self);
    }

    fn scrollable(&mut self, id: Option<&Id>, _: Rectangle, _: Rectangle, at: Vector, _: &mut dyn iced::advanced::widget::operation::Scrollable) {
        if let Some(id) = id.filter(|id| lists(Surface::Drawer).contains(id)) {
            self.0.push((id.clone(), at));
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Vec<(Id, Vector)>> {
        iced::advanced::widget::operation::Outcome::Some(self.0.clone())
    }
}

/// Which search box has the keys.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Field {
    /// The wall's: filters your albums as you type.
    Wall,
    /// The top bar's: searches the internet as you type (`search.rs`).
    Web,
}

/// What a page shows: the main page a record, the left page the wall (`Home`) or an
/// artist's albums.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    /// On the main page, nothing picked; on the left page, the wall.
    Home,
    /// An album's page, yours or one off the internet (`Library.web`).
    Album(String),
    /// An artist's albums and EPs: id, name.
    Artist(String, String),
    /// Downloaded Songs.
    Downloaded,
    /// One of your playlists, by name.
    Playlist(String),
}

/// An answer on its way.
pub enum Found<T> {
    Loading,
    Failed,
    Got(Vec<T>),
}

impl<T> From<Option<Vec<T>>> for Found<T> {
    fn from(answer: Option<Vec<T>>) -> Self {
        answer.map_or(Found::Failed, Found::Got)
    }
}

/// The search's three lists.
pub struct Results {
    pub albums: Found<Group>,
    pub artists: Found<Artist>,
    pub songs: Found<Video>,
}

pub struct ArtistPage {
    pub id: String,
    pub groups: Found<Group>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Menu {
    View,
    Sort,
    Filter,
    New,
    /// A song's right-click (Windows' `useSongMenu`): Send to Queue, Remove from
    /// Playlist on a playlist's own row, then Save to Playlist's rows; at the pointer.
    Song,
    /// The main page's cover's right-click: the shown record's own actions, at the pointer.
    Cover,
    /// Save to Playlist's rows alone, under the album bar's cell (the rows' plus went
    /// for the right-click menu, his call chat 58).
    Save(usize),
}

/// The shown record's cover, cut for the main page; none if it couldn't be read.
struct Art {
    key: String,
    picture: Option<image::Handle>,
    /// The playing song's, for the small box's cookie (`cookie::cut`).
    cookie: Option<std::sync::Arc<tiny_skia::Pixmap>>,
}

struct Pictures {
    /// The search box's glass, `ink` (plain and while typing).
    search: Pair,
    /// Albums, Playlists, Both.
    view: [Pair; 3],
    sort: [Pair; 5],
    down: Pair,
    up: Pair,
    /// No filter picked.
    all: Pair,
    /// Downloaded, Not Downloaded.
    files: [Pair; 2],
    /// New Playlist, Import Playlist.
    new: Pair,
    /// The box's button to the big window (Music Window plan step 2).
    window: Pair,
    /// The small box's button to the wall (his ask 2026-11-21, at the pill's top).
    albums: Pair,
    import: Pair,
    /// A song menu's Send to Queue and Remove from Playlist.
    queue: Pair,
    unlist: Pair,
    check: Pair,
    /// A song menu's Save to / Remove from Saved Tracks row.
    heart_row: Pair,
    play: image::Handle,
    /// Downloaded Songs' face, Saved Tracks'.
    youtube: image::Handle,
    heart: image::Handle,
    /// The cover menu's rows: Download, Uninstall, Choose Picture.
    download_row: Pair,
    trash_row: Pair,
    image_row: Pair,
    player: main_page::Player,
}

impl Pictures {
    fn new(c: &Colours) -> Self {
        let mark = |svg: &[u8]| Pair::new(svg, ICON, c.ink, c.ink);
        Self {
            search: Pair::new(pic!("bx-search", "tb-search"), ICON, c.ink, c.ink),
            view: [mark(pic!("bx-music", "tb-music")), mark(pic!("bx-file-detail", "tb-file-description")), mark(pic!("bx-grid", "tb-layout-grid"))],
            new: mark(pic!("bx-plus-big", "tb-plus")),
            window: mark(pic!("bx-window", "tb-app-window")),
            albums: mark(pic!("bx-grid", "tb-layout-grid")),
            import: mark(pic!("bx-list-plus", "tb-playlist-add")),
            sort: [
                mark(pic!("bx-calendar", "tb-calendar")),
                mark(pic!("bx-microphone", "tb-microphone")),
                mark(pic!("bx-tag", "tb-tag")),
                mark(pic!("bx-font-family", "tb-typography")),
                mark(pic!("bx-arrow-down-a-z", "tb-sort-ascending-letters")),
            ],
            down: Pair::new(pic!("bx-arrow-down", "tb-arrow-down"), ICON_SM, c.ink, c.ink),
            up: Pair::new(pic!("bx-arrow-up", "tb-arrow-up"), ICON_SM, c.ink, c.ink),
            all: mark(pic!("bx-layers", "tb-stack-2")),
            files: [mark(pic!("bx-arrow-to-bottom", "tb-arrow-bar-to-down")), mark(pic!("bx-globe", "tb-world"))],
            check: Pair::new(pic!("bx-check", "tb-check"), ICON, c.ink, c.ink),
            queue: Pair::new(pic!("bx-paper-plane", "tb-send"), ICON, c.ink, c.ink),
            unlist: Pair::new(pic!("bx-minus", "tb-minus"), ICON, c.ink, c.ink),
            heart_row: Pair::new(pic!("bx-heart", "tb-heart"), ICON, c.ink, c.ink),
            play: mp_ui::icon::svg(pic!("bx-play", "tb-player-play-filled"), ICON, c.on_accent),
            youtube: mp_ui::icon::svg(pic!("bx-youtube", "tb-brand-youtube"), ICON_LG, c.ink),
            heart: mp_ui::icon::svg(pic!("bx-heart", "tb-heart"), ICON_LG, c.ink),
            download_row: Pair::new(pic!("bx-arrow-big-down", "tb-arrow-big-down"), ICON, c.ink, c.ink),
            trash_row: Pair::new(pic!("bx-trash", "tb-trash"), ICON, c.ink, c.ink),
            image_row: Pair::new(pic!("bx-image", "tb-photo"), ICON, c.ink, c.ink),
            player: main_page::Player::new(c),
        }
    }
}

struct Library {
    colours: Colours,
    pictures: Pictures,
    albums: Vec<Album>,
    /// Covers by album key, cut at `side`.
    covers: HashMap<String, image::Handle>,
    /// The covers' side on the wall and an artist's page (`grid`), set once.
    side: f32,
    /// The open box, while it shows.
    top: Option<Top>,
    /// The screen whose music button the pointer is on (`Message::Button`).
    button: Option<String>,
    /// The wall's search words, and the internet's; the wall's as drawn in its bar,
    /// turned (`wall_words`).
    query: String,
    web_query: String,
    typing: Option<Field>,
    words_pic: Option<(image::Handle, iced::Size, (bool, String, f32))>,
    /// The wall bar's length as laid out.
    wall_bar: f32,
    view: View,
    sort: Sort,
    descending: bool,
    /// Some(true) = downloaded only, Some(false) = not downloaded only.
    files: Option<bool>,
    open: Option<Menu>,
    /// Where each surface's parts sit, read off its live layout (`Surface as usize`).
    geo: [Geo; 2],
    /// The surface the open menu, your typing and a playlist's name being typed are on.
    at: Surface,
    /// The big window while it shows, not laid out yet (its lists' spots go back on its
    /// first layout), and its lists' spots as last scrolled: niri's close takes it at
    /// once, with no last look (Music Window plan step 2).
    big: Option<window::Id>,
    big_fresh: bool,
    big_spots: Vec<(Id, Vector)>,
    hovered: Option<String>,
    /// The record the main page shows (Album, Playlist, Downloaded; Home = none), and
    /// what the left page shows (Home = the wall, Artist); `left`: the left
    /// page is shown; the steps the mouse's Back and Forward walk (his ask 2026-11-12:
    /// a browser's, every page and tab, kept while the strip runs).
    place: Place,
    aside: Place,
    left: bool,
    back: Vec<Spot>,
    ahead: Vec<Spot>,
    /// The box's lists' scroll spots as it last shut, put back as it opens.
    spots: Vec<(Id, Vector)>,
    /// Songs' words by `words::key`, fetched while the box is open.
    words: HashMap<String, words::Words>,
    /// Albums opened off the internet, by key (`Artist/Title`, as a folder).
    web: HashMap<String, Album>,
    /// The Search page's lists; searches made (each change of the words: an answer
    /// older than the list shown is dropped, Windows' `reqId`) and the asks for them.
    results: Results,
    asked: u64,
    asks: search::Asks,
    artist: Option<ArtistPage>,
    /// The open album's artist's other records (the Discography tab, asked for when
    /// it is picked).
    discography: Option<ArtistPage>,
    /// Artist covers by release group, cut as the wall's, the shown artist's only; the
    /// ones still to fetch, the next on top, and how many are on their way.
    thumbs: HashMap<String, image::Handle>,
    thumb_queue: Vec<String>,
    thumbs_busy: usize,
    page_pictures: page::Pictures,
    /// The album page's tab.
    tab: page::Tab,
    /// Artists' photos, cut round, by MusicBrainz id; none = asked, and it has none.
    photos: HashMap<String, Option<image::Handle>>,
    /// Songs' Spotify plays by MusicBrainz recording.
    world: HashMap<String, u64>,
    /// Song lists by release id (by album key for an album with none).
    releases: HashMap<String, Release>,
    /// Release ids being asked for, and internet albums (by key) whose release is
    /// being picked.
    asking: HashSet<String>,
    /// Internet albums (by key) whose cover is on its way.
    covering: HashSet<String>,
    art: Option<Art>,
    /// A cover is being cut; another waits until it is done.
    art_busy: bool,
    /// The playing song's picture, cut for the playing box, and whether one is being cut.
    song_art: Option<Art>,
    song_art_busy: bool,
    /// The volume the speaker goes back to (the playing bar's, Spotify's mute).
    unmuted: f64,
    /// How far the big box's list is scrolled.
    scrolled: f32,
    /// The open album's plays a song, by place.
    plays: HashMap<(u32, u32), u32>,
    now: Now,
    /// Albums and playlists (a playlist's tile key) waiting to download, the next
    /// first (one at a time, his pick), the one downloading, and those whose last
    /// download got no song.
    queue: VecDeque<String>,
    loading: Option<Fetch>,
    failed: HashSet<String>,
    /// `sources` (song key, link), read again after each write.
    links: Vec<(String, String)>,
    /// Songs' addresses as the player takes them, by key: memory only, never on disk
    /// (his pick); the songs waiting to be looked up, the next first; those on their
    /// way; those no upload was found for, or whose link found nothing (not asked again
    /// while the strip runs).
    addresses: HashMap<String, String>,
    looks: VecDeque<Look>,
    looking: HashSet<String>,
    /// A run of `find_rows` is out (a playlist's name-only rows, for their pictures).
    finding: bool,
    unfound: HashMap<String, Instant>,
    /// A play waiting for its first song's address (songs, start).
    pending: Option<(Vec<String>, usize)>,
    /// YouTube songs downloading on their own, and those on this PC, by id.
    singles: HashSet<String>,
    have: HashSet<String>,
    /// Downloaded Songs, newest first, and finished listens by song key (read on its
    /// page).
    downloaded: Vec<library::Song>,
    song_plays: HashMap<String, u32>,
    /// Your playlists, by name; the faces asked for (by tile key).
    playlists: Vec<Playlist>,
    facing: HashSet<String>,
    /// The open playlist's name being typed, and whether its box has had the keys
    /// yet (a click off it then leaves it).
    naming: Option<String>,
    naming_seen: bool,
    /// An Open window is up (a picture, an import); for an import the box slid away
    /// and comes back when it shuts (his ask 2026-11-12).
    picking: bool,
    importing: bool,
    /// The songs the open song menu acts on, and where it opened (the pointer, from the
    /// content's top left: the surface may grow while it shows).
    target: Option<Target>,
    menu_at: Point,
    /// The record the cover menu acts on: the main page's, or a wall tile's.
    menu_on: Place,
    /// Songs sent to the queue not handed over yet: from a name-only row on, waiting
    /// for its link.
    sending: VecDeque<String>,
    /// The wall's Custom order (tile keys, `order`), and what is held to drag.
    custom: Vec<String>,
    held: Option<Held>,
    /// The playlist page's rows built so far (50 at a time as it scrolls, piece D).
    built: usize,
    /// Playlist rows' YouTube pictures, cut small, by video id; none = on its way, or
    /// none came (asked once a strip run).
    row_pics: HashMap<String, Option<image::Handle>>,
    stats: stats::Stats,
}

/// A song not on this PC whose address is looked up: its key, its link when
/// `sources` has one, else its album's artist and its details to find one by.
struct Look {
    key: String,
    link: Option<String>,
    find: Option<(String, release::Track)>,
}

/// An album or a playlist (its tile key) downloading: its songs to fetch, those
/// done, those that came.
pub struct Fetch {
    pub key: String,
    pub total: usize,
    pub done: usize,
    pub got: usize,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    /// The shortcut over the session bus, or a page button on the top bar.
    Bus(bus::Call),
    /// The strip slid the drawer to another panel: menus and the keys let go.
    Away,
    /// The screen whose music button the pointer is on, if any: the box opens there and
    /// holds the keys while it is (Caelestia Menus step 2, his pick 1).
    Button(Option<String>),
    /// Another bar button's menu grows: the box shuts, as by Esc.
    Shut,
    /// The box: the pointer on it, its part of the surface, shut.
    Drawer(drawer::Event),
    /// A surface's parts laid out: a wall bar's cell, its content, an album bar's cell,
    /// its menus' room.
    Cell(Surface, usize, Rectangle),
    Window(Surface, Rectangle),
    Covers(Vec<(String, image::Handle)>),
    Bar(usize),
    Query(Field, String),
    /// Any left click anywhere on a surface (whether a widget took it), and whether a
    /// search box has the keys after it.
    Pressed(Surface, bool),
    /// The wall's glass: its box opens over the bar; the bar laid out.
    OpenSearch(Surface),
    WallBar(Rectangle),
    Focused(Field, Surface, bool),
    Escape(Surface),
    /// The big window: Super+M or the box's button opens, raises or closes it; niri
    /// closed a surface; a window list scrolled.
    BigWindow,
    Gone(window::Id),
    Spot(Id, Vector),
    /// Typing in the internet's box paused on search n.
    Paused(u64),
    Albums(u64, Option<Vec<Group>>),
    Artists(u64, Option<Vec<Artist>>),
    Songs(u64, Option<Vec<Video>>),
    Group(Group),
    Artist(Artist),
    Groups(String, Option<Vec<Group>>),
    Thumb(String, Option<image::Handle>),
    /// The album page's tab picked; the Discography tab's list; an artist's photo; the
    /// open album's Spotify plays.
    Tab(page::Tab),
    Discography(String, Option<Vec<Group>>),
    Photo(String, Option<image::Handle>),
    World(Vec<(String, u64)>),
    /// An internet album's release, and its songs.
    Picked(String, Option<(String, Option<Release>)>),
    Cover(String, Option<PathBuf>),
    /// The cover menu's rows (the main page's cover or a wall tile's), each on its
    /// record: an album's key, a playlist's name.
    Add(String),
    /// The mouse's back and forward buttons; the box's lists' scroll spots, read as
    /// it shut.
    Back,
    Forward,
    Spots(Vec<(Id, Vector)>),
    Sort(Sort),
    Files(bool),
    Close,
    Hover(String, bool),
    Select(String),
    Play(String),
    Art(String, Option<image::Handle>),
    /// The playing song's picture: cut for the big window's playing bar, and for the
    /// small box's cookie.
    SongArt(String, Option<(image::Handle, Option<std::sync::Arc<tiny_skia::Pixmap>>)>),
    Fetched(String, Option<Release>),
    PageCell(Surface, usize, Rectangle),
    /// The page scrolled: on which surface, how far, and whether the end of its rows
    /// nears the bottom.
    Scrolled(Surface, Vector, bool),
    PlayAlbum,
    /// The Download button: download or repair.
    Download(String),
    /// The trash can: the songs to the bin.
    Uninstall(String),
    /// The minus, once no songs are on this PC: Remove from Library.
    Remove(String),
    /// A song of the album or playlist downloading.
    Got(download::Event),
    Song(usize),
    /// A song's look-up: the link found for it (none when `sources` had one), and its
    /// address.
    Address(String, (Option<String>, Option<String>)),
    /// A run of `find_rows` is back: each name-only row's stand-in and the link found
    /// for it; empty when the run failed.
    Found(Vec<(String, Option<String>)>),
    /// A YouTube song's row, and its download arrow; the arrow's download done.
    Tube(Video),
    Single(Video),
    Downloaded(String, Option<String>),
    /// A playlist (`None` = Downloaded Songs): its page, Play Playlist (and its
    /// tile's play); a song's row on the page shown.
    Playlist(Option<String>),
    PlayPlaylist(Option<String>),
    PlaylistSong(usize),
    View(View),
    NewPlaylist,
    /// The open playlist's name clicked; typed; Enter; its box has the keys or not.
    Name,
    Naming(String),
    Rename,
    NameFocused(Surface, bool),
    /// Your own picture: the Open window, and the file picked in it.
    Picture(String),
    Pictured(String, Option<PathBuf>),
    DeletePlaylist(String),
    /// Import Playlist: the Open window, and the file picked in it.
    Import,
    Imported(Option<PathBuf>),
    /// The open playlist's download part: Download, then Uninstall once all are in.
    DownloadPlaylist(String),
    UninstallPlaylist(String),
    /// A song row's right-click; Save to Playlist's rows (an album bar's cell).
    SongMenu(Target),
    SaveMenu(Target, usize),
    /// In a song menu: one of your playlists (in, or out when it holds them), New
    /// Playlist with them, Remove from Playlist (the open playlist's row).
    Save(String),
    SaveNew,
    /// A song menu's first row: into Saved Tracks, or out when it holds them.
    Heart,
    Unlist(usize),
    /// Send to Queue: after what plays.
    Send(Target),
    /// Held to drag (piece C); a tile let go (shown places: from, to); a row of the
    /// open playlist let go.
    Lift(Held),
    MoveTile(usize, usize),
    MoveRow(usize, usize),
    Now(Now),
    Colours,
    /// The main page: a player bar button; the wheel over its media box or the playing
    /// bar, the volume line and the speaker (the volume); its cover clicked (to the left
    /// page) or right-clicked, or a wall tile right-clicked (the record's place); the
    /// room menus have; a song's words; playlist rows' pictures.
    Player(usize),
    Wheel(mouse::ScrollDelta),
    Volume(f64),
    Mute,
    ToWall,
    CoverMenu(Place),
    Room(Surface, Rectangle),
    Words(String, words::Words),
    RowPics(Vec<(String, Option<image::Handle>)>),
}

/// A record's place from its tile key (`Tile::key`): an album's folder key, '/' + a
/// playlist's name, Downloaded Songs' name.
fn place_of(key: &str) -> Place {
    match key.strip_prefix('/') {
        _ if key == playlist::NAME => Place::Downloaded,
        Some(name) => Place::Playlist(name.into()),
        None => Place::Album(key.into()),
    }
}

fn field_id(f: Field, s: Surface) -> Id {
    Id::new(match (f, s) {
        (Field::Wall, Surface::Drawer) => "search",
        (Field::Web, Surface::Drawer) => "web",
        (Field::Wall, Surface::Window) => "window-search",
        (Field::Web, Surface::Window) => "window-web",
    })
}

/// The main page's big box's list.
fn box_scroll(s: Surface) -> Id {
    Id::new(if s == Surface::Drawer { "box" } else { "window-box" })
}

/// Both surfaces' big lists back to their tops.
fn snap_both() -> Task<Message> {
    Task::batch([Surface::Drawer, Surface::Window].map(|s| operation::snap_to(box_scroll(s), scrollable::RelativeOffset::START)))
}

impl Library {
    /// The window, and a cover fetched for each album that came without one (a
    /// fetch at Add can fail: the archive's server took 5-10 s a cover, chat 33).
    fn new() -> (Self, Task<Message>) {
        let colours = colours::load();
        let links = library::links();
        let (shown, shown_tab) = library::shown();
        let mut library = Self {
            pictures: Pictures::new(&colours),
            page_pictures: page::Pictures::new(&colours),
            releases: HashMap::new(),
            asking: HashSet::new(),
            covering: HashSet::new(),
            place: Some(&shown).filter(|k| !k.is_empty()).map_or(Place::Home, |k| place_of(k)),
            aside: Place::Home,
            left: false,
            back: Vec::new(),
            ahead: Vec::new(),
            spots: Vec::new(),
            words: HashMap::new(),
            stats: stats::Stats::default(),
            web: HashMap::new(),
            results: Results::loading(),
            asked: 0,
            asks: search::Asks::default(),
            artist: None,
            discography: None,
            thumbs: HashMap::new(),
            thumb_queue: Vec::new(),
            thumbs_busy: 0,
            tab: page::Tab::ALL.into_iter().find(|t| format!("{t:?}") == shown_tab).unwrap_or(page::Tab::Tracks),
            photos: HashMap::new(),
            world: HashMap::new(),
            art: None,
            art_busy: false,
            song_art: None,
            song_art_busy: false,
            unmuted: 1.0,
            scrolled: 0.0,
            plays: HashMap::new(),
            now: Now::default(),
            queue: VecDeque::new(),
            loading: None,
            failed: HashSet::new(),
            playlists: library::playlists(&links),
            facing: HashSet::new(),
            naming: None,
            naming_seen: false,
            picking: false,
            importing: false,
            target: None,
            menu_at: Point::ORIGIN,
            menu_on: Place::Home,
            sending: VecDeque::new(),
            custom: library::order(),
            held: None,
            built: playlist::ROWS,
            row_pics: HashMap::new(),
            links,
            addresses: HashMap::new(),
            looks: VecDeque::new(),
            looking: HashSet::new(),
            finding: false,
            unfound: HashMap::new(),
            pending: None,
            singles: HashSet::new(),
            have: HashSet::new(),
            downloaded: library::downloaded(),
            song_plays: HashMap::new(),
            colours,
            albums: library::read(),
            covers: HashMap::new(),
            side: wall().1,
            top: None,
            button: None,
            query: String::new(),
            web_query: String::new(),
            typing: None,
            words_pic: None,
            wall_bar: 0.0,
            view: View::Both,
            sort: Sort::Added,
            descending: Sort::Added.descending(),
            files: None,
            open: None,
            geo: Default::default(),
            at: Surface::Drawer,
            big: None,
            big_fresh: false,
            big_spots: Vec::new(),
            hovered: None,
        };
        let bare: Vec<(String, String)> = library.albums.iter().filter(|a| a.cover.is_none() && !a.group.is_empty()).map(|a| (a.key.clone(), a.group.clone())).collect();
        let tasks = bare.into_iter().filter(|(key, _)| library.covering.insert(key.clone())).map(|(key, group)| off(move || web::cover(&group, 1200), move |path| Message::Cover(key.clone(), path.flatten())));
        let mut tasks: Vec<Task<Message>> = tasks.collect();
        let wanted: Vec<_> = library.albums.iter().filter_map(|a| Some((a.key.clone(), a.cover.clone()?))).collect();
        let side = library.side;
        tasks.push(off(move || read_covers(wanted, side as u32), |c| Message::Covers(c.unwrap_or_default())));
        tasks.push(library.faces());
        (library, Task::batch(tasks))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // Any move to another page or tab is a step, but the box's opening and the
        // walk itself; a step to a record since gone (renamed, deleted) is none.
        let walk = !matches!(message, Message::Bus(_) | Message::Button(_) | Message::Back | Message::Forward);
        // A menu opens on the surface the click that opened it was on.
        if matches!(message, Message::Bar(_) | Message::CoverMenu(_) | Message::SongMenu(_) | Message::SaveMenu(..) | Message::Name) {
            self.at = here();
        }
        let before = self.spot();
        let task = self.handle(message);
        if walk && self.spot() != before && self.still_there(&before) {
            self.back.push(before);
            self.ahead.clear();
        }
        self.mend_tab();
        self.turn_words();
        Task::batch([task, self.settle()])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Bus(call) => return self.call(call),
            // As Esc short of shutting the box: nothing of Music's holds the drawer, nor
            // sits over the panel it slid to.
            Message::Button(screen) => {
                let came = screen.is_some() && screen != self.button;
                self.button = screen.clone();
                let Some(output) = screen else {
                    if let Some(t) = &mut self.top {
                        t.button = false;
                    }
                    return Task::none();
                };
                match &mut self.top {
                    // Resting on the music button opens the box under it, on Music.
                    None => return Task::batch([self.open_top(Some(output), false), self.open_on()]),
                    // Another screen's: the box goes from the one it was on.
                    Some(t) if t.output.as_ref().is_some_and(|o| *o != output) => {
                        return self.drop_top().chain(Task::batch([self.open_top(Some(output), false), self.open_on()]));
                    }
                    Some(t) => {
                        t.button = true;
                        // Shut by Esc or another menu: open again once the pointer comes back.
                        t.shut &= !came;
                    }
                }
            }
            Message::Shut => {
                if let Some(t) = &mut self.top {
                    t.shut = true;
                }
            }
            Message::Away if self.at == Surface::Window => {}
            Message::Away => {
                (self.open, self.naming) = (None, None);
                let unfocus = iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus());
                return unfocus.chain(self.ask_focus());
            }
            Message::Drawer(event) => return self.drawer_event(event),
            Message::Cell(s, i, at) => self.geo[s as usize].cells[i] = at,
            Message::Window(s, at) => {
                self.geo[s as usize].window = at;
                // The big window's first layout: its lists back where they were.
                if s == Surface::Window && std::mem::take(&mut self.big_fresh) {
                    return Task::batch(self.big_spots.iter().map(|(id, at)| operation::scroll_to(id.clone(), scrollable::AbsoluteOffset { x: Some(at.x), y: Some(at.y) })));
                }
            }
            Message::WallBar(at) => self.wall_bar = at.height,
            Message::OpenSearch(s) => {
                let id = field_id(Field::Wall, s);
                return operation::focus(id.clone()).chain(operation::is_focused(id).map(move |on| Message::Focused(Field::Wall, s, on)));
            }
            // The box's button: the box slides away (his pick) as the window comes.
            Message::BigWindow => {
                if let Some(t) = &mut self.top {
                    t.shut = true;
                }
                return self.big_window();
            }
            Message::Gone(id) if self.big == Some(id) => self.window_gone(),
            Message::Gone(_) => {}
            Message::Spot(id, at) => self.keep_spot(id, at),
            Message::Covers(covers) => {
                self.covers.extend(covers);
                // A playlist's first song's picture may have just come.
                return Task::batch([self.cut_art(), self.cut_song_art()]);
            }
            Message::Bar(i) => self.open = Some([Menu::View, Menu::Sort, Menu::Filter, Menu::New][i]),
            Message::PageCell(s, i, at) => self.geo[s as usize].page_cells[i] = at,
            Message::Room(s, at) => self.geo[s as usize].room = at,
            Message::Player(i) => self.press_player(i),
            Message::Wheel(delta) => self.wheel(delta),
            Message::Volume(v) => self.set_volume(v),
            Message::Mute => self.mute(),
            Message::ToWall => {
                self.left = true;
                self.open = None;
            }
            // A record with no rows (Downloaded Songs) opens nothing.
            Message::CoverMenu(place) => {
                if !self.cover_items(self.shown_of(&place)).is_empty() {
                    self.menu_at = drop::pointer() - self.origin();
                    (self.menu_on, self.open) = (place, Some(Menu::Cover));
                }
            }
            Message::Words(key, words) => _ = self.words.insert(key, words),
            Message::RowPics(pics) => self.row_pics.extend(pics),
            Message::Scrolled(s, at, end) => {
                self.scrolled = at.y;
                if s == Surface::Window {
                    self.keep_spot(box_scroll(s), at);
                }
                if end {
                    self.more_rows();
                    return self.want_row_pics();
                }
            }
            Message::Art(key, picture) => {
                self.art_busy = false;
                self.art = Some(Art { key, picture, cookie: None });
                // The page may have moved on meanwhile.
                return self.cut_art();
            }
            Message::SongArt(key, picture) => {
                self.song_art_busy = false;
                let (picture, cookie) = picture.map_or((None, None), |(p, c)| (Some(p), c));
                self.song_art = Some(Art { key, picture, cookie });
                // The song may have moved on meanwhile.
                return self.cut_song_art();
            }
            Message::Fetched(id, found) => {
                self.asking.remove(&id);
                match found {
                    Some(r) => _ = self.releases.insert(id.clone(), r),
                    // No answer and none kept: the songs on this PC, if any.
                    None if !self.releases.contains_key(&id) => {
                        if let Some(a) = self.albums.iter().find(|a| a.release == id && !a.songs.is_empty()) {
                            self.releases.insert(id.clone(), release::from_files(a));
                        }
                    }
                    None => {}
                }
                if self.open_album().is_some_and(|a| a.release == id) {
                    return Task::batch([self.look_album(), self.look_extras(true)]);
                }
            }
            // Every song in order, those not on this PC off the internet (his pick).
            Message::PlayAlbum => {
                let songs = self.open_album().map(|a| self.album_songs(a)).unwrap_or_default();
                if !songs.is_empty() {
                    return self.play(songs, 0);
                }
            }
            Message::Song(i) => {
                let songs = self.open_album().map(|a| self.album_songs(a)).unwrap_or_default();
                let Some(key) = songs.get(i) else { return Task::none() };
                if self.now.song.as_ref() == Some(key) {
                    now::send(now::Command::Toggle);
                } else {
                    return self.play(songs, i);
                }
            }
            Message::Found(found) => return self.found_rows(found),
            Message::Address(key, (link, address)) => {
                self.looking.remove(&key);
                let mut key = key;
                let mut tasks = Vec::new();
                if let Some(url) = &link {
                    if playlist::is_named(&key) {
                        // A playlist's name-only row: its link goes in its row.
                        self.found_named(&key, url);
                        // The player may hold it in the list playing.
                        library::named(key, url.clone(), address.clone().unwrap_or_default());
                        key = url.clone();
                        tasks.push(self.faces());
                    } else {
                        library::link(&key, url);
                        self.links = library::links();
                    }
                }
                match address {
                    Some(a) => _ = self.addresses.insert(key.clone(), a),
                    // None, with a link too (its video went: seven were asked again on
                    // every page shown, 2026-11-05, 256 times in 3 hours): not looked up
                    // ahead again while the strip runs; a play still asks (the player).
                    None => _ = self.unfound.insert(key.clone(), Instant::now()),
                }
                // Songs sent to the queue may have waited for this one; a row's picture
                // may come with its link.
                self.flush_send();
                tasks.push(self.look());
                tasks.push(self.want_row_pics());
                if let Some((songs, at)) = self.pending.take_if(|(songs, at)| songs[*at] == key) {
                    tasks.push(self.play(songs, at));
                }
                return Task::batch(tasks);
            }
            // Just that song (his pick); from this PC once it is downloaded.
            Message::Tube(v) => {
                let key = if self.have.contains(&v.id) { download::single_key(&v) } else { web::watch(&v.id) };
                if self.now.song.as_ref() == Some(&key) || self.now.link.as_ref() == Some(&key) {
                    now::send(now::Command::Toggle);
                } else {
                    return self.play(vec![key], 0);
                }
            }
            Message::Single(v) => {
                if !self.have.contains(&v.id) && self.singles.insert(v.id.clone()) {
                    let id = v.id.clone();
                    return off(move || download::single(&v), move |key| Message::Downloaded(id.clone(), key.flatten()));
                }
            }
            Message::Downloaded(id, key) => {
                self.singles.remove(&id);
                if let Some(key) = key {
                    library::link(&key, &web::watch(&id));
                    self.links = library::links();
                    self.have.insert(id);
                    self.downloaded = library::downloaded();
                    // A playlist's link row may now play from this PC.
                    self.playlists = library::playlists(&self.links);
                }
            }
            Message::Playlist(name) => return self.go(name.map_or(Place::Downloaded, Place::Playlist)),
            Message::PlayPlaylist(name) => {
                let songs = self.playlist_songs(name.as_deref());
                if !songs.is_empty() {
                    return self.play(songs, 0);
                }
            }
            Message::PlaylistSong(i) => return self.playlist_song(i),
            Message::View(v) => {
                self.view = v;
                self.open = None;
            }
            Message::NewPlaylist => {
                self.open = None;
                return self.new_playlist(Vec::new());
            }
            Message::SongMenu(t) => {
                self.target = Some(t);
                self.menu_at = drop::pointer() - self.origin();
                self.open = Some(Menu::Song);
            }
            Message::SaveMenu(t, cell) => {
                self.target = Some(t);
                self.open = Some(Menu::Save(cell));
            }
            Message::Save(name) => {
                self.open = None;
                return self.save_to(&name);
            }
            Message::SaveNew => {
                self.open = None;
                return self.save_new();
            }
            // Made on the first save (Windows'), then saved as any playlist's row.
            Message::Heart => {
                self.open = None;
                if !self.playlists.iter().any(playlist::is_saved) {
                    if let Err(e) = library::new_playlist(playlist::SAVED) {
                        eprintln!("mp-shell: music: making {}: {e}", playlist::SAVED);
                        return Task::none();
                    }
                    self.playlists = library::playlists(&self.links);
                }
                return self.save_to(playlist::SAVED);
            }
            Message::Unlist(i) => {
                self.open = None;
                return self.unlist(i);
            }
            Message::Send(t) => {
                self.open = None;
                return self.send(&t);
            }
            Message::Lift(h) => {
                self.held = Some(h);
                self.open = None;
            }
            Message::MoveTile(from, to) => {
                self.held = None;
                self.move_tile(from, to);
            }
            Message::MoveRow(from, to) => {
                self.held = None;
                return self.move_row(from, to);
            }
            Message::Name => {
                if let Some(name) = self.open_own().map(|p| p.name.clone()) {
                    return self.start_naming(name);
                }
            }
            Message::Naming(typed) => self.naming = Some(typed),
            Message::NameFocused(s, on) => {
                if on {
                    (self.naming_seen, self.at) = (true, s);
                } else if self.naming_seen && self.at == s {
                    // A click off the box: the name stays as it was.
                    self.naming = None;
                }
            }
            Message::Rename => return self.rename(),
            Message::Picture(name) => {
                let Some(name) = self.own(&name).map(|p| p.name.clone()) else { return Task::none() };
                if !std::mem::replace(&mut self.picking, true) {
                    let pick = || mp_ui::portal::open("Choose a picture", Some(("Pictures", &["image/jpeg", "image/png"])), false).pop();
                    return off(pick, move |path| Message::Pictured(name.clone(), path.flatten()));
                }
            }
            Message::Pictured(name, path) => {
                self.picking = false;
                if let Some(path) = path {
                    match library::set_cover(&name, &path) {
                        Ok(_) => {
                            self.forget_face(&name);
                            self.playlists = library::playlists(&self.links);
                            return Task::batch([self.faces(), self.cut_art()]);
                        }
                        Err(e) => eprintln!("mp-shell: music: a picture for {name}: {e}"),
                    }
                }
            }
            // The box slides away while the Open window is up and comes back as it
            // shuts, on the new playlist, else as it was (his ask 2026-11-12).
            Message::Import => {
                self.open = None;
                if !self.picking && !std::mem::replace(&mut self.importing, true) {
                    if let Some(t) = &mut self.top {
                        t.shut = true;
                    }
                    let pick = || mp_ui::portal::open("Import a playlist", Some(("Playlists", &["text/csv", "text/plain"])), false).pop();
                    return off(pick, |path| Message::Imported(path.flatten()));
                }
            }
            Message::Imported(path) => {
                self.importing = false;
                let back = self.come_back();
                let new = path.map_or_else(Task::none, |path| self.import(&path));
                return Task::batch([back, new]);
            }
            Message::DownloadPlaylist(name) => return self.download_playlist(&name),
            Message::UninstallPlaylist(name) => self.uninstall_playlist(&name),
            Message::DeletePlaylist(name) => {
                let Some(name) = self.own(&name).map(|p| p.name.clone()) else { return Task::none() };
                if let Err(e) = library::delete_playlist(&name) {
                    eprintln!("mp-shell: music: deleting {name}: {e}");
                    return Task::none();
                }
                self.forget_face(&name);
                self.playlists.retain(|p| p.name != name);
                self.open = None;
                // Deleted from a wall tile, another record's page stays as it was.
                if matches!(&self.place, Place::Playlist(n) if *n == name) {
                    (self.place, self.aside, self.left) = (Place::Home, Place::Home, true);
                    return self.arrive();
                }
            }
            Message::Colours => {
                // mp-theme wrote new colours: the pictures are drawn in them too.
                self.colours = colours::load();
                self.pictures = Pictures::new(&self.colours);
                self.page_pictures = page::Pictures::new(&self.colours);
                self.words_pic = None;
            }
            Message::Now(now) => {
                let (song, words) = (now.song != self.now.song, words::key(&now) != words::key(&self.now));
                self.now = now;
                let mut tasks = Vec::new();
                // A song left may have added a listen: the numbers and plays again.
                if song {
                    if let Some(key) = self.selected().cloned() {
                        self.plays = library::plays(&key);
                    }
                    if matches!(self.place, Place::Downloaded | Place::Playlist(_)) {
                        self.song_plays = library::song_plays();
                    }
                    self.count();
                }
                if words {
                    // Words that could not be fetched (the internet dropped) are asked
                    // for again each time their song starts.
                    let key = words::key(&self.now);
                    if matches!(self.words.get(&key), Some(words::Words::Failed)) {
                        self.words.remove(&key);
                    }
                    tasks.push(self.want_words());
                }
                if song {
                    tasks.push(self.cut_song_art());
                    tasks.push(self.look_next());
                }
                return Task::batch(tasks);
            }
            Message::Query(Field::Wall, q) => self.query = q,
            Message::Query(Field::Web, q) => return self.typed(q),
            // A click off a box lets go of the keys (the box does that itself) and
            // keeps its words: with none, the same as Esc (his call 2026-10-31).
            Message::Pressed(s, captured) => {
                // While you type the surface spans the screen, while a menu shows the whole
                // surface takes the pointer: a click on nothing there shuts the menu, else
                // (typing, off the box) the box (a press on a menu row or its click-off
                // layer is taken by them).
                if !captured
                    && self.open.take().is_none()
                    && s == Surface::Drawer
                    && let Some(t) = self.top.as_mut().filter(|t| t.full && !t.over)
                {
                    t.shut = true;
                }
                return self.ask_focus();
            }
            Message::Focused(f, s, on) => {
                if on {
                    (self.typing, self.at) = (Some(f), s);
                } else if self.typing == Some(f) && self.at == s {
                    self.typing = None;
                }
            }
            Message::Escape(s) => {
                // Esc shuts an open menu, then a playlist's name (it stays as it was), then
                // the box (his pick), what you typed with it; the big window stays (niri's
                // close shuts it). A text box lets go of the keys on Esc itself.
                if self.open.take().is_none()
                    && self.naming.take().is_none()
                    && s == Surface::Drawer
                    && let Some(t) = &mut self.top
                {
                    t.shut = true;
                }
                return self.ask_focus();
            }
            Message::Paused(n) => return self.paused(n),
            Message::Albums(n, found) => return self.got_albums(n, found),
            Message::Artists(n, found) => return self.got_artists(n, found),
            Message::Songs(n, found) => return self.got_songs(n, found),
            Message::Group(g) => return self.open_group(g),
            Message::Artist(a) => return self.go(Place::Artist(a.id, a.name)),
            Message::Groups(id, found) => {
                let Some(artist) = self.artist.as_mut().filter(|a| a.id == id) else { return Task::none() };
                artist.groups = found.into();
                return self.want_covers();
            }
            Message::Thumb(id, cut) => {
                self.thumbs_busy = self.thumbs_busy.saturating_sub(1);
                if let Some(cut) = cut {
                    self.thumbs.insert(id, cut);
                }
                return self.thumbs();
            }
            Message::Tab(tab) => {
                // The big window's big box shows the tab over an artist's albums.
                (self.tab, self.open, self.scrolled, self.left) = (tab, None, 0.0, false);
                // The search pill: its box takes the keys at once.
                if tab == page::Tab::Search {
                    let s = here();
                    let id = field_id(Field::Web, s);
                    return operation::focus(id.clone()).chain(operation::is_focused(id).map(move |on| Message::Focused(Field::Web, s, on)));
                }
                return Task::batch([snap_both(), if tab == page::Tab::Discography { self.look_discography() } else { self.want_covers() }]);
            }
            Message::Discography(id, found) => {
                self.asking.remove(&format!("{DISCOGRAPHY}{id}"));
                let Some(shown) = self.discography.as_mut().filter(|d| d.id == id) else { return Task::none() };
                // No answer: what was kept stays.
                if found.is_some() || !matches!(shown.groups, Found::Got(_)) {
                    shown.groups = found.into();
                }
                return self.want_covers();
            }
            Message::Photo(id, photo) => _ = self.photos.insert(id, photo),
            Message::World(plays) => self.world.extend(plays),
            Message::Picked(key, found) => {
                self.asking.remove(&key);
                if let Some((id, songs)) = found {
                    if let Some(a) = self.web.get_mut(&key) {
                        a.release = id.clone();
                    }
                    if let Some(songs) = songs {
                        self.releases.insert(id, songs);
                    }
                }
                if self.selected() == Some(&key) {
                    return Task::batch([self.look_album(), self.look_extras(true)]);
                }
            }
            Message::Cover(key, path) => {
                self.covering.remove(&key);
                if let Some(a) = self.web.get_mut(&key) {
                    a.cover = path;
                } else if let Some(a) = self.albums.iter_mut().find(|a| a.key == key)
                    && let Some(kept) = path.and_then(|p| library::keep_cover(a, &p))
                {
                    // One of yours that had none: kept in its folder, cut for the wall.
                    a.cover = Some(kept.clone());
                    let side = self.side;
                    return Task::batch([self.cut_art(), self.cut_song_art(), off(move || read_covers(vec![(key, kept)], side as u32), move |c| Message::Covers(c.unwrap_or_default()))]);
                }
                return Task::batch([self.cut_art(), self.cut_song_art()]);
            }
            Message::Add(key) => return self.add(&key),
            Message::Download(key) => return self.download(&key),
            Message::Remove(key) => return self.remove(&key),
            Message::Uninstall(key) => self.uninstall(&key),
            // Followed by the downloading one's key, which a playlist's rename moves.
            Message::Got(download::Event::Song(got)) => {
                let Some(f) = self.loading.as_mut() else { return Task::none() };
                f.done += 1;
                f.got += usize::from(got.is_some());
                let key = f.key.clone();
                if let Some((song, url)) = got {
                    library::link(&song, &url);
                    self.links = library::links();
                    if let Some(name) = key.strip_prefix('/') {
                        return self.playlist_got(name, &song, &url);
                    }
                    if let Some(a) = self.albums.iter_mut().find(|a| a.key == key) {
                        a.songs.push(song);
                        a.songs.sort();
                    }
                }
            }
            Message::Got(download::Event::End) => {
                // Not one song came: "Failed — Retry" until the next press (Windows').
                if let Some(f) = self.loading.take() {
                    if f.got == 0 {
                        self.failed.insert(f.key);
                    } else {
                        self.failed.remove(&f.key);
                    }
                }
                return self.start();
            }
            // The mouse's Back and Forward walk the steps (his asks, chat 58 and 2026-11-12).
            Message::Back => return self.walk(true),
            Message::Forward => return self.walk(false),
            Message::Spots(spots) => self.spots = spots,
            Message::Sort(s) => {
                // Picking the current one again flips it; Custom has no direction.
                self.descending = if s == self.sort && s != Sort::Custom { !self.descending } else { s.descending() };
                self.sort = s;
                self.open = None;
            }
            Message::Files(on) => {
                self.files = if self.files == Some(on) { None } else { Some(on) };
                self.open = None;
            }
            Message::Close => self.open = None,
            // Held to drag, the tile keeps the hover it lifted with (Windows').
            Message::Hover(..) if self.held.is_some() => {}
            Message::Hover(key, true) => self.hovered = Some(key),
            Message::Hover(key, false) => {
                if self.hovered.as_ref() == Some(&key) {
                    self.hovered = None;
                }
            }
            Message::Select(key) => return self.go(Place::Album(key)),
            // As Play Album: every song, from its saved list when its page wasn't opened.
            Message::Play(key) => {
                let Some(a) = self.albums.iter().find(|a| a.key == key) else { return Task::none() };
                if !a.release.is_empty()
                    && !self.releases.contains_key(&a.release)
                    && let Some(r) = release::saved(&a.release)
                {
                    self.releases.insert(a.release.clone(), r);
                }
                let songs = self.album_songs(a);
                return self.play(songs, 0);
            }
            // The layer's own asks, which the runtime takes before they get here.
            _ => {}
        }
        Task::none()
    }

    /// The shortcut and the top bar's page buttons. One drawer at a time.
    fn call(&mut self, call: bus::Call) -> Task<Message> {
        let hold = self.hold();
        match call {
            bus::Call::Key => match &mut self.top {
                Some(t) if t.open(hold) => t.shut = true,
                // Closing: opened again, as by the key.
                Some(t) => (t.key, t.entered, t.shut) = (true, false, false),
                None => return Task::batch([self.open_top(crate::niri::focused_output(), true), self.open_on()]),
            },
            // A click on the music button opens it as the shortcut does, staying till the
            // pointer has come in and left, never shutting it (his pick 1, Caelestia Menus
            // step 2: the pointer resting there opened it already).
            bus::Call::Open(output) => match &mut self.top {
                Some(t) => (t.key, t.entered, t.shut) = (true, false, false),
                None => return Task::batch([self.open_top(Some(output), true), self.open_on()]),
            },
            bus::Call::Window => return self.big_window(),
        }
        Task::none()
    }

    /// After an import's Open window shut: the box back as by the shortcut, on the
    /// mouse's screen, unless it is open again already (the strip's drawer is still on
    /// Music: nothing picked another page meanwhile, or the box would be open).
    fn come_back(&mut self) -> Task<Message> {
        match &mut self.top {
            Some(t) if t.open(false) => Task::none(),
            Some(t) => {
                (t.key, t.entered, t.shut) = (true, false, false);
                Task::none()
            }
            None => Task::batch([self.open_top(crate::niri::focused_output(), true), self.open_on()]),
        }
    }

    /// The box, made on each open: one surface the box's size and its two curves, hung
    /// under the frame's top band in the middle of the screen (`output`, else niri's
    /// active one: the mouse's). It takes the keyboard only once the pointer is on it
    /// (`settle`), however it opened.
    fn open_top(&mut self, output: Option<String>, key: bool) -> Task<Message> {
        let id = window::Id::unique();
        *OPEN.lock().unwrap() = Some(id);
        let output_option = output.clone().map_or(OutputOption::Active, OutputOption::OutputName);
        // Opened from the music button, the pointer still on it: the keys at once.
        let bar = on_bar(&self.button, &output);
        self.top = Some(Top { id, key, entered: false, over: false, output, button: bar, shut: false, exclusive: bar, full: false, whole: false, hit: None, fresh: true });
        let settings = NewLayerShellSettings {
            anchor: Anchor::Top,
            layer: Layer::Top,
            // Kept clear of the strip's reserved edge: its top on the bar's edge, where
            // the box grows out of the bar (`mp_ui::drawer`).
            exclusive_zone: Some(0),
            size: self.surface(),
            keyboard_interactivity: if bar { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None },
            output_option,
            namespace: Some("mp-shell-music".into()),
            ..Default::default()
        };
        Task::done(Message::NewLayerShell { settings, id })
    }

    /// The box's surface: room for the box's melt, shadow and any jelly (`drawer::room`,
    /// Caelestia Menus step 2), and for its content and padding with the menus under it.
    /// The compositor cuts it to the screen.
    fn surface(&self) -> LayerSize {
        let (c, need) = (content(), drawer::room(size(), &self.colours));
        let (w, h) = (need.width.max(c.width + 2.0 * drawer::PAD), need.height.max(c.height + 2.0 * drawer::PAD));
        LayerSize::px(w.ceil() as u32, h.ceil() as u32)
    }

    fn drawer_event(&mut self, event: drawer::Event) -> Task<Message> {
        let hold = self.hold();
        let Some(t) = &mut self.top else { return Task::none() };
        match event {
            drawer::Event::Hover(on) => {
                t.over = on;
                t.entered |= on;
            }
            drawer::Event::Hit(hit) => {
                t.hit = Some(hit);
                let region = if t.whole { Task::none() } else { input_region(t.id, hit) };
                if !std::mem::take(&mut t.fresh) {
                    return region;
                }
                let back = self.spots.iter().map(|(id, at)| operation::scroll_to(id.clone(), scrollable::AbsoluteOffset { x: Some(at.x), y: Some(at.y) }));
                return Task::batch(std::iter::once(region).chain(back));
            }
            drawer::Event::Closed if !t.open(hold) => return self.drop_top(),
            drawer::Event::Closed => {}
        }
        Task::none()
    }

    /// Shut: the surface goes; the pages, tab, search words and lists stay, and each
    /// list's scroll spot is read off it first (his ask 2026-11-12: "closing it keeps
    /// the panel on the same screen"). A menu, a name being typed and the typing line
    /// go (his pick: the box waits for a click to type).
    fn drop_top(&mut self) -> Task<Message> {
        let Some(t) = self.top.take() else { return Task::none() };
        *OPEN.lock().unwrap() = None;
        let shown = match &self.place {
            Place::Album(key) => Some(key.clone()),
            Place::Playlist(name) => Some(playlist::tile_key(name)),
            Place::Downloaded => Some(playlist::NAME.to_string()),
            _ => None,
        };
        // Saved for a restart (Search, not in `Tab::ALL`, comes back as Tracks).
        if let Some(key) = shown {
            library::save_shown(&key, &format!("{:?}", self.tab));
        }
        if self.at == Surface::Drawer {
            (self.open, self.typing, self.naming, self.hovered) = (None, None, None, None);
        }
        iced::advanced::widget::operate(Spots(Vec::new())).map(Message::Spots).chain(window::close(t.id))
    }

    /// Super+M, the Start menu's Music row and the box's button (his picks, Music Window
    /// plan): the big window opens (niri tiles it); open behind another, niri brings it
    /// forward; in front, it closes, all kept for the next open (reopen-as-shut).
    fn big_window(&mut self) -> Task<Message> {
        let Some(id) = self.big else {
            let (id, open) = Message::base_window_open(IcedXdgWindowSettings { app_id: Some(APP_ID.into()), ..Default::default() });
            (self.big, self.big_fresh) = (Some(id), true);
            *BIG.lock().unwrap() = Some(id);
            // Nothing is loaded while the box is shut: as its open.
            let load = if self.top.is_none() { self.open_on() } else { Task::none() };
            return Task::batch([open, load]);
        };
        match crate::niri::own_window(APP_ID) {
            Some((niri, false)) => crate::niri::act(serde_json::json!({ "FocusWindow": { "id": niri } })),
            _ => {
                self.window_gone();
                return window::close(id);
            }
        }
        Task::none()
    }

    /// The big window went (niri's close, or ours): its menu, typing and name being
    /// typed with it; the rest stays.
    fn window_gone(&mut self) {
        self.big = None;
        *BIG.lock().unwrap() = None;
        if std::mem::replace(&mut self.at, Surface::Drawer) == Surface::Window {
            (self.open, self.typing, self.naming, self.hovered) = (None, None, None, None);
        }
    }

    /// A big window list's spot as it scrolled, for its next open.
    fn keep_spot(&mut self, id: Id, at: Vector) {
        self.big_spots.retain(|(i, _)| *i != id);
        self.big_spots.push((id, at));
    }

    /// The top left of the content of the surface menus show on.
    fn origin(&self) -> Vector {
        let w = self.geo[self.at as usize].window;
        Vector::new(w.x, w.y)
    }

    /// Where the box is: a step of Back and Forward.
    fn spot(&self) -> Spot {
        Spot { place: self.place.clone(), aside: self.aside.clone(), left: self.left, tab: self.tab }
    }

    /// A step's record is still there (not renamed or deleted since).
    fn still_there(&self, s: &Spot) -> bool {
        !matches!(s.place, Place::Album(_) | Place::Playlist(_)) || !matches!(self.shown_of(&s.place), main_page::Shown::Nothing)
    }

    /// Back (or Forward) one step: the record, the left page's list, the tab and the
    /// page shown then, each list from its top; steps whose record has gone are skipped.
    fn walk(&mut self, back: bool) -> Task<Message> {
        while let Some(s) = if back { self.back.pop() } else { self.ahead.pop() } {
            if !self.still_there(&s) {
                continue;
            }
            let here = self.spot();
            if back { self.ahead.push(here) } else { self.back.push(here) }
            let mut tasks = Vec::new();
            if s.aside != self.aside {
                self.aside = s.aside;
                tasks.push(self.arrive_aside());
            }
            if s.place != self.place {
                self.place = s.place;
                tasks.push(self.arrive());
            }
            (self.left, self.open, self.tab, self.scrolled) = (s.left, None, s.tab, 0.0);
            tasks.push(snap_both());
            tasks.push(if s.tab == page::Tab::Discography { self.look_discography() } else { self.want_covers() });
            return Task::batch(tasks);
        }
        Task::none()
    }

    /// A text box has your typing (the desktop's Open window over it lets go).
    fn typing_held(&self) -> bool {
        self.at == Surface::Drawer && (self.typing.is_some() || self.naming.is_some()) && !self.picking
    }

    /// What keeps the box open whatever the pointer does: your typing, the desktop's
    /// Open window, which sits over the screen while you pick, a menu.
    fn hold(&self) -> bool {
        self.at == Surface::Drawer && (self.typing_held() || self.picking || self.open.is_some())
    }

    /// Asks which text box has the keys (after a click or Esc).
    fn ask_focus(&self) -> Task<Message> {
        let both = [Surface::Drawer, Surface::Window];
        let mut asks: Vec<Task<Message>> = [Field::Wall, Field::Web].into_iter().flat_map(|f| both.map(|s| operation::is_focused(field_id(f, s)).map(move |on| Message::Focused(f, s, on)))).collect();
        if self.naming.is_some() {
            asks.extend(both.map(|s| operation::is_focused(playlist::name_id(s)).map(move |on| Message::NameFocused(s, on))));
        }
        Task::batch(asks)
    }

    /// After every change: the surface follows what the box needs. While you type it holds the keyboard (niri hands an
    /// on-demand layer's keys to whatever the pointer crosses: `handle_focus_follows_
    /// mouse`, niri 26.04) and spans the screen, see-through, so a click outside the box
    /// lands on it and shuts it (with the keys held, niri tells no one of a click on a
    /// window). Otherwise it holds the keyboard while the pointer is on it (his ask
    /// 2026-11-12, Pop-up Title Strips: opened by the shortcut too, Esc then shuts it only
    /// while pointed at).
    fn settle(&mut self) -> Task<Message> {
        // A menu holds the keys too (Esc) and the whole surface takes the pointer (its
        // rows, a click round the box shuts it), but only your typing spans
        // the screen: a menu fits the surface and stays while the pointer is away (his call
        // 2026-11-03), and a size change that moves the surface's corner flashes the old
        // picture there.
        let keys = self.typing_held() || (self.at == Surface::Drawer && self.open.is_some());
        let (typing, surface, picking) = (self.typing_held(), self.surface(), self.picking);
        let Some(t) = &mut self.top else { return Task::none() };
        let mut tasks = Vec::new();
        let exclusive = keys || ((t.over || t.button) && !picking);
        if exclusive != t.exclusive {
            t.exclusive = exclusive;
            let keyboard_interactivity = if exclusive { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None };
            tasks.push(Task::done(Message::KeyboardInteractivityChange { id: t.id, keyboard_interactivity }));
        }
        if typing != t.full {
            t.full = typing;
            let (anchor, size) = if typing { (Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right, LayerSize::FILL) } else { (Anchor::Top, surface) };
            tasks.push(Task::done(Message::LayoutChange { id: t.id, anchor, size }));
        }
        if keys != t.whole {
            t.whole = keys;
            let whole = Rectangle::new(Point::ORIGIN, iced::Size::new(100_000.0, 100_000.0));
            if let Some(hit) = if keys { Some(whole) } else { t.hit } {
                tasks.push(input_region(t.id, hit));
            }
        }
        Task::batch(tasks)
    }

    /// Each open: the main page on the record it showed when the box closed (his ask,
    /// chat 58: it went "back to saved tracks instead of the playlist/album/song i was
    /// on"; kept while the program runs, saved for a restart) and its big box's tab (his
    /// ask: "it goes back to lyrics even though before i closed it i was on tracks"), else
    /// (none, or it has gone) on the playing song's album, else the record played last,
    /// else nothing (his Decision "Opens on"); the numbers counted again, the playing
    /// song's words asked for.
    ///
    /// Since 2026-11-12 (his ask: "closing it keeps the panel on the same screen so that
    /// reopening it brings the user right back to where they left off") a box that shut
    /// on a record comes back as it was: page, tab, the left page's list, the search's
    /// words and lists, each list's scroll (`drop_top`), what it shows looked at afresh
    /// behind.
    fn open_on(&mut self) -> Task<Message> {
        self.count();
        if !matches!(self.showing(), main_page::Shown::Nothing) {
            return Task::batch([self.load_place(), self.look_discography(), self.want_words(), self.want_covers()]);
        }
        let playing = self.now.song.as_ref().and_then(|s| s.rsplit_once('/')).map(|(dir, _)| dir.to_string()).filter(|d| self.albums.iter().any(|a| &a.key == d) || self.web.contains_key(d));
        let last = || self.stats.last.as_deref().map(place_of);
        self.place = playing.map(Place::Album).or_else(last).unwrap_or(Place::Home);
        Task::batch([self.arrive(), self.look_discography(), self.want_words()])
    }

    /// The playing song's words, once per song while the box is open, whatever the tab:
    /// whether it has any greys Lyrics out (his ask 2026-11-06).
    fn want_words(&mut self) -> Task<Message> {
        if (self.top.is_none() && self.big.is_none()) || !self.now.loaded() {
            return Task::none();
        }
        let key = words::key(&self.now);
        if self.words.contains_key(&key) {
            return Task::none();
        }
        self.words.insert(key.clone(), words::Words::Finding);
        let now = self.now.clone();
        off(move || words::fetch(now), move |w| Message::Words(key.clone(), w.unwrap_or(words::Words::Failed)))
    }

    /// Shows `place`: a record on the main page, a list (Home, the search's, an
    /// artist's) on the left page.
    fn go(&mut self, place: Place) -> Task<Message> {
        match place {
            Place::Album(_) | Place::Playlist(_) | Place::Downloaded => {
                (self.place, self.left) = (place, false);
                self.arrive()
            }
            _ => {
                (self.aside, self.left) = (place, true);
                self.arrive_aside()
            }
        }
    }

    /// Loads what the record shown needs; the big box opens on Lyrics when it holds the
    /// playing song (and it has words: `mend_tab`), else on Tracks.
    fn arrive(&mut self) -> Task<Message> {
        // A row held on the page left goes with it.
        if matches!(self.held, Some(Held::Row(_))) {
            self.held = None;
        }
        self.open = None;
        self.naming = None;
        self.scrolled = 0.0;
        self.built = playlist::ROWS;
        let snap = snap_both();
        let load = self.load_place();
        self.tab = if self.shows_playing() { page::Tab::Lyrics } else { page::Tab::Tracks };
        Task::batch([snap, load, self.want_words(), self.want_covers()])
    }

    /// What the record shown needs, its saved copy at once and a fresh look behind
    /// (each visit and each open).
    fn load_place(&mut self) -> Task<Message> {
        std::thread::spawn(web::wake);
        match self.place.clone() {
            Place::Album(key) => self.load_album(key),
            Place::Downloaded => {
                self.downloaded = library::downloaded();
                self.song_plays = library::song_plays();
                self.want_row_pics()
            }
            Place::Playlist(_) => {
                self.playlists = library::playlists(&self.links);
                self.song_plays = library::song_plays();
                Task::batch([self.find_rows(), self.faces(), self.cut_art(), self.want_row_pics()])
            }
            _ => Task::none(),
        }
    }

    /// Loads what the left page shows.
    fn arrive_aside(&mut self) -> Task<Message> {
        self.open = None;
        match self.aside.clone() {
            Place::Home => Task::none(),
            Place::Artist(id, _) if self.artist.as_ref().is_none_or(|a| a.id != id) => {
                self.thumbs.clear();
                self.artist = Some(ArtistPage { id: id.clone(), groups: Found::Loading });
                let ask = id.clone();
                let tasks = [self.want_covers(), off(move || web::artist_groups(&ask), move |found| Message::Groups(id.clone(), found.flatten()))];
                Task::batch(tasks)
            }
            _ => self.want_covers(),
        }
    }

    /// Fetches the covers the place shown lacks, the first next, and no others: leaving
    /// a long Discography stops its covers.
    fn want_covers(&mut self) -> Task<Message> {
        let shown = match (&self.aside, &self.place, self.tab) {
            (Place::Artist(..), _, _) if self.left => self.artist.as_ref(),
            (_, Place::Album(_), page::Tab::Discography) if !self.left => self.discography.as_ref(),
            _ => None,
        };
        let wanted: Vec<&Group> = match shown.map(|s| &s.groups) {
            Some(Found::Got(groups)) => groups.iter().collect(),
            _ => Vec::new(),
        };
        self.thumb_queue = wanted.into_iter().rev().filter(|g| !self.thumbs.contains_key(&g.id)).map(|g| g.id.clone()).collect();
        self.thumbs()
    }

    /// The Discography tab, when it shows and its artist is known: the list kept at once
    /// and a fresh look behind it on each pick (his rule).
    fn look_discography(&mut self) -> Task<Message> {
        if self.tab != page::Tab::Discography {
            return Task::none();
        }
        let Some(id) = self.open_album().and_then(|a| self.release(a)).and_then(page::lead_artist).map(|p| p.id.clone()) else { return Task::none() };
        if self.discography.as_ref().is_none_or(|d| d.id != id) {
            self.thumbs.clear();
            self.discography = Some(ArtistPage { id: id.clone(), groups: web::saved_discography(&id).map_or(Found::Loading, Found::Got) });
        }
        let mut tasks = vec![self.want_covers()];
        if self.asking.insert(format!("{DISCOGRAPHY}{id}")) {
            let ask = id.clone();
            tasks.push(off(move || web::discography(&ask), move |found| Message::Discography(id.clone(), found.flatten())));
        }
        Task::batch(tasks)
    }

    /// What an album's page shows beside its songs, once its list is in: the artist's
    /// photo (asked once), the Discography if it is picked, and with a `fresh` list the
    /// songs' Spotify plays (one ask each visit; saved ones show until it answers).
    fn look_extras(&mut self, fresh: bool) -> Task<Message> {
        let Some(a) = self.open_album() else { return Task::none() };
        let Some(r) = self.release(a) else { return Task::none() };
        let lead = page::lead_artist(r).map(|p| (p.id.clone(), p.name.clone()));
        let songs: Vec<(String, String)> = r.tracks.iter().filter(|t| !t.recording.is_empty()).map(|t| (t.recording.clone(), t.title.clone())).collect();
        let id = a.release.clone();
        let mut tasks = vec![self.look_discography()];
        if let Some(lead) = lead.as_ref().map(|l| l.0.clone()).filter(|l| !self.photos.contains_key(l)) {
            self.photos.insert(lead.clone(), None);
            let ask = lead.clone();
            tasks.push(off(move || cover::square_file(&std::fs::read(web::photo(&ask)?).ok()?, ICON, ICON as f32 / 2.0), move |photo| Message::Photo(lead.clone(), photo.flatten())));
        }
        if !fresh {
            self.world.extend(release::saved_plays(&id));
        } else if let Some((artist, name)) = lead.filter(|_| !songs.is_empty()) {
            tasks.push(off(move || release::fetch_plays(&id, &artist, &name, &songs), |plays| Message::World(plays.flatten().unwrap_or_default())));
        }
        Task::batch(tasks)
    }

    /// An album's page: its plays, its saved song list at once and a fresh ask
    /// behind it, its cover cut for the page. An internet album's release is picked
    /// first, and its cover fetched.
    fn load_album(&mut self, key: String) -> Task<Message> {
        let Some(a) = self.open_album() else { return Task::none() };
        let web = self.is_web(a);
        let (release, group, has_cover) = (a.release.clone(), a.group.clone(), a.cover.is_some());
        let files = (release.is_empty() && !web).then(|| release::from_files(a));
        let mut tasks = Vec::new();
        self.plays = library::plays(&key);
        if let Some(files) = files {
            self.releases.insert(key.clone(), files);
        } else if release.is_empty() {
            if self.asking.insert(key.clone()) {
                let (k, g) = (key.clone(), group.clone());
                let pick = move || {
                    let id = web::pick_release(&g)?;
                    let songs = release::fetch(&id);
                    Some((id, songs))
                };
                tasks.push(off(pick, move |found| Message::Picked(k.clone(), found.flatten())));
            }
        } else {
            if !self.releases.contains_key(&release)
                && let Some(r) = release::saved(&release)
            {
                self.releases.insert(release.clone(), r);
            }
            if self.asking.insert(release.clone()) {
                let ask = release.clone();
                tasks.push(off(move || release::fetch(&ask), move |r| Message::Fetched(release.clone(), r.flatten())));
            }
        }
        if web && !has_cover && self.covering.insert(key.clone()) {
            tasks.push(off(move || web::cover(&group, 1200), move |path| Message::Cover(key.clone(), path.flatten())));
        }
        tasks.push(self.cut_art());
        tasks.push(self.look_album());
        tasks.push(self.look_extras(false));
        Task::batch(tasks)
    }

    /// Types a new name for the open playlist, the old one picked so typing
    /// replaces it.
    fn start_naming(&mut self, name: String) -> Task<Message> {
        self.naming = Some(name);
        self.naming_seen = false;
        let id = playlist::name_id(self.at);
        Task::batch([operation::focus(id.clone()), operation::select_all(id)])
    }

    /// Enter in a playlist's name: renamed, file and picture (the page and Back
    /// follow it); a name taken stays to be changed; nothing typed leaves it.
    fn rename(&mut self) -> Task<Message> {
        let (Some(typed), Some(old)) = (self.naming.clone(), self.open_playlist().map(|p| p.name.clone())) else { return Task::none() };
        if typed.trim().is_empty() {
            self.naming = None;
            return Task::none();
        }
        match library::rename_playlist(&old, typed.trim()) {
            Ok(new) => {
                self.naming = None;
                if new != old {
                    let (was, now) = (playlist::tile_key(&old), playlist::tile_key(&new));
                    if let Some(k) = self.custom.iter_mut().find(|k| **k == was) {
                        *k = now.clone();
                        library::save_order(&self.custom);
                    }
                    // Its download, waiting or under way, follows it.
                    if let Some(f) = self.loading.as_mut().filter(|f| f.key == was) {
                        f.key = now.clone();
                    }
                    for k in self.queue.iter_mut().filter(|k| **k == was) {
                        *k = now.clone();
                    }
                    if self.failed.remove(&was) {
                        self.failed.insert(now);
                    }
                    self.forget_face(&old);
                    self.playlists = library::playlists(&self.links);
                    let renamed = |p: &mut Place| {
                        if *p == Place::Playlist(old.clone()) {
                            *p = Place::Playlist(new.clone());
                        }
                    };
                    renamed(&mut self.place);
                    self.back.iter_mut().chain(self.ahead.iter_mut()).for_each(|s| renamed(&mut s.place));
                    return Task::batch([self.faces(), self.cut_art()]);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                eprintln!("mp-shell: music: renaming {old}: {e}");
                self.naming = None;
            }
        }
        Task::none()
    }

    /// Plays `songs` from `start`, handing over the addresses already looked up. The
    /// first one's is looked up first when it is off the internet, and it plays once
    /// that is in (the player looks the others up itself while one plays, and skips a
    /// song whose link isn't found yet).
    fn play(&mut self, songs: Vec<String>, start: usize) -> Task<Message> {
        let key = &songs[start];
        // A name-only row has no link for the player yet: found first (H1).
        if playlist::is_named(key)
            && !self.looking.contains(key)
            && !self.gone(key)
            && !self.looks.iter().any(|l| &l.key == key)
            && let Some(l) = self.named_look(key)
        {
            self.looks.push_front(l);
        }
        let queued = self.looks.iter().position(|l| &l.key == key);
        if queued.is_some() || self.looking.contains(key) {
            let task = queued.and_then(|i| self.looks.remove(i)).map_or_else(Task::none, |l| self.look_up(l));
            self.pending = Some((songs, start));
            return task;
        }
        // A song off the internet is looked up now, at the click, no page's songs ahead
        // (his pick 2026-11-12: a click may be anywhere in a list): asked of the helper
        // first, 0.2 s, where the player's own look-up is a run of yt-dlp, ~2 s. One the
        // helper can't find is `gone`, and goes to the player as it did.
        if let Some(link) = self.link_of(key).filter(|_| !self.gone(key) && !self.addresses.get(key).is_some_and(|a| web::fresh(a)) && !library::on_disk(key)) {
            let task = self.look_up(Look { key: key.clone(), link: Some(link), find: None });
            self.pending = Some((songs, start));
            return task;
        }
        self.pending = None;
        // A name-only song no upload was found for: the player skips it, so a notice
        // says so (his pick 2026-11-12).
        if let Some((artist, title)) = songs[start].strip_prefix('\t').and_then(|s| s.split_once('\t')) {
            crate::notices::post("Music", "Song not found", &format!("{title} by {artist}"));
        }
        let found = self.addresses_of(&songs);
        library::play(songs, start as u32, found);
        Task::none()
    }

    /// A song whose look-up found nothing in the last hour: not looked up ahead again
    /// till then (a dropped internet no longer marks it for the strip's whole run).
    fn gone(&self, key: &str) -> bool {
        self.unfound.get(key).is_some_and(|at| at.elapsed() < Duration::from_secs(3600))
    }

    /// Each song's address looked up ahead and still fresh, "" for none: what the
    /// player is handed with a list.
    fn addresses_of(&self, songs: &[String]) -> Vec<String> {
        songs.iter().map(|k| self.addresses.get(k).filter(|a| web::fresh(a)).cloned().unwrap_or_default()).collect()
    }

    /// The song the pill rests on: the one about to play, else the one playing.
    pub fn playing(&self) -> Option<&String> {
        self.pending.as_ref().map(|(songs, at)| &songs[*at]).or(self.now.song.as_ref().filter(|_| self.now.playing))
    }

    /// Where a song plays from: a YouTube song's key is its link, else `sources`'.
    fn link_of(&self, key: &str) -> Option<String> {
        if key.starts_with("http") {
            return Some(key.into());
        }
        self.links.iter().find(|(k, _)| k == key).map(|(_, url)| url.clone())
    }

    /// The open album's songs not on this PC that `sources` has no link for: a link by
    /// Windows' pick rules found ahead (kept there: the player can't search, and plays
    /// the album's next songs by it), and its address with it. A song with a link is
    /// looked up when it is clicked (`play`), no longer ahead (his pick 2026-11-12).
    fn look_album(&mut self) -> Task<Message> {
        let Some(a) = self.open_album() else { return Task::none() };
        let Some(tracks) = self.release(a).map(|r| &r.tracks) else { return Task::none() };
        let keys = self.album_songs(a);
        let looks = tracks.iter().zip(keys).filter(|(_, k)| !a.songs.contains(k) && self.link_of(k).is_none()).map(|(t, key)| Look { link: None, find: Some((a.artist.clone(), t.clone())), key }).collect();
        self.look_ahead(looks)
    }

    /// Looks up the page's songs in place of another page's still waiting (the song
    /// about to play and songs sent to the queue stay), but not those in, on their way
    /// or never found.
    fn look_ahead(&mut self, looks: Vec<Look>) -> Task<Message> {
        let pending = self.pending.as_ref().map(|(songs, at)| songs[*at].clone());
        self.looks.retain(|l| Some(&l.key) == pending.as_ref() || self.sending.contains(&l.key));
        let wanted = |l: &Look| !self.looking.contains(&l.key) && !self.gone(&l.key) && !self.addresses.get(&l.key).is_some_and(|a| web::fresh(a));
        let looks: Vec<Look> = looks.into_iter().filter(wanted).collect();
        self.looks.extend(looks);
        self.look()
    }

    /// Starts the next look-ups, a few at a time.
    fn look(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        while self.looking.len() < AHEAD
            && let Some(l) = self.looks.pop_front()
        {
            tasks.push(self.look_up(l));
        }
        Task::batch(tasks)
    }

    fn look_up(&mut self, l: Look) -> Task<Message> {
        self.looking.insert(l.key.clone());
        let key = l.key.clone();
        let work = move || {
            let found = if l.link.is_some() { None } else { l.find.as_ref().and_then(|(artist, t)| download::find(artist, t)) };
            let address = found.as_ref().or(l.link.as_ref()).and_then(|link| web::address(link));
            (found, address)
        };
        off(work, move |r| Message::Address(key.clone(), r.unwrap_or_default()))
    }

    /// Opens a found album: yours when it is in your library (the same release
    /// group, or the same folder), else its page off the internet.
    fn open_group(&mut self, g: Group) -> Task<Message> {
        let key = format!("{}/{}", library::folder(&g.artist), library::folder(&g.title));
        if let Some(a) = self.albums.iter().find(|a| (!a.group.is_empty() && a.group == g.id) || a.key == key) {
            let key = a.key.clone();
            return self.go(Place::Album(key));
        }
        if !self.web.contains_key(&key) {
            let kept = web::cover_at(&g.id, 1200);
            let album =
                Album { key: key.clone(), artist: g.artist, title: g.title, year: g.year, added: SystemTime::now(), songs: Vec::new(), cover: kept.is_file().then_some(kept), release: String::new(), group: g.id };
            self.web.insert(key.clone(), album);
        }
        self.go(Place::Album(key))
    }

    /// Add to Library on an internet album's page, once its release and cover are
    /// in: the page turns into your album's, the wall shows it as Not Downloaded.
    fn add(&mut self, key: &str) -> Task<Message> {
        let Some(a) = self.album(key).filter(|a| self.is_web(a)).cloned() else { return Task::none() };
        if self.asking.contains(&a.key) || self.covering.contains(&a.key) {
            return Task::none();
        }
        if let Err(e) = library::add(&a) {
            eprintln!("mp-shell: music: adding {}: {e}", a.key);
            return Task::none();
        }
        self.albums = library::read();
        let Some(cover) = self.albums.iter().find(|x| x.key == a.key).and_then(|x| x.cover.clone()) else { return Task::none() };
        let side = self.side;
        off(move || read_covers(vec![(a.key, cover)], side as u32), |c| Message::Covers(c.unwrap_or_default()))
    }

    /// The Download button (Windows' download part): on an album off the internet it
    /// adds it first (his pick); songs uninstalled earlier come back from the bin;
    /// the rest wait their turn.
    fn download(&mut self, key: &str) -> Task<Message> {
        let Some(a) = self.album(key).cloned() else { return Task::none() };
        let mut tasks = Vec::new();
        if self.is_web(&a) {
            tasks.push(self.add(key));
            if self.is_web(&a) {
                // Its release or cover is still on its way (or adding failed).
                return Task::batch(tasks);
            }
        }
        if self.loading.as_ref().is_some_and(|f| f.key == a.key) || self.queue.contains(&a.key) {
            return Task::none();
        }
        // Songs uninstalled earlier come back from the bin first (his call).
        if self.missing(&a).is_some_and(|n| n > 0)
            && let Some(x) = self.album_mut(key)
        {
            let found = library::restore(x);
            x.songs.extend(found);
            x.songs.sort();
        }
        let Some(a) = self.album(key).cloned() else { return Task::batch(tasks) };
        if self.missing(&a).is_some_and(|n| n > 0) {
            self.failed.remove(&a.key);
            self.queue.push_back(a.key);
            tasks.push(self.start());
        }
        Task::batch(tasks)
    }

    /// The trash can (Windows' Uninstall): the album's songs to the bin, not while it
    /// downloads.
    fn uninstall(&mut self, key: &str) {
        let Some(a) = self.album(key).filter(|a| !self.is_web(a)).cloned() else { return };
        if self.loading.as_ref().is_some_and(|f| f.key == a.key) || self.queue.contains(&a.key) {
            return;
        }
        if let Err(e) = library::uninstall(&a) {
            eprintln!("mp-shell: music: uninstalling {}: {e}", a.key);
        } else if let Some(a) = self.album_mut(key) {
            a.songs.clear();
        }
    }

    /// Remove from Library: the album goes to the bin and off the wall; one found on
    /// MusicBrainz shows as its internet page again (Play Album, Add, Download).
    fn remove(&mut self, key: &str) -> Task<Message> {
        // Only once its songs are gone (the trash can first, his call 2026-10-31).
        let Some(a) = self.album(key).filter(|a| !self.is_web(a) && a.songs.is_empty()).cloned() else { return Task::none() };
        if self.loading.as_ref().is_some_and(|f| f.key == a.key) || self.queue.contains(&a.key) {
            return Task::none();
        }
        if let Err(e) = library::remove(&a) {
            eprintln!("mp-shell: music: removing {}: {e}", a.key);
            return Task::none();
        }
        self.albums.retain(|x| x.key != a.key);
        self.covers.remove(&a.key);
        self.failed.remove(&a.key);
        // Removed from a wall tile, another record's page stays as it was.
        let shown = self.selected() == Some(&a.key);
        if shown {
            self.art = None;
        }
        if a.group.is_empty() {
            if !shown {
                return Task::none();
            }
            (self.place, self.aside, self.left) = (Place::Home, Place::Home, true);
            return self.arrive();
        }
        let kept = web::cover_at(&a.group, 1200);
        let album = Album { songs: Vec::new(), cover: kept.is_file().then_some(kept), ..a };
        let key = album.key.clone();
        self.web.insert(key.clone(), album);
        if shown { self.load_album(key) } else { Task::none() }
    }

    /// Starts the next album or playlist waiting, when none is downloading.
    fn start(&mut self) -> Task<Message> {
        while self.loading.is_none()
            && let Some(key) = self.queue.pop_front()
        {
            let jobs = match key.strip_prefix('/') {
                Some(name) => self.playlist_jobs(name),
                None => self.job(&key).into_iter().collect(),
            };
            let jobs: Vec<download::Job> = jobs.into_iter().filter(|j| !j.songs.is_empty()).collect();
            let total = jobs.iter().map(|j| j.songs.len()).sum();
            if total == 0 {
                continue;
            }
            self.loading = Some(Fetch { key, total, done: 0, got: 0 });
            let (tx, rx) = iced::futures::channel::mpsc::unbounded();
            std::thread::spawn(move || download::run(jobs, tx));
            return Task::run(rx, Message::Got);
        }
        Task::none()
    }

    /// What an album's download fetches: its songs not on this PC, each with the
    /// link `sources` keeps for it.
    fn job(&self, key: &str) -> Option<download::Job> {
        let a = self.albums.iter().find(|a| a.key == key)?;
        let tracks = &self.release(a)?.tracks;
        let several = page::several(tracks);
        let have: HashSet<(u32, u32)> = a.songs.iter().filter_map(|k| library::place(k)).collect();
        let saved = |t: &release::Track| {
            let found = self.links.iter().find(|(k, _)| k.rsplit_once('/').is_some_and(|(dir, _)| dir == key) && library::place(k) == Some((t.disc, t.n)));
            found.map(|(_, url)| url.clone())
        };
        let songs = tracks.iter().filter(|t| !have.contains(&(t.disc, t.n))).map(|t| download::Want { name: library::song_name(t.disc, t.n, &t.title, several), saved: saved(t), track: t.clone() }).collect();
        Some(download::Job { key: key.into(), artist: a.artist.clone(), album: a.title.clone(), year: a.year, several, alone: false, songs })
    }

    /// Starts the next artist covers, a few at a time.
    fn thumbs(&mut self) -> Task<Message> {
        let side = self.side as u32;
        let mut tasks = Vec::new();
        while self.thumbs_busy < THUMBS
            && let Some(id) = self.thumb_queue.pop()
        {
            self.thumbs_busy += 1;
            let ask = id.clone();
            tasks.push(off(move || cover::square(&std::fs::read(web::cover(&ask, 250)?).ok()?, side, page::TILE_CORNER), move |cut| Message::Thumb(id.clone(), cut.flatten())));
        }
        Task::batch(tasks)
    }

    /// Cuts the shown album's cover, or the shown playlist's picture, for the main page,
    /// one cut at a time.
    fn cut_art(&mut self) -> Task<Message> {
        let Some((key, path)) = self.picture() else { return Task::none() };
        if self.art_busy || self.art.as_ref().is_some_and(|art| art.key == key) {
            return Task::none();
        }
        self.art_busy = true;
        off(move || cover::square(&std::fs::read(path).ok()?, page::COVER as u32, page::COVER_CORNER), move |r| Message::Art(key.clone(), r.flatten()))
    }

    fn selected(&self) -> Option<&String> {
        match &self.place {
            Place::Album(key) => Some(key),
            _ => None,
        }
    }

    /// The album whose page shows: yours, else one off the internet.
    fn open_album(&self) -> Option<&Album> {
        self.album(self.selected()?)
    }

    /// An album by key: yours, else one opened off the internet.
    fn album(&self, key: &str) -> Option<&Album> {
        self.albums.iter().find(|a| a.key == key).or_else(|| self.web.get(key))
    }

    fn album_mut(&mut self, key: &str) -> Option<&mut Album> {
        self.albums.iter_mut().find(|a| a.key == key)
    }

    /// An album off the internet, not in your library.
    pub fn is_web(&self, a: &Album) -> bool {
        !self.albums.iter().any(|x| x.key == a.key)
    }

    /// While the box exists, shown or not: the player's state, and the box's own clicks,
    /// keys and pointer.
    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            event::listen_with(|event, status, id| {
                let s = surface_of(id)?;
                match event {
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Message::Pressed(s, status == event::Status::Captured)),
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => Some(Message::Back),
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Forward)) => Some(Message::Forward),
                    Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        drop::keep_pointer(position);
                        *HERE.lock().unwrap() = s;
                        None
                    }
                    Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => Some(Message::Escape(s)),
                    _ => None,
                }
            }),
            now::events().map(Message::Now),
            window::close_events().map(Message::Gone),
        ])
    }

    /// The wall's tiles, searched, filtered and sorted: albums, playlists or both
    /// (the switch); Downloaded Songs first whatever the sort (his pick); Date Added
    /// and Title sort your playlists in among the albums, the other sorts put them
    /// after the albums, newest first (Windows' `mixes`); Custom is your own order with
    /// the kind switched off hidden (Windows').
    fn shown(&self) -> Vec<Tile<'_>> {
        let q = self.query.trim().to_lowercase();
        let (albums, own) = (self.view != View::Playlists, self.view != View::Albums);
        let mut tiles: Vec<Tile> = if self.sort == Sort::Custom {
            let keep = |t: &Tile| match t {
                Tile::Album(a) => albums && self.album_shown(a, &q),
                Tile::Playlist(p) => own && self.own_shown(p),
                Tile::Downloaded => false,
            };
            self.arranged().into_iter().filter(keep).collect()
        } else {
            let mut tiles: Vec<Tile> = if albums { self.albums.iter().filter(|a| self.album_shown(a, &q)).map(Tile::Album).collect() } else { Vec::new() };
            let mut own: Vec<&Playlist> = if own { self.playlists.iter().filter(|p| !playlist::is_saved(p) && self.own_shown(p)).collect() } else { Vec::new() };
            if matches!(self.sort, Sort::Added | Sort::Title) {
                tiles.extend(own.drain(..).map(Tile::Playlist));
            }
            tiles.sort_by(|a, b| {
                let o = self.sort.compare(a, b);
                if self.descending { o.reverse() } else { o }
            });
            own.sort_by_key(|p| std::cmp::Reverse(p.added));
            tiles.extend(own.into_iter().map(Tile::Playlist));
            tiles
        };
        if own && self.playlist_shown() {
            tiles.insert(0, Tile::Downloaded);
        }
        // Saved Tracks before it (his pick, chat 42; Windows' and Spotify's first).
        if let Some(saved) = self.playlists.iter().find(|p| playlist::is_saved(p)).filter(|p| own && self.own_shown(p)) {
            tiles.insert(0, Tile::Playlist(saved));
        }
        tiles
    }

    /// An album on the wall: by its name or artist, on this PC.
    fn album_shown(&self, a: &Album, q: &str) -> bool {
        (q.is_empty() || a.title.to_lowercase().contains(q) || a.artist.to_lowercase().contains(q)) && self.files.is_none_or(|on| !a.songs.is_empty() == on)
    }

    /// Every album and playlist in your own order: as saved in `order`, those not in
    /// it yet after, newest first (Windows' `applyOrder`, which adds them at the end).
    /// Saved Tracks stays out, first on the wall (Windows').
    fn arranged(&self) -> Vec<Tile<'_>> {
        let rank: HashMap<&str, usize> = self.custom.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
        let own = self.playlists.iter().filter(|p| !playlist::is_saved(p));
        let mut tiles: Vec<Tile> = self.albums.iter().map(Tile::Album).chain(own.map(Tile::Playlist)).collect();
        tiles.sort_by_cached_key(|t| (rank.get(t.key().as_ref()).copied().unwrap_or(usize::MAX), std::cmp::Reverse(t.added())));
        tiles
    }

    /// A tile let go on the wall (Custom): `from` and `to` are places among those
    /// shown. It lands in the whole order just before the shown tile now after it,
    /// or just after the one before it, so those hidden keep their places (Windows'
    /// `useRailOrder` `show`); the whole order is saved.
    fn move_tile(&mut self, from: usize, to: usize) {
        let shown: Vec<String> = self.shown().iter().map(|t| t.key().into_owned()).collect();
        if from == to || from >= shown.len() || to >= shown.len() {
            return;
        }
        let mut order: Vec<String> = self.arranged().iter().map(|t| t.key().into_owned()).collect();
        let mut now = shown;
        let moved = now.remove(from);
        now.insert(to, moved.clone());
        order.retain(|k| *k != moved);
        let next = now.get(to + 1).and_then(|n| order.iter().position(|k| k == n));
        let after = to.checked_sub(1).and_then(|i| now.get(i)).and_then(|b| order.iter().position(|k| k == b)).map(|i| i + 1);
        let at = next.or(after).unwrap_or(order.len());
        order.insert(at, moved);
        library::save_order(&order);
        self.custom = order;
    }

    /// The Music panel: the pages, `size()` big.
    fn page(&self) -> Element<'_, Message> {
        let c = self.colours;
        // The left page, the main page's size (his ask: the window's far left column, its
        // pill up and down): the wall or an artist's albums.
        let left: Element<'_, Message> = match &self.aside {
            Place::Artist(_, name) => boxed(container(self.artist_view(name)).width(MUSIC).height(main_page::PAGE).clip(true), c),
            _ => row![self.wall_bar(Surface::Drawer), boxed(container(self.tiles(Surface::Drawer)).width(WALL).height(main_page::PAGE).clip(true), c)].spacing(SECTION_GAP).into(),
        };
        // The left page and the main page side by side, the box gliding between them
        // (his calls: the wall comes in from the left), the whole box tall since the
        // playing bar left it (his ask 2026-11-21; Spotify's bottom bar from 2026-11-08).
        let body = mp_ui::slide::slide(vec![left, self.main_page()], if self.left { 0 } else { 1 }).gap(SECTION_GAP);
        // `size()` whatever the surface: while a menu shows or you type the surface spans
        // the screen (the box went screen-wide).
        let s = size();
        let content = measured(container(body).width(s.width).height(s.height), |at| Message::Window(Surface::Drawer, at));
        // Always a stack, its layers over the window only while wanted: a new kind of
        // widget at the top would start everything inside afresh (iced's `Tree::diff`),
        // the lists' scroll among it.
        mp_ui::scroll::smooth(stack![content])
    }

    /// Menus over the box, never cut to it (a song's with your playlists outruns the
    /// main page), in the room measured there.
    fn over(&self, s: Surface) -> Element<'_, Message> {
        match self.open {
            Some(menu) if self.at == s => self.menu(menu),
            _ => space().width(Length::Fill).height(Length::Fill).into(),
        }
    }

    /// The wall's up-and-down pill (his ask: the search / sort pill "vertically"), the
    /// main page's button column on the left: the glass, the Albums / Playlists / Both
    /// switch, Sort, Filter and the plus (New Playlist), the accent pill behind the
    /// hovered one, held on the one whose menu is up (Windows' `IconBar`). While the
    /// glass's box has the keys or words it lies over the whole bar (Windows'
    /// `.icon-bar.is-typing`). Its text box is kept at no width: it holds the keys and
    /// the words, and the glass hands it the keys.
    fn wall_bar(&self, s: Surface) -> Element<'_, Message> {
        let p = &self.pictures;
        let c = self.colours;
        let view = &p.view[View::ALL.iter().position(|v| *v == self.view).unwrap_or(2)];
        let sort = &p.sort[Sort::ALL.iter().position(|s| *s == self.sort).unwrap_or(0)];
        let filter = match self.files {
            Some(on) => &p.files[usize::from(!on)],
            None => &p.all,
        };
        let pictures = [&p.search, view, sort, filter, &p.new];
        let cell = |i: usize, lit: bool| -> Element<'_, Message> {
            let face = bar::icon(pictures[i].get(lit));
            match i {
                _ if lit => face,
                0 => mouse_area(face).on_press(Message::OpenSearch(s)).interaction(mouse::Interaction::Pointer).into(),
                _ => measured(mouse_area(face).on_press(Message::Bar(i - 1)).interaction(mouse::Interaction::Pointer), move |at| Message::Cell(s, i - 1, at)).into(),
            }
        };
        let held = self.open.and_then(|m| match m {
            Menu::View => Some(VIEW),
            Menu::Sort => Some(SORT),
            Menu::Filter => Some(FILTER),
            Menu::New => Some(NEW),
            _ => None,
        });
        let plain = (0..=CELLS).map(|i| cell(i, false)).collect();
        let lit = (0..=CELLS).map(|i| cell(i, true)).collect();
        let held = held.filter(|_| self.at == s);
        let bar = Bar::new(plain, lit, None, held.map(|i| i + 1), &c).on(c.ground);
        // The big window's bar lies across its column, the words read across in its box
        // over the bar (the box's own, at no width till then, holds the keys).
        if s == Surface::Window {
            let shown = self.typing_in(Field::Wall, s) || !self.query.is_empty();
            let keys = container(self.field(Field::Wall, s)).padding(GAP_1).width(if shown { Length::Fill } else { Length::Fixed(0.0) }).clip(true);
            return stack![bar.across(), keys].into();
        }
        let bar = measured(bar, Message::WallBar);
        let keys = container(self.field(Field::Wall, s)).width(0.0).clip(true);
        let mut layers = stack![bar, keys];
        if self.typing_in(Field::Wall, s) || !self.query.is_empty() {
            layers = layers.push(self.wall_field());
        }
        layers.into()
    }

    /// The glass's box over the bar, a gap-1 in as Windows' (`inset: var(--bar-pad)`):
    /// the glass where the bar's sits, a gap-2, then the words (or "Search") turned to
    /// read top to bottom (his pick, chat 58: "in the same pill - text read sideways"),
    /// the caret after them (before "Search"). `wash`, the whole of it `pin_live` while it has
    /// the keys. A click on it keeps the keys there.
    fn wall_field(&self) -> Element<'_, Message> {
        let c = self.colours;
        let typing = self.typing_in(Field::Wall, Surface::Drawer);
        let caret = || container(space()).width((BODY * LINE_TIGHT).round()).height(1.0).style(move |_| container::background(c.ink));
        let mut inside = column![image(self.pictures.search.get(typing)).width(ICON as f32).height(ICON as f32), space().height(GAP_2)].align_x(Alignment::Center);
        if typing && self.query.is_empty() {
            inside = inside.push(caret());
        }
        if let Some((pic, size, _)) = &self.words_pic {
            inside = inside.push(image(pic.clone()).width(size.width).height(size.height));
        }
        if typing && !self.query.is_empty() {
            inside = inside.push(caret());
        }
        let field = container(inside).padding(Padding { top: (SLOT - ICON as f32) / 2.0, ..Padding::ZERO }).width(SLOT).height(Length::Fill).align_x(Alignment::Center).style(move |_| container::Style {
            background: Some(if typing { c.pin_live } else { c.wash }.into()),
            border: border::rounded(SLOT / 2.0),
            ..Default::default()
        });
        container(mouse_area(field).on_press(Message::OpenSearch(Surface::Drawer)).interaction(mouse::Interaction::Text)).padding(GAP_1).into()
    }

    /// The wall's words drawn turned for the bar's box (`wall_field`), made again when
    /// they, the keys or the bar's length change (new colours drop it): the words in
    /// `ink`, typing or not; too long for the box, their end shows, as a
    /// text box keeps its caret in view.
    fn turn_words(&mut self) {
        let typing = self.typing_in(Field::Wall, Surface::Drawer);
        // The bar's box less the glass at its top and the gap-2 after it, the caret, and
        // a gap-3 end (Windows' word end, near enough).
        let room = (self.wall_bar - 2.0 * GAP_1 - (SLOT - ICON as f32) / 2.0 - ICON as f32 - GAP_2 - 1.0 - GAP_3).floor();
        if (!typing && self.query.is_empty()) || room < 1.0 {
            self.words_pic = None;
            return;
        }
        let key = (typing, self.query.clone(), room);
        if self.words_pic.as_ref().is_some_and(|w| w.2 == key) {
            return;
        }
        let c = self.colours;
        let words = if self.query.is_empty() { "Search" } else { self.query.as_str() };
        let line = (BODY * LINE_TIGHT).round();
        let long = turned::width(words, BODY, MEDIUM).ceil();
        let shown = long.min(room);
        let mut flat = turned::Flat::new(iced::Size::new(shown, line));
        flat.write(words, BODY, line, MEDIUM, c.ink, Point::new(shown - long, 0.0));
        self.words_pic = Some((flat.turned(), iced::Size::new(line, shown), key));
    }

    /// A search box (Windows' `.icon-bar-field`): the glass, gap 8 (10 here), the
    /// words in a box as wide as its placeholder and the caret after it (the internet's
    /// across the Search page, 2026-11-06), as tall as a bar's items (`bar::SLOT`), its
    /// picture where theirs sit. `wash`, the whole of it `pin_live` while typing. The wall's
    /// is kept at no width (`wall_bar`).
    /// Your typing is in search box `f` on surface `s`.
    fn typing_in(&self, f: Field, s: Surface) -> bool {
        self.typing == Some(f) && self.at == s
    }

    pub fn field(&self, f: Field, s: Surface) -> Element<'_, Message> {
        let c = self.colours;
        let typing = self.typing_in(f, s);
        let (placeholder, value) = match f {
            Field::Wall => ("Search", &self.query),
            Field::Web => ("Search", &self.web_query),
        };
        let input = text_input(placeholder, value)
            .id(field_id(f, s))
            .on_input(move |q| Message::Query(f, q))
            // Measured as a text box draws: kerning made "Search" wider than plain
            // shaping measured it, and cut its last letter.
            .width(if f == Field::Web || s == Surface::Window { Length::Fill } else { search_width().into() })
            .size(BODY)
            .font(MEDIUM)
            .line_height(LINE_TIGHT)
            .padding(0)
            .style(move |_, _| text_input::Style {
                background: Color::TRANSPARENT.into(),
                border: border::rounded(0),
                icon: Color::TRANSPARENT,
                placeholder: c.muted,
                value: c.ink,
                selection: c.faint,
            });
        let edge = (SLOT - ICON as f32) / 2.0;
        container(row![image(self.pictures.search.get(typing)).width(ICON as f32).height(ICON as f32), input].spacing(GAP_2).align_y(Alignment::Center))
            .padding([0.0, edge])
            .height(SLOT)
            .align_y(Alignment::Center)
            .style(move |_| container::Style { background: Some(if typing { c.pin_live } else { c.wash }.into()), border: border::rounded(SLOT / 2.0), ..Default::default() })
            .into()
    }

    /// The cover wall: the tiles shown, `grid`'s count a row, the gap between them all
    /// round (the part pixel left at the row's two ends).
    fn tiles<'a>(&'a self, s: Surface) -> Element<'a, Message> {
        let c = self.colours;
        let shown = self.shown();
        if shown.is_empty() {
            let words = if self.view == View::Albums && self.albums.is_empty() { "No albums yet." } else { "Nothing matches." };
            return container(text(words).size(BODY).color(c.faint)).padding(GAP_2 + 2.0).width(Length::Fill).align_x(Alignment::Center).into();
        }
        let tile = |t: &Tile<'a>| self.any_tile(t);
        // Under Custom any tile but Saved Tracks and Downloaded Songs (first, outside
        // the order: his picks) lifts to be dragged.
        let pinned = shown.iter().take_while(|t| matches!(t, Tile::Downloaded) || matches!(t, Tile::Playlist(p) if playlist::is_saved(p))).count();
        let covers = Reorder::new(shown.iter().map(tile).collect()).spacing(GAP_2).pinned(pinned);
        // The big window's column: 2 across, scrolling up and down (his picks).
        let mut covers = if s == Surface::Window { covers.across(WINDOW_ACROSS) } else { covers.sideways(wall().0) };
        if self.sort == Sort::Custom {
            covers = covers.on_drag(|_| Message::Lift(Held::Tile), Message::MoveTile);
        }
        let id = lists(s)[1].clone();
        if s == Surface::Window {
            return styled(scrollable(container(covers).padding(GAP_2)).id(id.clone()).on_scroll(move |v| Message::Spot(id.clone(), spot(v))).width(Length::Fill).height(Length::Fill), c);
        }
        let covers = container(covers).padding(GAP_2).height(Length::Fill).align_y(Alignment::Center);
        mp_ui::scroll::sideways(scrollable(covers).id(id).width(Length::Fill).height(Length::Fill), c)
    }

    /// A tile on the wall, its download bar on it.
    fn any_tile<'a>(&'a self, t: &Tile<'a>) -> Element<'a, Message> {
        let side = self.side;
        match *t {
            Tile::Downloaded => self.playlist_tile(),
            Tile::Album(a) => {
                let play = (!a.songs.is_empty()).then(|| Message::Play(a.key.clone()));
                self.card(&a.key, self.with_bar(self.face(self.covers.get(&a.key), side), &a.key, side), play, Message::Select(a.key.clone()), side)
            }
            Tile::Playlist(p) => self.own_tile(p),
        }
    }

    /// Windows' `CoverArtCard`: the face only; hovered, a round accent play button
    /// shows in its bottom-right corner when it has songs on this PC (no darkening, no
    /// shadow: his call 2026-10-31). `key`: which tile the pointer is on.
    pub fn card<'a>(&'a self, key: &str, face: Element<'a, Message>, play: Option<Message>, open: Message, side: f32) -> Element<'a, Message> {
        let c = self.colours;
        let mut layers = stack![face];
        if self.hovered.as_deref() == Some(key)
            && let Some(on) = play
        {
            let play = container(image(self.pictures.play.clone()).width(ICON as f32).height(ICON as f32)).padding(Padding { left: GAP_1, ..Padding::ZERO }).center(PLAY).style(move |_| container::Style {
                background: Some(c.accent.into()),
                border: border::rounded(PLAY / 2.0),
                ..Default::default()
            });
            let play = mouse_area(play).on_press(on).interaction(mouse::Interaction::Pointer);
            layers = layers.push(container(play).width(side).height(side).padding(GAP_2).align_right(Length::Fill).align_bottom(Length::Fill));
        }
        // Under Custom a tile opens on release: a press held lifts it to be dragged.
        let area = mouse_area(layers);
        let area = if self.sort == Sort::Custom { area.on_release(open) } else { area.on_press(open) };
        // A right-click: the main page's cover menu for this record (his ask 2026-11-12).
        let area = area.on_right_press(Message::CoverMenu(place_of(key)));
        area.on_enter(Message::Hover(key.into(), true)).on_exit(Message::Hover(key.into(), false)).interaction(mouse::Interaction::Pointer).into()
    }

    /// A cover `side` square, or a `wash` square where there is none.
    pub fn face(&self, cover: Option<&image::Handle>, side: f32) -> Element<'_, Message> {
        match cover {
            Some(cover) => image(cover.clone()).width(side).height(side).into(),
            None => self.square(side, None, page::TILE_CORNER),
        }
    }

    /// A `wash` square: where a cover is missing, and a playlist's face with its
    /// picture in the middle; `corner` its place's cover corner (`page::COVER_CORNER`,
    /// `TILE_CORNER`).
    pub fn square(&self, side: f32, picture: Option<&image::Handle>, corner: f32) -> Element<'_, Message> {
        let c = self.colours;
        let inside: Element<'_, Message> = match picture {
            Some(p) => image(p.clone()).width(ICON_LG as f32).height(ICON_LG as f32).into(),
            None => space().into(),
        };
        container(inside).center(side).style(move |_| container::Style { background: Some(c.wash.into()), border: border::rounded(corner), ..Default::default() }).into()
    }

    /// The open drop-down, centred under its cell, and a click-off layer under it.
    fn menu(&self, menu: Menu) -> Element<'_, Message> {
        let p = &self.pictures;
        let items: Vec<Item<Message>> = match menu {
            Menu::View => View::ALL.iter().zip(&p.view).map(|(&v, mark)| Item::Row(drop::Row { icon: mark.clone(), label: v.label(), after: None, picked: v == self.view, pick: Message::View(v) })).collect(),
            // Import Playlist (piece D): Windows' Import, `IconListPlus`.
            Menu::New => vec![
                Item::Row(drop::Row { icon: p.new.clone(), label: "New Playlist", after: None, picked: false, pick: Message::NewPlaylist }),
                Item::Row(drop::Row { icon: p.import.clone(), label: "Import Playlist", after: None, picked: false, pick: Message::Import }),
            ],
            Menu::Sort => Sort::ALL
                .iter()
                .zip(&p.sort)
                .map(|(&s, mark)| {
                    let current = s == self.sort;
                    Item::Row(drop::Row { icon: mark.clone(), label: s.label(), after: (current && s != Sort::Custom).then(|| if self.descending { p.down.clone() } else { p.up.clone() }), picked: current, pick: Message::Sort(s) })
                })
                .collect(),
            Menu::Filter => {
                let mut items = vec![Item::Header("Files")];
                items.extend(
                    [(true, "Downloaded"), (false, "Not Downloaded")]
                        .into_iter()
                        .zip(&p.files)
                        .map(|((on, label), mark)| Item::Row(drop::Row { icon: mark.clone(), label, after: None, picked: self.files == Some(on), pick: Message::Files(on) })),
                );
                items
            }
            // Windows' song menu, flat (no sub-menu): a check on the playlists holding
            // the songs (his pick), New Playlist last (Windows').
            Menu::Cover => self.cover_items(self.shown_of(&self.menu_on)),
            Menu::Song | Menu::Save(_) => {
                let Some(target) = self.target.clone() else { return space().into() };
                let picks = self.picks(&target);
                let mut items = Vec::new();
                if menu == Menu::Song {
                    let own = match (&self.place, &target) {
                        (Place::Playlist(_), Target::Row(i)) => Some(*i),
                        _ => None,
                    };
                    // First, as Windows' `useSongMenu`: the heart, out when it holds them.
                    let saved = self.playlists.iter().find(|pl| playlist::is_saved(pl)).is_some_and(|pl| self.holds(pl, &picks));
                    let label = if saved { "Remove from Saved Tracks" } else { "Save to Saved Tracks" };
                    items.push(Item::Row(drop::Row { icon: p.heart_row.clone(), label, after: None, picked: false, pick: Message::Heart }));
                    items.push(Item::Row(drop::Row { icon: p.queue.clone(), label: "Send to Queue", after: None, picked: false, pick: Message::Send(target) }));
                    if let Some(i) = own {
                        items.push(Item::Row(drop::Row { icon: p.unlist.clone(), label: "Remove from Playlist", after: None, picked: false, pick: Message::Unlist(i) }));
                    }
                    items.push(Item::Header("Save to Playlist"));
                }
                items.extend(self.playlists.iter().map(|pl| Item::Row(drop::Row { icon: p.view[1].clone(), label: &pl.name, after: None, picked: self.holds(pl, &picks), pick: Message::Save(pl.name.clone()) })));
                items.push(Item::Row(drop::Row { icon: p.new.clone(), label: "New Playlist", after: None, picked: false, pick: Message::SaveNew }));
                items
            }
        };
        let width = drop::width(&items);
        let geo = &self.geo[self.at as usize];
        let page_cell = |i: usize| geo.page_cells[i];
        let trigger = match menu {
            Menu::View => geo.cells[VIEW],
            Menu::Sort => geo.cells[SORT],
            Menu::Filter => geo.cells[FILTER],
            Menu::New => geo.cells[NEW],
            Menu::Save(i) => page_cell(i),
            Menu::Song | Menu::Cover => Rectangle::default(),
        };
        // Places are read in the box's surface; the menu's layer starts at the content.
        let origin = self.origin();
        let room = geo.room.size();
        // The box's wall bar's menus open beside it, level with their button, as the
        // strip's; the album bar's and the big window's wall bar's centred under theirs.
        let at = match menu {
            Menu::Song | Menu::Cover => drop::at_pointer(&items, self.menu_at, room),
            Menu::View | Menu::Sort | Menu::Filter | Menu::New if self.at == Surface::Drawer => Point::new(trigger.x + trigger.width + GAP_1 + GAP_2, trigger.y) - origin,
            _ => Point::new(trigger.center_x() - width / 2.0, trigger.y + trigger.height + GAP_1) - origin,
        };
        drop::layer(items, Some(&p.check), self.colours, at, room, Message::Close)
    }
}

/// Where a list stands, for its next open.
pub(crate) fn spot(v: scrollable::Viewport) -> Vector {
    let at = v.absolute_offset();
    Vector::new(at.x, at.y)
}

/// Every cover cut at `side`, off the window's thread.
fn read_covers(wanted: Vec<(String, std::path::PathBuf)>, side: u32) -> Vec<(String, image::Handle)> {
    wanted.into_iter().filter_map(|(key, path)| Some((key, cover::square(&std::fs::read(path).ok()?, side, page::TILE_CORNER)?))).collect()
}

fn off<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl Fn(Option<T>) -> Message + Send + 'static) -> Task<Message> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    Task::perform(async move { rx.await.ok() }, done)
}
