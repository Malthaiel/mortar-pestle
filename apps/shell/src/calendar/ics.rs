//! The calendar's file format (Calendar Panel plan, step 1): the standard calendar
//! format (iCalendar, RFC 5545), read and written by hand with no add-on (his pick
//! 2026-11-21). A file is kept as its own lines, so whatever we don't use is
//! written back exactly as it was read. Times are plain clock times with no zone
//! ("floating"); another app's world time (`Z`) is turned into this clock's time,
//! and a time tagged with a place (`TZID`) is read as if it were here (his picks
//! 2026-11-21, the simplest ways). Repeats: only our menu's six; anything fancier
//! shows on its first day, its rule kept as written.

/// A day as the month calendar holds it: (year, month 0-11, day 1-31).
pub type Day = (i32, u32, u32);

/// A time on the clock: its day, and minutes after midnight (none = all day).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct When {
    pub day: Day,
    pub min: Option<u32>,
}

/// One `BEGIN:X` .. `END:X` block: its own lines (unfolded) and the blocks inside.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub kind: String,
    pub lines: Vec<String>,
    pub parts: Vec<Part>,
}

/// The file's text as its calendar block; None when it isn't one calendar.
pub fn parse(text: &str) -> Option<Part> {
    let mut open: Vec<Part> = Vec::new();
    let mut done = None;
    for line in unfold(text) {
        if line.is_empty() {
            continue;
        }
        if let Some(kind) = line.strip_prefix("BEGIN:") {
            if done.is_some() {
                return None;
            }
            open.push(Part { kind: kind.to_string(), lines: Vec::new(), parts: Vec::new() });
        } else if let Some(kind) = line.strip_prefix("END:") {
            let part = open.pop().filter(|p| p.kind == kind)?;
            match open.last_mut() {
                Some(up) => up.parts.push(part),
                None => done = Some(part),
            }
        } else {
            open.last_mut()?.lines.push(line);
        }
    }
    done.filter(|p| p.kind == "VCALENDAR" && open.is_empty())
}

/// A long line goes on over the next ones, each starting with a space or tab.
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        match (raw.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(more), Some(last)) => last.push_str(more),
            _ => lines.push(raw.to_string()),
        }
    }
    lines
}

/// The block as file text: each line ends CR LF and is folded at 75 bytes.
pub fn write(part: &Part) -> String {
    let mut out = String::new();
    put(part, &mut out);
    out
}

fn put(part: &Part, out: &mut String) {
    fold(&format!("BEGIN:{}", part.kind), out);
    for line in &part.lines {
        fold(line, out);
    }
    for inner in &part.parts {
        put(inner, out);
    }
    fold(&format!("END:{}", part.kind), out);
}

/// Breaks a line before 75 bytes, never inside a letter; the next piece starts
/// with a space (which counts in its 75).
fn fold(line: &str, out: &mut String) {
    let (mut used, mut room) = (0, 75);
    for c in line.chars() {
        if used + c.len_utf8() > room {
            out.push_str("\r\n ");
            (used, room) = (0, 74);
        }
        out.push(c);
        used += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// A line's name: up to its first `;` or `:`.
pub fn name(line: &str) -> &str {
    &line[..line.find([';', ':']).unwrap_or(line.len())]
}

/// A line's value: after its first `:` outside quotes.
fn value(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => return &line[i + 1..],
            _ => {}
        }
    }
    ""
}

impl Part {
    /// The first value of a line, as written.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.all(key).next()
    }

    /// Every value of a line (`EXDATE` may come more than once).
    pub fn all<'a>(&'a self, key: &str) -> impl Iterator<Item = &'a str> {
        self.lines.iter().map(String::as_str).filter(move |l| name(l).eq_ignore_ascii_case(key)).map(value)
    }

    /// A text value with its escapes undone.
    pub fn text(&self, key: &str) -> Option<String> {
        self.get(key).map(unescape)
    }

    /// `key:value` where the first line of that name was (else at the end), the
    /// others gone; none = all gone. `key` may carry settings (`DTSTART;VALUE=DATE`);
    /// the old line's own (`TZID`) go with it.
    pub fn set(&mut self, key: &str, to: Option<&str>) {
        let same = |l: &String| name(l).eq_ignore_ascii_case(name(key));
        let at = self.lines.iter().position(same);
        self.lines.retain(|l| !same(l));
        if let Some(v) = to {
            self.lines.insert(at.unwrap_or(self.lines.len()), format!("{key}:{v}"));
        }
    }
}

/// Text as a value: `\`, `;`, `,` and new lines escaped.
pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}

pub fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// A `DATE` (`20261124`) or `DATE-TIME` (`20261124T090000`) value; world time
/// (`...Z`) turned into this clock's time. Seconds are dropped.
pub fn when(v: &str) -> Option<When> {
    let num = |r: std::ops::Range<usize>| v.get(r)?.parse::<u32>().ok();
    let day = (num(0..4)? as i32, num(4..6)?.checked_sub(1)?, num(6..8)?);
    if v.len() == 8 {
        return Some(When { day, min: None });
    }
    if v.get(8..9)? != "T" {
        return None;
    }
    let secs = num(9..11)? * 3600 + num(11..13)? * 60 + num(13..15)?;
    if v.ends_with('Z') {
        let tm = crate::clock::at(serial(day) * 86400 + secs as i64).0;
        let day = (tm.tm_year + 1900, tm.tm_mon as u32, tm.tm_mday as u32);
        return Some(When { day, min: Some((tm.tm_hour * 60 + tm.tm_min) as u32) });
    }
    Some(When { day, min: Some(secs / 60) })
}

impl When {
    /// As the file writes it: `20261124`, or `20261124T090000` (no zone).
    pub fn text(&self) -> String {
        let (y, m, d) = self.day;
        match self.min {
            None => format!("{y:04}{:02}{d:02}", m + 1),
            Some(min) => format!("{y:04}{:02}{d:02}T{:02}{:02}00", m + 1, min / 60, min % 60),
        }
    }

    /// A line's name for this time: all day is marked `VALUE=DATE`, as the standard asks.
    pub fn key(&self, name: &str) -> String {
        match self.min {
            None => format!("{name};VALUE=DATE"),
            Some(_) => name.to_string(),
        }
    }

    /// Minutes since 1970 on this clock (all day: its midnight): what reminders count in.
    pub fn minutes(&self) -> i64 {
        serial(self.day) * 1440 + self.min.unwrap_or(0) as i64
    }
}

/// A length of time (`-PT10M`, Google's `-P0DT0H10M0S`, `P1W`) in minutes, seconds
/// dropped; None when it isn't one (a reminder at a set time, which we don't follow).
pub fn duration(v: &str) -> Option<i64> {
    let (sign, v) = match v.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, v.strip_prefix('+').unwrap_or(v)),
    };
    let (mut secs, mut num, mut time, mut any) = (0i64, String::new(), false, false);
    for c in v.strip_prefix('P')?.chars() {
        let unit = match (c, time) {
            ('0'..='9', _) => {
                num.push(c);
                continue;
            }
            ('T', false) => {
                time = true;
                continue;
            }
            ('W', false) => 7 * 86_400,
            ('D', false) => 86_400,
            ('H', true) => 3600,
            ('M', true) => 60,
            ('S', true) => 1,
            _ => return None,
        };
        secs += num.parse::<i64>().ok()? * unit;
        num.clear();
        any = true;
    }
    (any && num.is_empty()).then_some(sign * secs / 60)
}

/// Minutes as a reminder's length: `-PT10M`, `-PT1H`, `-P1D`, `PT9H`.
pub fn trigger(min: i64) -> String {
    let (sign, m) = (if min < 0 { "-" } else { "" }, min.abs());
    if m != 0 && m % 1440 == 0 {
        return format!("{sign}P{}D", m / 1440);
    }
    match (m / 60, m % 60) {
        (0, m) => format!("{sign}PT{m}M"),
        (h, 0) => format!("{sign}PT{h}H"),
        (h, m) => format!("{sign}PT{h}H{m}M"),
    }
}

/// Days since 1 January 1970 (Howard Hinnant's `days_from_civil`).
pub fn serial((y, m, d): Day) -> i64 {
    let (m, d) = (m as i64 + 1, d as i64);
    let y = y as i64 - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The day `n` days after 1 January 1970 (`civil_from_days`).
pub fn day_of(n: i64) -> Day {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + (m <= 2) as i64) as i32, (m - 1) as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

pub fn plus(day: Day, n: i64) -> Day {
    day_of(serial(day) + n)
}

/// 0 = Monday, as the month calendar.
pub fn weekday(day: Day) -> u32 {
    (serial(day) + 3).rem_euclid(7) as u32
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// A repeat we follow: our menu's six (never = no rule). A weekly one may name its
/// weekdays (bit 0 = Monday; none = its first day's); `until` = its last day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    pub freq: Freq,
    pub days: u8,
    pub until: Option<Day>,
}

const CODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

impl Rule {
    /// An `RRULE` value; None when it asks for more than our six.
    pub fn read(v: &str) -> Option<Rule> {
        let (mut freq, mut days, mut until) = (None, 0u8, None);
        for pair in v.split(';') {
            match pair.split_once('=')? {
                ("FREQ", "DAILY") => freq = Some(Freq::Daily),
                ("FREQ", "WEEKLY") => freq = Some(Freq::Weekly),
                ("FREQ", "MONTHLY") => freq = Some(Freq::Monthly),
                ("FREQ", "YEARLY") => freq = Some(Freq::Yearly),
                ("BYDAY", list) => {
                    for code in list.split(',') {
                        days |= 1 << CODES.iter().position(|c| *c == code)?;
                    }
                }
                ("UNTIL", at) => until = Some(when(at)?.day),
                ("INTERVAL", "1") | ("WKST", _) => {}
                _ => return None,
            }
        }
        let freq = freq?;
        (days == 0 || freq == Freq::Weekly).then_some(Rule { freq, days, until })
    }

    /// Whether a run that starts on `first` falls on `day`.
    pub fn falls_on(&self, first: Day, day: Day) -> bool {
        day >= first
            && self.until.is_none_or(|u| day <= u)
            && match self.freq {
                Freq::Daily => true,
                Freq::Weekly if self.days != 0 => self.days & (1 << weekday(day)) != 0,
                Freq::Weekly => weekday(day) == weekday(first),
                Freq::Monthly => day.2 == first.2,
                Freq::Yearly => (day.1, day.2) == (first.1, first.2),
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines joined as a file writes them.
    pub fn file(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\r\n")).collect()
    }

    #[test]
    fn a_file_comes_back_byte_for_byte() {
        let long = format!("DESCRIPTION:{}", "a".repeat(63));
        let text = file(&[
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Someone//Else//EN",
            "X-WR-CALNAME:Home",
            "BEGIN:VEVENT",
            "UID:1@x",
            "DTSTART;TZID=America/New_York:20261124T090000",
            "ATTENDEE;CN=\"Sam: friend\":mailto:sam@example.com",
            &long,
            " aaaaaaa",
            "BEGIN:VALARM",
            "ACTION:DISPLAY",
            "TRIGGER:-PT10M",
            "END:VALARM",
            "END:VEVENT",
            "END:VCALENDAR",
        ]);
        let cal = parse(&text).unwrap();
        assert_eq!(write(&cal), text);
        let event = &cal.parts[0];
        assert_eq!(event.get("ATTENDEE"), Some("mailto:sam@example.com"));
        assert_eq!(event.get("DESCRIPTION").map(str::len), Some(70));
        assert_eq!(event.parts[0].get("TRIGGER"), Some("-PT10M"));
    }

    #[test]
    fn reminder_lengths() {
        let read = ["-PT10M", "-P0DT0H10M0S", "PT0S", "-P1D", "-PT1H30M", "P1W", "PT9H", "+PT15M", "-PT90S"].map(duration);
        assert_eq!(read, [-10, -10, 0, -1440, -90, 10_080, 540, 15, -1].map(Some));
        assert_eq!(["", "PT", "-PT10", "PT10D", "P1H", "20261124T090000"].map(duration), [None; 6]);
        for min in [0, -10, -30, -60, -90, -900, -1440, 540, -2880] {
            assert_eq!(duration(&trigger(min)), Some(min), "{min}");
        }
        assert_eq!([0, -10, -60, -1440, 540, -900].map(trigger), ["PT0M", "-PT10M", "-PT1H", "-P1D", "PT9H", "-PT15H"]);
    }

    #[test]
    fn folds_never_split_a_letter() {
        let line = format!("SUMMARY:{}", "é".repeat(60));
        let mut out = String::new();
        fold(&line, &mut out);
        assert!(out.split("\r\n").all(|l| l.len() <= 75));
        assert_eq!(unfold(&out)[0], line);
    }

    #[test]
    fn not_a_calendar() {
        for text in ["hello", "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nEND:VCALENDAR\r\n", "BEGIN:VCALENDAR\r\n", "BEGIN:VEVENT\r\nEND:VEVENT\r\n"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn values() {
        assert_eq!(when("20261124"), Some(When { day: (2026, 10, 24), min: None }));
        assert_eq!(when("20261124T093000"), Some(When { day: (2026, 10, 24), min: Some(570) }));
        assert_eq!(when("2026112"), None);
        // World time: whatever this clock shows at that moment.
        let tm = crate::clock::at(serial((2026, 10, 24)) * 86400 + 2 * 3600).0;
        assert_eq!(when("20261124T020000Z").map(|w| (w.day.2, w.min)), Some((tm.tm_mday as u32, Some((tm.tm_hour * 60 + tm.tm_min) as u32))));
        assert_eq!(When { day: (2026, 0, 5), min: Some(605) }.text(), "20260105T100500");
        let s = "a, b; c\\d\nnext";
        assert_eq!(unescape(&escape(s)), s);
        assert_eq!(escape(s), "a\\, b\\; c\\\\d\\nnext");
    }

    #[test]
    fn days() {
        assert_eq!(serial((1970, 0, 1)), 0);
        assert_eq!(day_of(0), (1970, 0, 1));
        for n in -800_000..800_000 {
            assert_eq!(serial(day_of(n)), n);
        }
        assert_eq!(plus((2024, 1, 28), 1), (2024, 1, 29));
        assert_eq!(plus((2026, 11, 31), 1), (2027, 0, 1));
        // 0 = Monday: Wednesday 11 November 2026, Thursday 29 February 2024, Saturday 1 January 2000.
        assert_eq!([(2026, 10, 11), (2024, 1, 29), (2000, 0, 1)].map(weekday), [2, 3, 5]);
    }

    /// The days in November 2026 a run falls on.
    fn november(rule: &str, first: Day) -> Vec<u32> {
        let rule = Rule::read(rule).unwrap();
        (1..=30).filter(|&d| rule.falls_on(first, (2026, 10, d))).collect()
    }

    #[test]
    fn our_six_repeats() {
        assert_eq!(november("FREQ=DAILY", (2026, 10, 27)), [27, 28, 29, 30]);
        assert_eq!(november("FREQ=DAILY;UNTIL=20261103T235900", (2026, 9, 1)), [1, 2, 3]);
        // Weekdays: 2 November 2026 is a Monday.
        assert_eq!(november("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR", (2026, 10, 18)), [18, 19, 20, 23, 24, 25, 26, 27, 30]);
        assert_eq!(november("FREQ=WEEKLY;WKST=SU", (2026, 9, 6)), [3, 10, 17, 24]);
        assert_eq!(november("FREQ=MONTHLY;INTERVAL=1", (2026, 0, 9)), [9]);
        // The 31st skips the months without one; 29 February only in leap years.
        let monthly = Rule::read("FREQ=MONTHLY").unwrap();
        let every = |rule: Rule, first: Day, years| -> Vec<Day> { (serial((2026, 0, 1))..serial((2026 + years, 0, 1))).map(day_of).filter(|&d| rule.falls_on(first, d)).collect() };
        assert_eq!(every(monthly, (2026, 0, 31), 1).iter().map(|d| d.1).collect::<Vec<_>>(), [0, 2, 4, 6, 7, 9, 11]);
        let yearly = Rule::read("FREQ=YEARLY").unwrap();
        assert_eq!(every(yearly, (2024, 1, 29), 4), [(2028, 1, 29)]);
        assert!(!monthly.falls_on((2026, 10, 9), (2026, 9, 9)), "never before its first day");
    }

    #[test]
    fn fancier_repeats_are_not_ours() {
        for rule in ["FREQ=WEEKLY;INTERVAL=2", "FREQ=DAILY;COUNT=10", "FREQ=MONTHLY;BYDAY=2TU", "FREQ=MONTHLY;BYDAY=TU", "FREQ=HOURLY", "BYDAY=MO", "FREQ"] {
            assert_eq!(Rule::read(rule), None, "{rule}");
        }
    }
}
