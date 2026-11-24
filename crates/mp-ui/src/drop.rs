//! The in-window drop-down (approved 2026-10-31, chat 28): Windows' `CandySelect`
//! menu, which IS its right-click menu (`ContextMenuRoot`), held to the rulebook and
//! drawn like the strip's menu rows (`menu::Rows`): an icon and a name a row, the
//! hover patch under the pointed-at one (`pill::Highlight::hover`), a check on the picked (several can
//! be), a section header, a line between sections. It opens centred under its
//! button, 4 below it (`DROP_GAP`), or at the pointer for a right-click (Windows'
//! `openContextMenu` at the click); a click anywhere off it closes it (`layer`).
//! Sizes and lines Noctalia's (`lib/ui/controls/context_menu.cpp`, its popup chrome;
//! his picks 2026-11-09): rows 32, names 13, 8 in from the sides, a picture 4 from
//! its name, 6 round the rows, a section break 10; `layer`'s menu Noctalia's popup
//! shadow under it, no line round it (his ask 2026-11-09, late). The pictures stay 16
//! (the buttons' own; Noctalia's menu marks are 12). A list of values (the calendar's
//! times, Calendar Panel step 5) has rows with no picture (`Plain`); a row's picture can
//! be a letter of a picture font (`Letter`: Notes' Boxicons, Notes Icons plan step 2); a
//! menu longer than `MOST` rows, or than its window, scrolls (the shared list's bar and
//! glide), and `show` opens it at its picked row. `header` is a section's name, for
//! another list of choices (Notes' picture picker).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::advanced::text::{self, Paragraph as _};
use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Id, Row as Across, column, container, image, mouse_area, opaque, operation, pin, row, space, text as label};
use iced::{Alignment, Color, Element, Font, Length, Padding, Pixels, Point, Renderer, Shadow, Size, Task, Vector, border};

use crate::colours::Colours;
use crate::pill::Highlight;
use crate::scroll;
use crate::style::{BODY, CONTROL_SM, GAP_1, GAP_2, GAP_3, ICON, ICON_SM, LINE_TIGHT, MENU_INSET, MENU_RULE, ROUND_LARGE, ROUND_MEDIUM, SHADOW_ALPHA, SHADOW_BLUR, SHADOW_DROP, SMALL, STROKE};
use crate::{BOLD, MEDIUM};

pub use crate::icon::Pair;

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
/// anywhere off the menu sends `close`. A shadow under it (Noctalia's popup chrome);
/// `menu` alone, in a page (the recorder's), has none.
pub fn layer<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours, at: Point, window: Size, close: M) -> Element<'a, M> {
    let wide = width(&items);
    let (whole, tall) = (full(&items), height(&items).min(window.height));
    let x = at.x.clamp(0.0, (window.width - wide).max(0.0)).round();
    let y = at.y.clamp(0.0, (window.height - tall).max(0.0)).round();
    let chrome = move |_: &iced::Theme| container::Style {
        background: Some(c.ground.into()),
        border: border::rounded(ROUND_LARGE),
        shadow: Shadow { color: Color { a: SHADOW_ALPHA, ..Color::BLACK }, offset: Vector::new(0.0, SHADOW_DROP), blur_radius: SHADOW_BLUR },
        ..Default::default()
    };
    let rows = rows(items, check, c);
    // Longer than it shows: its rows scroll, a gap in from its rounded ends.
    let inside = if whole > tall { scroll::smooth(scroll::list(rows, c).id(list_id()).height(tall - 2.0 * MENU_INSET)) } else { rows };
    let shown = opaque(container(inside).padding(MENU_INSET).width(wide).style(chrome));
    mouse_area(pin(shown).x(x).y(y).width(Length::Fill).height(Length::Fill)).on_press(close.clone()).on_right_press(close).into()
}

pub struct Row<'a, M> {
    pub icon: Pair,
    /// Its name: a fixed word, or one of yours (a playlist's).
    pub label: &'a str,
    /// A small picture right after the name (the sort's direction).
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

/// A row whose picture is a letter of a picture font (Notes' Boxicons, `icons::letter`),
/// drawn the pictures' size in `ink`.
pub struct Letter<'a, M> {
    pub letter: char,
    pub font: Font,
    pub label: &'a str,
    pub pick: M,
}

#[allow(clippy::large_enum_variant)] // a handful, made per frame only while open
pub enum Item<'a, M> {
    Header(&'static str),
    Row(Row<'a, M>),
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
    pick: M,
}

/// The most rows a menu shows at once; a longer one scrolls.
pub const MOST: usize = 12;

/// The menu's width as `layer` shows it: its widest row, measured (a header is
/// always narrower).
pub fn width<M>(items: &[Item<'_, M>]) -> f32 {
    let widest = items
        .iter()
        .filter_map(|item| match item {
            Item::Row(r) => Some(ICON as f32 + GAP_1 + text_width_at(r.label, SMALL, text::Shaping::Auto) + if r.after.is_some() { GAP_1 + ICON_SM as f32 } else { 0.0 }),
            Item::Letter(r) => Some(ICON as f32 + GAP_1 + text_width_at(r.label, SMALL, text::Shaping::Auto)),
            Item::Plain(p) => Some(text_width_at(p.label, SMALL, text::Shaping::Auto)),
            Item::Header(_) => None,
        })
        .fold(0.0, f32::max);
    // Inset, row pad, (icon, gap,) name, gap, check, row pad, inset.
    (2.0 * MENU_INSET + GAP_2 + widest + GAP_3 + ICON as f32 + GAP_2).ceil()
}

/// The menu's height as `layer` shows it: the inset, a row or header a small
/// control high, a section break before every header but a first one; at most
/// `MOST` rows.
pub fn height<M>(items: &[Item<'_, M>]) -> f32 {
    full(items).min(2.0 * MENU_INSET + MOST as f32 * CONTROL_SM)
}

/// The menu's height with every row shown.
fn full<M>(items: &[Item<'_, M>]) -> f32 {
    let breaks = items.iter().skip(1).filter(|i| matches!(i, Item::Header(_))).count() as f32;
    2.0 * MENU_INSET + items.len() as f32 * CONTROL_SM + breaks * MENU_RULE
}

/// A long menu's scrolling rows: one menu shows at a time, so one name.
fn list_id() -> Id {
    Id::new("mp-ui-drop")
}

/// The long menu showing, scrolled to row `i` (a list of values, no headers), it a few
/// rows from the top: a list of times opens at the time set.
pub fn show<T>(i: usize) -> Task<T> {
    let y = i.saturating_sub(MOST / 2 - 1) as f32 * CONTROL_SM;
    operation::scroll_to(list_id(), AbsoluteOffset { x: None, y: Some(y) })
}

/// A line of body text's width, measured with the shaping it is drawn with (a
/// text widget's `Auto`, a text box's `Advanced`: kerning made "Search" a few
/// pixels wider than `Basic` measured it, and cut its last letter).
pub fn text_width(s: &str, shaping: text::Shaping) -> f32 {
    text_width_at(s, BODY, shaping)
}

/// `text_width` at another size (a menu's names, `SMALL`).
pub fn text_width_at(s: &str, size: f32, shaping: text::Shaping) -> f32 {
    <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content: s,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: LINE_TIGHT.into(),
        font: MEDIUM,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Center,
        shaping,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

pub fn menu<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours) -> Element<'a, M> {
    container(rows(items, check, c)).padding(MENU_INSET).style(move |_| container::Style { background: Some(c.ground.into()), border: border::rounded(ROUND_LARGE), ..Default::default() }).into()
}

/// The menu's rows, sections and headers, with nothing round them.
fn rows<'a, M: Clone + 'a>(items: Vec<Item<'a, M>>, check: Option<&Pair>, c: Colours) -> Element<'a, M> {
    let mut parts: Vec<Element<'a, M>> = Vec::new();
    // A section's rows, pictured or plain.
    let mut group: Vec<Line<'a, M>> = Vec::new();
    let flush = |group: &mut Vec<Line<'a, M>>, parts: &mut Vec<Element<'a, M>>| {
        if group.is_empty() {
            return;
        }
        let rows = std::mem::take(group);
        let plain: Element<'a, M> = column(rows.iter().map(|r| {
            let words = label(r.label).size(SMALL).font(MEDIUM).line_height(LINE_TIGHT).color(c.ink).wrapping(label::Wrapping::None);
            let picture = r.icon.as_ref().map(|icon| -> Element<'a, M> {
                match icon {
                    Picture::Drawn(p) => image(p.get(false)).width(ICON as f32).height(ICON as f32).into(),
                    Picture::Letter(l, font) => label(l.to_string()).font(*font).size(ICON as f32).line_height(Pixels(ICON as f32)).color(c.ink).width(ICON as f32).wrapping(label::Wrapping::None).into(),
                }
            });
            let mut name = Across::new().push(picture).push(words).spacing(GAP_1).align_y(Alignment::Center);
            if let Some(after) = &r.after {
                name = name.push(image(after.get(false)).width(ICON_SM as f32).height(ICON_SM as f32));
            }
            let mut line = row![name, space::horizontal()].align_y(Alignment::Center);
            if let (true, Some(check)) = (r.picked, check) {
                line = line.push(container(image(check.get(false)).width(ICON as f32).height(ICON as f32)).padding(Padding { left: GAP_3, ..Padding::ZERO }));
            }
            let cell = container(line).padding([0.0, GAP_2]).height(CONTROL_SM).width(Length::Fill).align_y(Alignment::Center);
            mouse_area(cell).on_press(r.pick.clone()).interaction(iced::mouse::Interaction::Pointer).into()
        }))
        .into();
        parts.push(Highlight::hover(plain, &c).corner(ROUND_MEDIUM).into());
    };
    for item in items {
        match item {
            Item::Row(r) => group.push(Line { icon: Some(Picture::Drawn(r.icon)), label: r.label, after: r.after, picked: r.picked, pick: r.pick }),
            Item::Plain(p) => group.push(Line { icon: None, label: p.label, after: None, picked: p.picked, pick: p.pick }),
            Item::Letter(l) => group.push(Line { icon: Some(Picture::Letter(l.letter, l.font)), label: l.label, after: None, picked: false, pick: l.pick }),
            Item::Header(h) => {
                let first = parts.is_empty() && group.is_empty();
                flush(&mut group, &mut parts);
                if !first {
                    // A section break draws one line (Windows' separator + header), on a
                    // whole pixel of Noctalia's 10 (it centres it at 4.5).
                    let line = container(space()).height(STROKE).width(Length::Fill).style(move |_| container::background(c.hairline));
                    parts.push(container(line).padding(Padding { top: GAP_1, ..Padding::ZERO }).height(MENU_RULE).into());
                }
                parts.push(header(h, &c));
            }
        }
    }
    flush(&mut group, &mut parts);
    column(parts).into()
}

/// A `header`'s height: a small control's.
pub const HEADER: f32 = CONTROL_SM;

/// A section's name: Noctalia's header, bold in the second text colour, `HEADER` high, a
/// gap in (a menu's, a list of choices' such as Notes' picture picker).
pub fn header<'a, M: 'a>(words: &'a str, c: &Colours) -> Element<'a, M> {
    container(label(words).size(SMALL).font(BOLD).line_height(LINE_TIGHT).color(c.muted)).padding([0.0, GAP_2]).height(HEADER).align_y(Alignment::Center).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_counts_items_and_a_break_before_each_later_header() {
        let edge = 2.0 * MENU_INSET;
        assert_eq!(height::<()>(&[]), edge);
        assert_eq!(height::<()>(&[Item::Header("a")]), edge + CONTROL_SM);
        assert_eq!(height::<()>(&[Item::Header("a"), Item::Header("b"), Item::Header("c")]), edge + 3.0 * CONTROL_SM + 2.0 * MENU_RULE);
    }
}
