//! The bell's list (Right Panel Split step 1, his picks 2026-11-26): every kept notice, a
//! bar menu as the clock's, power's, Bluetooth's and the speaker's are (`popout.rs`): it
//! grows out of the bar while the pointer rests on the bell, flush with the screen's
//! right edge, as tall as its cards and at most half the screen, then it scrolls. Till
//! then it was the side panel's top box (`side.rs`, M&P Shell plan step 6): Caelestia's
//! sidebar dock (@bcbb5d5 `modules/sidebar/{NotifDock,NotifDockList,NotifGroup,
//! NotifGroupList,Notif}.qml`), as Windows' `NotifDock.jsx`.
//!
//! One card per program, newest first: its picture, its name, the newest's age, a count
//! with an arrow, and its first 3 notices one line each. Opened (the count, a right
//! click, or a press dragged 20 px down; 20 px up shuts) each notice gets its own box:
//! the whole title and body, X and the sender's buttons. A notice or a whole card dragged
//! sideways past 30% flies off and is closed, as by a middle click (on a notice it alone,
//! elsewhere on the card all of it); the clear-all button closes the cards one after
//! another (Caelestia's `clearTimer`). The wheel scrolls the list.
//! The title row: Caelestia's title, then clear-all and the pin, round buttons as tall as
//! the row. The pin keeps the menu out till pressed again (Malthaiel's ask 2026-11-04;
//! `main.rs` `hover`). Clear-all sat over the list's bottom right (Caelestia's
//! `clearBtn`) till the list ended under its last card: there it would cover that card
//! (his pick 2026-11-26, beside the pin).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use iced::advanced::image::{self as img, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::time::Instant;
use iced::widget::image;
use iced::{Color, Event, Point, Rectangle, Renderer, Size, Vector, border, mouse};
use mp_ui::paint::mix;
use mp_ui::{pic, scroll};

use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::notices::{self, Notice};
use crate::popups::{self, centred, say};
use crate::{icon, popout, side, style};
use mp_ui::words::{self, cut, tall, width};

/// Caelestia `padding.medium` / `spacing.medium` (a card's padding, the room between
/// parts) and `spacing.small` / `extraSmall` (between cards and lines).
const PAD: f32 = style::SPACE_100;
const SMALL: f32 = style::SPACE_50;
const PICTURE: f32 = notices::PICTURE as f32;
/// A card's width: the menu's content, the side panel's width less the menu's insets
/// (his pick 2: as wide as the side panel), and its text column's start and width.
fn gw() -> f32 {
    side::WIDTH - 2.0 * popout::INSET
}
const COL_X: f32 = PAD + PICTURE + style::SPACE_100;
fn col_w() -> f32 {
    gw() - COL_X - PAD
}
const TITLE_LINE: f32 = style::BODY * style::LINE_TIGHT;
const SMALL_LINE: f32 = style::SMALL * style::LINE_TIGHT;
/// The count pill (Caelestia: its count + `padding.extraSmall`), which sets the header.
const PILL_H: f32 = SMALL_LINE + SMALL;
const HEAD: f32 = PILL_H;
/// Shut cards show this many notices (Caelestia's `NotifGroup`).
const PREVIEW: usize = 3;
/// A drag past this share of the width flies it off.
const CLEAR: f32 = 0.3;
/// A press dragged this far down opens a card, up shuts it.
const EXPAND: f32 = 20.0;
/// The title row: as tall as its round buttons; the list a gap-2 under it.
const ROW: f32 = style::CONTROL;
const LIST_Y: f32 = ROW + PAD;
/// The empty list's picture: 80% of the list's width (Caelestia, Windows' `.c-dock-empty`).
fn dino() -> u32 {
    (gw() * 0.8) as u32
}
const NO_BODY: &str = "No body here! :/";
/// The pin's pick (`Reply::Pick`): its only one.
pub const PIN: usize = 0;

/// The list's height: its cards, kept to what the menu may be (`tall`, its whole body:
/// half the screen, his pick 2) less the title row and the menu's insets; empty, the
/// picture and its words.
fn list_h(empty: bool, full_h: f32, tall: f32) -> f32 {
    if empty { dino() as f32 + style::SPACE_150 + style::TITLE * style::LINE_TIGHT } else { full_h.min((tall - 2.0 * popout::INSET - LIST_Y).max(0.0)) }
}

fn bold(t: iced::advanced::text::Text<&str>) -> iced::advanced::text::Text<&str> {
    iced::advanced::text::Text { font: crate::BOLD, ..t }
}

/// What the list shows, made when its menu first shows on some screen and dropped with
/// the last sheet (`main.rs`), so its pictures hold no memory while no bar menu is out.
pub struct Data {
    /// Every kept notice, newest first, and each program's pictures, as of the last change.
    pub list: Vec<Notice>,
    faces: HashMap<String, (Option<image::Handle>, Option<image::Handle>)>,
    drawn: HashMap<(PathBuf, u32), image::Handle>,
    pub pictures: Pictures,
}

impl Data {
    pub fn new(c: &Colours) -> Self {
        let mut d = Self { list: Vec::new(), faces: HashMap::new(), drawn: HashMap::new(), pictures: Pictures::new(c) };
        d.read();
        d
    }

    /// The notices changed: read again.
    pub fn read(&mut self) {
        self.list = notices::list();
        self.faces = notices::group_pictures(&self.list, &mut self.drawn);
    }
}

/// The list's own pictures (and on a recolour).
pub struct Pictures {
    dino: image::Handle,
    clear: image::Handle,
    /// The pin, plain and lit (pinned: on `pin_live`, Search's live pin).
    pin: [image::Handle; 2],
    down: image::Handle,
    up: image::Handle,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        Self {
            dino: icon::svg(include_bytes!("../assets/bx-dino.svg"), dino(), c.outline),
            clear: icon::svg(pic!("bx-list-x"), style::ICON, c.on_surface),
            pin: side::pair(pic!("bx-pin"), c),
            down: icon::svg(pic!("bx-chevron-down"), style::ICON_SM, c.on_surface_variant),
            up: icon::svg(pic!("bx-chevron-up"), style::ICON_SM, c.on_surface_variant),
        }
    }
}

pub struct List<'a> {
    /// None till its menu first shows (`Data`): its page is there all along, one of the
    /// bar menu's, sized to its title row.
    pub data: Option<&'a Data>,
    /// Kept out by the pin.
    pub pinned: bool,
    /// The most its menu may be: half its screen (his pick 2).
    pub tall: f32,
    pub colours: Colours,
    pub cards: &'a popups::Pictures,
    /// Where it was as it last shut: it opens there, and it is told where it is each
    /// layout, as its state goes with its sheet.
    pub kept: &'a RefCell<Kept>,
}

/// What the list keeps while shut, so it reopens where you were (the reopen-as-shut rule
/// of every panel, his pick 2026-11-23: it opened at the list's top with every card shut,
/// its state dropped with its sheet in `popout.rs`): the list's scroll spot and the
/// opened cards.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    scroll: f32,
    open: HashSet<String>,
}

/// A notice's words, measured once (as the pop-ups').
struct Lines {
    key: (String, String, String),
    /// Shut: the title cut to the line, its width, and the body in the rest.
    title: String,
    title_w: f32,
    preview: String,
    /// Open: the title and body wrapped, beside the age.
    title_h: f32,
    body_h: f32,
    age_w: f32,
}

impl Lines {
    fn new(n: &Notice) -> Self {
        let age = notices::age(n.at);
        let age_w = width(&age, style::SMALL);
        let title = cut(&n.summary, style::BODY, col_w());
        let title_w = width(&title, style::BODY);
        let rest = col_w() - title_w - SMALL;
        let preview = if rest > 2.0 * style::SMALL { cut(&n.body, style::SMALL, rest) } else { String::new() };
        let inner = col_w() - 2.0 * PAD;
        Self {
            title_h: tall(&n.summary, style::BODY, inner - age_w - SMALL).max(TITLE_LINE),
            body_h: tall(if n.body.is_empty() { NO_BODY } else { &n.body }, style::SMALL, inner),
            key: (n.summary.clone(), n.body.clone(), age),
            title,
            title_w,
            preview,
            age_w,
        }
    }

    fn stale(&self, n: &Notice) -> bool {
        (&self.key.0, &self.key.1) != (&n.summary, &n.body) || self.key.2 != notices::age(n.at)
    }

    /// An open notice's box.
    fn open_h(&self) -> f32 {
        (2.0 * PAD + self.title_h + SMALL + self.body_h + style::SPACE_100 + style::CONTROL).ceil()
    }
}

/// A card's header, measured once: the name cut beside the age and the count.
struct Head {
    key: (usize, String),
    name: String,
    age: String,
    age_w: f32,
    count: String,
    count_w: f32,
}

impl Head {
    fn pill_w(&self) -> f32 {
        self.count_w + SMALL + style::ICON_SM as f32 + style::SPACE_150
    }
}

/// A program's card.
struct Group<'n> {
    app: &'n str,
    notices: Vec<&'n Notice>,
    critical: bool,
}

/// What the pointer is on.
#[derive(Clone, PartialEq)]
enum Over {
    Nothing,
    Group(String),
    Row(u32),
    Pill(String),
    Button(u32, usize),
    Clear,
    Pin,
}

enum Held {
    Group(String),
    Row(u32),
}

struct Press {
    held: Held,
    from: Point,
    x: f32,
}

pub struct State {
    /// The opened cards (Caelestia's `expandedNotifs`).
    open: HashSet<String>,
    /// Each card's place and height in the list, gliding.
    y: HashMap<String, Tween>,
    h: HashMap<String, Tween>,
    /// Sideways: each card's and each notice's (dragged, or flying off).
    gx: HashMap<String, Tween>,
    nx: HashMap<u32, Tween>,
    /// Flying off: closed once their glide ends.
    gone_g: HashSet<String>,
    gone_n: HashSet<u32>,
    /// Clear all: each card's turn.
    clearing: Vec<(Instant, String)>,
    lines: HashMap<u32, Lines>,
    heads: HashMap<String, Head>,
    /// The list's scroll and bar: every list's (`mp_ui::scroll`).
    scroll: scroll::Glide,
    bar: scroll::Bar,
    /// The cards' whole height, and the list's (`list_h`).
    full_h: f32,
    list_h: f32,
    over: Over,
    press: Option<Press>,
}

impl List<'_> {
    fn notices(&self) -> &[Notice] {
        self.data.map_or(&[], |d| &d.list)
    }

    fn groups(&self) -> Vec<Group<'_>> {
        let mut out: Vec<Group> = Vec::new();
        for n in self.notices() {
            match out.iter_mut().find(|g| g.app == n.app) {
                Some(g) => {
                    g.critical |= n.critical;
                    g.notices.push(n);
                }
                None => out.push(Group { app: &n.app, notices: vec![n], critical: n.critical }),
            }
        }
        out
    }

    fn list_rect(s: &State) -> Rectangle {
        Rectangle { x: 0.0, y: LIST_Y, width: gw(), height: s.list_h }
    }

    /// The pin: a round button at the title row's right; clear-all a gap-2 left of it.
    fn pin_rect() -> Rectangle {
        Rectangle { x: gw() - ROW, y: 0.0, width: ROW, height: ROW }
    }

    fn clear_rect() -> Rectangle {
        Rectangle { x: gw() - 2.0 * ROW - style::SPACE_100, ..Self::pin_rect() }
    }

    /// A card's notices with their places from the card's top left: one line each shut
    /// (the first `PREVIEW`), each its own box open.
    fn rows(&self, s: &State, g: &Group, open: bool) -> Vec<(u32, Rectangle)> {
        let mut y = PAD + HEAD + if open { SMALL } else { 0.0 };
        let shown = if open { g.notices.len() } else { PREVIEW.min(g.notices.len()) };
        g.notices[..shown]
            .iter()
            .map(|n| {
                let h = if open { s.lines.get(&n.id).map_or(TITLE_LINE, Lines::open_h) } else { TITLE_LINE };
                let r = Rectangle { x: COL_X, y, width: col_w(), height: h };
                y += h + SMALL;
                (n.id, r)
            })
            .collect()
    }

    fn card_h(&self, s: &State, g: &Group, open: bool) -> f32 {
        let rows = self.rows(s, g, open);
        let column = rows.last().map_or(HEAD, |(_, r)| r.y + r.height - PAD);
        (2.0 * PAD + PICTURE.max(column)).ceil()
    }

    /// A card's place in the list, from the content's top left.
    fn card_rect(&self, s: &State, app: &str, now: Instant) -> Rectangle {
        let list = Self::list_rect(s);
        let value = |m: &HashMap<String, Tween>| m.get(app).map_or(0.0, |t| t.value(now));
        Rectangle { x: list.x + value(&s.gx), y: list.y + value(&s.y) - s.scroll.value(now).y, width: gw(), height: value(&s.h) }
    }

    /// An open notice's buttons from its box's top left: X (as wide as it is tall, or the
    /// whole row with no other), then the sender's, sharing the rest (the pop-ups').
    fn buttons(n: &Notice, h: f32) -> Vec<Rectangle> {
        popups::buttons(PAD, h - PAD - style::CONTROL, col_w() - 2.0 * PAD, n.actions.len())
    }

    fn over(&self, s: &State, p: Point, now: Instant) -> Over {
        if Self::pin_rect().contains(p) {
            return Over::Pin;
        }
        if !self.notices().is_empty() && Self::clear_rect().contains(p) {
            return Over::Clear;
        }
        if !Self::list_rect(s).contains(p) {
            return Over::Nothing;
        }
        for g in self.groups() {
            let card = self.card_rect(s, g.app, now);
            if s.gone_g.contains(g.app) || !card.contains(p) {
                continue;
            }
            let local = Point::new(p.x - card.x, p.y - card.y);
            if let Some(head) = s.heads.get(g.app) {
                let w = head.pill_w();
                if (Rectangle { x: gw() - PAD - w, y: PAD, width: w, height: PILL_H }).contains(local) {
                    return Over::Pill(g.app.into());
                }
            }
            let open = s.open.contains(g.app);
            for (id, r) in self.rows(s, &g, open) {
                if !r.contains(local) {
                    continue;
                }
                if open && let Some(n) = g.notices.iter().find(|n| n.id == id) {
                    let inner = Point::new(local.x - r.x, local.y - r.y);
                    if let Some(b) = Self::buttons(n, r.height).iter().position(|b| b.contains(inner)) {
                        return Over::Button(id, b);
                    }
                }
                return Over::Row(id);
            }
            return Over::Group(g.app.into());
        }
        Over::Nothing
    }

    /// A card flies off the way it was dragged and its notices close after.
    fn leave_group(s: &mut State, app: &str, way: f32, now: Instant) {
        if s.gone_g.insert(app.into()) {
            s.gx.entry(app.into()).or_insert_with(|| Tween::new(0.0, motion::SPATIAL)).go_with(way * gw(), now, motion::SPATIAL_FAST);
        }
    }

    /// One notice flies off and closes after; a card's last takes its card with it
    /// (Windows' `NotifGroup`).
    fn leave_notice(&self, s: &mut State, id: u32, way: f32, now: Instant) {
        let Some(app) = self.notices().iter().find(|n| n.id == id).map(|n| n.app.as_str()) else { return };
        if self.notices().iter().filter(|n| n.app == app).count() == 1 {
            return Self::leave_group(s, app, way, now);
        }
        if s.gone_n.insert(id) {
            s.nx.entry(id).or_insert_with(|| Tween::new(0.0, motion::SPATIAL)).go_with(way * col_w(), now, motion::SPATIAL_FAST);
        }
    }

    fn app_of(&self, id: u32) -> Option<String> {
        self.notices().iter().find(|n| n.id == id).map(|n| n.app.clone())
    }
}

impl Body for List<'_> {
    type State = State;

    fn state(&self) -> State {
        // Where it was (`size` keeps the spot inside the list once it is measured).
        let kept = self.kept.borrow();
        let mut scroll = scroll::Glide::default();
        scroll.set(Vector::new(0.0, kept.scroll));
        State {
            open: kept.open.clone(),
            y: HashMap::new(),
            h: HashMap::new(),
            gx: HashMap::new(),
            nx: HashMap::new(),
            gone_g: HashSet::new(),
            gone_n: HashSet::new(),
            clearing: Vec::new(),
            lines: HashMap::new(),
            heads: HashMap::new(),
            scroll,
            bar: scroll::Bar::default(),
            full_h: 0.0,
            list_h: 0.0,
            over: Over::Nothing,
            press: None,
        }
    }

    fn size(&self, s: &mut State) -> Size {
        // Nothing read yet: its title row, and the spot and open cards it keeps untouched.
        let Some(d) = self.data else { return Size::new(gw(), ROW) };
        let now = Instant::now();
        // Words measured once, again only when they change.
        let ids: HashSet<u32> = d.list.iter().map(|n| n.id).collect();
        s.lines.retain(|id, _| ids.contains(id));
        s.nx.retain(|id, _| ids.contains(id));
        for n in &d.list {
            if s.lines.get(&n.id).is_none_or(|l| l.stale(n)) {
                s.lines.insert(n.id, Lines::new(n));
            }
        }
        // The cards: each glides to its place and height; a new one appears in place.
        let groups = self.groups();
        let apps: HashSet<&str> = groups.iter().map(|g| g.app).collect();
        for m in [&mut s.y, &mut s.h, &mut s.gx] {
            m.retain(|app, _| apps.contains(app.as_str()));
        }
        s.open.retain(|app| apps.contains(app.as_str()));
        s.heads.retain(|app, _| apps.contains(app.as_str()));
        let mut y = 0.0;
        for g in &groups {
            let age = notices::age(g.notices[0].at);
            let key = (g.notices.len(), age.clone());
            if s.heads.get(g.app).is_none_or(|h| h.key != key) {
                let count = g.notices.len().to_string();
                let count_w = width(&count, style::SMALL);
                let age_w = width(&age, style::SMALL);
                let pill_w = count_w + SMALL + style::ICON_SM as f32 + style::SPACE_150;
                let name = cut(g.app, style::SMALL, col_w() - pill_w - age_w - 2.0 * SMALL);
                s.heads.insert(g.app.into(), Head { key, name, age, age_w, count, count_w });
            }
            let h = self.card_h(s, g, s.open.contains(g.app));
            if let (Some(ty), Some(th)) = (s.y.get_mut(g.app), s.h.get_mut(g.app)) {
                ty.go(y, now);
                th.go(h, now);
            } else {
                s.y.insert(g.app.into(), Tween::new(y, motion::SPATIAL));
                s.h.insert(g.app.into(), Tween::new(h, motion::SPATIAL));
            }
            y += h + SMALL;
        }
        s.full_h = (y - SMALL).max(0.0);
        s.list_h = list_h(d.list.is_empty(), s.full_h, self.tall);
        s.scroll.within(Vector::new(0.0, (s.full_h - s.list_h).max(0.0)), now);
        *self.kept.borrow_mut() = Kept { scroll: s.scroll.to().y, open: s.open.clone() };
        Size::new(gw(), LIST_Y + s.list_h)
    }

    fn update(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        self.handle(s, event, at, now)
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, content: Rectangle, alpha: f32, now: Instant) {
        self.draw_in(s, renderer, content, content, alpha, now);
    }

    /// The title row and the cards, cut to `clip` (the menu card's shown part).
    fn draw_in(&self, s: &State, renderer: &mut Renderer, c: Rectangle, clip: Rectangle, alpha: f32, now: Instant) {
        let Some(d) = self.data else { return };
        let col = &self.colours;
        let p = &d.pictures;
        let fade = |colour: Color| Color { a: colour.a * alpha, ..colour };
        let hover = |on: Color| fade(Color { a: style::HOVER, ..on });
        let quad = |b: Rectangle| renderer::Quad { bounds: b, border: border::rounded(b.height / 2.0), ..Default::default() };
        let at = |r: Rectangle| Rectangle { x: (c.x + r.x).round(), y: (c.y + r.y).round(), width: r.width.round(), height: r.height.round() };
        let picture = |renderer: &mut Renderer, h: &image::Handle, b: Rectangle| {
            renderer.draw_image(img::Image { opacity: alpha, ..img::Image::new(h.clone()) }, b, clip);
        };

        // Caelestia's title: the count, then "notifications", in the Quick toggles title's
        // size (Malthaiel's call 2026-11-04).
        let title = match d.list.len() {
            0 => "Notifications".to_string(),
            1 => "1 notification".to_string(),
            n => format!("{n} notifications"),
        };
        let row = at(Rectangle { x: 0.0, y: 0.0, width: gw(), height: ROW });
        say(renderer, bold(words::text(&title, style::BODY, f32::INFINITY, false)), Point::new(row.x + SMALL, row.center_y()), fade(col.on_surface_variant), row, clip);

        let list = at(Self::list_rect(s));
        if d.list.is_empty() {
            // Caelestia's empty list: its picture and "All up to date!".
            let (side, line) = (dino() as f32, style::TITLE * style::LINE_TIGHT);
            let top = (list.y + (list.height - side - style::SPACE_150 - line) / 2.0).round();
            picture(renderer, &p.dino, Rectangle { x: (list.x + (list.width - side) / 2.0).round(), y: top, width: side, height: side });
            let words_w = width("All up to date!", style::TITLE);
            let to = Point::new((list.x + (list.width - words_w) / 2.0).round(), top + side + style::SPACE_150 + line / 2.0);
            say(renderer, words::text("All up to date!", style::TITLE, f32::INFINITY, false), to, fade(col.outline), list, clip);
        } else {
            if let Some(shown) = list.intersection(&clip) {
                renderer.with_layer(shown, |renderer| {
                    for g in self.groups() {
                        self.draw_card(s, renderer, &g, at(self.card_rect(s, g.app, now)), shown, alpha, now);
                    }
                    s.bar.draw(renderer, list, s.full_h, s.scroll.value(now).y, alpha, col, now);
                });
            }
            let b = at(Self::clear_rect());
            renderer.fill_quad(quad(b), fade(col.secondary_container));
            if s.over == Over::Clear {
                renderer.fill_quad(quad(b), hover(col.on_surface));
            }
            picture(renderer, &p.clear, centred(b, style::ICON as f32));
        }
        // The pin: clear-all's look; pinned, the live one (as a field being typed in:
        // Material's focus layer over its face).
        let b = at(Self::pin_rect());
        renderer.fill_quad(quad(b), fade(if self.pinned { mix(col.secondary_container, col.on_secondary_container, style::FOCUS) } else { col.secondary_container }));
        if s.over == Over::Pin {
            renderer.fill_quad(quad(b), hover(col.on_surface));
        }
        picture(renderer, &p.pin[self.pinned as usize], centred(b, style::ICON as f32));
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        let any = |m: &HashMap<String, Tween>| m.values().any(|t| t.moving(now));
        s.press.is_some()
            || !s.gone_g.is_empty()
            || !s.gone_n.is_empty()
            || !s.clearing.is_empty()
            || s.scroll.moving(now)
            || s.bar.moving(now)
            || any(&s.y)
            || any(&s.h)
            || any(&s.gx)
            || s.nx.values().any(|t| t.moving(now))
    }

    fn clickable(&self, s: &State) -> bool {
        !matches!(s.over, Over::Nothing)
    }

    fn busy(&self, s: &State) -> bool {
        s.press.is_some()
    }
}

impl List<'_> {
    fn handle(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        // Clear all: each card's turn; then the ones done flying off are closed.
        let turns: Vec<String> = s.clearing.iter().filter(|(t, _)| now >= *t).map(|(_, app)| app.clone()).collect();
        s.clearing.retain(|(t, _)| now < *t);
        for app in turns {
            Self::leave_group(s, &app, 1.0, now);
        }
        let flown = |t: Option<&Tween>| t.is_none_or(|t| !t.moving(now));
        let mut done: Vec<u32> = s.gone_n.iter().copied().filter(|id| flown(s.nx.get(id))).collect();
        s.gone_n.retain(|id| !done.contains(id));
        let apps: Vec<String> = s.gone_g.iter().filter(|app| flown(s.gx.get(*app))).cloned().collect();
        s.gone_g.retain(|app| !apps.contains(app));
        done.extend(self.notices().iter().filter(|n| apps.contains(&n.app)).map(|n| n.id));
        if !done.is_empty() {
            notices::dismiss_all(&done);
        }

        if !self.busy(s) {
            s.over = at.map_or(Over::Nothing, |p| self.over(s, p, now));
        }
        s.bar.hover(at.is_some_and(|p| Self::list_rect(s).contains(p)), now);
        let toggle = |s: &mut State, app: String| {
            if !s.open.remove(&app) {
                s.open.insert(app);
            }
        };
        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if !at.is_some_and(|p| Self::list_rect(s).contains(p)) {
                    return Reply::None;
                }
                s.scroll.wheel(*delta, now);
                s.scroll.within(Vector::new(0.0, (s.full_h - s.list_h).max(0.0)), now);
                Reply::Used
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let (Some(press), Some(p)) = (&s.press, at) else { return Reply::None };
                let (x, dy) = (press.x + p.x - press.from.x, p.y - press.from.y);
                let (app, tween) = match &press.held {
                    Held::Group(app) => (Some(app.clone()), s.gx.get_mut(app)),
                    Held::Row(id) => (self.app_of(*id), s.nx.entry(*id).or_insert_with(|| Tween::new(0.0, motion::SPATIAL)).into()),
                };
                if let Some(t) = tween {
                    t.set(x);
                }
                // A notice's drag opens or shuts only a shut card (Caelestia's `NotifGroupList`).
                let can = matches!(press.held, Held::Group(_)) || app.as_ref().is_some_and(|a| !s.open.contains(a));
                if let Some(app) = app.filter(|_| can && dy.abs() > EXPAND)
                    && s.open.contains(&app) != (dy > 0.0)
                {
                    toggle(s, app);
                    return Reply::Used;
                }
                Reply::None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(p) = at else { return Reply::None };
                match s.over.clone() {
                    Over::Nothing => return Reply::None,
                    Over::Pin => return Reply::Pick(PIN),
                    Over::Clear => {
                        // Caelestia's pace: quicker the more there are.
                        let every = (69.8 - 12.3 * (self.notices().len().max(1) as f32).ln()).clamp(15.0, 80.0);
                        s.clearing = self.groups().iter().enumerate().map(|(i, g)| (now + Duration::from_secs_f32(i as f32 * every / 1000.0), g.app.to_string())).collect();
                    }
                    Over::Pill(app) => toggle(s, app),
                    Over::Button(id, 0) => self.leave_notice(s, id, 1.0, now),
                    Over::Button(id, b) => {
                        if let Some(key) = self.notices().iter().find(|n| n.id == id).and_then(|n| n.actions.get(b - 1)).map(|a| a.0.clone()) {
                            notices::invoke(id, key);
                        }
                    }
                    Over::Row(id) => {
                        let x = s.nx.get(&id).map_or(0.0, |t| t.value(now));
                        s.press = Some(Press { held: Held::Row(id), from: p, x });
                    }
                    Over::Group(app) => {
                        let x = s.gx.get(&app).map_or(0.0, |t| t.value(now));
                        s.press = Some(Press { held: Held::Group(app), from: p, x });
                    }
                }
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let Some(press) = s.press.take() else { return Reply::None };
                match press.held {
                    Held::Group(app) => {
                        let x = s.gx.get(&app).map_or(0.0, |t| t.value(now));
                        if x.abs() < CLEAR * gw() {
                            if let Some(t) = s.gx.get_mut(&app) {
                                t.go(0.0, now);
                            }
                        } else {
                            Self::leave_group(s, &app, x.signum(), now);
                        }
                    }
                    Held::Row(id) => {
                        let x = s.nx.get(&id).map_or(0.0, |t| t.value(now));
                        if x.abs() < CLEAR * col_w() {
                            if let Some(t) = s.nx.get_mut(&id) {
                                t.go(0.0, now);
                            }
                        } else {
                            self.leave_notice(s, id, x.signum(), now);
                        }
                    }
                }
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let app = match s.over.clone() {
                    Over::Group(app) | Over::Pill(app) => Some(app),
                    Over::Row(id) | Over::Button(id, _) => self.app_of(id),
                    _ => None,
                };
                let Some(app) = app else { return Reply::None };
                toggle(s, app);
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                match s.over.clone() {
                    Over::Group(app) | Over::Pill(app) => Self::leave_group(s, &app, 1.0, now),
                    Over::Row(id) | Over::Button(id, _) => self.leave_notice(s, id, 1.0, now),
                    _ => return Reply::None,
                }
                Reply::Used
            }
            _ => Reply::None,
        }
    }

    /// One program's card at `card` (on the screen), cut to the list's `shown` part.
    #[allow(clippy::too_many_arguments)]
    fn draw_card(&self, s: &State, renderer: &mut Renderer, g: &Group, card: Rectangle, shown: Rectangle, alpha: f32, now: Instant) {
        if card.intersection(&shown).is_none() {
            return;
        }
        let Some(d) = self.data else { return };
        let col = &self.colours;
        // Flying off: it fades as it goes.
        let by = (1.0 - s.gx.get(g.app).map_or(0.0, |t| t.value(now)).abs() / gw()).clamp(0.0, 1.0);
        let fade = |colour: Color, f: f32| Color { a: colour.a * alpha * by * f, ..colour };
        let quad = |b: Rectangle, radius: f32| renderer::Quad { bounds: b, border: border::rounded(radius), ..Default::default() };
        renderer.fill_quad(quad(card, style::CORNER_LARGE), fade(col.secondary_container, 1.0));

        let spot = Rectangle { x: card.x + PAD, y: card.y + PAD, width: PICTURE, height: PICTURE };
        let (face, badge) = d.faces.get(g.app).map_or((None, None), |(f, b)| (f.as_ref(), b.as_ref()));
        popups::picture(renderer, spot, (face, badge), g.critical, col, self.cards, alpha * by, shown);

        // The header: the name, the newest's age, the count pill with its arrow.
        if let Some(head) = s.heads.get(g.app) {
            let line = card.y + PAD + HEAD / 2.0;
            let x = card.x + COL_X;
            say(renderer, words::text(&head.name, style::SMALL, f32::INFINITY, false), Point::new(x, line), fade(col.on_surface_variant, 1.0), card, shown);
            let w = head.pill_w();
            let pill = Rectangle { x: card.x + gw() - PAD - w, y: card.y + PAD, width: w, height: PILL_H };
            let age = pill.x - SMALL - head.age_w;
            say(renderer, words::text(&head.age, style::SMALL, f32::INFINITY, false), Point::new(age, line), fade(col.outline, 1.0), card, shown);
            let patch = |by: f32| Color { a: style::HOVER * by, ..col.on_surface };
            renderer.fill_quad(quad(pill, PILL_H / 2.0), fade(patch(if s.over == Over::Pill(g.app.into()) { 2.0 } else { 1.0 }), 1.0));
            let count_x = pill.x + style::SPACE_150 / 2.0;
            say(renderer, words::text(&head.count, style::SMALL, f32::INFINITY, false), Point::new(count_x, line), fade(col.on_surface_variant, 1.0), card, shown);
            let arrow = style::ICON_SM as f32;
            let spot = Rectangle { x: count_x + head.count_w + SMALL, y: (pill.center_y() - arrow / 2.0).round(), width: arrow, height: arrow };
            // Opened, the arrow points up (Caelestia turns it).
            let shape = if s.open.contains(g.app) { &d.pictures.up } else { &d.pictures.down };
            renderer.draw_image(img::Image { opacity: alpha * by, ..img::Image::new(shape.clone()) }, spot, shown);
        }

        let open = s.open.contains(g.app);
        for (id, r) in self.rows(s, g, open) {
            let (Some(n), Some(l)) = (g.notices.iter().find(|n| n.id == id), s.lines.get(&id)) else { continue };
            let dx = s.nx.get(&id).map_or(0.0, |t| t.value(now));
            let row_by = (1.0 - dx.abs() / col_w()).clamp(0.0, 1.0);
            let b = Rectangle { x: (card.x + r.x + dx).round(), y: (card.y + r.y).round(), width: r.width, height: r.height.round() };
            let fade = |colour: Color| Color { a: colour.a * alpha * by * row_by, ..colour };
            if !open {
                let line = b.y + TITLE_LINE / 2.0;
                say(renderer, words::text(&l.title, style::BODY, f32::INFINITY, false), Point::new(b.x, line), fade(col.on_surface), card, shown);
                if !l.preview.is_empty() {
                    let to = Point::new(b.x + l.title_w + SMALL, line);
                    say(renderer, words::text(&l.preview, style::SMALL, f32::INFINITY, false), to, fade(col.on_surface_variant), card, shown);
                }
                continue;
            }
            // Opened: its own box, the whole title beside its age, the body, the buttons.
            renderer.fill_quad(quad(b, style::CORNER_MEDIUM), fade(col.surface_container));
            let inner = col_w() - 2.0 * PAD;
            say(renderer, words::text(&n.summary, style::BODY, inner - l.age_w - SMALL, true), Point::new(b.x + PAD, b.y + PAD), fade(col.on_surface), card, shown);
            let age = notices::age(n.at);
            let to = Point::new(b.x + b.width - PAD - l.age_w, b.y + PAD + TITLE_LINE / 2.0);
            say(renderer, words::text(&age, style::SMALL, f32::INFINITY, false), to, fade(col.outline), card, shown);
            let body = if n.body.is_empty() { NO_BODY } else { &n.body };
            say(renderer, words::text(body, style::SMALL, inner, true), Point::new(b.x + PAD, b.y + PAD + l.title_h + SMALL), fade(col.on_surface_variant), card, shown);
            for (i, button) in Self::buttons(n, b.height).into_iter().enumerate() {
                let button = Rectangle { x: b.x + button.x, y: b.y + button.y, ..button };
                renderer.fill_quad(quad(button, button.height / 2.0), fade(col.secondary_container));
                if s.over == Over::Button(id, i) {
                    renderer.fill_quad(quad(button, button.height / 2.0), fade(Color { a: style::HOVER, ..col.on_surface }));
                }
                if i == 0 {
                    renderer.draw_image(img::Image { opacity: alpha * by * row_by, ..img::Image::new(self.cards.close.clone()) }, centred(button, style::ICON as f32), shown);
                } else if let Some((_, label)) = n.actions.get(i - 1) {
                    let label = cut(label, style::SMALL, button.width - 2.0 * PAD);
                    let w = width(&label, style::SMALL);
                    let to = Point::new((button.x + (button.width - w) / 2.0).round(), button.center_y());
                    say(renderer, words::text(&label, style::SMALL, f32::INFINITY, false), to, fade(col.on_surface), card, shown);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_as_tall_as_its_cards_then_half_the_screen() {
        let tall = 540.0;
        assert_eq!(list_h(false, 120.0, tall), 120.0);
        // Its whole menu at most `tall`: the rest scrolls.
        let most = list_h(false, 5000.0, tall);
        assert_eq!(LIST_Y + most + 2.0 * popout::INSET, tall);
        // Empty: the picture and its words, whatever the cards were.
        assert_eq!(list_h(true, 0.0, tall), list_h(true, 300.0, tall));
        assert!(list_h(true, 0.0, tall) > dino() as f32);
    }
}
