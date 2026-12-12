//! What the main page's big box shows of an album (Music Tab Redesign step 3), from
//! the old album page (M&P Library plan, step 3 pieces B and C: Windows' `RecordPage`
//! and `AlbumDetail` held to the rulebook): its songs (number, name over artist,
//! Spotify plays, your plays, length, each its own button, the playing song's
//! `accent`), the people credited, the artist's other records; the artist's
//! link and the fact line the media box shows; the rows and bar cells other lists
//! share. Songs not on this PC look the same and play off the internet.

use std::collections::HashMap;
use std::sync::LazyLock;

use iced::advanced::text::Shaping;
use iced::widget::{column, container, image, mouse_area, rich_text, row, space, span, text};
use iced::{Alignment, Color, Element, Length, Padding, mouse};
use mp_ui::bar::SLOT;
use mp_ui::drag::{self, Reorder};
use mp_ui::pic;
use mp_ui::press::{self, Look};
use mp_ui::style::{BODY, CORNER_EXTRA_LARGE_INCREASED, CORNER_EXTRA_SMALL, CORNER_MEDIUM, ICON, ICON_LG, LINE_TIGHT, PANEL_PAD, SMALL, SPACE_25, SPACE_50, SPACE_100, SPACE_150, TITLE};

use crate::music::library::{self, Album};
use crate::music::playlist::Target;
use crate::music::release::{Credit, Release, Track};
use crate::music::web::{Artist, Group};
use crate::music::{Held, Library, Message};
use mp_ui::drop::Pair;

/// The big window's cover in its media band: the band's height less a gap-3 each side
/// (his pick 2026-11-04: the cover shrinks rather than the box grows).
pub const COVER: f32 = crate::music::main_page::BAND - 2.0 * SPACE_150;
/// A cover's corner (his ask 2026-11-21, rounded): the box round it (`boxed`,
/// `mp_ui::style::SECTION_CORNER`) less the gap from the box's edge, so the gap runs evenly round the
/// corner (his pick "Even gap, each place", as the boxes in the drawer). The main
/// page's cover sits a gap-3 in (`record`): square (his pick 2026-11-21, 8 while the
/// sections were 20).
/// Square (0) since the box's corner went to Apple's 6 (Apple Look): never under 0.
pub const COVER_CORNER: f32 = (mp_ui::style::SECTION_CORNER - SPACE_150).max(0.0);
/// The wall's and an artist's tiles and the playing song's cover, a gap-2 in: square (0)
/// since the box's corner went to Apple's 6 (4 while it was 12, 12 while 20).
pub const TILE_CORNER: f32 = (mp_ui::style::SECTION_CORNER - SPACE_100).max(0.0);
/// The album bar's buttons (the main page's), by kind: where each was laid out is kept
/// for its menu.
pub const CELLS: usize = 2;
pub const SAVE: usize = 0;
pub const QUEUE: usize = 1;
/// What `Library::hovered` holds over the artist's name (never a tile's key).
const ARTIST_NAME: &str = "\0artist";

/// The big box's tabs (Windows' `ALBUM_TABS` and Lyrics): an album opens on Lyrics
/// when it holds the playing song and it has words, else on Tracks; a playlist's
/// Credits and Discography are greyed out, Lyrics too while the playing song has no
/// words (his asks 2026-11-06). Search, the pill over the button column's (his ask
/// 2026-11-06: the internet's search box no longer a pop-up), is not in `ALL`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Tracks,
    Lyrics,
    Credits,
    Discography,
    Search,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Tracks, Tab::Lyrics, Tab::Credits, Tab::Discography];
}

/// How many rows the big box shows at once (his ask 2026-11-24: "large enough to show 6
/// only (and 6 exactly so the spacing is even)").
const SHOWN: f32 = 6.0;
/// A list row's height: `SHOWN` fill the big box's page inside the list's margin
/// (`mp_ui::scroll::clear`, `PANEL_PAD` over and under: the calendar's hours), `SPACE_25`
/// apart (his ask 2026-11-24, the calendar's hour boxes): 45.
pub const ROW: f32 = (crate::music::main_page::PAGE - 2.0 * PANEL_PAD - (SHOWN - 1.0) * SPACE_25) / SHOWN;
/// A playlist row's cover (his ask 2026-11-06, Spotify's): the row less a gap-1 over and
/// under (as tall as its two lines of words until 2026-11-24, his ask "larger").
pub const ROW_COVER: f32 = ROW - 2.0 * SPACE_50;

/// Text's end pad in a bar cell: the gap above and below its capitals, + 2
/// (Windows' `.strip-value` / `.strip-name > span` padding-right, from the font's own
/// cap height).
pub fn end_pad() -> f32 {
    // Worked out once: the font file was read again on every draw of the album bar.
    static PAD: LazyLock<f32> = LazyLock::new(|| {
        // The capitals' ink off the drawn font (`words::blank`), not its file: SF Pro lives in
        // the shared font folder (Apple Look chat 26).
        let [_, top, _, bottom] = mp_ui::words::blank("H", BODY, 2.0 * BODY, mp_ui::REGULAR);
        let cap = 2.0 * BODY - top - bottom;
        ((ICON as f32 - cap) / 2.0 + 2.0).round()
    });
    *PAD
}

/// A row number's room: two digits' width at the row's size, shaped once (it was shaped
/// for every numbered row, twice, on every draw).
fn number_width() -> f32 {
    static WIDE: LazyLock<f32> = LazyLock::new(|| mp_ui::words::shaped("00", TITLE, Shaping::Auto).ceil());
    *WIDE
}

/// The pictures the page draws, plain (`ink`, the strip's: his call 2026-11-03) and lit
/// (`ink` too, under the pill); a row's readouts lit `on_accent`, on the playing row's
/// `accent` face (his ask 2026-11-24), at the large size.
pub struct Pictures {
    /// Plays and length in a song row, a found album's year.
    pub ear: Pair,
    pub clock: Pair,
    pub year: Pair,
    /// Save to Playlist on an album's bar (Windows' `ActionRun`), and Send to Queue
    /// (Windows' More Options row).
    pub save: Pair,
    pub queue: Pair,
    /// A YouTube song's download arrow.
    pub download: Pair,
    /// Spotify plays in a song row.
    pub globe: Pair,
    /// The button column's: Tracks, Lyrics, Credits, Discography.
    pub tabs: [Pair; 4],
}

impl Pictures {
    pub fn new(c: &mp_ui::colours::Colours) -> Self {
        let pair = |svg: &'static [u8]| Pair::new(svg, ICON, c.on_surface, c.on_surface);
        let readout = |svg: &'static [u8]| Pair::new(svg, ICON_LG, c.on_surface, c.on_primary);
        Self {
            year: readout(pic!("bx-calendar")),
            save: pair(pic!("bx-bookmark-alt")),
            queue: pair(pic!("bx-paper-plane")),
            download: readout(pic!("bx-arrow-big-down")),
            globe: readout(pic!("bx-globe")),
            tabs: [pair(pic!("bx-music")), pair(pic!("bx-microphone-alt")), pair(pic!("bx-group")), pair(pic!("bx-radio"))],
            ear: readout(pic!("bx-ear-alt")),
            clock: readout(pic!("bx-clock")),
        }
    }
}

/// A bar cell's face: its picture, then a value or a name.
pub fn cell<'a>(icon: &Pair, words: Option<(impl text::IntoFragment<'a>, f32)>, lit: bool, colour: Color, end: f32) -> Element<'a, Message> {
    let edge = (SLOT - ICON as f32) / 2.0;
    let mut face = row![image(icon.get(lit)).width(ICON as f32).height(ICON as f32)].align_y(Alignment::Center);
    if let Some((words, before)) = words {
        face = face.push(container(text(words).size(BODY).line_height(LINE_TIGHT).color(colour).wrapping(text::Wrapping::None)).padding(Padding { left: before, right: end, ..Padding::ZERO }));
    }
    container(face).padding([0.0, edge]).height(SLOT).align_y(Alignment::Center).into()
}

impl Library {
    /// The album's song list: MusicBrainz's, or for one with no release its files.
    pub fn release(&self, a: &Album) -> Option<&Release> {
        self.releases.get(if a.release.is_empty() { &a.key } else { &a.release })
    }

    /// Every song of the album in order, as the player takes them: the file's key when
    /// it is on this PC, else its `sources` line's (Windows named some songs its own
    /// way), else the name a download gives it. Its songs on disk until its list is in.
    pub fn album_songs(&self, a: &Album) -> Vec<String> {
        let Some(tracks) = self.release(a).map(|r| &r.tracks).filter(|t| !t.is_empty()) else { return a.songs.clone() };
        let several = several(tracks);
        let on_disk: HashMap<(u32, u32), &String> = a.songs.iter().filter_map(|k| Some((library::place(k)?, k))).collect();
        let saved = |t: &Track| self.links.iter().find(|(k, _)| k.rsplit_once('/').is_some_and(|(dir, _)| dir == a.key) && library::place(k) == Some((t.disc, t.n))).map(|(k, _)| k.clone());
        let named = |t: &Track| format!("{}/{}", a.key, library::song_name(t.disc, t.n, &t.title, several));
        tracks.iter().map(|t| on_disk.get(&(t.disc, t.n)).map(|k| (*k).clone()).or_else(|| saved(t)).unwrap_or_else(|| named(t))).collect()
    }

    /// How many of the album's songs aren't on this PC; none until its list is in.
    pub fn missing(&self, a: &Album) -> Option<usize> {
        let tracks = &self.release(a).filter(|r| !r.tracks.is_empty())?.tracks;
        let have: Vec<(u32, u32)> = a.songs.iter().filter_map(|k| library::place(k)).collect();
        Some(tracks.iter().filter(|t| !have.contains(&(t.disc, t.n))).count())
    }

    /// The artist on the fact line (Windows' `ArtistLink`): a round photo, or the initials
    /// circle while there is none, then the name, underlined under the pointer; a click
    /// opens the lead artist's page. An album with no release has no page to open.
    pub fn artist_link<'a>(&'a self, a: &'a Album, release: Option<&'a Release>) -> Element<'a, Message> {
        let c = self.colours;
        let side = ICON as f32;
        let lead = release.and_then(lead_artist);
        let photo: Element<'a, Message> = match lead.and_then(|p| self.photos.get(&p.id)).and_then(Option::as_ref) {
            Some(photo) => image(photo.clone()).width(side).height(side).into(),
            None => mp_ui::cover::blank(text(initials(lead.map_or(&a.artist, |p| &p.name))).size(SMALL).line_height(LINE_TIGHT).color(c.on_surface_variant), side, side / 2.0, &c),
        };
        let name = rich_text![span::<(), _>(&a.artist).underline(lead.is_some() && self.hovered.as_deref() == Some(ARTIST_NAME))].size(BODY).line_height(LINE_TIGHT).color(c.on_surface);
        let link = row![photo, name].spacing(SPACE_100).align_y(Alignment::Center);
        let Some(p) = lead else { return link.into() };
        let open = Message::Artist(Artist { id: p.id.clone(), name: p.name.clone(), about: String::new() });
        mouse_area(link).on_press(open).on_enter(Message::Hover(ARTIST_NAME.into(), true)).on_exit(Message::Hover(ARTIST_NAME.into(), false)).interaction(mouse::Interaction::Pointer).into()
    }

    /// The Credits tab: a row a person (his pick over Windows' chips, no new part): name
    /// over jobs; a click opens their artist page.
    pub fn credits<'a>(&'a self, a: &'a Album, release: Option<&'a Release>) -> Element<'a, Message> {
        let Some(people) = release.map(|r| &r.credits).filter(|p| !p.is_empty()) else { return self.waiting(a) };
        let open = |i: usize| {
            let p = &people[i];
            (!p.id.is_empty()).then(|| Message::Artist(Artist { id: p.id.clone(), name: p.name.clone(), about: String::new() }))
        };
        self.list(people.len(), None, |i, on| self.line(None, None, &people[i].name, &people[i].roles, Vec::new(), Vec::new(), on), open, |_| None, false)
    }

    /// The Discography tab (Windows' `ArtistAlbums`): the artist's other records as the
    /// artist page's covers; owned ones open your page, the rest their internet one.
    pub fn discography<'a>(&'a self, a: &'a Album, release: Option<&'a Release>) -> Element<'a, Message> {
        let Some(release) = release else { return self.waiting(a) };
        let Some(lead) = lead_artist(release) else { return self.empty("No other albums found.") };
        let Some(found) = self.discography.as_ref().filter(|d| d.id == lead.id) else { return self.loading() };
        self.found(&found.groups, "MusicBrainz", "No other albums found.", |list| {
            let others: Vec<&'a Group> = list.iter().filter(|g| g.id != a.group).collect();
            if others.is_empty() { self.empty("No other albums found.") } else { self.cover_grid(others) }
        })
    }

    /// Where an album's list goes while it has none: the loading shape, the dino or the
    /// alert circle.
    fn waiting<'a>(&'a self, a: &'a Album) -> Element<'a, Message> {
        // An internet album's key is asked for while its release is picked.
        if self.asking.contains(&a.release) || self.asking.contains(&a.key) {
            self.loading()
        } else if a.release.is_empty() && !self.is_web(a) {
            self.empty("No songs on this PC.")
        } else {
            self.error("Couldn't reach MusicBrainz.")
        }
    }

    /// A record's name, at the title size.
    pub fn title<'a>(&self, s: &'a str) -> Element<'a, Message> {
        text(s).size(TITLE).line_height(LINE_TIGHT).color(self.colours.on_surface).into()
    }

    /// Year · N tracks · length (his Decision "year · songs · length").
    pub fn facts(&self, a: &Album, release: Option<&Release>) -> Vec<String> {
        let mut facts: Vec<String> = Vec::new();
        if a.year > 0 {
            facts.push(a.year.to_string());
        }
        if let Some(r) = release.filter(|r| !r.tracks.is_empty()) {
            let n = r.tracks.len();
            facts.push(format!("{n} track{}", if n == 1 { "" } else { "s" }));
            let secs: u32 = r.tracks.iter().filter_map(|t| t.length).sum();
            if secs > 0 {
                facts.push(format!("{}m", (secs as f32 / 60.0).round()));
            }
        }
        facts
    }

    /// The songs, a group a disc ("Disc N" over each when there are several).
    pub fn songs<'a>(&'a self, a: &'a Album, release: Option<&'a Release>) -> Element<'a, Message> {
        let p = &self.page_pictures;
        let Some(release) = release.filter(|r| !r.tracks.is_empty()) else { return self.waiting(a) };
        let keys = self.album_songs(a);
        let playing = self.playing();
        let mut discs: Vec<u32> = release.tracks.iter().map(|t| t.disc).collect();
        discs.dedup();
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        for (d, &disc) in discs.iter().enumerate() {
            if discs.len() > 1 {
                parts.push(self.heading(format!("Disc {disc}"), d == 0));
            }
            let tracks: Vec<(usize, &Track)> = release.tracks.iter().enumerate().filter(|(_, t)| t.disc == disc).collect();
            let rest = tracks.iter().position(|(i, _)| playing.is_some() && keys.get(*i) == playing);
            let face = |k: usize, on: Option<Color>| {
                let t = tracks[k].1;
                let plays = self.plays.get(&(t.disc, t.n)).copied().unwrap_or(0);
                // The full number, a dash while loading or unknown (Windows').
                let world = self.world.get(&t.recording).map_or_else(|| "–".to_string(), |n| thousands(*n));
                self.line(Some(t.n), None, &t.title, &t.artist, vec![(&p.globe, world), (&p.ear, plays.to_string()), (&p.clock, clock(t.length))], Vec::new(), on)
            };
            parts.push(self.list(tracks.len(), rest, face, |k| Some(Message::Song(tracks[k].0)), |k| Some(Message::SongMenu(Target::Song(tracks[k].0))), false));
        }
        column(parts).spacing(SPACE_100).into()
    }

    /// Rows a column, each its own Caelestia button (his ask 2026-11-24: "see in the
    /// calendar how the one hour blocks are in a caelestia button pills? ... each track in
    /// its own one"): `raised`, `SPACE_25` apart, `ROW` tall, joined as the hour boxes
    /// (`press::joined`: round at the list's two ends, `CORNER_EXTRA_SMALL` where two meet), the
    /// hover patch under the pointer, the corners easing to `CORNER_MEDIUM` while held
    /// (Settings' side list); the row `rest` (the playing song) `accent` with `on_accent`
    /// words (his ask) and round all over (`CORNER_EXTRA_LARGE_INCREASED`, Settings' picked row: his
    /// ask 2026-11-24), its colour and corners easing from row to row. A row with a message takes
    /// clicks (on release), one with a menu right-clicks; one with neither is a plain
    /// face. `drag`: a row held lifts and is dragged into a new place (piece C, Windows'
    /// playlist), its face rounding while it is held; lifted, it floats on Material's
    /// lifted row (`drag::Reorder::lift`, Material Look step 4). `face(i, ink)`: the row's
    /// words and pictures, `ink` on a coloured face (playing or lifted), else its own.
    pub fn list<'a>(
        &'a self,
        n: usize,
        rest: Option<usize>,
        face: impl Fn(usize, Option<Color>) -> Element<'a, Message>,
        pick: impl Fn(usize) -> Option<Message>,
        menu: impl Fn(usize) -> Option<Message>,
        drag: bool,
    ) -> Element<'a, Message> {
        let c = self.colours;
        let lifted = match self.held {
            Some(Held::Row(i)) if drag => Some(i),
            _ => None,
        };
        let rows: Vec<Element<'a, Message>> = (0..n)
            .map(|i| {
                let on = rest == Some(i);
                let (look, ink) = if lifted == Some(i) {
                    // Its face as the card under it (`lift` below), so the two are one.
                    (Look { face: c.primary, words: c.on_primary, rest: [drag::ROW_CORNER; 4], held: Some([drag::ROW_CORNER; 4]) }, Some(c.on_primary))
                } else if on {
                    // The playing row round all over, as Settings' picked row (his ask 2026-11-24).
                    (Look { face: c.primary, words: c.on_primary, rest: [CORNER_EXTRA_LARGE_INCREASED; 4], held: Some([CORNER_MEDIUM; 4]) }, Some(c.on_primary))
                } else {
                    (Look { face: c.surface_container_high, words: c.on_surface, rest: press::joined(i, n, CORNER_EXTRA_SMALL), held: Some([CORNER_MEDIUM; 4]) }, None)
                };
                let mut row = press::button(face(i, ink), look, pick(i)).height(ROW).padding([0.0, SPACE_150]);
                if drag {
                    row = row.shared();
                }
                match menu(i) {
                    Some(right) => mouse_area(row).on_right_press(right).into(),
                    None => row.into(),
                }
            })
            .collect();
        if drag { Reorder::new(rows).spacing(SPACE_25).lift(c.primary, drag::ROW_CORNER, drag::ROW_LEVEL).on_drag(|i| Message::Lift(Held::Row(i)), Message::MoveRow).into() } else { column(rows).spacing(SPACE_25).into() }
    }

    /// One row (Windows' `TrackRow`): a number if it has one, a playlist song's cover
    /// (his ask 2026-11-06), a name over a second line, readouts (a picture and a value)
    /// at the right, then `after` (a YouTube song's download arrow). A song; a search's
    /// album, artist or YouTube song. Noctalia's launcher row (his pick 2026-11-09), each
    /// part a size up since 2026-11-24 (his ask: "title text, artist name, cover art,
    /// everything"): the name `TITLE`, the second line `BODY`, numbers and readouts
    /// `TITLE` by `ICON_LG` pictures; `list`'s button holds it, 12 in from its sides.
    /// `on`: the playing row, every word and picture `on_accent` (`muted` can't be read
    /// on the accent, the calendar's blocks).
    #[allow(clippy::too_many_arguments)]
    pub fn line<'a>(&'a self, number: Option<u32>, cover: Option<Element<'a, Message>>, title: &'a str, sub: &'a str, readouts: Vec<(&'a Pair, String)>, after: Vec<Element<'a, Message>>, ink: Option<Color>) -> Element<'a, Message> {
        let c = self.colours;
        let (bright, muted) = ink.map_or((c.on_surface, c.on_surface_variant), |ink| (ink, ink));
        let words = |s: &'a str, size: f32, colour: Color| text(s).size(size).line_height(LINE_TIGHT).color(colour).wrapping(text::Wrapping::None);
        let side = ICON_LG as f32;
        let picture = |icon: &Pair| ink.map_or_else(|| icon.get(false), |ink| icon.tinted(ICON_LG, ink));
        let count = |icon: &Pair, s: String| -> Element<'a, Message> { row![image(picture(icon)).width(side).height(side), text(s).size(TITLE).line_height(LINE_TIGHT).color(muted)].spacing(SPACE_50).align_y(Alignment::Center).into() };
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        if let Some(n) = number {
            parts.push(container(text(n.to_string()).size(TITLE).line_height(LINE_TIGHT).color(muted)).width(number_width()).into());
        }
        parts.extend(cover);
        parts.push(container(column![words(title, TITLE, bright), words(sub, BODY, muted)]).width(Length::Fill).clip(true).into());
        parts.push(row(readouts.into_iter().map(|(icon, s)| count(icon, s)).chain(after)).spacing(2.0 * SPACE_150).align_y(Alignment::Center).into());
        row(parts).spacing(SPACE_150).align_y(Alignment::Center).width(Length::Fill).into()
    }

    /// A list's name over a line (a disc's, a search's three lists), in line with the
    /// rows' words (`list`'s side pad).
    pub fn heading<'a>(&self, words: String, first: bool) -> Element<'a, Message> {
        let c = self.colours;
        let words = container(text(words).size(SMALL).line_height(LINE_TIGHT).color(c.outline)).padding(Padding { top: if first { SPACE_50 } else { SPACE_150 }, right: SPACE_150, bottom: SPACE_100, left: SPACE_150 });
        column![words, container(space()).height(1).width(Length::Fill).style(move |_| container::background(c.outline_variant))].into()
    }

    /// Where a list goes while it loads: the loading shape, across its middle, as far down
    /// as the words were (his pick 2026-12-03, Material Look step 12).
    pub fn loading<'a>(&self) -> Element<'a, Message> {
        container(crate::music::loading::shape(self.colours.primary)).center_x(Length::Fill).padding([SPACE_150, 0.0]).into()
    }

    /// A page with nothing to show: the dino over `words` (`mp_ui::empty`, his ask
    /// 2026-12-03, Material Look step 12).
    pub fn empty<'a>(&self, words: impl Into<String>) -> Element<'a, Message> {
        mp_ui::empty::view(mp_ui::empty::Kind::Nothing, words, &self.colours)
    }

    /// A page that couldn't be had: the alert circle over `words` (his pick).
    pub fn error<'a>(&self, words: impl Into<String>) -> Element<'a, Message> {
        mp_ui::empty::view(mp_ui::empty::Kind::Error, words, &self.colours)
    }

    /// Faint words where one of a page's lists goes (the search's three): nothing found,
    /// no answer.
    pub fn note<'a>(&self, words: impl text::IntoFragment<'a>) -> Element<'a, Message> {
        container(text(words).size(BODY).color(self.colours.outline)).padding([SPACE_150, SPACE_100]).into()
    }
}

/// The person whose photo and page an album's artist stands for: the first credited,
/// when MusicBrainz knows them.
pub fn lead_artist(release: &Release) -> Option<&Credit> {
    release.credits.first().filter(|p| !p.id.is_empty())
}

/// Up to two words' first letters (Windows' `ArtistLink`).
fn initials(name: &str) -> String {
    name.split_whitespace().take(2).filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect()
}

/// `1,234,567`.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// An album on several discs (its songs are named `D-NN`).
pub fn several(tracks: &[Track]) -> bool {
    tracks.iter().any(|t| t.disc != tracks[0].disc)
}

/// `m:ss` (Windows' `fmtDuration`); nothing when unknown.
pub fn clock(secs: Option<u32>) -> String {
    secs.filter(|s| *s > 0).map(|s| format!("{}:{:02}", s / 60, s % 60)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_rows_fill_the_big_box_on_whole_dots() {
        let m = mp_ui::scroll::clear();
        assert_eq!(ROW.fract(), 0.0, "a row lands on whole dots");
        assert_eq!(m.top + SHOWN * ROW + (SHOWN - 1.0) * SPACE_25 + m.bottom, crate::music::main_page::PAGE);
    }
}
