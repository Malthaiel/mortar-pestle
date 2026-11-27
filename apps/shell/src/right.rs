//! The right panel (Right Panel Split step 3, his asks 2026-11-26): out of the frame's right
//! side on the bar menu's sheet (`Popout::side`), between the bell's menu and the tools
//! (Caelestia's sidebar, `modules/drawers/Panels.qml` @0e6da61: `anchors.top:
//! notifications.bottom`, `anchors.bottom: utilities.top`), opened from the right edge's
//! band. Its tabs Notes | Browser bare on its top (his pick: Caelestia's dashboard way, no
//! box), the two side by side in `mp_ui::slide`; Browser an empty box for now (his words:
//! "swapping to the browser panel just goes to an empty panel for right now").
//!
//! Notes (Voice Notes' Notes tab, moved here 2026-11-26): one picked page drawn as Notes
//! draws it (`mp_ui::page`, its acts through `page::reading`), re-read when its file
//! changes; its links open in Notes, web ones in the browser. Its top row: the page's name,
//! the voice button (Voice Notes step 5: while on, `mp-voice` adds each hold's words to the
//! page's end instead of typing them; greyed with no page, his pick) and Pick a Page (the
//! desktop's Open window). No page yet: the top row alone (his pick).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use iced::widget::{Id, column, container, image, row, space, text};
use iced::{Alignment, Element, Length, Task, Vector};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::Pair;
use mp_ui::page::links::{Dest, Index};
use mp_ui::page::reading::Reading;
use mp_ui::page::{self, Act, Kind, Page, vault};
use mp_ui::style::{BODY, CONTROL, GAP_2, GAP_3, GAP_4, ICON, LINE_TIGHT, SECTION_GAP};
use mp_ui::{MEDIUM, ask, card, pic, scroll, slide, tabs};
use serde_json::json;

use crate::{hold, niri, side};

#[derive(Debug, Clone)]
pub enum Msg {
    Tab(usize),
    /// Pick a Page pressed; the Open window's answer.
    Pick,
    Picked(Option<PathBuf>),
    /// The voice button.
    Voice,
    Page(Act),
    CopyDone(u64),
    Frame(iced::time::Instant),
    /// The page's folder changed (`watch`).
    Changed,
}

/// Its pictures, made with it: the two tabs' (`muted`, lit `accent`), the voice button's
/// (`ink`, lit `on_accent` on its `accent` face), and the page's own (the round tick's
/// check, a code block's copy picture and its check: Notes').
pub struct Pictures {
    tabs: [Pair; 2],
    mic: Pair,
    tick: Pair,
    copy: Pair,
    copied: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let tab = |data: &[u8]| Pair::new(data, mp_ui::style::ICON_LG, c.muted, c.accent);
        Self {
            tabs: [tab(pic!("bx-file-detail")), tab(pic!("bx-globe"))],
            mic: Pair::new(pic!("bx-microphone"), ICON, c.ink, c.on_accent),
            tick: Pair::new(pic!("bx-check"), ICON, c.on_accent, c.on_accent),
            copy: Pair::new(pic!("bx-copy"), ICON, c.muted, c.ink),
            copied: Pair::new(pic!("bx-check"), ICON, c.safe, c.safe),
        }
    }
}

/// What it keeps while shut, for the next open (the reopen-as-shut rule, his pick
/// 2026-11-23): the tab, its lists' scroll spots (read off it as it goes).
#[derive(Default)]
pub struct Kept {
    pub tab: usize,
    pub spots: Vec<(Id, Vector)>,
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
            Msg::Page(act) => {
                let Shown::Page(p, _) = &mut self.shown else { return Task::none() };
                let (task, left) = self.reading.act(act, p, Msg::CopyDone);
                if let Some(Act::Link(link)) = left {
                    follow(p.dests.get(link), page.as_deref());
                }
                return task;
            }
            Msg::CopyDone(n) => self.reading.copy_done(n),
            Msg::Frame(now) => self.reading.frame(now),
            // Read again only when its file did change (the folder holds others).
            Msg::Changed => {
                if let Some(p) = page.as_deref() {
                    let stamp = if let Shown::Page(_, s) = &self.shown { *s } else { None };
                    if stamp.is_none() || modified(p) != stamp {
                        self.shown = read(p);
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

/// The panel: its tabs bare on top, then the tab shown, 12 under them, filling the rest.
pub fn view<'a>(p: &'a Panel, page: Option<&'a Path>, voice: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    let tabs = tabs::tabs(vec![(&pictures.tabs[0], "Notes"), (&pictures.tabs[1], "Browser")], p.tab, Msg::Tab, &c);
    let browser = card::section(container(space()).width(Length::Fill).height(Length::Fill), &c);
    let pages = slide::slide(vec![notes(p, page, voice, c), browser.into()], p.tab);
    column![tabs, pages].spacing(SECTION_GAP).width(Length::Fill).height(Length::Fill).into()
}

/// The Notes tab: its box, the top row 12 in, the page under it.
fn notes<'a>(p: &'a Panel, page: Option<&'a Path>, voice: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    let name = page.and_then(Path::file_stem).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = text(name).size(BODY).font(MEDIUM).line_height(LINE_TIGHT).color(c.ink).wrapping(text::Wrapping::None);
    let on = voice && page.is_some();
    let (face, ink) = if on { (c.accent, c.on_accent) } else { (c.wash, c.ink) };
    let mic = ask::press(image(pictures.mic.get(on)).width(ICON as f32).height(ICON as f32), CONTROL, GAP_2, face, ink, page.map(|_| Msg::Voice));
    let pick = ask::choice("Pick a Page", c.wash, c.ink, Some(Msg::Pick));
    let top = row![container(name).width(Length::Fill).clip(true), mic, pick].spacing(GAP_2).align_y(Alignment::Center);
    let body: Element<'a, Msg> = match &p.shown {
        Shown::Nothing => space().into(),
        Shown::Page(page, _) => {
            let look = p.reading.look(c, &pictures.tick, &pictures.copy, &pictures.copied);
            scroll::list(page.view(&look).map(Msg::Page), c).id(list()).height(Length::Fill).into()
        }
        Shown::Unread(why) => container(text(why.as_str()).size(BODY).color(c.muted)).center(Length::Fill).into(),
    };
    card::section(container(column![top, body].spacing(GAP_3)).padding(GAP_4).width(Length::Fill).height(Length::Fill), &c).into()
}
