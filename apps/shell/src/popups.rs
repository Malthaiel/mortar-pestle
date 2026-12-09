//! The notices' pop-ups (M&P Shell plan, step 2): Caelestia's
//! `modules/notifications/Content.qml` + `Notification.qml` (@bcbb5d5) in the top-right
//! corner, grown out of the bar and the frame's right side on the bar menu's sheet
//! (`popout.rs`, Caelestia Menus step 4; a card of their own sliding in from behind the
//! right edge before). Caelestia's card motion (his pick 2026-11-03); the cards spaced as
//! the side panel's boxes (his even-gap rule): as wide as its insides, 12 apart.
//!
//! Newest on top; a new card slides in from the right as the rest glide down, a
//! leaving one flies out sideways as the rest close up. A card is Apple's notice
//! (`System/Notification`, Apple Look step 8, his picks 2026-12-09; the bell's list draws
//! each notice on it too, `draw_notice`): the picture (the sender's, the program's as a
//! badge on it, or the program's alone), the title, the time at the top right, at most
//! two lines of the body; opened, the whole title and body and the sender's buttons.
//! Caelestia's hands: the pointer on a card holds its time and shows Apple's corner X
//! (its Mac guide: "Clear a single notification: click X"); dragged sideways past 30% it
//! leaves the corner (it stays in the list); dragged 20 px down it opens, up it shuts; a
//! middle click or the X closes it. Caelestia's arrow that opened it went with Apple's
//! banner (his pick 2026-12-09), and with it the program's name over the opened words.

use iced::advanced::image::{self as img, Renderer as _};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::time::Instant;
use iced::widget::image;
use iced::{Color, Event, Point, Rectangle, Renderer, Size, border, mouse};
use mp_ui::ask;
use mp_ui::colours::apple as grey;
use mp_ui::style::{Role, apple};

use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::notices::{self, Notice};
use crate::side::inside;
use crate::{icon, style};
use mp_ui::pic;
use mp_ui::words::{self, cut_in, tall_in, width_in};

/// The box's width: Caelestia's `sizes.notifs.width` (= its sidebar's, and Windows'
/// `--side-w`); off the rulebook, built to show him. A card is the side panel's insides
/// wide (`side::inside`).
pub const WIDTH: f32 = 430.0;
/// Between cards, the side panel's boxes' (Caelestia's `spacing.medium` too).
const SPACE: f32 = mp_ui::style::SECTION_GAP;
const PICTURE: f32 = notices::PICTURE as f32;
/// The program's badge on the sender's picture (Caelestia `sizes.notifs.badge` 20).
const BADGE: f32 = style::ICON as f32;
/// Caelestia `notifs.clearThreshold` and `expandThreshold`.
const CLEAR: f32 = 0.3;
const EXPAND: f32 = 20.0;

/// Apple's notice card (the Apple Sheet's `System/Notification/Default`): its face the
/// boxes' (`mp_ui::card::quad`, his pick over Apple's own vibrant card), as wide as its
/// room; inside, the kit's numbers: the Content group `IN_X` / `IN_Y` in, at least
/// `CONTENT` tall, the picture (`notices::PICTURE`, the kit's App Icon 40) centred down
/// it, `BOTTOM` under it (75 - 13 - 50); the words (Title + Description) from `TEXT_X`
/// (10 + 48) to `TEXT_END` short of the card's right (346 - 313), the time `TIME_END`
/// short of it (346 - 332), its line's top at `TIME_Y`.
pub(crate) const IN_X: f32 = 10.0;
const IN_Y: f32 = 13.0;
const CONTENT: f32 = 50.0;
const BOTTOM: f32 = 12.0;
const TEXT_X: f32 = 58.0;
const TEXT_END: f32 = 33.0;
const TIME_END: f32 = 14.0;
const TIME_Y: f32 = 12.0;
/// The Description's top 17.5 under the Title's, whose line is 16: 1.5, whole (CLAUDE.md
/// Gotchas: whole gaps, so 16 + 2 + 32 fills `CONTENT`).
const BODY_GAP: f32 = 2.0;
/// Shut, the body's lines (the kit's Description: 32, two of 16).
const BODY_LINES: usize = 2;
/// The kit's words: the title SF Pro Bold 13 / 16 (Headline), the body Regular 13 / 16
/// (Body), the time Regular 11 / 14 (Subheadline) in the tertiary grey.
const TITLE: Role = apple::HEADLINE;
const BODY: Role = apple::BODY;
const TIME: Role = apple::SUBHEADLINE;
/// Between the title and the time, over the sender's buttons and between them (ours: the
/// kit has neither).
const GAP: f32 = style::SPACE_100;
/// The corner X (his OK 2026-12-09; Apple's Mac guide, not in the kit, so its sizes are
/// ours for him to look at): a `CLOSE` circle on Apple's lifted plain face
/// (`mp_ui::switch::lifted`, the push button's), `CLOSE_OUT` past the card's top left;
/// on a stack's top card it widens to "Clear All" (`CLEAR_ALL`, the bell's list).
const CLOSE: f32 = 18.0;
pub(crate) const CLOSE_OUT: f32 = 5.0;
const CLEAR_ALL: &str = "Clear All";

/// The cards' own pictures, drawn on start and on a recolour.
pub struct Pictures {
    /// The corner X's.
    pub(crate) x: image::Handle,
    bell: image::Handle,
    /// The bell on a critical notice's `warn` circle.
    bell_on_error: image::Handle,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let bell = pic!("bx-bell");
        Self { x: icon::svg(pic!("bx-x"), style::ICON_SM, c.secondary_label()), bell: icon::svg(bell, style::ICON, c.on_surface), bell_on_error: icon::svg(bell, style::ICON, c.surface_container) }
    }
}

pub struct Popups<'a> {
    /// The ones popping up, newest first (`notices::popups`).
    pub cards: &'a [Notice],
    pub colours: Colours,
    pub pictures: &'a Pictures,
}

/// A square `side` big in the middle of `b`, in whole pixels.
pub(crate) fn centred(b: Rectangle, side: f32) -> Rectangle {
    Rectangle { x: b.x + ((b.width - side) / 2.0).round(), y: b.y + ((b.height - side) / 2.0).round(), width: side, height: side }
}

/// A card's height round its words `text` tall.
fn card_h(text: f32) -> f32 {
    IN_Y + CONTENT.max(text) + BOTTOM
}

/// The body's share of the words' height, under the title.
fn under_title(body: f32) -> f32 {
    if body > 0.0 { BODY_GAP + body } else { 0.0 }
}

/// The sender's buttons, a row from `x` with its top at `y`, each as wide as its words
/// (`widths`), `GAP` apart; past `room` they share it.
pub(crate) fn buttons(x: f32, y: f32, room: f32, widths: &[f32]) -> Vec<Rectangle> {
    let n = widths.len() as f32;
    let whole: f32 = widths.iter().sum::<f32>() + (n - 1.0).max(0.0) * GAP;
    let each = ((room - (n - 1.0).max(0.0) * GAP) / n.max(1.0)).floor();
    let mut at = x;
    widths
        .iter()
        .map(|&w| {
            let w = if whole > room { each } else { w };
            let b = Rectangle { x: at, y, width: w, height: ask::PUSH };
            at += w + GAP;
            b
        })
        .collect()
}

/// A notice's words on a card `w` wide, measured once: again only when they change (and
/// the age, whose width the title shares).
pub(crate) struct Words {
    key: (String, String, String),
    age: String,
    age_w: f32,
    /// Shut: the title on one line beside the time, the body in at most `BODY_LINES`.
    title: String,
    body: String,
    body_h: f32,
    /// Whole: both wrapped.
    title_h: f32,
    whole_body_h: f32,
    /// The sender's buttons' widths.
    widths: Vec<f32>,
}

impl Words {
    pub(crate) fn new(n: &Notice, w: f32) -> Self {
        let age = notices::age(n.at);
        let age_w = width_in(&age, TIME.size, TIME.font()).ceil();
        let title_w = w - TEXT_X - TIME_END - age_w - GAP;
        let body_w = w - TEXT_X - TEXT_END;
        let body = cut_in(&n.body, BODY, body_w, BODY_LINES);
        Self {
            title: cut_in(&n.summary, TITLE, title_w, 1),
            body_h: tall_in(&body, BODY, body_w),
            body,
            title_h: tall_in(&n.summary, TITLE, title_w).max(TITLE.line),
            whole_body_h: tall_in(&n.body, BODY, body_w),
            widths: n.actions.iter().map(|(_, label)| ask::choice_width(label)).collect(),
            key: (n.summary.clone(), n.body.clone(), age.clone()),
            age,
            age_w,
        }
    }

    pub(crate) fn stale(&self, n: &Notice) -> bool {
        (&self.key.0, &self.key.1) != (&n.summary, &n.body) || self.key.2 != notices::age(n.at)
    }

    /// The card's height shut.
    pub(crate) fn shut_h(&self) -> f32 {
        card_h(TITLE.line + under_title(self.body_h))
    }

    /// The card's height whole: the words and the sender's buttons.
    pub(crate) fn whole_h(&self) -> f32 {
        let buttons = if self.widths.is_empty() { 0.0 } else { GAP + ask::PUSH };
        card_h(self.title_h + under_title(self.whole_body_h) + buttons)
    }

    /// The sender's buttons from the top left of a whole card `w` wide.
    pub(crate) fn buttons(&self, w: f32) -> Vec<Rectangle> {
        buttons(TEXT_X, IN_Y + self.title_h + under_title(self.whole_body_h) + GAP, w - TEXT_X - TEXT_END, &self.widths)
    }
}

/// Notice `n` on its card `at` (on the screen), shut (`whole` 0) to whole (1), the two
/// sets of words crossfading; its pictures `faces` (`picture`). Both the pop-ups and the
/// bell's list.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_notice(renderer: &mut Renderer, at: Rectangle, n: &Notice, w: &Words, whole: f32, faces: (Option<&image::Handle>, Option<&image::Handle>), c: &Colours, p: &Pictures, alpha: f32, clip: Rectangle) {
    let (card, face) = mp_ui::card::quad(at, alpha, c);
    renderer.fill_quad(card, face);
    let spot = Rectangle { x: at.x + IN_X, y: at.y + IN_Y + ((CONTENT - PICTURE) / 2.0).round(), width: PICTURE, height: PICTURE };
    picture(renderer, spot, faces, n.critical, c, p, alpha, clip);

    let ink = |strength: f32, by: f32| c.grey(strength).scale_alpha(alpha * by);
    let say = |renderer: &mut Renderer, words: text::Text<&str>, to: Point, colour: Color| say(renderer, words, to, colour, at, clip);
    let x = at.x + TEXT_X;
    let title_mid = at.y + IN_Y + TITLE.line / 2.0;
    say(renderer, words::styled(&w.age, TIME, f32::INFINITY, false), Point::new(at.x + at.width - TIME_END - w.age_w, at.y + TIME_Y + TIME.line / 2.0), ink(grey::TERTIARY_LABEL, 1.0));
    if whole < 1.0 {
        let by = 1.0 - whole;
        say(renderer, words::styled(&w.title, TITLE, f32::INFINITY, false), Point::new(x, title_mid), ink(grey::LABEL, by));
        let body_w = at.width - TEXT_X - TEXT_END;
        say(renderer, words::styled(&w.body, BODY, body_w, true), Point::new(x, at.y + IN_Y + TITLE.line + BODY_GAP), ink(grey::LABEL, by));
    }
    if whole > 0.0 {
        let title_w = at.width - TEXT_X - TIME_END - w.age_w - GAP;
        say(renderer, words::styled(&n.summary, TITLE, title_w, true), Point::new(x, at.y + IN_Y), ink(grey::LABEL, whole));
        let body_w = at.width - TEXT_X - TEXT_END;
        say(renderer, words::styled(&n.body, BODY, body_w, true), Point::new(x, at.y + IN_Y + w.title_h + BODY_GAP), ink(grey::LABEL, whole));
        for (b, (_, label)) in w.buttons(at.width).into_iter().zip(&n.actions) {
            let b = Rectangle { x: at.x + b.x, y: at.y + b.y, ..b };
            ask::paint_choice(renderer, b, label, ask::Kind::Tonal, alpha * whole, clip, c);
        }
    }
}

/// The corner X over card `at`: its circle, or widened by `grow` (0..1) to `wide`, the
/// stack's Clear All pill.
pub(crate) fn close_rect(at: Rectangle, grow: f32, wide: f32) -> Rectangle {
    Rectangle { x: at.x - CLOSE_OUT, y: at.y - CLOSE_OUT, width: (CLOSE + (wide - CLOSE) * grow).round(), height: CLOSE }
}

/// The Clear All pill's width: its words in the time's size, a push button's room each side.
pub(crate) fn clear_all_w() -> f32 {
    (width_in(CLEAR_ALL, TIME.size, TIME.font()) + 2.0 * ask::PUSH_IN).ceil().max(CLOSE)
}

/// The corner X over card `at` (on the screen), `grow` its Clear All share.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_close(renderer: &mut Renderer, at: Rectangle, grow: f32, wide: f32, c: &Colours, p: &Pictures, alpha: f32, clip: Rectangle) {
    let b = close_rect(at, grow, wide);
    mp_ui::switch::lifted(renderer, b, CLOSE / 2.0, c.surface_bright, alpha);
    if grow < 1.0 {
        let spot = centred(Rectangle { width: CLOSE, ..b }, style::ICON_SM as f32);
        renderer.draw_image(img::Image { opacity: alpha * (1.0 - grow), ..img::Image::new(p.x.clone()) }, spot, clip);
    }
    if grow > 0.0 {
        let w = width_in(CLEAR_ALL, TIME.size, TIME.font());
        let to = Point::new((b.x + (b.width - w) / 2.0).round(), b.center_y());
        say(renderer, words::styled(CLEAR_ALL, TIME, f32::INFINITY, false), to, c.grey(grey::LABEL).scale_alpha(alpha * grow), b, clip);
    }
}

struct Card {
    n: Notice,
    words: Words,
    x: Tween,
    y: Tween,
    h: Tween,
    open: bool,
    leaving: bool,
    fresh: bool,
}

impl Card {
    fn target_h(&self) -> f32 {
        if self.open { self.words.whole_h() } else { self.words.shut_h() }
    }

    /// 0 shut .. 1 open, by its height now: what fades in and out with it.
    fn opened(&self, now: Instant) -> f32 {
        let (shut, open) = (self.words.shut_h(), self.words.whole_h());
        if open <= shut {
            return if self.open { 1.0 } else { 0.0 };
        }
        ((self.h.value(now) - shut) / (open - shut)).clamp(0.0, 1.0)
    }

    /// Off sideways, the way it was dragged (Caelestia's `removeAnim`).
    fn leave(&mut self, now: Instant) {
        if !self.leaving {
            self.leaving = true;
            let way = if self.x.value(now) >= 0.0 { 1.0 } else { -1.0 };
            self.x.go_with(way * 2.0 * inside(), now, motion::SPATIAL_FAST);
        }
    }

    fn rect(&self, now: Instant) -> Rectangle {
        Rectangle { x: self.x.value(now), y: self.y.value(now), width: inside(), height: self.h.value(now) }
    }
}

/// What the pointer is on.
#[derive(Clone, Copy, PartialEq)]
enum Over {
    Nothing,
    Close(u32),
    Button(u32, usize),
}

struct Press {
    id: u32,
    from: Point,
    x: f32,
}

pub struct State {
    cards: Vec<Card>,
    hovered: Option<u32>,
    over: Over,
    press: Option<Press>,
}

fn grow(r: Rectangle, by: f32) -> Rectangle {
    Rectangle { x: r.x - by, y: r.y - by, width: r.width + 2.0 * by, height: r.height + 2.0 * by }
}

impl Popups<'_> {
    /// The cards matched to the notices: new ones slide in, gone ones fly out where
    /// they were; the rest glide to their places. Returns the cards' whole height.
    fn reconcile(&self, s: &mut State, now: Instant) -> f32 {
        let mut kept: Vec<Option<Card>> = std::mem::take(&mut s.cards).into_iter().map(Some).collect();
        let mut cards = Vec::with_capacity(self.cards.len());
        for n in self.cards {
            let found = kept.iter_mut().find(|c| c.as_ref().is_some_and(|c| c.n.id == n.id && !c.leaving)).and_then(Option::take);
            let mut card = found.unwrap_or_else(|| {
                let mut x = Tween::new(inside(), motion::SPATIAL);
                x.go(0.0, now);
                Card { words: Words::new(n, inside()), n: n.clone(), x, y: Tween::new(0.0, motion::SPATIAL), h: Tween::new(0.0, motion::SPATIAL), open: false, leaving: false, fresh: true }
            });
            if card.words.stale(n) {
                card.words = Words::new(n, inside());
            }
            card.n = n.clone();
            cards.push(card);
        }
        for (i, card) in kept.into_iter().enumerate() {
            let Some(mut card) = card else { continue };
            card.leave(now);
            if card.x.moving(now) {
                cards.insert(i.min(cards.len()), card);
            }
        }
        let mut y = 0.0;
        for c in cards.iter_mut().filter(|c| !c.leaving) {
            let h = c.target_h();
            if c.fresh {
                c.y.set(y);
                c.h.set(h);
                c.fresh = false;
            } else {
                c.y.go(y, now);
                c.h.go(h, now);
            }
            y += h + SPACE;
        }
        s.cards = cards;
        (y - SPACE).max(0.0)
    }

    /// The card under `p`: on it, or on its corner X.
    fn card_at(s: &State, p: Point, now: Instant) -> Option<usize> {
        s.cards.iter().position(|c| !c.leaving && (c.rect(now).contains(p) || close_rect(c.rect(now), 0.0, CLOSE).contains(p)))
    }

    fn over(s: &State, p: Point, now: Instant) -> Over {
        let Some(i) = Self::card_at(s, p, now) else { return Over::Nothing };
        let c = &s.cards[i];
        let at = c.rect(now);
        if close_rect(at, 0.0, CLOSE).contains(p) {
            return Over::Close(c.n.id);
        }
        let local = Point::new(p.x - at.x, p.y - at.y);
        if c.open
            && c.opened(now) > 0.5
            && let Some(b) = c.words.buttons(inside()).iter().position(|b| b.contains(local))
        {
            return Over::Button(c.n.id, b);
        }
        Over::Nothing
    }
}

impl Body for Popups<'_> {
    type State = State;

    fn state(&self) -> State {
        State { cards: Vec::new(), hovered: None, over: Over::Nothing, press: None }
    }

    fn size(&self, s: &mut State) -> Size {
        Size::new(inside(), self.reconcile(s, Instant::now()))
    }

    fn update(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        // A card whose time ran out leaves (its time is held while the pointer is on it).
        for c in s.cards.iter_mut().filter(|c| !c.leaving) {
            if c.n.until.is_some_and(|u| now >= u) {
                notices::popdown(c.n.id);
                c.leave(now);
            }
        }
        let held = s.press.as_ref().map(|p| p.id);
        if held.is_none() {
            let hovered = at.and_then(|p| Self::card_at(s, p, now)).map(|i| s.cards[i].n.id);
            if hovered != s.hovered {
                if let Some(old) = s.hovered {
                    notices::hold(old, false);
                }
                if let Some(new) = hovered {
                    notices::hold(new, true);
                }
                s.hovered = hovered;
            }
        }
        s.over = at.map_or(Over::Nothing, |p| Self::over(s, p, now));
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let (Some(press), Some(p)) = (&s.press, at) {
                    let (id, from, x) = (press.id, press.from, press.x);
                    if let Some(c) = s.cards.iter_mut().find(|c| c.n.id == id && !c.leaving) {
                        c.x.set(x + p.x - from.x);
                        let dy = p.y - from.y;
                        if dy.abs() > EXPAND && c.open != (dy > 0.0) {
                            // Its new height reaches the box on the next layout (`Reply::Used`).
                            c.open = dy > 0.0;
                            return Reply::Used;
                        }
                    }
                }
                Reply::None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(id) = s.hovered else { return Reply::None };
                match s.over {
                    Over::Close(id) => {
                        notices::dismiss(id);
                        if let Some(c) = s.cards.iter_mut().find(|c| c.n.id == id) {
                            c.leave(now);
                        }
                    }
                    Over::Button(id, b) => {
                        let key = s.cards.iter().find(|c| c.n.id == id).and_then(|c| c.n.actions.get(b)).map(|a| a.0.clone());
                        if let Some(key) = key {
                            notices::invoke(id, key);
                        }
                    }
                    Over::Nothing => {
                        let x = s.cards.iter().find(|c| c.n.id == id).map_or(0.0, |c| c.x.value(now));
                        s.press = at.map(|from| Press { id, from, x });
                    }
                }
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                let Some(id) = s.hovered else { return Reply::None };
                notices::dismiss(id);
                if let Some(c) = s.cards.iter_mut().find(|c| c.n.id == id) {
                    c.leave(now);
                }
                s.hovered = None;
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let Some(press) = s.press.take() else { return Reply::None };
                if let Some(c) = s.cards.iter_mut().find(|c| c.n.id == press.id && !c.leaving) {
                    if c.x.value(now).abs() < CLEAR * inside() {
                        c.x.go(0.0, now);
                    } else {
                        notices::popdown(c.n.id);
                        c.leave(now);
                    }
                }
                // Let go off the card: its time starts again (Caelestia's `onReleased`).
                let still = at.and_then(|p| Self::card_at(s, p, now)).map(|i| s.cards[i].n.id);
                if still != Some(press.id) {
                    notices::hold(press.id, false);
                    s.hovered = None;
                }
                Reply::Used
            }
            _ => Reply::None,
        }
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, content: Rectangle, alpha: f32, now: Instant) {
        self.draw_in(s, renderer, content, grow(content, style::MENU_PAD), alpha, now);
    }

    fn draw_in(&self, s: &State, renderer: &mut Renderer, content: Rectangle, clip: Rectangle, alpha: f32, now: Instant) {
        let c = &self.colours;
        let p = self.pictures;
        for card in &s.cards {
            let r = card.rect(now);
            let at = Rectangle { x: (content.x + r.x).round(), y: (content.y + r.y).round(), width: inside(), height: r.height.round() };
            let Some(cut) = at.intersection(&clip) else { continue };
            let n = &card.n;
            renderer.with_layer(cut, |renderer| {
                draw_notice(renderer, at, n, &card.words, card.opened(now), (n.face.as_ref(), n.badge.as_ref()), c, p, alpha, cut);
            });
            // The pointer on it: Apple's corner X, past the card's edge.
            if s.hovered == Some(n.id)
                && !card.leaving
                && let Some(room) = grow(at, CLOSE_OUT).intersection(&clip)
            {
                renderer.with_layer(room, |renderer| draw_close(renderer, at, 0.0, CLOSE, c, p, alpha, room));
            }
        }
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.press.is_some() || s.cards.iter().any(|c| c.x.moving(now) || c.y.moving(now) || c.h.moving(now))
    }

    fn clickable(&self, s: &State) -> bool {
        s.over != Over::Nothing
    }

    fn busy(&self, s: &State) -> bool {
        s.press.is_some()
    }

    fn wake(&self, s: &State, _now: Instant) -> Option<Instant> {
        s.cards.iter().filter(|c| !c.leaving).filter_map(|c| c.n.until).min()
    }
}

/// A notice's picture in its `PICTURE` square: the sender's with the program's badge,
/// else the program's alone on a circle, else a bell on one; critical = a `warn`
/// circle. Shared with the side panel's groups.
#[allow(clippy::too_many_arguments)]
pub(crate) fn picture(renderer: &mut Renderer, spot: Rectangle, (face, badge): (Option<&image::Handle>, Option<&image::Handle>), critical: bool, c: &Colours, p: &Pictures, alpha: f32, clip: Rectangle) {
    let quad = |b: Rectangle, radius: f32| renderer::Quad { bounds: b, border: border::rounded(radius), ..Default::default() };
    let circle = Color { a: alpha, ..if critical { c.error } else { c.secondary_container } };
    let draw = |renderer: &mut Renderer, h: &image::Handle, b: Rectangle| {
        renderer.draw_image(img::Image { opacity: alpha, ..img::Image::new(h.clone()) }, b, clip);
    };
    match (face, badge) {
        (Some(face), badge) => {
            draw(renderer, face, spot);
            if let Some(badge) = badge {
                let b = Rectangle { x: spot.x + PICTURE - BADGE, y: spot.y + PICTURE - BADGE, width: BADGE, height: BADGE };
                renderer.fill_quad(quad(b, BADGE / 2.0), circle);
                draw(renderer, badge, centred(b, notices::BADGE_ICON as f32));
            }
        }
        (None, Some(alone)) => {
            renderer.fill_quad(quad(spot, PICTURE / 2.0), circle);
            draw(renderer, alone, centred(spot, notices::ALONE_ICON as f32));
        }
        (None, None) => {
            renderer.fill_quad(quad(spot, PICTURE / 2.0), circle);
            draw(renderer, if critical { &p.bell_on_error } else { &p.bell }, centred(spot, style::ICON as f32));
        }
    }
}

/// A text drawn in a finite box, as every other text in the shell (an endless one drew
/// only each run's first letter, photographed 2026-11-03), its reach told as well past
/// `near` (the card it sits on): iced_tiny_skia masks a text to the layer only when the
/// bounds it is given aren't inside it, so the card's own cut let an opening card's
/// words spill under the box (his catch 2026-11-03).
pub(crate) fn say(renderer: &mut Renderer, words: text::Text<&str>, to: Point, colour: Color, near: Rectangle, clip: Rectangle) {
    let text::Text { content, bounds, size, line_height, font, align_x, align_y, shaping, wrapping } = words;
    // One line: its own line's height (an Apple style's whole line, or `LINE_TIGHT`'s).
    let tall = if wrapping == text::Wrapping::None { line_height.to_absolute(size).0 } else { clip.height };
    let bounds = Size::new(bounds.width.min(near.width), bounds.height.min(tall));
    let words = text::Text { content: content.to_string(), bounds, size, line_height, font, align_x, align_y, shaping, wrapping };
    let reach = Rectangle { x: near.x - near.width, y: near.y - near.width, width: 3.0 * near.width, height: 4096.0 };
    renderer.fill_text(words, to, colour, reach);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centred_on_whole_pixels() {
        let b = Rectangle { x: 10.0, y: 20.0, width: 25.0, height: 24.0 };
        assert_eq!(centred(b, 16.0), Rectangle { x: 15.0, y: 24.0, width: 16.0, height: 16.0 });
    }

    #[test]
    fn button_rows() {
        let h = ask::PUSH;
        // Room enough: each as wide as its words, `GAP` apart.
        assert_eq!(buttons(10.0, 5.0, 300.0, &[60.0, 80.0]), [Rectangle { x: 10.0, y: 5.0, width: 60.0, height: h }, Rectangle { x: 10.0 + 60.0 + GAP, y: 5.0, width: 80.0, height: h }]);
        // Too wide: they share the room.
        let each = ((100.0 - GAP) / 2.0).floor();
        assert_eq!(buttons(0.0, 0.0, 100.0, &[90.0, 90.0]), [Rectangle { x: 0.0, y: 0.0, width: each, height: h }, Rectangle { x: each + GAP, y: 0.0, width: each, height: h }]);
    }

    #[test]
    fn the_card_is_apples_with_two_lines() {
        // The kit's card is 75 tall: 13 + the 50 content + 12, which a title and two body
        // lines fill exactly.
        assert_eq!(card_h(0.0), 75.0);
        assert_eq!(TITLE.line + under_title(BODY_LINES as f32 * BODY.line), CONTENT);
    }
}
