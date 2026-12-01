//! The tools (Right Panel Split step 2, his picks 2026-11-26): what grows up out of the
//! frame's bottom-right corner (`popout.rs` `Popout::tools`), Caelestia's utilities
//! (caelestia-dots/shell @0e6da61 `modules/utilities/`): three `card::section` boxes
//! `SECTION_GAP` apart, the recorder, the screenshots and the switches, as ordinary iced
//! parts. The buttons are Caelestia's quick toggles (`cards/Toggles.qml`: round
//! `IconButton`s in a `ButtonRow` filling the box) = `mp_ui::press::row`, every button
//! `Width::Fill` (his ask: "have the new quick toggles buttons fill the horizontal width
//! of the section boxes they are in"), in the music player's look (`music/main_page.rs`
//! `player_bar`): `wash` faces, `ink` pictures, round at rest, `CORNER_SMALL` while held;
//! one that is on (Pause while paused, Do not disturb while quiet) `accent` with an
//! `on_accent` picture, corners `CORNER_MEDIUM` (`components/controls/ButtonBase.qml`:
//! pressedRadius small, checkedRadius medium). One out of reach (Save Clip while the
//! replay is off, Fullscreen and Region while a start is awaited) has no message: no
//! patch, no press, its picture at `DISABLED` (as `bar::faded`).
//!
//! - The recorder (first built 2026-11-03 from Caelestia's `Record.qml`, back by his ask
//!   2026-11-05): the camcorder, "Recorder" over its state (Ready, Starting, Recording for
//!   1:05, Paused), its list's swatch; then [Fullscreen | Region | Save Clip | Settings],
//!   pause and stop in the modes' place while a recording runs (his asks 2026-11-05,
//!   2026-11-26). Record Sound is a check in its settings menu now (his pick).
//! - The screenshots: the image, "Screenshot", its swatch; [Whole screen | Area | Window |
//!   Settings]; a shot folds the tools first, then niri takes it (`main.rs` `tools_shut`).
//! - The switches: [Light/Dark | Do not disturb], each picture showing what is on now.
//!
//! A gear opens its settings menu (`capture::Capture::menu`, on the sheet's top layer)
//! under its row, which says where it was laid out (`measured`). A swatch's accent rests on
//! it while its list shows (a one-item `bar::Bar`); the list glides open right under its
//! row (`mp_ui::grow`), the boxes under it moving with it (his asks 2026-11-06,
//! 2026-11-26): the recordings and clips, niri's screenshots, newest first, 3 rows, the
//! wheel scrolling on (`scroll::list`); each row when, then open (a recording in mpv, a
//! screenshot held in mpv) and its folder (mp-files), both shutting the tools as
//! Caelestia's, and delete (to the Bin, no question: his call 2026-11-03). Colours as his
//! Windows box: no red.

use iced::widget::{column, container, image, mouse_area, row, space, text};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, mouse};
use mp_ui::bar::{self, Bar};
use mp_ui::icon::{self, Pair};
use mp_ui::measured::measured;
use mp_ui::press::{self, Look, Width};
use mp_ui::style::{BODY, CONTROL, DISABLED, SPACE_50, SPACE_100, SPACE_150, ICON, ICON_LG, ICON_SM, LINE_TIGHT, CORNER_FULL, CORNER_MEDIUM, CORNER_SMALL, SECTION_GAP, SMALL};
use mp_ui::{MEDIUM, card, pic, scroll};

use crate::capture::{self, Shot};
use crate::colours::Colours;
use crate::record::{self, Live, Saved};
use crate::{camera, side};

/// A list's rows shown at once (Caelestia's shut list); more scroll.
const ROWS: f32 = 3.0;

/// What a press in the tools asks for.
#[derive(Debug, Clone)]
pub enum Tool {
    /// A recording of the whole screen, or of an area picked first.
    Record { region: bool },
    Pause,
    Stop,
    /// Save Clip: the instant replay's last stretch.
    Save,
    /// The camera's mode dial turned: modes on, +1 the next (`camera::MODES`).
    Mode(i32),
    /// The camera turned to the middle while a shot waits: the tools fold, then the shot.
    Aimed,
    /// A gear (0 the recorder's, 1 the screenshots'): its settings menu.
    Gear(usize),
    Shot(Shot),
    /// A swatch (0 the recordings', 1 the screenshots'): its list shown or hidden.
    Swatch(usize),
    /// List `l`'s row `i`: open, its folder, delete.
    Open(usize, usize),
    Folder(usize, usize),
    Trash(usize, usize),
    /// The switches: dark / light, do not disturb.
    Theme,
    Quiet,
    /// A gear's row laid out (where its menu opens), on the sheet.
    Row(usize, Rectangle),
}

/// The tools' pictures, drawn each time they open (and on a recolour). A button's plain
/// `ink` (on `wash`) and lit `on_accent` (on `accent`).
pub struct Pictures {
    /// The camcorder; the picture before "Screenshot" (Boxicons' image: his pick 2026-11-06).
    tile: image::Handle,
    image: image::Handle,
    full: Pair,
    area: Pair,
    save: Pair,
    cog: Pair,
    pause: Pair,
    play: Pair,
    stop: Pair,
    window: Pair,
    /// The switches by what is on now: light / dark (a sun, a moon), notices / do not
    /// disturb (a bell, a bell struck through).
    sun: Pair,
    moon: Pair,
    bell: Pair,
    quiet: Pair,
    swatch: Pair,
    /// A row's open: a recording (play), a screenshot (an eye); its folder, delete, and
    /// the empty list's.
    open: [image::Handle; 2],
    folder: image::Handle,
    trash: image::Handle,
    none: image::Handle,
    /// The settings menus' (`capture::Capture::menu`).
    pub menu: capture::Pictures,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let svg = |data: &[u8], size: u32, colour: Color| icon::svg(data, size, colour);
        let face = |data: &'static [u8]| Pair::new(data, ICON, c.on_surface, c.on_primary);
        Self {
            tile: svg(pic!("bx-camcoder"), ICON_LG, c.on_surface),
            image: svg(pic!("bx-image"), ICON_LG, c.on_surface),
            full: face(pic!("bx-fullscreen")),
            area: face(pic!("bx-square-dashed")),
            save: face(pic!("bx-repeat")),
            cog: face(pic!("bx-cog")),
            pause: face(pic!("bx-pause")),
            play: face(pic!("bx-play")),
            stop: face(pic!("bx-stop")),
            window: face(pic!("bx-window")),
            sun: face(pic!("bx-sun")),
            moon: face(pic!("bx-moon")),
            bell: face(pic!("bx-bell")),
            quiet: face(pic!("bx-bell-slash")),
            swatch: Pair::new(pic!("bx-swatch"), ICON, c.on_surface, c.on_surface),
            open: [svg(pic!("bx-play"), ICON, c.on_surface_variant), svg(pic!("bx-eye"), ICON, c.on_surface_variant)],
            folder: svg(pic!("bx-folder"), ICON, c.on_surface_variant),
            trash: svg(pic!("bx-trash"), ICON, c.on_surface),
            none: svg(pic!("bx-list-x"), ICON_SM, c.outline),
            menu: capture::Pictures::new(c),
        }
    }
}

/// What the tools show.
pub struct Tools<'a> {
    /// The recording running, a start asked for not yet seen, the instant replay on
    /// (`capture::Capture`).
    pub live: Option<Live>,
    pub starting: bool,
    pub replay: bool,
    pub quiet: bool,
    pub dark: bool,
    /// The two lists' files, and each shown.
    pub saved: &'a [Vec<Saved>; 2],
    pub shown: [bool; 2],
    /// The camera's mode (`camera::MODES`), kept while the shell runs; a shot or a
    /// recording waiting for its turn and flash; the middle of its screen on the sheet
    /// (where it turns to).
    pub mode: usize,
    pub after: Option<capture::Kind>,
    pub middle: Point,
    pub pictures: &'a Pictures,
    pub colours: Colours,
}

/// What the tools show now: the camera (his redesign 2026-11-27, `camera.rs`), the box's
/// earlier functions coming back through its parts (the plan page's list): the dial picks
/// Whole Screen / Area / Window, the shutter takes that shot (the camera turns to the
/// middle, its flash pops out and back, then the tools fold, then niri takes it; a
/// whole screen with the pointer still on the camera at once, niri leaving it out), the
/// record button starts a recording of it the same way, its flash staying out while it
/// runs (the camera in neither, unless the pointer is still on it: it stays) and stops
/// it, RING FUNC.'s button saves a clip, SET pauses. Out of reach (faded):
/// Save Clip while the replay is off, a recording of a window (the recorder films a screen
/// or an area), SET but while recording, the mode while one runs; play and menu until
/// their plan steps (looking back, settings on the screen).
pub fn view<'a>(t: &Tools<'a>) -> Element<'a, Tool> {
    use camera::{Out, Part, Screen};
    let mode = t.mode % camera::MODES.len();
    let (live, busy) = (t.live.is_some(), t.live.is_some() || t.starting);
    let screen = match t.live {
        Some(l) => Screen::Live { time: record::clock(l.filmed(record::now_ms())), paused: l.paused() },
        None => Screen::Mode(if t.starting { "Starting" } else { "Ready" }),
    };
    let mut off = vec![Part::Play, Part::Menu];
    if !t.replay {
        off.push(Part::Func);
    }
    if t.starting || (!live && mode == 2) {
        off.push(Part::Record);
    }
    if !live {
        off.push(Part::Set);
    }
    if busy {
        off.extend([Part::Dial, Part::Left, Part::Right]);
    }
    let (wait, film) = (t.after.is_some(), matches!(t.after, Some(capture::Kind::Record { .. })));
    if wait {
        off.extend([Part::Shutter, Part::Record]);
    }
    let look = camera::Look { mode, screen, aim: busy || wait, wait, flash: busy || film, locked: busy, off, lamp: live, middle: t.middle, accent: t.colours.primary, on_accent: t.colours.on_primary };
    camera::camera(look, side::inside(), move |out| match out {
        Out::Press(Part::Shutter) => Some(Tool::Shot([Shot::Screen, Shot::Region, Shot::Window][mode])),
        Out::Press(Part::Record) if live => Some(Tool::Stop),
        Out::Press(Part::Record) => Some(Tool::Record { region: mode == 1 }),
        Out::Press(Part::Func) => Some(Tool::Save),
        Out::Press(Part::Set) => Some(Tool::Pause),
        Out::Press(Part::Left) => Some(Tool::Mode(-1)),
        Out::Press(Part::Right | Part::Dial) => Some(Tool::Mode(1)),
        Out::Press(Part::Play | Part::Menu) => None,
        Out::Turn(n) => Some(Tool::Mode(n)),
        Out::Aimed => Some(Tool::Aimed),
    })
}

/// The three boxes as built in Right Panel Split step 2 part B (`7a2d29d`), `side::inside()`
/// wide: kept to copy each function back from.
#[allow(dead_code, reason = "his redesign adds these back one by one (Right Panel Split plan's list)")]
fn full<'a>(t: &Tools<'a>) -> Element<'a, Tool> {
    let (c, p) = (t.colours, t.pictures);
    // A quick toggle: `on` lit, no message out of reach.
    let button = |picture: &Pair, on: bool, tool: Option<Tool>| {
        let (face, words) = if on { (c.primary, c.on_primary) } else { (c.secondary_container, c.on_surface) };
        let picture = image(picture.get(on)).width(ICON as f32).height(ICON as f32).opacity(if tool.is_some() { 1.0 } else { DISABLED });
        let look = Look { face, words, rest: [if on { CORNER_MEDIUM } else { CORNER_FULL }; 4], held: Some(CORNER_SMALL) };
        press::item(picture, look, tool, Width::Fill)
    };
    // A row of them; a gear's says where it was laid out, for its menu.
    let buttons = |l: usize, items| measured(press::row(items, SPACE_50, CONTROL), move |r| Tool::Row(l, r));
    let section = |inside: Element<'a, Tool>| card::section(container(inside).padding(SPACE_150).width(Length::Fill), &c);

    let mut record = match t.live {
        Some(l) => vec![button(if l.paused() { &p.play } else { &p.pause }, l.paused(), Some(Tool::Pause)), button(&p.stop, false, Some(Tool::Stop))],
        None => {
            let go = |region| (!t.starting).then_some(Tool::Record { region });
            vec![button(&p.full, false, go(false)), button(&p.area, false, go(true))]
        }
    };
    record.extend([button(&p.save, false, t.replay.then_some(Tool::Save)), button(&p.cog, false, Some(Tool::Gear(0)))]);
    let state = match t.live {
        Some(l) if l.paused() => "Paused".to_string(),
        Some(l) => format!("Recording for {}", record::clock(l.filmed(record::now_ms()))),
        None if t.starting => "Starting".to_string(),
        None => "Ready".to_string(),
    };
    let recorder = column![column![head(t, &p.tile, "Recorder", Some(state), 0), buttons(0, record)].spacing(SPACE_100), list(t, 0)];

    let shots = [(&p.full, Shot::Screen), (&p.area, Shot::Region), (&p.window, Shot::Window)].map(|(picture, shot)| button(picture, false, Some(Tool::Shot(shot))));
    let shots = shots.into_iter().chain([button(&p.cog, false, Some(Tool::Gear(1)))]).collect();
    let screenshot = column![column![head(t, &p.image, "Screenshot", None, 1), buttons(1, shots)].spacing(SPACE_100), list(t, 1)];

    let switches = vec![button(if t.dark { &p.moon } else { &p.sun }, false, Some(Tool::Theme)), button(if t.quiet { &p.quiet } else { &p.bell }, t.quiet, Some(Tool::Quiet))];
    let switches = press::row(switches, SPACE_50, CONTROL);

    column![section(recorder.into()), section(screenshot.into()), section(switches.into())].spacing(SECTION_GAP).width(side::inside()).into()
}

/// A box's head: its picture, its title (over its state), then list `l`'s swatch at the
/// right, its accent resting on it while the list shows.
fn head<'a>(t: &Tools<'a>, picture: &image::Handle, title: &'a str, state: Option<String>, l: usize) -> Element<'a, Tool> {
    let c = t.colours;
    let line = |words: String, size: f32, colour: Color| text(words).size(size).font(MEDIUM).line_height(LINE_TIGHT).color(colour);
    let words = column![line(title.to_string(), BODY, c.on_surface)].push(state.map(|s| line(s, SMALL, c.on_surface_variant)));
    let swatch = &t.pictures.swatch;
    let plain = mouse_area(bar::icon(swatch.get(false))).on_press(Tool::Swatch(l)).interaction(mouse::Interaction::Pointer);
    let swatch = Bar::new(vec![plain.into()], vec![bar::icon(swatch.get(true))], t.shown[l].then_some(0), None, &c).across();
    let picture = image(picture.clone()).width(ICON_LG as f32).height(ICON_LG as f32);
    row![picture, words, space::horizontal(), swatch].spacing(SPACE_100).align_y(Alignment::Center).into()
}

/// List `l` under its row, gliding open and shut: a gap-2, then its rows (Windows'
/// `.c-rempty` when none: the picture and the words, centred in the rows' room).
fn list<'a>(t: &Tools<'a>, l: usize) -> Element<'a, Tool> {
    let (c, p) = (t.colours, t.pictures);
    let small = |words: &'a str, colour: Color| text(words).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(colour);
    let saved = &t.saved[l];
    let rows: Element<'a, Tool> = if saved.is_empty() {
        let none = image(p.none.clone()).width(ICON_SM as f32).height(ICON_SM as f32);
        let empty = ["No recordings found", "No screenshots found"][l];
        container(row![none, small(empty, c.outline)].spacing(SPACE_100).align_y(Alignment::Center)).center_x(Length::Fill).center_y(ROWS * CONTROL).into()
    } else {
        // A row's button: a bare face, the hover patch round it.
        let face = |picture: &image::Handle, tool: Tool| {
            let look = Look { face: Color::TRANSPARENT, words: c.on_surface, rest: [CORNER_FULL; 4], held: Some(CORNER_SMALL) };
            container(press::button(image(picture.clone()).width(ICON as f32).height(ICON as f32), look, Some(tool)).height(CONTROL)).width(CONTROL)
        };
        let rows = saved.iter().enumerate().map(|(i, s)| {
            let buttons = [face(&p.open[l], Tool::Open(l, i)), face(&p.folder, Tool::Folder(l, i)), face(&p.trash, Tool::Trash(l, i))];
            row![small(&s.when, c.on_surface_variant), space::horizontal()].extend(buttons.map(Element::from)).spacing(SPACE_50).align_y(Alignment::Center).height(CONTROL).into()
        });
        scroll::list(column(rows), c).height(ROWS * CONTROL).into()
    };
    mp_ui::grow::grow(column![space().height(SPACE_100), rows], t.shown[l]).into()
}
