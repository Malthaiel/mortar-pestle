//! Settings (Settings Window plan; Keybinds plan step 2): one small window, started on
//! demand (the Start menu's list, the bar's cog, Super+I) and gone when its window closes
//! (Super+Q, or Esc: windows have no title strip since Search Look step 1). A second start
//! brings the open window forward and ends. A side list picks the page: Appearance (the
//! desktop's picture, `wallpaper.rs`, and the terminal knot's colours; the first page;
//! the Wallpaper page until 2026-11-26), Keybinds (every desktop
//! shortcut, changed by recording new keys), Display (the main screen games measure,
//! read by our X bridge), Panels (the desktop's parts a switch takes off,
//! `mp_ui::parts`: the Calendar, Calendar Panel step 6), Voice (voice typing on / off
//! and its model, asked of `mp-voice`: Voice Notes step 3) or Language & region (the
//! clock, temperature and data size picks, `mp_ui::time::region`, and the weather's town,
//! `place.rs`: Caelestia's page, his ask 2026-12-02).
//! `mp-settings <page>` opens on that page (`keybinds`, `voice`...; with one open, only
//! `keybinds` switches it: SIGUSR1);
//! `mp-settings --write-binds` writes niri's shortcut file and ends (at install).

mod inhibit;
mod place;
mod wallpaper;

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use iced::widget::{Column, Id, column, container, image, mouse_area, row, space, stack, text};
use iced::border;
use iced::{Alignment, Element, Length, Size, Subscription, Task, keyboard, mouse, window};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::Pair;
use mp_ui::keys::{self, Bind, Combo, Key, Mods};
use mp_ui::press::{self, Look};
use mp_ui::style::{BODY, SPACE_50, SPACE_100, SPACE_150, SPACE_200, SPACE_25, HEADER, ICON, ICON_LG, LINE_TIGHT, PANEL_PAD, CORNER_FULL, CORNER_MEDIUM, CORNER_EXTRA_LARGE_INCREASED, CORNER_EXTRA_SMALL, DISABLED, SMALL};
use mp_ui::time::region;
use mp_ui::{FONT_TTF, MEDIUM, ask, empty, keycap, parts, pic, scroll, search, see, slider, switch};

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
    let start = TABS.iter().find(|t| arg.as_deref().is_some_and(|a| t.1.eq_ignore_ascii_case(a))).map_or(Tab::Appearance, |t| t.0);
    // Freed memory goes back to the system: the wallpaper section reads each picture whole
    // (tens of MB) on threads of their own before shrinking it (the File Explorer's
    // settings and reason).
    // SAFETY: before any thread starts.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 131_072);
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
    mp_ui::only_our_font();
    colours::hold();
    // A second `mp-settings keybinds` asks the open one for the Keybinds page (below).
    mp_ui::signals::hold(&[libc::SIGUSR1]);
    if let Some(open) = mp_ui::niri::focus(APP_ID) {
        if start == Tab::Keybinds
            && let Some(pid) = open["pid"].as_i64()
        {
            // SAFETY: a signal to the open Settings, which takes it (`mp_ui::signals`).
            unsafe { libc::kill(pid as libc::pid_t, libc::SIGUSR1) };
        }
        return Ok(());
    }
    // niri's file kept in step with this build's list (a new build may bring a shortcut).
    if let Err(e) = keys::write_niri(&keys::desktop()) {
        eprintln!("mp-settings: writing {}: {e}", keys::binds_file().display());
    }
    iced::daemon(move || Settings::new(start), Settings::update, Settings::view)
        .title(|_: &Settings, _| "Settings".to_string())
        .subscription(Settings::subscription)
        .style(|s: &Settings, _| iced::theme::Style { background_color: s.colours.surface_container, text_color: s.colours.on_surface })
        .settings(iced::Settings { fonts: vec![FONT_TTF.into()], default_font: MEDIUM, default_text_size: BODY.into(), ..Default::default() })
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Appearance,
    Keybinds,
    Display,
    Panels,
    Voice,
    Region,
}

/// The side list's pages: name, the note under it (Caelestia's `description`).
const TABS: [(Tab, &str, &str); 6] = [
    (Tab::Appearance, "Appearance", "Wallpaper and colours"),
    (Tab::Keybinds, "Keybinds", "Keyboard shortcuts"),
    (Tab::Display, "Display", "Main screen for games"),
    (Tab::Panels, "Panels", "What the desktop shows"),
    (Tab::Voice, "Voice", "Typing by talking"),
    (Tab::Region, "Language & region", "UI language, weather location, display units"),
];

/// The Language & region page's picks (Caelestia's `LanguageAndRegion.qml` @0e6da61):
/// each button's words and the word it saves (none = no file: Auto, or Decimal).
type Choices = [(&'static str, Option<&'static str>)];
const CLOCK_CHOICES: &Choices = &[("Auto", None), ("12-hour", Some("12")), ("24-hour", Some("24"))];
const DEGREE_CHOICES: &Choices = &[("Auto", None), ("°C", Some("c")), ("°F", Some("f")), ("K", Some("k"))];
const SIZE_CHOICES: &Choices = &[("Binary (KiB, MiB)", Some("binary")), ("Decimal (kB, MB)", None)];
/// The picks' files, in the order `Settings::region` holds their words.
const PICKS: [&str; 3] = [region::CLOCK, region::TEMPERATURE, region::DATA_SIZE];

/// The side list at most this wide, else a third of the window (Caelestia's
/// `Tokens.sizes.nexus.maxNavWidth`, `modules/nexus/Nexus.qml`).
const SIDE_MOST: f32 = 600.0;
/// A Background slider's width: the compare page's he picked from (2026-12-03); Material
/// gives a slider none.
const SLIDER: f32 = 240.0;

/// Each page's picture in the side list, `ink` on its `wash` circle, `on_accent` on the
/// picked page's `accent` one (`apps/settings/assets/README.md`).
fn page_pictures(c: &Colours) -> [Pair; 6] {
    let svgs: [&'static [u8]; 6] = [pic!("bx-image"), pic!("bx-keyboard"), pic!("bx-desktop"), pic!("bx-sidebar"), pic!("bx-microphone"), pic!("bx-globe")];
    svgs.map(|d| Pair::new(d, ICON_LG, c.on_surface, c.on_primary))
}

/// A screen on the Display page.
struct Screen {
    /// Its plug name as niri and the X bridge know it (`DP-1`).
    name: String,
    /// Its own name (`mp_ui::niri::screen_name`): what the pick saves, never the plug.
    id: String,
    /// Its button's words.
    words: String,
}

/// The screens niri shows, by plug name, each worded "3440 x 1440, 240 Hz" (two worded
/// alike: their model names instead).
fn screens() -> Vec<Screen> {
    let outputs = mp_ui::niri::ask("Outputs");
    let Some(outputs) = outputs.as_ref().and_then(|o| o.as_object()) else { return Vec::new() };
    let mut screens: Vec<(Screen, String)> = outputs
        .iter()
        .filter_map(|(name, o)| {
            let mode = &o["modes"][o["current_mode"].as_u64()? as usize];
            let hz = (mode["refresh_rate"].as_u64()? + 500) / 1000;
            let words = format!("{} x {}, {hz} Hz", mode["width"].as_u64()?, mode["height"].as_u64()?);
            Some((Screen { name: name.clone(), words, id: mp_ui::niri::screen_name(o) }, o["model"].as_str().unwrap_or(name).to_owned()))
        })
        .collect();
    screens.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    let alike: Vec<bool> = screens.iter().map(|(s, _)| screens.iter().filter(|(t, _)| t.words == s.words).count() > 1).collect();
    screens.into_iter().zip(alike).map(|((s, model), alike)| if alike { Screen { words: model, ..s } } else { s }).collect()
}

/// The main screen pick: one screen's own name (`Screen::id`; a plug name saved
/// before 2026-11-24 still counts); no file = the fastest screen. Our X bridge
/// (`~/Code/xwayland-satellite`, `RunData::main_screen_file`) reads it and watches it.
fn main_screen_file() -> PathBuf {
    colours::config_dir().join("mp-ui/main-screen")
}

/// The size of the screen this window is on (niri: the window, its workspace, that
/// workspace's screen): the wallpaper section's big picture takes its shape.
fn this_screen() -> Option<(u32, u32)> {
    let me = mp_ui::niri::window(APP_ID, Some(std::process::id()))?;
    let workspaces = mp_ui::niri::ask("Workspaces")?;
    let output = workspaces.as_array()?.iter().find(|w| w["id"] == me["workspace_id"])?["output"].as_str()?.to_owned();
    let size = &mp_ui::niri::ask("Outputs")?[&output]["logical"];
    Some((size["width"].as_u64()? as u32, size["height"].as_u64()? as u32))
}

/// What `mp-voice --models` says (the Voice page): the folders whose change may change it
/// (the models', the pick's), then each model size. mp-voice alone knows what a model is.
#[derive(Debug, Clone)]
struct Models {
    folders: Vec<PathBuf>,
    sizes: Vec<Model>,
}

#[derive(Debug, Clone)]
struct Model {
    /// What `mp-voice --pick` takes.
    word: String,
    /// Fast, Balanced, Best.
    name: String,
    /// Its download, in bytes.
    bytes: u64,
    downloaded: bool,
    picked: bool,
}

/// Asks mp-voice (its `--models` lines: two folders, then a size a line, tab between).
fn models() -> Option<Models> {
    let out = mp_child::child(&mut Command::new("mp-voice")).arg("--models").output();
    let out = out.inspect_err(|e| eprintln!("mp-settings: mp-voice --models: {e}")).ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let mut lines = text.lines();
    let folders = vec![PathBuf::from(lines.next()?), PathBuf::from(lines.next()?)];
    let sizes = lines
        .filter_map(|line| {
            let [word, name, bytes, downloaded, picked] = line.split('\t').collect::<Vec<_>>()[..] else { return None };
            Some(Model { word: word.into(), name: name.into(), bytes: bytes.parse().ok()?, downloaded: downloaded == "1", picked: picked == "1" })
        })
        .collect();
    Some(Models { folders, sizes })
}

/// The terminal knot's colours (his ask 2026-11-26): `tiktok` = the TikTok's own pink and
/// blue; no file = the desktop's accent. `~/Code/dots/knot` reads it at each start.
fn knot_file() -> PathBuf {
    colours::config_dir().join("mp-ui/knot")
}

fn knot_tiktok() -> bool {
    std::fs::read_to_string(knot_file()).is_ok_and(|s| s.trim() == "tiktok")
}

/// How solid the terminals' background is, a whole percent (See-Through Windows plan step
/// 2): mp-theme reads it into foot's colours. None = 100, foot's own: solid.
fn terminal_file() -> PathBuf {
    colours::config_dir().join("mp-ui/terminal-opacity")
}

fn terminal_solid() -> u8 {
    std::fs::read_to_string(terminal_file()).ok().and_then(|s| s.trim().parse().ok()).map_or(100, |n: u8| n.min(100))
}

/// The Background sliders' range, his pick 2026-12-03: below half, niri fades other
/// programs' words past reading. A slider's 0..1 as a whole percent and back.
const LEAST_SOLID: u8 = 50;

fn solid_at(share: f32) -> u8 {
    LEAST_SOLID + (share * f32::from(100 - LEAST_SOLID)).round() as u8
}

/// The ripple size a slider share picks, a whole number in `parts::RIPPLE_SIZES`.
fn ripple_size_at(share: f32) -> u8 {
    let (least, most) = (f32::from(*parts::RIPPLE_SIZES.start()), f32::from(*parts::RIPPLE_SIZES.end()));
    (least + share.clamp(0.0, 1.0) * (most - least)).round() as u8
}

fn share_of(solid: u8) -> f32 {
    f32::from(solid.max(LEAST_SOLID) - LEAST_SOLID) / f32::from(100 - LEAST_SOLID)
}

/// A one-word pick saved: its word in its file, or none = the file gone (the default).
fn save_word(file: PathBuf, word: Option<&str>) -> std::io::Result<()> {
    match word {
        Some(word) => mp_save::save(file, format!("{word}\n")),
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            done => done,
        },
    }
}

fn main_screen() -> Option<String> {
    let name = std::fs::read_to_string(main_screen_file()).ok()?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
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
    window: window::Id,
    tab: Tab,
    /// niri has shown the window (its first focus): the first page is filled then.
    shown: bool,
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
    pages: [Pair; 6],
    /// The Display page's screens and saved pick, read each time it is picked.
    screens: Vec<Screen>,
    main: Option<String>,
    /// The Panels page's Calendar and Right panel switches, read each time it is picked.
    calendar: bool,
    right: bool,
    /// The bar's music ripple on, and how tall its waves grow (`parts::ripple_size`).
    ripple: bool,
    ripple_size: u8,
    wall: wallpaper::Page,
    /// The Appearance page's knot pick (true = TikTok) and how solid the terminals and
    /// other windows are (whole percents), read each time it is picked.
    knot: bool,
    terminal: u8,
    windows: u8,
    /// The Voice page's switch, read each time it is picked.
    voice: bool,
    /// The Voice page's models, asked of mp-voice when it is picked and on each change in
    /// the folders it names; `None` until it answers, or when it doesn't.
    models: Option<Models>,
    /// The Language & region page's saved words (`PICKS`' order) and weather place, read
    /// each time it is picked.
    region: [Option<String>; 3],
    place: place::Place,
    /// The Time zone row's note (`place::zone`), read with them and after a town is picked.
    zone: String,
}

#[derive(Debug, Clone)]
enum Message {
    /// A main screen picked by plug name; `None` = Fastest.
    MainScreen(Option<String>),
    /// The Calendar or the right panel switched on or off (the Panels page).
    Calendar(bool),
    Right(bool),
    Ripple(bool),
    RippleSize(f32),
    /// The knot's colours picked (the Appearance page): true = TikTok.
    Knot(bool),
    /// A Background slider moved (the Appearance page), 0..1: the terminals' or the other
    /// windows'.
    Terminal(f32),
    Windows(f32),
    /// Voice typing switched on or off, a model size picked (its word), mp-voice's answer,
    /// a change in its folders (the Voice page).
    Voice(bool),
    PickModel(String),
    Models(Option<Models>),
    ModelsChanged,
    /// A Language & region pick: its file (`mp_ui::time::region`), the word saved (none =
    /// its default).
    Region(&'static str, Option<&'static str>),
    /// The weather's town box: words typed, the pause after them, Photon's towns for
    /// them, a town picked, its nearest station (letters, town) found (`place.rs`).
    Town(String),
    TownPaused(String),
    Towns(String, Result<Vec<place::Town>, &'static str>),
    PickTown(usize),
    Station(Result<(String, String, bool), &'static str>),
    /// The wallpaper section: a tile read, the big picture read, a tile clicked, Add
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
    Focused,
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
        // See-through (`transparent`): its grounds fade as windows do (`see::window`), its words stay whole.
        let (window, open) = window::open(window::Settings { size: SIZE, platform_specific, transparent: true, ..Default::default() });
        let c = see::window(colours::load());
        let settings = Self {
            colours: c,
            window,
            tab,
            shown: false,
            binds: keys::desktop(),
            query: String::new(),
            recording: None,
            asking: None,
            link: None,
            tried_link: false,
            hold: None,
            glass: search::glass(&c),
            reset: reset_arrow(&c),
            pages: page_pictures(&c),
            screens: Vec::new(),
            main: None,
            calendar: parts::on(parts::CALENDAR),
            right: parts::on(parts::RIGHT),
            ripple: parts::on(parts::RIPPLE),
            ripple_size: parts::ripple_size(),
            wall: wallpaper::Page::default(),
            knot: knot_tiktok(),
            terminal: terminal_solid(),
            windows: see::solid(),
            voice: parts::on(parts::VOICE),
            models: None,
            region: PICKS.map(region::saved),
            place: place::Place::default(),
            zone: String::new(),
        };
        (settings, open.discard())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // The first page is filled as a click on it would, once niri shows the window:
            // the wallpaper section's big picture takes the shape of the screen the window
            // is on (`this_screen`), which niri knows only then, never at `new`.
            Message::Focused if !self.shown => {
                self.shown = true;
                return self.update(Message::Tab(self.tab));
            }
            Message::Focused => {}
            Message::MainScreen(name) if name != self.main => match save_word(main_screen_file(), name.as_deref()) {
                Ok(()) => self.main = name,
                Err(e) => eprintln!("mp-settings: saving the main screen pick: {e}"),
            },
            Message::MainScreen(_) => {}
            // Saved, then every app told (`tap`): the shell makes or drops the left
            // panel's strips on it (Calendar Panel step 6).
            Message::Calendar(on) => match parts::set(parts::CALENDAR, on) {
                Ok(()) => {
                    self.calendar = on;
                    tap();
                }
                Err(e) => eprintln!("mp-settings: saving the calendar switch: {e}"),
            },
            Message::Right(on) => match parts::set(parts::RIGHT, on) {
                Ok(()) => {
                    self.right = on;
                    tap();
                }
                Err(e) => eprintln!("mp-settings: saving the right panel switch: {e}"),
            },
            // The shell's ripple feed reads both again on the tap.
            Message::Ripple(on) => match parts::set(parts::RIPPLE, on) {
                Ok(()) => {
                    self.ripple = on;
                    tap();
                }
                Err(e) => eprintln!("mp-settings: saving the music ripple switch: {e}"),
            },
            // Live while held (his pick): saved and shown at each new whole size.
            Message::RippleSize(share) if ripple_size_at(share) != self.ripple_size => match parts::set_ripple_size(ripple_size_at(share)) {
                Ok(()) => {
                    self.ripple_size = ripple_size_at(share);
                    tap();
                }
                Err(e) => eprintln!("mp-settings: saving the music ripple's size: {e}"),
            },
            Message::RippleSize(_) => {}
            Message::Knot(tiktok) if tiktok != self.knot => match save_word(knot_file(), tiktok.then_some("tiktok")) {
                Ok(()) => self.knot = tiktok,
                Err(e) => eprintln!("mp-settings: saving the knot's colours: {e}"),
            },
            Message::Knot(_) => {}
            // Live while held (his pick): saved and shown at each new whole percent, so a
            // drag end to end runs mp-theme at most 51 times.
            Message::Terminal(share) if solid_at(share) != self.terminal => match mp_save::save(terminal_file(), format!("{}\n", solid_at(share))) {
                Ok(()) => {
                    self.terminal = solid_at(share);
                    theme("terminal");
                }
                Err(e) => eprintln!("mp-settings: saving the terminal's background: {e}"),
            },
            // niri reads its file itself; our apps (this one too) on the tap.
            Message::Windows(share) if solid_at(share) != self.windows => match mp_save::save(see::file(), see::rule(solid_at(share))) {
                Ok(()) => {
                    self.windows = solid_at(share);
                    tap();
                }
                Err(e) => eprintln!("mp-settings: saving the windows' background: {e}"),
            },
            Message::Terminal(_) | Message::Windows(_) => {}
            // Saved, then niri's file written again: off, it leaves Super+V out (the row
            // under `// Part: voice`), so the keys reach the window under them.
            Message::Voice(on) => match parts::set(parts::VOICE, on) {
                Ok(()) => {
                    self.voice = on;
                    self.save_niri();
                }
                Err(e) => eprintln!("mp-settings: saving the voice switch: {e}"),
            },
            // niri starts it, so a download outlives this window; the page shows the pick
            // when mp-voice has saved it (its folders' change).
            Message::PickModel(word) => {
                if let Err(e) = mp_ui::niri::spawn(vec!["mp-voice".into(), "--pick".into(), word]) {
                    eprintln!("mp-settings: starting mp-voice --pick: {e}");
                }
            }
            Message::Models(models) => {
                if models.is_none() {
                    eprintln!("mp-settings: mp-voice gave no model list");
                }
                self.models = models;
            }
            Message::ModelsChanged => return mp_ui::off(models, |m| Message::Models(m.flatten())),
            // Saved, then every app told (`tap`): each reads the picks again on it
            // (`mp_ui::colours::changes`), so the bar's clock and weather change at once.
            Message::Region(pick, word) => match save_word(region::file(pick), word) {
                Ok(()) => {
                    self.region = PICKS.map(region::saved);
                    tap();
                }
                Err(e) => eprintln!("mp-settings: saving the {pick} pick: {e}"),
            },
            Message::Town(q) => return self.place.typed(q),
            Message::TownPaused(q) => return self.place.paused(q),
            Message::Towns(q, found) => self.place.got(&q, found),
            Message::PickTown(i) => return self.place.pick(i),
            Message::Station(got) => {
                if self.place.station(got) {
                    self.zone = place::zone();
                    tap();
                }
            }
            Message::Tab(tab) => {
                self.stop();
                self.tab = tab;
                if tab == Tab::Display {
                    self.screens = screens();
                    self.main = main_screen();
                }
                if tab == Tab::Panels {
                    self.calendar = parts::on(parts::CALENDAR);
                    self.right = parts::on(parts::RIGHT);
                    (self.ripple, self.ripple_size) = (parts::on(parts::RIPPLE), parts::ripple_size());
                }
                if tab == Tab::Voice {
                    self.voice = parts::on(parts::VOICE);
                    return mp_ui::off(models, |m| Message::Models(m.flatten()));
                }
                if tab == Tab::Region {
                    self.region = PICKS.map(region::saved);
                    self.place.read();
                    self.zone = place::zone();
                }
                if tab == Tab::Appearance {
                    self.knot = knot_tiktok();
                    (self.terminal, self.windows) = (terminal_solid(), see::solid());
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
                self.colours = see::window(colours::load());
                self.glass = search::glass(&self.colours);
                self.reset = reset_arrow(&self.colours);
                self.pages = page_pictures(&self.colours);
                if self.recording.is_none() && self.asking.is_none() {
                    self.binds = keys::desktop();
                }
                if self.tab == Tab::Appearance {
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

    /// niri's file written again (a part switched).
    fn save_niri(&self) {
        if let Err(e) = keys::write_niri(&self.binds) {
            eprintln!("mp-settings: writing {}: {e}", keys::binds_file().display());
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
            window::events().filter_map(|(_, e)| match e {
                window::Event::Unfocused => Some(Message::Unfocused),
                window::Event::Focused => Some(Message::Focused),
                _ => None,
            }),
            colours::changes().map(|()| Message::Colours),
            // A second `mp-settings keybinds`: the Keybinds page.
            mp_ui::signals::taps(libc::SIGUSR1).map(|()| Message::Tab(Tab::Keybinds)),
            keys,
        ];
        if let (Tab::Voice, Some(m)) = (self.tab, &self.models) {
            all.push(mp_ui::watch::changes((), m.folders.clone()).map(|()| Message::ModelsChanged));
        }
        if self.recording.is_some() {
            all.push(iced::event::listen_with(|event, _, _| match event {
                iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) if scroll::notches(delta) != 0.0 => Some(Message::Wheel(scroll::notches(delta) < 0.0)),
                _ => None,
            }));
        }
        Subscription::batch(all)
    }

    /// The side list on the left, the page on the right, a box over both while asking.
    fn view(&self, _: window::Id) -> Element<'_, Message> {
        let page = match self.tab {
            Tab::Appearance => self.appearance(),
            Tab::Keybinds => self.keybinds(),
            Tab::Display => self.display(),
            Tab::Panels => self.panels(),
            Tab::Voice => self.voice(),
            Tab::Region => self.region(),
        };
        let both = row![self.side(), container(page).width(Length::FillPortion(2)).height(Length::Fill)].spacing(PANEL_PAD);
        let both: Element<'_, Message> = container(both).padding(PANEL_PAD).width(Length::Fill).height(Length::Fill).into();
        match self.asking_card() {
            Some(card) => stack![both, ask::over(card, Message::CancelAsk, &self.colours)].into(),
            None => both,
        }
    }

    /// Appearance, Keybinds, Display and Panels as Caelestia's settings side list
    /// (`modules/nexus/navpane/NavLocations.qml` @0e6da61, his ask 2026-11-22): a row
    /// each, 4 apart, `raised`, joined (one group: the ends `CORNER_EXTRA_LARGE`, 4 between), the
    /// picked one `wash` and round all over (32); held, each eases to 12. In a row, 16
    /// in: a circle as tall as the words and 1 over each end (`wash`, the picked one's
    /// `accent`) with the page's picture, then its name over its note (`muted`), 12
    /// apart. A third of the window, at most `SIDE_MOST`.
    fn side(&self) -> Element<'_, Message> {
        let c = self.colours;
        let circle = (BODY * LINE_TIGHT + SMALL * LINE_TIGHT).ceil() + 2.0;
        let rows = TABS.iter().zip(&self.pages).enumerate().map(|(i, (&(tab, name, note), picture))| {
            let lit = tab == self.tab;
            let face = if lit { c.primary } else { c.secondary_container };
            let dot = container(image(picture.get(lit)).width(ICON_LG as f32).height(ICON_LG as f32)).center(circle).style(move |_| container::Style { background: Some(face.into()), border: border::rounded(CORNER_FULL), ..Default::default() });
            let words = column![text(name).size(BODY).line_height(LINE_TIGHT).color(c.on_surface), text(note).size(SMALL).line_height(LINE_TIGHT).color(c.on_surface_variant)];
            let inside = row![dot, words].spacing(SPACE_150).align_y(Alignment::Center).width(Length::Fill);
            let rest = if lit { [CORNER_EXTRA_LARGE_INCREASED; 4] } else { press::joined(i, TABS.len(), CORNER_EXTRA_SMALL) };
            let look = Look { face: if lit { c.secondary_container } else { c.surface_container_high }, words: c.on_surface, rest, held: Some([CORNER_MEDIUM; 4]) };
            press::button(inside, look, Some(Message::Tab(tab))).padding(SPACE_200).into()
        });
        container(Column::with_children(rows).spacing(SPACE_50)).width(Length::FillPortion(1)).max_width(SIDE_MOST).into()
    }

    /// One of a page's joined rows (Caelestia's `ConnectedRect`): `raised`, row `i` of
    /// `n`'s corners, what it holds 12 down and 16 across (Caelestia's 12 / 20; 20 is
    /// not in the rulebook), `on` a click on it (its hover patch with it); `None`: a
    /// plain face for a row whose control takes the clicks.
    fn joined<'a>(&self, inside: impl Into<Element<'a, Message>>, i: usize, n: usize, on: Option<Message>) -> Element<'a, Message> {
        let look = Look { face: self.colours.surface_container_high, words: self.colours.on_surface, rest: press::joined(i, n, CORNER_EXTRA_SMALL), held: None };
        press::button(inside, look, on).padding([SPACE_150, SPACE_200]).into()
    }

    /// The Appearance page: its title, then its sections in one scroll (Keybinds' groups):
    /// the wallpaper (`wallpaper.rs`), then the terminal knot's colours under it.
    fn appearance(&self) -> Element<'_, Message> {
        let c = &self.colours;
        let choices = vec![("Accent", Message::Knot(false)), ("TikTok", Message::Knot(true))];
        let knot = self.choice_row("Knot colours", "The knot in each new terminal", choices, Some(self.knot as usize));
        let terminal = self.solid_row(self.terminal, Message::Terminal);
        let terminal = column![self.joined(knot, 0, 2, None), self.joined(terminal, 1, 2, None)].spacing(SPACE_25);
        let windows = self.joined(self.solid_row(self.windows, Message::Windows), 0, 1, None);
        let sections = column![section("Wallpaper", self.wall.view(c), c), section("Terminal", terminal, c), section("Windows", windows, c)].spacing(SPACE_200);
        column![text("Appearance").size(HEADER).line_height(LINE_TIGHT).color(c.on_surface), scroll::list(sections, *c).height(Length::Fill)].spacing(SPACE_100).into()
    }

    /// The Display page: its title, then the main screen row, Fastest then each screen, its
    /// accent on the pick (on Fastest while the picked screen is not plugged in: the bridge
    /// uses the fastest then).
    fn display(&self) -> Element<'_, Message> {
        let mut choices = vec![("Fastest", Message::MainScreen(None))];
        choices.extend(self.screens.iter().map(|s| (s.words.as_str(), Message::MainScreen(Some(s.id.clone())))));
        let lit = self.main.as_ref().and_then(|main| self.screens.iter().position(|s| [&s.id, &s.name].contains(&main))).map_or(0, |i| i + 1);
        let main = self.choice_row("Main screen", "Games open at this screen's size", choices, Some(lit));
        column![text("Display").size(HEADER).line_height(LINE_TIGHT).color(self.colours.on_surface), self.joined(main, 0, 1, None)].spacing(SPACE_100).into()
    }

    /// The Panels page: its title, then a row for each part of the desktop a switch takes
    /// off (`mp_ui::parts`): the Calendar (Calendar Panel step 6), the right panel (Right
    /// Panel Split step 3), the bar's music ripple and its size (Bar Ripple plan, his ask
    /// 2026-12-04), the default switch / slider on the right, the rows joined.
    fn panels(&self) -> Element<'_, Message> {
        let c = &self.colours;
        let calendar = self.setting("Calendar", "The left panel, Super+C and reminders", switch::toggle(self.calendar, c, Message::Calendar(!self.calendar)));
        let right = self.setting("Right panel", "Notes and the browser, from the right edge", switch::toggle(self.right, c, Message::Right(!self.right)));
        let ripple = self.setting("Music ripple", "Waves under the top bar while music plays", switch::toggle(self.ripple, c, Message::Ripple(!self.ripple)));
        let (least, most) = (*parts::RIPPLE_SIZES.start(), *parts::RIPPLE_SIZES.end());
        let share = f32::from(self.ripple_size - least) / f32::from(most - least);
        let size = container(slider::slider(share, c, Message::RippleSize)).width(SLIDER);
        let size = self.setting("Ripple size", "How tall its waves grow", size);
        let rows = column![self.joined(calendar, 0, 4, None), self.joined(right, 1, 4, None), self.joined(ripple, 2, 4, None), self.joined(size, 3, 4, None)].spacing(SPACE_25);
        column![text("Panels").size(HEADER).line_height(LINE_TIGHT).color(c.on_surface), rows].spacing(SPACE_100).into()
    }

    /// The Voice page: voice typing on / off (`mp_ui::parts`), then the model sizes as
    /// joined rows, each its name over Downloaded or its download size, the pick `wash` and
    /// round all over (the side list's picked row); a click picks one (`mp-voice --pick`, which fetches it when
    /// it isn't on the drive, a notice counting up).
    fn voice(&self) -> Element<'_, Message> {
        let c = self.colours;
        // Its keys, read off the row under `// Part: voice`: Keybinds may have moved it.
        let keys = self.binds.iter().find(|b| b.part.as_deref() == Some(parts::VOICE)).and_then(|b| b.keys.as_ref()).map_or("its shortcut".into(), |k| k.caps().join(" + "));
        let typing = self.setting("Voice typing", format!("Hold {keys} and talk; let go and the words are typed"), switch::toggle(self.voice, &c, Message::Voice(!self.voice)));
        let mut page = column![text("Voice").size(HEADER).line_height(LINE_TIGHT).color(c.on_surface), section("Typing", self.joined(typing, 0, 1, None), &c)].spacing(SPACE_100);
        let rows: Element<'_, Message> = match &self.models {
            Some(m) => Column::with_children(m.sizes.iter().enumerate().map(|(i, s)| {
                let note = if s.downloaded { "Downloaded".to_string() } else { region::size(s.bytes) };
                let rest = if s.picked { [CORNER_EXTRA_LARGE_INCREASED; 4] } else { press::joined(i, m.sizes.len(), CORNER_EXTRA_SMALL) };
                let look = Look { face: if s.picked { c.secondary_container } else { c.surface_container_high }, words: c.on_surface, rest, held: None };
                press::button(named(&s.name, note, &c), look, Some(Message::PickModel(s.word.clone()))).padding([SPACE_150, SPACE_200]).into()
            }))
            .spacing(SPACE_25)
            .into(),
            // The alert circle in the rest of the page (the last section).
            None => empty::view(empty::Kind::Error, "No model list from mp-voice.", &c),
        };
        page = page.push(section("Model", rows, &c));
        page.into()
    }

    /// The Language & region page (Caelestia's `LanguageAndRegion.qml` @0e6da61, his ask
    /// 2026-12-02): its sections in one scroll. What our apps can't do yet is there as
    /// Caelestia has it but greyed (his pick): the UI language (our apps are English only)
    /// and system temperatures (nothing shows them). The weather's place is a town search
    /// where Caelestia has a coming-soon card (his pick, `place.rs`), and the time zone,
    /// which Caelestia lacks, follows that town (his pick 2026-12-03): a row saying which.
    fn region(&self) -> Element<'_, Message> {
        let c = self.colours;
        let language = self.greyed("UI language", "The language used in the shell UI", &["Auto", "English"]);
        let units = column![
            self.joined(self.pick_row("Temperature", "Units for weather temperatures", 1, DEGREE_CHOICES), 0, 3, None),
            self.joined(self.greyed("System temperatures", "Units for CPU and GPU temperatures", &["Auto", "°C", "°F", "K"]), 1, 3, None),
            self.joined(self.pick_row("Data sizes", "Units for data sizes", 2, SIZE_CHOICES), 2, 3, None),
        ]
        .spacing(SPACE_25);
        let clock = self.pick_row("Clock format", "How times are shown across the shell", 0, CLOCK_CHOICES);
        let time = column![self.joined(clock, 0, 2, None), self.joined(named("Time zone", self.zone.as_str(), &c), 1, 2, None)].spacing(SPACE_25);
        let sections = column![
            section("Language", self.joined(language, 0, 1, None), &c),
            section("Weather", self.weather_place(), &c),
            section("Units", units, &c),
            section("Time & date", time, &c),
        ]
        .spacing(SPACE_200);
        column![text("Language & region").size(HEADER).line_height(LINE_TIGHT).color(c.on_surface), scroll::list(sections, c).height(Length::Fill)].spacing(SPACE_100).into()
    }

    /// A Language & region pick (`PICKS[i]`): its choices, the accent on the saved word.
    fn pick_row<'a>(&self, name: &'a str, note: &'a str, i: usize, choices: &'static Choices) -> Element<'a, Message> {
        let saved = self.region[i].as_deref();
        let lit = choices.iter().position(|(_, word)| *word == saved);
        self.choice_row(name, note, choices.iter().map(|&(words, word)| (words, Message::Region(PICKS[i], word))).collect(), lit)
    }

    /// A setting our apps can't use yet: Material's disabled look, its words at `DISABLED`
    /// and its buttons greyed (`bar::words` with no message).
    fn greyed<'a>(&self, name: &'a str, note: &'a str, choices: &[&'a str]) -> Element<'a, Message> {
        let mut faded = self.colours;
        faded.on_surface = faded.on_surface.scale_alpha(DISABLED);
        faded.outline = faded.outline.scale_alpha(DISABLED);
        let items = choices.iter().map(|&words| bar::words(words, None)).collect();
        row![named(name, note, &faded), Bar::new(items, None, &self.colours).across()].align_y(Alignment::Center).into()
    }

    /// The weather's place: the Location row (the town picked and its station, the town
    /// search box under it), then the towns found as joined rows, each its name over its
    /// state (a click picks it), then what the box waits on or why it stopped, else
    /// OpenStreetMap's credit (its data's licence asks for it where places show).
    fn weather_place(&self) -> Element<'_, Message> {
        let c = self.colours;
        let p = &self.place;
        let n = 1 + p.found.len();
        let field = search::field(Id::new("region-town"), "Search a town", &p.query, Message::Town, None, !p.query.is_empty(), Length::Fill, &self.glass, &c);
        let mut rows = vec![self.joined(column![named("Location", p.note(), &c), field].spacing(SPACE_100), 0, n, None)];
        rows.extend(p.found.iter().enumerate().map(|(i, t)| self.joined(named(&t.name, t.state.as_str(), &c), i + 1, n, Some(Message::PickTown(i)))));
        let foot = match p.doing {
            Some(place::Doing::Looking) => "Looking up towns",
            Some(place::Doing::Finding) => "Finding the nearest weather station",
            Some(place::Doing::Failed(why)) => why,
            None => "Places from OpenStreetMap",
        };
        let foot = container(text(foot).size(SMALL).line_height(LINE_TIGHT).color(c.outline)).padding([0.0, SPACE_100]);
        column![Column::with_children(rows).spacing(SPACE_25), foot].spacing(SPACE_50).into()
    }

    /// One setting: its choices on the default button bar (`setting`), the accent on
    /// `lit` (the saved one).
    fn choice_row<'a>(&self, name: &'a str, note: &'a str, choices: Vec<(&'a str, Message)>, lit: Option<usize>) -> Element<'a, Message> {
        let items = choices.into_iter().map(|(words, pick)| bar::words(words, Some(pick))).collect();
        self.setting(name, note, Bar::new(items, lit, &self.colours).across())
    }

    /// A Background row (See-Through Windows plan, his picks 2026-12-03): how solid, as
    /// its note, and Material's slider (`SLIDER` wide), right = more solid.
    fn solid_row<'a>(&self, solid: u8, moved: fn(f32) -> Message) -> Element<'a, Message> {
        let slider = container(slider::slider(share_of(solid), &self.colours, moved)).width(SLIDER);
        self.setting("Background", format!("{solid}% solid"), slider)
    }

    /// One setting: its name and note on the left, what changes it on the right.
    fn setting<'a>(&self, name: &'a str, note: impl text::IntoFragment<'a>, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
        row![named(name, note, &self.colours), control.into()].align_y(Alignment::Center).into()
    }

    /// The Keybinds page: its title, the search field, the shortcuts in their groups
    /// (Caelestia's settings sections: a heading `muted` 8 in and 4 over its rows, the
    /// rows joined, the groups 16 apart), Reset all under them while any row is changed.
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
            // The dino in the room the list shows (its scroll fills the page).
            empty::view(empty::Kind::Nothing, "Nothing matches.", &c)
        } else {
            Column::with_children(groups.into_iter().map(|(group, rows)| {
                let n = rows.len();
                let rows = Column::with_children(rows.into_iter().enumerate().map(|(k, i)| self.joined(self.row(i), k, n, Some(Message::Record(i))))).spacing(SPACE_25);
                section(group, rows, &c)
            }))
            .spacing(SPACE_200)
            .into()
        };
        let field = search::field(Id::new("keybinds-search"), "Search", &self.query, Message::Query, None, !self.query.is_empty(), Length::Fill, &self.glass, &c);
        let mut page = column![text("Keybinds").size(HEADER).line_height(LINE_TIGHT).color(c.on_surface), field, scroll::list(list, c).height(Length::Fill)].spacing(SPACE_100);
        if self.binds.iter().any(Bind::changed) {
            page = page.push(row![space::horizontal(), ask::choice("Reset all", ask::Kind::Tonal, Some(Message::AskResetAll), &c)]);
        }
        page.into()
    }

    /// One shortcut: its name, its key boxes (or what recording waits for), and the
    /// reset arrow while it differs from how it came (its joined row: a click records
    /// new keys).
    fn row(&self, i: usize) -> Element<'_, Message> {
        let c = self.colours;
        let b = &self.binds[i];
        let recording = self.recording.as_ref().filter(|r| r.row == i);
        let boxes: Element<'_, Message> = match (recording, &b.keys) {
            (Some(r), _) if r.held.any() => row![keycap::caps(&r.held.caps(), &c), keycap::words("Press the new keys", c.on_surface_variant)].spacing(SPACE_100).align_y(Alignment::Center).into(),
            (Some(_), _) => keycap::words("Press the new keys", c.on_surface_variant),
            (None, Some(k)) => keycap::caps(&k.caps(), &c),
            (None, None) => keycap::words("No key", c.outline),
        };
        // The arrow's room is kept on every row, so the boxes don't move when it shows.
        let reset: Element<'_, Message> = if b.changed() && recording.is_none() {
            mouse_area(image(self.reset.get(false)).width(ICON as f32).height(ICON as f32)).on_press(Message::Reset(i)).interaction(mouse::Interaction::Pointer).into()
        } else {
            space::horizontal().width(ICON as f32).into()
        };
        row![text(b.name.as_str()).size(BODY).line_height(LINE_TIGHT).color(c.on_surface).width(Length::Fill), boxes, reset].spacing(SPACE_150).align_y(Alignment::Center).into()
    }

    /// The box asking before a change: a clash names the row holding the keys; Reset all
    /// asks once for every row.
    fn asking_card(&self) -> Option<Element<'_, Message>> {
        let c = self.colours;
        let cancel = ask::choice("Cancel", ask::Kind::Text, Some(Message::CancelAsk), &c);
        Some(match self.asking.as_ref()? {
            Asking::Clash { combo, other, .. } => {
                let title = format!("{} is used by {}", combo.caps().join(" + "), self.binds[*other].name);
                let words = format!("Replace it? {} will have no key.", self.binds[*other].name);
                ask::card(title, Some(words), None, vec![cancel, ask::choice("Replace", ask::Kind::Filled, Some(Message::Replace), &c)], &c)
            }
            Asking::ResetAll => ask::card("Reset all shortcuts?", Some("Every shortcut goes back to the keys it came with.".into()), None, vec![cancel, ask::choice("Reset all", ask::Kind::Filled, Some(Message::ResetAll), &c)], &c),
        })
    }
}

/// A page's section (Caelestia's settings sections): its heading `muted`, 8 in and 4 over
/// what it holds (Keybinds' groups, the Appearance page's).
fn section<'a>(name: &'a str, body: impl Into<Element<'a, Message>>, c: &Colours) -> Element<'a, Message> {
    let heading = container(text(name).size(SMALL).line_height(LINE_TIGHT).color(c.on_surface_variant)).padding([0.0, SPACE_100]);
    column![heading, body.into()].spacing(SPACE_50).into()
}

/// A row's name over its note, filling the row's width; the note `faint` (Caelestia's rows'
/// `m3outline`).
fn named<'a>(name: &'a str, note: impl text::IntoFragment<'a>, c: &Colours) -> Element<'a, Message> {
    let words = column![text(name).size(BODY).line_height(LINE_TIGHT).color(c.on_surface), text(note).size(SMALL).line_height(LINE_TIGHT).color(c.outline)].spacing(SPACE_50);
    container(words).width(Length::Fill).into()
}

/// The reset arrow, `muted` as the bar's pictures (`apps/settings/assets/README.md`).
fn reset_arrow(c: &Colours) -> Pair {
    Pair::new(pic!("bx-rotate-ccw"), ICON, c.on_surface_variant, c.on_surface)
}

/// Every M&P app told to re-read its settings (`mp-theme tap`), this one too: the
/// Panels page's switches (the shell reads `mp_ui::parts` on it).
fn tap() {
    theme("tap");
}

/// `mp-theme <arg>` off the window's thread, one run at a time: each reads the files as it
/// starts, so the last to run (after the last save) leaves the last pick, whatever order
/// the runs queued in.
fn theme(arg: &'static str) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    std::thread::spawn(move || {
        let _one = ONE.lock();
        if let Err(e) = Command::new("mp-theme").arg(arg).status() {
            eprintln!("mp-settings: mp-theme {arg}: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_slider_reads_back_what_it_saves() {
        for solid in LEAST_SOLID..=100 {
            assert_eq!(solid_at(share_of(solid)), solid);
        }
        assert_eq!((solid_at(0.0), solid_at(1.0)), (50, 100));
        assert_eq!((ripple_size_at(0.0), ripple_size_at(1.0)), (*parts::RIPPLE_SIZES.start(), *parts::RIPPLE_SIZES.end()));
    }
}
