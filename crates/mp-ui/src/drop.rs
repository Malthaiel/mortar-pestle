//! The in-window drop-down and right-click menu (approved 2026-10-31, chat 28: Windows'
//! `CandySelect` menu, which IS its right-click menu, `ContextMenuRoot`), drawn as
//! Material 3 Expressive's menu since Material Look step 3 (his picks 2026-12-01; the
//! Material Sheet's Menus rows, `MenuTokens`, `SegmentedMenuTokens` and
//! `StandardMenuTokens`; where they leave a number out, Compose's own `Menu.kt` and
//! `MenuDefaults.kt` at the sheet's pinned androidx commit).
//!
//! Its rows come in sections (Compose's `DropdownMenuGroup`): each a card of its own on
//! `surface_container_low`, raised to the menu level (`elevation::MENU`), 2 apart,
//! corners 16 at the menu's ends and 8 where two meet; a section after the first starts
//! at a `Header`, its name (`DropdownMenuGroupLabel`). A row is Material's menu item on
//! the shared button (`press::button`): 44 tall, a picture 20, its name in body large,
//! 16 in from both sides and 12 from its pictures, 4 in from its card's sides and ends
//! (his pick 2026-12-01, even all round; Compose's group ends are 2); Material's
//! hover and press layers on it in place; corners 12 at its section's ends and 4 between
//! (4 all round when alone); a picked row `primary`, its words and pictures `on_primary`
//! (Material's `tertiary_container` / `on_tertiary_container`; his call 2026-12-01: "i
//! dont want this light pink anywhere"), corners 12 (one with no picture takes the check as its
//! picture, Compose's `selectedLeadingIcon`). It acts on the release, as Material's.
//! A section's corners are 8 all round while the pointer is off it and ease to its own
//! (16 at the menu's ends) while the pointer is in it (`elevation::raised_hover`, on
//! fast-spatial). Compose starts at its own and takes 8 only once the pointer has been in
//! and left (`MenuGroupShapes.inactiveShape`); ours starts at 8 so a menu opened beside
//! the pointer moves as the pointer comes in (his pick 2026-12-01).
//!
//! It opens where its caller puts it (under its button, or at the pointer for a
//! right-click, Windows' `openContextMenu`), whole at once, and shuts at once: not
//! Compose's grow from 80% and fade in (his call 2026-12-01, after seeing it: "just make
//! it appear instantly"). A click anywhere off it closes it (`layer`). A list of values
//! (the calendar's times, Calendar Panel step 5) has rows with no picture (`Plain`); a
//! row's picture can be a letter of a picture font (`Letter`: Notes' Boxicons, Notes
//! Icons plan step 2); a menu longer than `MOST` rows, or than its window, scrolls (the
//! shared list's bar and glide), and `show` opens it at its picked row. `header` is a
//! section's name, for another list of choices too (Notes' picture picker). A section may
//! start unnamed (`Section`), and a row out of reach is greyed (`Greyed`: Material's
//! disabled item, `Colours::greyed`, no hover, no pick): the left panel's timer menus,
//! Calendar Timer plan, 2026-12-08.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Id, Row as Across, column, container, image, mouse_area, opaque, operation, pin, space, text as label};
use iced::{Alignment, Color, Element, Font, Length, Padding, Pixels, Point, Size, Task, border};

use crate::colours::Colours;
use crate::elevation;
use crate::press::{self, Look};
use crate::scroll;
use crate::style::{BODY_LARGE, CORNER_EXTRA_SMALL, CORNER_LARGE, CORNER_MEDIUM, CORNER_SMALL, ICON_LG, LABEL_LARGE, Role, SPACE_25, SPACE_50, SPACE_150, SPACE_200};
use crate::words;

pub use crate::icon::Pair;

/// A row's height (`SegmentedMenuTokens.Item`).
const ROW: f32 = 44.0;
/// Its words in from its sides (`ItemLeadingSpace`, `ItemTrailingSpace`).
const ROW_IN: f32 = SPACE_200;
/// Between its pictures and its words (`ItemBetweenSpace`).
const ROW_GAP: f32 = SPACE_150;
/// Its pictures (`ItemLeadingIconSize`, `ItemTrailingIconSize`).
const PICTURE: u32 = ICON_LG;
/// Its words (`ItemLabelTextFont`).
const NAME: Role = BODY_LARGE;
/// The rows in from their card's sides and ends: Compose's
/// `DropdownMenuSelectableItemPadding` 4 at the sides, and at the ends too (his pick
/// 2026-12-01: even all round, so a row's corner 12 sits evenly in the card's 16; Compose's
/// `DropdownMenuGroupVerticalPadding` is 2).
const SIDE: f32 = SPACE_50;
/// Sections apart (`SegmentedGap`).
const GAP: f32 = SPACE_25;
/// A row at least and at most this wide (Compose's `DropdownMenuItemDefaultMinWidth`,
/// `DropdownMenuItemDefaultMaxWidth`); a longer name is cut.
const NARROWEST: f32 = 112.0;
const WIDEST: f32 = 280.0;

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

/// The menu at `at`, kept inside the window, over a layer the size of it: a click
/// anywhere off the menu sends `close`.
pub fn layer<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours, at: Point, window: Size, close: M) -> Element<'a, M> {
    let wide = width(&items);
    let (whole, tall) = (full(&items), height(&items).min(window.height));
    let x = at.x.clamp(0.0, (window.width - wide).max(0.0)).round();
    let y = at.y.clamp(0.0, (window.height - tall).max(0.0)).round();
    let shown = opaque(sections(items, check, c, wide, (whole > tall).then_some(tall)));
    mouse_area(pin(shown).x(x).y(y).width(Length::Fill).height(Length::Fill)).on_press(close.clone()).on_right_press(close).into()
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
    /// The rows after it start a section with no name (Compose's group with no label).
    Section,
    Row(Row<'a, M>),
    /// A row out of reach: its picture and name greyed, its pick never sent.
    Greyed(Row<'a, M>),
    Plain(Plain<'a, M>),
    Letter(Letter<'a, M>),
}

/// A row's picture: drawn, or a font's letter.
enum Picture {
    Drawn(Pair),
    Letter(char, Font),
}

/// A row as drawn: a `Row`'s, a `Plain`'s or a `Letter`'s.
struct Line<'a, M> {
    icon: Option<Picture>,
    label: &'a str,
    after: Option<Pair>,
    picked: bool,
    /// None: greyed.
    pick: Option<M>,
}

/// The most rows a menu shows at once; a longer one scrolls.
pub const MOST: usize = 12;

/// A name's width as drawn.
fn name_width(s: &str) -> f32 {
    words::width_in(s, NAME.size, NAME.font())
}

/// A row's pictures and the gaps beside them: at its start, and at its end.
fn pictures(start: bool, end: bool) -> f32 {
    (start as u8 + end as u8) as f32 * (PICTURE as f32 + ROW_GAP)
}

/// The menu's width as `layer` shows it: its widest row or header, each within
/// `NARROWEST`..`WIDEST`, and the cards' sides.
pub fn width<M>(items: &[Item<'_, M>]) -> f32 {
    let widest = items
        .iter()
        .map(|item| match item {
            Item::Row(r) | Item::Greyed(r) => 2.0 * ROW_IN + pictures(true, r.after.is_some()) + name_width(r.label),
            Item::Letter(r) => 2.0 * ROW_IN + pictures(true, false) + name_width(r.label),
            Item::Plain(p) => 2.0 * ROW_IN + pictures(p.picked, false) + name_width(p.label),
            Item::Header(h) => SPACE_150 + words::width_in(h, LABEL_LARGE.size, LABEL_LARGE.font()) + SPACE_50 - 2.0 * SIDE,
            Item::Section => 0.0,
        })
        .fold(0.0, f32::max);
    (2.0 * SIDE + widest.clamp(NARROWEST, WIDEST)).ceil()
}

/// The menu's height as `layer` shows it: every section's ends, headers and rows, and
/// the gaps between sections; at most `MOST` rows.
pub fn height<M>(items: &[Item<'_, M>]) -> f32 {
    full(items).min(2.0 * SIDE + MOST as f32 * ROW)
}

/// The menu's height with every row shown.
fn full<M>(items: &[Item<'_, M>]) -> f32 {
    let headers = items.iter().filter(|i| matches!(i, Item::Header(_))).count();
    let unnamed = items.iter().filter(|i| matches!(i, Item::Section)).count();
    let sections = 1 + items.iter().skip(1).filter(|i| matches!(i, Item::Header(_) | Item::Section)).count();
    let rows = items.len() - headers - unnamed;
    sections as f32 * 2.0 * SIDE + (sections - 1) as f32 * GAP + headers as f32 * HEADER + rows as f32 * ROW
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

/// The menu's sections, each a card `wide` across, 2 apart; scrolled within `most` when
/// it is longer (one section's rows inside its card, several sections whole).
fn sections<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours, wide: f32, most: Option<f32>) -> Element<'a, M> {
    // Each section: its name, if it has one, and its rows.
    let mut groups: Vec<(Option<&'static str>, Vec<Line<'a, M>>)> = vec![(None, Vec::new())];
    for item in items {
        let line = match item {
            Item::Header(h) => {
                let last = groups.last_mut().expect("a section");
                if last.0.is_none() && last.1.is_empty() {
                    last.0 = Some(h);
                } else {
                    groups.push((Some(h), Vec::new()));
                }
                continue;
            }
            Item::Section => {
                if !groups.last().is_some_and(|g| g.0.is_none() && g.1.is_empty()) {
                    groups.push((None, Vec::new()));
                }
                continue;
            }
            Item::Row(r) => Line { icon: Some(Picture::Drawn(r.icon)), label: r.label, after: r.after, picked: r.picked, pick: Some(r.pick) },
            Item::Greyed(r) => Line { icon: Some(Picture::Drawn(r.icon)), label: r.label, after: r.after, picked: false, pick: None },
            Item::Plain(p) => Line { icon: None, label: p.label, after: None, picked: p.picked, pick: Some(p.pick) },
            Item::Letter(l) => Line { icon: Some(Picture::Letter(l.letter, l.font)), label: l.label, after: None, picked: false, pick: Some(l.pick) },
        };
        groups.last_mut().expect("a section").1.push(line);
    }
    let n = groups.len();
    let cards: Vec<Element<'a, M>> = groups
        .into_iter()
        .enumerate()
        .map(|(g, (name, lines))| {
            let count = lines.len();
            let rows: Element<'a, M> = column(lines.into_iter().enumerate().map(|(i, line)| row(line, i, count, check, &c))).padding([0.0, SIDE]).into();
            let rows = match most {
                Some(most) if n == 1 => scroll::smooth(scroll::list(rows, c).id(list_id()).height(most - 2.0 * SIDE - if name.is_some() { HEADER } else { 0.0 })),
                _ => rows,
            };
            let inside = column![name.map(|h| header(h, &c)), rows].padding([SIDE, 0.0]).width(wide);
            let [top_left, top_right, bottom_right, bottom_left] = press::joined_ends(g, n, CORNER_LARGE, CORNER_SMALL);
            // Pointer off it: `SegmentedMenuTokens.InactiveContainerShape`.
            elevation::raised_hover(inside, c.surface_container_low, border::Radius { top_left, top_right, bottom_right, bottom_left }, CORNER_SMALL, elevation::MENU)
        })
        .collect();
    let all = column(cards).spacing(GAP);
    match most {
        Some(most) if n > 1 => scroll::smooth(scroll::list(all, c).id(list_id()).height(most)),
        _ => all.into(),
    }
}

/// Row `i` of its section's `n`.
fn row<'a, M: Clone + 'a>(line: Line<'a, M>, i: usize, n: usize, check: Option<&Pair>, c: &Colours) -> Element<'a, M> {
    let (words, ink) = match (line.picked, &line.pick) {
        (true, _) => (c.on_primary, c.on_primary),
        (false, None) => (c.greyed().1, c.greyed().1),
        (false, Some(_)) => (c.on_surface, c.on_surface_variant),
    };
    // A picked row with no picture takes the check as one (`selectedLeadingIcon`).
    let icon = match (line.icon, line.picked, check) {
        (None, true, Some(check)) => Some(Picture::Drawn(check.clone())),
        (icon, ..) => icon,
    };
    let room = WIDEST - 2.0 * ROW_IN - pictures(icon.is_some(), line.after.is_some());
    let picture = icon.map(|icon| -> Element<'a, M> {
        match icon {
            Picture::Drawn(p) => image(p.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32).into(),
            Picture::Letter(l, font) => label(l.to_string()).font(font).size(PICTURE as f32).line_height(Pixels(PICTURE as f32)).color(ink).width(PICTURE as f32).wrapping(label::Wrapping::None).into(),
        }
    });
    let name = label(words::fit(line.label, room, name_width)).size(NAME.size).font(NAME.font()).line_height(Pixels(NAME.line)).color(words).wrapping(label::Wrapping::None);
    let mut across = Across::new().push(picture).push(name).spacing(ROW_GAP).align_y(Alignment::Center).width(Length::Fill);
    if let Some(after) = &line.after {
        across = across.push(space::horizontal()).push(image(after.tinted(PICTURE, ink)).width(PICTURE as f32).height(PICTURE as f32));
    }
    let rest = match (line.picked, n) {
        (true, _) => [CORNER_MEDIUM; 4],
        (false, 1) => [CORNER_EXTRA_SMALL; 4],
        (false, _) => press::joined_ends(i, n, CORNER_MEDIUM, CORNER_EXTRA_SMALL),
    };
    // At rest the face is the picked colour see-through, so it fades in only by its alpha.
    let face = if line.picked { c.primary } else { Color { a: 0.0, ..c.primary } };
    press::button(across, Look { face, words, rest, held: None }, line.pick).padding([0.0, ROW_IN]).height(ROW).into()
}

/// A `header`'s height (Compose's `DropdownMenuGroupDefaultMinHeight`).
pub const HEADER: f32 = 32.0;

/// A section's name (Compose's `DropdownMenuGroupLabel`): label large in `on_surface`,
/// `HEADER` high, 12 in from its card's side (a menu's, or a list of choices' such as
/// Notes' picture picker).
pub fn header<'a, M: 'a>(words: &'a str, c: &Colours) -> Element<'a, M> {
    let name = label(words).size(LABEL_LARGE.size).font(LABEL_LARGE.font()).line_height(Pixels(LABEL_LARGE.line)).color(c.on_surface).wrapping(label::Wrapping::None);
    container(name).padding(Padding { left: SPACE_150, right: SPACE_50, ..Padding::ZERO }).height(HEADER).align_y(Alignment::Center).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_counts_sections_headers_and_rows() {
        let plain = |label| Item::Plain(Plain { label, picked: false, pick: () });
        let edge = 2.0 * SIDE;
        assert_eq!(height::<()>(&[]), edge);
        // A first header names the first section; each later one starts a section.
        assert_eq!(height(&[Item::Header("a"), plain("x")]), edge + HEADER + ROW);
        assert_eq!(height(&[plain("x"), Item::Header("b"), plain("y"), Item::Header("c"), plain("z")]), 3.0 * edge + 2.0 * GAP + 2.0 * HEADER + 3.0 * ROW);
        // An unnamed section: a gap and its card's ends, no header.
        assert_eq!(height(&[plain("x"), Item::Section, plain("y")]), 2.0 * edge + GAP + 2.0 * ROW);
        let long: Vec<Item<'_, ()>> = (0..40).map(|_| plain("x")).collect();
        assert_eq!(height(&long), edge + MOST as f32 * ROW, "a long one shows MOST rows");
    }
}
