//! The in-window drop-down and right-click menu (approved 2026-10-31, chat 28: Windows'
//! `CandySelect` menu, which IS its right-click menu, `ContextMenuRoot`), drawn as Apple's
//! macOS 15 menu since the Apple Look menus step (2026-12-09, his picks; the Apple Sheet's
//! `Menu` rows: `Menu/x/Menu Backing`, `Menu/Menu Item/*`, `Menu/Menu Item/Separator`).
//!
//! One card on the page card's face (`surface_container`, his pick: Apple's menu is frosted
//! glass), corners 8, a 0.5 line of the words at 6% round it and Apple's two shadows
//! (`elevation::MENU`), its rows 5 in. Inside, macOS 27's menu since Apple Look step 17
//! (`Menu`, `Menu Items`): a row 24 tall, its name in Apple's Body drawn Medium (the kit's
//! menu label), its content 12 in from the card's side; a picked row has Apple's tick in its
//! own column and then every row's content starts 24 further in (`Menu has Selection`).
//! Rows keep their pictures (his pick over Apple's words-only menus) in the kit's 12 symbol
//! column, 8 before the name (`SYMBOL`, `SYMBOL_GAP`). The row under the pointer is Apple's accent bar
//! (`primary`, corners 8, `rail::CORNER`) with its words and pictures `on_primary`, at
//! once, as a Mac does; a row's keys (`Item::keys`) at its end in Apple's tertiary grey
//! (the kit's `Right Accessory/Shortcut`, his pick to show them). A new section is a thin
//! line (`Separators`: 11 tall, 1 line of the words at 10%, 11 in from the card's sides); a
//! named one adds its name under the line, macOS 27's `Headers` (Bold 13 in the secondary
//! grey, `rail::title_ink`; the side list's title look before step 17). It acts
//! on the release.
//!
//! It opens where its caller puts it (under its button, or at the pointer for a
//! right-click, Windows' `openContextMenu`), whole at once, and shuts at once (his call
//! 2026-12-01). A click anywhere off it closes it (`layer`). A list of values (the
//! calendar's times) has rows with no picture (`Plain`); a row's picture can be a letter
//! of a picture font (`Letter`: Notes' Boxicons); a menu longer than `MOST` rows, or than
//! its window, scrolls (the shared list's bar and glide), and `show` opens it at its
//! picked row. `header` is a section's name, for another list of choices too (Notes'
//! picture picker). A row out of reach is greyed (`Greyed`: `Colours::greyed`, no hover,
//! no pick): the left panel's timer menus.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Id, Row as Across, column, container, hover, image, mouse_area, opaque, operation, pin, space, text as label};
use iced::{Alignment, Color, Element, Font, Length, Padding, Pixels, Point, Size, Task, border, font};

use crate::colours::{Colours, apple as apple_grey};
use crate::elevation;
use crate::keycap;
use crate::press::{self, Look};
use crate::rail;
use crate::scroll;
use crate::style::apple::{BODY, size};
use crate::words;

pub use crate::icon::Pair;

/// A row (the macOS 27 kit's `Menu Items`: 24 tall, `Menu/Height`, Apple Look step 15;
/// macOS 15's 22 before).
const ROW: f32 = size::MENU_HEIGHT;
/// A picture's column and its gap to the name (macOS 27's `Menu Items`: `Menu/Width - Symbol`
/// 12, the row's gap 8; Apple Look step 17). The picture is drawn `PICTURE` tall (the kit's
/// symbol, 16), so it reaches `OVERHANG` past its column each side, on whole dots.
const SYMBOL: f32 = size::MENU_SYMBOL;
const SYMBOL_GAP: f32 = 8.0;
const PICTURE: u32 = 16;
const OVERHANG: f32 = (PICTURE as f32 - SYMBOL) / 2.0;
/// The rows in from the card's sides and ends (the `Group` at 5, 5 in `Menu Backing`).
const PAD: f32 = 5.0;
/// The card's corners (`Menu Backing`).
const CORNER: f32 = 8.0;
/// Its edge: a 0.5 line (outside, in the kit) of the words at 6%. The kit's inner white
/// highlight is left out (plain drawing).
const EDGE: f32 = 0.5;
const EDGE_STRENGTH: f32 = 0.06;
/// A row's content start: the kit's `Menu` holds its items 12 in from the card's sides, ours
/// are `PAD` in, so 7; in a menu with a tick (`Menu has Selection`: the item 12 in, a 4
/// frame, the row's 8) 24 further, the tick's 12 box 6 into the item.
const LEAD: f32 = 12.0 - PAD;
const TICK_LEAD: f32 = LEAD + 24.0;
const TICK_IN: f32 = LEAD + 6.0;
/// The tick's drawing: Boxicons' check is 0.73 of its box wide, so at 12 its ink is the
/// width of Apple's 9 Bold checkmark.
const TICK: u32 = 12;
/// The keys' end from the row's end (the kit's `Shortcuts` end with the item, 12 from the
/// card's side), and their least gap after the name (the row's 8).
const TRAIL: f32 = 12.0 - PAD;
const KEYS_GAP: f32 = 8.0;
/// A section's line (macOS 27's `Separators`: 11 tall, a 1 line 5 down, 1.33 past the
/// items, so 11 from the card's side; black 10%).
const RULE: f32 = 11.0;
const RULE_DOWN: f32 = 5.0;
const RULE_IN: f32 = 11.0 - PAD;
const RULE_STRENGTH: f32 = 0.10;
/// A section name (macOS 27's `Headers`): Bold 13 on a 16 line, 5 over and 4 under, at the
/// rows' start, or `HEADER_INSET` into the item in a menu with ticks (`Inset=True`).
const TITLE_TOP: f32 = 5.0;
const HEADER_INSET: f32 = 20.0;
const HEADER_FONT: Font = Font { weight: font::Weight::Bold, ..BODY.font() };
/// A menu's rows at least this wide (the kit's menus are 204, rows 194; his pick); ours
/// cuts a name past `WIDEST` (Apple sets none).
const NARROWEST: f32 = 194.0;
const WIDEST: f32 = 280.0;
/// The words: Apple's Body, drawn Medium as the kit's menu labels are (his pick).
const NAME: Font = Font { weight: font::Weight::Medium, ..BODY.font() };

/// Where the pointer is, kept by the event listener with no message: a right-click's
/// menu opens there (iced hands a right press no place, and a message a move would
/// build the window again at every pixel). x and y as bits, one number.
static POINTER: AtomicU64 = AtomicU64::new(0);

pub fn keep_pointer(at: Point) {
    POINTER.store(((at.x.to_bits() as u64) << 32) | at.y.to_bits() as u64, Ordering::Relaxed);
}

pub fn pointer() -> Point {
    let bits = POINTER.load(Ordering::Relaxed);
    Point::new(f32::from_bits((bits >> 32) as u32), f32::from_bits(bits as u32))
}

/// The surface the pointer last moved on, with the spot (`keep_pointer_on`).
static ON: Mutex<Option<(iced::window::Id, Point)>> = Mutex::new(None);

/// `keep_pointer` for an app of several surfaces (the strip): the spot and the surface
/// it is on, so a part reading it knows whose places they are (`pointer_on`).
pub fn keep_pointer_on(id: iced::window::Id, at: Point) {
    keep_pointer(at);
    *ON.lock().unwrap() = Some((id, at));
}

/// The pointer gone off surface `id`: `pointer_on` gives none for it till it is back.
pub fn lose_pointer(id: iced::window::Id) {
    let mut on = ON.lock().unwrap();
    if on.is_some_and(|(was, _)| was == id) {
        *on = None;
    }
}

/// The pointer on surface `id` (its own places), none when it is on another or none.
pub fn pointer_on(id: iced::window::Id) -> Option<Point> {
    ON.lock().unwrap().filter(|(on, _)| *on == id).map(|(_, at)| at)
}

/// A right-click's menu place: its top-left corner at the pointer (Windows'
/// `openContextMenu`), above it when there is no room below.
pub fn at_pointer<M>(items: &[Item<'_, M>], at: Point, window: Size) -> Point {
    let high = height(items);
    Point::new(at.x, if at.y + high > window.height { at.y - high } else { at.y })
}

pub struct Row<'a, M> {
    pub icon: Pair,
    /// Its name: a fixed word, or one of yours (a playlist's).
    pub label: &'a str,
    /// A picture at the row's end (the sort's direction).
    pub after: Option<Pair>,
    pub picked: bool,
    pub pick: M,
}

/// A row with no picture: one of a list of values (the calendar's times).
pub struct Plain<'a, M> {
    pub label: &'a str,
    pub picked: bool,
    pub pick: M,
}

/// A row whose picture is a letter of a picture font (Notes' Boxicons, `icons::letter`).
pub struct Letter<'a, M> {
    pub letter: char,
    pub font: Font,
    pub label: &'a str,
    pub pick: M,
}

#[allow(clippy::large_enum_variant)] // a handful, made per frame only while open
pub enum Item<'a, M> {
    Header(&'static str),
    /// The rows after it start a section with no name (a line only).
    Section,
    Row(Row<'a, M>),
    /// A `Row` with its keys shown at its end (`keys`).
    Keyed(Row<'a, M>, &'a [&'a str]),
    /// A `Plain` row with its keys at its end (`keys`: the Apple menu's Lock Screen).
    PlainKeyed(Plain<'a, M>, &'a [&'a str]),
    /// A row out of reach: its picture and name greyed, its pick never sent.
    Greyed(Row<'a, M>),
    Plain(Plain<'a, M>),
    Letter(Letter<'a, M>),
}

impl<'a, M> Item<'a, M> {
    /// The row's keyboard keys shown at its end, `Ctrl + V` (`&["Ctrl", "V"]`; Apple's
    /// shortcut column, his pick 2026-12-09). Only a `Row` or a `Plain` row takes them; any
    /// other item, or no keys, is handed back as it is.
    pub fn keys(self, keys: &'a [&'a str]) -> Self {
        match self {
            Item::Row(r) if !keys.is_empty() => Item::Keyed(r, keys),
            Item::Plain(p) if !keys.is_empty() => Item::PlainKeyed(p, keys),
            other => other,
        }
    }

    fn picked(&self) -> bool {
        matches!(self, Item::Row(Row { picked: true, .. }) | Item::Keyed(Row { picked: true, .. }, _) | Item::Plain(Plain { picked: true, .. }) | Item::PlainKeyed(Plain { picked: true, .. }, _))
    }
}

/// A row's picture: drawn, or a font's letter.
#[derive(Clone)]
enum Picture {
    Drawn(Pair),
    Letter(char, Font),
}

/// A row as drawn.
struct Line<'a, M> {
    icon: Option<Picture>,
    label: &'a str,
    after: Option<Pair>,
    keys: Option<String>,
    picked: bool,
    /// None: greyed.
    pick: Option<M>,
}

/// What a menu shows, top to bottom.
enum Piece<'a, M> {
    Line(Line<'a, M>),
    Rule,
    Title(&'static str),
}

/// The items as drawn: a line before each section after the first, a name under it.
fn pieces<'a, M>(items: Vec<Item<'a, M>>) -> Vec<Piece<'a, M>> {
    let mut out: Vec<Piece<'a, M>> = Vec::new();
    let line = |r: Row<'a, M>, keys: Option<String>, pick: bool| Line { icon: Some(Picture::Drawn(r.icon)), label: r.label, after: r.after, keys, picked: pick && r.picked, pick: pick.then_some(r.pick) };
    for item in items {
        match item {
            Item::Header(h) => {
                if !out.is_empty() && !matches!(out.last(), Some(Piece::Rule)) {
                    out.push(Piece::Rule);
                }
                out.push(Piece::Title(h));
            }
            Item::Section => {
                if !out.is_empty() && !matches!(out.last(), Some(Piece::Rule)) {
                    out.push(Piece::Rule);
                }
            }
            Item::Row(r) => out.push(Piece::Line(line(r, None, true))),
            Item::Keyed(r, keys) => out.push(Piece::Line(line(r, Some(keys.join(keycap::JOIN)), true))),
            Item::Greyed(r) => out.push(Piece::Line(line(r, None, false))),
            Item::Plain(p) => out.push(Piece::Line(Line { icon: None, label: p.label, after: None, keys: None, picked: p.picked, pick: Some(p.pick) })),
            Item::PlainKeyed(p, keys) => out.push(Piece::Line(Line { icon: None, label: p.label, after: None, keys: Some(keys.join(keycap::JOIN)), picked: p.picked, pick: Some(p.pick) })),
            Item::Letter(l) => out.push(Piece::Line(Line { icon: Some(Picture::Letter(l.letter, l.font)), label: l.label, after: None, keys: None, picked: false, pick: Some(l.pick) })),
        }
    }
    if matches!(out.last(), Some(Piece::Rule)) {
        out.pop();
    }
    out
}

/// The most rows a menu shows at once; a longer one scrolls.
pub const MOST: usize = 12;

/// A name's width as drawn.
fn name_width(s: &str) -> f32 {
    words::width_in(s, BODY.size, NAME)
}

/// A name's start: after the tick's room when any row is picked.
fn lead(ticks: bool) -> f32 {
    if ticks { TICK_LEAD } else { LEAD }
}

/// A section name's start (`Headers`, `Inset` in a menu with ticks).
fn header_lead(ticks: bool) -> f32 {
    if ticks { LEAD + HEADER_INSET } else { LEAD }
}

fn header_width(s: &str) -> f32 {
    words::width_in(s, BODY.size, HEADER_FONT)
}

/// A row's room besides its name: its start, its picture, its end picture and keys, its end.
fn around<M>(line: &Line<'_, M>, ticks: bool) -> f32 {
    let picture = if line.icon.is_some() { SYMBOL + SYMBOL_GAP } else { 0.0 };
    let after = if line.after.is_some() { KEYS_GAP + rail::PICTURE as f32 } else { 0.0 };
    let keys = line.keys.as_deref().map_or(0.0, |k| KEYS_GAP + name_width(k));
    lead(ticks) + picture + after + keys + TRAIL
}

/// The menu's width as `layer` shows it: its widest row or name, within
/// `NARROWEST`..`WIDEST`, and the card's sides.
pub fn width<M>(items: &[Item<'_, M>]) -> f32 {
    let ticks = items.iter().any(Item::picked);
    let widest = items
        .iter()
        .map(|item| match item {
            Item::Row(r) | Item::Greyed(r) => around(&Line::<()> { icon: Some(Picture::Drawn(r.icon.clone())), label: "", after: r.after.clone(), keys: None, picked: false, pick: None }, ticks) + name_width(r.label),
            Item::Keyed(r, k) => around(&Line::<()> { icon: Some(Picture::Drawn(r.icon.clone())), label: "", after: r.after.clone(), keys: Some(k.join(keycap::JOIN)), picked: false, pick: None }, ticks) + name_width(r.label),
            Item::Letter(r) => lead(ticks) + SYMBOL + SYMBOL_GAP + name_width(r.label) + TRAIL,
            Item::Plain(p) => lead(ticks) + name_width(p.label) + TRAIL,
            Item::PlainKeyed(p, k) => lead(ticks) + name_width(p.label) + KEYS_GAP + name_width(&k.join(keycap::JOIN)) + TRAIL,
            Item::Header(h) => header_lead(ticks) + header_width(h) + TRAIL,
            Item::Section => 0.0,
        })
        .fold(0.0, f32::max);
    (2.0 * PAD + widest.clamp(NARROWEST, WIDEST)).ceil()
}

/// The menu's height as `layer` shows it: its rows, lines and names; at most `MOST` rows.
pub fn height<M>(items: &[Item<'_, M>]) -> f32 {
    full(items).min(2.0 * PAD + MOST as f32 * ROW)
}

/// The menu's height with every row shown.
fn full<M>(items: &[Item<'_, M>]) -> f32 {
    let (mut tall, mut any, mut ruled) = (2.0 * PAD, false, false);
    for item in items {
        match item {
            Item::Header(_) | Item::Section => {
                if any && !ruled {
                    tall += RULE;
                    ruled = true;
                }
                if matches!(item, Item::Header(_)) {
                    tall += HEADER;
                    any = true;
                }
            }
            _ => {
                tall += ROW;
                (any, ruled) = (true, false);
            }
        }
    }
    if ruled { tall - RULE } else { tall }
}

/// A long menu's scrolling rows: one menu shows at a time, so one name.
fn list_id() -> Id {
    Id::new("mp-ui-drop")
}

/// The long menu showing, scrolled to row `i` (a list of values, no headers), it a few
/// rows from the top: a list of times opens at the time set.
pub fn show<T>(i: usize) -> Task<T> {
    let y = i.saturating_sub(MOST / 2 - 1) as f32 * ROW;
    operation::scroll_to(list_id(), AbsoluteOffset { x: None, y: Some(y) })
}

/// The menu at `at`, kept inside the window, over a layer the size of it: a click
/// anywhere off the menu sends `close`. `check` is the tick a picked row shows.
pub fn layer<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours, at: Point, window: Size, close: M) -> Element<'a, M> {
    let wide = width(&items);
    let (whole, tall) = (full(&items), height(&items).min(window.height));
    let x = at.x.clamp(0.0, (window.width - wide).max(0.0)).round();
    let y = at.y.clamp(0.0, (window.height - tall).max(0.0)).round();
    let shown = opaque(card(items, check, c, wide, (whole > tall).then_some(tall)));
    mouse_area(pin(shown).x(x).y(y).width(Length::Fill).height(Length::Fill)).on_press(close.clone()).on_right_press(close).into()
}

/// The card `wide` across, its rows scrolled within `most` when it is longer.
fn card<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours, wide: f32, most: Option<f32>) -> Element<'a, M> {
    let ticks = items.iter().any(Item::picked);
    let shown: Vec<Element<'a, M>> = pieces(items)
        .into_iter()
        .map(|piece| match piece {
            Piece::Line(line) => row(line, ticks, check, &c),
            Piece::Rule => rule(&c),
            Piece::Title(h) => title(h, header_lead(ticks), &c),
        })
        .collect();
    let rows: Element<'a, M> = column(shown).into();
    let rows = match most {
        Some(most) => scroll::smooth(scroll::list(rows, c).id(list_id()).height(most - 2.0 * PAD)),
        None => rows,
    };
    let edge = c.grey(EDGE_STRENGTH);
    let inside = container(rows).padding(PAD).width(wide).style(move |_| container::Style { border: border::rounded(CORNER).width(EDGE).color(edge), ..Default::default() });
    elevation::raised(inside, c.surface_container, CORNER, elevation::MENU)
}

/// The menu's card painted by hand at `bounds` (`card`'s face, corners, line and shadows):
/// a part that paints its own insides, as the strip's bar menus and side panel (Apple Look
/// step 11, his pick: every pop-out on the menu's card).
pub fn paint_card(renderer: &mut iced::Renderer, bounds: iced::Rectangle, c: &Colours) {
    use iced::advanced::Renderer as _;
    elevation::draw(renderer, bounds, CORNER, c.surface_container, elevation::MENU);
    let line = iced::advanced::renderer::Quad { bounds, border: border::rounded(CORNER).width(EDGE).color(c.grey(EDGE_STRENGTH)), ..Default::default() };
    renderer.fill_quad(line, Color::TRANSPARENT);
}

/// What `paint_card` covers at `bounds`: the card and its shadows' reach, whole dots.
pub fn card_room(bounds: iced::Rectangle) -> iced::Rectangle {
    let r = elevation::MENU.reach();
    let (x, y) = ((bounds.x - r.left).floor(), (bounds.y - r.top).floor());
    iced::Rectangle { x, y, width: (bounds.x + bounds.width + r.right).ceil() - x, height: (bounds.y + bounds.height + r.bottom).ceil() - y }
}

/// The sheets `card_sheets` asks for, from its `first`.
pub const CARD_PIECES: u32 = 9;

/// How far from each of its corners the card's look changes along its edge: the corner and
/// the widest shadow's spread, soft edge and drop. Past it a straight edge is the same at
/// every dot along it, so one dot of it stretches true.
fn corner_reach() -> f32 {
    // A shadow's reach below the card is its soft edge, spread and drop together.
    let r = elevation::MENU.reach();
    (CORNER + r.bottom.max(r.top).max(r.left)).ceil()
}

/// The card painted at `painted` cut into nine pieces, each placed for one at `shown`
/// (both on whole dots): its four corners as painted, its four edges one dot of the
/// painted edge stretched along, its middle one dot of its face. Each is (from, to).
pub fn card_pieces(painted: iced::Rectangle, shown: iced::Rectangle) -> [(iced::Rectangle, iced::Rectangle); 9] {
    // One way across: the room's start, the corner pieces' ends, the room's end, for the
    // card painted and the one shown (`card_room`'s reach, each side); the middle piece
    // takes one dot of the painted card. Corners as big in both.
    let axis = |p: [f32; 4], s: [f32; 4]| {
        let k = corner_reach().min(((p[2] - p[1]).min(s[2] - s[1]) / 2.0).floor());
        let cuts = |[room0, card0, card1, room1]: [f32; 4]| [room0, card0 + k, card1 - k, room1];
        let (from, to) = (cuts(p), cuts(s));
        let mid = ((from[1] + from[2]) / 2.0).floor();
        [(from[0], from[1], to[0], to[1]), (mid, mid + 1.0, to[1], to[2]), (from[2], from[3], to[2], to[3])]
    };
    let (pr, sr) = (card_room(painted), card_room(shown));
    let across = axis([pr.x, painted.x, painted.x + painted.width, pr.x + pr.width], [sr.x, shown.x, shown.x + shown.width, sr.x + sr.width]);
    let down = axis([pr.y, painted.y, painted.y + painted.height, pr.y + pr.height], [sr.y, shown.y, shown.y + shown.height, sr.y + sr.height]);
    let rect = |x0: f32, x1: f32, y0: f32, y1: f32| iced::Rectangle { x: x0, y: y0, width: (x1 - x0).max(0.0), height: (y1 - y0).max(0.0) };
    std::array::from_fn(|i| {
        let ((fx0, fx1, tx0, tx1), (fy0, fy1, ty0, ty1)) = (across[i % 3], down[i / 3]);
        (rect(fx0, fx1, fy0, fy1), rect(tx0, tx1, ty0, ty1))
    })
}

/// The menu's card while its size glides (the left panel growing to full size, the Start
/// menu's new height): painted once at `painted`, the size it is going to, and shown at
/// `shown` as nine sheets niri places and stretches (`card_pieces`; ids `first` on,
/// `CARD_PIECES` of them), cut to `cut`. A growing card is painted again nowhere (Fast
/// Panel Motion's rule; a whole card repainted each picture was the 36-a-second slide).
pub fn card_sheets(renderer: &mut iced::Renderer, first: u32, painted: iced::Rectangle, shown: iced::Rectangle, cut: iced::Rectangle, c: &Colours) {
    for (i, (from, to)) in card_pieces(painted, shown).into_iter().enumerate() {
        let Some(seen) = to.intersection(&cut).filter(|r| r.width > 0.0 && r.height > 0.0) else { continue };
        let id = first + i as u32;
        if i == 4 {
            renderer.fill_sheet(id, seen, c.surface_container);
            continue;
        }
        // Cut with what shows the way a piece is not stretched; a stretched way keeps its dot.
        let keep = |f0: f32, fl: f32, t0: f32, tl: f32, s0: f32, sl: f32| if fl == tl { (f0 + s0 - t0, sl) } else { (f0, fl) };
        let (x, width) = keep(from.x, from.width, to.x, to.width, seen.x, seen.width);
        let (y, height) = keep(from.y, from.height, to.y, to.height, seen.y, seen.height);
        renderer.with_sheet(id, from, Some((iced::Rectangle { x, y, width, height }, seen)), |r| paint_card(r, painted, c));
    }
}

/// A section's line.
fn rule<'a, M: 'a>(c: &Colours) -> Element<'a, M> {
    let ink = c.grey(RULE_STRENGTH);
    let line = container(space()).width(Length::Fill).height(1.0).style(move |_| container::Style { background: Some(ink.into()), ..Default::default() });
    container(line).padding(Padding { top: RULE_DOWN, left: RULE_IN, right: RULE_IN, bottom: RULE - RULE_DOWN - 1.0 }).into()
}

/// A row: `ticks` whether its menu keeps the tick's room. Under the pointer the accent bar
/// shows over it (iced's `hover`: the bar takes no clicks, the row under it does).
fn row<'a, M: Clone + 'a>(line: Line<'a, M>, ticks: bool, check: Option<&Pair>, c: &Colours) -> Element<'a, M> {
    let room = WIDEST - around(&line, ticks);
    let name = words::fit(line.label, room, name_width);
    let tick = (ticks && line.picked).then(|| check.cloned()).flatten();
    // The picture hangs `OVERHANG` past its column: the start gives it back.
    let room = lead(ticks) - if line.icon.is_some() { OVERHANG } else { 0.0 };
    let draw = |ink: Color, keys: Color| -> Element<'a, M> {
        let start: Element<'a, M> = match &tick {
            Some(t) => container(image(t.tinted(TICK, ink)).width(TICK as f32).height(TICK as f32)).padding(Padding { left: TICK_IN, ..Padding::ZERO }).width(room).center_y(ROW).into(),
            None => space().width(room).into(),
        };
        let picture = line.icon.clone().map(|icon| -> Element<'a, M> {
            let size = PICTURE;
            let drawn: Element<'a, M> = match icon {
                Picture::Drawn(p) => image(p.tinted(size, ink)).width(size as f32).height(size as f32).into(),
                Picture::Letter(l, font) => label(l.to_string()).font(font).size(size as f32).line_height(Pixels(size as f32)).color(ink).wrapping(label::Wrapping::None).into(),
            };
            iced::widget::row![container(drawn).center(PICTURE as f32), space().width(SYMBOL_GAP - OVERHANG)].into()
        });
        let words = label(name.clone()).size(BODY.size).font(NAME).line_height(Pixels(BODY.line)).color(ink).wrapping(label::Wrapping::None);
        let mut across = Across::new().push(start).push(picture).push(words).push(space::horizontal()).align_y(Alignment::Center).height(ROW).padding(Padding { right: TRAIL, ..Padding::ZERO });
        if let Some(after) = &line.after {
            across = across.push(space().width(KEYS_GAP)).push(image(after.tinted(rail::PICTURE, ink)).width(rail::PICTURE as f32).height(rail::PICTURE as f32));
        }
        if let Some(k) = &line.keys {
            across = across.push(space().width(KEYS_GAP)).push(label(k.clone()).size(BODY.size).font(NAME).line_height(Pixels(BODY.line)).color(keys).wrapping(label::Wrapping::None));
        }
        across.into()
    };
    let rest = [rail::CORNER; 4];
    let quiet = Look { face: Color::TRANSPARENT, words: Color::TRANSPARENT, rest, held: None };
    match line.pick {
        Some(pick) => {
            let plain = press::button(draw(c.grey(apple_grey::LABEL), c.grey(apple_grey::TERTIARY_LABEL)), quiet, Some(pick)).height(ROW);
            let lit = c.primary;
            let bar = container(draw(c.on_primary, c.on_primary)).width(Length::Fill).height(ROW).style(move |_| container::Style { background: Some(lit.into()), border: border::rounded(rail::CORNER), ..Default::default() });
            hover(plain, bar)
        }
        None => {
            let grey = c.greyed().1;
            press::button(draw(grey, grey), quiet, None).height(ROW).into()
        }
    }
}

/// A `header`'s height (macOS 27's `Headers`: 5 + 16 + 4).
pub const HEADER: f32 = 25.0;

/// A section's name in a menu, its words `lead` in.
fn title<'a, M: 'a>(words: &'a str, lead: f32, c: &Colours) -> Element<'a, M> {
    let name = label(words).size(BODY.size).font(HEADER_FONT).line_height(Pixels(BODY.line)).color(rail::title_ink(c)).wrapping(label::Wrapping::None);
    container(name).padding(Padding { top: TITLE_TOP, left: lead, right: TRAIL, bottom: 0.0 }).height(HEADER).into()
}

/// A section's name, `HEADER` high, at the rows' start (a menu's, or a list of choices' such
/// as Notes' picture picker): macOS 27's menu `Headers`.
pub fn header<'a, M: 'a>(words: &'a str, c: &Colours) -> Element<'a, M> {
    title(words, LEAD, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_pieces_cover_the_card_and_its_shadow() {
        let painted = iced::Rectangle::new(iced::Point::new(15.0, 55.0), iced::Size::new(1890.0, 1010.0));
        for shown in [painted, iced::Rectangle { width: 430.0, ..painted }, iced::Rectangle { height: 60.0, ..painted }] {
            let pieces = card_pieces(painted, shown);
            // The shown pieces tile the card's room (a grid of cuts in order: no overlap).
            let room = card_room(shown);
            assert_eq!(pieces.iter().map(|(_, to)| to.width * to.height).sum::<f32>(), room.width * room.height, "{shown:?}");
            // Corners as painted; edges a dot of the painted edge, past the corner's reach.
            for i in [0, 2, 6, 8] {
                assert_eq!(pieces[i].0.size(), pieces[i].1.size(), "corner {i}");
            }
            assert_eq!((pieces[1].0.width, pieces[3].0.height), (1.0, 1.0));
        }
        // Each corner piece holds the corner and every shadow's soft edge round it.
        let r = elevation::MENU.reach();
        assert!(corner_reach() >= CORNER + r.bottom && corner_reach() >= CORNER + r.left);
    }

    #[test]
    fn height_counts_rows_lines_and_names() {
        let plain = |label| Item::Plain(Plain { label, picked: false, pick: () });
        let edge = 2.0 * PAD;
        assert_eq!(height::<()>(&[]), edge);
        // A first header names the first section, no line over it; a later one adds a line.
        assert_eq!(height(&[Item::Header("a"), plain("x")]), edge + HEADER + ROW);
        assert_eq!(height(&[plain("x"), Item::Header("b"), plain("y"), Item::Header("c"), plain("z")]), edge + 2.0 * (RULE + HEADER) + 3.0 * ROW);
        // An unnamed section: a line. One at the end, or two in a row, draw none / one.
        assert_eq!(height(&[plain("x"), Item::Section, plain("y")]), edge + RULE + 2.0 * ROW);
        assert_eq!(height(&[plain("x"), Item::Section, Item::Section, plain("y"), Item::Section]), edge + RULE + 2.0 * ROW);
        let long: Vec<Item<'_, ()>> = (0..40).map(|_| plain("x")).collect();
        assert_eq!(height(&long), edge + MOST as f32 * ROW, "a long one shows MOST rows");
    }

    #[test]
    fn rows_sit_where_macos_27s_menu_puts_them() {
        // From the card's side (the kit's `Menu`, `Menu Items`, `Separators`, `Headers`):
        // content 12 in, a name 20 after a picture's column, the keys ending 12 in.
        assert_eq!(PAD + LEAD, 12.0);
        assert_eq!(PAD + LEAD + SYMBOL + SYMBOL_GAP, 32.0);
        assert_eq!(PAD + TRAIL, 12.0);
        // A menu with ticks: the tick's 12 box 18 in, content 36 in, names of sections 32.
        assert_eq!((PAD + TICK_IN, PAD + TICK_LEAD, PAD + header_lead(true)), (18.0, 36.0, 32.0));
        // The picture overhangs its column on whole dots.
        assert_eq!(OVERHANG.fract(), 0.0);
        assert_eq!((PAD + RULE_IN, RULE, RULE_DOWN, HEADER), (11.0, 11.0, 5.0, 25.0));
    }

    #[test]
    fn height_matches_the_pieces_drawn() {
        let plain = |label| Item::Plain(Plain { label, picked: false, pick: () });
        let make = || vec![Item::Section, plain("x"), Item::Section, Item::Header("b"), plain("y"), Item::Section];
        let drawn: f32 = pieces(make())
            .iter()
            .map(|p| match p {
                Piece::Line(_) => ROW,
                Piece::Rule => RULE,
                Piece::Title(_) => HEADER,
            })
            .sum();
        assert_eq!(height(&make()), 2.0 * PAD + drawn);
    }
}
