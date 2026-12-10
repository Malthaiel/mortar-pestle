//! The tabs (M&P Browser plan, step 3): what each holds, their order (pinned ones first),
//! the file they come back from at a start, and which have been unseen long enough to
//! sleep. No engine calls here: `main` hands ids to `engine`.
use std::collections::HashSet;
use std::time::{Duration, Instant};

use iced::widget::image;

use crate::engine::Id;

/// Unseen this long, a tab sleeps: its page closes, its place stays (his 2026-11-07 pick).
pub const SLEEP: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone)]
pub struct Tab {
    /// Its page; `None` while asleep.
    pub id: Option<Id>,
    pub address: String,
    pub title: String,
    pub logo: Option<image::Handle>,
    pub pinned: bool,
    /// The page it was opened from (a link's new window): shown again when this one closes.
    pub from: Option<Id>,
    /// When it last stopped being the shown one.
    pub left: Instant,
    /// Its frames playing sound (`engine::Event::Sound`).
    pub sound: HashSet<String>,
    /// Its sound off (the watch face's mute), put back on its page when it wakes.
    pub muted: bool,
    /// How far its page has loaded, 0 to 1.
    pub loading: f32,
    /// Its page's main scroll: how far down and how long.
    pub page_y: f32,
    pub page_full: f32,
}

impl Tab {
    pub fn new(address: &str) -> Self {
        Tab { id: None, address: address.into(), title: String::new(), logo: None, pinned: false, from: None, left: Instant::now(), sound: HashSet::new(), muted: false, loading: 0.0, page_y: 0.0, page_full: 0.0 }
    }

    /// An empty page: the address box shows on it.
    pub fn blank(&self) -> bool {
        self.address.is_empty() || self.address == "about:blank"
    }

    /// The name in its row and the window's title: its page's; an empty page "New tab".
    pub fn name(&self) -> &str {
        if self.blank() {
            "New tab"
        } else if self.title.is_empty() {
            &self.address
        } else {
            &self.title
        }
    }

    /// The letter standing in for its logo: the site's first.
    pub fn letter(&self) -> char {
        let host = self.address.split("://").nth(1).unwrap_or(&self.address);
        let host = host.strip_prefix("www.").unwrap_or(host);
        host.chars().find(|c| c.is_alphanumeric()).unwrap_or('+')
    }
}

/// The site in a web page's `address` (`http` / `https` only), in lower case: its logo
/// (`brands`) and the ad blockers' switch go by it.
pub fn host(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once("://")?;
    let host = rest.split(['/', '?', '#', ':']).next()?.to_lowercase();
    (matches!(scheme, "http" | "https") && !host.is_empty()).then_some(host)
}

pub struct Tabs {
    pub list: Vec<Tab>,
    pub shown: usize,
    /// Closed tabs, newest last: their place and address (Ctrl+Shift+T).
    closed: Vec<(usize, String)>,
}

impl Tabs {
    pub fn at(&self, id: Id) -> Option<usize> {
        self.list.iter().position(|t| t.id == Some(id))
    }

    pub fn shown(&self) -> &Tab {
        &self.list[self.shown]
    }

    pub fn shown_mut(&mut self) -> &mut Tab {
        &mut self.list[self.shown]
    }

    pub fn pins(&self) -> usize {
        self.list.iter().take_while(|t| t.pinned).count()
    }

    /// `tab` in at `i` (never among the pins unless pinned), the shown one kept; its place.
    pub fn insert(&mut self, i: usize, tab: Tab) -> usize {
        let i = if tab.pinned { i.min(self.pins()) } else { i.clamp(self.pins(), self.list.len()) };
        self.list.insert(i, tab);
        if i <= self.shown && self.list.len() > 1 {
            self.shown += 1;
        }
        i
    }

    /// Takes tab `i` out (its page to close, if awake) and picks the next shown: the one it
    /// was opened from, else the one below, else above. The last one leaves a new tab.
    pub fn close(&mut self, i: usize) -> Option<Id> {
        let tab = self.list.remove(i);
        if !tab.blank() {
            self.closed.push((i, tab.address.clone()));
        }
        if self.list.is_empty() {
            self.list.push(Tab::new(""));
            self.shown = 0;
        } else if i == self.shown {
            self.shown = tab.from.and_then(|f| self.at(f)).unwrap_or(i.min(self.list.len() - 1));
        } else if i < self.shown {
            self.shown -= 1;
        }
        tab.id
    }

    /// The last closed tab back at its place; that place.
    pub fn reopen(&mut self) -> Option<usize> {
        let (i, address) = self.closed.pop()?;
        Some(self.insert(i, Tab::new(&address)))
    }

    /// Tab `i` to place `to`, within its group (pins or the rest); the shown one followed.
    pub fn move_to(&mut self, i: usize, to: usize) {
        let pins = self.pins();
        let to = if self.list[i].pinned { to.min(pins - 1) } else { to.clamp(pins, self.list.len() - 1) };
        let tab = self.list.remove(i);
        self.list.insert(to, tab);
        self.shown = follow(self.shown, i, to);
    }

    /// Pins or unpins tab `i`: to the pins' end, or the rest's start.
    pub fn pin(&mut self, i: usize, on: bool) {
        if self.list[i].pinned == on {
            return;
        }
        let to = if on { self.pins() } else { self.pins() - 1 };
        self.list[i].pinned = on;
        // Its group changed: move it within the new one's edge.
        let tab = self.list.remove(i);
        self.list.insert(to.min(self.list.len()), tab);
        self.shown = follow(self.shown, i, to);
    }

    /// The awake tabs unseen for `after` and playing no sound, at `now`: `SLEEP` for the
    /// sleep check, none for the watch face's "sleep the other tabs".
    pub fn sleepy(&self, now: Instant, after: Duration) -> Vec<usize> {
        (0..self.list.len()).filter(|&i| i != self.shown && self.list[i].id.is_some() && self.list[i].sound.is_empty() && now.duration_since(self.list[i].left) >= after).collect()
    }

    /// The tabs as saved: a line each, `flags<TAB>address<TAB>title` (`p` pinned, `>` shown).
    pub fn text(&self) -> String {
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        self.list
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let flags = format!("{}{}", if t.pinned { "p" } else { "" }, if i == self.shown { ">" } else { "" });
                format!("{flags}\t{}\t{}\n", clean(&t.address), clean(&t.title))
            })
            .collect()
    }

    /// Tabs read back from `text`, all asleep; one new tab when there were none.
    pub fn read(text: &str) -> Self {
        let mut tabs = Tabs { list: Vec::new(), shown: 0, closed: Vec::new() };
        for line in text.lines() {
            let mut parts = line.splitn(3, '\t');
            let (Some(flags), Some(address)) = (parts.next(), parts.next()) else { continue };
            let mut tab = Tab::new(address);
            tab.title = parts.next().unwrap_or("").into();
            tab.pinned = flags.contains('p');
            if flags.contains('>') {
                tabs.shown = tabs.list.len();
            }
            tabs.list.push(tab);
        }
        if tabs.list.is_empty() {
            tabs.list.push(Tab::new(""));
        }
        // Pins first, whatever the file says.
        let shown = tabs.shown.min(tabs.list.len() - 1);
        let mut order: Vec<usize> = (0..tabs.list.len()).collect();
        order.sort_by_key(|&i| !tabs.list[i].pinned);
        tabs.shown = order.iter().position(|&i| i == shown).unwrap_or(0);
        let mut old: Vec<Option<Tab>> = tabs.list.drain(..).map(Some).collect();
        tabs.list = order.into_iter().filter_map(|i| old[i].take()).collect();
        tabs
    }
}

/// Where the tab at `s` is after the one at `i` moved to `to`.
fn follow(s: usize, i: usize, to: usize) -> usize {
    match s {
        s if s == i => to,
        s if i < s && s <= to => s - 1,
        s if to <= s && s < i => s + 1,
        s => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(addresses: &[&str]) -> Tabs {
        let mut t = Tabs::read("");
        t.list = addresses.iter().map(|a| Tab::new(a)).collect();
        t
    }

    #[test]
    fn saved_tabs_come_back_pins_first() {
        let mut t = tabs(&["https://a.org", "https://b.org", "https://c.org"]);
        t.list[2].pinned = true;
        t.list[1].title = "Bee\tline".into();
        t.shown = 1;
        let back = Tabs::read(&t.text());
        assert_eq!(back.list.iter().map(|t| t.address.as_str()).collect::<Vec<_>>(), ["https://c.org", "https://a.org", "https://b.org"]);
        assert_eq!(back.shown().address, "https://b.org");
        assert_eq!(back.list[2].title, "Bee line");
        assert!(back.list[0].pinned && back.list.iter().all(|t| t.id.is_none()));
    }

    #[test]
    fn closing_shows_the_opener_then_below_and_reopens() {
        let mut t = tabs(&["https://a.org", "https://b.org", "https://c.org"]);
        t.list[0].id = Some(7);
        t.list[2].from = Some(7);
        t.shown = 2;
        t.close(2);
        assert_eq!(t.shown, 0);
        t.shown = 0;
        t.close(0);
        assert_eq!(t.shown().address, "https://b.org");
        assert_eq!(t.reopen(), Some(0));
        assert_eq!(t.list[0].address, "https://a.org");
        assert_eq!(t.shown().address, "https://b.org");
        t.close(0);
        t.close(0);
        assert_eq!(t.list.len(), 1);
        assert!(t.shown().blank());
    }

    #[test]
    fn only_unseen_quiet_awake_tabs_sleep() {
        let mut t = tabs(&["a", "b", "c", "d"]);
        let then = Instant::now();
        let later = then + SLEEP;
        for (i, tab) in t.list.iter_mut().enumerate() {
            tab.id = Some(i as Id);
            tab.left = then;
        }
        t.list[2].sound.insert("f".into());
        t.list[3].id = None;
        assert_eq!(t.sleepy(later, SLEEP), vec![1]);
        assert!(t.sleepy(then, SLEEP).is_empty());
        assert_eq!(t.sleepy(then, Duration::ZERO), vec![1]);
    }

    #[test]
    fn pins_stay_first_and_the_shown_tab_follows() {
        let mut t = tabs(&["a", "b", "c"]);
        t.shown = 2;
        t.pin(2, true);
        assert_eq!(t.list[0].address, "c");
        assert_eq!(t.shown, 0);
        t.move_to(1, 2);
        assert_eq!(t.list.iter().map(|t| t.address.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        t.pin(0, false);
        assert_eq!(t.list[0].address, "c");
        assert!(!t.list[0].pinned);
        assert_eq!(t.insert(0, Tab::new("d")), 0);
        assert_eq!(t.shown().address, "c");
    }
}
