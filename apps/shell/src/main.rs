//! mp-shell: the desktop's always-on parts (M&P Shell plan,
//! `Knowledge/Mortar & Pestle/Plans/M&P Shell.md`). So far: a bar across the top of
//! every screen as a Mac's menu bar (Apple Look step 13, 2026-12-09: 24 tall, no boxes)
//! holding, left, CachyOS's logo and the workspaces, a cell each (`workspaces.rs`);
//! right, only what a Mac's bar shows (Apple Look step 19, his pick 2026-12-11): the
//! weather, the wifi (none on a cable) and the date and time (the Dashboard / Performance page buttons are
//! off the bar till he brings them back). A click on the empty bar as wide as the music
//! box slides the music box down; a click on the logo or the clock opens its menu card
//! under it (`popout.rs`: the power buttons, a month calendar; Apple Look step 11), shut
//! by a click off it or Esc. The tools grow up out of the frame's bottom-right
//! corner on the same sheet (Right Panel Split step 2).
//! niri's Mod+D opens the Start menu (`start.rs`) at the bottom of the mouse's screen;
//! Mod+Shift+D opens the top drawer on Music, its three panels side by side (Dashboard,
//! Music, Performance), sliding to the one picked last (`music/`). Only Music has
//! content yet. The tools record, save the instant replay's clip
//! and take screenshots (`recorder.rs`, `capture.rs`). CPU drawing; nothing runs on a timer except the clock, once a minute
//! (it also asks the weather every 30 minutes, `weather.rs`), the wifi's signal read every 6 s while it is joined (`net.rs`), a recording's clock
//! once a second while one runs (`capture.rs`), and motion while it moves; niri's and the
//! kernel's link events wake it.

mod apps;
// The sound box and its reader left the bar with the speaker (Apple Look step 19, his
// pick 2026-12-11: only what a Mac's bar shows); kept for the Control Center, as
// Bluetooth is. `audio::WIDTH` and `audio::WHEEL` are still read (menu widths, the music
// box's wheel).
#[allow(dead_code, reason = "kept for the Control Center to come")]
mod audio;
// Bluetooth left the bar (Apple Look step 19, his pick 2026-12-11: Apple's font has no
// Bluetooth symbol; a Mac keeps it in Control Center): its reader and box are kept for
// that Control Center, nothing calls them till then.
#[allow(dead_code, reason = "kept for the Control Center to come")]
mod bluetooth;
#[allow(dead_code, reason = "kept for the Control Center to come")]
mod bluetooth_menu;
mod calendar;
mod camera;
mod capture;
mod category;
mod clock;
mod drive;
mod hold;
mod menu;
mod music;
mod net;
mod niri;
mod notices;
mod notices_list;
mod popout;
mod popups;
mod record;
mod recorder;
mod right;
// The Material shapes moved to mp-ui (Revolver Face, its second user); `crate::shapes` kept.
use mp_ui::shapes;
mod share;
mod side;
#[allow(dead_code, reason = "kept for the Control Center to come")]
mod sound;
mod start;
mod weather;
mod workspaces;

use std::collections::{HashMap, HashSet};

use iced::widget::{Space, container, image, mouse_area, row, stack, text};
use iced::window::Id;
use iced::{Center, Color, Element, Fill, Length, Rectangle, Size, Subscription, Task, Theme, border, mouse, theme};
use iced_exwlshell::actions::RegionActionCB;
use iced_exwlshell::daemon;
use iced_exwlshell::redraw::Scope;
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings, OutputOption};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_layer_message;
use iced_wayland_subscriber::shell::{ShellEvent, ShellReceiver};
use iced_wayland_subscriber::{ExWlOutputInfo, OutputId};

// The rulebook, colours, motion, icons, the pill and the font, shared with every app.
use colours::Colours;
use menu::MenuEvent;
use mp_ui::measured::measured;
use mp_ui::pic;
use mp_ui::{BOLD, REGULAR, colours, icon, motion, style, symbol};
use serde_json::json;
use workspaces::Workspaces;

/// The top drawer's panels, left to right as the drawer lays them (Top Strip plan step
/// 3), by name (saved for the one picked last). Their tab row went 2026-11-08 (his ask:
/// the top bar switched them: its page buttons, 2026-11-09, off the bar since 2026-11-22
/// till Dashboard and Performance come back; the shortcut and the empty bar open Music).
const PANELS: [&str; 3] = ["Dashboard", "Music", "Performance"];
/// The panel the music box fills; the others are blank, its size, for now.
const MUSIC_PANEL: usize = 1;

/// The panel picked last (`$XDG_STATE_HOME/mp-shell/panel`, its name), else Music.
fn saved_panel() -> usize {
    let name = std::fs::read_to_string(apps::state("panel")).unwrap_or_default();
    PANELS.iter().position(|n| *n == name.trim()).unwrap_or(MUSIC_PANEL)
}

/// The network's Apple symbol, as Noctalia's `network_display.cpp` picks it, less the
/// cable's: none for a cable in (a Mac's bar shows none; Apple's cable symbol drew as a
/// drive, his pick 2026-12-11), no network, else the wifi. One wifi for every signal band:
/// Apple's font holds one wifi glyph (a Mac greys its weaker arcs, which one ink can't
/// draw; Apple Look step 19).
fn network(n: net::Net) -> Option<char> {
    match n {
        net::Net::Cable => None,
        net::Net::Off => Some(symbol::WIFI_SLASH),
        net::Net::Wifi(_) => Some(symbol::WIFI),
    }
}

/// The speaker, by volume as Noctalia's `audioVolumeGlyph`: muted or at 0%, under
/// 40%, the rest. The music box's playing bar shows the player's volume by them too.
fn speaker_pictures() -> [&'static [u8]; 3] {
    [pic!("bx-volume-mute"), pic!("bx-volume-low"), pic!("bx-volume-full")]
}

/// The weather's sky, in `weather::Sky`'s order: the Apple symbol nearest each of
/// Noctalia's weather glyphs (a cloudy night `cloud.moon.fill`).
const SKY: [char; 9] = [symbol::SUN, symbol::MOON, symbol::CLOUD_SUN, symbol::CLOUD_MOON, symbol::CLOUD, symbol::FOG, symbol::RAIN, symbol::SNOW, symbol::BOLT];

/// Which `speaker_pictures` picture a volume (1.0 = 100%) shows.
fn speaker(volume: f64, muted: bool) -> usize {
    match volume {
        v if muted || (v * 100.0).round() == 0.0 => 0,
        v if v < 0.4 => 1,
        _ => 2,
    }
}

struct Shell {
    colours: Colours,
    pictures: Pictures,
    now: clock::Now,
    weather: weather::Weather,
    /// niri's struts, the frame round the screen (mp-wallpaper draws it in them): the
    /// bar's end boxes and the pop-ups at the edges keep `BAR_GAP` from its inner line,
    /// level with the windows (Search Look step 2, his pick "Level with the windows").
    struts: mp_ui::shape::Struts,
    /// Each screen's strip and menus, so an unplugged screen closes its own.
    screens: HashMap<OutputId, Screen>,
    shell_events: ShellReceiver,
    /// The Start menu while it shows; nothing of it is kept once it has closed.
    start: Option<Start>,
    /// The notices popping up (`notices.rs`), as of their last change.
    popups: Vec<notices::Notice>,
    /// The tools from the bottom-right corner while they show (Right Panel Split step 2),
    /// and each of their lists shown (0 the recordings, 1 the screenshots), kept while the
    /// shell runs (Caelestia's `props`).
    tools: Option<Tools>,
    tools_shown: [bool; 2],
    /// The camera's mode dial (`camera::MODES`), kept while the shell runs.
    tools_mode: usize,
    /// The right panel while it shows (Right Panel Split step 3), what it keeps while
    /// shut, the page its Notes tab shows (kept between starts, `right::saved_page`),
    /// voice into that page on (`right::voice_on`), switched on in Settings
    /// (`mp_ui::parts::RIGHT`), and the page's fonts loaded (on its first open).
    right: Option<right::Panel>,
    right_kept: right::Kept,
    right_page: Option<std::path::PathBuf>,
    voice_page: bool,
    right_on: bool,
    page_fonts: bool,
    /// The bell's list while a sheet shows (`notices_list::Data`, `bell_sync`), whether
    /// it shows (`notices::panel`), and where it was as it last shut, for the next open
    /// (the reopen-as-shut rule, his pick 2026-11-23): the list tells it each layout, as
    /// its state goes with its sheet.
    bell: Option<notices_list::Data>,
    bell_shows: bool,
    bell_kept: std::cell::RefCell<notices_list::Kept>,
    /// The left panel, the calendar, while it shows (Calendar Panel plan step 2); while
    /// shut, where it was, for the next open (`calendar::Kept`).
    calendar: Option<calendar::Panel>,
    calendar_kept: calendar::Kept,
    /// A side panel or the tools on their way to another screen (its edge there): that
    /// screen, once what it keeps has been read off it and it has gone (the music box's
    /// way, his pick 2026-11-24).
    calendar_to: Option<String>,
    tools_to: Option<String>,
    right_to: Option<String>,
    /// The calendar's saved file, read at start and again on each open if it changed.
    calendar_file: calendar::Store,
    /// Where the calendar's reminders have got to.
    reminded: calendar::Reminded,
    /// The left panel's timer (Calendar Timer plan): kept here so it runs with the panel
    /// shut, saved on each change.
    timer: calendar::Timer,
    /// The calendar switched on in Settings (`mp_ui::parts::CALENDAR`, Calendar Panel
    /// step 6): off = no left edge strips, Super+C and the clock menu's days do nothing,
    /// no reminders, its file left as it is. Read at start and on each tap
    /// (`calendar_switched`).
    calendar_on: bool,
    /// The music box: made on its first open, kept after it shuts (as mp-library ran on).
    /// It holds the top drawer (`Music::view`).
    music: Option<music::Music>,
    /// The top drawer's panel shown, or shown last (`PANELS`).
    panel: usize,
    /// What the recorder does (a recording's clock for the panel and the pop-up), and
    capture: capture::Capture,
    /// The share cards, one a screen, while a share waits on them (`share.rs`).
    sharing: Option<Sharing>,
    /// Bar menus' click catchers to close (`pop_shut`; `update` closes them).
    ungrab: Vec<Id>,
    /// Each open program's picture on the bar's workspaces, by its niri `app_id`: where
    /// it sits in `Pictures::programs` (`category.rs`), and its desktop entry's `Name`
    /// (the bar's name item), found once while it is open.
    programs: HashMap<String, (usize, String)>,
    /// Whether the front window was full screen when its menu opened (Enter or Exit Full
    /// Screen; niri tells no full-screen state, `niri::fullscreen` asks).
    front_full: bool,
    /// Lock Screen's keys on the Apple menu (`bind_caps`), read as it opens.
    lock_keys: Vec<&'static str>,
    /// The self-drive's next step while it plays the motions (`drive.rs`).
    drive: Option<usize>,
}

/// The share card while a share waits on it (one, on the screen in use: his pick
/// 2026-11-22): its surface, the windows and screens it offers as it opened, its pictures,
/// the tab shown and the tile picked.
struct Sharing {
    id: Id,
    windows: Vec<Listed>,
    /// niri's screens: its name and the model (the tile's name).
    screens: Vec<(String, String)>,
    /// The bar's program pictures (`category.rs`) and a screen's, at a tile's size (`ink`,
    /// lit `on_accent`); the two tabs' (`muted`, lit `accent`).
    programs: Vec<icon::Pair>,
    screen: icon::Pair,
    tabs: [icon::Pair; 2],
    /// The screen's height over its width (the tiles' faces take its shape), and its height.
    shape: f32,
    room: f32,
    tab: usize,
    picked: Option<capture::Shared>,
}

/// A window the share card lists: niri's id, its name and program picture.
struct Listed {
    id: u64,
    name: String,
    picture: usize,
}

/// The tools while they show (`recorder.rs`): made on open, dropped on close. They are
/// drawn on their screen's sheet, the bar menu's (`Popout::tools`), and join nothing
/// there yet: the bar and its menus no longer hold them (step 3's right panel rests on
/// their top).
struct Tools {
    /// Why they show (the corner's zone, the pointer on them or a menu of theirs, shut on
    /// purpose): the rule every panel shares (`crate::hold`).
    hold: hold::Hold,
    pictures: recorder::Pictures,
    /// niri's name for their screen.
    output: String,
    /// A screenshot or a recording pressed: run once the tools are gone, so the camera
    /// is in neither (his ask 2026-11-27: a recording waits "just like the screenshots");
    /// a recording or a whole-screen shot with the pointer still on the camera runs at once
    /// (`Tool::Aimed`).
    after: Option<capture::Kind>,
    /// The gear whose menu shows (0 the recorder's, 1 the screenshots'), and where each
    /// gear's row was laid out on the sheet (its menu opens under it).
    menu: Option<usize>,
    rows: [Rectangle; 2],
    /// The two lists' files: read on open, the recordings' again when a recording ends.
    saved: [Vec<record::Saved>; 2],
}

impl Tools {
    /// A shot or a recording waiting holds them till the camera has turned and flashed
    /// (his ask 2026-11-28: "make it so the animations always play out fully even if the
    /// mouse leaves"); its `Aimed` shuts them.
    fn open(&self) -> bool {
        self.hold.open(self.after.is_some())
    }
}

/// The date to the time on the bar: 7, so the letters stand his MacBook's 8.5 apart
/// (macOS 27.2.1, measured 2026-12-12); macOS 27's file says 8 (the Apple Sheet's `Menu
/// Bar` `Date and Time` gap; Apple Look step 18), 10 from the macOS 15 picture at step 13.
const DATE_GAP: f32 = 7.0;

/// The bar's words and pictures on a screen: macOS 27's menu bar ink (the Apple Sheet's
/// `Menu Bar` Over Dark / Over Light), white over a dark wallpaper, black at 85% over a
/// light one, picked per screen from the wallpaper (`dark_ground`; Apple Look step 19).
fn bar_ink(dark: bool) -> Color {
    if dark { Color::WHITE } else { Color { a: 0.85, ..Color::BLACK } }
}

/// Whether the wallpaper under a bar `size` wide is dark, by macOS 27.2.1's own menu bar
/// rule (SkyLight's `DesktopEffectsDesktopHasDarkBackgroundInRect`, read off his MacBook
/// 2026-12-12; it replaced the KDE Tahoe project's 15 dots against 0.179): the mean colour
/// of the whole bar strip (full width, the bar's height), `dark_colour`. Read from the
/// picture mp-wallpaper shows (`~/Pictures/Wallpapers/wallpaper-<W>x<H>.xrgb`, 4 bytes a
/// dot, blue green red, rows from the top); none there = dark. shortcut: scale 1 (logical
/// size = the file's dots); read the output's scale if a screen ever runs scaled.
fn dark_ground(size: Size) -> bool {
    use std::io::Read;
    let (w, h) = (size.width as usize, size.height as usize);
    let path = mp_ui::desktop::home().join(format!("Pictures/Wallpapers/wallpaper-{w}x{h}.xrgb"));
    let mut strip = vec![0u8; w * (style::BAR as usize).min(h) * 4];
    if strip.is_empty() || std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut strip)).is_err() {
        return true;
    }
    let mean = |i: usize| strip.iter().skip(i).step_by(4).map(|&v| f64::from(v)).sum::<f64>() / (strip.len() / 4) as f64;
    dark_colour([mean(2), mean(1), mean(0)])
}

/// The Mac's dark-or-light split for a mean colour (0..255 red, green, blue): each made
/// linear (sRGB), weighted 0.2126 / 0.7152 / 0.0722, dark below 0.334 (macOS 27.2.1).
fn dark_colour(rgb: [f64; 3]) -> bool {
    let linear = |v: f64| {
        let c = v / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]) < 0.334
}

/// The bar's own pictures, painted in the colours: drawn on start and again when
/// mp-theme changes them. The bar's items are Apple's symbols (`mp_ui::symbol`, drawn as
/// words in the screen's ink), but for the logo.
struct Pictures {
    /// CachyOS's logo in the Apple logo's place, `LOGO` square, in each bar ink: white,
    /// black (`bar_ink`).
    logo: [image::Handle; 2],
    /// The month's arrows (the clock menu's and the left panel's): back, forward.
    arrows: [image::Handle; 2],
    /// The left panel's own (its tasks and their menu).
    calendar: calendar::Pictures,
    /// The notice cards' arrows, X and bell.
    notices: popups::Pictures,
}

/// The logo's box: his MacBook's Apple item, 34 wide (macOS 27.2.1, measured 2026-12-12:
/// 9 + 16 + 9, its patch 42); the Apple Sheet's `_Menu Bar/Apple Menu` 15 (item 33) before.
const LOGO: u32 = 16;

/// The front window's program name: Apple's `App Name` (the Apple Sheet's `Menu Bar`:
/// SF Pro Heavy 13 / 16, 11 in on its left, 9 on its right; Apple Look step 19), its left
/// room 9: on his MacBook (macOS 27.2.1, measured 2026-12-12) the name's letters start 9.5
/// after the Apple item's end (Apple 10 to 44, its items overlap 1).
const NAME: style::Role = style::Role { weight: iced::font::Weight::ExtraBold, ..style::BAR_TEXT };
const NAME_IN: [f32; 2] = [9.0, 9.0];

/// The window menu's rows, in `window_rows`' order.
const CLOSE: usize = 0;
const FULL_SCREEN: usize = 1;
const FLOAT: usize = 2;
const FULL_WIDTH: usize = 3;

/// The window menu's picks on window `id` (niri's actions by id; Full Width acts on the
/// focused column: the front window's, as it is on the focused workspace, `niri::Desktop`).
fn window_act(id: u64, row: usize) {
    niri::act(match row {
        CLOSE => json!({ "CloseWindow": { "id": id } }),
        FULL_SCREEN => json!({ "FullscreenWindow": { "id": id } }),
        FLOAT => json!({ "ToggleWindowFloating": { "id": id } }),
        _ => json!({ "MaximizeColumn": {} }),
    });
}

/// The Apple menu's picks, in `apple_rows`' order (Apple Look step 20: Apple's Mac User
/// Guide, "What's in the Apple menu on Mac?", macOS 27; the App Store left out, his pick:
/// no store program here).
const ABOUT: usize = 0;
const SETTINGS: usize = 1;
const SLEEP: usize = 2;
const RESTART: usize = 3;
const SHUT_DOWN: usize = 4;
const LOCK: usize = 5;

/// A bar menu's page holding only the room of `drop` rows laid over it (`menu::Bare`).
fn bare_page<M>(rows: &[mp_ui::drop::Item<'_, M>]) -> menu::Bare {
    menu::Bare(Size::new(mp_ui::drop::width(rows) - 2.0 * popout::INSET, mp_ui::drop::height(rows) - 2.0 * popout::INSET))
}

/// A desktop shortcut's keys by its name (`keys/desktop.kdl`'s titles, with his changes),
/// as a menu row shows them at its end; none when it has no key. Read when the menu opens,
/// so a key moved in Settings shows at once. Each key's word is kept once for good: a
/// menu row borrows them (`drop::Item::keys`), and the words are few.
fn bind_caps(name: &str) -> Vec<&'static str> {
    static WORDS: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Some(keys) = mp_ui::keys::desktop().into_iter().find(|b| b.name == name).and_then(|b| b.keys) else { return Vec::new() };
    let mut words = WORDS.lock().unwrap();
    keys.caps()
        .into_iter()
        .map(|w| match words.iter().find(|k| **k == w) {
            Some(k) => *k,
            None => {
                let k: &'static str = Box::leak(w.into_boxed_str());
                words.push(k);
                k
            }
        })
        .collect()
}

impl Pictures {
    fn new(colours: &Colours) -> Self {
        // Material's icon button picture (24, `on_surface_variant`), Material Look app step 4.
        let arrows = [pic!("bx-chevron-left"), pic!("bx-chevron-right")].map(|svg| icon::svg(svg, mp_ui::bar::PICTURE, colours.on_surface_variant));
        Self { logo: [true, false].map(|dark| icon::svg(mp_ui::icon::CACHYOS, LOGO, bar_ink(dark))), arrows, calendar: calendar::Pictures::new(colours), notices: popups::Pictures::new(colours) }
    }
}

/// The open Start menu: its surface and screen, the programs it lists, its own pictures.
struct Start {
    id: Id,
    /// niri's name for the screen it grows out of (the active one at the open).
    output: String,
    apps: Vec<apps::App>,
    /// `start::widest`, read on open.
    width: f32,
    /// What is typed in its search bar.
    query: String,
    /// Not yet placed: its first `Hit` gives the search bar the keys.
    fresh: bool,
    pictures: start::Pictures,
    /// False while it closes; whether its surface holds the keys.
    open: bool,
    keys: bool,
}

/// A bar button that opens a floating panel: the clock, power (the logo) and the front
/// window's menu (its name); the bell's notices list (since Right Panel Split step 1)
/// waits off the bar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pop {
    Clock,
    /// The logo's Apple menu (Apple Look step 20).
    Apple,
    Window,
    /// The notices list: off the bar since Apple Look step 19 (his pick 2026-12-11), kept
    /// till it moves (a Mac opens its notices from the clock).
    Bell,
}

/// The bar's two groups, left to right: the workspaces, the right items (the weather to
/// the clock, a Mac's menu bar extras; Apple Look step 19). The empty bar between them is
/// the music zone.
#[derive(Debug, Clone, Copy)]
enum Group {
    Left = 0,
    Right = 1,
}

struct Screen {
    info: ExWlOutputInfo,
    strip: Id,
    /// The wallpaper under its bar is dark: white words (`dark_ground`, read at its start
    /// and on each colour change, which a wallpaper change brings).
    dark: bool,
    /// Where the bar was laid out.
    strip_at: Rectangle,
    /// The buttons, each with where it was laid out.
    buttons: Vec<(Pop, Button)>,
    /// The bell's list keeps its menu out, pinned (`notices_list::PIN`), till the pin is
    /// pressed again or Esc shuts it (Malthaiel's ask 2026-11-04, the side panel's pin).
    pinned: bool,
    /// Where the bar's two groups were laid out (`Group`), so the empty bar between them
    /// under the music box is its zone (a click there opens the box, Apple Look step 11),
    /// and whether the box was opened so here: it holds the click catcher (`grab`).
    groups: [Rectangle; 2],
    /// Whether the bar's right group was last laid out cut off (`Message::GroupAt`).
    cut: bool,
    music: bool,
    /// The sheet the bar's menu and the side panel are drawn on, while either shows or
    /// closes (`popout.rs`), its width as last asked, and the pointer on the menu.
    menu: Option<Id>,
    sheet_width: f32,
    menu_over: bool,
    /// The bar's menu all the way in (shut, or not opened on this sheet): the sheet goes
    /// once the side panel is gone too.
    menu_in: bool,
    /// The bar menu's click catcher while a menu opened by a click shows (`grab`).
    grab: Option<Id>,
    /// The button whose panel shows, or showed last while it closes.
    shown: Pop,
    /// False while it closes.
    opened: bool,
    /// No pop-ups on its sheet (none came, or all have gone in): the sheet may go
    /// (Caelestia Menus step 4: they grow out of the corner on it, their own box before).
    notices_in: bool,
    /// The right side's hover zones, invisible in niri's gap at the screen's edge: the
    /// right edge (nothing till step 3's right panel), and the bottom edge's right end
    /// (the tools; Windows' `.side-zone` and `.c-corner-zone`,
    /// his picks 2026-11-03 and 2026-11-08, Noctalia Look step 3).
    side_zone: Id,
    corner_zone: Id,
    /// The left panel's: the left edge, the same way (Calendar Panel step 2).
    calendar_zone: Id,
}

impl Screen {
    /// The side panel's room: the screen under the bar.
    fn hole(&self) -> f32 {
        self.size().height - style::BAR
    }

    fn size(&self) -> Size {
        self.info.logical_size.map_or(Size::ZERO, |(w, h)| Size::new(w as f32, h as f32))
    }

    fn button(&mut self, pop: &Pop) -> Option<&mut Button> {
        self.buttons.iter_mut().find(|(p, _)| p == pop).map(|(_, b)| b)
    }

    /// niri's name for the screen (`DP-1`).
    fn output(&self) -> &str {
        self.info.name.as_deref().unwrap_or("")
    }
}

/// A button that opens a floating panel.
#[derive(Default)]
struct Button {
    /// Where it was laid out.
    at: Rectangle,
    over: bool,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Tick,
    /// The timer's next end came (`calendar::Timer::wait`).
    TimerEnd,
    /// The weather's ask back: a reading, or none when it failed.
    Weather(Option<weather::Reading>),
    ScreenAdded(ExWlOutputInfo),
    ScreenRemoved(OutputId),
    StripAt(Id, Rectangle),
    ButtonAt(Id, Pop, Rectangle),
    /// The pointer onto or off a menu button's column (the bar's whole height there).
    ButtonHover(Id, Pop, bool),
    /// A press on a menu button's column: its menu opens, or shuts (`press`).
    ButtonPress(Id, Pop),
    /// A surface closed: a bar menu's click catcher, niri's word of a click off every part
    /// of ours (`grab`), shuts its menu.
    GrabGone(Id),
    /// A group of the bar laid out (`Group`); a click on the music zone (the box opens or
    /// shuts); a click on the bar off every button (an open menu shuts).
    GroupAt(Id, Group, Rectangle),
    MusicPress(Id),
    BarPress,
    /// Esc on a surface: on a sheet, the bar's menu and the side panel there shut.
    PopShut(Id),
    Menu(Id, MenuEvent),
    /// The tools' own (on their screen's sheet, `Popout::tools`): hover, closed; and a
    /// press in them.
    Tools(MenuEvent),
    Tool(recorder::Tool),
    /// The right panel's own word on the sheet (hover, out, closed), a press in it, and
    /// its lists' spots read as it shut.
    RightPanel(MenuEvent),
    Right(right::Msg),
    RightShut(Vec<(iced::widget::Id, iced::Vector)>),
    /// The left panel's own (its sheet, `mp_ui::drawer`), a day picked in it, Super+C.
    Left(mp_ui::drawer::Event),
    /// The Start menu's box's own word (`mp_ui::drawer`): where it takes the pointer, shut.
    StartBox(mp_ui::drawer::Event),
    /// Words typed in the Start menu's search bar.
    StartQuery(String),
    Cal(calendar::Act),
    /// What the left panel keeps, read off it as it shut: its lists' scroll spots. Then
    /// it goes.
    CalShut(Vec<(iced::widget::Id, iced::Vector)>, Option<iced::widget::Id>),
    /// The mouse's Back (or Forward) on a surface (the left panel's walks its steps).
    CalWalk(Id, bool),
    /// A left panel shortcut: small (Super+C, Super+A) or full size (Super+Alt+C,
    /// Super+Shift+A).
    CalendarKey(bool),
    /// niri's windows or workspaces changed.
    Niri,
    /// A cable went in or out, the wifi joined or left, or its signal changed.
    Net,
    /// The wheel on the speaker: the volume up or down by this much.
    Volume(f32),
    /// A middle-click on the speaker: mute or unmute.
    Mute,
    /// A workspace dot clicked (its id).
    Workspace(u64),
    /// niri's Mod+D: the Start menu opens, or closes when open.
    Start,
    /// mp-theme wrote new colours (Super+Shift+L flips dark / light).
    Colours,
    /// A click on one of the shell's surfaces (its id): it closes the Start menu.
    Clicked(Id),
    /// The pointer came onto or left a screen's side-panel hover zone (its id).
    Zone(Id, bool),
    /// A notice came, or a pop-up's state changed (`notices.rs`).
    Notices,
    /// The pop-ups on a screen's sheet (`popout.rs`): all gone in.
    NoticeBox(Id, MenuEvent),
    /// The music box's own messages; the shortcut, over the session bus.
    Music(music::Msg),
    MusicCall(music::bus::Call),
    /// The recorder's settings menu: a setting, or a click off it.
    Capture(capture::Out),
    /// Super+Alt+R: save the instant replay's clip.
    SaveClip,
    /// A share started or stopped waiting on the card (`share.rs`).
    Share,
    /// A share card's pick, by its surface.
    ShareCard(capture::Out),
    /// The box's screenshot, once the panel has gone: its screen, a window to take.
    CaptureRun(capture::Kind, String, Option<u64>),
    /// Time to read what the recorder does (`capture::Capture::ticks`).
    CaptureTick,
    /// `pkill -RTMIN+6 -x mp-shell`: the self-drive starts over (`drive.rs`); its beat.
    DriveStart,
    Drive,
}

fn main() -> Result<(), iced_exwlshell::Error> {
    // Big buffers go back on free, so a cover read on a side thread leaves no glibc
    // arena behind (the service sets the first too); every thread shares one memory
    // pile, so what a helper frees (covers, search answers) the music box reuses after it
    // shuts (Music Tab Redesign step 6, measured in mp-library).
    // SAFETY: plain C calls, before any thread starts.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 131_072);
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
    // Before any thread starts, so they all leave the taps to the shared listener: niri's
    // Super tap (a release bind, `pkill -USR1 -x mp-shell`) opens the Start menu, the left
    // panel's four shortcuts the first spare real-time signals (`left_key`), mp-theme's
    // SIGUSR2 the new colours. (The music box's shortcut and the media keys come over the
    // session bus instead: `music/bus.rs`.)
    mp_ui::signals::hold(&[libc::SIGUSR1, left_key(1), left_key(2), left_key(3), left_key(4), save_key(), drive_key()]);
    colours::hold();
    let (shell_broadcast, shell_events) = iced_wayland_subscriber::shell::channel();
    // After every message the bell's list follows its menu (`bell_sync`): one place for
    // the many ways a menu opens, moves and shuts.
    let update = |shell: &mut Shell, message| {
        let task = shell.update(message);
        shell.bell_sync();
        task
    };
    daemon(move || Shell::new(shell_events.clone()), || "mp-shell".to_string(), update, Shell::view)
        .subscription(Shell::subscription)
        .redraw_scope(redraws)
        // The big music window's name in its title strip (Music Window plan step 2).
        .title(|shell: &Shell, id| shell.music.as_ref().and_then(|m| m.title(id)))
        // See-through unless painted: the menus' curves need it; the strip paints itself.
        .style(|shell: &Shell, _: &Theme| theme::Style { background_color: Color::TRANSPARENT, text_color: shell.colours.on_surface })
        .wl_settings(ExWlSettings { layer_settings: LayerShellSettings { start_mode: StartMode::Background, ..Default::default() }, shell_broadcast, ..Default::default() })
        .default_font(REGULAR)
        // The music box's text (the strip's own sets its size).
        .default_text_size(style::BODY)
        .run()
}

impl Shell {
    fn new(shell_events: ShellReceiver) -> Self {
        // Instant replay starts with the shell (as he set it), off the drawing thread.
        std::thread::spawn(record::sync);
        let colours = colours::load();
        let pictures = Pictures::new(&colours);
        let panel = saved_panel();
        Self {
            colours,
            pictures,
            now: clock::now(),
            weather: weather::Weather::new(),
            struts: mp_ui::shape::struts(),
            screens: HashMap::new(),
            shell_events,
            start: None,
            popups: Vec::new(),
            tools: None,
            tools_shown: [false; 2],
            tools_mode: 0,
            right: None,
            right_kept: right::Kept::default(),
            right_page: right::saved_page(),
            voice_page: right::voice_on(),
            right_on: mp_ui::parts::on(mp_ui::parts::RIGHT),
            page_fonts: false,
            bell: None,
            bell_shows: false,
            bell_kept: Default::default(),
            calendar: None,
            calendar_kept: calendar::Kept::default(),
            calendar_to: None,
            tools_to: None,
            right_to: None,
            calendar_file: calendar::load(),
            reminded: calendar::Reminded::new(),
            timer: calendar::Timer::load(),
            calendar_on: mp_ui::parts::on(mp_ui::parts::CALENDAR),
            music: None,
            panel,
            capture: capture::Capture::new(),
            sharing: None,
            ungrab: Vec::new(),
            programs: HashMap::new(),
            front_full: false,
            lock_keys: Vec::new(),
            drive: None,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        // While the Start menu shows: a click on the shell's own surfaces closes it (a
        // click on a window never reaches it, see `open_start`).
        let popped = self.tools.is_some() || self.right.is_some() || self.calendar.is_some() || self.screens.values().any(|s| s.menu.is_some() && s.opened);
        let clicks = self.start.is_some().then(|| {
            iced::event::listen_with(|event, _, id| match event {
                iced::Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::Clicked(id)),
                _ => None,
            })
        });
        // While the bar's menu or the side panel shows: Esc on their sheet shuts them (it
        // hears keys only while the pointer is on one of them or the bar; Esc typed in the
        // music box leaves them be).
        // The pointer kept per surface for `niri::focus_under`.
        let pop = popped.then(|| {
            iced::event::listen_with(|event, _, id| match event {
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. }) => Some(Message::PopShut(id)),
                iced::Event::Window(iced::window::Event::Closed) => Some(Message::GrabGone(id)),
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    mp_ui::drop::keep_pointer_on(id, position);
                    None
                }
                iced::Event::Mouse(mouse::Event::CursorLeft) => {
                    mp_ui::drop::lose_pointer(id);
                    None
                }
                _ => None,
            })
        });
        // While the left panel shows: the pointer kept for a task's right-click menu
        // (`drop::pointer`), and each press asks whether "Add a task" kept your typing.
        // The mouse's Back and Forward walk its steps (the music box's, his ask 2026-11-23).
        let left = self.calendar.is_some().then(|| {
            iced::event::listen_with(|event, _, id| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    mp_ui::drop::keep_pointer_on(id, position);
                    None
                }
                iced::Event::Mouse(mouse::Event::CursorLeft) => {
                    mp_ui::drop::lose_pointer(id);
                    None
                }
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => Some(Message::CalWalk(id, true)),
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Forward)) => Some(Message::CalWalk(id, false)),
                iced::Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::Cal(calendar::Act::Pressed)),
                _ => None,
            })
        });
        // While the share card shows (it holds the keyboard): Esc cancels.
        let share_escape = self.sharing.as_ref().map(|_| {
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. }) => Some(Message::ShareCard(capture::Out::Close)),
                _ => None,
            })
        });
        Subscription::batch([
            clock::minutes().map(|()| Message::Tick),
            self.timer.wait().map(|()| Message::TimerEnd),
            niri::events().map(|()| Message::Niri),
            net::events().map(|()| Message::Net),
            notices::events().map(|()| Message::Notices),
            share::events().map(|()| Message::Share),
            share_escape.unwrap_or_else(Subscription::none),
            mp_ui::signals::taps(libc::SIGUSR1).map(|()| Message::Start),
            // shortcut: Super+A (2) and Super+Shift+A (4), the whole panel, open the
            // calendar as Super+C (1) and Super+Alt+C (3) do while it holds nothing else;
            // with Notes beside it (Voice Notes step 4) they keep its last tab instead.
            mp_ui::signals::taps(left_key(1)).map(|()| Message::CalendarKey(false)),
            mp_ui::signals::taps(left_key(2)).map(|()| Message::CalendarKey(false)),
            mp_ui::signals::taps(left_key(3)).map(|()| Message::CalendarKey(true)),
            mp_ui::signals::taps(left_key(4)).map(|()| Message::CalendarKey(true)),
            mp_ui::signals::taps(save_key()).map(|()| Message::SaveClip),
            mp_ui::signals::taps(drive_key()).map(|()| Message::DriveStart),
            if self.drive.is_some() { drive::beats().map(|()| Message::Drive) } else { Subscription::none() },
            colours::changes().map(|()| Message::Colours),
            clicks.unwrap_or_else(Subscription::none),
            left.unwrap_or_else(Subscription::none),
            pop.unwrap_or_else(Subscription::none),
            self.capture.ticks().map(|()| Message::CaptureTick),
            // While the right panel shows: its page's folder watched (the page read again
            // when it changes: voice words added, edits in Notes), frames while a fold moves.
            self.right.as_ref().zip(self.right_page.as_ref()).map_or_else(Subscription::none, |(_, page)| mp_ui::watch::changes(page.clone(), right::folder(page)).map(|_| Message::Right(right::Msg::Changed))),
            // Scribe's recordings come and go (one ends: its file closed), its jobs move on.
            if self.right.is_some() { mp_ui::watch::changes("scribe", vec![record::scribe_folder(), mp_job::scribe::folder()]).map(|_| Message::Right(right::Msg::Jobs)) } else { Subscription::none() },
            if self.right.as_ref().is_some_and(|p| p.reading.moving(iced::time::Instant::now())) { iced::window::frames().map(|now| Message::Right(right::Msg::Frame(now))) } else { Subscription::none() },
            music::bus::calls().map(Message::MusicCall),
            self.music.as_ref().map_or_else(Subscription::none, music::Music::subscription),
            self.shell_events.listen().filter_map(|event| match event {
                ShellEvent::OutputAdded(screen) => Some(Message::ScreenAdded(screen)),
                ShellEvent::OutputRemoved(screen) => Some(Message::ScreenRemoved(OutputId::from(&screen))),
                _ => None,
            }),
        ])
    }

    /// The weather's ask, when one is due.
    fn ask_weather(&mut self) -> Task<Message> {
        self.weather.check().map_or_else(Task::none, |ask| ask.map(Message::Weather))
    }

    /// The screen a strip or menu belongs to.
    fn screen(&mut self, id: Id) -> Option<&mut Screen> {
        self.screens.values_mut().find(|s| s.strip == id || s.menu == Some(id))
    }

    /// Every message, then the music box and each side's panel (the right, the left)
    /// kept apart where they would overlap (the smaller screen; his pick 7, Caelestia
    /// Menus step 3, the left panel the same): the one opened last shuts the other, even
    /// pinned. The left panel grown to full size counts as opened (it covers the box on
    /// either screen then).
    fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.opened();
        let task = self.handle(message);
        // A bar menu shut, or the music box opened by a click: its click catcher goes.
        let music = self.music.as_ref().and_then(|m| m.showing_on()).map(str::to_string);
        let mut gone = std::mem::take(&mut self.ungrab);
        for s in self.screens.values_mut() {
            s.music &= music.as_deref() == Some(s.output());
        }
        gone.extend(self.screens.values_mut().filter(|s| !s.opened && !s.music).filter_map(|s| s.grab.take()));
        let task = Task::batch(std::iter::once(task).chain(gone.into_iter().map(iced::window::close)));
        // The Start menu lets the keys go as it starts to slide away (~0.5 s), and takes
        // them back if it comes back on the way.
        let task = match self.start.as_mut().filter(|s| s.keys != s.open) {
            Some(s) => {
                s.keys = s.open;
                let keyboard_interactivity = if s.open { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None };
                Task::batch([task, Task::done(Message::KeyboardInteractivityChange { id: s.id, keyboard_interactivity })])
            }
            None => task,
        };
        let after = self.opened();
        let Some(music) = &after.0 else { return task };
        let mut shut = Task::none();
        for left in [false, true] {
            let (was, now) = if left { (&before.2, &after.2) } else { (&before.1, &after.1) };
            let Some(output) = now else { continue };
            if (after.0 == before.0 && was == now && (!left || after.3 == before.3)) || music.as_ref().is_some_and(|o| o != output) || !self.crowded(output, left) {
                continue;
            }
            if after.0 == before.0 {
                shut = self.music.as_mut().map_or_else(Task::none, |m| m.update(music::Msg::shut()));
            } else if left {
                self.calendar.iter_mut().for_each(|p| p.hold.shut = true);
            } else {
                self.right.iter_mut().for_each(|p| p.hold.shut = true);
            }
        }
        Task::batch([task, shut])
    }

    /// niri changed: each newly open program's picture for the bar's workspaces (its
    /// desktop entry read once, `category.rs`); a closed one's forgotten.
    /// The front window (`niri::Desktop::focused`) and its program's name: its desktop
    /// entry's `Name`, else its niri `app_id`; none with no window in front or no name.
    fn front<'a>(&self, d: &'a niri::Desktop) -> Option<(&'a niri::Window, String)> {
        let w = d.windows.iter().find(|w| Some(w.id) == d.focused)?;
        let name = self.programs.get(&w.app_id).map(|p| p.1.as_str()).filter(|n| !n.is_empty()).unwrap_or(&w.app_id);
        (!name.is_empty()).then(|| (w, name.to_string()))
    }

    /// The window menu's rows for the front window (none with none in front): Close
    /// Window, Enter or Exit Full Screen, Float or Tile Window, and Full Width while it
    /// tiles (niri widens only a column).
    /// The Apple menu's rows, a Mac's order and lines: About This Computer; System
    /// Settings; Sleep, Restart, Shut Down; Lock Screen with its keys. (Recent Items,
    /// Force Quit and Log Out come with Apple Look step 20's pieces 2 and 3.)
    fn apple_rows(&self, id: Id) -> Vec<mp_ui::drop::Item<'_, Message>> {
        use mp_ui::drop::{Item, Plain};
        let row = |label, i| Item::Plain(Plain { label, picked: false, pick: Message::Menu(id, MenuEvent::Pick(i)) });
        vec![
            row("About This Computer", ABOUT),
            Item::Section,
            row("System Settings\u{2026}", SETTINGS),
            Item::Section,
            row("Sleep", SLEEP),
            row("Restart\u{2026}", RESTART),
            row("Shut Down\u{2026}", SHUT_DOWN),
            Item::Section,
            row("Lock Screen", LOCK).keys(&self.lock_keys),
        ]
    }

    fn window_rows(&self, d: &niri::Desktop, id: Id) -> Vec<mp_ui::drop::Item<'static, Message>> {
        let Some((w, _)) = self.front(d) else { return Vec::new() };
        let row = |label, i| mp_ui::drop::Item::Plain(mp_ui::drop::Plain { label, picked: false, pick: Message::Menu(id, MenuEvent::Pick(i)) });
        let mut rows = vec![row("Close Window", CLOSE), row(if self.front_full { "Exit Full Screen" } else { "Enter Full Screen" }, FULL_SCREEN), row(if w.floating { "Tile Window" } else { "Float Window" }, FLOAT)];
        if !w.floating {
            rows.push(row("Full Width", FULL_WIDTH));
        }
        rows
    }

    fn programs(&mut self) {
        let d = niri::desktop();
        let open: HashSet<&str> = d.windows.iter().map(|w| w.app_id.as_str()).filter(|id| !id.is_empty()).collect();
        self.programs.retain(|id, _| open.contains(id.as_str()));
        let new: Vec<&str> = open.into_iter().filter(|id| !self.programs.contains_key(*id)).collect();
        if !new.is_empty() {
            self.programs.extend(apps::categories(&new).into_iter().map(|(id, categories, name)| {
                let at = category::index(category::pick(&id, &categories));
                (id, (at, name))
            }));
        }
    }

    /// The screens the music box, the tools and the left panel are open on (the box's
    /// none: niri's active one), and whether the left panel is at full size.
    fn opened(&self) -> (Option<Option<String>>, Option<String>, Option<String>, bool) {
        let music = self.music.as_ref().filter(|m| m.open()).map(|m| m.screen().map(str::to_string));
        let left = self.calendar.as_ref().filter(|p| p.open());
        (music, self.right.as_ref().filter(|p| self.right_open(p)).map(|p| p.output.clone()), left.map(|p| p.output.clone()), left.is_some_and(|p| p.full))
    }

    /// Whether the music box and the left (`left`) or right panel overlap on screen
    /// `output`, each where its own code places it. The tools sit at the screen's bottom,
    /// under the box: they never meet it.
    fn crowded(&self, output: &str, left: bool) -> bool {
        let Some(s) = self.screens.values().find(|s| s.output() == output) else { return false };
        let screen = s.size();
        let frame = mp_ui::shape::Frame::read(screen);
        let left_rest = || self.calendar.as_ref().filter(|p| p.output == output).map_or_else(|| calendar::column(&frame), |p| calendar::rest(p, &frame));
        let (b, c) = (mp_ui::drawer::rest(screen.width, music::size()), if left { left_rest() } else { popout::side_card(&frame) });
        b.x < c.x + c.width && c.x < b.x + b.width
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PopShut(id) => self.esc(id),
            Message::TimerEnd => self.timer_end(),
            Message::Tick => {
                self.now = clock::now();
                // The calendar's reminders (Calendar Panel step 5); its file read again
                // first if another app changed it, never while the panel shows; none
                // while it is switched off (step 6).
                if self.calendar_on {
                    if self.calendar.is_none() && self.calendar_file.fresh() {
                        self.calendar_kept.reread();
                        self.timer.follow(&self.calendar_file);
                    }
                    calendar::remind(&self.calendar_file, &mut self.reminded);
                }
                // The timer too: its own wait's clock stops while the PC sleeps.
                self.timer_end();
                return self.ask_weather();
            }
            Message::Weather(reading) => {
                self.weather.got(reading);
                return self.ask_weather();
            }
            Message::ScreenAdded(info) => {
                let id = Id::unique();
                // The bar across the top, its height reserved (the top band's drawer zone
                // went with it: the calendar drops where it lay; Mod+Shift+D opens the
                // drawer, Noctalia Look step 2).
                let settings = NewLayerShellSettings {
                    anchor: Anchor::Top | Anchor::Left | Anchor::Right,
                    layer: Layer::Top,
                    exclusive_zone: Some(style::BAR as i32),
                    size: LayerSize::fill_width(style::BAR as u32),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    output_option: OutputOption::Output(info.wl_output()),
                    ..Default::default()
                };
                let mut screen = Screen {
                    info: info.clone(),
                    strip: id,
                    dark: true,
                    strip_at: Rectangle::default(),
                    buttons: [Pop::Clock, Pop::Apple, Pop::Window].map(|pop| (pop, Button::default())).into(),
                    pinned: false,
                    groups: [Rectangle::default(); 2],
                    cut: false,
                    music: false,
                    menu: None,
                    sheet_width: 0.0,
                    menu_over: false,
                    menu_in: true,
                    grab: None,
                    shown: Pop::Clock,
                    opened: false,
                    notices_in: true,
                    side_zone: Id::unique(),
                    corner_zone: Id::unique(),
                    calendar_zone: Id::unique(),
                };
                screen.dark = dark_ground(screen.size());
                let zones = self.side_zones(&screen);
                self.screens.insert(OutputId::from(&info), screen);
                let output = OutputId::from(&info);
                // The weather's first ask goes with the first bar, not a minute later.
                return Task::batch([Task::done(Message::NewLayerShell { settings, id }), zones, self.show_notices(Some(&output)), self.ask_weather()]);
            }
            Message::ScreenRemoved(output) => {
                if let Some(s) = self.screens.remove(&output) {
                    // Its tools and right panel go with its sheet.
                    self.tools.take_if(|p| p.output == s.output());
                    self.right.take_if(|p| p.output == s.output());
                    let left = self.calendar.take_if(|p| p.output == s.output()).map(|p| {
                        let id = p.id;
                        self.calendar_kept = p.kept();
                        id
                    });
                    let strips = [s.strip, s.side_zone, s.corner_zone].into_iter().chain(self.calendar_on.then_some(s.calendar_zone));
                    return Task::batch(strips.chain(s.menu).chain(left).map(iced::window::close));
                }
            }
            Message::StripAt(id, at) => {
                if let Some(s) = self.screen(id) {
                    s.strip_at = at;
                }
            }
            Message::ButtonAt(id, pop, at) => {
                if let Some(b) = self.screen(id).and_then(|s| s.button(&pop)) {
                    b.at = at;
                }
            }
            Message::ButtonHover(id, pop, on) => {
                let Some(s) = self.screen(id) else { return Task::none() };
                if let Some(b) = s.button(&pop) {
                    b.over = on;
                }
                // A menu opened by a click shows: the pointer onto another button swaps to
                // its menu at once (his picks 2, 9: a Mac's menu bar), from the music box too.
                if on && s.grab.is_some() {
                    if s.music {
                        return self.press(id, pop);
                    }
                    s.shown = pop;
                }
            }
            Message::ButtonPress(id, pop) => return self.press(id, pop),
            Message::GrabGone(id) => {
                let Some(s) = self.screens.values_mut().find(|s| s.grab == Some(id)) else { return Task::none() };
                s.grab = None;
                (s.opened, s.shown) = (s.pinned, if s.pinned { Pop::Bell } else { s.shown });
                let music = std::mem::take(&mut s.music);
                let output = s.output().to_string();
                let shut = if music { self.music.as_mut().map_or_else(Task::none, |m| m.update(music::Msg::shut())) } else { Task::none() };
                return Task::batch([shut, self.sheet_keys(&output)]);
            }
            Message::GroupAt(id, group, at) => {
                if let Some(s) = self.screen(id) {
                    s.groups[group as usize] = at;
                    // Trap: on 2026-12-10 the right group vanished once on the small screen
                    // and came back a minute later, cause unproven (the left group's laid-out
                    // width passing what it draws would push it off). Log once each time the
                    // right group is laid out past the bar's end or over the left group; a
                    // vanish with no such line here means the painting, not the layout.
                    let [l, r] = s.groups;
                    let cut = r.width > 0.0 && s.strip_at.width > 0.0 && (r.x + r.width > s.strip_at.x + s.strip_at.width + 0.5 || r.x < l.x + l.width - 0.5);
                    if cut && !s.cut {
                        eprintln!("mp-shell: the bar's right group is cut off on {}: left {l:?}, right {r:?}, bar {:?}", s.output(), s.strip_at);
                    }
                    s.cut = cut;
                }
            }
            Message::MusicPress(id) => return self.music_press(id),
            Message::BarPress => return self.shut_all(),
            Message::Menu(id, event) if self.start.as_ref().is_some_and(|s| s.id == id) => return self.start_event(event),
            Message::StartBox(event) => return self.start_box(event),
            Message::StartQuery(query) => {
                if let Some(start) = &mut self.start {
                    start.query = query;
                }
            }
            Message::Tools(event) => return self.tools_event(event),
            Message::RightPanel(event) => return self.right_event(event),
            // Scribe's recording: the shell's to run, beside the camera's.
            Message::Right(right::Msg::Record(video)) => self.capture.act(capture::Kind::Scribe { video }, "", None, &self.colours),
            Message::Right(right::Msg::Pause) => self.capture.act(capture::Kind::Pause { scribe: true }, "", None, &self.colours),
            Message::Right(right::Msg::Stop) => self.capture.act(capture::Kind::Stop { scribe: true }, "", None, &self.colours),
            Message::Right(msg) => {
                let Some(p) = &mut self.right else { return Task::none() };
                return p.update(msg, &mut self.right_page, &mut self.voice_page).map(Message::Right);
            }
            Message::RightShut(spots) => return self.right_shut(spots),
            Message::Tool(tool) => return self.tool(tool),
            Message::NoticeBox(id, event) => return self.notices_event(id, event),
            Message::Left(event) => return self.left_event(event),
            Message::Cal(act) => return self.calendar_act(act),
            Message::CalShut(spots, typed) => return self.left_shut(spots, typed),
            Message::CalWalk(id, back) => {
                if let Some(p) = self.calendar.as_mut().filter(|p| p.id == id && p.hold.over()) {
                    p.walk(back, &mut self.calendar_file);
                }
            }
            Message::CalendarKey(full) => return self.calendar_key(full),
            Message::Notices => {
                self.popups = notices::popups();
                if let Some(d) = self.bell.as_mut() {
                    d.read();
                }
                return self.show_notices(None);
            }
            Message::Zone(id, on) if self.screens.values().any(|s| s.calendar_zone == id) => return self.left_hover(id, on),
            Message::Zone(id, on) if self.screens.values().any(|s| s.side_zone == id) => return self.right_hover(id, on),
            Message::Zone(id, on) => {
                // The tools' corner holds the right panel over it too (`Panel::open`).
                return self.tools_hover(id, on);
            }
            Message::MusicCall(call) => return self.music_call(call),
            Message::Music(m) => return self.music.as_mut().map_or_else(Task::none, |music| music.update(m)),
            Message::Menu(id, event) => return self.menu_event(id, event),
            Message::Capture(out) => self.capture_event(out),
            Message::DriveStart => {
                self.drive = Some(0);
                return self.drive_step();
            }
            Message::Drive => return self.drive_step(),
            Message::SaveClip => self.capture.act(capture::Kind::Replay, "", None, &self.colours),
            Message::Share => return self.share_sync(),
            Message::ShareCard(out) => return self.share_card(out),
            Message::CaptureRun(kind, output, window) => self.capture.act(kind, &output, window, &self.colours),
            Message::CaptureTick => {
                // A recording ended: its file is in the recordings' list.
                let was = self.capture.live().is_some();
                self.capture.tick();
                if let Some(p) = self.tools.as_mut().filter(|_| was && self.capture.live().is_none()) {
                    p.saved[0] = record::saved();
                }
            }
            Message::Start => match &mut self.start {
                Some(start) => start.open = !start.open,
                None => return self.open_start(),
            },
            Message::Clicked(id) => {
                if let Some(start) = self.start.as_mut().filter(|s| s.id != id) {
                    start.open = false;
                }
            }
            // Every picture painted again in the new colours, at once (as foot's).
            Message::Colours => {
                let switched = self.calendar_switched(mp_ui::parts::on(mp_ui::parts::CALENDAR));
                self.colours = colours::load();
                self.pictures = Pictures::new(&self.colours);
                for s in self.screens.values_mut() {
                    s.dark = dark_ground(s.size());
                }
                if let Some(start) = &mut self.start {
                    start.pictures = start::Pictures::new(&self.colours);
                }
                if let Some(p) = &mut self.tools {
                    p.pictures = recorder::Pictures::new(&self.colours);
                }
                if let Some(p) = &mut self.right {
                    p.pictures = right::Pictures::new(&self.colours);
                }
                // Switched off in Settings: a right panel showing shuts.
                self.right_on = mp_ui::parts::on(mp_ui::parts::RIGHT);
                if !self.right_on {
                    self.right_to = None;
                    self.right.iter_mut().for_each(|p| p.hold.shut = true);
                }
                if let Some(d) = &mut self.bell {
                    d.pictures = notices_list::Pictures::new(&self.colours);
                }
                let music = self.music.as_mut().map_or_else(Task::none, |music| music.update(music::Msg::colours()));
                // A new weather place picked in Settings: asked at once, and the time read
                // again, as its zone follows the place (`colours::changes` re-read the zone).
                self.now = clock::now();
                let weather = if self.weather.moved() { self.ask_weather() } else { Task::none() };
                return Task::batch([switched, music, weather]);
            }
            Message::Workspace(ws) => {
                niri::act(json!({ "FocusWorkspace": { "reference": { "Id": ws } } }));
                return self.shut_all();
            }
            Message::Niri => self.programs(),
            _ => {}
        }
        Task::none()
    }

    /// A panel picked (the shortcut): the drawer slides to it, and the
    /// pick is saved for the next open, a restart too. Leaving Music lets go of its menus
    /// and keys.
    fn pick(&mut self, i: usize) -> Task<Message> {
        if i == self.panel {
            return Task::none();
        }
        let was = std::mem::replace(&mut self.panel, i);
        apps::save(&apps::state("panel"), PANELS[i].to_string());
        match &mut self.music {
            Some(music) if was == MUSIC_PANEL => music.update(music::Msg::away()),
            _ => Task::none(),
        }
    }

    /// The music box's state, made on its first open.
    fn made(&mut self) -> Task<Message> {
        if self.music.is_some() {
            return Task::none();
        }
        let (m, task) = music::Music::new();
        self.music = Some(m);
        task
    }

    /// The shortcut or a page button, to the music box (it holds the top drawer), made on
    /// the first that opens it. Mod+Shift+D opens it on Music.
    fn music_call(&mut self, call: music::bus::Call) -> Task<Message> {
        let open = self.music.as_ref().is_some_and(music::Music::open);
        let picked = match call {
            music::bus::Call::Key if !open => self.pick(MUSIC_PANEL),
            _ => Task::none(),
        };
        let made = self.made();
        let m = self.music.as_mut().expect("made above");
        Task::batch([picked, made, m.update(music::Msg::call(call))])
    }

    /// A click on the music zone, the empty bar under the music box, on the screen of `id`
    /// (Apple Look step 11, his pick 12; resting there opened it before): the box opens
    /// there on Music, as a menu under its button, with the menus' click catcher (`grab`),
    /// so a click off every part of ours shuts it; a click there again shuts it. The bar's
    /// menus shut (one at a time; a pinned bell list stays).
    fn music_press(&mut self, id: Id) -> Task<Message> {
        let Some(output) = self.screen(id).map(|s| s.output().to_string()) else { return Task::none() };
        if self.music.as_ref().is_some_and(|m| m.showing_on() == Some(output.as_str())) {
            return self.shut_all();
        }
        self.pop_shut();
        let s = self.screen(id).expect("found above");
        s.music = true;
        let caught = match s.grab {
            Some(_) => Task::none(),
            None => {
                let g = Id::unique();
                s.grab = Some(g);
                grab(s.strip, g, Rectangle::default())
            }
        };
        let picked = if self.panel == MUSIC_PANEL { Task::none() } else { self.pick(MUSIC_PANEL) };
        let made = self.made();
        let told = self.music.as_mut().map_or_else(Task::none, |m| m.update(music::Msg::click(output)));
        Task::batch([caught, picked, made, told])
    }

    /// A click on the bar off its menus' buttons (the empty bar, a workspace, the shortcuts,
    /// the cog): an open menu shuts, as a Mac's does, the music box too.
    fn shut_all(&mut self) -> Task<Message> {
        self.pop_shut();
        match self.music.as_mut().filter(|m| m.open()) {
            Some(m) => m.update(music::Msg::shut()),
            None => Task::none(),
        }
    }

    /// A press on a bar button on the screen of `id` (Apple Look step 11, his pick 9: a
    /// Mac's menu bar): its menu opens under it, its sheet made on the first, with a click
    /// catcher (`grab`) so a click off every part of ours shuts it; pressed again it shuts
    /// (a pinned bell list lets go of its pin). One menu at a time: the music box shuts.
    fn press(&mut self, id: Id, pop: Pop) -> Task<Message> {
        if pop == Pop::Window {
            self.front_full = niri::desktop().focused.is_some_and(|w| niri::fullscreen(Some(w)));
        }
        if pop == Pop::Apple {
            self.lock_keys = bind_caps("Lock the screen");
        }
        let Some(s) = self.screen(id) else { return Task::none() };
        if s.opened && s.shown == pop {
            (s.opened, s.pinned) = (false, false);
            return Task::none();
        }
        (s.shown, s.opened) = (pop, true);
        let made = sheet(s, true);
        let caught = match s.grab {
            Some(_) => Task::none(),
            None => {
                let g = Id::unique();
                s.grab = Some(g);
                grab(s.strip, g, s.button(&pop).map_or(Rectangle::default(), |b| b.at))
            }
        };
        let output = s.output().to_string();
        let shut = self.music.as_mut().map_or_else(Task::none, |m| m.update(music::Msg::shut()));
        Task::batch([made, caught, shut, self.sheet_keys(&output)])
    }

    /// Screen `output`'s sheet goes once nothing is on it: the bar's menu all the way in,
    /// no tools and no pop-ups there.
    fn close_sheet(&mut self, output: &str) -> Task<Message> {
        let side = self.tools.as_ref().is_some_and(|p| p.output == output) || self.right.as_ref().is_some_and(|p| p.output == output);
        let Some(s) = self.screens.values_mut().find(|s| s.output() == output) else { return Task::none() };
        if side || s.opened || !s.menu_in || !s.notices_in {
            return Task::none();
        }
        s.menu_over = false;
        s.menu.take().map_or_else(Task::none, iced::window::close)
    }

    /// The sheet's keys on screen `output` (Esc): while a menu opened by a click shows (a
    /// Mac's menu takes the keys), or the pointer is on the bar's menu, the tools or their
    /// corner zone (`Hold::keys`); let go otherwise.
    fn sheet_keys(&self, output: &str) -> Task<Message> {
        let Some(s) = self.screens.values().find(|s| s.output() == output) else { return Task::none() };
        let side = self.tools.as_ref().is_some_and(|p| p.output == output && p.hold.keys()) || self.right.as_ref().is_some_and(|p| p.output == output && p.hold.keys());
        s.menu.map_or_else(Task::none, |id| keys(id, s.grab.is_some() || s.menu_over || side))
    }

    /// The bar's menu shuts at once, its click catcher with it (the sheet goes once nothing
    /// is on it). A pinned bell list stays, back to it from another menu.
    fn pop_shut(&mut self) {
        for s in self.screens.values_mut() {
            (s.opened, s.shown) = (s.pinned, if s.pinned { Pop::Bell } else { s.shown });
            self.ungrab.extend(s.grab.take());
        }
    }

    /// After each message (`main`): the bell's list read while its menu shows on some
    /// screen (made on the first show, gone with the last sheet, so its pictures hold no
    /// memory while no bar menu is out), and the notices told while it shows
    /// (`notices::panel`: nothing new pops up and all are read, as with the side panel's
    /// list before).
    fn bell_sync(&mut self) {
        let shows = self.screens.values().any(|s| s.opened && s.shown == Pop::Bell);
        if shows != self.bell_shows {
            self.bell_shows = shows;
            notices::panel(shows);
        }
        if shows && self.bell.is_none() {
            self.bell = Some(notices_list::Data::new(&self.colours));
        } else if self.screens.values().all(|s| s.menu.is_none()) {
            self.bell = None;
        }
    }

    /// Esc on surface `id`: on a sheet, the bar's menu and the tools there shut (a menu of
    /// theirs with them), a pinned one too (his pick 6, Caelestia Menus step 3).
    fn esc(&mut self, id: Id) {
        if let Some(p) = self.calendar.as_mut().filter(|p| p.id == id) {
            p.escape(&mut self.calendar_file);
            if p.hold.shut {
                left_keys(p);
            }
            return;
        }
        let Some(s) = self.screens.values_mut().find(|s| s.menu == Some(id)) else { return };
        (s.opened, s.pinned) = (false, false);
        let output = s.output().to_string();
        if let Some(p) = self.tools.as_mut().filter(|p| p.output == output) {
            (p.hold.shut, p.menu) = (true, None);
        }
        if let Some(p) = self.right.as_mut().filter(|p| p.output == output) {
            p.hold.shut = true;
        }
        // Shut under a resting pointer: the window there takes the keys (the sheet is
        // pinned to the screen's right edge, its top on the bar's edge).
        let width = s.sheet_width;
        niri::focus_under(id, Some(output), move |at, screen| Some(iced::Point::new(screen - width + at.x, at.y + style::BAR)));
    }

    fn menu_event(&mut self, id: Id, event: MenuEvent) -> Task<Message> {
        let Some(s) = self.screens.values_mut().find(|s| s.menu == Some(id)) else { return Task::none() };
        match event {
            // The bell's list: its one pick, the pin, keeps the menu out or lets it go.
            MenuEvent::Pick(notices_list::PIN) if s.shown == Pop::Bell => s.pinned = !s.pinned,
            MenuEvent::Pick(row) => {
                // A clock day: the left panel opens on it (Calendar Panel step 2).
                let clock = (s.shown == Pop::Clock).then(|| s.output().to_string());
                if s.shown == Pop::Window
                    && let Some(front) = niri::desktop().focused
                {
                    window_act(front, row);
                }
                if s.shown == Pop::Apple {
                    self.apple_act(row);
                }
                self.pop_shut();
                if let Some(output) = clock {
                    return self.left_day(output, calendar::day_of(row as i64));
                }
            }
            MenuEvent::Dismiss => self.pop_shut(),
            // Its sheet's size, held to land with its next picture (our exwlshellev).
            MenuEvent::Size(size) => {
                s.sheet_width = size.width;
                let size = LayerSize::px(size.width as u32, size.height as u32);
                return Task::done(Message::LayoutChange { id, anchor: Anchor::Top | Anchor::Right, size });
            }
            MenuEvent::Hit(hit) => return input_region(id, hit),
            MenuEvent::Hover(on) => {
                s.menu_over = on;
                let output = s.output().to_string();
                return self.sheet_keys(&output);
            }
            MenuEvent::Closed if !s.opened => {
                s.menu_in = true;
                let output = s.output().to_string();
                return self.close_sheet(&output);
            }
            // The tools' word, heard on their own channel (`tools_event`).
            MenuEvent::Closed | MenuEvent::Out(_) => {}
        }
        Task::none()
    }

    /// The Start menu, made anew on each open: the programs read, their pictures
    /// drawn, one surface the size of its tallest box at the bottom middle of
    /// niri's active screen (the mouse's, by focus-follows-mouse; niri also hands
    /// the keyboard only to a layer on its active screen). Since Caelestia Menus step 5
    /// (2026-12-07) its box sits on a card over the frame's bottom side (`mp_ui::drawer`
    /// `.bottom()`; Apple Look step 11: a Mac card `BAR_GAP` over the room's bottom,
    /// sliding up from it, his pick after his hand test), the surface on the screen's bottom edge, in the overlay layer as
    /// the left panel's. It holds the
    /// keyboard while it shows (fuzzel's way), so niri keeps the keyboard on it whatever
    /// window is clicked and tells no one: a click on a window can't close it
    /// (niri 26.04 `update_keyboard_focus`, read 2026-10-30).
    fn open_start(&mut self) -> Task<Message> {
        let focused = niri::focused_output();
        let Some(output) = self.screens.values().find(|s| focused.as_deref() == Some(s.output())).or_else(|| self.screens.values().next()).map(|s| s.output().to_string()) else { return Task::none() };
        let apps = apps::load(start::PICTURE);
        let width = start::widest(&apps);
        let tall = start::tallest(apps.len()) + style::SPACE_150 + mp_ui::search::TALL;
        let screen = self.screens.values().find(|s| s.output() == output).map_or(Size::ZERO, Screen::size);
        let room = mp_ui::drawer::bottom_room(menu::card(Size::new(width, tall)), screen);
        let size = LayerSize::px(room.width as u32, room.height as u32);
        let id = Id::unique();
        self.start = Some(Start { id, output: output.clone(), apps, width, query: String::new(), fresh: true, pictures: start::Pictures::new(&self.colours), open: true, keys: true });
        let settings = NewLayerShellSettings {
            anchor: Anchor::Bottom,
            layer: Layer::Overlay,
            // On the screen's bottom edge whatever is reserved, over the frame.
            exclusive_zone: Some(-1),
            size,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            output_option: OutputOption::OutputName(output),
            namespace: Some("mp-shell-start".into()),
            ..Default::default()
        };
        Task::done(Message::NewLayerShell { settings, id })
    }

    fn start_event(&mut self, event: MenuEvent) -> Task<Message> {
        let Some(start) = &mut self.start else { return Task::none() };
        match event {
            MenuEvent::Pick(start::SETTINGS) if start.open => {
                start.open = false;
                open_settings();
            }
            MenuEvent::Pick(i) if start.open => {
                start.open = false;
                launch(&start.apps[i]);
                apps::count(&start.apps[i].id);
            }
            MenuEvent::Dismiss => start.open = false,
            _ => {}
        }
        Task::none()
    }

    /// The Start menu's box: the pointer taken only on its shown part; shut, the surface
    /// goes, and the list and pictures with it.
    fn start_box(&mut self, event: mp_ui::drawer::Event) -> Task<Message> {
        let Some(start) = &mut self.start else { return Task::none() };
        match event {
            mp_ui::drawer::Event::Hit(hit) => {
                let region = input_region(start.id, vec![hit]);
                // Placed: the search bar takes the keys (the surface holds them all).
                return if std::mem::take(&mut start.fresh) { Task::batch([region, iced::widget::operation::focus(start::field_id())]) } else { region };
            }
            mp_ui::drawer::Event::Closed if !start.open => {
                let id = start.id;
                self.start = None;
                return iced::window::close(id);
            }
            _ => {}
        }
        Task::none()
    }

    /// A power button's command: one click, nothing asks first (Caelestia's session
    /// commands; the lock screen in the strip's colour). Started by niri like a
    /// launched program, so a shell restart (its service) can't stop the lock screen.
    /// The Apple menu's pick `row` (its consts, `apple_rows`' order).
    fn apple_act(&self, row: usize) {
        let [r, g, b, _] = self.colours.surface.into_rgba8();
        let colour = format!("{r:02x}{g:02x}{b:02x}");
        let command: &[&str] = match row {
            ABOUT => &["mp-settings", "about"],
            SETTINGS => &["mp-settings"],
            SLEEP => &["systemctl", "suspend"],
            // shortcut: Restart and Shut Down act at once till the Mac's ask-first box lands
            // (Apple Look step 20 piece 2), as the old power buttons did.
            RESTART => &["systemctl", "reboot"],
            SHUT_DOWN => &["systemctl", "poweroff"],
            _ => &["swaylock", "-f", "-c", &colour],
        };
        niri::act(json!({ "Spawn": { "command": command } }));
    }

    /// The pop-ups on every screen (Caelestia's: one per screen, the same pop-ups), or on
    /// just a new screen: on its sheet (the bar's menu's, made now when none is there;
    /// Caelestia Menus step 4), held there while any pops up. Never taking the keyboard.
    fn show_notices(&mut self, only: Option<&OutputId>) -> Task<Message> {
        if self.popups.is_empty() {
            return Task::none();
        }
        let tasks: Vec<_> = self
            .screens
            .iter_mut()
            .filter(|(o, _)| only.is_none_or(|x| x == *o))
            .map(|(_, s)| {
                s.notices_in = false;
                sheet(s, false)
            })
            .collect();
        Task::batch(tasks)
    }

    /// The pop-ups' word from screen `id`'s sheet: all gone in (no card left), so the sheet
    /// goes if nothing else is on it.
    fn notices_event(&mut self, id: Id, event: MenuEvent) -> Task<Message> {
        let empty = self.popups.is_empty();
        let Some(s) = self.screens.values_mut().find(|s| s.menu == Some(id)) else { return Task::none() };
        if !matches!(event, MenuEvent::Closed) || !empty {
            return Task::none();
        }
        s.notices_in = true;
        let output = s.output().to_string();
        self.close_sheet(&output)
    }

    /// A screen's two side-panel hover zones, empty surfaces over the frame and niri's gap
    /// at the screen's edge (the struts and `BAR_GAP`, so never over a window): the right
    /// edge under the bar, and the bottom edge's right end under the panel's bottom. Neither
    /// reaches into a window's round corner: a box that did would lie over the window's
    /// bottom rows too (Search Look step 5, his pick "Fix in this chat").
    fn side_zones(&self, s: &Screen) -> Task<Message> {
        let (right, bottom) = (self.struts.right + style::BAR_GAP, self.struts.bottom + style::BAR_GAP);
        let band = zone(s, Anchor::Top | Anchor::Bottom | Anchor::Right, LayerSize::fill_height(right as u32), Margin::default(), "mp-shell-side-zone");
        let size = LayerSize::px(popups::WIDTH as u32, bottom as u32);
        let corner = zone(s, Anchor::Bottom | Anchor::Right, size, Margin { right: right as i32, ..Default::default() }, "mp-shell-switches-zone");
        let zones = [(band, s.side_zone), (corner, s.corner_zone)].map(|(settings, id)| Task::done(Message::NewLayerShell { settings, id }));
        Task::batch(zones.into_iter().chain([self.left_zone(s)]))
    }

    /// The left panel's strip: the left edge, mirrored (Calendar Panel step 2); none while
    /// the calendar is switched off (step 6).
    fn left_zone(&self, s: &Screen) -> Task<Message> {
        if !self.calendar_on {
            return Task::none();
        }
        let settings = zone(s, Anchor::Top | Anchor::Bottom | Anchor::Left, LayerSize::fill_height((self.struts.left + style::BAR_GAP) as u32), Margin::default(), "mp-shell-calendar-zone");
        Task::done(Message::NewLayerShell { settings, id: s.calendar_zone })
    }

    /// The calendar switched on or off in Settings (Calendar Panel step 6), read on each
    /// tap: on, every screen gets its left edge strip; off, the strips go and a panel
    /// showing shuts (its place kept, as on any shut). The file is left as it is.
    fn calendar_switched(&mut self, on: bool) -> Task<Message> {
        if on == self.calendar_on {
            return Task::none();
        }
        self.calendar_on = on;
        if on {
            // Fresh ids: a strip closed a moment ago may still be on its way out.
            self.screens.values_mut().for_each(|s| s.calendar_zone = Id::unique());
            return Task::batch(self.screens.values().map(|s| self.left_zone(s)).collect::<Vec<_>>());
        }
        self.calendar_to = None;
        if let Some(p) = &mut self.calendar {
            p.hold.shut = true;
        }
        Task::batch(self.screens.values().map(|s| iced::window::close(s.calendar_zone)).collect::<Vec<_>>())
    }

    /// The pointer came onto or left a left edge's strip: the left panel opens there when
    /// none shows. One on another screen moves here (the music box's way, his pick
    /// 2026-11-24): shut, what it keeps read off it, then it goes and opens here
    /// (`left_shut`).
    fn left_hover(&mut self, id: Id, on: bool) -> Task<Message> {
        let Some(s) = self.screens.values().find(|s| s.calendar_zone == id) else { return Task::none() };
        let output = s.output().to_string();
        match &mut self.calendar {
            // The keys follow the strip too (`Hold::keys`).
            Some(p) if p.output == output => {
                p.hold.edge(on);
                return keys(p.id, p.keys());
            }
            Some(p) if on => {
                p.hold.shut = true;
                self.calendar_to = Some(output);
                return calendar::read_kept().map(|(spots, typed)| Message::CalShut(spots, typed));
            }
            // Off this strip again before it moved here: it only goes.
            Some(_) => _ = self.calendar_to.take_if(|o| *o == output),
            None if on => return self.open_left(output, false, false),
            None => {}
        }
        Task::none()
    }

    /// The left panel on screen `output`, where it was when it shut (`key`: by Super+C or
    /// a clock day, held; `full`: by Super+Alt+C or Super+Shift+A, at full size), its own
    /// sheet: from the screen's left edge under the bar, as wide as the panel's card
    /// and shadow need (`left_layout`), over the frame and a full-screen
    /// window as the right panel's (`Overlay`).
    fn open_left(&mut self, output: String, key: bool, full: bool) -> Task<Message> {
        let Some(s) = self.screens.values().find(|s| s.output() == output) else { return Task::none() };
        let id = Id::unique();
        let (anchor, size) = left_layout(full, s.size());
        let settings = NewLayerShellSettings {
            anchor,
            layer: Layer::Overlay,
            exclusive_zone: Some(-1),
            size,
            margin: Some(Margin { top: style::BAR as i32, ..Default::default() }),
            // Its keys only while the pointer is on it or its edge strip: opened from the
            // strip, the pointer is there (`left_hover`); at full size always.
            keyboard_interactivity: keyboard(!key || full),
            output_option: OutputOption::Output(s.info.wl_output()),
            namespace: Some("mp-shell-calendar".into()),
            ..Default::default()
        };
        if self.calendar_file.fresh() {
            self.calendar_kept.reread();
        }
        let mut p = calendar::Panel::new(id, output, key, std::mem::take(&mut self.calendar_kept), self.now.date(), &self.calendar_file);
        (p.full, p.wide) = (full, full);
        self.calendar = Some(p);
        Task::done(Message::NewLayerShell { settings, id })
    }

    /// A clock day on screen `output`: the left panel there on that day, held as by
    /// Super+C (one on another screen goes at once).
    fn left_day(&mut self, output: String, day: calendar::Day) -> Task<Message> {
        let close = match self.calendar.take_if(|p| p.output != output) {
            Some(p) => {
                let old = p.id;
                self.calendar_kept = p.kept();
                iced::window::close(old)
            }
            None => Task::none(),
        };
        let open = if self.calendar.is_none() { self.open_left(output, true, false) } else { Task::none() };
        if let Some(p) = &mut self.calendar {
            p.show(day, &mut self.calendar_file);
        }
        Task::batch([close, open])
    }

    /// A left panel shortcut (his picks 2026-11-26, Left Panel Full Size). Small
    /// (Super+C, Super+A): opens it small on niri's focused screen (the pointer's), held;
    /// shuts it small; shrinks it full. Full (Super+Alt+C, Super+Shift+A): opens it full;
    /// grows it small; shuts it full, as Esc (his ask 2026-11-26; it shrank it before). Either, while it slides away: held
    /// again (`Hold::press`). Nothing while the calendar is switched off (Calendar Panel
    /// step 6, his pick 2026-11-24).
    fn calendar_key(&mut self, full: bool) -> Task<Message> {
        if !self.calendar_on {
            return Task::none();
        }
        match &mut self.calendar {
            Some(p) if p.open() && full && p.full => {
                p.hold.shut = true;
                left_keys(p);
            }
            Some(p) if p.open() && (full || p.full) => p.resize(!p.full),
            Some(p) => {
                if p.press() {
                    left_keys(p);
                } else if full {
                    p.resize(true);
                }
            }
            None => {
                return niri::focused_output().map_or_else(Task::none, |output| self.open_left(output, true, full));
            }
        }
        self.left_size()
    }

    /// The left panel grew or shrank: its surface across the screen as it starts to grow
    /// (back to its column's width only once a shrink is over: `drawer::Event::Sized`),
    /// a screen-wide picture only while it is needed. The keys follow (`Panel::keys`).
    fn left_size(&mut self) -> Task<Message> {
        let Some(p) = &self.calendar else { return Task::none() };
        let keys = keys(p.id, p.keys());
        if !p.full || p.wide {
            return keys;
        }
        Task::batch([self.left_surface(true), keys])
    }

    /// The left panel's surface across the screen (`wide`) or its column's width.
    fn left_surface(&mut self, wide: bool) -> Task<Message> {
        let Some(p) = &mut self.calendar else { return Task::none() };
        let Some(s) = self.screens.values().find(|s| s.output() == p.output) else { return Task::none() };
        p.wide = wide;
        let (anchor, size) = left_layout(wide, s.size());
        Task::done(Message::LayoutChange { id: p.id, anchor, size })
    }

    fn left_event(&mut self, event: mp_ui::drawer::Event) -> Task<Message> {
        let Some(p) = &mut self.calendar else { return Task::none() };
        match event {
            mp_ui::drawer::Event::Hover(on) => {
                p.hold.hover(on);
                // Leaving is not a click off: half-typed words (a task, a new event's
                // name) stay in their boxes, unsaved (`calendar::Kept`). Saving them here
                // turned his test letters into tasks (his ask 2026-11-23: "dont save it as
                // a task just keep the letters in the type box").
                return keys(p.id, p.keys());
            }
            // Back in its column after a shrink: its surface narrows again.
            mp_ui::drawer::Event::Sized(false) if p.wide && !p.full => return self.left_surface(false),
            mp_ui::drawer::Event::Sized(_) => {}
            mp_ui::drawer::Event::Hit(hit) => {
                p.hit = hit;
                // Its first layout: the lists back where they were when it shut, and your
                // typing in the box it was in (his ask 2026-11-23).
                let back = mp_ui::scroll::back(&std::mem::take(&mut p.back));
                let typed = p.typed.take().map_or_else(Task::none, iced::widget::operation::focus);
                return Task::batch([input_region(p.id, vec![hit]), back, typed]);
            }
            // Gone in: what it keeps read off it while it still shows (`left_shut` then
            // drops it). A read runs only after the surfaces are built again from the
            // shell, so one sent as the panel was dropped found nothing (chat 9's spots,
            // found 2026-11-23 in iced_exwlshell's `run_action`): read first, drop after.
            mp_ui::drawer::Event::Closed if !p.open() => return calendar::read_kept().map(|(spots, typed)| Message::CalShut(spots, typed)),
            mp_ui::drawer::Event::Closed => {}
        }
        Task::none()
    }

    /// The left panel's kept spots and typing box read: kept for the next open, and the
    /// panel gone, unless the pointer came back on it meanwhile (then a move to another
    /// screen is off too). On its way to another screen (`left_hover`), it opens there.
    fn left_shut(&mut self, spots: Vec<(iced::widget::Id, iced::Vector)>, typed: Option<iced::widget::Id>) -> Task<Message> {
        let Some(p) = self.calendar.take_if(|p| !p.open()) else {
            self.calendar_to = None;
            return Task::none();
        };
        let id = p.id;
        self.calendar_kept = p.kept();
        (self.calendar_kept.spots, self.calendar_kept.typed) = (spots, typed);
        let moved = self.calendar_to.take().map_or_else(Task::none, |output| self.open_left(output, false, false));
        Task::batch([iced::window::close(id), moved])
    }

    /// The timer's ends passed: each told as a notice (an end found late passes quietly).
    fn timer_end(&mut self) {
        for (title, words) in self.timer.step(calendar::timer::now()) {
            notices::post("Calendar", &title, &words);
        }
    }

    /// The left panel's insides (Calendar Panel step 3): a day, a task, your typing.
    fn calendar_act(&mut self, act: calendar::Act) -> Task<Message> {
        let Some(p) = &mut self.calendar else { return Task::none() };
        let full = p.full;
        let task = p.act(act, &mut self.calendar_file, &mut self.timer).map(Message::Cal);
        // The timed item moved, renamed or deleted (a delete stops its timer).
        self.timer.follow(&self.calendar_file);
        // Its corner button grew or shrank it.
        if p.full != full {
            return Task::batch([task, self.left_size()]);
        }
        task
    }

    /// The pointer came onto or left a right-side zone: the corner's opens the tools when
    /// none show and holds them (`Hold::edge`); the right band's opens nothing till step
    /// 3's right panel. The keys follow the corner too (`Hold::keys`: Esc with the pointer
    /// pushed against the screen's edge, the left panel's fix of 2026-11-23). Tools on
    /// another screen move here, as the left panel does (`left_hover`, `tools_shut`).
    fn tools_hover(&mut self, id: Id, on: bool) -> Task<Message> {
        let Some(s) = self.screens.values().find(|s| s.corner_zone == id) else { return Task::none() };
        let (hole, name) = (s.hole(), s.output().to_string());
        match &mut self.tools {
            Some(p) if p.output == name => {
                p.hold.edge(on);
                self.sheet_keys(&name)
            }
            Some(p) if on && hole > 0.0 => {
                p.hold.shut = true;
                self.tools_to = Some(name);
                self.tools_shut()
            }
            // Off this zone again before they moved here: they only go.
            Some(_) => {
                self.tools_to.take_if(|o| *o == name);
                Task::none()
            }
            None if on && hole > 0.0 => self.open_tools(name),
            None => Task::none(),
        }
    }

    /// The tools, opened from the corner's zone, their pictures made and their lists read
    /// with them: on their screen's sheet, made now when the bar's menu has none.
    fn open_tools(&mut self, name: String) -> Task<Message> {
        let pictures = recorder::Pictures::new(&self.colours);
        self.tools = Some(Tools { hold: hold::Hold::new(false, true), pictures, output: name.clone(), after: None, menu: None, rows: [Rectangle::default(); 2], saved: [record::saved(), record::shots()] });
        let Some(s) = self.screens.values_mut().find(|s| s.output() == name) else { return Task::none() };
        if s.menu.is_none() {
            return sheet(s, false);
        }
        self.sheet_keys(&name)
    }

    /// The tools' own word: the pointer on them (or a menu of theirs), gone in.
    fn tools_event(&mut self, event: MenuEvent) -> Task<Message> {
        let Some(p) = &mut self.tools else { return Task::none() };
        match event {
            MenuEvent::Hover(on) => {
                p.hold.hover(on);
                let output = p.output.clone();
                return self.sheet_keys(&output);
            }
            MenuEvent::Dismiss => p.hold.shut = true,
            // Gone in: they go (`tools_shut`).
            MenuEvent::Closed if !p.open() => return self.tools_shut(),
            _ => {}
        }
        Task::none()
    }

    /// A press in the tools (`recorder::Tool`): a recording on their screen, Save Clip, a
    /// gear's menu, a shot (the tools fold first, a pinned one too), a list shown or hidden,
    /// a row's open and folder (the tools shut, as Caelestia's) or delete, the switches.
    fn tool(&mut self, tool: recorder::Tool) -> Task<Message> {
        use recorder::Tool;
        let Some(p) = &mut self.tools else { return Task::none() };
        let (output, c) = (p.output.clone(), &self.colours);
        match tool {
            Tool::Pause => self.capture.act(capture::Kind::Pause { scribe: false }, &output, None, c),
            Tool::Stop => self.capture.act(capture::Kind::Stop { scribe: false }, &output, None, c),
            Tool::Save => self.capture.act(capture::Kind::Replay, &output, None, c),
            Tool::Gear(l) => {
                p.menu = Some(l);
                if l == 0 {
                    self.capture.read_screens();
                }
            }
            // The camera turns to the middle and its flash pops out and back first; the
            // tools fold once it has (`Aimed`), then the shot or the recording starts.
            Tool::Shot(shot) => p.after = Some(capture::Kind::Shot(shot)),
            Tool::Record { region } => p.after = Some(capture::Kind::Record { region }),
            // With the pointer still on the camera (or its corner), a recording or a
            // whole-screen shot runs at once and the camera stays (his asks 2026-11-28).
            // niri leaves the menus' layers out of a whole-screen shot (dots' layer rule
            // `block-out-from "screen-capture" kind="hide"`); its area picker saves the
            // screen as shown, so that one still folds first.
            Tool::Aimed => match p.after {
                Some(kind @ (capture::Kind::Record { .. } | capture::Kind::Shot(capture::Shot::Screen))) if p.hold.open(false) => {
                    p.after = None;
                    return Task::done(Message::CaptureRun(kind, output, None));
                }
                Some(_) => p.hold.shut = true,
                None => {}
            },
            Tool::Mode(n) => self.tools_mode = (self.tools_mode as i32 + n).rem_euclid(camera::MODES.len() as i32) as usize,
            Tool::Swatch(l) => self.tools_shown[l] = !self.tools_shown[l],
            Tool::Open(l, i) | Tool::Folder(l, i) => {
                if let Some(saved) = p.saved[l].get(i) {
                    match (matches!(tool, Tool::Open(..)), l) {
                        (true, 0) => record::play(&saved.path),
                        (true, _) => record::view(&saved.path),
                        (false, 0) => record::show(&record::folder()),
                        (false, _) => record::show(&record::shots_folder()),
                    }
                    p.hold.shut = true;
                }
            }
            // To the Bin, no question (his call 2026-11-03): the one shared Bin.
            Tool::Trash(l, i) => {
                if p.saved[l].get(i).is_some_and(|saved| mp_ui::bin::bin(&saved.path).is_ok()) {
                    p.saved[l].remove(i);
                }
            }
            // Dark / light (mp-theme taps the shell back), do not disturb.
            Tool::Theme => niri::act(json!({ "Spawn": { "command": ["mp-theme", "toggle"] } })),
            Tool::Quiet => notices::set_quiet(!notices::quiet()),
            Tool::Row(l, at) => p.rows[l] = at,
        }
        Task::none()
    }

    /// Whether the right panel `p` shows: its own rule, the pointer on the tools or their
    /// corner under it holding it too (Caelestia's `inSidebarArea`).
    fn right_open(&self, p: &right::Panel) -> bool {
        p.open(self.tools.as_ref().is_some_and(|t| t.output == p.output && t.hold.keys()))
    }

    /// The pointer came onto or left the right band's zone: the right panel opens there when
    /// none shows (switched on in Settings) and holds while it is there; one on another
    /// screen moves here, as the tools do (`tools_hover`, `right_shut`).
    fn right_hover(&mut self, id: Id, on: bool) -> Task<Message> {
        let Some(s) = self.screens.values().find(|s| s.side_zone == id) else { return Task::none() };
        let (hole, name) = (s.hole(), s.output().to_string());
        let opened = match &mut self.right {
            Some(p) if p.output == name => {
                p.hold.edge(on);
                self.sheet_keys(&name)
            }
            Some(p) if on && hole > 0.0 => {
                p.hold.shut = true;
                self.right_to = Some(name);
                Task::none()
            }
            // Off this zone again before it moved here: it only goes.
            Some(_) => {
                self.right_to.take_if(|o| *o == name);
                Task::none()
            }
            None if on && hole > 0.0 && self.right_on => self.open_right(name),
            None => Task::none(),
        };
        opened
    }

    /// The right panel, opened from its band on screen `name`: its page read, on its
    /// screen's sheet (made now when the bar's menu has none); the page's fonts loaded
    /// on its first open (245 KB, `page::FONTS`).
    fn open_right(&mut self, name: String) -> Task<Message> {
        self.right = Some(right::Panel::new(name.clone(), &self.right_kept, self.right_page.as_deref(), &self.colours));
        // Scribe's recordings' lengths not yet read.
        let jobs = Task::done(Message::Right(right::Msg::Jobs));
        let fonts = Task::batch([jobs, if std::mem::replace(&mut self.page_fonts, true) { Task::none() } else { Task::batch(mp_ui::page::FONTS.map(|f| iced::font::load(f).discard())) }]);
        let Some(s) = self.screens.values_mut().find(|s| s.output() == name) else { return fonts };
        if s.menu.is_none() {
            return Task::batch([fonts, sheet(s, false)]);
        }
        Task::batch([fonts, self.sheet_keys(&name)])
    }

    /// The right panel's own word on the sheet: the pointer on it, its slide's way, gone
    /// in (its lists' spots read off it first, then `right_shut`).
    fn right_event(&mut self, event: MenuEvent) -> Task<Message> {
        let open = self.right.as_ref().is_some_and(|p| self.right_open(p));
        let Some(p) = &mut self.right else { return Task::none() };
        match event {
            MenuEvent::Hover(on) => {
                p.hold.hover(on);
                let output = p.output.clone();
                return self.sheet_keys(&output);
            }
            MenuEvent::Dismiss => p.hold.shut = true,
            // On its way out, it has been laid out: its lists back where they were as it
            // shut.
            MenuEvent::Out(true) => return mp_ui::scroll::back(&std::mem::take(&mut p.back)),
            // Gone in: what it keeps read off it while it still shows (a read sent as it
            // was dropped found nothing: the left panel's find, 2026-11-23).
            MenuEvent::Closed if !open => return mp_ui::scroll::spots(vec![right::list()]).map(Message::RightShut),
            _ => {}
        }
        Task::none()
    }

    /// The right panel all the way in, its spots read: kept for the next open (the tab,
    /// the spots) and dropped, unless it opened again meanwhile (then a move is off too).
    /// On its way to another screen (`right_hover`), it opens there.
    fn right_shut(&mut self, spots: Vec<(iced::widget::Id, iced::Vector)>) -> Task<Message> {
        let open = self.right.as_ref().is_some_and(|p| self.right_open(p));
        let Some(p) = self.right.take_if(|_| !open) else {
            self.right_to = None;
            return Task::none();
        };
        self.right_kept = right::Kept { tab: p.tab, spots, lengths: p.lengths };
        let close = self.close_sheet(&p.output);
        let moved = self.right_to.take().map_or_else(Task::none, |name| self.open_right(name));
        Task::batch([close, moved])
    }

    /// The tools gone in: dropped, unless they opened again meanwhile (then a move to
    /// another screen is off too). On their way to another screen (`tools_hover`), they
    /// open there.
    fn tools_shut(&mut self) -> Task<Message> {
        let Some(p) = self.tools.take_if(|p| !p.open()) else {
            self.tools_to = None;
            return Task::none();
        };
        let close = self.close_sheet(&p.output);
        // niri's shot (or the recording) once they are all the way in and their sheet asked
        // away when nothing else is on it (the window shot: niri's focused one, as the tools
        // never take it).
        let Some(kind) = p.after else {
            let moved = self.tools_to.take().map_or_else(Task::none, |name| self.open_tools(name));
            return Task::batch([close, moved]);
        };
        self.tools_to = None;
        close.chain(Task::done(Message::CaptureRun(kind, p.output, None)))
    }

    /// A gear's settings menu: a pick sets it and shuts the menu (Caelestia's), as a click
    /// off it does.
    fn capture_event(&mut self, out: capture::Out) {
        if let capture::Out::Set(set) = out {
            self.capture.set(set);
        }
        if let Some(p) = &mut self.tools {
            p.menu = None;
        }
    }

    /// A share waiting on the card: the card on every screen; no longer waiting
    /// (answered, or its app gave up): the cards go.
    fn share_sync(&mut self) -> Task<Message> {
        match (share::waiting(), self.sharing.is_some()) {
            (true, false) => self.open_share(),
            (false, true) => self.close_share(),
            _ => Task::none(),
        }
    }

    /// The share card on the screen in use (where Share was pressed: niri's focused screen,
    /// the first when it names none; his ask 2026-11-22), made as the capture pop-up is,
    /// holding the keyboard (Esc); open on the tab of the kind the app asked for.
    fn open_share(&mut self) -> Task<Message> {
        let focused = niri::focused_output();
        let Some(screen) = self.screens.values().find(|s| focused.as_deref() == Some(s.output())).or_else(|| self.screens.values().next()) else { return Task::none() };
        let id = Id::unique();
        let made = Task::done(Message::NewLayerShell { settings: capture_layer(screen, KeyboardInteractivity::Exclusive), id });
        let size = screen.size();
        let shape = size.height / size.width.max(1.0);
        // The windows read now (the bar keeps no names), in the bar's order: screen by
        // screen, its workspaces left to right, then as they opened.
        let d = niri::desktop();
        let mut windows: Vec<((String, u64, u64), Listed)> = niri::named_windows()
            .into_iter()
            .filter_map(|(id, workspace, app_id, title)| {
                let w = d.workspaces.iter().find(|w| Some(w.id) == workspace)?;
                let picture = self.programs.get(&app_id).map(|p| p.0).unwrap_or_else(|| category::index(category::pick(&app_id, "")));
                // Leading picture signs off (Claude Code's spinner, as niri's title strips did).
                let title = title.trim_start_matches(|c: char| !(c.is_alphanumeric() || c.is_ascii_punctuation())).to_string();
                let name = if title.is_empty() { app_id } else { title };
                Some(((w.output.clone(), w.idx, id), Listed { id, name, picture }))
            })
            .collect();
        windows.sort_by(|a, b| a.0.cmp(&b.0));
        let c = &self.colours;
        let big = |svg: &'static [u8]| icon::Pair::new(svg, style::ICON_XL, c.on_surface, c.on_primary);
        let tab = |svg: &'static [u8]| icon::Pair::new(svg, style::ICON_LG, c.on_surface_variant, c.primary);
        self.sharing = Some(Sharing {
            id,
            windows: windows.into_iter().map(|(_, w)| w).collect(),
            screens: niri::screens().into_iter().map(|(name, model, _)| (name, model)).collect(),
            programs: category::pictures().iter().map(|(_, svg, _)| big(svg)).collect(),
            screen: big(pic!("bx-desktop")),
            tabs: [tab(pic!("bx-window")), tab(pic!("bx-desktop"))],
            shape,
            room: size.height,
            tab: usize::from(share::screens()),
            picked: None,
        });
        made
    }

    fn close_share(&mut self) -> Task<Message> {
        self.sharing.take().map_or_else(Task::none, |s| iced::window::close(s.id))
    }

    /// The share card: a tab shown, a tile picked, Go Live (shares the pick), or Cancel,
    /// Esc, a click off it (nothing shared). The card goes with its answer.
    fn share_card(&mut self, out: capture::Out) -> Task<Message> {
        let Some(sharing) = &mut self.sharing else { return Task::none() };
        let pick = match out {
            capture::Out::Tab(tab) => {
                sharing.tab = tab;
                return Task::none();
            }
            capture::Out::Choose(it) => {
                sharing.picked = Some(it);
                return Task::none();
            }
            capture::Out::Go => match sharing.picked.clone() {
                Some(capture::Shared::Screen(name)) => share::Pick::Screen(name),
                Some(capture::Shared::Window(id)) => share::Pick::Window(id),
                None => return Task::none(),
            },
            capture::Out::Close => share::Pick::Cancel,
            _ => return Task::none(),
        };
        let close = self.close_share();
        share::answer(pick);
        close
    }

    fn view(&self, id: Id) -> Element<'_, Message> {
        if let Some(sharing) = self.sharing.as_ref().filter(|s| s.id == id) {
            let tiles = if sharing.tab == 0 {
                sharing.windows.iter().map(|w| capture::ShareTile { picture: &sharing.programs[w.picture], name: &w.name, is: capture::Shared::Window(w.id) }).collect()
            } else {
                sharing.screens.iter().map(|(name, model)| capture::ShareTile { picture: &sharing.screen, name: model, is: capture::Shared::Screen(name.clone()) }).collect()
            };
            return capture::share([&sharing.tabs[0], &sharing.tabs[1]], sharing.tab, tiles, sharing.picked.as_ref(), sharing.shape, sharing.windows.len().max(sharing.screens.len()), sharing.room, &self.colours).map(Message::ShareCard);
        }
        if let Some(music) = self.music.as_ref().filter(|m| m.shows_window(id)) {
            return music.window_view();
        }
        // The top drawer: the panels side by side, the music box's page among them, the
        // view sliding to the one picked (Caelestia's dashboard, Windows' `.dash-row`).
        if let Some(music) = self.music.as_ref().filter(|m| m.shows(id)) {
            let s = music::size();
            let on = music.screen();
            let screen = self.screens.values().find(|s| on.is_none_or(|o| s.output() == o)).map_or(Size::ZERO, Screen::size);
            return music.view(id, screen, |page| {
                let mut pages: Vec<Element<'_, Message>> = (0..PANELS.len()).map(|_| Space::new().width(s.width).height(s.height).into()).collect();
                pages[MUSIC_PANEL] = page;
                mp_ui::slide::slide(pages, self.panel).into()
            });
        }
        if let Some(p) = self.calendar.as_ref().filter(|p| p.id == id) {
            let screen = self.screens.values().find(|s| s.output() == p.output).map_or(Size::ZERO, Screen::size);
            return calendar::view(p, &self.calendar_file, &self.timer, (self.now.date(), self.now.minute()), self.colours, &self.pictures.arrows, &self.pictures.calendar, screen, Message::Left, Message::Cal);
        }
        if self.screens.values().any(|s| s.side_zone == id || s.corner_zone == id || s.calendar_zone == id) {
            return mouse_area(Space::new().width(Fill).height(Fill)).on_enter(Message::Zone(id, true)).on_exit(Message::Zone(id, false)).into();
        }
        if let Some(start) = self.start.as_ref().filter(|s| s.id == id) {
            let body = start::Start { apps: &start.apps, width: start.width, query: &start.query, colours: self.colours, pictures: &start.pictures };
            let list = menu::embed(body, move |i| Message::Menu(id, MenuEvent::Pick(i))).closes(move || Message::Menu(id, MenuEvent::Dismiss));
            // Google's search bar under the list, the cog a button joined to its end
            // (Material Look app step 6, his asks). The list comes first, so it hears Esc, Enter and the arrows before
            // the bar (which takes the letters, and would drop the keys on Esc).
            let cog = mp_ui::bar::picture(&start.pictures.cog, Some(Message::Menu(id, MenuEvent::Pick(start::SETTINGS))));
            let bar = mp_ui::search::field(start::field_id(), "Search", &start.query, Message::StartQuery, None, true, Length::Fill, &start.pictures.glass, Some(cog), &self.colours);
            // As wide as the list: a column holding a Fill child turns Fill itself.
            let insides = iced::widget::column![list, bar].spacing(style::SPACE_150).width(start.width);
            // Its insides on one card, as every bar menu's (Caelestia Menus pick 7).
            let card = mp_ui::card::section(container(insides).padding(style::MENU_PAD), &self.colours);
            let screen = self.screens.values().find(|s| s.output() == start.output).map_or(Size::ZERO, Screen::size);
            return mp_ui::drawer::drawer(card, start.open, screen, self.colours, Message::StartBox).bottom().into();
        }
        // A bar menu's click catcher, and any surface of no part: nothing drawn.
        let Some(s) = self.screens.values().find(|s| s.strip == id || s.menu == Some(id)) else {
            return Space::new().into();
        };
        let c = &self.colours;
        let d = niri::desktop();
        let net = net::net();
        if s.menu == Some(id) {
            // Every button's page, so the menu fades one out as the next comes in.
            let [prev, next] = &self.pictures.arrows;
            let window_rows = self.window_rows(&d, id);
            let apple_rows = self.apple_rows(id);
            let pages = s
                .buttons
                .iter()
                .map(|(pop, b)| {
                    let body: Box<dyn menu::Page> = match pop {
                        Pop::Clock => Box::new(calendar::Calendar { today: self.now.date(), picked: None, month: None, width: None, marks: None, small: false, days: self.calendar_on, colours: *c, prev: prev.clone(), next: next.clone() }),
                        Pop::Apple => Box::new(bare_page(&apple_rows)),
                        Pop::Window => Box::new(bare_page(&window_rows)),
                        Pop::Bell => Box::new(notices_list::List { data: self.bell.as_ref(), pinned: s.pinned, tall: s.size().height / 2.0, colours: *c, cards: &self.pictures.notices, kept: &self.bell_kept }),
                    };
                    (b.at.x, body)
                })
                .collect();
            let current = s.buttons.iter().position(|(p, _)| *p == s.shown).unwrap_or(0);
            // The pop-ups on every sheet, growing out of the corner while any pops up
            // (Caelestia Menus step 4).
            let cards = popups::Popups { cards: &self.popups, colours: *c, pictures: &self.pictures.notices };
            let popout = popout::Popout::new(pages, current, s.opened, s.size(), *c, move |e| Message::Menu(id, e)).notices(Box::new(cards), move |e| Message::NoticeBox(id, e));
            // The Apple menu and the window menu: `drop`'s rows on the sheet's top layer in
            // their bare page's place (`menu::Bare`), the sheet's left edge and the bar its origin.
            let rows = match s.shown {
                Pop::Apple => Some(apple_rows),
                Pop::Window => Some(window_rows),
                _ => None,
            };
            let popout = match (s.buttons.iter().find(|(p, _)| s.opened && s.shown == *p), rows) {
                (Some((_, b)), Some(rows)) if !rows.is_empty() => {
                    let size = Size::new(mp_ui::drop::width(&rows), mp_ui::drop::height(&rows));
                    let card = popout::menu_card(&mp_ui::shape::Frame::read(s.size()), b.at.x, size);
                    let at = iced::Point::new(card.x - (s.size().width - s.sheet_width), card.y - style::BAR);
                    popout.over(mp_ui::drop::layer(rows, None, *c, at, Size::new(s.sheet_width, s.hole()), Message::Menu(id, MenuEvent::Dismiss)))
                }
                _ => popout,
            };
            // The right panel on its screen's sheet, out of the frame's right side between
            // the bell's menu and the tools (Right Panel Split step 3).
            let popout = match self.right.as_ref().filter(|p| p.output == s.output()) {
                Some(p) => {
                    let popout = popout.side(right::view(p, self.right_page.as_deref(), self.voice_page, self.capture.scribe(), *c).map(Message::Right), self.right_open(p), Message::RightPanel);
                    // Its menu (a dictionary, a group) on the sheet's top layer (`Popout::over`).
                    if p.list.is_some() && self.right_open(p) { popout.over(right::menu(p, Size::new(s.sheet_width, s.hole()), *c).map(Message::Right)) } else { popout }
                }
                None => popout,
            };
            // The tools on their screen's sheet, out of the bottom-right corner (Right Panel
            // Split step 2); their clock re-drawn with each `CaptureTick`.
            let Some(p) = self.tools.as_ref().filter(|p| p.output == s.output()) else { return popout.into() };
            let tools = recorder::Tools {
                live: self.capture.live(),
                starting: self.capture.starting(),
                replay: self.capture.replay(),
                quiet: notices::quiet(),
                dark: self.colours.dark,
                saved: &p.saved,
                shown: self.tools_shown,
                mode: self.tools_mode,
                after: p.after,
                // The middle of the screen on the sheet (its top right is under the bar).
                middle: iced::Point::new(s.sheet_width - s.size().width / 2.0, s.size().height / 2.0 - style::BAR),
                pictures: &p.pictures,
                colours: self.colours,
            };
            let popout = popout.tools(recorder::view(&tools).map(Message::Tool), p.open(), Message::Tools);
            // A gear's menu on the sheet's top layer (`Popout::over`), under its row.
            return match p.menu.filter(|_| p.open()) {
                Some(l) => popout.over(self.capture.menu(l, p.rows[l], Size::new(s.sheet_width, s.hole()), &p.pictures.menu, c).map(Message::Capture)).into(),
                None => popout.into(),
            };
        }
        // A button whose menu shows while the pointer is on its column (`columns`).
        let button = |content: Element<'static, Message>, pop: Pop| measured(mouse_area(content), move |at| Message::ButtonAt(id, pop, at));
        // A Mac's menu bar (Apple Look step 13, his picks 2026-12-09): no boxes, every item
        // bare on the bar, `BAR_IN` past what it holds, centred top to bottom; pictures
        // and words in the bar's ink (`bar_ink`), no hover look; a patch behind the item
        // whose menu shows (`patch` below). macOS 27's numbers since step 18.
        let p = &self.pictures;
        let ink = bar_ink(s.dark);
        // Words and symbols `BAR_LIFT` over the row's middle, as his MacBook's (a centred
        // part `2 x BAR_LIFT` taller at its foot).
        let lifted = |part: Element<'static, Message>| -> Element<'static, Message> { container(part).padding(iced::Padding { bottom: 2.0 * style::BAR_LIFT, ..Default::default() }).into() };
        // Apple's status symbols: SF Pro Semibold 13 / 16 in a 16 box (Apple Look step 19).
        let pic = move |symbol: char| lifted(mp_ui::symbol::text(symbol, style::BAR_TEXT, style::BAR_ICON as f32).color(ink).into());
        let item = |content: Element<'static, Message>| -> Element<'static, Message> { container(content).padding([0.0, style::BAR_IN]).center_y(style::BAR_ROW).into() };
        let words = move |s: String| lifted(text(s).size(style::BAR_TEXT.size).line_height(iced::Pixels(style::BAR_TEXT.line)).font(style::BAR_TEXT.font()).color(ink).into());

        // Left: the workspaces, this screen's in niri's order, each with its windows'
        // pictures (in opening order: niri's ids only grow).
        let slots = d
            .workspaces
            .iter()
            .filter(|w| w.output == s.output())
            .map(|w| {
                let windows = d.windows.iter().filter(|x| x.workspace == Some(w.id)).filter_map(|x| Some((x.id, category::pictures()[self.programs.get(&x.app_id)?.0].2))).collect();
                workspaces::Slot { id: w.id, current: w.active, windows }
            })
            .collect();
        let left = Workspaces { slots, ink, on_click: Box::new(Message::Workspace) };
        // CachyOS's logo first, in the Apple logo's place (Apple Look step 19, his pick): it
        // opens the Apple menu (step 20); then the workspaces.
        let logo: Element<'static, Message> = button(item(image(p.logo[usize::from(!s.dark)].clone()).width(LOGO as f32).height(LOGO as f32).into()), Pop::Apple).into();
        // The front window's program name after it, a Mac's front app (its menu: Close,
        // Full Screen, Float or Tile, Full Width); none with no window in front.
        let name = self.front(&d).map(|(_, name)| {
            let words = text(name).size(NAME.size).line_height(iced::Pixels(NAME.line)).font(NAME.font()).color(ink).wrapping(text::Wrapping::None);
            button(container(words).padding(iced::Padding { left: NAME_IN[0], right: NAME_IN[1], bottom: 2.0 * style::BAR_LIFT, ..Default::default() }).center_y(style::BAR_ROW).into(), Pop::Window)
        });
        // The logo's item `BAR_END` from the screen's side (macOS 27's `Group - Leading`).
        let left = row![Space::new().width(style::BAR_END), measured(row![logo].push(name).push(left).align_y(Center), move |at| Message::GroupAt(id, Group::Left, at))].align_y(Center);

        // Right, only what a Mac's menu bar shows (Apple Look step 19, his pick 2026-12-11:
        // the shortcuts, Settings' cog, bell and speaker went): the weather (a Mac's
        // Weather menu bar control, macOS 15.2+; `weather.rs`: its sky picture,
        // `SPACE_50`, the °F; none with no station file; a picture only, no press), the
        // wifi (none on a cable: a Mac shows none, and Apple's cable symbol drew as a
        // drive), then the date and time (a Mac's clock at the bar's end; it drops the
        // clock menu).
        let (sky, said) = self.weather.shown();
        let weather = self.weather.set().then(|| item(row![pic(SKY[sky as usize]), words(said)].spacing(style::SPACE_50).align_y(Center).into()));
        let clock = row![words(self.now.day()), words(self.now.time())].spacing(DATE_GAP).align_y(Center);
        let right = row![].push(weather).push(network(net).map(|n| item(pic(n).into()))).push(button(item(clock.into()), Pop::Clock)).align_y(Center);
        let right = measured(right, move |at| Message::GroupAt(id, Group::Right, at));
        // The clock's words `BAR_END_RIGHT` from the screen's side; its item keeps `BAR_IN`
        // after them so its patch stays even.
        let right = row![right, Space::new().width(style::BAR_END_RIGHT - style::BAR_IN)].align_y(Center);
        // The items' row `BAR_TOP` down the bar, centred (a MacBook's bar).
        let items = container(row![left, Space::new().width(Fill), right].height(style::BAR_ROW).align_y(Center)).padding(iced::Padding { top: style::BAR_TOP, ..Default::default() }).height(Fill);

        // The open item's patch, under the items (iced paints a later stack child on top,
        // so a patch over them would hide them): its button and `BAR_PATCH_OUT` past each
        // side, `BAR_PATCH_UP` above the row to its foot, round ends (macOS 27's
        // `Selection`), the current workspace's patch (`workspaces::patch`).
        let open = s.buttons.iter().find(|(pop, _)| s.opened && s.menu.is_some() && s.shown == *pop).map(|(_, b)| b.at);
        let patch: Element<'_, Message> = match open {
            Some(at) => {
                let face = workspaces::patch(ink);
                let block = container(Space::new()).width(at.width + 2.0 * style::BAR_PATCH_OUT).height(style::BAR_ROW + style::BAR_PATCH_UP).style(move |_| container::Style {
                    background: Some(face.into()),
                    border: border::rounded(style::BAR_CORNER),
                    ..Default::default()
                });
                let up = Space::new().height(style::BAR_TOP - style::BAR_PATCH_UP);
                iced::widget::column![up, row![Space::new().width((at.x - style::BAR_PATCH_OUT).max(0.0)), block]].into()
            }
            None => Space::new().into(),
        };

        // The music zone: the empty bar under the music box, between the workspaces and the
        // right items (his ask 2026-11-22, "the width of the music panel (empty space)";
        // the middle is empty since Apple Look step 13), once both are laid out.
        let span = mp_ui::drawer::rest(s.strip_at.width, music::size());
        let [l, r] = s.groups;
        let zones = [(l.x + l.width, r.x)].map(|(from, to)| {
            let (from, to) = (from.max(span.x), to.min(span.x + span.width));
            Rectangle { x: from, width: (to - from).max(0.0), ..Rectangle::default() }
        });
        let zones = s.groups.iter().all(|g| g.width > 0.0).then_some(zones).into_iter().flatten();
        // The four menu buttons' columns and the music zone, the bar's whole height
        // (Caelestia's `checkPopout` asks what is under the pointer along the bar alone),
        // laid over it: a click anywhere up or down one opens its menu (the zone the
        // music box), and the pointer goes from it into the menu without crossing bare bar.
        let mut spots: Vec<(Option<Pop>, Rectangle)> = s.buttons.iter().map(|(p, b)| (Some(*p), b.at)).chain(zones.map(|z| (None, z))).filter(|(_, at)| at.width > 0.0).collect();
        spots.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let mut columns: Vec<Element<'_, Message>> = Vec::new();
        let mut x = 0.0;
        for (pop, at) in spots {
            columns.push(Space::new().width(at.x - x).into());
            let column = mouse_area(Space::new().width(at.width).height(Fill));
            // A click opens its menu (a Mac's menu bar, his pick 9), on the music zone the
            // music box (pick 12: a click only, no hover).
            columns.push(match pop {
                Some(pop) => column.on_enter(Message::ButtonHover(id, pop, true)).on_exit(Message::ButtonHover(id, pop, false)).on_press(Message::ButtonPress(id, pop)).into(),
                None => column.on_press(Message::MusicPress(id)).into(),
            });
            x = at.x + at.width;
        }
        // A click on the bar no button took shuts an open menu (iced's `mouse_area` hears
        // only a press no part under it took). The items are the stack's base: a stack takes
        // its size from its base layer alone and lays every other layer inside it, so the
        // patch goes under with `push_under` (as the first child, an empty patch sized the
        // whole bar 0 x 0 and nothing on it showed, 2026-12-10).
        // No ground: the wallpaper shows (a Mac's clear bar, Apple Look step 19), under the
        // shade and corners (`Ground`).
        let ground = iced::widget::canvas(Ground { dark: s.dark }).width(Fill).height(Fill);
        let bar = container(stack![items, row(columns)].push_under(patch).push_under(ground)).width(Fill).height(Fill).style(move |_| container::Style { text_color: Some(ink), ..Default::default() });
        let strip = mouse_area(bar).on_press(Message::BarPress);
        measured(strip, move |at| Message::StripAt(id, at)).into()
    }
}

/// A pop-up's keyboard while the pointer is on its card (or the gaps joined to it) or,
/// for one opened from the top bar, on its screen's bar; let go otherwise (his asks
/// 2026-11-12, Pop-up Title Strips; the strip that showed it went in Search Look step 3,
/// the holding stays).
/// The left panel shut on purpose (Esc, Super+C) under a resting pointer: the window
/// that will be under it takes the keys (`niri::focus_under`; its sheet's top is the
/// bar's edge, its left the screen's).
/// An edge's hover strip on screen `s`: an empty surface on the Top layer that takes no
/// room and no keys.
fn zone(s: &Screen, anchor: Anchor, size: LayerSize, margin: Margin, namespace: &str) -> NewLayerShellSettings {
    NewLayerShellSettings {
        anchor,
        layer: Layer::Top,
        exclusive_zone: Some(0),
        size,
        margin: Some(margin),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::Output(s.info.wl_output()),
        namespace: Some(namespace.into()),
        ..Default::default()
    }
}

/// The left panel's surface: across the whole screen under the bar at full size, else
/// from the left edge as wide as its card and shadow need (`drawer::left_room`).
fn left_layout(full: bool, screen: Size) -> (Anchor, LayerSize) {
    if full {
        return (Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right, LayerSize::FILL);
    }
    let width = mp_ui::drawer::left_room(side::WIDTH, screen);
    (Anchor::Top | Anchor::Bottom | Anchor::Left, LayerSize::fill_height(width as u32))
}

fn left_keys(p: &calendar::Panel) {
    niri::focus_under(p.id, Some(p.output.clone()), |at, _| Some(at + iced::Vector::new(0.0, style::BAR)));
}

fn keys(id: Id, want: bool) -> Task<Message> {
    Task::done(Message::KeyboardInteractivityChange { id, keyboard_interactivity: keyboard(want) })
}

fn keyboard(want: bool) -> KeyboardInteractivity {
    if want { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None }
}

/// The parts of a menu's surface that take the mouse: its shown boxes.
fn input_region(id: Id, hits: Vec<Rectangle>) -> Task<Message> {
    let region = RegionActionCB::new(move |region| {
        for hit in &hits {
            let _ = region.add(hit.x as i32, hit.y as i32, hit.width as i32, hit.height as i32);
        }
    });
    Task::done(Message::SetInputRegion { id, callback: region })
}

/// The share card's surface on `screen` (the capture pop-ups' until 2026-11-26): the
/// whole screen in the overlay layer, over the strip and a full-screen window, its
/// windows blurred by niri (the `mp-shell-capture` layer rule, in dots).
fn capture_layer(screen: &Screen, keys: KeyboardInteractivity) -> NewLayerShellSettings {
    NewLayerShellSettings {
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        layer: Layer::Overlay,
        exclusive_zone: Some(-1),
        size: LayerSize::FILL,
        keyboard_interactivity: keys,
        output_option: OutputOption::Output(screen.info.wl_output()),
        namespace: Some("mp-shell-capture".into()),
        ..Default::default()
    }
}

/// The bar's menu's sheet on screen `s`, made when none is there (the menu or the side
/// panel opening): from the menu to the screen's right edge under the bar, sized by what
/// it holds (`popout.rs`, his pick "Pinned right"); its keys at once when `keys`.
fn sheet(s: &mut Screen, keys: bool) -> Task<Message> {
    if s.menu.is_some() {
        return Task::none();
    }
    let id = Id::unique();
    (s.menu, s.menu_over, s.menu_in) = (Some(id), false, !s.opened);
    let settings = NewLayerShellSettings {
        anchor: Anchor::Top | Anchor::Right,
        // Over mp-wallpaper's frame and its shadow (`Top`).
        layer: Layer::Overlay,
        // -1 = placed on the whole screen, as the bar, so nothing reserving an edge
        // moves it.
        exclusive_zone: Some(-1),
        // The menu sizes its sheet (`MenuEvent::Size`).
        size: LayerSize::px(1, 1),
        margin: Some(Margin { top: style::BAR as i32, ..Default::default() }),
        // Its keys (Esc) only while the pointer is on what it holds or on the bar.
        keyboard_interactivity: keyboard(keys),
        output_option: OutputOption::Output(s.info.wl_output()),
        namespace: Some("mp-shell-panel".into()),
        ..Default::default()
    };
    Task::done(Message::NewLayerShell { settings, id })
}

/// A bar menu's click catcher `id` on the bar `strip`, one unseen dot on its button `at`:
/// a pop-up taking Wayland's menu grab, so niri closes it (`Message::GrabGone`) on a
/// click off every surface of ours, as a Mac's menu shuts (Apple Look step 11). niri
/// moves the keys with the pointer (focus-follows-mouse), so a sheet shut on losing them
/// would shut as the pointer crossed a window (niri `handle_focus_follows_mouse`); a sheet
/// over the whole screen catching clicks would hold ~20 MB a picture on the big screen.
/// The grab also keeps the pointer off the windows while a menu shows, as a Mac's.
fn grab(strip: Id, id: Id, at: Rectangle) -> Task<Message> {
    use iced_exwlshell::actions::IcedNewPopupSettings;
    use iced_exwlshell::reexport::{PixelSize, Position};
    Task::done(Message::NewPopUp { settings: IcedNewPopupSettings::at_position(strip, PixelSize::px(1, 1), Position { x: at.x as i32, y: 0 }), id })
}

/// The surfaces a message builds again (iced_exwlshell's `redraw_scope`): none for a
/// panel's word on where it takes the pointer (`Hit`, sent every picture while a drawer,
/// the bar's menu or the Start menu moves) and the input region it sets, the rest all.
/// Each Hit built all ~10 surfaces again and repainted every edge zone and bar: the music
/// box opened at ~half speed for its first 0.2 s (self-drive, 2026-11-29). TRAP: a
/// surface not built again keeps its old tree, which borrows the app's data; a message
/// here must change nothing any `view` reads (a Hit only sets a `Rectangle`), or the
/// next layout reads freed memory (CLAUDE.md Gotchas, the Discord-news crash).
fn redraws(message: &Message) -> Scope {
    match message {
        Message::Menu(_, MenuEvent::Hit(_)) | Message::Left(mp_ui::drawer::Event::Hit(_)) | Message::StartBox(mp_ui::drawer::Event::Hit(_)) | Message::SetInputRegion { .. } => Scope::None,
        Message::Music(m) if m.hit() => Scope::None,
        // A bar menu's sheet size, every picture while it glides: only its own surface
        // reads `sheet_width`, and a `LayoutChange` changes nothing the app keeps.
        Message::Menu(id, MenuEvent::Size(_)) | Message::LayoutChange { id, .. } => Scope::Window(*id),
        // Places told every picture while the right panel or its tabs slide (`measured`):
        // the dictionary button's, read only by its menu, which shows at rest and opens on
        // a message that builds every surface (`right::menu`); a `Rectangle`, so no old
        // tree borrows it; the page's, kept nowhere but its column's width, the page's
        // room, a new one sent on as `right::Msg::Room`, which builds them all.
        Message::Right(right::Msg::WordsAt(_) | right::Msg::Page(mp_ui::page::Act::Spot(..))) => Scope::None,
        _ => {
            // With `MP_FRAME_TIMES` on, each message that builds every surface is named
            // (`mpmsg <wall ms> <message>`): the self-drive's report counts them per step,
            // so one sent every picture shows (`drive_times.py`).
            static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("MP_FRAME_TIMES").is_some());
            if *ON {
                eprintln!("mpmsg {:.1} {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1e3), format!("{message:?}").chars().take(90).collect::<String>());
            }
            Scope::All
        }
    }
}

/// What each of the strip's listeners is: a plain thread of its own that waits (so
/// nothing runs in between), and one slot to the app (a burst of changes wakes it once).
fn listener<T: Send + 'static>(wait: impl FnOnce(iced::futures::channel::mpsc::Sender<T>) + Send + 'static) -> iced::futures::channel::mpsc::Receiver<T> {
    let (tx, rx) = iced::futures::channel::mpsc::channel(1);
    std::thread::spawn(move || wait(tx));
    rx
}

/// The left panel's shortcuts (niri's binds, `mp_ui/keys/desktop.kdl`), the first spare
/// real-time signals: 1 Super+C, 2 Super+A, 3 Super+Alt+C, 4 Super+Shift+A.
fn left_key(n: libc::c_int) -> libc::c_int {
    libc::SIGRTMIN() + n
}

/// Super+Alt+R's signal, after the left panel's four: the instant replay's clip saved.
fn save_key() -> libc::c_int {
    libc::SIGRTMIN() + 5
}

/// The self-drive's signal, after the replay's (no key: `pkill -RTMIN+6 -x mp-shell`).
fn drive_key() -> libc::c_int {
    libc::SIGRTMIN() + 6
}

/// Settings (`mp-settings`, Settings Window plan): from the Start menu's cog, started by
/// niri as the programs are.
fn open_settings() {
    niri::act(json!({ "Spawn": { "command": ["mp-settings"] } }));
}

/// Under the clear bar (Apple Look step 19, his pick: KDE Tahoe's numbers where Apple's
/// file is silent; `globalmenu/qml/main.qml` `barTint`): while the words are white, a
/// shade black at 0.128 x (1 - t)^2 down the bar (t 0 at its top, 1 at its foot), and
/// always the screen's two top corners dark, 12 (at most half the bar), `#0e1117` at 95%:
/// a quarter circle's outside drawn as their cubic (controls 0.28 of the corner in).
struct Ground {
    dark: bool,
}

impl<M> iced::widget::canvas::Program<M> for Ground {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: iced::mouse::Cursor) -> Vec<iced::widget::canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path};
        const CORNER: f32 = 12.0;
        let mut f = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        if self.dark {
            for y in 0..bounds.height as u32 {
                let t = (y as f32 + 0.5) / bounds.height;
                f.fill_rectangle(iced::Point::new(0.0, y as f32), Size::new(w, 1.0), Color { a: 0.128 * (1.0 - t).powi(2), ..Color::BLACK });
            }
        }
        let e = CORNER.min(bounds.height / 2.0);
        let corner = |x0: f32, s: f32| {
            Path::new(|b| {
                b.move_to(iced::Point::new(x0, 0.0));
                b.line_to(iced::Point::new(x0 + s * e, 0.0));
                b.bezier_curve_to(iced::Point::new(x0 + s * 0.28 * e, 0.0), iced::Point::new(x0, 0.28 * e), iced::Point::new(x0, e));
                b.close();
            })
        };
        let dark = Color::from_rgba8(0x0e, 0x11, 0x17, 242.0 / 255.0);
        f.fill(&corner(0.0, 1.0), dark);
        f.fill(&corner(w, -1.0), dark);
        vec![f.into_geometry()]
    }
}

/// A program started by niri (`Spawn`), so it is niri's child, not the shell's;
/// one made for a terminal starts inside foot (its `command` says so).
fn launch(app: &apps::App) {
    niri::act(json!({ "Spawn": { "command": app.command } }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_pictures() {
        assert_eq!([net::Net::Cable, net::Net::Off, net::Net::Wifi(0), net::Net::Wifi(100)].map(network), [None, Some(symbol::WIFI_SLASH), Some(symbol::WIFI), Some(symbol::WIFI)]);
        assert_eq!([(0.0, false), (0.5, true), (0.004, false), (0.39, false), (0.4, false), (1.5, false)].map(|(v, m)| speaker(v, m)), [0, 0, 0, 1, 2, 2]);
    }

    /// Measured 2026-12-12: the Mac's Tahoe wallpaper under its bar (68, 135, 178; Y 0.217)
    /// gets white words on his MacBook, ours (117, 175, 210; Y 0.39) black; a grey at
    /// either side of the 0.334 split.
    #[test]
    fn bar_ink_split() {
        assert_eq!([[68.0, 135.0, 178.0], [117.0, 175.0, 210.0], [155.0; 3], [157.0; 3]].map(dark_colour), [true, false, true, false]);
    }
}
