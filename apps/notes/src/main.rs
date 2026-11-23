//! M&P Notes (`mp-notes`, people see "Notes"; M&P Notes plan): our own Obsidian, built
//! from scratch with Obsidian as the reference. Any folder is a vault (`tree::vaults`);
//! its folders and pages in the side list on the left, the vault switcher at its foot,
//! Back / Forward and where the page sits along the top, the page on the right, drawn
//! as Obsidian's reading view (`page`, piece B), its links followed (`links`). One
//! window; a second start hands its file over (`bus`).

mod bus;
mod doc;
mod links;
mod page;
mod tree;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Column, Id, column, container, image, mouse_area, operation, row, scrollable, space, stack, text};
use iced::{Alignment, ContentFit, Element, Length, Point, Rectangle, Size, Subscription, Task, mouse, window};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::drop::{self, Item, Row};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::pill::Highlight;
use mp_ui::seam::{self, Seam};
use mp_ui::style::{BODY, CONTROL, GAP_1, GAP_2, GAP_3, GAP_4, ICON, ICON_SM, LINE_TIGHT};
use mp_ui::{FONT_TTF, MEDIUM, ask, pic, scroll};

use links::{Dest, Index};
use page::{Act, Look, Page, Spot};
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

fn page_id() -> Id {
    Id::new("page")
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
        .settings(iced::Settings { fonts: vec![FONT_TTF.into(), ITALIC_TTF.into()], default_font: MEDIUM, default_text_size: BODY.into(), ..Default::default() })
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
}

impl Pictures {
    fn new(c: &Colours) -> Self {
        // Buttons `ink`; the small marks (a folder's arrow, the switcher's) `muted`.
        let p = |data: &[u8], size: u32| Pair::new(data, size, c.ink, c.ink);
        let m = |data: &[u8], size: u32| Pair::new(data, size, c.muted, c.ink);
        Self {
            back: p(pic!("bx-chevron-left", "tb-chevron-left"), ICON),
            forward: p(pic!("bx-chevron-right", "tb-chevron-right"), ICON),
            shut: m(pic!("bx-chevron-right", "tb-chevron-right"), ICON_SM),
            open: m(pic!("bx-chevron-down", "tb-chevron-down"), ICON_SM),
            vault: p(pic!("bx-folder", "tb-folder"), ICON),
            add: p(pic!("bx-folder-plus", "tb-folder-plus"), ICON),
            check: p(pic!("bx-check", "tb-check"), ICON),
            up: m(pic!("bx-chevron-up", "tb-chevron-up"), ICON_SM),
            tick: Pair::new(pic!("bx-check", "tb-check"), ICON, c.on_accent, c.on_accent),
            copy: Pair::new(pic!("bx-copy", "tb-copy"), ICON, c.muted, c.ink),
            copied: Pair::new(pic!("bx-check", "tb-check"), ICON, c.safe, c.safe),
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
    /// Where the vault's links go; its aliases read again when `stale`.
    index: Index,
    stale: bool,
    /// The page's measured places (`page::Spot`): their tops.
    spots: HashMap<Spot, f32>,
    /// Where to scroll once the place is measured.
    jump: Option<Jump>,
    /// The code block under the pointer; the one just copied (and which copy).
    code_in: Option<usize>,
    copied: Option<(usize, u64)>,
    copies: u64,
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
    Aliases(Vec<(String, PathBuf)>),
    CopyDone(u64),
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
            stale: false,
            spots: HashMap::new(),
            jump: None,
            code_in: None,
            copied: None,
            copies: 0,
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
        self.stale = true;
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
        self.jump = Some(Jump::Top);
    }

    /// A page drawn, a picture, or why it couldn't be read.
    fn read(&self, path: &Path) -> Shown {
        match tree::kind(path) {
            Some(Kind::Picture) => page::picture(path, None).map_or_else(|| Shown::Unread("This picture can't be read".into()), Shown::Picture),
            _ => match std::fs::read_to_string(path) {
                Ok(t) => Shown::Page(Box::new(Page::new(path, &t, &self.index, self.room(), &self.colours))),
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
        if std::mem::take(&mut self.stale) {
            let pages = self.index.pages();
            tasks.push(mp_ui::off(move || links::aliases(pages), |a| Message::Aliases(a.unwrap_or_default())));
        }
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
            Message::Aliases(a) => {
                self.index.set_aliases(a);
                if let (Shown::Page(p), Some(path)) = (&mut self.shown, &self.page) {
                    p.refind(path, &self.index, &self.colours);
                }
            }
            Message::Page(Act::Link(link)) => return self.follow(link),
            Message::Page(Act::CodeIn(at)) => self.code_in = at,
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
                mp_ui::icon::reload();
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
            }
            Message::Key(Key::Named(Named::ArrowLeft), m) if m.alt() => return self.update(Message::Back),
            Message::Key(Key::Named(Named::ArrowRight), m) if m.alt() => return self.update(Message::Forward),
            Message::Key(..) => {}
            Message::Mouse(mouse::Button::Back) => return self.update(Message::Back),
            Message::Mouse(mouse::Button::Forward) => return self.update(Message::Forward),
            Message::Mouse(_) => {}
            Message::CloseNote => self.note = None,
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut all = vec![bus::calls().map(Message::Bus), colours::changes().map(|()| Message::Colours), self.seam.subscription().map(Message::Seam), iced::event::listen_with(events)];
        if let Some(root) = &self.root {
            all.push(mp_ui::watch::changes((), tree::folders(root, &self.tree)).map(|()| Message::Changed));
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
                let line = row![space().width(e.depth as f32 * GAP_4), arrow, text(e.name.as_str()).size(BODY).line_height(LINE_TIGHT).color(c.ink).wrapping(text::Wrapping::None)].spacing(GAP_1).align_y(Alignment::Center);
                let cell = container(line).padding([0.0, GAP_3]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center).clip(true);
                if lit { cell.into() } else { mouse_area(cell).on_press(Message::Pick(e.path.clone(), e.kind)).interaction(mouse::Interaction::Pointer).into() }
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
                let look = Look { c, check: &self.pictures.tick, copy: &self.pictures.copy, copied: &self.pictures.copied, hover: self.code_in, done: self.copied.map(|(at, _)| at) };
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
        doc::Block::Quote(inner) => code_text(inner, at),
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
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) if status == iced::event::Status::Ignored => Some(Message::Key(key, modifiers)),
        _ => None,
    }
}
