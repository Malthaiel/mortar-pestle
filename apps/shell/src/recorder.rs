//! The screen recorder box in the side panel, over Quick toggles (Left Strip Return step
//! 5, Malthaiel's ask 2026-11-05: "bring the ... recording box back. just copy caelestia
//! 1-1"; first built in the Side Panel Recorder plan, step 2, `23d98c2f`, his verified box
//! of 2026-11-03). Caelestia @bcbb5d5 `modules/utilities/cards/Record.qml`,
//! `RecordingList.qml` and `components/controls/SplitButton.qml`, as Windows'
//! `RecordCard.jsx` + `SplitButton.jsx`, held to the rulebook (`mp_ui::style`) as the
//! switches box under it is.
//!
//! Two rows, each a picture, a title and its buttons, then a swatch pill that shows or
//! hides the row's list right under it, gliding open (his asks 2026-11-06). The buttons
//! are Caelestia's split button's faces (`components/controls/SplitButton.qml`, his ask
//! 2026-11-26 in place of the strip pills: our sizes, pictures only, every choice its own
//! face, no list to pick from): `accent` faces joined `GAP_JOIN` apart, the row's ends
//! round, `ROUND_MEDIUM / 2` where two meet, easing round all over while held (its expand
//! button's `rad`; `mp_ui::press::Corners`). The head: the camcorder, bare (no circle),
//! "Recorder" over its state ("Recording for 1:05" while one runs, his ask 2026-11-05), the
//! modes, fullscreen and region recording at once, the PC's sound turning on and off (its
//! picture shows which), then Save Clip (the instant replay's last stretch, out of reach
//! while it is off) and the settings, whose menu (`capture::Capture::menu`, on the panel's
//! own layer) holds the replay's switches, length and screen (his asks 2026-11-26: the
//! capture pop-ups went). While a recording runs, pause and stop take the modes' place (his
//! ask 2026-11-05; Caelestia's REC chip and its blink gone). Then the image picture,
//! "Screenshot" and the three shots, whole screen, an area, one window; a press folds the
//! panel, then niri takes the shot. A swatch's accent shows while its list does. The lists,
//! the recordings and saved
//! clips, and niri's screenshots: newest first, 3 rows (Caelestia's shut list; its head
//! and the wider list went 2026-11-06), the wheel scrolling on; each row what and when,
//! open (a recording in mpv, a screenshot held in mpv) and its folder (mp-files), both
//! closing the panel as Caelestia's, and delete (to the bin, no question: his call
//! 2026-11-03). Colours as his Windows box: no red.
//!
//! What runs is the shell's one `capture::Capture`, told to the box (`Recorder.live`);
//! the box asks it to start, pause, stop and save through the panel's picks (`side::START`,
//! `side::PAUSE`, `side::STOP`, `side::SAVE`, the shots `side::SNAP`), and opens the
//! settings menu with `side::SETTINGS` (where: `settings_at`).

use std::sync::atomic::Ordering::Relaxed;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use iced::advanced::image::{self as img, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::border::{self, Radius};
use iced::time::Instant;
use iced::widget::image;
use iced::{Color, Point, Rectangle, Renderer, Vector};

use crate::capture::Shot;
use crate::colours::Colours;
use crate::menu::Reply;
use crate::motion::{self, Tween};
use crate::popups::{centred, say};
use mp_ui::words::{self, width};
use crate::side::inside;
use crate::record::{self, Live, Saved};
use crate::side::{Glide, Item, Pill};
use crate::{icon, side, style};
use mp_ui::bar::THICK;
use mp_ui::press::Corners;
use mp_ui::{pic, scroll};

/// Windows' card padding (Caelestia `padding.large`), the room between its parts
/// (`spacing.medium`), and between a part's pieces (`spacing.small` / `extraSmall`).
const PAD: f32 = style::GAP_3;
const GAP: f32 = style::GAP_2;
const SMALL: f32 = style::GAP_1;
const C: f32 = style::CONTROL;
const TITLE_LINE: f32 = style::BODY * style::LINE_TIGHT;
const SMALL_LINE: f32 = style::SMALL * style::LINE_TIGHT;
/// Pause and stop: the icon and Caelestia's `padding.large` each side.
const BUTTON: f32 = style::ICON as f32 + 2.0 * style::GAP_3;
/// A list's rows (Caelestia's shut list), and its room under its row when shown: a gap,
/// the rows.
const ROWS: f32 = 3.0;
const LIST: f32 = GAP + ROWS * C;

/// The modes: an area picked or the whole screen, the PC's sound; a mode's place here
/// is `area + 2 * sound`.
pub const MODES: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// A face: as tall as the swatch pill beside it, square (Caelestia's expand button).
const FACE: f32 = THICK;

/// `n` faces side by side, `GAP_JOIN` apart (Caelestia's `spacing.extraSmall / 2`).
fn faces_w(n: usize) -> f32 {
    n as f32 * FACE + (n as f32 - 1.0) * mp_ui::style::GAP_JOIN
}

/// Face `i` of a row starting at `at`.
fn face(at: Point, i: usize) -> Rectangle {
    Rectangle { x: at.x + i as f32 * (FACE + mp_ui::style::GAP_JOIN), y: at.y, width: FACE, height: FACE }
}

/// Face `i` of `n`'s rest corners (top left, top right, bottom right, bottom left): the
/// row's ends round, `ROUND_MEDIUM / 2` where two meet (Caelestia's `rounding.medium / 2`).
fn corners(i: usize, n: usize) -> [f32; 4] {
    let inner = style::ROUND_MEDIUM / 2.0;
    let left = if i == 0 { style::ROUND_FULL } else { inner };
    let right = if i + 1 == n { style::ROUND_FULL } else { inner };
    [left, right, right, left]
}

/// The settings face's place, from the panel content's top left, and the content's
/// height, as the face was last pressed: its menu opens under it (`settings_at`).
static MENU_AT: Mutex<(Rectangle, f32)> = Mutex::new((Rectangle { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }, 0.0));

/// Where the settings menu opens from (`MENU_AT`).
pub fn settings_at() -> (Rectangle, f32) {
    *MENU_AT.lock().unwrap()
}

/// The screenshot buttons' jobs, in the pill's order.
pub const SHOTS: [Shot; 3] = [Shot::Screen, Shot::Region, Shot::Window];

/// An area picked over the whole screen, the PC's sound, and each list shown (0 the
/// recordings, 1 the screenshots), kept while the shell runs (Caelestia's `props`).
static AREA: AtomicBool = AtomicBool::new(false);
static SOUND: AtomicBool = AtomicBool::new(false);
static SHOWN: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

/// Each list shown, as the box glides to.
fn shown() -> [f32; 2] {
    SHOWN.each_ref().map(|s| s.load(Relaxed) as u8 as f32)
}

/// The picked mode's place in `MODES`.
fn mode() -> usize {
    AREA.load(Relaxed) as usize + 2 * SOUND.load(Relaxed) as usize
}

/// The box's pictures, drawn each time the panel opens (and on a recolour).
pub struct Pictures {
    /// The camcorder; the picture before "Screenshot" (Boxicons' image: his pick 2026-11-06).
    tile: image::Handle,
    image: image::Handle,
    /// The faces' pictures, `on_accent` and the out-of-reach `ink` (faded when drawn):
    /// the modes (fullscreen, region, the sound off, on), Save Clip and the settings, the
    /// shots (whole screen, an area, one window).
    modes: [[image::Handle; 2]; 4],
    tools: [[image::Handle; 2]; 2],
    shots: [[image::Handle; 2]; 3],
    pause: image::Handle,
    resume: image::Handle,
    stop: image::Handle,
    /// The swatch that shows a row's list (plain, lit).
    swatch: [image::Handle; 2],
    /// A row's open: a recording (play), a screenshot (an eye).
    open: [image::Handle; 2],
    folder: image::Handle,
    trash: image::Handle,
    none: image::Handle,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let svg = |data: &[u8], size: u32, colour: Color| icon::svg(data, size, colour);
        let small = style::ICON_SM;
        let face = |data: &[u8]| [svg(data, style::ICON, c.on_accent), svg(data, style::ICON, c.ink)];
        Self {
            tile: svg(pic!("bx-camcoder"), style::ICON_LG, c.ink),
            image: svg(pic!("bx-image"), style::ICON_LG, c.ink),
            modes: [pic!("bx-fullscreen"), pic!("bx-square-dashed"), pic!("bx-volume-mute"), pic!("bx-volume-full")].map(face),
            tools: [pic!("bx-repeat"), pic!("bx-cog")].map(face),
            shots: [pic!("bx-fullscreen"), pic!("bx-square-dashed"), pic!("bx-window")].map(face),
            pause: svg(pic!("bx-pause"), style::ICON, c.ink),
            resume: svg(pic!("bx-play"), style::ICON, c.ground),
            stop: svg(pic!("bx-stop"), style::ICON, c.ground),
            swatch: side::pair(pic!("bx-swatch"), c),
            open: [svg(pic!("bx-play"), style::ICON, c.muted), svg(pic!("bx-eye"), style::ICON, c.muted)],
            folder: svg(pic!("bx-folder"), style::ICON, c.muted),
            trash: svg(pic!("bx-trash"), style::ICON, c.ink),
            none: svg(pic!("bx-list-x"), small, c.faint),
        }
    }
}

/// What the pointer is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    /// A mode's face: fullscreen, region, the sound.
    Mode(usize),
    Pause,
    Stop,
    Save,
    Settings,
    /// A screenshot button (`SHOTS`).
    Shot(usize),
    /// Row `l`'s swatch (0 the recorder's, 1 the screenshots'): shows or hides its list.
    Swatch(usize),
    /// List `l`'s row `i`: open, its folder, delete.
    Open(usize, usize),
    Folder(usize, usize),
    Trash(usize, usize),
}

/// A list: its files, how shown (0 hidden .. 1 shown, gliding), its scroll and bar
/// (every list's: `mp_ui::scroll`).
struct List {
    saved: Vec<Saved>,
    shown: Tween,
    scroll: scroll::Glide,
    bar: scroll::Bar,
}

impl List {
    fn new(saved: Vec<Saved>, l: usize) -> Self {
        Self { saved, shown: Tween::new(shown()[l], motion::SPATIAL), scroll: scroll::Glide::default(), bar: scroll::Bar::default() }
    }

    /// How far it scrolls: its rows past the shown ones.
    fn most(&self) -> f32 {
        (self.saved.len() as f32 - ROWS).max(0.0) * C
    }
}

pub struct State {
    lists: [List; 2],
    /// A recording shown at the last look: its end reloads the list (its file in it).
    was: bool,
    /// The swatch pills' accent pills, the part last pointed at, each face's corners
    /// (the modes, Save Clip and the settings, the shots) and the face held.
    swatch: [Glide; 2],
    last: Option<Part>,
    modes: [Corners; 3],
    tools: [Corners; 2],
    shots: [Corners; 3],
    held: Option<Part>,
}

impl State {
    /// How shown each list is now.
    fn shown(&self, now: Instant) -> [f32; 2] {
        self.lists.each_ref().map(|l| l.shown.value(now))
    }

    /// The box's height now, gliding.
    pub fn h(&self, now: Instant) -> f32 {
        height(self.shown(now))
    }
}

/// The head's height: the title over its state, or a control, the taller.
fn head() -> f32 {
    (TITLE_LINE + SMALL_LINE).max(C).ceil()
}

/// The screenshot row's top: under the head and the recordings as shown as `o` says.
fn below(o: [f32; 2]) -> f32 {
    PAD + head() + o[0] * LIST + GAP
}

/// Row `l`'s top and height: the head, or the screenshot row.
fn row(l: usize, o: [f32; 2]) -> (f32, f32) {
    if l == 0 { (PAD, head()) } else { (below(o), THICK) }
}

/// The box's height: the two rows and the lists as shown.
fn height(o: [f32; 2]) -> f32 {
    (below(o) + THICK + o[1] * LIST + PAD).ceil()
}

/// Row `l`'s picture (the camcorder, the image) at the box's left.
fn tile(l: usize, o: [f32; 2]) -> Rectangle {
    let (y, h) = row(l, o);
    Rectangle { x: PAD, y, width: style::ICON_LG as f32, height: h }
}

/// List `l`'s rows under its row, cut to how shown it is.
fn rows_rect(l: usize, o: [f32; 2]) -> Rectangle {
    let (y, h) = row(l, o);
    Rectangle { x: PAD, y: y + h + GAP, width: inside() - 2.0 * PAD, height: (o[l] * LIST - GAP).max(0.0) }
}

/// A row's open, folder and delete buttons from the rows' top, Caelestia's order.
fn row_buttons(rows: Rectangle, y: f32) -> [Rectangle; 3] {
    let trash = Rectangle { x: rows.x + rows.width - C, y, width: C, height: C };
    let folder = Rectangle { x: trash.x - SMALL - C, ..trash };
    [Rectangle { x: folder.x - SMALL - C, ..folder }, folder, trash]
}

pub struct Recorder<'a> {
    /// The recording running, a start asked for not yet seen, the instant replay on
    /// (`capture::Capture`).
    pub live: Option<Live>,
    pub starting: bool,
    pub replay: bool,
    pub colours: Colours,
    pub pictures: &'a Pictures,
}

impl Recorder<'_> {
    /// Row `l`'s swatch pill, at the box's padded right.
    fn swatch(&self, l: usize, o: [f32; 2]) -> (Pill<'_>, Point) {
        let pill = Pill(vec![Item { picture: &self.pictures.swatch, word: None }]);
        let (y, h) = row(l, o);
        let at = Point::new(inside() - PAD - pill.w(), y + (h - THICK) / 2.0);
        (pill, at)
    }

    /// Row `l`'s faces, `n` of them, ending `end`: their first's top left.
    fn faces_at(l: usize, o: [f32; 2], end: f32, n: usize) -> Point {
        let (y, h) = row(l, o);
        Point::new(end - faces_w(n), y + (h - FACE) / 2.0)
    }

    /// Save Clip and the settings: a gap-2 before the head's swatch.
    fn tools_at(&self) -> Point {
        Self::faces_at(0, [0.0; 2], self.swatch(0, [0.0; 2]).1.x - GAP, 2)
    }

    /// The modes, or pause and stop: a gap-2 before Save Clip.
    fn end(&self) -> f32 {
        self.tools_at().x - GAP
    }

    fn modes_at(&self) -> Point {
        Self::faces_at(0, [0.0; 2], self.end(), 3)
    }

    /// The shots: a gap-2 before their swatch.
    fn shots_at(&self, o: [f32; 2]) -> Point {
        Self::faces_at(1, o, self.swatch(1, o).1.x - GAP, 3)
    }

    /// The faces and what each is, from the box's top left: the modes (none while a
    /// recording runs), Save Clip and the settings, the shots. A face out of reach (the
    /// modes while a start is awaited, Save Clip while the replay is off) is `None`.
    fn faces(&self, o: [f32; 2]) -> Vec<(Rectangle, Option<Part>)> {
        let mut out = Vec::new();
        if self.live.is_none() {
            out.extend((0..3).map(|i| (face(self.modes_at(), i), (!self.starting).then_some(Part::Mode(i)))));
        }
        out.push((face(self.tools_at(), 0), self.replay.then_some(Part::Save)));
        out.push((face(self.tools_at(), 1), Some(Part::Settings)));
        out.extend((0..3).map(|i| (face(self.shots_at(o), i), Some(Part::Shot(i)))));
        out
    }

    /// Pause and stop: in the modes' place, Caelestia's `ButtonRow`
    /// (`spacing.extraSmall`).
    fn stop_rect(&self) -> Rectangle {
        Rectangle { x: self.end() - BUTTON, y: PAD + (head() - C) / 2.0, width: BUTTON, height: C }
    }

    fn pause_rect(&self) -> Rectangle {
        Rectangle { x: self.stop_rect().x - SMALL - BUTTON, ..self.stop_rect() }
    }

    /// Pause shows while a recording runs (inside the replay too since Replay Engine step 3).
    fn pauses(&self) -> bool {
        self.live.is_some()
    }

    /// A swatch's accent while it is pointed at or its list shows; each face's corners
    /// to its rest, round all over while held.
    fn glide(&self, s: &mut State, now: Instant) {
        let o = s.shown(now);
        for (l, shown) in SHOWN.iter().enumerate() {
            let on = s.last == Some(Part::Swatch(l)) || shown.load(Relaxed);
            s.swatch[l].go(on.then(|| self.swatch(l, o).0.span(0)), now);
        }
        let held = s.held;
        let aim = |c: &mut [Corners], part: &dyn Fn(usize) -> Part| {
            let n = c.len();
            for (i, c) in c.iter_mut().enumerate() {
                c.aim(corners(i, n), (held == Some(part(i))).then_some(style::ROUND_FULL), FACE / 2.0, now);
            }
        };
        aim(&mut s.modes, &Part::Mode);
        aim(&mut s.tools, &|i| [Part::Save, Part::Settings][i]);
        aim(&mut s.shots, &Part::Shot);
    }

    /// Made as the panel opens, a recording running or not: each pill's accent already
    /// on its picked button.
    pub fn state(&self) -> State {
        let o = [0.0; 2];
        let swatch = |l: usize| if SHOWN[l].load(Relaxed) { Glide::at(self.swatch(l, o).0.span(0)) } else { Glide::new() };
        State {
            lists: [List::new(record::saved(), 0), List::new(record::shots(), 1)],
            was: self.live.is_some(),
            swatch: [swatch(0), swatch(1)],
            last: None,
            modes: [0, 1, 2].map(|i| Corners::new(corners(i, 3))),
            tools: [0, 1].map(|i| Corners::new(corners(i, 2))),
            shots: [0, 1, 2].map(|i| Corners::new(corners(i, 3))),
            held: None,
        }
    }

    /// A recording ended since the last look reloads its list; then the accents, and
    /// each list's scroll held inside it.
    pub fn size(&self, s: &mut State, now: Instant) {
        let live = self.live.is_some();
        if live != s.was {
            s.was = live;
            if !live {
                s.lists[0].saved = record::saved();
            }
        }
        self.glide(s, now);
        for list in &mut s.lists {
            list.scroll.within(Vector::new(0.0, list.most()), now);
        }
    }

    /// The pointer at `p`, from the box's top left, the box `h` tall now.
    pub fn over(&self, s: &State, p: Point, h: f32, now: Instant) -> Option<Part> {
        if !(Rectangle { x: 0.0, y: 0.0, width: inside(), height: h }).contains(p) {
            return None;
        }
        let o = s.shown(now);
        if self.live.is_some() {
            if self.stop_rect().contains(p) {
                return Some(Part::Stop);
            }
            if self.pauses() && self.pause_rect().contains(p) {
                return Some(Part::Pause);
            }
        }
        if let Some((_, part)) = self.faces(o).into_iter().find(|(r, _)| r.contains(p)) {
            return part;
        }
        for (l, list) in s.lists.iter().enumerate() {
            let (pill, at) = self.swatch(l, o);
            if pill.at(at, p).is_some() {
                return Some(Part::Swatch(l));
            }
            let rows = rows_rect(l, o);
            if !rows.contains(p) {
                continue;
            }
            let scroll = list.scroll.value(now).y;
            let i = ((p.y - rows.y + scroll) / C).floor() as usize;
            if i >= list.saved.len() {
                return None;
            }
            let y = rows.y + i as f32 * C - scroll;
            let [open, folder, trash] = row_buttons(rows, y);
            return [(open, Part::Open(l, i)), (folder, Part::Folder(l, i)), (trash, Part::Trash(l, i))].into_iter().find(|(r, _)| r.contains(p)).map(|(_, part)| part);
        }
        None
    }

    /// The pills' accents follow the hovered button; a list's bar shows while the
    /// pointer (`p`, from the box's top left) is over its rows.
    pub fn hover(&self, s: &mut State, part: Option<Part>, p: Option<Point>, now: Instant) {
        s.last = part;
        self.glide(s, now);
        let o = s.shown(now);
        for (l, list) in s.lists.iter_mut().enumerate() {
            list.bar.hover(p.is_some_and(|p| rows_rect(l, o).contains(p)), now);
        }
    }

    /// A press on `part`; `at`: the box's top left from the panel content's, which is
    /// `height` tall (where the settings menu opens from).
    pub fn press(&self, s: &mut State, part: Part, at: Vector, height: f32, now: Instant) -> Reply {
        if matches!(part, Part::Mode(_) | Part::Save | Part::Settings | Part::Shot(_)) {
            s.held = Some(part);
            self.glide(s, now);
        }
        match part {
            // The sound turns on and off; fullscreen or region records.
            Part::Mode(2) => {
                SOUND.fetch_xor(true, Relaxed);
            }
            Part::Mode(i) => {
                AREA.store(i == 1, Relaxed);
                return Reply::Pick(side::START + mode());
            }
            Part::Pause => return Reply::Pick(side::PAUSE),
            Part::Stop => return Reply::Pick(side::STOP),
            Part::Save => return Reply::Pick(side::SAVE),
            Part::Settings => {
                *MENU_AT.lock().unwrap() = (face(self.tools_at(), 1) + at, height);
                return Reply::Pick(side::SETTINGS);
            }
            Part::Shot(i) => return Reply::Pick(side::SNAP + i),
            Part::Swatch(l) => {
                let shown = !SHOWN[l].fetch_xor(true, Relaxed);
                s.lists[l].shown.go(shown as u8 as f32, now);
                self.glide(s, now);
            }
            Part::Open(l, i) | Part::Folder(l, i) => {
                if let Some(saved) = s.lists[l].saved.get(i) {
                    match (part, l) {
                        (Part::Open(..), 0) => record::play(&saved.path),
                        (Part::Open(..), _) => record::view(&saved.path),
                        (_, 0) => record::show(&record::folder()),
                        _ => record::show(&record::shots_folder()),
                    }
                    return Reply::Close;
                }
            }
            Part::Trash(l, i) => {
                let list = &mut s.lists[l];
                // To the bin, no question (his call 2026-11-03): the one shared Bin.
                if list.saved.get(i).is_some_and(|saved| mp_ui::bin::bin(&saved.path).is_ok()) {
                    list.saved.remove(i);
                }
            }
        }
        Reply::Used
    }

    /// The button let go: a held face's corners back to rest.
    pub fn release(&self, s: &mut State, now: Instant) {
        if s.held.take().is_some() {
            self.glide(s, now);
        }
    }

    /// The list whose rows are under `p` (from the box's top left): its glide, for the
    /// wheel, and how far it scrolls.
    pub fn list_at<'s>(&self, s: &'s mut State, p: Point, now: Instant) -> Option<(&'s mut scroll::Glide, f32)> {
        let o = s.shown(now);
        let l = (0..2).find(|&l| rows_rect(l, o).contains(p))?;
        let list = &mut s.lists[l];
        let most = list.most();
        Some((&mut list.scroll, most))
    }

    pub fn moving(&self, s: &State, now: Instant) -> bool {
        s.lists.iter().any(|l| l.shown.moving(now) || l.scroll.moving(now) || l.bar.moving(now))
            || s.swatch.iter().any(|g| g.moving(now))
            || s.modes.iter().chain(&s.tools).chain(&s.shots).any(|c| c.moving(now))
    }

    /// The next frame though nothing glides: the clock's next second while a recording
    /// runs unpaused.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        let l = self.live.filter(|l| !l.paused())?;
        Some(now + Duration::from_millis(1000 - l.filmed(record::now_ms()) % 1000))
    }

    /// The box at `card` (on the screen, its height gliding), cut to the shown `clip`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, s: &State, renderer: &mut Renderer, card: Rectangle, clip: Rectangle, alpha: f32, over: Option<Part>, now: Instant) {
        let col = &self.colours;
        let fade = |colour: Color| Color { a: colour.a * alpha, ..colour };
        let patch = |on: Color| fade(Color { a: style::HOVER, ..on });
        let quad = |b: Rectangle, radius: Radius| renderer::Quad { bounds: b, border: border::rounded(radius), ..Default::default() };
        let at = |r: Rectangle| Rectangle { x: (card.x + r.x).round(), y: (card.y + r.y).round(), width: r.width.round(), height: r.height.round() };
        let on = |spot: Point| Point::new(card.x + spot.x, card.y + spot.y);
        let picture = |renderer: &mut Renderer, h: &image::Handle, b: Rectangle| {
            renderer.draw_image(img::Image { opacity: alpha, ..img::Image::new(h.clone()) }, b, clip);
        };
        let p = &self.pictures;
        let o = s.shown(now);
        renderer.fill_quad(quad(at(Rectangle { x: 0.0, y: 0.0, width: inside(), height: card.height }), mp_ui::style::SECTION_CORNER.into()), fade(col.ground));

        // The head: the camcorder, the title over its state (cut to the room before the
        // buttons), then pause and stop while recording, else the modes, then Save Clip
        // and the settings.
        let big = style::ICON_LG as f32;
        let t = at(tile(0, o));
        picture(renderer, &p.tile, centred(t, big));
        let state = match self.live {
            Some(l) if l.paused() => "Paused".to_string(),
            Some(l) => format!("Recording for {}", record::clock(l.filmed(record::now_ms()))),
            None if self.starting => "Starting".to_string(),
            None => "Ready".to_string(),
        };
        let x = t.x + big + GAP;
        let top = card.y + PAD + ((head() - TITLE_LINE - SMALL_LINE) / 2.0).round();
        let room = if self.live.is_some() { self.pause_rect().x } else { self.modes_at().x } - GAP - (x - card.x);
        let state = words::cut(&state, style::SMALL, room);
        say(renderer, words::text("Recorder", style::BODY, f32::INFINITY, false), Point::new(x, top + TITLE_LINE / 2.0), fade(col.ink), card, clip);
        say(renderer, words::text(&state, style::SMALL, f32::INFINITY, false), Point::new(x, top + TITLE_LINE + SMALL_LINE / 2.0), fade(col.muted), card, clip);

        let half = C / 2.0;
        if let Some(l) = self.live {
            // Pause: tonal, `ink` and squarer while paused (Caelestia's checked); stop
            // in `ink` (Windows' Hyper Minimal: no red), their pictures `ground`.
            let paused = l.paused();
            if self.pauses() {
                let pb = at(self.pause_rect());
                let r: Radius = if paused { style::ROUND_MEDIUM } else { half }.into();
                renderer.fill_quad(quad(pb, r), if paused { fade(col.ink) } else { patch(col.ink) });
                if over == Some(Part::Pause) {
                    renderer.fill_quad(quad(pb, r), patch(if paused { col.ground } else { col.ink }));
                }
                picture(renderer, if paused { &p.resume } else { &p.pause }, centred(pb, style::ICON as f32));
            }
            let sb = at(self.stop_rect());
            renderer.fill_quad(quad(sb, half.into()), fade(col.ink));
            if over == Some(Part::Stop) {
                renderer.fill_quad(quad(sb, half.into()), patch(col.ground));
            }
            picture(renderer, &p.stop, centred(sb, style::ICON as f32));
        }

        // The image picture under the camcorder, "Screenshot" in the title's column and
        // size.
        let r = at(tile(1, o));
        picture(renderer, &p.image, centred(r, big));
        say(renderer, words::text("Screenshot", style::BODY, f32::INFINITY, false), Point::new(x, r.center_y()), fade(col.ink), card, clip);

        // The faces: `accent` with the hover patch (Caelestia's Filled type and state
        // layer), out of reach `wash` with the picture faded (its disabled colours).
        let sound = SOUND.load(Relaxed) as usize;
        let pictures = (self.live.is_none().then_some([&p.modes[0], &p.modes[1], &p.modes[2 + sound]]).into_iter().flatten()).chain(&p.tools).chain(&p.shots);
        let corners = (self.live.is_none().then_some(&s.modes).into_iter().flatten()).chain(&s.tools).chain(&s.shots);
        for (((b, part), pictures), corners) in self.faces(o).into_iter().zip(pictures).zip(corners) {
            let b = at(b);
            let shape = quad(b, corners.radius(now));
            let spot = centred(b, style::ICON as f32);
            match part {
                Some(part) => {
                    renderer.fill_quad(shape, fade(col.accent));
                    if over == Some(part) {
                        renderer.fill_quad(shape, patch(col.on_accent));
                    }
                    picture(renderer, &pictures[0], spot);
                }
                None => {
                    renderer.fill_quad(shape, fade(col.wash));
                    renderer.draw_image(img::Image { opacity: alpha * mp_ui::style::FADED, ..img::Image::new(pictures[1].clone()) }, spot, clip);
                }
            }
        }

        // Each row's swatch and its list under it.
        for l in 0..2 {
            let (pill, spot) = self.swatch(l, o);
            pill.draw(renderer, on(spot), &s.swatch[l], col, alpha, clip, now);
            self.draw_list(s, l, renderer, at(rows_rect(l, o)), card, clip, alpha, over, now);
        }
    }

    /// List `l`'s rows at `rows` (on the screen), cut to what shows of them.
    #[allow(clippy::too_many_arguments)]
    fn draw_list(&self, s: &State, l: usize, renderer: &mut Renderer, rows: Rectangle, card: Rectangle, clip: Rectangle, alpha: f32, over: Option<Part>, now: Instant) {
        let Some(shown) = rows.intersection(&clip) else { return };
        let col = &self.colours;
        let p = &self.pictures;
        let fade = |colour: Color| Color { a: colour.a * alpha, ..colour };
        let list = &s.lists[l];
        renderer.with_layer(shown, |renderer| {
            let picture = |renderer: &mut Renderer, h: &image::Handle, b: Rectangle| {
                renderer.draw_image(img::Image { opacity: alpha, ..img::Image::new(h.clone()) }, b, shown);
            };
            if list.saved.is_empty() {
                // Windows' `.c-rempty`: the picture and the words, centred in the rows.
                let empty = ["No recordings found", "No screenshots found"][l];
                let (small, words_w) = (style::ICON_SM as f32, width(empty, style::SMALL));
                let x = (rows.x + (rows.width - small - GAP - words_w) / 2.0).round();
                let mid = (rows.y + ROWS * C / 2.0).round();
                picture(renderer, &p.none, Rectangle { x, y: mid - small / 2.0, width: small, height: small });
                say(renderer, words::text(empty, style::SMALL, f32::INFINITY, false), Point::new(x + small + GAP, mid), fade(col.faint), card, shown);
                return;
            }
            let scroll = list.scroll.value(now).y;
            for (i, saved) in list.saved.iter().enumerate() {
                let y = (rows.y + i as f32 * C - scroll).round();
                if y + C < shown.y || y > shown.y + shown.height {
                    continue;
                }
                say(renderer, words::text(&saved.when, style::SMALL, f32::INFINITY, false), Point::new(rows.x, y + C / 2.0), fade(col.muted), card, shown);
                let parts = [Part::Open(l, i), Part::Folder(l, i), Part::Trash(l, i)];
                for ((b, part), image) in row_buttons(rows, y).into_iter().zip(parts).zip([&p.open[l], &p.folder, &p.trash]) {
                    if over == Some(part) {
                        renderer.fill_quad(renderer::Quad { bounds: b, border: border::rounded(C / 2.0), ..Default::default() }, fade(Color { a: style::HOVER, ..col.ink }));
                    }
                    picture(renderer, image, centred(b, style::ICON as f32));
                }
            }
            list.bar.draw(renderer, rows, list.saved.len() as f32 * C, scroll, alpha, col, now);
        });
    }
}
