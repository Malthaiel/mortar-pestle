//! mp-browser, "Browser" (M&P Browser plan, `Knowledge/Mortar & Pestle/Plans/M&P Browser.md`):
//! Chromium (the system's `cef`) drawing pages inside our own window, in the Search
//! browser's bare layout (his pick 2026-11-21): the tabs bare on the window's `surface` frame
//! (his ask 2026-12-08: no side list on a card) and the page on a card beside it (every
//! app's boxes, his ask 2026-12-07), no buttons. The address box shows in the middle
//! of a new tab; Ctrl+L brings it over a page, Esc puts it away. Back / forward: the
//! mouse's side buttons or Alt+Left / Right; reload Ctrl+R or F5.
//!
//! The window leaves the card see-through (`Hole`) and the page is a surface under it
//! (`page`), so the address box draws over the page. Every engine detail lives in
//! `engine` (the seam). Step 3: many tabs (`tabs`), one page each while awake; pinned
//! ones as logo buttons over the rest; Ctrl+T / W / Shift+T / Tab / 1-9 / S, a middle
//! click closes, a right click pins or closes. Over them the watch face (`mp_ui::face`,
//! Side List Look plan, his picks 2026-12-08): the shown tab's less-common tools on its
//! ring, what the browser costs round its edge.
mod brands;
mod engine;
mod keys;
mod meter;
mod page;
mod tabs;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::keyboard::{self, Key, key::Named};
use iced::mouse::{self, Button};
use iced::widget::{Id, canvas, column, container, image, mouse_area, operation, row, space, stack, text};
use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use iced::{Alignment, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Subscription, Task, Theme, Vector, window};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::drag::{self, Reorder};
use mp_ui::drop::{self, Item};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::pic;
use mp_ui::style::{BODY, CORNER_MEDIUM, ICON_LG, ICON_SM, SECTION_CORNER, SECTION_GAP, SMALL, SPACE_50, SPACE_100};
use mp_ui::{FONT_TTF, MEDIUM};
use mp_ui::{ask, drawer, face, rail, scroll, search, see, words};
use tabs::{Tab, Tabs};

/// Search's column of tabs (`Metrics.side`, `driceroland/Search` `Design.swift`) at its
/// narrowest; wider when a tab's numbers need it (`side_width`, his pick 2026-12-08).
const SIDE: f32 = 232.0;
/// Pinned tabs a row: 40 buttons and more, 2 apart, filling the card's inside.
const PINS: usize = 5;
/// How often the tabs are checked for sleep (the engine wakes us at least once a second).
const NAP_CHECK: Duration = Duration::from_secs(30);
/// Search's address field, "in both the places it shows up" (`Metrics.fieldWidth`).
const FIELD: f32 = 560.0;

fn main() -> iced::Result {
    // The engine's helper processes start this same program: they run and end here.
    if let Some(code) = engine::helper() {
        std::process::exit(code);
    }
    // SAFETY: before any thread starts. Pages need the system's fonts, so the browser
    // skips our apps' one-folder font list (`mp_ui::only_our_font`) and drops it when the
    // strip, which runs with it, starts us; every engine helper inherits this. Then plain
    // C calls (the File Explorer's reason: big freed blocks go back to the system).
    unsafe {
        std::env::remove_var("FONTCONFIG_FILE");
        libc::mallopt(libc::M_MMAP_THRESHOLD, 131_072);
    }
    let first = std::env::args().skip(1).find(|a| !a.starts_with("--"));
    let data = mp_ui::desktop::xdg("XDG_DATA_HOME", ".local/share").join("mp-browser");
    let c = colours::load();
    if !engine::start(&data.to_string_lossy(), refresh(), c.dark, c.surface_container) {
        eprintln!("mp-browser: the engine did not start");
        return Ok(());
    }
    // After the engine's start, which clears the signal mask its threads start with:
    // the shared listener catches the tap wherever it lands (`mp_ui::signals`).
    colours::hold();
    let done = iced::daemon(move || Browser::new(data.join("tabs"), first.clone()), Browser::update, Browser::view)
        .title(Browser::title)
        .subscription(Browser::subscription)
        .style(|s: &Browser, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: s.colours.on_surface })
        .settings(iced::Settings { fonts: vec![FONT_TTF.into()], default_font: MEDIUM, default_text_size: BODY.into(), ..Default::default() })
        .run();
    engine::stop();
    done
}

/// The focused screen's refresh rate (niri's own report), the page's top picture rate.
fn refresh() -> u32 {
    let out = std::process::Command::new("niri").args(["msg", "--json", "focused-output"]).output();
    let Ok(out) = out else { return 60 };
    let json = String::from_utf8_lossy(&out.stdout);
    let field = |name: &str, from: &str| -> Option<u64> {
        let at = from.find(&format!("\"{name}\":"))? + name.len() + 3;
        from[at..].split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty())?.parse().ok()
    };
    // `current_mode` is an index into `modes`; each mode's `refresh_rate` is in mHz.
    let current = field("current_mode", &json).unwrap_or(0) as usize;
    let modes = json.split("\"refresh_rate\":").skip(1).filter_map(|m| m.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u64>().ok()).collect::<Vec<_>>();
    modes.get(current).map_or(60, |mhz| (mhz / 1000).max(1) as u32)
}

/// What the address box was given: an address goes there, words go to DuckDuckGo.
fn target(typed: &str) -> String {
    let t = typed.trim();
    if t.contains("://") || t.starts_with("about:") {
        return t.into();
    }
    if !t.contains(char::is_whitespace) && (t.contains('.') || t.starts_with("localhost")) {
        return format!("https://{t}");
    }
    let mut q = String::new();
    for b in t.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => q.push(b as char),
            b' ' => q.push('+'),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    format!("https://duckduckgo.com/?q={q}")
}

fn address_id() -> Id {
    Id::new("address")
}

struct Browser {
    colours: Colours,
    card: Option<Rectangle>,
    tabs: Tabs,
    /// Where the tabs are kept between starts.
    file: PathBuf,
    /// The engine can make pages.
    ready: bool,
    /// The tabs' card folded away (Ctrl+S).
    folded: bool,
    /// A tab's right-click menu: the tab and where it opened.
    menu: Option<(usize, Point)>,
    menu_pictures: [Pair; 3],
    /// When the tabs were last checked for sleep.
    nap_checked: Instant,
    cursor: engine::Cursor,
    /// The address box's words while it shows.
    field: Option<String>,
    /// The address box's glass (the shared search field's).
    glass: Pair,
    pointer: Point,
    inside: bool,
    mods: u32,
    held: u32,
    last_click: Option<(Instant, Point, Button, i32)>,
    /// The wheel over the page: every list's glide (`mp_ui::scroll`), handed to the
    /// engine a frame at a time while it moves (`gliding`), in whole dots (`sent` so
    /// far), at the pointer's place at the last notch.
    glide: scroll::Glide,
    sent: Vector,
    gliding: bool,
    wheel_at: Point,
    /// The page's main scroll shown with every list's bar (his pick 2026-12-07), Chromium's
    /// own hidden; how far down and how long live on the shown tab.
    bar: scroll::Bar,
    /// What the tabs cost (`meter`): the processes drawing each page (the engine's numbers
    /// for them), and each awake page's memory and share of the processor at the last reading.
    meter: meter::Meter,
    renderers: HashMap<engine::Id, HashSet<i32>>,
    stats: HashMap<engine::Id, (u64, f32)>,
    /// A tab's numbers' pictures (memory, processor, minutes to sleep) and the speaker.
    stat_pictures: [Pair; 4],
}

/// A tab's numbers' pictures, in its second line's ink (`rail::ink`; a bare row's words never light).
fn stat_pictures(c: &Colours) -> [Pair; 4] {
    [pic!("bx-chip"), pic!("bx-tachometer"), pic!("bx-moon"), pic!("bx-volume-full")].map(|d| Pair::new(d, ICON_SM, rail::ink(false, c).1, rail::ink(false, c).1))
}

/// Each number's slot: as wide as the widest its format writes (so the numbers never shift),
/// memory, processor, minutes to sleep.
fn slots() -> [f32; 3] {
    static SLOTS: std::sync::OnceLock<[f32; 3]> = std::sync::OnceLock::new();
    *SLOTS.get_or_init(|| {
        let sizes = (0..1000).map(|m| format!("{m}M")).chain((10..100).map(|g| format!("{}.{}G", g / 10, g % 10))).chain((10..1000).map(|g| format!("{g}G")));
        let all: [Box<dyn Iterator<Item = String>>; 3] = [Box::new(sizes), Box::new((0..=100).map(|p| format!("{p}%"))), Box::new((0..=10).map(|m| format!("{m}m")))];
        all.map(|set| words::width(&face::widest(set), SMALL).ceil())
    })
}

/// The widest tab count the pill shows (0 to 999), so one size fits every count.
fn widest_count() -> &'static str {
    static WIDEST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    WIDEST.get_or_init(|| face::widest((0..1000).map(|n| n.to_string())))
}

/// A tab's numbers' line at its widest: each picture, 4, its slot; 8 between.
fn stats_width() -> f32 {
    slots().iter().map(|w| ICON_SM as f32 + SPACE_50 + w).sum::<f32>() + 2.0 * SPACE_100
}

/// The tabs' column: Search's width, or wider to fit a row with its numbers.
fn side_width() -> f32 {
    SIDE.max(rail::width_for(stats_width())).ceil()
}

#[derive(Debug, Clone)]
enum Message {
    Opened(window::Id),
    Ready(bool),
    Work,
    Card(Rectangle),
    /// Our bar dragged: the page scrolled there.
    PageTo(f32),
    Frame(Instant),
    Input(Event, bool),
    Field(String),
    Go,
    Colours,
    Closed,
    /// A tab pressed: it shows.
    Pick(usize),
    /// A tab middle-clicked, or Close in its menu.
    Close(usize),
    Menu(Option<usize>),
    Pin(usize, bool),
    /// A tab held to drag (the lifted copy draws it), then dropped at a new place.
    Lifted,
    Moved(usize, usize),
    /// The watch face's tools: every other tab to sleep, the shown tab's sound off or on,
    /// its zoom a step bigger (`true`) or smaller, its address copied.
    SleepOthers,
    Mute,
    Zoom(bool),
    Copy,
}

impl Browser {
    fn new(file: PathBuf, first: Option<String>) -> (Self, Task<Message>) {
        let (_, open) = window::open(window::Settings { transparent: true, platform_specific: window::settings::PlatformSpecific { application_id: "mp-browser".into(), ..Default::default() }, ..Default::default() });
        let c = see::window(colours::load());
        let mut tabs = Tabs::read(&std::fs::read_to_string(&file).unwrap_or_default());
        if let Some(url) = first {
            tabs.shown = tabs.insert(tabs.list.len(), Tab::new(&url));
        }
        let state = Browser {
            colours: c,
            card: None,
            field: tabs.shown().blank().then(String::new),
            tabs,
            file,
            ready: false,
            folded: false,
            menu: None,
            // As Files' menus' (a drop row tints its own picture).
            menu_pictures: [pic!("bx-pin"), pic!("bx-pin-slash-alt"), pic!("bx-x")].map(|data| Pair::new(data, mp_ui::style::ICON, c.on_surface, c.on_surface)),
            nap_checked: Instant::now(),
            cursor: engine::Cursor::Arrow,
            glass: search::glass(&c),
            pointer: Point::ORIGIN,
            inside: false,
            mods: 0,
            held: 0,
            last_click: None,
            glide: scroll::Glide::default(),
            sent: Vector::ZERO,
            gliding: false,
            wheel_at: Point::ORIGIN,
            bar: scroll::Bar::default(),
            meter: meter::Meter::default(),
            renderers: HashMap::new(),
            stats: HashMap::new(),
            stat_pictures: stat_pictures(&c),
        };
        (state, open.map(Message::Opened))
    }

    fn title(&self, _: window::Id) -> String {
        self.tabs.shown().name().into()
    }

    fn save(&self) {
        let _ = mp_save::save(&self.file, self.tabs.text());
    }

    /// Tab `i` goes in the card.
    fn pick(&mut self, i: usize) -> Task<Message> {
        if i >= self.tabs.list.len() {
            return Task::none();
        }
        if i != self.tabs.shown {
            self.tabs.shown_mut().left = Instant::now();
            self.tabs.shown = i;
        }
        self.save();
        self.show()
    }

    /// The shown tab's page in the card, woken at its address if asleep; the address box
    /// on an empty page.
    fn show(&mut self) -> Task<Message> {
        self.menu = None;
        if !self.ready {
            return Task::none();
        }
        let tab = self.tabs.shown_mut();
        if tab.id.is_none() {
            let url = if tab.blank() { "about:blank".to_string() } else { tab.address.clone() };
            tab.id = engine::open(&url);
            if let Some(id) = tab.id.filter(|_| tab.muted) {
                engine::mute(id, true);
            }
        }
        if let Some(id) = tab.id {
            engine::show(id);
        }
        if self.tabs.shown().blank() {
            self.field = Some(String::new());
            engine::focus(false);
            return operation::focus(address_id());
        }
        self.field = None;
        engine::focus(true);
        Task::none()
    }

    /// Tab `i` closes; the next one shows (`Tabs::close`).
    fn close(&mut self, i: usize) -> Task<Message> {
        if i >= self.tabs.list.len() {
            return Task::none();
        }
        let was = self.tabs.shown;
        if let Some(id) = self.tabs.close(i) {
            engine::close(id);
        }
        self.save();
        if i == was || self.tabs.shown().id.is_none() { self.show() } else { Task::none() }
    }

    /// The window's own tab keys (with Ctrl held); `None`: not one of them.
    fn tab_key(&mut self, key: &Key, shift: bool) -> Option<Task<Message>> {
        let n = self.tabs.list.len();
        match key.as_ref() {
            Key::Named(Named::Tab) => Some(self.pick((self.tabs.shown + if shift { n - 1 } else { 1 }) % n)),
            Key::Character(c) => match c.to_lowercase().as_str() {
                "t" if shift => Some(match self.tabs.reopen() {
                    Some(i) => self.pick(i),
                    None => Task::none(),
                }),
                "t" => {
                    let i = self.tabs.insert(n, Tab::new(""));
                    Some(self.pick(i))
                }
                "w" => Some(self.close(self.tabs.shown)),
                "s" => {
                    self.folded = !self.folded;
                    Some(Task::none())
                }
                "9" => Some(self.pick(n - 1)),
                d => d.parse::<usize>().ok().filter(|d| (1..=8).contains(d)).map(|d| self.pick(d - 1)),
            },
            _ => None,
        }
    }

    /// Awake tabs unseen for `tabs::SLEEP` and quiet sleep.
    fn naps(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.nap_checked) < NAP_CHECK {
            return;
        }
        self.nap_checked = now;
        self.sleep(self.tabs.sleepy(now, tabs::SLEEP));
    }

    /// Tabs `which` sleep: their pages close, their places stay.
    fn sleep(&mut self, which: Vec<usize>) {
        for i in which {
            let tab = &mut self.tabs.list[i];
            if let Some(id) = tab.id.take() {
                engine::close(id);
                tab.sound.clear();
            }
        }
    }

    /// Reads what the awake tabs cost, every `meter::EVERY`, while the card shows.
    fn measure(&mut self) {
        let now = Instant::now();
        if self.folded || !self.meter.due(now) {
            return;
        }
        self.meter.read(now);
        let awake: HashSet<engine::Id> = self.tabs.list.iter().filter_map(|t| t.id).collect();
        self.renderers.retain(|id, _| awake.contains(id));
        self.stats = self.renderers.iter().filter_map(|(id, clients)| Some((*id, self.meter.of(clients)?))).collect();
    }

    /// What a page told us.
    fn heard(&mut self, event: engine::Event) -> Task<Message> {
        use engine::Event as E;
        let at = |tabs: &Tabs, id| tabs.at(id);
        match event {
            E::Ready => {
                self.ready = true;
                return self.show();
            }
            E::Title(id, t) => {
                if let Some(i) = at(&self.tabs, id) {
                    self.tabs.list[i].title = t;
                    self.save();
                }
            }
            E::Address(id, a) => {
                if let Some(i) = at(&self.tabs, id) {
                    self.tabs.list[i].address = a;
                    self.save();
                }
            }
            E::Opened { id, from, shown } => {
                let place = at(&self.tabs, from).map_or(self.tabs.list.len(), |i| i + 1);
                let mut tab = Tab::new("");
                (tab.id, tab.from) = (Some(id), Some(from));
                let i = self.tabs.insert(place, tab);
                return if shown { self.pick(i) } else { Task::none() };
            }
            // Loaded at once, also unseen (a background tab is ready when picked).
            E::OpenUrl { from, url, shown } => {
                let place = at(&self.tabs, from).map_or(self.tabs.list.len(), |i| i + 1);
                let mut tab = Tab::new(&url);
                (tab.id, tab.from) = (engine::open(&url), Some(from));
                let i = self.tabs.insert(place, tab);
                self.save();
                return if shown { self.pick(i) } else { Task::none() };
            }
            // A page that closed itself (a log-in window done): its tab goes.
            E::Closed(id) => {
                if let Some(i) = at(&self.tabs, id) {
                    self.tabs.list[i].id = None;
                    return self.close(i);
                }
            }
            E::Logo { id, width, height, rgba } => {
                if let Some(i) = at(&self.tabs, id) {
                    self.tabs.list[i].logo = Some(iced::widget::image::Handle::from_rgba(width, height, rgba));
                }
            }
            E::Sound { id, frame, on } => {
                if let Some(i) = at(&self.tabs, id) {
                    let sound = &mut self.tabs.list[i].sound;
                    if on {
                        sound.insert(frame);
                    } else {
                        sound.remove(&frame);
                    }
                }
            }
            E::Loading { id, share } => {
                if let Some(i) = at(&self.tabs, id) {
                    self.tabs.list[i].loading = share;
                }
            }
            E::Renderer { id, client } => {
                self.renderers.entry(id).or_default().insert(client);
            }
            E::Cursor(c) => self.cursor = c,
            E::Scrolled { y, full } => {
                let tab = self.tabs.shown_mut();
                (tab.page_y, tab.page_full) = (y, full);
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        let frames = if self.gliding || self.bar.moving(Instant::now()) { window::frames().map(Message::Frame) } else { Subscription::none() };
        Subscription::batch([
            frames,
            Subscription::run(engine::pump).map(|()| Message::Work),
            colours::changes().map(|()| Message::Colours),
            // iced closes the window itself and tells only of the close (Settings' way).
            window::close_events().map(|_| Message::Closed),
            iced::event::listen_with(|event, status, _| match &event {
                Event::Mouse(_) | Event::Keyboard(_) => Some(Message::Input(event, status == iced::event::Status::Captured)),
                Event::Window(window::Event::Focused | window::Event::Unfocused) => Some(Message::Input(event, false)),
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Opened(id) => {
                let hold = window::run(id, |w| {
                    let (Ok(wh), Ok(dh)) = (w.window_handle(), w.display_handle()) else { return false };
                    match (wh.as_raw(), dh.as_raw()) {
                        (RawWindowHandle::Wayland(s), RawDisplayHandle::Wayland(d)) => page::open(d.display.as_ptr(), s.surface.as_ptr()),
                        _ => false,
                    }
                });
                return hold.map(Message::Ready);
            }
            Message::Ready(ok) => {
                if !ok {
                    eprintln!("mp-browser: no Wayland surface for the page");
                    return iced::exit();
                }
                if let Some(card) = self.card {
                    page::place(card.x, card.y);
                    engine::view(card.width, card.height, 1.0);
                }
            }
            Message::Work => {
                let tasks: Vec<_> = engine::work().into_iter().map(|e| self.heard(e)).collect();
                self.naps();
                self.measure();
                return Task::batch(tasks);
            }
            Message::Pick(i) => return self.pick(i),
            Message::Close(i) => return self.close(i),
            Message::Menu(on) => self.menu = on.map(|i| (i, self.pointer)),
            Message::Pin(i, on) => {
                if i < self.tabs.list.len() {
                    self.tabs.pin(i, on);
                    self.save();
                }
                self.menu = None;
            }
            Message::SleepOthers => self.sleep(self.tabs.sleepy(Instant::now(), Duration::ZERO)),
            Message::Mute => {
                let tab = self.tabs.shown_mut();
                tab.muted = !tab.muted;
                if let Some(id) = tab.id {
                    engine::mute(id, tab.muted);
                }
            }
            Message::Zoom(bigger) => {
                if let Some(id) = self.tabs.shown().id {
                    engine::zoom(id, bigger);
                }
            }
            Message::Copy => return iced::clipboard::write(self.tabs.shown().address.clone()),
            Message::Lifted => {}
            Message::Moved(from, to) => {
                let pins = self.tabs.pins();
                self.tabs.move_to(from + pins, to + pins);
                self.save();
            }
            Message::Card(card) => {
                self.card = Some(card);
                page::place(card.x, card.y);
                engine::view(card.width, card.height, 1.0);
            }
            Message::Frame(now) => self.hand_on(now),
            Message::PageTo(y) => {
                // The handle follows the pointer at once; the page's own answer comes after.
                self.tabs.shown_mut().page_y = y;
                engine::scroll_to(y);
            }
            Message::Field(t) => self.field = Some(t),
            Message::Go => {
                if let Some(t) = self.field.take().filter(|t| !t.trim().is_empty()) {
                    engine::go(&target(&t));
                }
                engine::focus(true);
            }
            Message::Colours => {
                self.colours = see::window(colours::load());
                self.glass = search::glass(&self.colours);
                self.stat_pictures = stat_pictures(&self.colours);
                engine::dark(self.colours.dark);
            }
            Message::Input(event, captured) => return self.input(event, captured),
            Message::Closed => return iced::exit(),
        }
        Task::none()
    }

    /// The glide's move since the last frame, handed to the page in whole dots (the
    /// engine takes whole ones), the part of a dot left over kept for the next.
    fn hand_on(&mut self, now: Instant) {
        let at = self.glide.value(now);
        let whole = Vector::new(at.x.trunc(), at.y.trunc());
        let step = whole - self.sent;
        self.sent = whole;
        if step != Vector::ZERO {
            let card = self.card.unwrap_or_default();
            // The glide counts the page's scroll, down positive; the engine's wheel is
            // the other way, as iced's.
            engine::wheel(self.wheel_at.x - card.x, self.wheel_at.y - card.y, self.mods | self.held, -step.x as i32, -step.y as i32);
        }
        self.gliding = self.glide.moving(now);
        if !self.gliding {
            self.glide.set(at - whole);
            self.sent = Vector::ZERO;
        }
    }

    fn mods(&self, m: keyboard::Modifiers) -> u32 {
        let mut f = self.held;
        if m.shift() {
            f |= engine::SHIFT;
        }
        if m.control() {
            f |= engine::CONTROL;
        }
        if m.alt() {
            f |= engine::ALT;
        }
        f
    }

    /// The pointer and keys: ours first (the address box, the window's own keys), the
    /// rest to the page when it is under the pointer or has the keys.
    fn input(&mut self, event: Event, captured: bool) -> Task<Message> {
        let card = self.card.unwrap_or_default();
        let at = |p: Point| (p.x - card.x, p.y - card.y);
        match event {
            Event::Window(window::Event::Focused) => engine::focus(self.field.is_none()),
            Event::Window(window::Event::Unfocused) => engine::focus(false),
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                self.pointer = position;
                let inside = card.contains(position);
                if inside != self.inside {
                    // The bar fades in over the page, as over every list; ask where it is first.
                    self.bar.hover(inside, Instant::now());
                    if inside {
                        engine::measure();
                    }
                }
                if self.field.is_none() && (inside || self.held != 0) {
                    let (x, y) = at(position);
                    engine::mouse_move(x, y, self.mods | self.held, false);
                } else if self.inside {
                    let (x, y) = at(position);
                    engine::mouse_move(x, y, self.mods, true);
                }
                self.inside = inside;
            }
            Event::Mouse(mouse::Event::CursorLeft) if self.inside => {
                let (x, y) = at(self.pointer);
                engine::mouse_move(x, y, self.mods, true);
                self.inside = false;
                self.bar.hover(false, Instant::now());
            }
            Event::Mouse(mouse::Event::ButtonPressed(Button::Back)) => engine::back(),
            Event::Mouse(mouse::Event::ButtonPressed(Button::Forward)) => engine::forward(),
            Event::Mouse(mouse::Event::ButtonPressed(b)) if !captured => {
                if self.field.is_some() && self.tabs.shown().blank() {
                    return Task::none(); // a new tab: the box stays till something is typed
                }
                if self.field.take().is_some() {
                    return Task::none(); // a click off the box puts it away
                }
                if let Some((button, flag)) = button(b).filter(|_| card.contains(self.pointer)) {
                    let clicks = match self.last_click {
                        Some((t, p, last, n)) if last == b && t.elapsed().as_millis() < 400 && p.distance(self.pointer) < 4.0 => (n + 1).min(3),
                        _ => 1,
                    };
                    self.last_click = Some((Instant::now(), self.pointer, b, clicks));
                    self.held |= flag;
                    engine::focus(true);
                    let (x, y) = at(self.pointer);
                    engine::mouse_click(x, y, self.mods | self.held, button, false, clicks);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(b)) => {
                if let Some((button, flag)) = button(b).filter(|(_, f)| self.held & f != 0) {
                    self.held &= !flag;
                    let clicks = self.last_click.map_or(1, |c| c.3);
                    let (x, y) = at(self.pointer);
                    engine::mouse_click(x, y, self.mods | self.held, button, true, clicks);
                }
            }
            // A notch glides as in every list; a touchpad's moves go on at once.
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if self.field.is_none() && card.contains(self.pointer) => {
                let now = Instant::now();
                self.glide.wheel(delta, now);
                self.wheel_at = self.pointer;
                self.hand_on(now);
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => self.mods = self.mods(m) & !self.held,
            Event::Keyboard(keyboard::Event::KeyPressed { key, physical_key, modifiers, text, .. }) => {
                let ctrl = modifiers.control();
                if ctrl && let Some(task) = self.tab_key(&key, modifiers.shift()) {
                    return task;
                }
                match key.as_ref() {
                    Key::Character("l") if ctrl => {
                        let shown = self.tabs.shown();
                        self.field = Some(if shown.blank() { String::new() } else { shown.address.clone() });
                        engine::focus(false);
                        return operation::focus(address_id()).chain(operation::select_all(address_id()));
                    }
                    Key::Named(Named::Escape) if self.field.is_some() && !self.tabs.shown().blank() => {
                        self.field = None;
                        engine::focus(true);
                        return Task::none();
                    }
                    Key::Character("r") if ctrl => return reload(),
                    Key::Named(Named::F5) => return reload(),
                    Key::Named(Named::ArrowLeft) if modifiers.alt() => {
                        engine::back();
                        return Task::none();
                    }
                    Key::Named(Named::ArrowRight) if modifiers.alt() => {
                        engine::forward();
                        return Task::none();
                    }
                    _ => {}
                }
                if self.field.is_none() {
                    let mods = self.mods(modifiers);
                    if let Some((windows, native)) = keys::codes(physical_key) {
                        engine::key(windows, native, false, mods);
                    }
                    if let Some(t) = text.filter(|_| !ctrl) {
                        engine::typed(&t, mods);
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased { physical_key, modifiers, .. }) if self.field.is_none() => {
                if let Some((windows, native)) = keys::codes(physical_key) {
                    engine::key(windows, native, true, self.mods(modifiers));
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn view(&self, _: window::Id) -> Element<'_, Message> {
        let c = self.colours;
        let hole = canvas(Hole { card: self.card, colour: c.surface }).width(Length::Fill).height(Length::Fill);
        let shown = self.tabs.shown();
        // The page's card: the hole the page shows through, in the card's own colour (`engine::start`).
        let page = mouse_area(space().width(Length::Fill).height(Length::Fill)).interaction(interaction(self.cursor));
        let card = stack![measured(page, Message::Card), scroll::over(&self.bar, shown.page_full, shown.page_y, c, Message::PageTo)];
        let body = if self.folded { row![card] } else { row![self.side(), card].spacing(SECTION_GAP) };
        let mut layers = stack![hole, body.padding(drawer::PAD)];
        if let Some(words) = &self.field {
            // The shared search field (Settings', the calendar's), lit: it always has the keys.
            let field = search::field(address_id(), "Enter a web address or search", words, Message::Field, Some(Message::Go), true, Length::Fill, &self.glass, None, &c);
            let boxed = container(ask::bare(field, &c)).width(FIELD);
            let over = self.card.unwrap_or_default();
            layers = layers.push(
                container(boxed)
                    .padding(iced::Padding { left: over.x, top: over.y, right: 0.0, bottom: 0.0 })
                    .width(Length::Fixed(over.x + over.width))
                    .height(Length::Fixed(over.y + over.height))
                    .center_x(Length::Fixed(over.x + over.width))
                    .center_y(Length::Fixed(over.y + over.height)),
            );
        }
        if let Some((i, at)) = self.menu {
            let p = &self.menu_pictures;
            let pinned = self.tabs.list.get(i).is_some_and(|t| t.pinned);
            let entry = |icon: &Pair, label, pick| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked: false, pick });
            let pin = if pinned { entry(&p[1], "Unpin", Message::Pin(i, false)) } else { entry(&p[0], "Pin", Message::Pin(i, true)) };
            let over = self.card.unwrap_or_default();
            let window = Size::new(over.x + over.width + drawer::PAD, over.y + over.height + drawer::PAD);
            layers = layers.push(drop::layer(vec![pin, entry(&p[2], "Close", Message::Close(i))], None, c, at, window, Message::Menu(None)));
        }
        layers.into()
    }

    /// A tab's site logo in one colour (`brands`), in its circle's ink (the pick's `primary`
    /// one too); a pinned square tints it its own way. Drawn once and kept (`Pair::kept`).
    /// shortcut: the kept store empties past 256 pictures (about 60 different sites open);
    /// give the browser its own store if that many show.
    fn brand(&self, t: &Tab) -> Option<Pair> {
        let c = &self.colours;
        brands::find(&t.address).map(|data| Pair::kept(data, ICON_LG, rail::picture_ink(false, c), rail::picture_ink(true, c)))
    }

    /// The shown tab's tools on the watch face's ring (his picks 2026-12-08): pin it (lit
    /// while pinned), sleep the other tabs (greyed when none can), its sound off (lit while
    /// off), zoom in and out (greyed at Chromium's ends), copy its address (greyed on a new tab).
    fn tools(&self) -> Vec<face::Tool<Message>> {
        let (i, shown) = (self.tabs.shown, self.tabs.shown());
        let zoom = |bigger| shown.id.filter(|id| engine::can_zoom(*id, bigger)).map(|_| Message::Zoom(bigger));
        let tool = |mark, lit, on| face::Tool { mark, lit, on };
        vec![
            tool(pic!("bx-pin"), shown.pinned, Some(Message::Pin(i, !shown.pinned))),
            tool(pic!("bx-moon"), false, (!self.tabs.sleepy(Instant::now(), Duration::ZERO).is_empty()).then_some(Message::SleepOthers)),
            tool(pic!("bx-volume-mute"), shown.muted, Some(Message::Mute)),
            tool(pic!("bx-plus-circle"), false, zoom(true)),
            tool(pic!("bx-minus-circle"), false, zoom(false)),
            tool(pic!("bx-link"), false, (!shown.blank()).then_some(Message::Copy)),
        ]
    }

    /// The watch face's edge (his picks 2026-12-08): the browser's memory (its share of what
    /// every program uses), its processor, the shown page's loading, the tabs awake of all;
    /// one not read yet greyed. The pill: the tabs open.
    fn dial(&self) -> face::Face<Message> {
        let gauge = |mark, read: Option<(f32, String)>| {
            let (share, words) = read.map_or((None, "-".to_string()), |(s, w)| (Some(s), w));
            face::Gauge { mark, share, words }
        };
        let all = self.meter.all();
        let (n, loading) = (self.tabs.list.len(), self.tabs.shown().loading);
        let awake = self.tabs.list.iter().filter(|t| t.id.is_some()).count();
        let gauges = [
            gauge(pic!("bx-chip"), all.map(|(m, of, _)| (of, meter::size(m)))),
            gauge(pic!("bx-tachometer"), all.map(|(.., cpu)| (cpu, meter::percent(cpu)))),
            gauge(pic!("bx-loader-lines"), Some((loading, meter::percent(loading)))),
            gauge(pic!("bx-bolt"), Some((awake as f32 / n as f32, format!("{awake}/{n}")))),
        ];
        let pill = face::Pill { mark: pic!("bx-tabs"), words: n.to_string(), widest: widest_count() };
        face::face(self.tools(), gauges, pill, self.colours)
    }

    /// The tabs' card: the watch face on top, then the pinned tabs as logo buttons
    /// (Material's icon buttons, a bar a row), then the rest as Settings' side list rows,
    /// held and dragged into order.
    fn side(&self) -> Element<'_, Message> {
        let c = self.colours;
        let (pins, shown) = (self.tabs.pins(), self.tabs.shown);
        let mut parts = column![].spacing(SECTION_GAP);
        if pins > 0 {
            let bars = self.tabs.list[..pins].chunks(PINS).enumerate().map(|(r, line)| {
                let items = line
                    .iter()
                    .enumerate()
                    .map(|(k, t)| {
                        let i = r * PINS + k;
                        let item = match (self.brand(t), &t.logo) {
                            (Some(pair), _) => bar::picture(&pair, Some(Message::Pick(i))),
                            (None, Some(logo)) => bar::logo(logo.clone(), Some(Message::Pick(i))),
                            (None, None) => bar::words(t.letter().to_uppercase().to_string(), Some(Message::Pick(i))),
                        };
                        item.wrap(move |face| mouse_area(face).on_middle_press(Message::Close(i)).on_right_press(Message::Menu(Some(i))).into())
                    })
                    .collect();
                Bar::new(items, shown.checked_sub(r * PINS).filter(|&k| k < line.len()), &c).across().into()
            });
            parts = parts.push(iced::widget::Column::with_children(bars).spacing(mp_ui::style::SPACE_25));
        }
        // A tab's row (Settings' side list rows, `rail`, his ask 2026-12-08): its logo (its letter
        // till one comes) in the circle, its name, the speaker while it plays; an awake tab's
        // numbers under it (memory, processor, minutes till it sleeps), an asleep one on one line.
        let now = Instant::now();
        let rows = self.tabs.list[pins..].iter().enumerate().map(|(k, t)| {
            let i = pins + k;
            let lit = i == shown;
            let picture: Element<'_, Message> = match (self.brand(t), &t.logo) {
                (Some(pair), _) => image(pair.get(lit)).width(ICON_LG as f32).height(ICON_LG as f32).into(),
                (None, Some(logo)) => image(logo.clone()).width(ICON_LG as f32).height(ICON_LG as f32).into(),
                (None, None) => text(t.letter().to_uppercase().to_string()).size(BODY).color(rail::picture_ink(lit, &c)).into(),
            };
            let p = &self.stat_pictures;
            let mark = |pair: &Pair| image(pair.get(false)).width(ICON_SM as f32).height(ICON_SM as f32);
            let mut top = row![rail::name(t.name(), false, &c)].spacing(SPACE_50).align_y(Alignment::Center);
            if !t.sound.is_empty() {
                top = top.push(mark(&p[3]));
            }
            let second = t.id.map(|id| {
                let stat = self.stats.get(&id);
                let [w_mem, w_cpu, w_min] = slots();
                let slot = |pair: &Pair, words: String, w: f32| row![mark(pair), container(rail::note(words, false, &c)).width(w)].spacing(SPACE_50).align_y(Alignment::Center);
                let dash = || "-".to_string();
                let mut line = row![slot(&p[0], stat.map_or_else(dash, |s| meter::size(s.0)), w_mem), slot(&p[1], stat.map_or_else(dash, |s| meter::percent(s.1)), w_cpu),].spacing(SPACE_100).align_y(Alignment::Center);
                // Minutes till it sleeps: never for the shown one or one playing sound.
                if !lit && t.sound.is_empty() {
                    let left = tabs::SLEEP.saturating_sub(now.duration_since(t.left));
                    line = line.push(slot(&p[2], format!("{}m", left.as_secs().div_ceil(60)), w_min));
                }
                Element::from(line)
            });
            // Bare on the frame, no face; the pick's circle accent (his tries 2026-12-08).
            let face = rail::bare(picture, top, second, lit, Some(Message::Pick(i)), &c).shared();
            mouse_area(face).on_middle_press(Message::Close(i)).on_right_press(Message::Menu(Some(i))).into()
        });
        let list = Reorder::new(rows.collect()).spacing(rail::BETWEEN).lift(c.primary, CORNER_MEDIUM, drag::ROW_LEVEL).on_drag(|_| Message::Lifted, Message::Moved);
        parts = parts.push(scroll::list(list, c).height(Length::Fill));
        // Straight on the window's frame, no card (his ask 2026-12-08, every app's side list);
        // the face fills the column's width, the window edge's gap under it (as in Files).
        container(column![self.dial(), parts].spacing(drawer::PAD)).width(side_width()).height(Length::Fill).into()
    }
}

fn reload() -> Task<Message> {
    engine::reload();
    Task::none()
}

/// A mouse button -> the engine's number and held bit.
fn button(b: Button) -> Option<(i32, u32)> {
    match b {
        Button::Left => Some((0, engine::LEFT_HELD)),
        Button::Middle => Some((1, engine::MIDDLE_HELD)),
        Button::Right => Some((2, engine::RIGHT_HELD)),
        _ => None,
    }
}

fn interaction(c: engine::Cursor) -> mouse::Interaction {
    use engine::Cursor::*;
    use mouse::Interaction as I;
    match c {
        Arrow => I::Idle,
        Hand => I::Pointer,
        Text => I::Text,
        Cross => I::Crosshair,
        Wait => I::Progress,
        Grab => I::Grab,
        Grabbing => I::Grabbing,
        NotAllowed => I::NotAllowed,
        ResizeAcross => I::ResizingHorizontally,
        ResizeUpDown => I::ResizingVertically,
        Move => I::Move,
        Hidden => I::Hidden,
    }
}

/// The window in the frame colour with the card's rounded hole (a section card's corner),
/// where the page shows through from its surface underneath (the page holder).
struct Hole {
    card: Option<Rectangle>,
    colour: Color,
}

impl canvas::Program<Message> for Hole {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let path = canvas::Path::new(|b| {
            b.rectangle(Point::ORIGIN, bounds.size());
            if let Some(card) = self.card {
                b.rounded_rectangle(card.position(), card.size(), SECTION_CORNER.into());
            }
        });
        frame.fill(&path, canvas::Fill { style: canvas::Style::Solid(self.colour), rule: canvas::fill::Rule::EvenOdd });
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::target;

    #[test]
    fn addresses_go_words_search() {
        assert_eq!(target("youtube.com"), "https://youtube.com");
        assert_eq!(target("https://a.b/c"), "https://a.b/c");
        assert_eq!(target("rust iced & co"), "https://duckduckgo.com/?q=rust+iced+%26+co");
    }
}
