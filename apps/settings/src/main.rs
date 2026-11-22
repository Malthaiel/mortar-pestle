//! Settings (Settings Window plan; Keybinds plan step 2): one small window, started on
//! demand (the Start menu's list, the bar's cog, Super+I) and gone when its window closes
//! (Super+Q, or Esc: windows have no title strip since Search Look step 1). A second start
//! brings the open window forward and ends. A side list picks the page: Look (the icon
//! set), Wallpaper (the desktop's picture, `wallpaper.rs`), Keybinds (every desktop
//! shortcut, changed by recording new keys) or Display (the main screen games measure,
//! read by our X bridge).
//! `mp-settings keybinds` opens on Keybinds (with one open, it is told to switch: SIGUSR1);
//! `mp-settings --write-binds` writes niri's shortcut file and ends (at install).

mod inhibit;
mod wallpaper;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use iced::futures::channel::mpsc;
use iced::widget::{Column, Id, column, container, image, mouse_area, row, scrollable, space, stack, text};
use iced::{Alignment, Color, Element, Length, Size, Subscription, Task, keyboard, mouse, window};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::{self, Pair, Set};
use mp_ui::keys::{self, Bind, Combo, Key, Mods};
use mp_ui::pill::Highlight;
use mp_ui::style::{BODY, CONTROL, GAP_1, GAP_2, GAP_3, HEADER, ICON, LINE_TIGHT, PANEL_PAD, ROUND_LARGE, SMALL};
use mp_ui::{FONT_TTF, MEDIUM, ask, drop, keycap, pic, scroll, search};
use serde_json::{Value, json};

/// The window's name to niri (its window rules match it).
const APP_ID: &str = "mp-settings";
/// Noctalia's Settings window size (`settings_window.cpp:58-63`); niri tiles it at its
/// own column width unless a rule floats it.
const SIZE: Size = Size::new(1280.0, 600.0);

fn main() -> iced::Result {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--write-binds") {
        if let Err(e) = keys::write_niri(&keys::desktop()) {
            eprintln!("mp-settings: writing {}: {e}", keys::binds_file().display());
            std::process::exit(1);
        }
        return Ok(());
    }
    let start = if arg.as_deref() == Some("keybinds") { Tab::Keybinds } else { Tab::Look };
    // Freed memory goes back to the system: the Wallpaper page reads each picture whole
    // (tens of MB) on threads of their own before shrinking it (the File Explorer's
    // settings and reason).
    // SAFETY: before any thread starts.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 131_072);
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
    mp_ui::only_our_font();
    colours::hold();
    // SAFETY: this thread's mask only, before any thread starts; they inherit it.
    unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &usr1(), std::ptr::null_mut()) };
    if let Some(open) = open_window() {
        if start == Tab::Keybinds
            && let Some(pid) = open["pid"].as_i64()
        {
            // SAFETY: a signal to the open Settings, which waits for it in `show_keys`.
            unsafe { libc::kill(pid as libc::pid_t, libc::SIGUSR1) };
        }
        niri(json!({ "Action": { "FocusWindow": { "id": open["id"] } } }));
        return Ok(());
    }
    // niri's file kept in step with this build's list (a new build may bring a shortcut).
    if let Err(e) = keys::write_niri(&keys::desktop()) {
        eprintln!("mp-settings: writing {}: {e}", keys::binds_file().display());
    }
    iced::daemon(move || Settings::new(start), Settings::update, Settings::view)
        .title(|_: &Settings, _| "Settings".to_string())
        .subscription(Settings::subscription)
        .style(|s: &Settings, _| iced::theme::Style { background_color: s.colours.ground, text_color: s.colours.ink })
        .settings(iced::Settings { fonts: vec![FONT_TTF.into()], default_font: MEDIUM, default_text_size: BODY.into(), ..Default::default() })
        .run()
}

/// One request on niri's socket (niri-ipc's protocol: one JSON line each way): the
/// reply's `Ok`.
fn niri(request: Value) -> Option<Value> {
    let mut socket = UnixStream::connect(std::env::var_os("NIRI_SOCKET")?).ok()?;
    socket.write_all(format!("{request}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line).ok()?;
    let mut reply: Value = serde_json::from_str(&line).ok()?;
    Some(reply["Ok"].take())
}

/// The open Settings window as niri lists it (`id`, `pid`), if one is open.
fn open_window() -> Option<Value> {
    niri(json!("Windows"))?["Windows"].as_array()?.iter().find(|w| w["app_id"] == APP_ID).cloned()
}

fn usr1() -> libc::sigset_t {
    // SAFETY: sigemptyset fills the set before sigaddset reads it.
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGUSR1);
        set
    }
}

/// One message each time a second `mp-settings keybinds` asks for the Keybinds page.
fn show_keys() -> Subscription<Message> {
    Subscription::run(|| {
        let (mut tx, rx) = mpsc::channel(1);
        std::thread::spawn(move || {
            let set = usr1();
            let mut signal = 0;
            // SAFETY: sigwait reads the set and writes the signal's number.
            while unsafe { libc::sigwait(&set, &mut signal) } == 0 && !tx.is_closed() {
                let _ = tx.try_send(Message::Tab(Tab::Keybinds));
            }
        });
        rx
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Look,
    Wallpaper,
    Keybinds,
    Display,
}

const TABS: [(Tab, &str); 4] = [(Tab::Look, "Look"), (Tab::Wallpaper, "Wallpaper"), (Tab::Keybinds, "Keybinds"), (Tab::Display, "Display")];

/// A screen on the Display page.
struct Screen {
    /// Its plug name as niri and the X bridge know it (`DP-1`).
    name: String,
    /// Its button's words.
    words: String,
}

/// The screens niri shows, by plug name, each worded "3440 x 1440, 240 Hz" (two worded
/// alike: their model names instead).
fn screens() -> Vec<Screen> {
    let outputs = niri(json!("Outputs"));
    let Some(outputs) = outputs.as_ref().and_then(|o| o["Outputs"].as_object()) else { return Vec::new() };
    let mut screens: Vec<(Screen, String)> = outputs
        .iter()
        .filter_map(|(name, o)| {
            let mode = &o["modes"][o["current_mode"].as_u64()? as usize];
            let hz = (mode["refresh_rate"].as_u64()? + 500) / 1000;
            let words = format!("{} x {}, {hz} Hz", mode["width"].as_u64()?, mode["height"].as_u64()?);
            Some((Screen { name: name.clone(), words }, o["model"].as_str().unwrap_or(name).to_owned()))
        })
        .collect();
    screens.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    let alike: Vec<bool> = screens.iter().map(|(s, _)| screens.iter().filter(|(t, _)| t.words == s.words).count() > 1).collect();
    screens.into_iter().zip(alike).map(|((s, model), alike)| if alike { Screen { words: model, ..s } } else { s }).collect()
}

/// The main screen pick: one plug name (`DP-2`); no file = the fastest screen. Our X bridge
/// (`~/Code/xwayland-satellite`, `RunData::main_screen_file`) reads it and watches it.
fn main_screen_file() -> PathBuf {
    colours::config_dir().join("mp-ui/main-screen")
}

/// The size of the screen this window is on (niri: the window, its workspace, that
/// workspace's screen): the Wallpaper page's big picture takes its shape.
fn this_screen() -> Option<(u32, u32)> {
    let me = open_window()?;
    let workspaces = niri(json!("Workspaces"))?;
    let output = workspaces["Workspaces"].as_array()?.iter().find(|w| w["id"] == me["workspace_id"])?["output"].as_str()?.to_owned();
    let size = &niri(json!("Outputs"))?["Outputs"][&output]["logical"];
    Some((size["width"].as_u64()? as u32, size["height"].as_u64()? as u32))
}

fn main_screen() -> Option<String> {
    let name = std::fs::read_to_string(main_screen_file()).ok()?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

fn save_main_screen(name: Option<&str>) -> std::io::Result<()> {
    let file = main_screen_file();
    match name {
        Some(name) => {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(file, format!("{name}\n"))
        }
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            done => done,
        },
    }
}

/// A row taking new keys: the modifiers held so far, and the one held alone (a lone
/// modifier let go by itself is the shortcut, as niri's `release`).
struct Recording {
    row: usize,
    held: Mods,
    alone: Option<&'static str>,
}

/// The box asking before a change.
enum Asking {
    /// `combo` is `other`'s: replace it (`other` left with no key)?
    Clash { row: usize, combo: Combo, other: usize },
    ResetAll,
}

struct Settings {
    colours: Colours,
    /// The saved pick as the apps read it: it moves on the tap, not on the press.
    set: Set,
    window: window::Id,
    tab: Tab,
    binds: Vec<Bind>,
    query: String,
    recording: Option<Recording>,
    asking: Option<Asking>,
    /// The window's link to niri's shortcut inhibitor, made on the first recording.
    link: Option<Arc<inhibit::Link>>,
    tried_link: bool,
    /// niri's shortcuts held back while recording.
    hold: Option<inhibit::Hold>,
    glass: Pair,
    reset: Pair,
    /// The Display page's screens and saved pick, read each time it is picked.
    screens: Vec<Screen>,
    main: Option<String>,
    wall: wallpaper::Page,
}

#[derive(Debug, Clone)]
enum Message {
    Pick(Set),
    /// A main screen picked by plug name; `None` = Fastest.
    MainScreen(Option<String>),
    /// The Wallpaper page: a tile read, the big picture read, a tile clicked, Add
    /// pictures pressed, its Open window done.
    Tile(Option<(PathBuf, image::Handle)>),
    Big(Option<(PathBuf, image::Handle)>),
    Wallpaper(PathBuf),
    AddPictures,
    Added,
    Tab(Tab),
    Query(String),
    Record(usize),
    Linked(Option<Arc<inhibit::Link>>),
    Key(keyboard::Event, window::Id),
    /// The wheel turned down (true) or up while recording.
    Wheel(bool),
    Unfocused,
    Reset(usize),
    AskResetAll,
    ResetAll,
    Replace,
    CancelAsk,
    Colours,
    Closed,
}

impl Settings {
    fn new(tab: Tab) -> (Self, Task<Message>) {
        let platform_specific = window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() };
        let (window, open) = window::open(window::Settings { size: SIZE, platform_specific, ..Default::default() });
        let c = colours::load();
        let settings = Self {
            colours: c,
            set: icon::set(),
            window,
            tab,
            binds: keys::desktop(),
            query: String::new(),
            recording: None,
            asking: None,
            link: None,
            tried_link: false,
            hold: None,
            glass: search::glass(&c),
            reset: reset_arrow(&c),
            screens: Vec::new(),
            main: None,
            wall: wallpaper::Page::default(),
        };
        (settings, open.discard())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // Saved, then every app told, this one too (`Colours`), so the accent shows
            // what the apps read.
            Message::Pick(set) if set != self.set => match icon::save(set) {
                Ok(()) => tap(),
                Err(e) => eprintln!("mp-settings: saving the icon pick: {e}"),
            },
            Message::Pick(_) => {}
            Message::MainScreen(name) if name != self.main => match save_main_screen(name.as_deref()) {
                Ok(()) => self.main = name,
                Err(e) => eprintln!("mp-settings: saving the main screen pick: {e}"),
            },
            Message::MainScreen(_) => {}
            Message::Tab(tab) => {
                self.stop();
                self.tab = tab;
                if tab == Tab::Display {
                    self.screens = screens();
                    self.main = main_screen();
                }
                if tab == Tab::Wallpaper {
                    return self.wall.open(this_screen());
                }
            }
            Message::Tile(got) => return self.wall.tile(got),
            Message::Big(got) => self.wall.big(got),
            Message::Wallpaper(path) => self.wall.pick(path),
            Message::AddPictures => return self.wall.add(),
            Message::Added => return self.wall.added(),
            Message::Query(q) => self.query = q,
            Message::Record(row) => {
                let again = self.recording.as_ref().is_some_and(|r| r.row == row);
                self.stop();
                if again || self.asking.is_some() {
                    return Task::none();
                }
                self.recording = Some(Recording { row, held: Mods::default(), alone: None });
                if let Some(link) = &self.link {
                    self.hold = link.hold();
                } else if !self.tried_link {
                    self.tried_link = true;
                    return window::run(self.window, |w| inhibit::Link::new(w).map(Arc::new)).map(Message::Linked);
                }
            }
            Message::Linked(link) => {
                if link.is_none() {
                    eprintln!("mp-settings: no shortcut inhibitor: niri keeps its own shortcuts while recording");
                }
                self.link = link;
                if let (Some(link), Some(_)) = (&self.link, &self.recording) {
                    self.hold = link.hold();
                }
            }
            Message::Key(event, id) => return self.key(event, id),
            Message::Wheel(down) => {
                if let Some(r) = &self.recording
                    && r.held.any()
                {
                    let combo = Combo { mods: r.held, key: Key::Named(if down { "WheelScrollDown" } else { "WheelScrollUp" }.into()) };
                    self.propose(combo);
                }
            }
            Message::Unfocused => self.stop(),
            Message::Reset(row) => {
                self.stop();
                match self.binds[row].default.clone() {
                    Some(combo) => {
                        self.recording = Some(Recording { row, held: Mods::default(), alone: None });
                        self.propose(combo);
                    }
                    None => self.set_keys(row, None),
                }
            }
            Message::AskResetAll => {
                self.stop();
                self.asking = Some(Asking::ResetAll);
            }
            Message::ResetAll => {
                self.asking = None;
                for b in &mut self.binds {
                    b.keys = b.default.clone();
                }
                self.save();
            }
            Message::Replace => {
                if let Some(Asking::Clash { row, combo, other }) = self.asking.take() {
                    self.binds[other].keys = None;
                    self.set_keys(row, Some(combo));
                }
            }
            Message::CancelAsk => self.asking = None,
            Message::Colours => {
                self.set = icon::reload();
                self.colours = colours::load();
                self.glass = search::glass(&self.colours);
                self.reset = reset_arrow(&self.colours);
                if self.recording.is_none() && self.asking.is_none() {
                    self.binds = keys::desktop();
                }
                if self.tab == Tab::Wallpaper {
                    return self.wall.tapped();
                }
            }
            Message::Closed => return iced::exit(),
        }
        Task::none()
    }

    /// A key while the window has the keyboard: a recording takes it; else Esc shuts the
    /// box, or the window.
    fn key(&mut self, event: keyboard::Event, id: window::Id) -> Task<Message> {
        let Some(r) = self.recording.as_mut() else {
            if let keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. } = event
                && self.asking.take().is_none()
            {
                return window::close(id);
            }
            return Task::none();
        };
        match event {
            keyboard::Event::KeyPressed { key, physical_key, modifiers, repeat: false, .. } => {
                if let Some(alone) = keys::modifier_key(&key) {
                    r.held = Mods::held(modifiers);
                    let mut held = r.held;
                    *match alone {
                        "Mod" => &mut held.sup,
                        "Ctrl" => &mut held.ctrl,
                        "Alt" => &mut held.alt,
                        _ => &mut held.shift,
                    } = true;
                    r.alone = (held.caps().len() == 1).then_some(alone);
                    r.held = held;
                    return Task::none();
                }
                let plain = !Mods::held(modifiers).any();
                match key {
                    keyboard::Key::Named(keyboard::key::Named::Escape) if plain => self.stop(),
                    keyboard::Key::Named(keyboard::key::Named::Backspace) if plain => {
                        let row = r.row;
                        self.set_keys(row, None);
                    }
                    _ => {
                        if let Some(combo) = keys::pressed(&key, physical_key, modifiers) {
                            self.propose(combo);
                        }
                    }
                }
            }
            keyboard::Event::KeyReleased { key, modifiers, .. } => {
                if let Some(alone) = keys::modifier_key(&key) {
                    if r.alone == Some(alone) {
                        self.propose(Combo { mods: Mods::default(), key: Key::Alone(alone) });
                    } else {
                        r.held = Mods::held(modifiers);
                        r.alone = None;
                    }
                }
            }
            keyboard::Event::ModifiersChanged(modifiers) => r.held = Mods::held(modifiers),
            _ => {}
        }
        Task::none()
    }

    /// New keys for the recording row: taken, or a box asking when another row holds them.
    fn propose(&mut self, combo: Combo) {
        let Some(row) = self.recording.as_ref().map(|r| r.row) else { return };
        self.stop();
        match keys::clash(&self.binds, &combo, row) {
            Some(other) => self.asking = Some(Asking::Clash { row, combo, other }),
            None => self.set_keys(row, Some(combo)),
        }
    }

    fn set_keys(&mut self, row: usize, keys: Option<Combo>) {
        self.stop();
        self.binds[row].keys = keys;
        self.save();
    }

    /// Saved, and niri's file written: niri takes it at once.
    fn save(&self) {
        if let Err(e) = keys::save(&self.binds) {
            eprintln!("mp-settings: saving the shortcuts: {e}");
        }
    }

    /// Recording over: niri's shortcuts are its own again.
    fn stop(&mut self) {
        self.recording = None;
        self.hold = None;
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = iced::event::listen_with(|event, _, id| match event {
            iced::Event::Keyboard(k) => Some(Message::Key(k, id)),
            _ => None,
        });
        let mut all = vec![
            window::close_events().map(|_| Message::Closed),
            window::events().filter_map(|(_, e)| matches!(e, window::Event::Unfocused).then_some(Message::Unfocused)),
            colours::changes().map(|()| Message::Colours),
            show_keys(),
            keys,
        ];
        if self.recording.is_some() {
            all.push(iced::event::listen_with(|event, _, _| match event {
                iced::Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } }) if y != 0.0 => Some(Message::Wheel(y < 0.0)),
                _ => None,
            }));
        }
        Subscription::batch(all)
    }

    /// The side list on the left, the page on the right, a box over both while asking.
    fn view(&self, _: window::Id) -> Element<'_, Message> {
        let page = match self.tab {
            Tab::Look => self.look(),
            Tab::Wallpaper => self.wall.view(&self.colours),
            Tab::Keybinds => self.keybinds(),
            Tab::Display => self.display(),
        };
        let both = row![self.side(), container(page).width(Length::Fill).height(Length::Fill)].spacing(PANEL_PAD);
        let both: Element<'_, Message> = container(both).padding(PANEL_PAD).width(Length::Fill).height(Length::Fill).into();
        match self.asking_card() {
            Some(card) => stack![both, ask::over(card, Message::CancelAsk, &self.colours)].into(),
            None => both,
        }
    }

    /// Look, Wallpaper, Keybinds and Display on the sliding pill (`pill::Highlight`, the File Explorer side
    /// list's), as wide as the longer word and its padding.
    fn side(&self) -> Element<'_, Message> {
        let c = self.colours;
        let width = TABS.iter().map(|t| drop::text_width(t.1, iced::advanced::text::Shaping::Advanced)).fold(0.0, f32::max).ceil() + 2.0 * GAP_3;
        let draw = |lit: bool| -> Element<'_, Message> {
            Column::with_children(TABS.iter().map(|&(tab, words)| {
                let cell = container(text(words).size(BODY).line_height(LINE_TIGHT).color(c.ink)).padding([0.0, GAP_3]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center);
                if lit { cell.into() } else { mouse_area(cell).on_press(Message::Tab(tab)).interaction(mouse::Interaction::Pointer).into() }
            }))
            .into()
        };
        let here = TABS.iter().position(|t| t.0 == self.tab);
        container(Highlight::new(draw(false), draw(true), here, None, &c)).width(width).into()
    }

    /// The Look page: its title, then one row, the name and its note on the left, the
    /// two sets on the default button bar on the right, its accent on the saved one.
    fn look(&self) -> Element<'_, Message> {
        let sets = [(Set::Boxicons, "Boxicons"), (Set::Tabler, "Tabler")];
        let choices = sets.iter().map(|&(set, words)| (words, Message::Pick(set))).collect();
        let icons = self.choice_row("Icons", "The pictures on the bar, in the menus and in the apps", choices, sets.iter().position(|&(set, _)| set == self.set));
        column![text("Look").size(HEADER).line_height(LINE_TIGHT).color(self.colours.ink), icons].spacing(GAP_2).into()
    }

    /// The Display page: its title, then the main screen row, Fastest then each screen, its
    /// accent on the pick (on Fastest while the picked screen is not plugged in: the bridge
    /// uses the fastest then).
    fn display(&self) -> Element<'_, Message> {
        let mut choices = vec![("Fastest", Message::MainScreen(None))];
        choices.extend(self.screens.iter().map(|s| (s.words.as_str(), Message::MainScreen(Some(s.name.clone())))));
        let lit = self.main.as_ref().and_then(|main| self.screens.iter().position(|s| &s.name == main)).map_or(0, |i| i + 1);
        let main = self.choice_row("Main screen", "Games open at this screen's size", choices, Some(lit));
        column![text("Display").size(HEADER).line_height(LINE_TIGHT).color(self.colours.ink), main].spacing(GAP_2).into()
    }

    /// One setting: its name and note on the left, its choices on the default button bar on
    /// the right, the accent on `lit` (the saved one).
    fn choice_row<'a>(&self, name: &'a str, note: &'a str, choices: Vec<(&'a str, Message)>, lit: Option<usize>) -> Element<'a, Message> {
        let c = self.colours;
        let word = |words: &'a str| container(text(words).size(BODY).line_height(LINE_TIGHT).color(c.ink)).padding([0.0, GAP_2]).height(bar::SLOT).align_y(Alignment::Center);
        let shown = choices.iter().map(|&(words, _)| word(words).into()).collect();
        let plain = choices.into_iter().map(|(words, pick)| mouse_area(word(words)).on_press(pick).interaction(mouse::Interaction::Pointer).into()).collect();
        let switch = Bar::new(plain, shown, lit, None, &c).across();
        let name = column![text(name).size(BODY).line_height(LINE_TIGHT).color(c.ink), text(note).size(SMALL).line_height(LINE_TIGHT).color(c.muted)].spacing(GAP_1);
        row![container(name).width(Length::Fill), switch].align_y(Alignment::Center).into()
    }

    /// The Keybinds page: its title, the search field, the shortcuts in their groups
    /// (each heading in `faint`, the rows on the hover patch), Reset all under them while
    /// any row is changed.
    fn keybinds(&self) -> Element<'_, Message> {
        let c = self.colours;
        let q = self.query.trim().to_lowercase();
        let shown = |b: &Bind| q.is_empty() || b.name.to_lowercase().contains(&q) || b.group.to_lowercase().contains(&q);
        let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
        for (i, b) in self.binds.iter().enumerate().filter(|(_, b)| shown(b)) {
            match groups.last_mut() {
                Some((g, rows)) if *g == b.group => rows.push(i),
                _ => groups.push((&b.group, vec![i])),
            }
        }
        let list: Element<'_, Message> = if groups.is_empty() {
            container(text("Nothing matches.").size(BODY).color(c.faint)).padding([GAP_2, GAP_3]).into()
        } else {
            Column::with_children(groups.into_iter().map(|(group, rows)| {
                let heading = container(text(group).size(SMALL).line_height(LINE_TIGHT).color(c.faint)).padding([0.0, GAP_3]);
                let rows = Column::with_children(rows.into_iter().map(|i| self.row(i)));
                column![heading, Highlight::hover(rows, &c).corner(ROUND_LARGE)].spacing(GAP_1).into()
            }))
            .spacing(GAP_3)
            .into()
        };
        let field = search::field(Id::new("keybinds-search"), "Search", &self.query, Message::Query, None, !self.query.is_empty(), Length::Fill, &self.glass, &c);
        let mut page = column![text("Keybinds").size(HEADER).line_height(LINE_TIGHT).color(c.ink), field, scroll::styled(scrollable(list).height(Length::Fill), c)].spacing(GAP_2);
        if self.binds.iter().any(Bind::changed) {
            page = page.push(row![space::horizontal(), ask::choice("Reset all", c.wash, c.ink, Message::AskResetAll)]);
        }
        page.into()
    }

    /// One shortcut: its name, its key boxes (or what recording waits for), and the
    /// reset arrow while it differs from how it came. A click records new keys.
    fn row(&self, i: usize) -> Element<'_, Message> {
        let c = self.colours;
        let b = &self.binds[i];
        let recording = self.recording.as_ref().filter(|r| r.row == i);
        let boxes: Element<'_, Message> = match (recording, &b.keys) {
            (Some(r), _) if r.held.any() => row![keycap::caps(&r.held.caps(), &c), keycap::words("Press the new keys", c.muted)].spacing(GAP_2).align_y(Alignment::Center).into(),
            (Some(_), _) => keycap::words("Press the new keys", c.muted),
            (None, Some(k)) => keycap::caps(&k.caps(), &c),
            (None, None) => keycap::words("No key", c.faint),
        };
        // The arrow's room is kept on every row, so the boxes don't move when it shows.
        let reset: Element<'_, Message> = if b.changed() && recording.is_none() {
            mouse_area(image(self.reset.get(false)).width(ICON as f32).height(ICON as f32)).on_press(Message::Reset(i)).interaction(mouse::Interaction::Pointer).into()
        } else {
            space::horizontal().width(ICON as f32).into()
        };
        let line = row![text(b.name.as_str()).size(BODY).line_height(LINE_TIGHT).color(c.ink).width(Length::Fill), boxes, reset].spacing(GAP_3).align_y(Alignment::Center);
        mouse_area(container(line).padding([0.0, GAP_3]).height(CONTROL).width(Length::Fill).align_y(Alignment::Center)).on_press(Message::Record(i)).interaction(mouse::Interaction::Pointer).into()
    }

    /// The box asking before a change: a clash names the row holding the keys; Reset all
    /// asks once for every row.
    fn asking_card(&self) -> Option<Element<'_, Message>> {
        let c = self.colours;
        let cancel = ask::choice("Cancel", Color::TRANSPARENT, c.ink, Message::CancelAsk);
        Some(match self.asking.as_ref()? {
            Asking::Clash { combo, other, .. } => {
                let title = format!("{} is used by {}", combo.caps().join(" + "), self.binds[*other].name);
                let words = format!("Replace it? {} will have no key.", self.binds[*other].name);
                ask::card(title, Some(words), None, vec![cancel, ask::choice("Replace", c.accent, c.on_accent, Message::Replace)], &c)
            }
            Asking::ResetAll => ask::card("Reset all shortcuts?", Some("Every shortcut goes back to the keys it came with.".into()), None, vec![cancel, ask::choice("Reset all", c.accent, c.on_accent, Message::ResetAll)], &c),
        })
    }
}

/// The reset arrow, `muted` as the bar's pictures (`apps/settings/assets/README.md`).
fn reset_arrow(c: &Colours) -> Pair {
    Pair::new(pic!("bx-rotate-ccw", "tb-rotate"), ICON, c.muted, c.ink)
}

/// Every M&P app told to re-read its settings (`mp-theme tap`), this one too.
fn tap() {
    std::thread::spawn(|| {
        if let Err(e) = Command::new("mp-theme").arg("tap").status() {
            eprintln!("mp-settings: mp-theme tap: {e}");
        }
    });
}
