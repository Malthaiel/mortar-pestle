//! The tools (Right Panel Split step 2, his picks 2026-11-26): what grows up out of the
//! frame's bottom-right corner (`popout.rs` `Popout::tools`), Caelestia's utilities
//! (caelestia-dots/shell @0e6da61 `modules/utilities/`): three `card::section` boxes
//! `SECTION_GAP` apart, the recorder, the screenshots and the switches, as ordinary iced
//! parts. The buttons are Caelestia's quick toggles (`cards/Toggles.qml`: round
//! `IconButton`s in a `ButtonRow` filling the box) = `mp_ui::press::row`, every button
//! `Width::Fill` (his ask: "have the new quick toggles buttons fill the horizontal width
//! of the section boxes they are in"), in the music player's look (`music/main_page.rs`
//! `player_bar`): `wash` faces, `ink` pictures, round at rest, `ROUND_SMALL` while held;
//! one that is on (Pause while paused, Do not disturb while quiet) `accent` with an
//! `on_accent` picture, corners `ROUND_MEDIUM` (`components/controls/ButtonBase.qml`:
//! pressedRadius small, checkedRadius medium). One out of reach (Save Clip while the
//! replay is off, Fullscreen and Region while a start is awaited) has no message: no
//! patch, no press, its picture at `FADED` (as `bar::faded`).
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
use iced::{Alignment, Color, Element, Length, Rectangle, mouse};
use mp_ui::bar::{self, Bar};
use mp_ui::icon::{self, Pair};
use mp_ui::measured::measured;
use mp_ui::press::{self, Look, Width};
use mp_ui::style::{BODY, CONTROL, FADED, GAP_1, GAP_2, GAP_3, ICON, ICON_LG, ICON_SM, ICON_XL, LINE_TIGHT, ROUND_FULL, ROUND_MEDIUM, ROUND_SMALL, SECTION_GAP, SMALL};
use mp_ui::{MEDIUM, card, pic, scroll};

use crate::capture::{self, Shot};
use crate::colours::Colours;
use crate::record::{self, Live, Saved};
use crate::{morph, side};

/// A list's rows shown at once (Caelestia's shut list); more scroll.
const ROWS: f32 = 3.0;

/// The options on each corner's circle, in the wheel's order (his picks 2026-11-26): the
/// recorder's (the whole screen, an area, Save Clip) and the screenshots' (the whole screen,
/// an area, a window), each its picture and its shape (`shapes::LOADING`, the six shared
/// out); the first shows at rest.
const DIALS: [[(usize, &[u8]); CHOICES]; 2] = [
    [(0, pic!("bx-camcoder")), (1, pic!("bx-square-dashed")), (2, pic!("bx-repeat"))],
    [(3, pic!("bx-camera")), (4, pic!("bx-square-dashed")), (5, pic!("bx-window"))],
];
/// Options on a circle.
pub const CHOICES: usize = 3;

/// What a press in the tools asks for.
#[derive(Debug, Clone)]
pub enum Tool {
    /// A recording of the whole screen, or of an area picked first.
    Record { region: bool },
    Pause,
    Stop,
    /// Save Clip: the instant replay's last stretch.
    Save,
    /// The wheel on circle `l` (0 the recorder's, 1 the screenshots'): options on, +1 the
    /// next.
    Turn(usize, i32),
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
    /// The circles' pictures (`DIALS`), `on_accent`: at the middle's size and the sides'.
    dials: [[(image::Handle, image::Handle); CHOICES]; 2],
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
        let face = |data: &[u8]| Pair::new(data, ICON, c.ink, c.on_accent);
        Self {
            tile: svg(pic!("bx-camcoder"), ICON_LG, c.ink),
            dials: DIALS.map(|d| d.map(|(_, data)| (svg(data, ICON_XL, c.on_accent), svg(data, ICON_LG, c.on_accent)))),
            image: svg(pic!("bx-image"), ICON_LG, c.ink),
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
            swatch: Pair::new(pic!("bx-swatch"), ICON, c.ink, c.ink),
            open: [svg(pic!("bx-play"), ICON, c.muted), svg(pic!("bx-eye"), ICON, c.muted)],
            folder: svg(pic!("bx-folder"), ICON, c.muted),
            trash: svg(pic!("bx-trash"), ICON, c.ink),
            none: svg(pic!("bx-list-x"), ICON_SM, c.faint),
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
    /// Each circle's option at its middle, kept while the shell runs.
    pub pick: [usize; 2],
    pub pictures: &'a Pictures,
    pub colours: Colours,
}

/// What the tools show now: the recorder box alone, empty (his redesign from scratch,
/// 2026-11-26: "remove the screenshot section for right now and only show the recorder.
/// remove everything inside of the recorder"). Its functions come back one by one (the
/// plan page's list), copied from `full`. Back so far: two of Caelestia's moving lyrics
/// shapes (`morph::dial`), each growing out of a corner with a circle of options on it the
/// wheel turns (his asks 2026-11-26): the recorder's top left, a click doing the option at
/// its middle, then, while the recording runs, the shape turning and the wheel resting,
/// stopping it; the screenshots' bottom right, a click taking that shot (the tools fold at
/// once, his pick). The box two rows tall, room right of the one and left of the other
/// for what comes back.
pub fn view<'a>(t: &Tools<'a>) -> Element<'a, Tool> {
    let live = t.live.is_some() || t.starting;
    let record = match (t.live, t.pick[0]) {
        (Some(_), _) => Some(Tool::Stop),
        _ if t.starting => None,
        (None, 0) => Some(Tool::Record { region: false }),
        (None, 1) => Some(Tool::Record { region: true }),
        (None, _) => t.replay.then_some(Tool::Save),
    };
    let shot = Some(Tool::Shot([Shot::Screen, Shot::Region, Shot::Window][t.pick[1] % CHOICES]));
    // Save Clip out of reach while the instant replay is off.
    let faded = [[false, false, !t.replay], [false; CHOICES]];
    let dial = |l: usize, corner, live: bool, tool: Option<Tool>| {
        let choices = DIALS[l].iter().zip(&t.pictures.dials[l]).zip(faded[l]).map(|((&(shape, _), (big, small)), faded)| morph::Choice { shape, big: big.clone(), small: small.clone(), faded }).collect();
        let turn = (!live).then(|| Box::new(move |n| Tool::Turn(l, n)) as Box<dyn Fn(i32) -> Tool + 'a>);
        let button = mouse_area(morph::dial(live, corner, t.pick[l], choices, t.colours.accent, turn));
        match tool {
            Some(tool) => button.on_press(tool).interaction(mouse::Interaction::Pointer),
            None => button,
        }
    };
    let rows = column![row![dial(0, morph::Corner::TopLeft, live, record), space::horizontal()], row![space::horizontal(), dial(1, morph::Corner::BottomRight, false, shot)]];
    card::section(container(rows).width(Length::Fill), &t.colours).width(side::inside()).into()
}

/// The three boxes as built in Right Panel Split step 2 part B (`7a2d29d`), `side::inside()`
/// wide: kept to copy each function back from.
#[allow(dead_code, reason = "his redesign adds these back one by one (Right Panel Split plan's list)")]
fn full<'a>(t: &Tools<'a>) -> Element<'a, Tool> {
    let (c, p) = (t.colours, t.pictures);
    // A quick toggle: `on` lit, no message out of reach.
    let button = |picture: &Pair, on: bool, tool: Option<Tool>| {
        let (face, words) = if on { (c.accent, c.on_accent) } else { (c.wash, c.ink) };
        let picture = image(picture.get(on)).width(ICON as f32).height(ICON as f32).opacity(if tool.is_some() { 1.0 } else { FADED });
        let look = Look { face, words, rest: [if on { ROUND_MEDIUM } else { ROUND_FULL }; 4], held: Some(ROUND_SMALL) };
        press::item(picture, look, tool, Width::Fill)
    };
    // A row of them; a gear's says where it was laid out, for its menu.
    let buttons = |l: usize, items| measured(press::row(items, GAP_1, CONTROL), move |r| Tool::Row(l, r));
    let section = |inside: Element<'a, Tool>| card::section(container(inside).padding(GAP_3).width(Length::Fill), &c);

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
    let recorder = column![column![head(t, &p.tile, "Recorder", Some(state), 0), buttons(0, record)].spacing(GAP_2), list(t, 0)];

    let shots = [(&p.full, Shot::Screen), (&p.area, Shot::Region), (&p.window, Shot::Window)].map(|(picture, shot)| button(picture, false, Some(Tool::Shot(shot))));
    let shots = shots.into_iter().chain([button(&p.cog, false, Some(Tool::Gear(1)))]).collect();
    let screenshot = column![column![head(t, &p.image, "Screenshot", None, 1), buttons(1, shots)].spacing(GAP_2), list(t, 1)];

    let switches = vec![button(if t.dark { &p.moon } else { &p.sun }, false, Some(Tool::Theme)), button(if t.quiet { &p.quiet } else { &p.bell }, t.quiet, Some(Tool::Quiet))];
    let switches = press::row(switches, GAP_1, CONTROL);

    column![section(recorder.into()), section(screenshot.into()), section(switches.into())].spacing(SECTION_GAP).width(side::inside()).into()
}

/// A box's head: its picture, its title (over its state), then list `l`'s swatch at the
/// right, its accent resting on it while the list shows.
fn head<'a>(t: &Tools<'a>, picture: &image::Handle, title: &'a str, state: Option<String>, l: usize) -> Element<'a, Tool> {
    let c = t.colours;
    let line = |words: String, size: f32, colour: Color| text(words).size(size).font(MEDIUM).line_height(LINE_TIGHT).color(colour);
    let words = column![line(title.to_string(), BODY, c.ink)].push(state.map(|s| line(s, SMALL, c.muted)));
    let swatch = &t.pictures.swatch;
    let plain = mouse_area(bar::icon(swatch.get(false))).on_press(Tool::Swatch(l)).interaction(mouse::Interaction::Pointer);
    let swatch = Bar::new(vec![plain.into()], vec![bar::icon(swatch.get(true))], t.shown[l].then_some(0), None, &c).across();
    let picture = image(picture.clone()).width(ICON_LG as f32).height(ICON_LG as f32);
    row![picture, words, space::horizontal(), swatch].spacing(GAP_2).align_y(Alignment::Center).into()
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
        container(row![none, small(empty, c.faint)].spacing(GAP_2).align_y(Alignment::Center)).center_x(Length::Fill).center_y(ROWS * CONTROL).into()
    } else {
        // A row's button: a bare face, the hover patch round it.
        let face = |picture: &image::Handle, tool: Tool| {
            let look = Look { face: Color::TRANSPARENT, words: c.ink, rest: [ROUND_FULL; 4], held: Some(ROUND_SMALL) };
            container(press::button(image(picture.clone()).width(ICON as f32).height(ICON as f32), look, Some(tool)).height(CONTROL)).width(CONTROL)
        };
        let rows = saved.iter().enumerate().map(|(i, s)| {
            let buttons = [face(&p.open[l], Tool::Open(l, i)), face(&p.folder, Tool::Folder(l, i)), face(&p.trash, Tool::Trash(l, i))];
            row![small(&s.when, c.muted), space::horizontal()].extend(buttons.map(Element::from)).spacing(GAP_1).align_y(Alignment::Center).height(CONTROL).into()
        });
        scroll::list(column(rows), c).height(ROWS * CONTROL).into()
    };
    mp_ui::grow::grow(column![space().height(GAP_2), rows], t.shown[l]).into()
}
