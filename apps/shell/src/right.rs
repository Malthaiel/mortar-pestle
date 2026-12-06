//! The right panel (Right Panel Split step 3, his asks 2026-11-26): out of the frame's right
//! side on the bar menu's sheet (`Popout::side`), between the bell's menu and the tools
//! (Caelestia's sidebar, `modules/drawers/Panels.qml` @0e6da61: `anchors.top:
//! notifications.bottom`, `anchors.bottom: utilities.top`), opened from the right edge's
//! band. Its tabs Notes | Scribe | Browser bare on its top (his pick: Caelestia's
//! dashboard way, no box), side by side in `mp_ui::slide`; Scribe records a game call to
//! be turned into words (`scribe.rs`, Scribe plan step 2); Browser an empty box for now
//! (his words: "swapping to the browser panel just goes to an empty panel for right now").
//!
//! Notes (Voice Notes' Notes tab, moved here 2026-11-26): one picked page drawn as Notes
//! draws it (`mp_ui::page`, its acts through `page::reading`), re-read when its file
//! changes; its links open in Notes, web ones in the browser. Its top row: the page's name,
//! the voice button (Voice Notes step 5: while on, `mp-voice` adds each hold's words to the
//! page's end instead of typing them; greyed with no page, his pick) and Pick a Page (the
//! desktop's Open window). No page yet: the top row alone (his pick). Two more before the
//! voice button (his asks 2026-11-26): the time button (lit: each voice line on the page
//! starts with the time in bold, as the top bar's clock writes it; `voice-stamp`, greyed
//! with no page) and the dictionary button (lit while one is picked), its menu None, the
//! dictionaries added, Add a Dictionary (the Open window): a dictionary is a page of words,
//! one a line, that the voice model leans toward on every hold (`voice-words`, read by
//! `mp-voice`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use iced::widget::{Id, column, container, space, text};
use iced::{Element, Length, Point, Rectangle, Size, Task, Vector};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::page::links::{Dest, Index};
use mp_ui::page::reading::Reading;
use mp_ui::page::{self, Act, Kind, Page, vault};
use mp_ui::style::{BODY, ICON, SECTION_GAP, SPACE_50, SPACE_150, SPACE_200};
use mp_ui::{card, drop, pic, scroll, slide, tabs};
use serde_json::json;

use crate::record::Live;
use crate::{hold, niri, side};

mod scribe;

#[derive(Debug, Clone)]
pub enum Msg {
    Tab(usize),
    /// Pick a Page pressed; the Open window's answer.
    Pick,
    Picked(Option<PathBuf>),
    /// The voice button.
    Voice,
    /// The time button.
    Stamp,
    /// The dictionary button (its menu shown or hidden), where it was laid out, a pick in
    /// its menu (`None`: no dictionary), Add a Dictionary and the Open window's answer, a
    /// click off the menu.
    Words,
    WordsAt(Rectangle),
    PickWords(Option<usize>),
    AddWords,
    AddedWords(Option<PathBuf>),
    WordsShut,
    Page(Act),
    /// The page's room changed: told as its own message, which builds every surface
    /// again (`crate::redraws` builds none for the page's places).
    Room,
    CopyDone(u64),
    Frame(iced::time::Instant),
    /// The page's folder changed (`watch`).
    Changed,
    /// Scribe: a recording started (`true`: with video), paused or stopped (the shell's
    /// own: `capture.rs` runs them); its folder changed (`watch`) and what was read there.
    Record(bool),
    Pause,
    Stop,
    Jobs,
    JobsRead(Option<(Vec<scribe::Job>, scribe::Lengths)>),
}

/// Its pictures, made with it: the two tabs' (`muted`, lit `accent`), the top row's
/// (`ask::toggle` draws them in its own colours), and the page's own (the round tick's
/// check, a code block's copy picture and its check: Notes').
pub struct Pictures {
    tabs: [Pair; 3],
    mic: Pair,
    clock: Pair,
    book: Pair,
    /// Pick a Page's.
    pick: Pair,
    /// The dictionary menu's check on its pick.
    picked: Pair,
    tick: Pair,
    copy: Pair,
    copied: Pair,
    /// Scribe's Record box: Audio is `mic`'s.
    video: Pair,
    pause: Pair,
    play: Pair,
    stop: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let tab = |data: &'static [u8]| Pair::new(data, mp_ui::style::ICON_LG, c.on_surface_variant, c.primary);
        Self {
            tabs: [tab(pic!("bx-file-detail")), tab(pic!("bx-captions")), tab(pic!("bx-globe"))],
            mic: Pair::new(pic!("bx-microphone"), ICON, c.on_surface, c.on_primary),
            clock: Pair::new(pic!("bx-clock"), ICON, c.on_surface, c.on_primary),
            book: Pair::new(pic!("bx-book"), ICON, c.on_surface, c.on_primary),
            pick: Pair::new(pic!("bx-folder-open"), ICON, c.on_surface, c.on_primary),
            picked: Pair::new(pic!("bx-check"), ICON, c.on_surface, c.on_surface),
            tick: Pair::new(pic!("bx-check"), ICON, c.on_primary, c.on_primary),
            copy: Pair::new(pic!("bx-copy"), ICON, c.on_surface_variant, c.on_surface),
            copied: Pair::new(pic!("bx-check"), ICON, c.success, c.success),
            video: Pair::new(pic!("bx-video"), ICON, c.on_surface, c.on_primary),
            pause: Pair::new(pic!("bx-pause"), ICON, c.on_surface, c.on_primary),
            play: Pair::new(pic!("bx-play"), ICON, c.on_surface, c.on_primary),
            stop: Pair::new(pic!("bx-stop"), ICON, c.on_surface, c.on_primary),
        }
    }
}

/// What it keeps while shut, for the next open (the reopen-as-shut rule, his pick
/// 2026-11-23): the tab, its lists' scroll spots (read off it as it goes); Scribe's
/// recordings' lengths read.
#[derive(Default)]
pub struct Kept {
    pub tab: usize,
    pub spots: Vec<(Id, Vector)>,
    pub lengths: scribe::Lengths,
}

/// The page in the Notes tab: drawn, or why it couldn't be read.
pub enum Shown {
    Nothing,
    Page(Box<Page>, Option<SystemTime>),
    Unread(String),
}

/// The panel while it shows: made on each open, dropped once it is all the way in.
pub struct Panel {
    /// Why it shows (its band, the pointer on it, shut on purpose): the rule every panel
    /// shares (`crate::hold`); the band and the corner both count as its edge (the tools'
    /// corner sits under its bottom).
    pub hold: hold::Hold,
    pub output: String,
    /// The pointer on its screen's top bar, on the bar's menu there (they hold it, as the
    /// side panel's did: Caelestia Menus step 3), the Open window up (it holds it too).
    pub bar: bool,
    pub menu: bool,
    pub picking: bool,
    /// On its way back into the frame (`MenuEvent::Out`): the bar and its menu hold it no
    /// more (his find 2026-11-22: from the panel to a window and up onto the bar, it slid
    /// out again).
    pub leaving: bool,
    pub pictures: Pictures,
    pub tab: usize,
    pub shown: Shown,
    pub reading: Reading,
    /// The lists' spots to put back on its first layout.
    pub back: Vec<(Id, Vector)>,
    /// The time button lit (`voice-stamp` there).
    stamp: bool,
    /// The dictionaries added (their pages, names), the one picked, its menu showing and
    /// where its button was laid out (the menu opens under it, on the sheet's top layer).
    dictionaries: Vec<(PathBuf, String)>,
    words: Option<PathBuf>,
    pub words_menu: bool,
    words_at: Rectangle,
    /// Scribe's recordings, and their lengths read.
    jobs: Vec<scribe::Job>,
    pub lengths: scribe::Lengths,
}

impl Panel {
    pub fn new(output: String, bar: bool, menu: bool, kept: &Kept, path: Option<&Path>, c: &Colours) -> Self {
        let shown = path.map_or(Shown::Nothing, read);
        Self {
            hold: hold::Hold::new(false, true),
            output,
            bar,
            menu,
            picking: false,
            leaving: false,
            pictures: Pictures::new(c),
            tab: kept.tab,
            shown,
            reading: Reading::default(),
            back: kept.spots.clone(),
            stamp: stamp_file().exists(),
            dictionaries: dictionaries(),
            words: std::fs::read_to_string(words_file()).ok().map(|t| PathBuf::from(t.trim_end())).filter(|p| p.is_file()),
            words_menu: false,
            words_at: Rectangle::default(),
            // What is known now (no length read here: `Msg::Jobs`, sent as it opens).
            jobs: scribe::read(kept.lengths.clone(), false).0,
            lengths: kept.lengths.clone(),
        }
    }

    /// What holds it besides the rule every panel shares: the bar and the bar's menu over
    /// it, the Open window, and (`tools`) the pointer on the tools or their corner under it
    /// (Caelestia's `inSidebarArea`).
    pub fn open(&self, tools: bool) -> bool {
        self.hold.open(self.bar || self.menu || self.picking || tools)
    }

    /// A press or the page's word; `page` the page picked (`Picked` sets it); `voice` on.
    pub fn update(&mut self, msg: Msg, page: &mut Option<PathBuf>, voice: &mut bool) -> Task<Msg> {
        match msg {
            Msg::Tab(t) => self.tab = t,
            Msg::Pick => {
                self.picking = true;
                return mp_ui::off(|| mp_ui::portal::open("Pick a Page", Some(("Pages", &["text/markdown"])), false).into_iter().next(), |p| Msg::Picked(p.flatten()));
            }
            Msg::Picked(picked) => {
                self.picking = false;
                if let Some(p) = picked {
                    self.shown = read(&p);
                    self.reading = Reading::default();
                    if let Err(e) = mp_save::save(page_file(), p.as_os_str().as_encoded_bytes()) {
                        eprintln!("mp-shell: right panel's page: {e}");
                    }
                    *page = Some(p);
                    // Voice on: its words go to the new page.
                    if *voice {
                        set_voice(page.as_deref());
                    }
                    return scroll_top();
                }
            }
            Msg::Voice => {
                *voice = !*voice && page.is_some();
                set_voice(page.as_deref().filter(|_| *voice));
            }
            Msg::Stamp => {
                self.stamp = !self.stamp;
                set_file(&stamp_file(), self.stamp.then_some(""));
            }
            Msg::Words => self.words_menu = !self.words_menu,
            Msg::WordsAt(r) => self.words_at = r,
            Msg::WordsShut => self.words_menu = false,
            Msg::PickWords(i) => {
                self.words_menu = false;
                self.words = i.and_then(|i| self.dictionaries.get(i)).map(|d| d.0.clone());
                set_file(&words_file(), self.words.as_ref().map(|p| p.to_string_lossy().into_owned()).as_deref());
            }
            Msg::AddWords => {
                self.words_menu = false;
                self.picking = true;
                return mp_ui::off(|| mp_ui::portal::open("Add a Dictionary", Some(("Pages", &["text/markdown", "text/plain"])), false).into_iter().next(), |p| Msg::AddedWords(p.flatten()));
            }
            Msg::AddedWords(added) => {
                self.picking = false;
                if let Some(p) = added {
                    if !self.dictionaries.iter().any(|d| d.0 == p) {
                        self.dictionaries.push((p.clone(), name(&p)));
                        let list: String = self.dictionaries.iter().map(|d| format!("{}\n", d.0.display())).collect();
                        if let Err(e) = mp_save::save(dictionaries_file(), list) {
                            eprintln!("mp-shell: dictionaries: {e}");
                        }
                    }
                    set_file(&words_file(), Some(&p.to_string_lossy()));
                    self.words = Some(p);
                }
            }
            Msg::Page(act) => {
                let Shown::Page(p, _) = &mut self.shown else { return Task::none() };
                let room = p.room;
                let (task, left) = self.reading.act(act, p, Msg::CopyDone);
                let task = if p.room != room { Task::batch([task, Task::done(Msg::Room)]) } else { task };
                match left {
                    Some(Act::Link(link)) => follow(p.dests.get(link), page.as_deref()),
                    // Typing on it saved it: read again, the words typed in found on it.
                    Some(Act::Saved) => {
                        if let Some(path) = page.as_deref() {
                            self.shown = read(path);
                            if let Shown::Page(p, _) = &self.shown {
                                self.reading.reread(p);
                            }
                        }
                    }
                    _ => {}
                }
                return task;
            }
            Msg::Room | Msg::Record(_) | Msg::Pause | Msg::Stop => {}
            Msg::Jobs => {
                let known = self.lengths.clone();
                return mp_ui::off(move || scribe::read(known, true), Msg::JobsRead);
            }
            Msg::JobsRead(read) => {
                if let Some((jobs, lengths)) = read {
                    (self.jobs, self.lengths) = (jobs, lengths);
                }
            }
            Msg::CopyDone(n) => self.reading.copy_done(n),
            Msg::Frame(now) => self.reading.frame(now),
            // Read again only when its file did change (the folder holds others), and not
            // by a key typed on it (each saves; it is read again when typing ends).
            Msg::Changed => {
                if let Some(p) = page.as_deref() {
                    let stamp = if let Shown::Page(_, s) = &self.shown { *s } else { None };
                    let ours = std::fs::read_to_string(p).is_ok_and(|disk| self.reading.ours(&disk));
                    if (stamp.is_none() || modified(p) != stamp) && !ours {
                        self.shown = read(p);
                        if let Shown::Page(p, _) = &self.shown {
                            self.reading.reread(p);
                        }
                    }
                }
            }
        }
        Task::none()
    }
}

/// The Notes tab's list.
pub fn list() -> Id {
    Id::new("right-notes")
}

fn scroll_top() -> Task<Msg> {
    iced::widget::operation::scroll_to(list(), iced::widget::scrollable::AbsoluteOffset { x: Some(0.0), y: Some(0.0) })
}

/// Where the picked page's path is kept between starts.
fn page_file() -> PathBuf {
    colours::config_dir().join("mp-shell/right-page")
}

/// The page picked last, if any.
pub fn saved_page() -> Option<PathBuf> {
    std::fs::read_to_string(page_file()).ok().map(|t| PathBuf::from(t.trim_end())).filter(|p| !p.as_os_str().is_empty())
}

/// mp-voice's: while it holds a path, each hold's words go to that page's end instead of
/// being typed (`apps/voice` reads the same name).
fn voice_file() -> PathBuf {
    colours::config_dir().join("mp-ui/voice-page")
}

/// Voice into the page on (`Some`: its page) or off.
pub fn voice_on() -> bool {
    voice_file().exists()
}

fn set_voice(page: Option<&Path>) {
    let done = match page {
        Some(p) => mp_save::save(voice_file(), p.as_os_str().as_encoded_bytes()),
        None => std::fs::remove_file(voice_file()).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    };
    if let Err(e) = done {
        eprintln!("mp-shell: voice page: {e}");
    }
}

/// mp-voice's: there, each voice line on the page starts with the time.
fn stamp_file() -> PathBuf {
    colours::config_dir().join("mp-ui/voice-stamp")
}

/// mp-voice's: the dictionary picked, its page's path.
fn words_file() -> PathBuf {
    colours::config_dir().join("mp-ui/voice-words")
}

/// The dictionaries added, one page's path a line.
fn dictionaries_file() -> PathBuf {
    colours::config_dir().join("mp-shell/dictionaries")
}

/// The dictionaries added whose pages are still there, with their names.
fn dictionaries() -> Vec<(PathBuf, String)> {
    let list = std::fs::read_to_string(dictionaries_file()).unwrap_or_default();
    list.lines().map(PathBuf::from).filter(|p| p.is_file()).map(|p| (p.clone(), name(&p))).collect()
}

/// A page's name: its file's, less `.md`.
fn name(page: &Path) -> String {
    page.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A setting file of mp-voice's made with `words`, or gone with `None`.
fn set_file(path: &Path, words: Option<&str>) {
    let done = match words {
        Some(w) => mp_save::save(path, w),
        None => std::fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    };
    if let Err(e) = done {
        eprintln!("mp-shell: {}: {e}", path.display());
    }
}

/// What the page's folder watch covers.
pub fn folder(page: &Path) -> Vec<PathBuf> {
    page.parent().map(Path::to_path_buf).into_iter().collect()
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The page at `path`, its links found in its vault (Notes' list, `vault::root`).
fn read(path: &Path) -> Shown {
    let words = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return Shown::Unread(format!("This page can't be read: {e}")),
    };
    let root = vault::root(&vault::vaults(), path).unwrap_or_default();
    let index = Index::new(&root, vault::read(&root).into_iter().filter(|e| e.kind != Kind::Folder).map(|e| e.path));
    let picks = page::icons::Picks::load();
    Shown::Page(Box::new(Page::new(path, &words, &index, &picks, side::inside())), modified(path))
}

/// A link pressed: a page, picture or file opens in Notes (the page itself for one to a
/// place on it), a web address in the browser.
fn follow(dest: Option<&Dest>, page: Option<&Path>) {
    let open = |p: &Path| niri::act(json!({ "Spawn": { "command": ["mp-notes", p] } }));
    match dest {
        Some(Dest::File(p, _)) => open(p),
        Some(Dest::Here(_) | Dest::Note(_)) => page.into_iter().for_each(open),
        Some(Dest::Web(a)) => {
            if let Err(e) = mp_ui::open::web(a) {
                eprintln!("mp-shell: open {a}: {e}");
            }
        }
        Some(Dest::Missing) | None => {}
    }
}

/// The Notes card's padding: nothing is drawn in its bottom band but the card's own
/// face and corners, so the popout slides that band as the panel's foot (`popout.rs`
/// `side_pieces`).
pub const CARD_PAD: f32 = SPACE_200;

/// The panel: its tabs bare on top, then the tab shown, 12 under them, filling the rest.
/// `scribe`: Scribe's recording running and its file, a start awaited (`capture.rs`).
pub fn view<'a>(p: &'a Panel, page: Option<&'a Path>, voice: bool, scribe: (Option<(Live, &'a Path)>, bool), c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    let tabs = tabs::tabs(vec![(&pictures.tabs[0], "Notes"), (&pictures.tabs[1], "Scribe"), (&pictures.tabs[2], "Browser")], p.tab, Msg::Tab, &c);
    let browser = card::section(container(space()).width(Length::Fill).height(Length::Fill), &c);
    let pages = slide::slide(vec![notes(p, page, voice, c), scribe::view(p, scribe.0, scribe.1, c), browser.into()], p.tab);
    column![tabs, pages].spacing(SECTION_GAP).width(Length::Fill).height(Length::Fill).into()
}

/// The Notes tab, two boxes (his asks 2026-12-05): the buttons across the top one's top,
/// the page's name and its details under them (the details scrolling); the page's words
/// in the bottom one, filling the rest.
fn notes<'a>(p: &'a Panel, page: Option<&'a Path>, voice: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    // The music box's button column (his asks 2026-12-05, app step 5): one joined bar of
    // pictures, each of the three on / off buttons lit while on (the book also while its
    // menu shows), the time and voice greyed with no page; Pick a Page a picture too.
    let items = vec![
        bar::picture(&pictures.clock, page.map(|_| Msg::Stamp)).lit(p.stamp && page.is_some()),
        bar::picture(&pictures.book, Some(Msg::Words)).lit(p.words.is_some() || p.words_menu).wrap(|face| measured(face, Msg::WordsAt).into()),
        bar::picture(&pictures.mic, page.map(|_| Msg::Voice)).lit(voice && page.is_some()),
        bar::picture(&pictures.pick, Some(Msg::Pick)),
    ];
    let look = p.reading.look(c, &pictures.tick, &pictures.copy, &pictures.copied);
    let (head, body): (Element<'a, Msg>, Element<'a, Msg>) = match &p.shown {
        Shown::Nothing => (space().into(), space().into()),
        Shown::Page(page, _) => (page.head(&look).map(Msg::Page), scroll::list(page.body(&look).map(Msg::Page), c).id(list()).height(Length::Fill).into()),
        Shown::Unread(why) => (space().into(), container(text(why.as_str()).size(BODY).color(c.on_surface_variant)).center(Length::Fill).into()),
    };
    // His asks 2026-12-05: the bar across at the box's top, centred; the name and the
    // details under it as tall as the four buttons stood down the box before (`bar::long`),
    // the details scrolling in what the name leaves.
    let bar = container(Bar::new(items, None, &c).across()).center_x(Length::Fill);
    let top = column![bar, container(head).width(Length::Fill).height(bar::long(4))].spacing(SPACE_150);
    let top = card::section(container(top).padding(CARD_PAD).width(Length::Fill), &c);
    let words = card::section(container(body).padding(CARD_PAD).width(Length::Fill).height(Length::Fill), &c);
    column![top, words].spacing(SECTION_GAP).height(Length::Fill).into()
}

/// The dictionary menu, on the sheet's top layer (`Popout::over`), under its button and
/// flush with its right side, inside the panel (the pointer on it holds the panel):
/// None, each dictionary, Add a Dictionary. `room` is the sheet's.
pub fn menu<'a>(p: &'a Panel, room: Size, c: Colours) -> Element<'a, Msg> {
    let plain = |label: &'a str, picked: bool, pick: Msg| drop::Item::Plain(drop::Plain { label, picked, pick });
    let mut rows = vec![plain("None", p.words.is_none(), Msg::PickWords(None))];
    rows.extend(p.dictionaries.iter().enumerate().map(|(i, d)| plain(d.1.as_str(), p.words.as_ref() == Some(&d.0), Msg::PickWords(Some(i)))));
    rows.push(plain("Add a Dictionary", false, Msg::AddWords));
    let r = p.words_at;
    let at = Point::new(r.x + r.width - drop::width(&rows), r.y + r.height + SPACE_50);
    drop::layer(rows, Some(&p.pictures.picked), c, at, room, Msg::WordsShut)
}
