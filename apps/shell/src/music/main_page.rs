//! The main page (Music Tab Redesign step 3), the whole Music panel since 2026-11-06
//! (his asks: the top bar with the internet's search box and the Music pill gone, and
//! the four turned numbers, Plays / Artists / Songs / Hours, for showing elsewhere
//! later): left to right, each its own Panel box `mp_ui::style::SECTION_GAP` apart on the box's Frame, the
//! media box (the playing song since 2026-11-21, taking the room the others leave), the
//! big box and the button column: the wall's button, the search pill and the strip's
//! pill, down, picking the big box's page. The big box's pages lie top to bottom in the
//! column's order (his asks 2026-11-24): the wall (or an artist's albums: the whole box
//! slid to them till then), Search, Tracks, Lyrics, Credits, Discography; it glides up
//! and down between them as the drawer's pages glide across.
//! Under both pages, across the whole box, the playing bar (his ask 2026-11-08,
//! Spotify's bottom bar; until then the playing box under the media box): the playing
//! song's cover and title over artist, the player's buttons over the seek bar in the
//! middle, the volume at the far right; a right-click on the song opens its menu (his
//! ask 2026-11-06).
//! The shown record is the album or playlist you picked (`Library::place`); each open
//! shows the playing song's album. A click on its cover slides to the left page, a
//! right-click opens its menu (Download, Uninstall and the like). The wheel over the
//! media box or the playing bar is the volume.

use iced::alignment::Horizontal;
use iced::widget::{column, container, image, mouse_area, row, space, stack, text};
use iced::{Alignment, Element, Length, Padding, Task, mouse};
use mp_ui::bar::{self, Bar};
use mp_ui::drop::{self, Item, Pair};
use mp_ui::measured::measured;
use mp_ui::pic;
use mp_ui::press::{self, Look, Width};
use mp_ui::motion;
use mp_ui::style::{BODY, CONTROL_LG, SPACE_50, SPACE_100, SPACE_150, ICON, ICON_LG, LINE_TIGHT, CORNER_FULL, CORNER_MEDIUM, CORNER_SMALL, SMALL, TITLE};

use crate::music::library::{Album, Playlist};
use crate::music::now::{self, Command, Repeat};
use crate::music::page::{self, COVER, COVER_CORNER, SAVE, Tab};
use crate::music::playlist::{self, Pic, Slot, Target, youtube_id};
use crate::music::sliding::{centred, sliding};
use crate::music::words::Words;
use crate::music::{Library, Message, Place, Surface, box_scroll, boxed, lists, lyrics, seek, spot, words};
use crate::music::{cookie, wavy};

/// The box's height (chat 55's call, his look decides): 300, then "just a pinch" more
/// for the pages over the playing bar (his ask 2026-11-09), a gap-2.
pub const H: f32 = 308.0;
/// The names and buttons beside the cover: Windows' `MediaTab` 340, a quarter larger
/// (the shell's Media tab).
const DETAILS: f32 = 425.0;
/// The playing song's cover: as tall as the player's buttons (bare, `SLOT` squares
/// since their pill went) over the seek bar.
const SONG: f32 = bar::SLOT + SPACE_50 + seek::ROW;
/// The playing bar across the box's foot: the song's cover and a gap-2 round it (his
/// asks 2026-11-08: "smaller vertically", 85 -> 69; a 77 try put back, the box grown
/// instead).
pub const PLAYING: f32 = SONG + 2.0 * SPACE_100;
/// The small box's pages: the whole box since its playing bar went (his ask 2026-11-21:
/// "keep the total height the same").
pub const PAGE: f32 = H;
/// The big window's media band: the pages' height over the playing bar as it was, a
/// gap-2 above it (his ask 2026-11-08), kept there (his pick 2026-11-21: the big window
/// as it is).
pub const BAND: f32 = H - PLAYING - SPACE_100;
/// Covers across the big box's wall (his ask 2026-11-24: the big box "slightly smaller
/// horizontally"; 6 whole covers, as the lists show 6 whole rows).
const ACROSS: f32 = 6.0;
/// The big box's pages (the module's head), and Search's and the tabs' places among them.
const PAGES: usize = 6;
const WALL_PAGE: usize = 0;
/// Caelestia's gaps in its media panel's `Details` (`extraLargeIncreased` 32 over the
/// playback bar, `largeIncreased` 20 under it), less the room its handle takes over and
/// under the bar's 12 (`wavy`'s row is the handle's 36 tall).
const OVER_BAR: f32 = 32.0 - 12.0;
const UNDER_BAR: f32 = 20.0 - 12.0;
/// The playing bar's middle (the buttons over the seek bar): Spotify's share of its
/// bottom bar, 40%; the song and the volume share the rest evenly.
const MIDDLE: f32 = 0.4;
/// The player bar's buttons, left to right.
const SHUFFLE: usize = 0;
const PREVIOUS: usize = 1;
const PLAY: usize = 2;
const NEXT: usize = 3;
const REPEAT: usize = 4;

/// The player bar's pictures (shuffle, previous, play, pause, next, repeat, repeat one
/// song), each plain (`muted`, Search's player) and on (`ink`, as Spotify lights shuffle and repeat), at
/// `ICON` as the button column's. Boxicons Filled, the Windows Media tab's (one song =
/// `bx-repeat-one`, Boxicons' repeat with a 1 made inside it; Windows drew a `Badge`
/// tag). Then the speaker by the volume, the top bar's
/// (`crate::speaker_pictures`).
pub struct Player([[image::Handle; 2]; 7], [image::Handle; 3]);

impl Player {
    pub fn new(c: &mp_ui::colours::Colours) -> Self {
        let svgs: [&[u8]; 7] = [
            pic!("bx-shuffle"),
            pic!("bx-skip-previous"),
            pic!("bx-play"),
            pic!("bx-pause"),
            pic!("bx-skip-next"),
            pic!("bx-repeat"),
            pic!("bx-repeat-one"),
        ];
        // Each player picture `ink` on its `wash` button, `on_accent` on an `accent` one.
        Self(svgs.map(|d| [c.on_surface, c.on_primary].map(|colour| mp_ui::icon::svg(d, ICON_LG, colour))), crate::speaker_pictures().map(|d| mp_ui::icon::svg(d, ICON, c.on_surface)))
    }
}

/// What the main page shows: an album, a playlist (none = Downloaded Songs), or nothing.
pub enum Shown<'a> {
    Album(&'a Album),
    Playlist(Option<&'a Playlist>),
    Nothing,
}

impl Library {
    pub fn showing(&self) -> Shown<'_> {
        self.shown_of(&self.place)
    }

    /// The record `place` names, as the main page would show it (also a wall tile's,
    /// for its right-click menu).
    pub fn shown_of(&self, place: &Place) -> Shown<'_> {
        match place {
            Place::Album(key) => self.album(key).map_or(Shown::Nothing, Shown::Album),
            Place::Downloaded => Shown::Playlist(None),
            Place::Playlist(name) => self.playlist(name).map_or(Shown::Nothing, |p| Shown::Playlist(Some(p))),
            _ => Shown::Nothing,
        }
    }

    /// Whether the record shown holds the song playing.
    pub fn shows_playing(&self) -> bool {
        let Some(song) = self.now.song.as_ref() else { return false };
        match self.showing() {
            Shown::Album(a) => self.album_songs(a).contains(song),
            Shown::Playlist(_) => self.playlist_holds(song),
            Shown::Nothing => false,
        }
    }

    /// Whether the big box's tab can be picked (his asks 2026-11-06): Credits and
    /// Discography for an album only, Lyrics while a song plays that has words (or they
    /// are still being found, or couldn't be got: those say so).
    pub fn usable(&self, tab: Tab) -> bool {
        match tab {
            Tab::Tracks | Tab::Search => true,
            Tab::Lyrics => self.now.loaded() && !matches!(self.words.get(&words::key(&self.now)), Some(Words::None)),
            Tab::Credits | Tab::Discography => matches!(self.showing(), Shown::Album(_)),
        }
    }

    /// The tab shown went out of reach (a song with no words came, a playlist opened):
    /// Tracks.
    pub fn mend_tab(&mut self) {
        if !self.usable(self.tab) {
            self.tab = Tab::Tracks;
        }
    }

    /// A player bar button: each steers the playing song (Spotify's, his pick
    /// 2026-11-04; a record starts from a click on one of its songs). Play wakes a
    /// closed player, which picks up where it stopped.
    pub fn press_player(&mut self, i: usize) {
        match i {
            SHUFFLE => {
                self.now.shuffle = !self.now.shuffle;
                now::send(Command::Shuffle(self.now.shuffle));
            }
            PREVIOUS => now::send(Command::Previous),
            NEXT => now::send(Command::Next),
            // Windows' `cycleRepeat`: off, all, one.
            REPEAT => {
                self.now.repeat = match self.now.repeat {
                    Repeat::None => Repeat::Playlist,
                    Repeat::Playlist => Repeat::Track,
                    Repeat::Track => Repeat::None,
                };
                now::send(Command::Repeat(self.now.repeat));
            }
            PLAY => now::send(Command::Toggle),
            _ => {}
        }
    }

    /// The playing song's picture: its album's cover, else YouTube's picture of it
    /// (a playlist's face, `playlist_picture`, for one song), keyed by where it comes from.
    fn song_picture(&self) -> Option<(String, Pic)> {
        let key = self.now.song.as_deref()?;
        let album = key.rsplit_once('/').and_then(|(dir, _)| self.albums.iter().find(|a| a.key == dir));
        if let Some(cover) = album.and_then(|a| a.cover.clone()) {
            return Some((cover.to_string_lossy().into_owned(), Pic::File(cover)));
        }
        let link = self.now.link.clone().or_else(|| self.link_of(key))?;
        youtube_id(&link).map(|id| (id.to_string(), Pic::Tube(id.into())))
    }

    /// Cuts the playing song's picture for the playing box, one cut at a time (a
    /// YouTube picture fetched first, kept for the next time).
    pub fn cut_song_art(&mut self) -> Task<Message> {
        let Some((key, pic)) = self.song_picture() else { return Task::none() };
        if self.song_art_busy || self.song_art.as_ref().is_some_and(|art| art.key == key) {
            return Task::none();
        }
        self.song_art_busy = true;
        let cut = move || {
            let picture = ::image::load_from_memory(&std::fs::read(pic.fetch()?).ok()?).ok()?;
            Some((mp_ui::cover::square_of(&picture, SONG as u32, page::TILE_CORNER), cookie::cut(&picture)))
        };
        mp_ui::off(cut, move |r| Message::SongArt(key.clone(), r.flatten()))
    }

    /// The wheel over the media box or the playing bar: the top bar's step a notch
    /// (`audio::WHEEL`, 5%); the box's glide hands a notch over in small shares.
    pub fn wheel(&mut self, notches: f32) {
        let step = f64::from(crate::audio::WHEEL * notches);
        if step != 0.0 {
            self.set_volume(self.now.volume + step);
        }
    }

    /// The player's volume, while a song is loaded (the wheel, the volume line).
    pub fn set_volume(&mut self, volume: f64) {
        if self.now.loaded() {
            self.now.volume = volume.clamp(0.0, 1.0);
            now::send(Command::Volume(self.now.volume));
        }
    }

    /// The speaker pressed (Spotify's): silent, or back to the volume it had.
    pub fn mute(&mut self) {
        if !self.now.loaded() {
            return;
        }
        let to = if self.now.volume > 0.0 {
            self.unmuted = self.now.volume;
            0.0
        } else {
            self.unmuted
        };
        self.set_volume(to);
    }

    /// The cover's right-click menu (his Decision), the main page's or a wall tile's
    /// (his ask 2026-11-12, the same rows): an album's Download, Uninstall or Remove
    /// from Library; an internet album's Add to Library and Download; your playlist's
    /// picture, Delete and its download part; Saved Tracks its download part only;
    /// Downloaded Songs none. Each row names its record.
    pub fn cover_items<'a>(&'a self, shown: Shown<'a>) -> Vec<Item<'a, Message>> {
        let p = &self.pictures;
        let row = |icon: &Pair, label: &'static str, pick: Message| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked: false, pick });
        let mut items = Vec::new();
        match shown {
            Shown::Album(a) => {
                let busy = self.loading.as_ref().is_some_and(|f| f.key == a.key) || self.queue.contains(&a.key);
                let download = if self.failed.contains(&a.key) { "Download Failed" } else { "Download" };
                if self.is_web(a) {
                    items.push(row(&p.new, "Add to Library", Message::Add(a.key.clone())));
                    items.push(row(&p.download_row, download, Message::Download(a.key.clone())));
                } else if !busy {
                    if self.missing(a) != Some(0) {
                        items.push(row(&p.download_row, download, Message::Download(a.key.clone())));
                    }
                    items.push(if a.songs.is_empty() { row(&p.unlist, "Remove from Library", Message::Remove(a.key.clone())) } else { row(&p.trash_row, "Uninstall", Message::Uninstall(a.key.clone())) });
                }
            }
            Shown::Playlist(Some(l)) => {
                if !playlist::is_saved(l) {
                    items.push(row(&p.image_row, "Choose Picture", Message::Picture(l.name.clone())));
                    items.push(row(&p.unlist, "Delete Playlist", Message::DeletePlaylist(l.name.clone())));
                }
                let failed = self.failed.contains(&playlist::tile_key(&l.name));
                match self.slot(l) {
                    Slot::Download => items.push(row(&p.download_row, if failed { "Download Failed" } else { "Download Playlist" }, Message::DownloadPlaylist(l.name.clone()))),
                    Slot::Uninstall => items.push(row(&p.trash_row, "Uninstall Playlist", Message::UninstallPlaylist(l.name.clone()))),
                    Slot::Busy | Slot::None => {}
                }
            }
            Shown::Playlist(None) | Shown::Nothing => {}
        }
        items
    }

    pub fn main_page(&self) -> Element<'_, Message> {
        let shown = self.showing();
        let s = Surface::Drawer;
        row![self.now_box(), self.big_box(&shown, s), self.button_column(s)].spacing(mp_ui::style::SECTION_GAP).width(drawer_width()).height(PAGE).into()
    }

    /// Which of the big box's pages shows on `s` (the module's head): the left page's
    /// (the wall, on the small box only: the big window's wall is its left column; an
    /// artist's albums), else Search's or the tab's.
    pub fn big_page(&self, s: Surface) -> usize {
        if self.left && (s == Surface::Drawer || matches!(self.aside, Place::Artist(..))) {
            return WALL_PAGE;
        }
        match self.tab {
            Tab::Search => 1,
            Tab::Tracks => 2,
            Tab::Lyrics => 3,
            Tab::Credits => 4,
            Tab::Discography => 5,
        }
    }

    /// The big box: its pages top to bottom, a `mp_ui::style::SECTION_GAP` apart as the drawer's, the
    /// box gliding up or down to the one shown (`mp_ui::slide`, his ask 2026-11-24: the
    /// drawer's slide "but vertically"). Only the page shown is built, and, while a glide
    /// lasts (`Library::glided`), every page, so the ones it passes show what they hold;
    /// the rest are their place, blank (the drawer's other panels are).
    fn big_box<'a>(&'a self, shown: &Shown<'a>, s: Surface) -> Element<'a, Message> {
        let c = self.colours;
        let at = self.big_page(s);
        let gliding = self.glided.is_some_and(|t| t.elapsed() < motion::SPATIAL.duration());
        let (width, height) = match s {
            Surface::Drawer => (Length::Fixed(big_width()), Length::Fixed(PAGE)),
            Surface::Window => (Length::Fill, Length::Fill),
        };
        let pages = (0..PAGES)
            .map(|i| {
                let inside = if i == at || gliding { self.big_page_of(i, shown, s) } else { space().into() };
                boxed(container(inside).width(width).height(height).clip(true), c)
            })
            .collect();
        mp_ui::slide::slide(pages, at).down().gap(mp_ui::style::SECTION_GAP).into()
    }

    /// The small box's wall in the big box (his ask 2026-11-24: "make the album/playlist
    /// covers show only within that section"), its bar up the left side inside the box
    /// (his pick), a gap-2 in as the covers, on the card's `wash` track.
    fn wall_page(&self) -> Element<'_, Message> {
        let bar = container(self.wall_bar(Surface::Drawer)).padding(Padding { right: 0.0, ..Padding::new(SPACE_100) }).height(Length::Fill);
        row![bar, self.tiles(Surface::Drawer)].into()
    }

    /// The small box's left box (his asks 2026-11-21): the playing song's cookie cover
    /// and its bars, the volume as a clock (`cookie`), beside its name and artist over
    /// Caelestia's playback bar (`wavy`) and the player's five buttons, all centred (his
    /// pick). The wheel over it turns the volume; a right-click opens the song's menu.
    fn now_box(&self) -> Element<'_, Message> {
        let (c, n) = (self.colours, &self.now);
        let cover = self.song_picture().and_then(|(key, _)| self.song_art.as_ref().filter(|a| a.key == key)).and_then(|a| a.cookie.clone());
        let one = |s: &str, none: &str, size: f32, colour: iced::Color| -> Element<'_, Message> { centred(if s.is_empty() { none } else { s }.to_string(), size, colour) };
        let names: Element<'_, Message> = if n.loaded() { column![one(&n.title, "Unknown title", TITLE, c.on_surface), one(&n.artist, "Unknown artist", BODY, c.on_surface_variant)].spacing(SPACE_50).into() } else { space().into() };
        let details = column![names, space().height(OVER_BAR), wavy::playback(n, c), space().height(UNDER_BAR), self.player_bar()].align_x(Alignment::Center);
        let inside = row![cookie::cookie(cover, n.playing, n.volume, c.primary, c.secondary_container), container(details).width(Length::Fill).height(Length::Fill).align_y(Alignment::Center)].spacing(SPACE_150);
        let card = boxed(container(inside).padding(SPACE_150).width(Length::Fill).height(PAGE), c);
        let area = mouse_area(card).on_scroll(|d| Message::Wheel(mp_ui::scroll::notches(d)));
        if n.loaded() { area.on_right_press(Message::SongMenu(Target::Playing)).into() } else { area.into() }
    }

    /// The media box: the shown record's cover | its names, facts and buttons; the
    /// wheel over it is the volume.
    fn record<'a>(&'a self, shown: &Shown<'a>, s: Surface) -> Element<'a, Message> {
        let record = boxed(container(row![self.cover(shown, s), self.details(shown, s)].spacing(SPACE_150)).padding(SPACE_150), self.colours);
        mouse_area(record).on_scroll(|d| Message::Wheel(mp_ui::scroll::notches(d))).into()
    }

    /// The big window (Music Window plan step 2, his picks: Spotify's arrangement): the
    /// left column, the wall's bar across over its covers 2 across, scrolling up and
    /// down; beside it the media box as a band over the big box, the button column at
    /// its side; the playing bar across the whole foot. Everything but the column's
    /// width (its covers') and the band's (the cover's) follows the window's size as
    /// niri gives it. An artist's albums show in the big box (his pick).
    pub fn window_view(&self) -> Element<'_, Message> {
        let (c, s) = (self.colours, Surface::Window);
        let shown = self.showing();
        let column_w = super::WINDOW_ACROSS as f32 * (self.side + SPACE_100) + SPACE_100;
        let tiles = boxed(container(self.tiles(s)).width(column_w).height(Length::Fill).clip(true), c);
        let left = column![self.wall_bar(s), tiles].spacing(mp_ui::style::SECTION_GAP).width(column_w);
        let right = column![self.record(&shown, s), row![self.big_box(&shown, s), self.button_column(s)].spacing(mp_ui::style::SECTION_GAP).height(Length::Fill)].spacing(mp_ui::style::SECTION_GAP);
        let body = column![row![left, right].spacing(mp_ui::style::SECTION_GAP).height(Length::Fill), self.playing_bar(s)].spacing(mp_ui::style::SECTION_GAP);
        let panel = c.surface_container;
        let content = container(body).padding(mp_ui::drawer::PAD).width(Length::Fill).height(Length::Fill).style(move |_| container::background(panel));
        let content = measured(content, |at| Message::Window(Surface::Window, at));
        let over = measured(self.over(s), |at| Message::Room(Surface::Window, at));
        mp_ui::scroll::smooth(stack![content, over])
    }

    /// An artist's albums and EPs in the big window's big box: the name over the covers,
    /// wrapping as the Discography tab's, scrolling up and down.
    fn artist_list<'a>(&'a self, name: &'a str) -> Element<'a, Message> {
        let c = self.colours;
        let Some(artist) = &self.artist else { return self.note("Loading") };
        let covers = self.found(&artist.groups, "MusicBrainz", "No albums found.", |list| self.cover_grid(list.iter().collect()));
        let name = text(name).size(TITLE).line_height(LINE_TIGHT).color(c.on_surface);
        let id = lists(Surface::Window)[3].clone();
        let list = mp_ui::scroll::list(container(column![name, covers].spacing(SPACE_150)).padding(SPACE_150), c).id(id.clone()).on_scroll(move |v| Message::Spot(id.clone(), spot(v)));
        list.width(Length::Fill).height(Length::Fill).into()
    }

    /// The playing bar across the box's foot, under both pages (`Library::page`), or
    /// the big window's.
    pub fn playing_bar(&self, s: Surface) -> Element<'_, Message> {
        // The times' blank under their numbers comes off the bottom pad (playing_box).
        let pad = Padding { bottom: SPACE_100 - seek::below(), ..Padding::new(SPACE_100) };
        let width = if s == Surface::Drawer { Length::Fixed(drawer_width()) } else { Length::Fill };
        let bar = boxed(container(self.playing_box(s)).padding(pad).width(width).height(PLAYING), self.colours);
        mouse_area(bar).on_scroll(|d| Message::Wheel(mp_ui::scroll::notches(d))).into()
    }

    /// The cover, the download bar across its bottom while it downloads, waits or failed.
    fn cover<'a>(&'a self, shown: &Shown<'a>, s: Surface) -> Element<'a, Message> {
        let p = &self.pictures;
        let art = self.picture().and_then(|(key, _)| self.art.as_ref().filter(|a| a.key == key)).and_then(|a| a.picture.clone());
        let (face, key): (Element<'_, Message>, Option<String>) = match (shown, art) {
            (Shown::Playlist(None), _) => (self.square(COVER, Some(&p.youtube), COVER_CORNER), None),
            (Shown::Playlist(Some(l)), _) if playlist::is_saved(l) => (self.square(COVER, Some(&p.heart), COVER_CORNER), Some(playlist::tile_key(&l.name))),
            (Shown::Playlist(Some(l)), art) => (art.map_or_else(|| self.square(COVER, None, COVER_CORNER), |a| image(a).width(COVER).height(COVER).into()), Some(playlist::tile_key(&l.name))),
            (Shown::Album(a), art) => (art.map_or_else(|| self.square(COVER, None, COVER_CORNER), |art| image(art).width(COVER).height(COVER).into()), Some(a.key.clone())),
            (Shown::Nothing, _) => (self.square(COVER, None, COVER_CORNER), None),
        };
        let face = match key {
            Some(k) => self.with_bar(face, &k, COVER),
            None => face,
        };
        // In the big window a click does nothing (his pick): its covers are always there.
        let area = mouse_area(face).on_right_press(Message::CoverMenu(self.place.clone()));
        if s == Surface::Window { area.into() } else { area.on_press(Message::ToWall).interaction(mouse::Interaction::Pointer).into() }
    }

    /// A cover `side` square with the download bar across its bottom (the main page's
    /// and the wall's, his Decision "Download news").
    pub fn with_bar<'a>(&'a self, face: Element<'a, Message>, key: &str, side: f32) -> Element<'a, Message> {
        match self.download_bar(key, side) {
            Some(bar) => stack![face, container(bar).width(side).align_bottom(side)].into(),
            None => face,
        }
    }

    /// Gap-1 tall: the accent filling done / total while it downloads, an empty track
    /// while it waits, the error colour once it failed (his Decision "Download news").
    fn download_bar(&self, key: &str, side: f32) -> Option<Element<'_, Message>> {
        let c = self.colours;
        let (part, colour) = match &self.loading {
            Some(f) if f.key == key => (f.done as f32 / f.total.max(1) as f32, c.primary),
            _ if self.queue.iter().any(|k| k == key) => (0.0, c.primary),
            _ if self.failed.contains(key) => (1.0, c.error),
            _ => return None,
        };
        let strip = move |w: f32, colour: iced::Color| container(space()).width(w).height(SPACE_50).style(move |_| container::background(colour));
        Some(stack![strip(side, c.secondary_container), strip((side * part).round(), colour)].into())
    }

    /// The record's names (title, artist, facts) over its buttons, centred both ways
    /// (his ask 2026-11-04). A name too long for the box starts at its left and is cut.
    fn details<'a>(&'a self, shown: &Shown<'a>, s: Surface) -> Element<'a, Message> {
        let c = self.colours;
        let middle = |e: Element<'a, Message>| -> Element<'a, Message> { container(e).width(Length::Fill).align_x(Horizontal::Center).clip(true).into() };
        let one = |s: String, size: f32, colour: iced::Color| middle(text(s).size(size).line_height(LINE_TIGHT).color(colour).wrapping(text::Wrapping::None).into());
        let names: Vec<Element<'_, Message>> = match shown {
            Shown::Album(a) => {
                let r = self.release(a);
                vec![one(a.title.clone(), TITLE, c.on_surface), middle(self.artist_link(a, r)), one(self.facts(a, r).join(" · "), BODY, c.on_surface_variant)]
            }
            Shown::Playlist(_) => {
                let (artists, facts) = self.playlist_facts();
                vec![middle(self.playlist_title(s)), one(artists, BODY, c.on_surface), one(facts, BODY, c.on_surface_variant)]
            }
            Shown::Nothing => Vec::new(),
        };
        // One gap between every row, the buttons too (his ask 2026-11-04: "even"): their
        // pictures sit (SLOT - ICON) / 2, a gap-2, inside their cells, so the cells touch
        // the facts and the pictures are as far under them as the facts are under the
        // artist (his ask 2026-11-08, the pill gone: "the same").
        let names = column(names).spacing(SPACE_100).align_x(Alignment::Center);
        let middle: Element<'_, Message> = match self.album_bar(shown, s) {
            Some(album) => column![names, album].align_x(Alignment::Center).into(),
            None => names.into(),
        };
        // The big window's take the band's width (narrower or wider than the box's).
        let width = if s == Surface::Drawer { Length::Fixed(DETAILS) } else { Length::Fill };
        container(middle).width(width).height(COVER).align_y(Alignment::Center).into()
    }

    /// Spotify's bottom bar (his ask 2026-11-08; its parts his asks since 2026-11-04):
    /// the playing song's cover and its title over its artist on the left, the player's
    /// buttons over the seek bar in the middle (`MIDDLE`), the speaker and the volume
    /// line at the far right. A right-click on the song opens its menu (his ask
    /// 2026-11-06). Nothing playing: an empty square.
    fn playing_box(&self, s: Surface) -> Element<'_, Message> {
        let c = self.colours;
        let n = &self.now;
        let art = self.song_picture().and_then(|(key, _)| self.song_art.as_ref().filter(|a| a.key == key)).and_then(|a| a.picture.as_ref());
        // Too long for its third, a name slides (his pick 2026-11-04).
        let one = |s: &str, none: &str, size: f32, colour: iced::Color| -> Element<'_, Message> { sliding(if s.is_empty() { none } else { s }.to_string(), size, colour) };
        let names: Element<'_, Message> = if n.loaded() { column![one(&n.title, "Unknown title", BODY, c.on_surface), one(&n.artist, "Unknown artist", SMALL, c.on_surface_variant)].spacing(SPACE_50).into() } else { space().into() };
        let names = container(names).width(Length::Fill).height(SONG).align_y(Alignment::Center);
        // The middle `MIDDLE` of the box's width, the song and the volume the rest
        // evenly; in the big window the same shares of its width.
        let (side, middle) = match s {
            Surface::Drawer => (Length::Fill, Length::Fixed(drawer_width() * MIDDLE)),
            Surface::Window => (Length::FillPortion(((1.0 - MIDDLE) * 5.0).round() as u16), Length::FillPortion((MIDDLE * 10.0).round() as u16)),
        };
        let song = container(row![self.face(art, SONG), names].spacing(SPACE_150)).width(side);
        let song: Element<'_, Message> = if n.loaded() { mouse_area(song).on_right_press(Message::SongMenu(Target::Playing)).into() } else { song.into() };
        // The times' numbers' ink as far off the box's bottom as the buttons' track is off
        // its top (his ask 2026-11-04): the row goes down by the blank under them.
        let below = seek::below();
        let controls = column![self.player_bar(), seek::seek(n, c)].spacing(SPACE_50 + below).align_x(Alignment::Center).width(middle);
        // The speaker's picture a bar button's: its blank is the gap to the line.
        let speaker = self.pictures.player.1[crate::speaker(n.volume, false)].clone();
        let speaker = mouse_area(bar::icon(speaker)).on_press(Message::Mute).interaction(mouse::Interaction::Pointer);
        let volume = row![speaker, seek::volume(n.volume, c, Message::Volume)].align_y(Alignment::Center);
        let volume = container(volume).width(side).height(SONG).align_x(Horizontal::Right).align_y(Alignment::Center);
        row![song, controls, volume].spacing(SPACE_150).height(SONG + below).into()
    }

    /// Shuffle, previous, play / pause, next, repeat as Caelestia's media buttons (his
    /// ask 2026-11-22; `modules/dashboard/media/Details.qml` @0e6da61): a row 4 apart
    /// across the room, `CONTROL_LG` tall (Caelestia's 48), round `wash` buttons with an
    /// `ink` picture, play `accent` filling the room between; shuffle and repeat 3/4 as
    /// wide as tall (Caelestia's 36 of 48), previous and next square. Shuffle on, repeat
    /// on (turned to repeat-once for one song) and play while a song plays are `accent`
    /// with corners 12 (Caelestia's `checked`); the one held eases to 8 and grows 24
    /// wider, its neighbours giving way (`mp_ui::press::row`). Pictures 20 (Caelestia's
    /// middle three are larger: no rulebook size between 20 and 40).
    fn player_bar(&self) -> Element<'_, Message> {
        let (c, n) = (self.colours, &self.now);
        let pictures = [0, 1, if n.playing { 3 } else { 2 }, 4, if n.repeat == Repeat::Track { 6 } else { 5 }];
        let on = |i: usize| match i {
            SHUFFLE => n.shuffle,
            REPEAT => n.repeat != Repeat::None,
            PLAY => n.playing,
            _ => false,
        };
        let side = (CONTROL_LG * 0.75).round();
        let items = (0..5)
            .map(|i| {
                let lit = on(i) || i == PLAY;
                let (face, words) = if lit { (c.primary, c.on_primary) } else { (c.secondary_container, c.on_surface) };
                let picture = image(self.pictures.player.0[pictures[i]][lit as usize].clone()).width(ICON_LG as f32).height(ICON_LG as f32);
                let look = Look { face, words, rest: [if on(i) { CORNER_MEDIUM } else { CORNER_FULL }; 4], held: Some(CORNER_SMALL) };
                let width = match i {
                    SHUFFLE | REPEAT => Width::Fixed(side),
                    PLAY => Width::Fill,
                    _ => Width::Fixed(CONTROL_LG),
                };
                press::item(picture, look, Some(Message::Player(i)), width)
            })
            .collect();
        press::row(items, SPACE_50, CONTROL_LG).into()
    }

    /// The shown record's save to playlist and send to queue, in the big window only (his
    /// ask 2026-11-21: off the small box; the album's rating and status went from music
    /// entirely, his ask the same day). Each button's place is kept for its menu.
    fn album_bar<'a>(&'a self, shown: &Shown<'a>, s: Surface) -> Option<Element<'a, Message>> {
        let target = match shown {
            Shown::Album(_) => Target::Album,
            Shown::Playlist(_) => Target::Playlist,
            Shown::Nothing => return None,
        };
        let c = self.colours;
        let p = &self.page_pictures;
        let end = page::end_pad();
        let face = |kind: usize| -> Element<'_, Message> { page::cell(if kind == SAVE { &p.save } else { &p.queue }, None::<(&str, f32)>, false, c.on_surface, end) };
        let press = |kind: usize| match kind {
            SAVE => Message::SaveMenu(target.clone(), SAVE),
            _ => Message::Send(target.clone()),
        };
        // Pictures only (his ask 2026-11-08: the pill gone, as the player's), a gap-1 apart
        // as the bar's items; each one's place kept for its menu.
        let cells = [SAVE, page::QUEUE].into_iter().map(|k| measured(mouse_area(face(k)).on_press(press(k)).interaction(mouse::Interaction::Pointer), move |at| Message::PageCell(s, k, at)).into());
        Some(row(cells).spacing(SPACE_50).into())
    }

    /// Big box page `page`: the wall or an artist's albums, Search, a list scrolling on
    /// its own, or the playing song's words; nothing where the record has none (a
    /// playlist's Credits).
    fn big_page_of<'a>(&'a self, page: usize, shown: &Shown<'a>, s: Surface) -> Element<'a, Message> {
        let c = self.colours;
        match (page, shown) {
            (WALL_PAGE, _) => match &self.aside {
                Place::Artist(_, name) if s == Surface::Drawer => self.artist_view(name),
                Place::Artist(_, name) => self.artist_list(name),
                _ if s == Surface::Drawer => self.wall_page(),
                _ => space().into(),
            },
            (1, _) => self.search_page(s),
            (2, Shown::Album(a)) => self.scrolled(self.songs(a, self.release(a)), s),
            (2, Shown::Playlist(_)) => self.scrolled(self.playlist_rows(), s),
            (3, _) => {
                let words = self.words.get(&words::key(&self.now));
                container(lyrics::lyrics(words, self.now.loaded().then_some(&self.now), c)).padding([0.0, SPACE_150]).into()
            }
            (4, Shown::Album(a)) => self.scrolled(self.credits(a, self.release(a)), s),
            (5, Shown::Album(a)) => self.scrolled(self.discography(a, self.release(a)), s),
            _ => space().into(),
        }
    }

    /// A list filling the big box, in the lists' margin (`mp_ui::scroll::margin`: the
    /// calendar's hours', its bar in the card's right margin, running the card's height),
    /// so `page::ROW`'s six rows fill it evenly.
    fn scrolled<'a>(&self, content: Element<'a, Message>, s: Surface) -> Element<'a, Message> {
        let list = mp_ui::scroll::list(container(content).padding(mp_ui::scroll::clear()), self.colours).id(box_scroll(s)).on_scroll(move |v| {
            let y = v.absolute_offset().y;
            Message::Scrolled(s, spot(v), v.content_bounds().height - v.bounds().height - y <= playlist::MORE)
        });
        container(list.card(true).width(Length::Fill).height(Length::Fill)).padding(mp_ui::scroll::margin()).into()
    }

    /// Search, then the big box's tabs, in one pill down a column (`bar::Bar`, on the card;
    /// his ask 2026-11-08: the search pill joined to the tabs' pill), its accent resting
    /// on the shown tab; a tab out of reach greyed out, taking no click and no accent
    /// (his ask 2026-11-06).
    ///
    /// The box's column ends in the big window's button (Music Window plan step 2): the
    /// box slides away and the window opens, comes forward or, in front, closes. In the
    /// big window no tab is lit while an artist's albums fill the big box.
    fn button_column(&self, s: Surface) -> Element<'_, Message> {
        let glass = &self.pictures.search;
        let tabs: Vec<_> = std::iter::once((Tab::Search, glass)).chain(Tab::ALL.into_iter().zip(&self.page_pictures.tabs)).collect();
        let press = |m: Message, face: Element<'static, Message>| -> Element<'static, Message> { mouse_area(face).on_press(m).interaction(mouse::Interaction::Pointer).into() };
        let mut plain: Vec<_> = tabs.iter().map(|&(t, p)| if self.usable(t) { press(Message::Tab(t), bar::icon(p.get(false))) } else { bar::faded(p.get(false)) }).collect();
        let mut lit: Vec<_> = tabs.iter().map(|&(t, p)| if self.usable(t) { bar::icon(p.get(true)) } else { bar::faded(p.get(false)) }).collect();
        // The small box's ends: the wall's button first (his ask 2026-11-21, his pick "At
        // the top"; till then a press on the cover went there), the big window's last.
        let lead = usize::from(s == Surface::Drawer);
        if s == Surface::Drawer {
            let (albums, big) = (&self.pictures.albums, &self.pictures.window);
            plain.insert(0, press(Message::ToWall, bar::icon(albums.get(false))));
            lit.insert(0, bar::icon(albums.get(true)));
            plain.push(press(Message::BigWindow, bar::icon(big.get(false))));
            lit.push(bar::icon(big.get(true)));
        }
        let skip = (0..tabs.len()).filter(|&i| !self.usable(tabs[i].0)).map(|i| i + lead).collect();
        // The wall's page lights the wall's button; an artist's albums none.
        let rest = match self.big_page(s) {
            WALL_PAGE if matches!(self.aside, Place::Artist(..)) => None,
            WALL_PAGE => Some(0),
            _ => tabs.iter().position(|(t, _)| *t == self.tab).map(|i| i + lead),
        };
        Bar::new(plain, lit, rest, None, &self.colours).on(self.colours.surface_container).skip(skip).into()
    }
}

/// The box's content width, every page's.
fn drawer_width() -> f32 {
    mp_ui::drawer::MUSIC
}

/// The small box's big box: `ACROSS` of the wall's covers, a gap-2 round and between
/// them, beside the wall's bar a gap-2 in (`wall_page`), so the wall shows whole covers.
pub fn big_width() -> f32 {
    SPACE_100 + bar::THICK + ACROSS * (crate::music::wall().1 + SPACE_100) + SPACE_100
}
