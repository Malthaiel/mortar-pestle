//! Google's typed time (Material's `TimeInput` in its dialog; Material Look app step 4,
//! his pick 2026-12-04 off a compare page, over today's 15-minute list and Google's clock
//! face; Compose `TimePicker.kt` / `TimePickerDialog.kt` at the sheet's pinned commit): a
//! click on Starts, Ends or a task's Time opens it, centred over the panel's column.
//! "Enter Time" (label medium, 20 over the rest), the hour and minute fields
//! (`field::time`) either side of a display-large ":" 24 wide, AM / PM in a 52 x 72
//! outlined box 12 to their right (none on a 24-hour clock), "Hour" / "Minute" 7 under them
//! in body small, two lines tall (Google's rule in `error` while a field can't be a time),
//! every word the desktop's Medium (his call 2026-12-04), then Cancel / OK at the right (a task's No Time at the left, where Compose puts its mode
//! button), 8 apart. Typing as Compose's: digits only, two at most, a digit typed into two
//! replaces them; the hour moves on to the minutes once whole (two digits, or 2-9 on a
//! 12-hour clock); Enter in the hour moves on, in the minutes is OK. OK is greyed while
//! the time can't be one (an end not after the start).
//! Not copied: the scrim (the panel's menus have none, and the layer over the panel starts
//! at its boxes, so a scrim would leave its edge bright); Compose's newer AM / PM (two
//! pills 4 apart, `isUpdatedTimepickerToggleEnabled`): the tokens' outlined box, as on the
//! compare page he picked from.
//! Also Google's date box (`date`), the same kind of box.

use iced::advanced::image;
use iced::widget::{Id, column, container, row, space, text};
use iced::{Alignment, Color, Element, Length, Pixels, border};

use super::Act;
use super::day::DAY;
use super::details::{Field, named};
use super::ics::Day;
use super::month::{self, CELL, Calendar, Pick};
use crate::colours::Colours;
use mp_ui::field::{TIME_TALL, TIME_WIDE};
use mp_ui::style::{BODY_SMALL, CORNER_SMALL, DISPLAY_LARGE, HEADLINE_LARGE, LABEL_MEDIUM, SPACE_100, STROKE, TITLE_MEDIUM};
use mp_ui::{REGULAR, ask, field, press};

/// The ":" between the fields (`DisplaySeparatorWidth`).
const SEPARATOR: f32 = 24.0;
/// AM / PM's box and its gap to the minutes (`PeriodSelectorContainerWidth`,
/// `PeriodTogglePaddingOld`: the compare page's; Compose's newer toggle sits 4 off).
const HALF_WIDE: f32 = 52.0;
const HALF_GAP: f32 = 12.0;
/// The title's room under it (`TimePickerDialogDefaults.Title`), the rule's over it
/// (`SupportLabelTop`).
const TITLE_GAP: f32 = 20.0;
const RULE_TOP: f32 = 7.0;

/// The box's state: which time it sets and what is typed.
pub struct Typed {
    pub field: Field,
    hour: String,
    minute: String,
    pm: bool,
    h24: bool,
}

pub(super) fn hour_id() -> Id {
    Id::new("calendar-typed-hour")
}

pub(super) fn minute_id() -> Id {
    Id::new("calendar-typed-minute")
}

/// What a field holds after `new` was typed into `old`: digits only, two at most, a digit
/// typed into two taking their place (Compose's `TimeInputTransformation`); None: refused.
fn digits(old: &str, new: &str) -> Option<String> {
    if !new.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    if old.len() == 2 && new.len() == 3 {
        // Where they first differ is the digit typed, wherever it went.
        let at = old.bytes().zip(new.bytes()).position(|(a, b)| a != b).unwrap_or(old.len());
        return Some(new[at..=at].to_string());
    }
    (new.len() <= 2).then(|| new.to_string())
}

impl Typed {
    /// The box on `min` (minutes of the day; the day's end shows as 12 AM / 00).
    pub fn new(field: Field, min: u32) -> Self {
        let h24 = mp_ui::time::region::hours24();
        let (h, m) = (min % DAY / 60, min % 60);
        let shown = if h24 || h % 12 != 0 { if h24 { h } else { h % 12 } } else { 12 };
        Typed { field, hour: format!("{shown:02}"), minute: format!("{m:02}"), pm: h >= 12, h24 }
    }

    fn hours(&self) -> (u32, u32) {
        if self.h24 { (0, 23) } else { (1, 12) }
    }

    fn whole(value: &str, (low, high): (u32, u32)) -> Option<u32> {
        value.parse().ok().filter(|n| (low..=high).contains(n))
    }

    /// Can't become one: past the top, or two digits under the bottom ("00" o'clock).
    fn wrong(value: &str, (low, high): (u32, u32)) -> bool {
        value.parse::<u32>().is_ok_and(|n| n > high || (value.len() == 2 && n < low))
    }

    /// The hour typed; true: on to the minutes (it is whole and was typed, not erased).
    pub fn hour(&mut self, raw: String) -> bool {
        let typed = raw.len() > self.hour.len();
        let Some(new) = digits(&self.hour, &raw) else { return false };
        self.hour = new;
        let n = Self::whole(&self.hour, self.hours());
        let on = typed && n.is_some() && (self.hour.len() == 2 || (!self.h24 && n.is_some_and(|n| n >= 2)));
        if on {
            self.hour = format!("{:02}", n.unwrap_or_default());
        }
        on
    }

    /// Enter in the hour: on to the minutes when it is whole.
    pub fn hour_done(&mut self) -> bool {
        let n = Self::whole(&self.hour, self.hours());
        if let Some(n) = n {
            self.hour = format!("{n:02}");
        }
        n.is_some()
    }

    pub fn minute(&mut self, raw: String) {
        if let Some(new) = digits(&self.minute, &raw) {
            self.minute = new;
        }
    }

    pub fn half(&mut self, pm: bool) {
        self.pm = pm;
    }

    /// The time typed, minutes of the day; None while it isn't one.
    fn minutes(&self) -> Option<u32> {
        let h = Self::whole(&self.hour, self.hours())?;
        let m = Self::whole(&self.minute, (0, 59))?;
        let h = if self.h24 { h } else { h % 12 + if self.pm { 12 } else { 0 } };
        Some(h * 60 + m)
    }

    /// OK's act; None while greyed. An end at 12 AM is the day's end; it must come after
    /// `start`.
    pub fn pick(&self, start: u32) -> Option<Act> {
        let m = self.minutes()?;
        match self.field {
            Field::Start => Some(Act::Start(m)),
            Field::End => {
                let m = if m == 0 { DAY } else { m };
                (m > start).then_some(Act::End(m))
            }
            _ => Some(Act::Time(Some(m))),
        }
    }
}

/// The box (`start`: the item's start, which an end must come after).
pub fn view<'a>(t: &'a Typed, start: u32, c: Colours) -> Element<'a, Act> {
    let ok = t.pick(start);
    let words = |s: &'static str, colour: Color| text(s).size(LABEL_MEDIUM.size).font(LABEL_MEDIUM.font()).line_height(Pixels(LABEL_MEDIUM.line)).color(colour);
    let rule = |s: &'static str, wrong: bool| {
        let colour = if wrong { c.error } else { c.on_surface_variant };
        text(s).size(BODY_SMALL.size).font(REGULAR).line_height(Pixels(BODY_SMALL.line)).color(colour).width(TIME_WIDE).height(2.0 * BODY_SMALL.line)
    };
    let (hour_wrong, minute_wrong) = (Typed::wrong(&t.hour, t.hours()), Typed::wrong(&t.minute, (0, 59)));
    let hour_rule = match (hour_wrong, t.h24) {
        (false, _) => "Hour",
        (true, false) => "Hour must be 1–12",
        (true, true) => "Hour must be 0–23",
    };
    let hour = column![field::time(&t.hour, hour_wrong, &c).id(hour_id()).on_input(Act::Hour).on_submit(Act::HourDone), space().height(RULE_TOP), rule(hour_rule, hour_wrong)];
    let minute = field::time(&t.minute, minute_wrong, &c).id(minute_id()).on_input(Act::Minute).on_submit_maybe(ok.clone());
    let minute = column![minute, space().height(RULE_TOP), rule(if minute_wrong { "Minute must be 0–59" } else { "Minute" }, minute_wrong)];
    let colon = text(":").size(DISPLAY_LARGE.size).font(REGULAR).line_height(Pixels(DISPLAY_LARGE.line)).color(c.on_surface);
    let mut fields = row![hour, container(colon).center_x(SEPARATOR).center_y(TIME_TALL), minute];
    let mut wide = 2.0 * TIME_WIDE + SEPARATOR;
    if !t.h24 {
        // Two halves in a 1 `outline` box, a 1 line between them, the picked one the accent
        // (his rule over the tokens' `tertiary_container`).
        let inner = CORNER_SMALL - STROKE;
        let half = |s: &'static str, pm: bool, rest: [f32; 4], tall: f32| {
            let on = t.pm == pm;
            let ink = if on { c.on_primary } else { c.on_surface_variant };
            let look = press::Look { face: if on { c.primary } else { Color::TRANSPARENT }, words: ink, rest, held: None };
            press::button(text(s).size(TITLE_MEDIUM.size).font(TITLE_MEDIUM.font()).line_height(Pixels(TITLE_MEDIUM.line)).color(ink), look, Some(Act::Half(pm))).height(tall)
        };
        let line = container(space()).height(STROKE).width(Length::Fill).style(move |_| container::background(c.outline));
        // The inside's 70 shared out on whole dots.
        let am = ((TIME_TALL - 3.0 * STROKE) / 2.0).ceil();
        let halves = column![half("AM", false, [inner, inner, 0.0, 0.0], am), line, half("PM", true, [0.0, 0.0, inner, inner], TIME_TALL - 3.0 * STROKE - am)];
        let outline = c.outline;
        let boxed = container(halves).padding(STROKE).width(HALF_WIDE).height(TIME_TALL).style(move |_| container::Style { border: border::rounded(CORNER_SMALL).color(outline).width(STROKE), ..Default::default() });
        fields = fields.push(space().width(HALF_GAP)).push(boxed);
        wide += HALF_GAP + HALF_WIDE;
    }
    let mut actions = row![].spacing(SPACE_100).width(wide);
    if t.field == Field::Time {
        actions = actions.push(ask::choice("No Time", ask::Kind::Text, Some(Act::Time(None)), &c));
    }
    let actions = actions.push(space::horizontal()).push(ask::choice("Cancel", ask::Kind::Text, Some(Act::CloseMenu), &c)).push(ask::choice("OK", ask::Kind::Text, ok, &c));
    let inside = column![words("Enter Time", c.on_surface_variant), space().height(TITLE_GAP), fields.align_y(Alignment::Start), actions].width(wide);
    ask::plain(inside, &c)
}

/// Google's date box (Material's `DatePickerDialog`; his pick 2026-12-04: a day clicked
/// in the month only shows that day while a page is open): the page's Date row (a task's
/// Day) opens it on the item's day, centred as the time box. "Select Date" (label medium),
/// the day picked in headline large, our month (`Calendar`: seven cells, no dots, a page
/// turned sent to the panel), Cancel / OK; every word the desktop's Medium.
pub fn date(day: Day, shown: (i32, u32), today: Day, c: Colours, [prev, next]: &[image::Handle; 2]) -> Element<'static, Act> {
    let words = text("Select Date").size(LABEL_MEDIUM.size).font(LABEL_MEDIUM.font()).line_height(Pixels(LABEL_MEDIUM.line)).color(c.on_surface_variant);
    let headline = text(named(day)).size(HEADLINE_LARGE.size).font(REGULAR).line_height(Pixels(HEADLINE_LARGE.line)).color(c.on_surface);
    let grid = Calendar { today, picked: Some(day), month: Some(shown), width: None, marks: None, small: false, days: true, colours: c, prev: prev.clone(), next: next.clone() };
    let grid = crate::menu::embed(grid, |i| match month::pick(i) {
        Pick::Day(d) => Act::DateDay(d),
        Pick::Page(m) => Act::DatePage(m),
    });
    let actions = row![space::horizontal(), ask::choice("Cancel", ask::Kind::Text, Some(Act::CloseMenu), &c), ask::choice("OK", ask::Kind::Text, Some(Act::Dated), &c)].spacing(SPACE_100);
    let inside = column![words, space().height(TITLE_GAP), headline, space().height(TITLE_GAP), grid, actions].width(7.0 * CELL);
    ask::plain(inside, &c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digit_typed_into_two_takes_their_place_and_the_hour_moves_on_when_whole() {
        assert_eq!(digits("09", "109").as_deref(), Some("1"));
        assert_eq!(digits("09", "091").as_deref(), Some("1"));
        assert_eq!(digits("09", "099").as_deref(), Some("9"));
        assert_eq!(digits("1", "1a"), None);
        assert_eq!(digits("1", "123"), None);
        let mut t = Typed { field: Field::Start, hour: "09".into(), minute: "00".into(), pm: false, h24: false };
        // "1" might be 10-12: it waits; "10" moves on; "3" alone moves on.
        assert!(!t.hour("109".into()));
        assert!(t.hour("10".into()));
        assert!(t.hour("103".into()) && t.hour == "03");
        // 12 AM is midnight, 12 PM noon; an end at 12 AM is the day's end.
        t.hour = "12".into();
        assert!(matches!(t.pick(0), Some(Act::Start(0))));
        t.half(true);
        assert!(matches!(t.pick(0), Some(Act::Start(720))));
        t.field = Field::End;
        t.half(false);
        assert!(matches!(t.pick(600), Some(Act::End(DAY))));
        t.hour = "09".into();
        assert!(t.pick(600).is_none(), "an end before the start is greyed");
        assert!(Typed::wrong("13", (1, 12)) && Typed::wrong("00", (1, 12)) && !Typed::wrong("0", (1, 12)));
    }
}
