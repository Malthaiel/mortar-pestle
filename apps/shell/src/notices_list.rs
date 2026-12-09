//! The bell's list (Right Panel Split step 1, his picks 2026-11-26): every kept notice, a
//! bar menu as the clock's, power's, Bluetooth's and the speaker's are (`popout.rs`): it
//! grows out of the bar while the pointer rests on the bell, flush with the screen's
//! right edge, as tall as its stacks and at most half the screen, then it scrolls. Till
//! then it was the side panel's top box (`side.rs`, M&P Shell plan step 6): Caelestia's
//! sidebar dock (@bcbb5d5 `modules/sidebar/{NotifDock,NotifDockList,NotifGroup,
//! NotifGroupList,Notif}.qml`), as Windows' `NotifDock.jsx`.
//!
//! Since Apple Look step 8 (his picks 2026-12-09) a Mac's Notification Center (Apple's
//! Mac guide, "Get notifications on Mac"): one stack per program, newest first. Folded,
//! its newest notice on Apple's card (`popups::draw_notice`, the pop-ups' card) with up
//! to `PEEKS` cards peeking under it; a click on it (Apple's), a right click or a press
//! dragged 20 px down spreads it: a top line of the program's name and Show Less, then
//! each notice whole on its own card with the sender's buttons; Show Less, a right click
//! or a press dragged 20 px up folds it. The pointer on a card shows Apple's corner X: it
//! closes that notice, and on a folded stack's top it widens to Clear All, the whole
//! stack. A notice or a whole stack dragged sideways past 30% flies off and is closed, as
//! by a middle click (on a spread card it alone, elsewhere on the stack all of it); the
//! clear-all button closes the stacks one after another (Caelestia's `clearTimer`). The
//! wheel scrolls the list.
//! The title row: Caelestia's title, then clear-all and the pin, Apple's toolbar buttons
//! (his pick 2026-12-09; round Material buttons as tall as the row before). The pin
//! keeps the menu out till pressed again (Malthaiel's ask 2026-11-04; `main.rs`
//! `hover`). Clear-all sat over the list's bottom right (Caelestia's `clearBtn`) till
//! the list ended under its last card: there it would cover that card (his pick
//! 2026-11-26, beside the pin).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use iced::advanced::Renderer as _;
use iced::time::Instant;
use iced::widget::image;
use iced::{Event, Point, Rectangle, Renderer, Size, Vector, mouse};
use mp_ui::style::{Role, SECTION_CORNER, SECTION_GAP, apple};
use mp_ui::words::{self, cut_in};
use mp_ui::{ask, drag, pic, scroll, toolbar};

use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::notices::{self, Notice};
use crate::popups::{self, CLOSE_OUT, IN_X, Words, say};
use crate::{icon, popout, side, style};

/// A card's width: the menu's content, the side panel's width less the menu's insets
/// (his pick 2: as wide as the side panel).
fn gw() -> f32 {
    side::WIDTH - 2.0 * popout::INSET
}
/// The title row: as tall as Apple's toolbar buttons in it; the list a gap under it.
const ROW: f32 = toolbar::BUTTON;
const LIST_Y: f32 = ROW + style::SPACE_100;
/// Between stacks: the boxes' gap (his even-gap rule).
const APART: f32 = SECTION_GAP;
/// A folded stack's cards under its top: at most `PEEKS`, each showing `PEEK` under the
/// one over it and `PEEK_IN` narrower each side (ours, for him to look at: Apple's kit
/// has no stack).
const PEEKS: usize = 2;
const PEEK: f32 = 8.0;
const PEEK_IN: f32 = 10.0;
/// A spread stack's top line (Show Less, a push button, sets it), and the room under it
/// and between its cards.
const HEAD: f32 = ask::PUSH;
const SPREAD: f32 = style::SPACE_100;
const SHOW_LESS: &str = "Show Less";
/// The title row's and a spread stack's top line's words.
const HEADING: Role = apple::HEADLINE;
/// A drag past this share of the width flies it off.
const CLEAR: f32 = 0.3;
/// A press dragged this far down spreads a stack, up folds it.
const EXPAND: f32 = 20.0;
/// The empty list's words under its dino (Caelestia's; the picture `mp_ui::empty`'s).
const UP_TO_DATE: &str = "All up to date!";
/// The pin's pick (`Reply::Pick`): its only one.
pub const PIN: usize = 0;

/// The list's height: its stacks, kept to what the menu may be (`tall`, its whole body:
/// half the screen, his pick 2) less the title row and the menu's insets; empty, the
/// picture and its words.
fn list_h(empty: bool, full_h: f32, tall: f32) -> f32 {
    if empty { mp_ui::empty::tall(gw(), UP_TO_DATE) } else { full_h.min((tall - 2.0 * popout::INSET - LIST_Y).max(0.0)) }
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
    /// Apple's toolbar pictures: in the secondary grey (`toolbar::button`'s).
    clear: image::Handle,
    pin: image::Handle,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let tool = |svg: &[u8]| icon::svg(svg, toolbar::PICTURE, c.secondary_label());
        Self { dino: mp_ui::empty::picture(mp_ui::empty::Kind::Nothing, mp_ui::empty::side(Size::new(gw(), mp_ui::empty::tall(gw(), UP_TO_DATE)), UP_TO_DATE) as u32, c.outline), clear: tool(pic!("bx-list-x")), pin: tool(pic!("bx-pin")) }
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
/// spread stacks.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    scroll: f32,
    open: HashSet<String>,
}

/// A program's stack.
struct Group<'n> {
    app: &'n str,
    notices: Vec<&'n Notice>,
}

impl Group<'_> {
    /// How many cards peek under its top while folded.
    fn peeks(&self) -> usize {
        (self.notices.len() - 1).min(PEEKS)
    }
}

/// What the pointer is on.
#[derive(Clone, PartialEq)]
enum Over {
    Nothing,
    /// A stack: folded, anywhere on it; spread, its top line but Show Less.
    Group(String),
    /// A spread stack's card.
    Row(u32),
    ShowLess(String),
    /// A card's corner X.
    Close(u32),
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
    /// The spread stacks (Caelestia's `expandedNotifs`).
    open: HashSet<String>,
    /// Each stack's place and height in the list, gliding.
    y: HashMap<String, Tween>,
    h: HashMap<String, Tween>,
    /// Sideways: each stack's and each notice's (dragged, or flying off).
    gx: HashMap<String, Tween>,
    nx: HashMap<u32, Tween>,
    /// Flying off: closed once their glide ends.
    gone_g: HashSet<String>,
    gone_n: HashSet<u32>,
    /// Clear all: each stack's turn.
    clearing: Vec<(Instant, String)>,
    words: HashMap<u32, Words>,
    /// Each program's name, cut beside Show Less.
    names: HashMap<String, String>,
    /// Show Less's and Clear All's widths, measured at the first layout (the fonts are
    /// loaded only with the first surface, CLAUDE.md Gotchas).
    show_less_w: f32,
    clear_all_w: f32,
    /// The corner X widening to Clear All (0..1), and the stack top it is on.
    grow: Tween,
    grow_for: Option<u32>,
    /// The list's scroll and bar: every list's (`mp_ui::scroll`).
    scroll: scroll::Glide,
    bar: scroll::Bar,
    /// The stacks' whole height, and the list's (`list_h`).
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
                Some(g) => g.notices.push(n),
                None => out.push(Group { app: &n.app, notices: vec![n] }),
            }
        }
        out
    }

    fn list_rect(s: &State) -> Rectangle {
        Rectangle { x: 0.0, y: LIST_Y, width: gw(), height: s.list_h }
    }

    /// The pin: Apple's toolbar button at the title row's right; clear-all beside it.
    fn pin_rect() -> Rectangle {
        Rectangle { x: gw() - toolbar::WIDE, y: 0.0, width: toolbar::WIDE, height: ROW }
    }

    fn clear_rect() -> Rectangle {
        Rectangle { x: gw() - 2.0 * toolbar::WIDE, ..Self::pin_rect() }
    }

    /// A spread stack's Show Less, from its top left.
    fn show_less_rect(s: &State) -> Rectangle {
        Rectangle { x: gw() - s.show_less_w, y: 0.0, width: s.show_less_w, height: HEAD }
    }

    /// A stack's cards from its top left: folded, its newest notice; spread, each whole
    /// under the top line.
    fn rows(s: &State, g: &Group, open: bool) -> Vec<(u32, Rectangle)> {
        let h = |id: u32| s.words.get(&id).map_or(0.0, |w| if open { w.whole_h() } else { w.shut_h() });
        if !open {
            let id = g.notices[0].id;
            return vec![(id, Rectangle { x: 0.0, y: 0.0, width: gw(), height: h(id) })];
        }
        let mut y = HEAD + SPREAD;
        g.notices
            .iter()
            .map(|n| {
                let r = Rectangle { x: 0.0, y, width: gw(), height: h(n.id) };
                y += r.height + SPREAD;
                (n.id, r)
            })
            .collect()
    }

    fn card_h(s: &State, g: &Group, open: bool) -> f32 {
        let bottom = Self::rows(s, g, open).last().map_or(0.0, |(_, r)| r.y + r.height);
        if open { bottom } else { bottom + g.peeks() as f32 * PEEK }
    }

    /// A stack's place in the list, from the content's top left.
    fn card_rect(&self, s: &State, app: &str, now: Instant) -> Rectangle {
        let list = Self::list_rect(s);
        let value = |m: &HashMap<String, Tween>| m.get(app).map_or(0.0, |t| t.value(now));
        Rectangle { x: list.x + value(&s.gx), y: list.y + value(&s.y) - s.scroll.value(now).y, width: gw(), height: value(&s.h) }
    }

    /// Notice `id`'s card from the content's top left (a spread card slid sideways too),
    /// with its stack's program.
    fn notice_rect(&self, s: &State, id: u32, now: Instant) -> Option<(Rectangle, String)> {
        let g = self.groups().into_iter().find(|g| g.notices.iter().any(|n| n.id == id))?;
        let open = s.open.contains(g.app);
        let (_, r) = Self::rows(s, &g, open).into_iter().find(|(n, _)| *n == id)?;
        let stack = self.card_rect(s, g.app, now);
        let dx = if open { s.nx.get(&id).map_or(0.0, |t| t.value(now)) } else { 0.0 };
        Some((Rectangle { x: stack.x + r.x + dx, y: stack.y + r.y, ..r }, g.app.to_string()))
    }

    /// The program whose folded stack of more than one `id` tops: its X is Clear All.
    fn folded_stack(&self, s: &State, id: u32) -> Option<String> {
        let g = self.groups().into_iter().find(|g| g.notices[0].id == id)?;
        (g.notices.len() > 1 && !s.open.contains(g.app)).then(|| g.app.to_string())
    }

    /// The card the pointer is on, which shows its X.
    fn pointed(&self, s: &State) -> Option<u32> {
        match &s.over {
            Over::Close(id) | Over::Row(id) | Over::Button(id, _) => Some(*id),
            Over::Group(app) if !s.open.contains(app) => self.groups().into_iter().find(|g| g.app == app).map(|g| g.notices[0].id),
            _ => None,
        }
    }

    /// The corner X's room for notice `id`'s card `card`: widened while it is Clear All.
    fn close_rect(s: &State, id: u32, card: Rectangle, now: Instant) -> Rectangle {
        let grow = if s.grow_for == Some(id) { s.grow.value(now) } else { 0.0 };
        popups::close_rect(card, grow, s.clear_all_w)
    }

    fn over(&self, s: &State, p: Point, now: Instant) -> Over {
        if Self::pin_rect().contains(p) {
            return Over::Pin;
        }
        if !self.notices().is_empty() && Self::clear_rect().contains(p) {
            return Over::Clear;
        }
        let list = Self::list_rect(s);
        // The corner X stands past its card's top left, over the list's edge.
        let room = Rectangle { x: list.x - CLOSE_OUT, y: list.y - CLOSE_OUT, width: list.width + CLOSE_OUT, height: list.height + CLOSE_OUT };
        if !room.contains(p) {
            return Over::Nothing;
        }
        for g in self.groups() {
            if s.gone_g.contains(g.app) {
                continue;
            }
            let stack = self.card_rect(s, g.app, now);
            let open = s.open.contains(g.app);
            let rows = Self::rows(s, &g, open);
            for (id, r) in &rows {
                let dx = if open { s.nx.get(id).map_or(0.0, |t| t.value(now)) } else { 0.0 };
                let card = Rectangle { x: stack.x + r.x + dx, y: stack.y + r.y, ..*r };
                // Its X only while the card's top shows (never over the title row).
                if card.y >= list.y && Self::close_rect(s, *id, card, now).contains(p) {
                    return Over::Close(*id);
                }
            }
            if !stack.contains(p) || !list.contains(p) {
                continue;
            }
            let local = Point::new(p.x - stack.x, p.y - stack.y);
            if open {
                if Self::show_less_rect(s).contains(local) {
                    return Over::ShowLess(g.app.into());
                }
                for (id, r) in rows {
                    let dx = s.nx.get(&id).map_or(0.0, |t| t.value(now));
                    let r = Rectangle { x: r.x + dx, ..r };
                    if !r.contains(local) {
                        continue;
                    }
                    let inner = Point::new(local.x - r.x, local.y - r.y);
                    if let Some(b) = s.words.get(&id).and_then(|w| w.buttons(gw()).iter().position(|b| b.contains(inner))) {
                        return Over::Button(id, b);
                    }
                    return Over::Row(id);
                }
            }
            return Over::Group(g.app.into());
        }
        Over::Nothing
    }

    /// A stack flies off the way it was dragged and its notices close after.
    fn leave_group(s: &mut State, app: &str, way: f32, now: Instant) {
        if s.gone_g.insert(app.into()) {
            s.gx.entry(app.into()).or_insert_with(|| Tween::new(0.0, motion::SPATIAL)).go_with(way * gw(), now, motion::SPATIAL_FAST);
        }
    }

    /// One notice flies off and closes after; a stack's last takes its stack with it
    /// (Windows' `NotifGroup`).
    fn leave_notice(&self, s: &mut State, id: u32, way: f32, now: Instant) {
        let Some(app) = self.notices().iter().find(|n| n.id == id).map(|n| n.app.as_str()) else { return };
        if self.notices().iter().filter(|n| n.app == app).count() == 1 {
            return Self::leave_group(s, app, way, now);
        }
        if s.gone_n.insert(id) {
            s.nx.entry(id).or_insert_with(|| Tween::new(0.0, motion::SPATIAL)).go_with(way * gw(), now, motion::SPATIAL_FAST);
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
            words: HashMap::new(),
            names: HashMap::new(),
            show_less_w: 0.0,
            clear_all_w: 0.0,
            grow: Tween::new(0.0, motion::EFFECTS),
            grow_for: None,
            scroll,
            bar: scroll::Bar::default(),
            full_h: 0.0,
            list_h: 0.0,
            over: Over::Nothing,
            press: None,
        }
    }

    fn size(&self, s: &mut State) -> Size {
        // Nothing read yet: its title row, and the spot and open stacks it keeps untouched.
        let Some(d) = self.data else { return Size::new(gw(), ROW) };
        let now = Instant::now();
        if s.show_less_w == 0.0 {
            s.show_less_w = ask::choice_width(SHOW_LESS);
            s.clear_all_w = popups::clear_all_w();
        }
        // Words measured once, again only when they change.
        let ids: HashSet<u32> = d.list.iter().map(|n| n.id).collect();
        s.words.retain(|id, _| ids.contains(id));
        s.nx.retain(|id, _| ids.contains(id));
        for n in &d.list {
            if s.words.get(&n.id).is_none_or(|w| w.stale(n)) {
                s.words.insert(n.id, Words::new(n, gw()));
            }
        }
        // The stacks: each glides to its place and height; a new one appears in place.
        let groups = self.groups();
        let apps: HashSet<&str> = groups.iter().map(|g| g.app).collect();
        for m in [&mut s.y, &mut s.h, &mut s.gx] {
            m.retain(|app, _| apps.contains(app.as_str()));
        }
        s.open.retain(|app| apps.contains(app.as_str()));
        s.names.retain(|app, _| apps.contains(app.as_str()));
        let mut y = 0.0;
        for g in &groups {
            if !s.names.contains_key(g.app) {
                let room = gw() - IN_X - s.show_less_w - style::SPACE_100;
                s.names.insert(g.app.into(), cut_in(g.app, HEADING, room, 1));
            }
            let h = Self::card_h(s, g, s.open.contains(g.app));
            if let (Some(ty), Some(th)) = (s.y.get_mut(g.app), s.h.get_mut(g.app)) {
                ty.go(y, now);
                th.go(h, now);
            } else {
                s.y.insert(g.app.into(), Tween::new(y, motion::SPATIAL));
                s.h.insert(g.app.into(), Tween::new(h, motion::SPATIAL));
            }
            y += h + APART;
        }
        s.full_h = (y - APART).max(0.0);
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

    /// The title row and the stacks, cut to `clip` (the menu card's shown part).
    fn draw_in(&self, s: &State, renderer: &mut Renderer, c: Rectangle, clip: Rectangle, alpha: f32, now: Instant) {
        let Some(d) = self.data else { return };
        let col = &self.colours;
        let p = &d.pictures;
        let at = |r: Rectangle| Rectangle { x: (c.x + r.x).round(), y: (c.y + r.y).round(), width: r.width.round(), height: r.height.round() };

        // Caelestia's title: the count, then "notifications", in Apple's Headline (the
        // Quick toggles title's size before, Malthaiel's call 2026-11-04), its ink in line
        // with the cards' insides.
        let title = match d.list.len() {
            0 => "Notifications".to_string(),
            1 => "1 notification".to_string(),
            n => format!("{n} notifications"),
        };
        let row = at(Rectangle { x: 0.0, y: 0.0, width: gw(), height: ROW });
        say(renderer, words::styled(&title, HEADING, f32::INFINITY, false), Point::new(row.x + IN_X, row.center_y()), col.secondary_label().scale_alpha(alpha), row, clip);

        let list = at(Self::list_rect(s));
        if d.list.is_empty() {
            // Caelestia's empty list: its dino and "All up to date!" (`mp_ui::empty`, every
            // empty spot's look since Material Look step 12).
            mp_ui::empty::draw(renderer, list, &p.dino, UP_TO_DATE, col.outline, alpha, clip);
        } else {
            if let Some(shown) = list.intersection(&clip) {
                renderer.with_layer(shown, |renderer| {
                    for g in self.groups() {
                        self.draw_stack(s, renderer, &g, at(self.card_rect(s, g.app, now)), shown, alpha, now);
                    }
                    s.bar.draw(renderer, list, s.full_h, s.scroll.value(now).y, alpha, col, now);
                });
            }
            // The pointed card's corner X, past its card's top left and the list's edge;
            // only while the card's top shows in the list.
            if let Some(id) = self.pointed(s)
                && let Some((card, app)) = self.notice_rect(s, id, now)
            {
                let card = at(card);
                let b = Self::close_rect(s, id, card, now);
                let by = (1.0 - s.gx.get(&app).map_or(0.0, |t| t.value(now)).abs() / gw()).clamp(0.0, 1.0);
                let room = Rectangle { x: b.x - 2.0, y: b.y - 2.0, width: b.width + 4.0, height: b.height + 4.0 };
                if card.y >= list.y
                    && b.y + b.height <= list.y + list.height
                    && let Some(room) = room.intersection(&clip)
                {
                    let grow = if s.grow_for == Some(id) { s.grow.value(now) } else { 0.0 };
                    renderer.with_layer(room, |renderer| popups::draw_close(renderer, card, grow, s.clear_all_w, col, self.cards, alpha * by, room));
                }
            }
            toolbar::paint(renderer, at(Self::clear_rect()), &p.clear, s.over == Over::Clear, false, alpha, clip, col);
        }
        // The pin: lit while pinned (Apple's toolbar button that stays on).
        toolbar::paint(renderer, at(Self::pin_rect()), &p.pin, s.over == Over::Pin, self.pinned, alpha, clip, col);
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        let any = |m: &HashMap<String, Tween>| m.values().any(|t| t.moving(now));
        s.press.is_some()
            || !s.gone_g.is_empty()
            || !s.gone_n.is_empty()
            || !s.clearing.is_empty()
            || s.scroll.moving(now)
            || s.bar.moving(now)
            || s.grow.moving(now)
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
        // Clear all: each stack's turn; then the ones done flying off are closed.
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
        // Apple's Clear All: the pointer on a folded stack's top X widens it.
        match &s.over {
            Over::Close(id) if self.folded_stack(s, *id).is_some() => {
                if s.grow_for != Some(*id) {
                    s.grow = Tween::new(0.0, motion::EFFECTS);
                    s.grow_for = Some(*id);
                }
                s.grow.go(1.0, now);
            }
            _ => s.grow.go(0.0, now),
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
                // Only a stack's drag spreads or folds it (Caelestia's `NotifGroupList`:
                // a spread card's drag only moves it).
                let can = matches!(press.held, Held::Group(_));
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
                    Over::ShowLess(app) => toggle(s, app),
                    Over::Close(id) => match self.folded_stack(s, id) {
                        Some(app) => Self::leave_group(s, &app, 1.0, now),
                        None => self.leave_notice(s, id, 1.0, now),
                    },
                    Over::Button(id, b) => {
                        if let Some(key) = self.notices().iter().find(|n| n.id == id).and_then(|n| n.actions.get(b)).map(|a| a.0.clone()) {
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
                // Let go where it was pressed: a click, which spreads a folded stack (Apple's).
                let click = at.is_some_and(|p| (p.x - press.from.x).abs() < drag::SLIP && (p.y - press.from.y).abs() < drag::SLIP);
                match press.held {
                    Held::Group(app) => {
                        if click && !s.open.contains(&app) {
                            s.open.insert(app.clone());
                        }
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
                        if x.abs() < CLEAR * gw() {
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
                    Over::Group(app) | Over::ShowLess(app) => Some(app),
                    Over::Row(id) | Over::Button(id, _) | Over::Close(id) => self.app_of(id),
                    _ => None,
                };
                let Some(app) = app else { return Reply::None };
                toggle(s, app);
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                match s.over.clone() {
                    Over::Group(app) | Over::ShowLess(app) => Self::leave_group(s, &app, 1.0, now),
                    Over::Row(id) | Over::Button(id, _) | Over::Close(id) => self.leave_notice(s, id, 1.0, now),
                    _ => return Reply::None,
                }
                Reply::Used
            }
            _ => Reply::None,
        }
    }

    /// One program's stack at `stack` (on the screen), cut to its gliding height and the
    /// list's `shown` part.
    #[allow(clippy::too_many_arguments)]
    fn draw_stack(&self, s: &State, renderer: &mut Renderer, g: &Group, stack: Rectangle, shown: Rectangle, alpha: f32, now: Instant) {
        let Some(room) = stack.intersection(&shown) else { return };
        let Some(d) = self.data else { return };
        let col = &self.colours;
        // Flying off: it fades as it goes.
        let by = (1.0 - s.gx.get(g.app).map_or(0.0, |t| t.value(now)).abs() / gw()).clamp(0.0, 1.0);
        let faces = d.faces.get(g.app).map_or((None, None), |(f, b)| (f.as_ref(), b.as_ref()));
        let open = s.open.contains(g.app);
        let rows = Self::rows(s, g, open);
        renderer.with_layer(room, |renderer| {
            if open {
                // The top line: the program's name, Show Less at the right.
                if let Some(name) = s.names.get(g.app) {
                    let to = Point::new(stack.x + IN_X, stack.y + HEAD / 2.0);
                    say(renderer, words::styled(name, HEADING, f32::INFINITY, false), to, col.secondary_label().scale_alpha(alpha * by), stack, room);
                }
                let b = Self::show_less_rect(s);
                let b = Rectangle { x: stack.x + b.x, y: stack.y + b.y, ..b };
                ask::paint_choice(renderer, b, SHOW_LESS, ask::Kind::Tonal, alpha * by, room, col);
            } else if let Some((_, top)) = rows.first() {
                // The cards under its top: each a strip of a box narrower than the one over
                // it, its top hidden under that one (the boxes are see-through).
                for i in 1..=g.peeks() {
                    let i = i as f32;
                    let from = stack.y + top.height + (i - 1.0) * PEEK;
                    let card = Rectangle { x: stack.x + i * PEEK_IN, y: from - SECTION_CORNER, width: stack.width - 2.0 * i * PEEK_IN, height: PEEK + SECTION_CORNER };
                    if let Some(cut) = (Rectangle { y: from, height: PEEK, ..card }).intersection(&room) {
                        renderer.with_layer(cut, |renderer| {
                            let (q, face) = mp_ui::card::quad(card, alpha * by, col);
                            renderer.fill_quad(q, face);
                        });
                    }
                }
            }
            for (id, r) in rows {
                let (Some(n), Some(w)) = (g.notices.iter().find(|n| n.id == id), s.words.get(&id)) else { continue };
                let dx = if open { s.nx.get(&id).map_or(0.0, |t| t.value(now)) } else { 0.0 };
                let row_by = (1.0 - dx.abs() / gw()).clamp(0.0, 1.0);
                let b = Rectangle { x: (stack.x + r.x + dx).round(), y: (stack.y + r.y).round(), width: r.width, height: r.height.round() };
                popups::draw_notice(renderer, b, n, w, if open { 1.0 } else { 0.0 }, faces, col, self.cards, alpha * by * row_by, room);
            }
        });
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
        assert!(list_h(true, 0.0, tall) > gw());
    }
}
