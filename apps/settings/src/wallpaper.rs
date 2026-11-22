//! The Wallpaper page (Wallpaper Changer plan, his picks 2026-11-22; Caelestia's nexus
//! `WallpaperAndStyle` + `WallpaperSelect` on one page): the picture on now big at the
//! top, cut as it sits on the screen this window is on; Add pictures under it (the
//! desktop's Open window, the picks copied into the folder); then every JPEG and PNG
//! in ~/Pictures/Wallpapers as a tile in its own shape, all one height, its name under
//! it, each row centred. A click writes the record (~/.config/mp-ui/wallpaper) and
//! tells mp-wallpaper (SIGUSR1), which cuts it for each screen and has mp-theme make
//! the colours from it; the big picture changes on mp-theme's tap, once the desktop has.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::{fs, io};

use iced::widget::{column, container, image, mouse_area, row, scrollable, space, text};
use iced::{Alignment, Element, Length, Task, mouse};
use mp_ui::colours::{self, Colours};
use mp_ui::style::{BODY, GAP_2, GAP_3, GAP_4, HEADER, LINE_TIGHT, ROUND_LARGE, ROUND_LARGER, SMALL};
use mp_ui::{ask, cover, scroll};

use crate::Message;

/// The big picture's height and each tile's (to tune live). Corners Caelestia's: the
/// big one its `wallWrapper`'s `rounding.large`, a tile its `WallItem`'s
/// `largeIncreased`.
const BIG: u32 = 220;
const TILE: u32 = 140;
/// Pictures read at once: each is read whole before it is shrunk (a 4592 x 2584 one
/// is ~36 MB while read), so a full folder doesn't all land in memory together.
const READING: usize = 2;

/// The folder the tiles come from (Caelestia's `wallpaperDir` default too).
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures/Wallpapers")
}

/// The record of the picture on now: one line, read by mp-wallpaper.
fn record_file() -> PathBuf {
    colours::config_dir().join("mp-ui/wallpaper")
}

fn read_record() -> Option<PathBuf> {
    let line = fs::read_to_string(record_file()).ok()?;
    Some(PathBuf::from(line.trim_end_matches(['\r', '\n']))).filter(|p| !p.as_os_str().is_empty())
}

/// Through a temporary file, so mp-wallpaper never reads half of it.
fn write_record(picture: &Path) -> io::Result<()> {
    let file = record_file();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let tmp = file.with_extension("tmp");
    fs::write(&tmp, format!("{}\n", picture.display()))?;
    fs::rename(tmp, file)
}

/// mp-wallpaper told the record holds a new picture (SIGUSR1); false when it isn't
/// running.
fn tell_wallpaper() -> bool {
    let mut told = false;
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if fs::read_to_string(entry.path().join("comm")).is_ok_and(|name| name.trim_end() == "mp-wallpaper")
            && let Ok(pid) = entry.file_name().to_string_lossy().parse::<libc::pid_t>()
        {
            // SAFETY: sends a signal; reads and writes nothing.
            told |= unsafe { libc::kill(pid, libc::SIGUSR1) } == 0;
        }
    }
    told
}

/// A picture in the folder: its tile once read.
pub struct Picture {
    path: PathBuf,
    name: String,
    /// The tile's width: `TILE` tall in the picture's own shape.
    width: u32,
    tile: Option<image::Handle>,
}

/// Every JPEG and PNG in the folder (links followed), by name, each tile's width from
/// its file's header alone.
fn pictures() -> Vec<Picture> {
    let mut found: Vec<Picture> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let kind = path.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(kind.as_str(), "jpg" | "jpeg" | "png") || !path.is_file() {
                return None;
            }
            let (w, h) = ::image::ImageReader::open(&path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
            let width = (TILE as f32 * w as f32 / h.max(1) as f32).round().max(1.0) as u32;
            Some(Picture { name: path.file_stem()?.to_string_lossy().into_owned(), path, width, tile: None })
        })
        .collect();
    found.sort_by_key(|p| p.name.to_lowercase());
    found
}

/// `path` read and cut to `w` x `h` (its middle kept), corners `corner`.
fn read(path: &Path, w: u32, h: u32, corner: f32) -> Option<image::Handle> {
    let picture = ::image::open(path).map_err(|e| eprintln!("mp-settings: reading {}: {e}", path.display())).ok()?;
    Some(cover::fill(&picture, w, h, corner))
}

#[derive(Default)]
pub struct Page {
    pictures: Vec<Picture>,
    /// Tiles not read yet, read `READING` at a time.
    waiting: VecDeque<usize>,
    /// The record's picture, its big copy, and the size of the screen this window is
    /// on (its shape); the picture's own shape when niri doesn't say.
    on_now: Option<PathBuf>,
    big: Option<image::Handle>,
    screen: Option<(u32, u32)>,
    adding: bool,
}

impl Page {
    /// The page picked: the folder and the record read again (Display's way), the
    /// tiles and the big picture read off the window's thread.
    pub fn open(&mut self, screen: Option<(u32, u32)>) -> Task<Message> {
        self.screen = screen;
        self.pictures = pictures();
        self.waiting = (0..self.pictures.len()).collect();
        self.on_now = read_record();
        self.big = None;
        let mut tasks: Vec<Task<Message>> = (0..READING).map(|_| self.next_tile()).collect();
        tasks.push(self.read_big());
        Task::batch(tasks)
    }

    /// The big picture's width: `BIG` tall in the screen's shape.
    fn big_width(&self) -> Option<u32> {
        let (w, h) = self.screen?;
        Some((BIG as f32 * w as f32 / h.max(1) as f32).round() as u32)
    }

    fn read_big(&self) -> Task<Message> {
        let Some(path) = self.on_now.clone() else { return Task::none() };
        let width = self.big_width();
        mp_ui::off(
            move || {
                let width = width.or_else(|| ::image::image_dimensions(&path).ok().map(|(w, h)| (BIG as f32 * w as f32 / h.max(1) as f32).round() as u32))?;
                Some((path.clone(), read(&path, width, BIG, ROUND_LARGE)?))
            },
            |got| Message::Big(got.flatten()),
        )
    }

    fn next_tile(&mut self) -> Task<Message> {
        let Some(i) = self.waiting.pop_front() else { return Task::none() };
        let (path, width) = (self.pictures[i].path.clone(), self.pictures[i].width);
        mp_ui::off(move || read(&path, width, TILE, ROUND_LARGER).map(|tile| (path, tile)), |got| Message::Tile(got.flatten()))
    }

    /// A tile read (or not): it shows, and the next one is read.
    pub fn tile(&mut self, got: Option<(PathBuf, image::Handle)>) -> Task<Message> {
        if let Some((path, tile)) = got
            && let Some(p) = self.pictures.iter_mut().find(|p| p.path == path)
        {
            p.tile = Some(tile);
        }
        self.next_tile()
    }

    /// The big picture read (or not), if it is still the record's.
    pub fn big(&mut self, got: Option<(PathBuf, image::Handle)>) {
        if let Some((path, big)) = got
            && self.on_now.as_ref() == Some(&path)
        {
            self.big = Some(big);
        }
    }

    /// A tile clicked: the record and mp-wallpaper told; the picture on now does
    /// nothing. mp-wallpaper takes the last one asked when clicks come quicker than
    /// its cuts.
    pub fn pick(&mut self, path: PathBuf) {
        if self.on_now.as_ref() == Some(&path) {
            return;
        }
        let before = read_record();
        if let Err(e) = write_record(&path) {
            eprintln!("mp-settings: writing {}: {e}", record_file().display());
        } else if !tell_wallpaper() {
            eprintln!("mp-settings: mp-wallpaper isn't running: the wallpaper stays");
            if let Some(before) = before {
                let _ = write_record(&before);
            }
        }
    }

    /// mp-theme's tap: a new picture in the record has landed (its colours are made).
    pub fn tapped(&mut self) -> Task<Message> {
        let record = read_record();
        if record == self.on_now {
            return Task::none();
        }
        self.on_now = record;
        self.big = None;
        self.read_big()
    }

    /// Add pictures: the desktop's Open window, the picks copied into the folder,
    /// then the page read again.
    pub fn add(&mut self) -> Task<Message> {
        if std::mem::replace(&mut self.adding, true) {
            return Task::none();
        }
        mp_ui::off(
            || {
                for from in mp_ui::portal::open("Add pictures", Some(("Pictures", &["image/jpeg", "image/png"])), true) {
                    if let Err(e) = copy_in(&from) {
                        eprintln!("mp-settings: adding {}: {e}", from.display());
                    }
                }
            },
            |_| Message::Added,
        )
    }

    pub fn added(&mut self) -> Task<Message> {
        self.adding = false;
        self.open(self.screen)
    }

    pub fn view(&self, c: &Colours) -> Element<'_, Message> {
        let centred = |e: Element<'static, Message>| container(e).width(Length::Fill).align_x(Alignment::Center);
        let big: Element<'_, Message> = match (&self.big, self.big_width()) {
            (Some(big), _) => image(big.clone()).into(),
            (None, Some(w)) => space().width(w as f32).height(BIG as f32).into(),
            (None, None) => space().height(BIG as f32).into(),
        };
        let add = ask::choice("Add pictures", c.wash, c.ink, Message::AddPictures);
        let tiles: Element<'_, Message> = if self.pictures.is_empty() {
            text("No pictures in Pictures > Wallpapers yet.").size(BODY).line_height(LINE_TIGHT).color(c.faint).into()
        } else {
            row(self.pictures.iter().map(|p| self.tile_view(p, c))).spacing(GAP_4).width(Length::Fill).wrap().vertical_spacing(GAP_3).align_x(Alignment::Center).into()
        };
        let body = column![centred(big), centred(add), container(tiles).width(Length::Fill).align_x(Alignment::Center)].spacing(GAP_4);
        let title = text("Wallpaper").size(HEADER).line_height(LINE_TIGHT).color(c.ink);
        column![title, scroll::smooth(scroll::styled(scrollable(body).height(Length::Fill), *c))].spacing(GAP_2).into()
    }

    /// One tile: the picture (its room kept while it is read), its name under it.
    fn tile_view<'a>(&self, p: &'a Picture, c: &Colours) -> Element<'a, Message> {
        let (w, h) = (p.width as f32, TILE as f32);
        let face: Element<'a, Message> = match &p.tile {
            Some(tile) => image(tile.clone()).width(w).height(h).into(),
            None => space().width(w).height(h).into(),
        };
        let name = text(p.name.as_str()).size(SMALL).line_height(LINE_TIGHT).color(c.muted).width(w).align_x(Alignment::Center);
        mouse_area(column![face, name].spacing(GAP_2)).on_press(Message::Wallpaper(p.path.clone())).interaction(mouse::Interaction::Pointer).into()
    }
}

/// `from` copied into the folder; a name already there gets " 2" (" 3", ...) before
/// its ending. A picture already in the folder stays as it is.
fn copy_in(from: &Path) -> io::Result<()> {
    let dir = folder();
    if from.parent() == Some(dir.as_path()) {
        return Ok(());
    }
    fs::create_dir_all(&dir)?;
    let stem = from.file_stem().unwrap_or_default().to_string_lossy();
    let ending = from.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut to = dir.join(format!("{stem}{ending}"));
    for n in 2.. {
        if !to.exists() {
            break;
        }
        to = dir.join(format!("{stem} {n}{ending}"));
    }
    fs::copy(from, to).map(|_| ())
}
