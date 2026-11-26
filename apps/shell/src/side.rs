//! The right side panel (M&P Shell plan, step 6): Caelestia's utilities' switches card
//! (`modules/utilities/cards/Toggles.qml`, @bcbb5d5), as Windows' `SidePanel.jsx` and
//! `QuickToggles.jsx`: the recorder over the switches, from the right edge's zone or the
//! bottom edge's right end. Caelestia's hands, every size from the rulebook (Malthaiel's
//! picks 2026-11-03). Since Caelestia Menus step 3 (his picks 2026-11-21) Caelestia's
//! sidebar: it grows out of the frame's right side on the bar menu's sheet (`popout.rs`),
//! the frame's colour, its boxes `ground` on it as the music box's sections (16 from its
//! edge, 12 apart, corners 12: `drawer::PAD`, `mp_ui::style::SECTION_GAP`,
//! `mp_ui::style::SECTION_CORNER`), as tall as the room it is in (`Body::fit`).
//!
//! The notices list over the recorder went to the bell's bar menu (`notices_list.rs`,
//! Right Panel Split step 1, his pick 2026-11-26); its room above the recorder stays
//! empty till step 2 makes the recorder and switches a box of their own from the corner.
//! The screen recorder (`recorder.rs`, Caelestia's `Record.qml`, back by his ask
//! 2026-11-05: Caelestia's order, keep awake left out): its height glides as its list
//! opens or a recording starts.
//! Quick toggles, no title (his call 2026-11-04): a centred strip pill (`Pill`): dark /
//! light (`mp-theme toggle`) and do not disturb, each picture showing what is on now. The
//! replay and camera pills and their pop-ups went 2026-11-26 (his ask): saving a clip and
//! the replay's settings are the recorder box's.

use iced::advanced::image::{self as img, Renderer as _};
use iced::advanced::{Renderer as _, renderer};
use iced::time::Instant;
use iced::widget::image;
use iced::{Color, Event, Point, Rectangle, Renderer, Size, Vector, border, mouse};
use mp_ui::pic;
use mp_ui::bar::{SLOT, THICK};

use crate::colours::Colours;
use crate::menu::{Body, Reply};
use crate::motion::{self, Tween};
use crate::popups::{self, say};
use mp_ui::words;
use crate::record::Live;
use crate::recorder::{self, Part, Recorder};
use crate::{capture, icon, style};

/// The panel's width: Caelestia's `sizes.sidebar.width` (its notices' too).
pub const WIDTH: f32 = popups::WIDTH;

/// The panel's insides: `WIDTH` less its padding (the music box's, `drawer::PAD`).
pub fn inside() -> f32 {
    WIDTH - 2.0 * mp_ui::drawer::PAD
}

/// The two switches pick 0 and 1 (2 was the notices list's pin, now the bell menu's:
/// `notices_list::PIN`); the recorder box saves a clip, opens its settings, starts a mode
/// (`START` + its place in `recorder::MODES`), pauses, stops, takes a screenshot (`SNAP` +
/// its place in `recorder::SHOTS`).
pub const SAVE: usize = 3;
pub const SETTINGS: usize = 4;
pub const START: usize = 5;
pub const PAUSE: usize = START + recorder::MODES.len();
pub const STOP: usize = PAUSE + 1;
pub const SNAP: usize = STOP + 1;

/// The pills' top in the switches card: padded gap-3.
pub fn row_top() -> f32 {
    style::GAP_3
}

/// The switches card's height: the pills, padded (the corner box's content).
pub fn switches_h() -> f32 {
    (row_top() + THICK + style::GAP_3).ceil()
}

/// A picture plain and lit (both `ink`), at the button size.
pub fn pair(svg: &[u8], c: &Colours) -> [image::Handle; 2] {
    [icon::svg(svg, style::ICON, c.ink), icon::svg(svg, style::ICON, c.ink)]
}

/// One button in a strip pill: its picture (plain, lit) and maybe a word after it,
/// with the word's width measured.
pub struct Item<'a> {
    pub picture: &'a [image::Handle; 2],
    pub word: Option<(&'a str, f32)>,
}

impl Item<'_> {
    /// A slot, or the picture where a slot holds it, a gap-1, the word, and the
    /// picture's own margin again after it.
    fn w(&self) -> f32 {
        self.word.map_or(SLOT, |(_, w)| (SLOT + style::GAP_1 + w).ceil())
    }
}

/// A strip pill, drawn by hand to `mp_ui::bar::Bar`'s look (the panel paints itself,
/// so the widget can't sit in it; Malthaiel's call 2026-11-03: the left strip's pills,
/// size and everything): a `wash` track `THICK` thick, round; buttons `SLOT` thick, a
/// gap-1 apart and a gap-1 in from each end; the `ground` pill (as `Bar`'s on its track)
/// on the one under the pointer (`Glide`), their picked copy inside it. A press anywhere on it is the
/// nearest button's, gaps included, as the accent pill shows.
pub struct Pill<'a>(pub Vec<Item<'a>>);

impl Pill<'_> {
    pub fn w(&self) -> f32 {
        self.0.iter().map(|i| i.w() + style::GAP_1).sum::<f32>() + style::GAP_1
    }

    /// Each button's start and width along the pill.
    pub fn span(&self, i: usize) -> (f32, f32) {
        let x = style::GAP_1 + self.0[..i].iter().map(|i| i.w() + style::GAP_1).sum::<f32>();
        (x, self.0[i].w())
    }

    /// The button nearest `p` on the pill at `at`, when `p` is on it.
    pub fn at(&self, at: Point, p: Point) -> Option<usize> {
        if !(Rectangle { x: at.x, y: at.y, width: self.w(), height: THICK }).contains(p) {
            return None;
        }
        let off = |i: usize| {
            let (x, w) = self.span(i);
            (at.x + x - p.x).max(p.x - at.x - x - w)
        };
        (0..self.0.len()).min_by(|&i, &j| off(i).total_cmp(&off(j)))
    }

    /// At `at` on the screen, faded by `alpha`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, renderer: &mut Renderer, at: Point, glide: &Glide, col: &Colours, alpha: f32, clip: Rectangle, now: Instant) {
        let x0 = at.x.round();
        let track = Rectangle { x: x0, y: at.y.round(), width: (at.x + self.w()).round() - x0, height: THICK };
        renderer.fill_quad(renderer::Quad { bounds: track, border: border::rounded(THICK / 2.0), ..Default::default() }, Color { a: col.wash.a * alpha, ..col.wash });
        let Some(clip) = track.intersection(&clip) else { return };
        let margin = (SLOT - style::ICON as f32) / 2.0;
        let items = |renderer: &mut Renderer, lit: bool, clip: Rectangle| {
            for (i, item) in self.0.iter().enumerate() {
                let x = x0 + self.span(i).0;
                let y = track.y + style::GAP_1;
                let spot = Rectangle { x: x + margin, y: y + margin, width: style::ICON as f32, height: style::ICON as f32 };
                renderer.draw_image(img::Image { opacity: alpha, ..img::Image::new(item.picture[lit as usize].clone()) }, spot, clip);
                if let Some((word, _)) = item.word {
                    let colour = col.ink;
                    say(renderer, words::text(word, style::SMALL, f32::INFINITY, false), Point::new(x + SLOT - margin + style::GAP_1, y + SLOT / 2.0), Color { a: colour.a * alpha, ..colour }, track, clip);
                }
            }
        };
        items(renderer, false, clip);
        // The accent pill, in whole pixels (`pill::Highlight`); the lit copy takes over
        // halfway through its fade.
        let a = glide.alpha.value(now).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let x = (x0 + glide.x.value(now)).round();
        let pill = Rectangle { x, y: track.y + style::GAP_1, width: (x0 + glide.x.value(now) + glide.w.value(now)).round() - x, height: SLOT };
        let Some(view) = pill.intersection(&clip) else { return };
        renderer.with_layer(view, |renderer| {
            renderer.fill_quad(renderer::Quad { bounds: pill, border: border::rounded(SLOT / 2.0), ..Default::default() }, Color { a: col.ground.a * alpha * a, ..col.ground });
            if a >= 0.5 {
                items(renderer, true, view);
            }
        });
    }
}

/// A strip pill's accent pill, moving as `pill::Highlight`: seen, it slides to the
/// button under the pointer; unseen, it shows where it lands; gone, it fades where it is.
pub struct Glide {
    x: Tween,
    w: Tween,
    alpha: Tween,
}

impl Glide {
    pub fn new() -> Self {
        Self { x: Tween::new(0.0, motion::SPATIAL), w: Tween::new(0.0, motion::SPATIAL), alpha: Tween::new(0.0, motion::EFFECTS) }
    }

    /// Shown on the button at `span` from the start: a pill whose accent rests on its
    /// picked button (the recorder box's record pill, Malthaiel's ask 2026-11-06).
    pub fn at((x, w): (f32, f32)) -> Self {
        Self { x: Tween::new(x, motion::SPATIAL), w: Tween::new(w, motion::SPATIAL), alpha: Tween::new(1.0, motion::EFFECTS) }
    }

    /// Onto the button at `span` (`Pill::span`), or none.
    pub fn go(&mut self, span: Option<(f32, f32)>, now: Instant) {
        let Some((x, w)) = span else { return self.alpha.go(0.0, now) };
        if self.alpha.value(now) < 0.01 {
            self.x.set(x);
            self.w.set(w);
        } else {
            self.x.go(x, now);
            self.w.go(w, now);
        }
        self.alpha.go(1.0, now);
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.x.moving(now) || self.w.moving(now) || self.alpha.moving(now)
    }
}

/// The panel's own pictures, drawn each time it opens (and on a recolour).
pub struct Pictures {
    /// Each switch's pictures by what is on now (plain, lit): light / dark (a sun, a
    /// moon), notices / do not disturb (a bell, a bell struck through).
    switches: [[[image::Handle; 2]; 2]; 2],
    rec: recorder::Pictures,
    /// The recorder's settings menu's (`capture::Capture::menu`).
    pub menu: capture::Pictures,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let pair = |svg: &[u8]| pair(svg, c);
        Self {
            switches: [[pair(pic!("bx-sun")), pair(pic!("bx-moon"))], [pair(pic!("bx-bell")), pair(pic!("bx-bell-slash"))]],
            rec: recorder::Pictures::new(c),
            menu: capture::Pictures::new(c),
        }
    }
}

pub struct Side<'a> {
    pub quiet: bool,
    pub dark: bool,
    /// The recording running, a start asked for not yet seen, the instant replay on (the
    /// recorder box's).
    pub live: Option<Live>,
    pub starting: bool,
    pub replay: bool,
    pub colours: Colours,
    pub pictures: &'a Pictures,
}

/// What the pointer is on.
#[derive(Clone, PartialEq)]
enum Over {
    Nothing,
    Switch(usize),
    Rec(Part),
}

pub struct State {
    over: Over,
    switches: Glide,
    rec: recorder::State,
    /// The content's height, as tall as its room (`Body::fit`).
    height: f32,
}

impl Side<'_> {
    fn recorder(&self) -> Recorder<'_> {
        Recorder { live: self.live, starting: self.starting, replay: self.replay, colours: self.colours, pictures: &self.pictures.rec }
    }

    /// The recorder's box, from the content's top left: over the switches, its height
    /// gliding.
    fn rec_rect(&self, s: &State, now: Instant) -> Rectangle {
        let h = s.rec.h(now);
        Rectangle { x: 0.0, y: self.switches_y(s) - mp_ui::style::SECTION_GAP - h, width: inside(), height: h }
    }

    /// The switches: at the column's bottom.
    fn switches_y(&self, s: &State) -> f32 {
        s.height - switches_h()
    }

    /// The switches' pill, its pictures by what is on now.
    fn switches(&self) -> Pill<'_> {
        let s = &self.pictures.switches;
        Pill(vec![Item { picture: &s[0][self.dark as usize], word: None }, Item { picture: &s[1][self.quiet as usize], word: None }])
    }

    /// The switches' pill from the content's top left: centred.
    fn pills_at(&self, s: &State) -> Point {
        Point::new(((inside() - self.switches().w()) / 2.0).round(), self.switches_y(s) + row_top())
    }

    fn over(&self, s: &State, p: Point, now: Instant) -> Over {
        let rec = self.rec_rect(s, now);
        if let Some(part) = self.recorder().over(&s.rec, Point::new(p.x - rec.x, p.y - rec.y), rec.height, now) {
            return Over::Rec(part);
        }
        if let Some(i) = self.switches().at(self.pills_at(s), p) {
            return Over::Switch(i);
        }
        Over::Nothing
    }
}

impl Body for Side<'_> {
    type State = State;

    fn state(&self) -> State {
        State { over: Over::Nothing, switches: Glide::new(), rec: self.recorder().state(), height: 0.0 }
    }

    fn fit(&self, s: &mut State, height: f32) {
        s.height = height;
    }

    fn size(&self, s: &mut State) -> Size {
        self.recorder().size(&mut s.rec, Instant::now());
        Size::new(inside(), s.height)
    }

    fn update(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        self.handle(s, event, at, now)
    }

    fn draw(&self, s: &State, renderer: &mut Renderer, content: Rectangle, alpha: f32, now: Instant) {
        self.draw_in(s, renderer, content, content, alpha, now);
    }

    /// The recorder over the switches (Caelestia's `Toggles.qml`), strip pills, no title
    /// (Malthaiel's calls 2026-11-03, the title gone 2026-11-04). From the column's top
    /// left `c`, cut to `clip` (the card's shown part); the modes' list last, over the rest.
    fn draw_in(&self, s: &State, renderer: &mut Renderer, c: Rectangle, clip: Rectangle, alpha: f32, now: Instant) {
        let col = &self.colours;
        let quad = |b: Rectangle, radius: f32| renderer::Quad { bounds: b, border: border::rounded(radius), ..Default::default() };
        let at = |r: Rectangle| Rectangle { x: (c.x + r.x).round(), y: (c.y + r.y).round(), width: r.width.round(), height: r.height.round() };
        let fade = |colour: Color| Color { a: colour.a * alpha, ..colour };
        let card = at(Rectangle { x: 0.0, y: self.switches_y(s), width: inside(), height: switches_h() });
        renderer.fill_quad(quad(card, mp_ui::style::SECTION_CORNER), fade(col.ground));
        let p = self.pills_at(s);
        self.switches().draw(renderer, Point::new(c.x + p.x, c.y + p.y), &s.switches, col, alpha, clip, now);
        let r = self.rec_rect(s, now);
        let rec = Rectangle { x: (c.x + r.x).round(), y: (c.y + r.y).round(), width: r.width, height: r.height.round() };
        let part = match s.over {
            Over::Rec(part) => Some(part),
            _ => None,
        };
        self.recorder().draw(&s.rec, renderer, rec, clip, alpha, part, now);
    }

    fn moving(&self, s: &State, now: Instant) -> bool {
        s.switches.moving(now) || self.recorder().moving(&s.rec, now)
    }

    fn clickable(&self, s: &State) -> bool {
        !matches!(s.over, Over::Nothing)
    }

    fn wake(&self, _s: &State, now: Instant) -> Option<Instant> {
        self.recorder().wake(now)
    }
}

impl Side<'_> {
    fn handle(&self, s: &mut State, event: &Event, at: Option<Point>, now: Instant) -> Reply {
        s.over = at.map_or(Over::Nothing, |p| self.over(s, p, now));
        let switch = match s.over {
            Over::Switch(i) => Some(self.switches().span(i)),
            _ => None,
        };
        s.switches.go(switch, now);
        let part = match s.over {
            Over::Rec(part) => Some(part),
            _ => None,
        };
        let rec = self.rec_rect(s, now);
        self.recorder().hover(&mut s.rec, part, at.map(|p| Point::new(p.x - rec.x, p.y - rec.y)), now);
        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                // The recorder's lists: the same glide as every list.
                let Some(p) = at else { return Reply::None };
                let Some((glide, most)) = self.recorder().list_at(&mut s.rec, Point::new(p.x - rec.x, p.y - rec.y), now) else { return Reply::None };
                glide.wheel(*delta, now);
                glide.within(Vector::new(0.0, most), now);
                Reply::Used
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => match s.over {
                Over::Nothing => Reply::None,
                Over::Rec(part) => self.recorder().press(&mut s.rec, part, Vector::new(rec.x, rec.y), s.height, now),
                Over::Switch(i) => Reply::Pick(i),
            },
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                self.recorder().release(&mut s.rec, now);
                Reply::None
            }
            _ => Reply::None,
        }
    }
}
