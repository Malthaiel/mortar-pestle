//! The Start menu (M&P Shell plan, step 3): Windows' program finder
//! (`web/src/components/chrome/Launcher.jsx`, after Caelestia's launcher): the programs as
//! two-line rows, the cursor row picked, the search bar under them. niri's Super tap sends
//! a SIGUSR1 (`mp_ui::signals`, from `main`); since Caelestia Menus step 5 (2026-12-07) its
//! box grows up out of the frame's bottom side on the mouse's screen (`mp_ui::drawer`
//! `.bottom()`, `main.rs`) and holds the keyboard until it closes.
//!
//! Material Look app step 6 (his pick 02 off a compare page, 2026-12-07): the rows are
//! Google's list items (`ListTokens`: two-line 72, the leading picture 24 `ROOM` in, the
//! words `ROOM` after it, label body large over supporting body medium, both drawn Medium,
//! his rule; the picked row `secondary_container` with corners 16, its words
//! `on_secondary_container`), and the search is Google's search bar, the desktop's shared
//! one (`mp_ui::search::field`, with the Settings cog at its end), set under this list by
//! `main.rs`, which keeps the typed words and hands them in (`Start::query`).

use iced::advanced::image::{self, Renderer as _};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::alignment::Vertical;
use iced::keyboard::{self, Key, key::Named};
use iced::time::Instant;
use iced::widget::text::LineHeight;
use iced::{Color, Event, Font, Point, Rectangle, Renderer, Size, border, mouse, window};
use mp_ui::empty;
use mp_ui::icon::Pair;
use mp_ui::pic;
use mp_ui::sort::score;
use mp_ui::style::{BODY_LARGE, BODY_MEDIUM, Role, WEIGHT};

use crate::apps::App;
use crate::colours::Colours;
use crate::icon;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::style::{CORNER_LARGE, SPACE_200};
use mp_ui::words::width_in as width;

/// Rows shown before the wheel scrolls (Windows' `maxShown`).
const ROWS: usize = 7;
/// A row: Google's two-line list item (`ItemTwoLineContainerHeight`), the rows touching.
const ROW: f32 = 72.0;
/// A program's picture (`ItemLeadingIconSize`); `main` loads them this big.
pub const PICTURE: u32 = 24;
/// From the row's start to the picture, the picture to the words, the words' end to the
/// row's (`ItemLeadingSpace`, `ItemBetweenSpace` ... Google's 16 each).
const ROOM: f32 = SPACE_200;
const TEXT_X: f32 = ROOM + PICTURE as f32 + ROOM;
/// The two lines: label body large over supporting body medium, drawn Medium (his rule).
const NAME: Role = BODY_LARGE;
const ABOUT: Role = BODY_MEDIUM;
/// The empty list's words, under its dino (`mp_ui::empty`, Material Look step 12).
const NONE: &str = "No results\nTry searching for something else";
/// `Reply::Pick` for the cog at the search bar's end: Settings, not a program.
pub const SETTINGS: usize = usize::MAX;

/// A role's letters at the desktop's weight.
fn font(role: Role) -> Font {
    Font { weight: WEIGHT, ..role.font() }
}

/// "No results": the rows' whole room, the dino and its words sized to it (his ask
/// 2026-12-03: the picture a share of the room it is in).
fn none_height() -> f32 {
    ROWS as f32 * ROW
}

/// The list's height for `n` matches: the rows (at most `ROWS`) or "No results".
fn height(n: usize) -> f32 {
    if n == 0 { none_height() } else { n.min(ROWS) as f32 * ROW }
}

/// The list at its tallest: the surface is made for it once, on open.
pub fn tallest(apps: usize) -> f32 {
    height(apps).max(height(0))
}

/// The search bar's id, so `main` gives it the keys on open.
pub fn field_id() -> iced::widget::Id {
    iced::widget::Id::new("start-search")
}

fn line<T>(content: T, role: Role, bounds: Size) -> text::Text<T> {
    text::Text {
        content,
        bounds,
        size: role.size.into(),
        line_height: LineHeight::Absolute(role.line.into()),
        font: font(role),
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    }
}

/// The content's width, as the menus size themselves: the widest name or grey
/// line, measured, read once on open so the box keeps it while typing.
pub fn widest(apps: &[App]) -> f32 {
    let lines = |name: &str, about: &str| width(name, NAME.size, font(NAME)).max(width(about, ABOUT.size, font(ABOUT)));
    let widest = apps.iter().map(|a| lines(&a.name, &a.about)).fold(0.0, f32::max);
    (TEXT_X + widest + ROOM).ceil()
}

/// The menu's own pictures, drawn on open: a program without one (Windows'
/// `bx-window`, plain and picked), the empty list's, and the search bar's glass and cog.
pub struct Pictures {
    fallback: [image::Handle; 2],
    /// The empty list's dino, made at its side when first drawn.
    none: std::cell::RefCell<Option<(u32, image::Handle)>>,
    pub glass: Pair,
    /// The cog joined to the search bar (`bar::picture` inks it).
    pub cog: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let window = pic!("bx-window");
        Self {
            fallback: [icon::svg(window, PICTURE, c.on_surface_variant), icon::svg(window, PICTURE, c.on_secondary_container)],
            none: std::cell::RefCell::new(None),
            glass: mp_ui::search::glass(c),
            cog: Pair::new(pic!("bx-cog"), mp_ui::search::PICTURE, c.on_surface_variant, c.on_surface),
        }
    }
}

pub struct Start<'a> {
    pub apps: &'a [App],
    /// `widest`, read on open.
    pub width: f32,
    /// What is typed in the search bar under the list.
    pub query: &'a str,
    pub colours: Colours,
    pub pictures: &'a Pictures,
}

pub struct State {
    /// The words the matches were found for.
    query: String,
    /// The matches, best first: indexes into `apps`.
    results: Vec<usize>,
    /// The cursor's place in `results`, the first one shown, the one under the pointer.
    cursor: usize,
    top: usize,
    hovered: Option<usize>,
    /// The picked row's patch's top in the list.
    pill: Tween,
    /// The wheel's part of a notch not yet a row (`scroll::steps`).
    wheel: f32,
}

impl Start<'_> {
    /// Windows' search: the names holding the typed letters in order, best first,
    /// ties to the shorter name; all of them, in order, while nothing is typed.
    /// The cursor goes back to the top of every new list.
    fn search(&self, s: &mut State, now: Instant) {
        let q = s.query.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        s.results = (0..self.apps.len()).collect();
        if !q.is_empty() {
            let mut scored: Vec<(usize, i32)> = s.results.iter().map(|&i| (i, score(&q, &self.apps[i].name))).filter(|&(_, n)| n >= 0).collect();
            scored.sort_by_key(|&(i, n)| (-n, self.apps[i].name.chars().count()));
            s.results = scored.into_iter().map(|(i, _)| i).collect();
        }
        s.top = 0;
        self.move_to(s, 0, now);
    }

    /// The cursor to match `i`, the list scrolled just enough to show it
    /// (Windows' `scrollIntoView({ block: 'nearest' })`), the patch gliding there.
    fn move_to(&self, s: &mut State, i: usize, now: Instant) {
        s.cursor = i.min(s.results.len().saturating_sub(1));
        s.top = s.top.min(s.cursor).max((s.cursor + 1).saturating_sub(ROWS));
        s.pill.go((s.cursor - s.top) as f32 * ROW, now);
    }

    /// The list's height: the rows shown from `top`, or "No results".
    fn list_height(&self, s: &State) -> f32 {
        let shown = s.results.len().saturating_sub(s.top).min(ROWS);
        if shown == 0 { none_height() } else { shown as f32 * ROW }
    }

    /// The match under the pointer.
    fn under(&self, s: &State, at: Option<Point>) -> Option<usize> {
        let p = at?;
        let k = (p.y / ROW).floor();
        let i = s.top + k.max(0.0) as usize;
        (p.x >= 0.0 && p.x < self.width && p.y >= 0.0 && k < ROWS as f32 && i < s.results.len()).then_some(i)
    }

    /// The empty list: the dino over "No results" (`mp_ui::empty`).
    fn draw_none(&self, renderer: &mut Renderer, list: Rectangle, alpha: f32) {
        let side = empty::side(list.size(), NONE) as u32;
        let mut none = self.pictures.none.borrow_mut();
        if none.as_ref().is_none_or(|(at, _)| *at != side) {
            *none = Some((side, empty::picture(empty::Kind::Nothing, side, self.colours.outline)));
        }
        if let Some((_, picture)) = none.as_ref() {
            empty::draw(renderer, list, picture, NONE, self.colours.outline, alpha, list);
        }
    }
}

impl Body for Start<'_> {
    type State = State;

    fn state(&self) -> State {
        let pill = Tween::new(0.0, motion::SPATIAL_FAST);
        State { query: String::new(), results: (0..self.apps.len()).collect(), cursor: 0, top: 0, hovered: None, pill, wheel: 0.0 }
    }

    /// New words in the search bar: the matches found again first.
    fn size(&self, s: &mut State) -> Size {
        if s.query != self.query {
            s.query = self.query.to_string();
            self.search(s, Instant::now());
        }
        Size::new(self.width, height(s.results.len()))
    }

    /// The keys the search bar leaves: Esc, Enter, the arrows (it takes the letters).
    fn update(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                match key.as_ref() {
                    Key::Named(Named::Escape) => return Reply::Close,
                    Key::Named(Named::Enter) => return s.results.get(s.cursor).map_or(Reply::Used, |&i| Reply::Pick(i)),
                    Key::Named(Named::ArrowDown) => self.move_to(s, s.cursor + 1, now),
                    Key::Named(Named::ArrowUp) => self.move_to(s, s.cursor.saturating_sub(1), now),
                    _ => return Reply::None,
                }
                Reply::Used
            }
            // The keyboard went elsewhere (the other screen, the lock screen): Windows' blur.
            Event::Window(window::Event::Unfocused) => Reply::Close,
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if at.is_some() => {
                let by = mp_ui::scroll::steps(&mut s.wheel, *delta);
                if by == 0 {
                    return Reply::Used;
                }
                let last = s.results.len().saturating_sub(ROWS);
                let top = s.top.saturating_add_signed(-by as isize).min(last);
                // The patch rides the list a row, then goes to the row now under the pointer.
                s.pill.set((s.pill.value(now) - (top as f32 - s.top as f32) * ROW).clamp(0.0, (ROWS - 1) as f32 * ROW));
                s.top = top;
                let i = self.under(s, at).unwrap_or(s.cursor.clamp(top, top + ROWS - 1));
                self.move_to(s, i, now);
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if at.is_some() => self.under(s, at).map_or(Reply::Used, |i| Reply::Pick(s.results[i])),
            _ => {
                // The row the pointer comes onto takes the cursor (Windows' onPointerEnter).
                let hovered = self.under(s, at);
                if hovered != s.hovered {
                    s.hovered = hovered;
                    if let Some(i) = hovered {
                        self.move_to(s, i, now);
                    }
                }
                Reply::None
            }
        }
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, c: Rectangle, alpha: f32, now: Instant) {
        let colours = &self.colours;
        let shown = s.results.len().saturating_sub(s.top).min(ROWS);
        let list = Rectangle { height: self.list_height(s), ..c };
        if shown == 0 {
            self.draw_none(renderer, list, alpha);
            return;
        }
        // No layer of its own: a layer's clip replaces the card's sliding one
        // (iced_graphics `push_clip`), and the content would show outside the card.
        let pill = Rectangle { y: (list.y + s.pill.value(now)).round(), height: ROW, ..list };
        renderer.fill_quad(renderer::Quad { bounds: pill, border: border::rounded(CORNER_LARGE), ..Default::default() }, Color { a: alpha, ..colours.secondary_container });
        let words = (NAME.line + ABOUT.line).round();
        for k in 0..shown {
            let app = &self.apps[s.results[s.top + k]];
            let y = list.y + k as f32 * ROW;
            // How picked: the share of the row the patch covers right now, so the colours ease
            // along with its slide (his ask 2026-10-29).
            let lit = ((pill.y + ROW).min(y + ROW) - pill.y.max(y)).max(0.0) / ROW;
            let side = PICTURE as f32;
            let spot = Rectangle { x: c.x + ROOM, y: y + ((ROW - side) / 2.0).round(), width: side, height: side };
            let picture = |handle: &image::Handle, opacity| image::Image { opacity, ..image::Image::new(handle.clone()) };
            match &app.picture {
                Some(p) => renderer.draw_image(picture(p, alpha), spot, list),
                None => {
                    renderer.draw_image(picture(&self.pictures.fallback[0], alpha), spot, list);
                    if lit > 0.0 {
                        renderer.draw_image(picture(&self.pictures.fallback[1], alpha * lit), spot, list);
                    }
                }
            }
            // Two colours a line, the picked one faded in over the plain one
            // (iced_tiny_skia caches letters per colour: an eased colour cached a new set
            // every picture, 1.3 MiB kept, 2026-10-29).
            let bounds = Size::new(c.width - TEXT_X - ROOM, ROW);
            let name = Point::new(c.x + TEXT_X, y + ((ROW - words) / 2.0).round());
            let about = Point::new(name.x, name.y + NAME.line);
            for (words, role, plain, at) in [(&app.name, NAME, colours.on_surface, name), (&app.about, ABOUT, colours.on_surface_variant, about)] {
                let clip = Rectangle::new(at, bounds);
                if lit < 0.99 {
                    renderer.fill_text(line(words.clone(), role, bounds), at, Color { a: alpha, ..plain }, clip);
                }
                if lit > 0.0 {
                    renderer.fill_text(line(words.clone(), role, bounds), at, Color { a: alpha * lit.min(1.0), ..colours.on_secondary_container }, clip);
                }
            }
        }
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.pill.moving(now)
    }

    fn clickable(&self, s: &State) -> bool {
        s.hovered.is_some()
    }
}
