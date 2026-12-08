//! mp-browser, "Browser" (M&P Browser plan, `Knowledge/Mortar & Pestle/Plans/M&P Browser.md`):
//! Chromium (the system's `cef`) drawing pages inside our own window, in the Search
//! browser's bare layout (his pick 2026-11-21): a column of tabs on the frame colour and
//! the page as a rounded card beside it, no buttons. The address box shows in the middle
//! of a new tab; Ctrl+L brings it over a page, Esc puts it away. Back / forward: the
//! mouse's side buttons or Alt+Left / Right; reload Ctrl+R or F5.
//!
//! Step 1: one tab. The window leaves the card see-through (`Hole`) and the page is a
//! surface under it (`page`), so the address box draws over the page. Every engine
//! detail lives in `engine` (the seam).
mod engine;
mod keys;
mod page;

use std::time::Instant;

use iced::keyboard::{self, Key, key::Named};
use iced::mouse::{self, Button};
use iced::widget::{Id, canvas, column, container, mouse_area, operation, row, space, stack};
use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Subscription, Task, Theme, Vector, window};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::pill::{self, Highlight};
use mp_ui::style::{BODY, SPACE_100};
use mp_ui::{FONT_TTF, MEDIUM};
use mp_ui::{ask, scroll, search, see};

/// Search's column of tabs (`Metrics.side`, `driceroland/Search` `Design.swift`).
const SIDE: f32 = 232.0;
/// Search's address field, "in both the places it shows up" (`Metrics.fieldWidth`).
const FIELD: f32 = 560.0;
/// The card's distance from the window's edges and the column (Search's `cardGap`).
const CARD_GAP: f32 = SPACE_100;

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
    let folder = mp_ui::desktop::xdg("XDG_DATA_HOME", ".local/share").join("mp-browser").to_string_lossy().into_owned();
    let c = colours::load();
    if !engine::start(&folder, first.as_deref().unwrap_or("about:blank"), refresh(), c.dark, c.surface_container) {
        eprintln!("mp-browser: the engine did not start");
        return Ok(());
    }
    // After the engine's start, which clears the signal mask its threads start with:
    // the shared listener catches the tap wherever it lands (`mp_ui::signals`).
    colours::hold();
    let done = iced::daemon(move || Browser::new(first.is_none()), Browser::update, Browser::view)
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
    title: String,
    address: String,
    cursor: engine::Cursor,
    /// The address box's words while it shows.
    field: Option<String>,
    /// The address box's glass (the shared search field's).
    glass: Pair,
    /// The card's corner: niri's window corner less the card's gap (the even-gap rule).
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
    /// own hidden: how far down the page is (`page_y`) and how long in all (`page_full`).
    bar: scroll::Bar,
    page_y: f32,
    page_full: f32,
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
}

impl Browser {
    fn new(blank: bool) -> (Self, Task<Message>) {
        let (_, open) = window::open(window::Settings { transparent: true, platform_specific: window::settings::PlatformSpecific { application_id: "mp-browser".into(), ..Default::default() }, ..Default::default() });
        let corner = (mp_ui::shape::window_corner() - CARD_GAP).max(0.0);
        let c = see::window(colours::load());
        let state = Browser {
            colours: c,
            card: None,
            title: String::new(),
            address: String::new(),
            cursor: engine::Cursor::Arrow,
            field: blank.then(String::new),
            glass: search::glass(&c),
            corner,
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
            page_y: 0.0,
            page_full: 0.0,
        };
        (state, open.map(Message::Opened))
    }

    fn title(&self, _: window::Id) -> String {
        self.name().into()
    }

    /// The page's name for the tab and the window; an empty page is a new tab.
    fn name(&self) -> &str {
        if self.title.is_empty() || self.address == "about:blank" { "New tab" } else { &self.title }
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
                let focus = if self.field.is_some() { operation::focus(address_id()) } else { Task::none() };
                return Task::batch([hold.map(Message::Ready), focus]);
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
                for event in engine::work() {
                    match event {
                        engine::Event::Title(t) => self.title = t,
                        engine::Event::Address(a) => self.address = a,
                        engine::Event::Cursor(c) => self.cursor = c,
                        engine::Event::Scrolled { y, full } => (self.page_y, self.page_full) = (y, full),
                    }
                }
            }
            Message::Card(card) => {
                self.card = Some(card);
                page::place(card.x, card.y);
                engine::view(card.width, card.height, 1.0);
            }
            Message::Frame(now) => self.hand_on(now),
            Message::PageTo(y) => {
                // The handle follows the pointer at once; the page's own answer comes after.
                self.page_y = y;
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
                if self.field.is_some() && self.address.is_empty() {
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
                match key.as_ref() {
                    Key::Character("l") if ctrl => {
                        self.field = Some(self.address.clone());
                        engine::focus(false);
                        return operation::focus(address_id()).chain(operation::select_all(address_id()));
                    }
                    Key::Named(Named::Escape) if self.field.is_some() && !self.address.is_empty() => {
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
        let hole = canvas(Hole { card: self.card, corner: self.corner, colour: c.surface }).width(Length::Fill).height(Length::Fill);
        // The tabs: the side list's rows on the pill, its block `secondary_container` (on the frame).
        let tab = |lit| column![pill::row(pill::name(self.name(), pill::ink(lit, &c)))];
        let tabs = Highlight::new(tab(false), tab(true), Some(0), None, &c);
        let side = container(tabs).width(SIDE).height(Length::Fill).padding([CARD_GAP, CARD_GAP]);
        let page = mouse_area(space().width(Length::Fill).height(Length::Fill)).interaction(interaction(self.cursor));
        let card = container(stack![measured(page, Message::Card), scroll::over(&self.bar, self.page_full, self.page_y, c, Message::PageTo)]).padding(iced::Padding { top: CARD_GAP, right: CARD_GAP, bottom: CARD_GAP, left: 0.0 });
        let mut layers = stack![hole, row![side, card]];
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
        layers.into()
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

/// The window in the frame colour with the card's rounded hole, where the page shows
/// through from its surface underneath (the page holder).
struct Hole {
    card: Option<Rectangle>,
    corner: f32,
    colour: Color,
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
