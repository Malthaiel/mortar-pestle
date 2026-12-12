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
//! ones as grey squares over the rest; Ctrl+T / W / Shift+T / Tab / 1-9 / S, a middle
//! click closes, a right click opens the tab's menu. The column is Apple's side list
//! (Apple Look step 3, his picks 2026-12-09): the tabs as `rail::item` rows, the pick on
//! a quiet grey patch, a faint New tab row; the tab's tools (pin, mute, zoom, copy its
//! address, sleep the others, close) in its right-click menu.
mod brands;
mod engine;
mod keys;
mod page;
mod tabs;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::keyboard::{self, Key, key::Named};
use iced::mouse::{self, Button};
use iced::widget::{Id, canvas, column, container, image, mouse_area, operation, space, stack, text};
use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Subscription, Task, Theme, Vector, window};
use mp_ui::REGULAR;
use mp_ui::colours::{self, Colours};
use mp_ui::drag::{self, Reorder};
use mp_ui::drop::{self, Item};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::pic;
use mp_ui::style::{BODY, ICON, apple};
use mp_ui::{card, field, rail, scroll, see, shape};
use tabs::{Tab, Tabs};

/// The tabs' column: Apple's side list row's width (the sheet's `Item with Icon` content,
/// 180 of its 200 side list; Apple wins over Search's 232, his rule).
const SIDE: f32 = 180.0;
/// Pinned tabs (Search's `PinSquare` / `pinCells`, `Side.swift`: Apple's kit has none): at
/// most `PINS` a row, `PIN_GAP` apart (rows too, and under them), `PIN_TALL` tall at most
/// (no taller than wide), corners `PIN_CORNER` and the logo `PIN_LOGO` at that height.
const PINS: usize = 4;
const PIN_GAP: f32 = 4.0;
const PIN_TALL: f32 = 34.0;
const PIN_CORNER: f32 = 9.0;
const PIN_LOGO: u32 = 16;
/// A resting pinned square's grey: Apple's Fills Quaternary (the shown one takes the
/// rows' patch, Fills Primary).
const PIN_FILL: f32 = 0.03;
/// How often the tabs are checked for sleep (the engine wakes us at least once a second).
const NAP_CHECK: Duration = Duration::from_secs(30);
/// A tab row's close cross while the pointer is on it (Search's `Side.swift`, his ask
/// 2026-12-09): a `CROSS` circle of the words at `CROSS_FILL`, the x `CROSS_PICTURE` in
/// the secondary grey, as the row's end piece; a playing tab's speaker moves `CROSS_GAP`
/// before it.
const CROSS: f32 = 15.0;
const CROSS_FILL: f32 = 0.07;
/// Odd, as `CROSS` is: the room either side whole (1), never a half dot that would draw
/// the x a dot to the left (his find 2026-12-09 at 12).
const CROSS_PICTURE: u32 = 13;
const CROSS_GAP: f32 = 8.0;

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
    // Our letters are not in the system's list: added from our folder.
    mp_ui::add_our_font();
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
        .settings(iced::Settings { default_font: REGULAR, default_text_size: BODY.into(), ..Default::default() })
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
    /// The tab under the pointer: its row shows the close cross.
    pointed: Option<usize>,
    pictures: Pictures,
    /// When the tabs were last checked for sleep.
    nap_checked: Instant,
    cursor: engine::Cursor,
    /// The address box's words while it shows.
    field: Option<String>,
    /// The page card's corner: niri's window corner less the card's gap from the window's
    /// edge, so the two curves nest (Search's `Metrics.cardRadius`); read again on each tap.
    corner: f32,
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
}

/// The column's and the tab menu's pictures; each part tints its own (`Pair::tinted`).
struct Pictures {
    pin: Pair,
    unpin: Pair,
    mute: Pair,
    unmute: Pair,
    copy: Pair,
    bigger: Pair,
    smaller: Pair,
    sleep: Pair,
    close: Pair,
    plus: Pair,
    /// The ad blockers' button: on, off on the shown site.
    shield: Pair,
    unshielded: Pair,
}

impl Pictures {
    fn new() -> Self {
        let p = |data| Pair::kept(data, ICON, Color::BLACK, Color::BLACK);
        Pictures {
            pin: p(pic!("bx-pin")),
            unpin: p(pic!("bx-pin-slash-alt")),
            mute: p(pic!("bx-volume-mute")),
            unmute: p(pic!("bx-volume-full")),
            copy: p(pic!("bx-link")),
            bigger: p(pic!("bx-plus-circle")),
            smaller: p(pic!("bx-minus-circle")),
            sleep: p(pic!("bx-moon")),
            close: p(pic!("bx-x")),
            plus: p(pic!("bx-plus")),
            shield: p(pic!("bx-shield")),
            unshielded: p(pic!("bx-x-shield")),
        }
    }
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
    /// A tab middle-clicked, or Close Tab in its menu.
    Close(usize),
    /// The pointer came onto (true) or left (false) tab `i`.
    Pointed(usize, bool),
    Menu(Option<usize>),
    Pin(usize, bool),
    /// The New tab row pressed.
    NewTab,
    /// A tab held to drag (the lifted copy draws it), then dropped at a new place.
    Lifted,
    Moved(usize, usize),
    /// A tab's menu: every other tab to sleep, its sound off or on, its zoom a step bigger
    /// (`true`) or smaller, its address copied.
    SleepOthers(usize),
    Mute(usize),
    Zoom(usize, bool),
    Copy(usize),
    /// The ad blockers' button pressed on the shown tab's site.
    Blockers(String),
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
            pointed: None,
            pictures: Pictures::new(),
            nap_checked: Instant::now(),
            cursor: engine::Cursor::Arrow,
            corner: page_corner(),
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
                "t" => Some(self.update(Message::NewTab)),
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

    /// The tabs "Sleep Other Tabs" on tab `i`'s menu puts to sleep: every awake quiet one
    /// but it (and the shown one, which never sleeps).
    fn others(&self, i: usize) -> Vec<usize> {
        self.tabs.sleepy(Instant::now(), Duration::ZERO).into_iter().filter(|&k| k != i).collect()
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
            // The switch shows on the shown page at once if it is on that site (Search's).
            E::Flipped(host) => {
                if tabs::host(&self.tabs.shown().address).as_deref() == Some(host.as_str()) {
                    engine::reload();
                }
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
                return Task::batch(tasks);
            }
            Message::Pick(i) => return self.pick(i),
            Message::Pointed(i, on) => {
                if on {
                    self.pointed = Some(i);
                } else if self.pointed == Some(i) {
                    self.pointed = None;
                }
            }
            Message::Close(i) => {
                self.menu = None;
                return self.close(i);
            }
            Message::Menu(on) => self.menu = on.map(|i| (i, self.pointer)),
            Message::NewTab => {
                let i = self.tabs.insert(self.tabs.list.len(), Tab::new(""));
                return self.pick(i);
            }
            // The menu's tools act on the tab it opened on (gone by now: nothing), then it shuts.
            Message::Pin(i, on) => {
                self.menu = None;
                if i < self.tabs.list.len() {
                    self.tabs.pin(i, on);
                    self.save();
                }
            }
            Message::SleepOthers(i) => {
                self.menu = None;
                self.sleep(self.others(i));
            }
            Message::Mute(i) => {
                self.menu = None;
                if let Some(tab) = self.tabs.list.get_mut(i) {
                    tab.muted = !tab.muted;
                    if let Some(id) = tab.id {
                        engine::mute(id, tab.muted);
                    }
                }
            }
            Message::Zoom(i, bigger) => {
                self.menu = None;
                if let Some(id) = self.tabs.list.get(i).and_then(|t| t.id) {
                    engine::zoom(id, bigger);
                }
            }
            Message::Copy(i) => {
                self.menu = None;
                if let Some(tab) = self.tabs.list.get(i) {
                    return iced::clipboard::write(tab.address.clone());
                }
            }
            Message::Blockers(host) => engine::flip_blocking(&host),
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
                self.corner = page_corner();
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
        let hole = canvas(Hole { card: self.card, corner: self.corner, colour: c.surface, edge: c.grey(card::PAGE_EDGE) }).width(Length::Fill).height(Length::Fill);
        let shown = self.tabs.shown();
        // The page's card: the hole the page shows through, in the card's own colour (`engine::start`).
        let page = mouse_area(space().width(Length::Fill).height(Length::Fill)).interaction(interaction(self.cursor));
        let card = stack![measured(page, Message::Card), scroll::over(&self.bar, shown.page_full, shown.page_y, c, Message::PageTo)];
        // Folded, the page alone, its gap from every edge (Search's).
        let body: Element<'_, Message> = if self.folded { container(card).padding(rail::CARD_GAP).into() } else { rail::beside(self.side(), None, card).into() };
        let mut layers = stack![hole, body];
        if let Some(words) = &self.field {
            // Search's address panel (`Omnibox.swift`, his pick 2026-12-09), its middle half
            // `PANEL_LIFT` over the page's (Search's: "dead centre reads as low").
            let boxed = field::panel(address_id(), "Enter a web address or search", words, Message::Field, Message::Go, false, &c);
            let over = self.card.unwrap_or_default();
            layers = layers.push(
                container(boxed)
                    .padding(iced::Padding { left: over.x, top: over.y, right: 0.0, bottom: field::PANEL_LIFT })
                    .width(Length::Fixed(over.x + over.width))
                    .height(Length::Fixed(over.y + over.height))
                    .center_x(Length::Fixed(over.x + over.width))
                    .center_y(Length::Fixed(over.y + over.height)),
            );
        }
        if let Some((i, at)) = self.menu.filter(|(i, _)| *i < self.tabs.list.len()) {
            let over = self.card.unwrap_or_default();
            let window = Size::new(over.x + over.width + rail::CARD_GAP, over.y + over.height + rail::CARD_GAP);
            layers = layers.push(drop::layer(self.menu_items(i), None, c, at, window, Message::Menu(None)));
        }
        layers.into()
    }

    /// Tab `i`'s right-click menu (his picks 2026-12-09: the watch face's tools moved here).
    /// One that can't act now is left out, Apple's rule for right-click menus (the HIG's
    /// Context menus): zoom on an asleep tab or at Chromium's end, Copy Address on a new tab,
    /// Sleep Other Tabs with none to sleep.
    fn menu_items(&self, i: usize) -> Vec<Item<'_, Message>> {
        let (p, t) = (&self.pictures, &self.tabs.list[i]);
        let entry = |icon: &Pair, label, pick| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked: false, pick });
        let mut items = vec![
            if t.pinned { entry(&p.unpin, "Unpin Tab", Message::Pin(i, false)) } else { entry(&p.pin, "Pin Tab", Message::Pin(i, true)) },
            if t.muted { entry(&p.unmute, "Unmute Tab", Message::Mute(i)) } else { entry(&p.mute, "Mute Tab", Message::Mute(i)) },
        ];
        if !t.blank() {
            items.push(entry(&p.copy, "Copy Address", Message::Copy(i)));
        }
        for (bigger, icon, label) in [(true, &p.bigger, "Zoom In"), (false, &p.smaller, "Zoom Out")] {
            if t.id.is_some_and(|id| engine::can_zoom(id, bigger)) {
                items.push(entry(icon, label, Message::Zoom(i, bigger)));
            }
        }
        items.push(Item::Section);
        if !self.others(i).is_empty() {
            items.push(entry(&p.sleep, "Sleep Other Tabs", Message::SleepOthers(i)));
        }
        // Its key at its end (Apple's shortcut column); zoom has no key of ours.
        items.push(entry(&p.close, "Close Tab", Message::Close(i)).keys(&["Ctrl", "W"]));
        items
    }

    /// A tab's site logo in one colour (`brands`), `size`, in the words' ink; drawn once and
    /// kept (`Pair::kept`).
    /// shortcut: the kept store empties past 256 pictures (about 60 different sites open);
    /// give the browser its own store if that many show.
    fn brand(&self, t: &Tab, size: u32) -> Option<image::Handle> {
        brands::find(&t.address).map(|data| Pair::kept(data, size, self.colours.on_surface, self.colours.on_surface).get(false))
    }

    /// A tab's picture at `size`: its site's logo in one colour, else its own logo, else its
    /// letter (till one comes).
    fn picture(&self, t: &Tab, size: u32) -> Element<'_, Message> {
        match self.brand(t, size).or_else(|| t.logo.clone()) {
            Some(logo) => image(logo).width(size as f32).height(size as f32).into(),
            None => text(t.letter().to_uppercase().to_string()).size(apple::BODY.size).font(apple::BODY.font()).color(self.colours.on_surface).into(),
        }
    }

    /// The tabs' column (Apple Look step 3, his picks 2026-12-09): the pinned tabs as grey
    /// squares, then every other tab as Apple's side row (`rail::item`), held and dragged
    /// into order, the pick on the quiet patch, a playing tab's speaker at its end; under
    /// the last, the faint New tab row.
    fn side(&self) -> Element<'_, Message> {
        let c = self.colours;
        let (pins, shown) = (self.tabs.pins(), self.tabs.shown);
        let mut parts = column![].spacing(PIN_GAP);
        if pins > 0 {
            // A lone row keeps 3 places (Search's `pinCells`), so one or two squares stay small.
            let places = if pins <= PINS { pins.max(3.min(PINS)) } else { PINS };
            let wide = (SIDE - (places - 1) as f32 * PIN_GAP) / places as f32;
            let tall = PIN_TALL.min(wide);
            let corner = PIN_CORNER * tall / PIN_TALL;
            let logo = (PIN_LOGO as f32 * tall / PIN_TALL).round() as u32;
            let tile = mp_ui::paint::mix(c.surface, c.on_surface, PIN_FILL);
            let lines = self.tabs.list[..pins].chunks(places).enumerate().map(|(r, line)| {
                let squares = line.iter().enumerate().map(|(k, t)| {
                    let i = r * places + k;
                    let face = if i == shown { rail::patch(&c) } else { tile };
                    let square = mp_ui::press::button(container(self.picture(t, logo)).center(tall), rail::look(face, corner, &c), Some(Message::Pick(i)));
                    on_tab(container(square).width(wide).into(), i)
                });
                iced::widget::Row::with_children(squares).spacing(PIN_GAP).into()
            });
            parts = parts.push(iced::widget::Column::with_children(lines).spacing(PIN_GAP));
        }
        let speaker = self.pictures.unmute.tinted(rail::PICTURE, c.on_surface_variant);
        let rows = self.tabs.list[pins..].iter().enumerate().map(|(k, t)| {
            let i = pins + k;
            let sound: Option<Element<'_, Message>> = (!t.sound.is_empty()).then(|| image(speaker.clone()).width(rail::PICTURE as f32).height(rail::PICTURE as f32).into());
            // Under the pointer the cross takes the row's end, the speaker one place in (Search's).
            let end = if self.pointed == Some(i) {
                let x = image(self.pictures.close.tinted(CROSS_PICTURE, c.secondary_label())).width(CROSS_PICTURE as f32).height(CROSS_PICTURE as f32);
                let cross = mp_ui::press::button(container(x).center(CROSS), rail::look(c.grey(CROSS_FILL), CROSS / 2.0, &c), Some(Message::Close(i))).width(mp_ui::press::Width::Fixed(CROSS));
                // An even slot, so the odd circle sits on whole dots in the row (centred in
                // `ITEM` 28 it would start half a dot down, and the x, a picture, snaps to
                // whole dots: half a dot high in its circle, his find 2026-12-09).
                let cross = container(cross).height(CROSS + 1.0);
                Some(iced::widget::Row::with_children(sound.into_iter().chain([cross.into()])).spacing(CROSS_GAP).align_y(iced::Alignment::Center).into())
            } else {
                sound
            };
            let row = rail::item(self.picture(t, rail::PICTURE), rail::label(t.name(), c.on_surface), end, i == shown, Some(Message::Pick(i)), &c).shared();
            on_tab(row.into(), i)
        });
        let list = Reorder::new(rows.collect()).spacing(rail::APART).lift(rail::patch(&c), rail::CORNER, drag::ROW_LEVEL).on_drag(|_| Message::Lifted, Message::Moved);
        let plus = image(self.pictures.plus.tinted(rail::PICTURE, rail::faint(&c))).width(rail::PICTURE as f32).height(rail::PICTURE as f32);
        let new_tab = rail::item(plus, rail::label("New tab", rail::faint(&c)), None, false, Some(Message::NewTab), &c);
        parts = parts.push(scroll::list(column![list, new_tab].spacing(rail::APART), c).height(Length::Fill));
        // The column's foot (Search's `SideFoot`, `Side.swift`: its buttons at the column's
        // side, 10 from the window's foot): the ad blockers' button (his ask 2026-12-09), on
        // both blockers at once for the shown tab's site; Apple's picture button. A shield
        // while they work there, crossed while off; greyed with no site, or till uBlock has
        // answered (or when it no longer does, see `engine/addons.rs`).
        let host = tabs::host(&self.tabs.shown().address);
        let on = host.as_deref().and_then(engine::blocking);
        let shield = if on == Some(false) { &self.pictures.unshielded } else { &self.pictures.shield };
        let foot = mp_ui::toolbar::button(shield, host.filter(|_| on.is_some()).map(Message::Blockers), &c);
        parts = parts.push(container(foot).padding(iced::Padding { bottom: rail::SIDE_PAD - rail::CARD_GAP, ..iced::Padding::ZERO }));
        // Straight on the window's frame, no card (his ask 2026-12-08, every app's side list).
        container(parts).width(SIDE).height(Length::Fill).into()
    }
}

/// Tab `i`'s face: a middle click closes it, a right click opens its menu.
fn on_tab(face: Element<'_, Message>, i: usize) -> Element<'_, Message> {
    mouse_area(face).on_middle_press(Message::Close(i)).on_right_press(Message::Menu(Some(i))).on_enter(Message::Pointed(i, true)).on_exit(Message::Pointed(i, false)).into()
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
/// The page card's corner (see `Browser::corner`).
fn page_corner() -> f32 {
    (shape::window_corner() - rail::CARD_GAP).max(0.0)
}

/// The window's ground in `colour` with the page card cut out, corners `corner`, and the
/// card's edge: Search's window page (`CardEdge` with the screen's scale, his pick
/// 2026-12-09): a 1 line of the words at `card::PAGE_EDGE` just inside it, on whole dots,
/// no shadow, so the page meets the frame on a sharp line.
struct Hole {
    card: Option<Rectangle>,
    corner: f32,
    colour: Color,
    edge: Color,
}

impl canvas::Program<Message> for Hole {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let path = canvas::Path::new(|b| {
            b.rectangle(Point::ORIGIN, bounds.size());
            if let Some(card) = self.card {
                b.rounded_rectangle(card.position(), card.size(), self.corner.into());
            }
        });
        frame.fill(&path, canvas::Fill { style: canvas::Style::Solid(self.colour), rule: canvas::fill::Rule::EvenOdd });
        if let Some(card) = self.card {
            // The line's middle half a dot in, so it covers the card's outer row of dots.
            let edge = canvas::Path::rounded_rectangle(card.position() + Vector::new(0.5, 0.5), card.size() - Size::new(1.0, 1.0), (self.corner - 0.5).max(0.0).into());
            frame.stroke(&edge, canvas::Stroke::default().with_color(self.edge).with_width(1.0));
        }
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
