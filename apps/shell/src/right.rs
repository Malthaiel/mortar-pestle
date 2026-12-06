//! The right panel (Right Panel Split step 3, his asks 2026-11-26): out of the frame's right
//! side on the bar menu's sheet (`Popout::side`), between the bell's menu and the tools
//! (Caelestia's sidebar, `modules/drawers/Panels.qml` @0e6da61: `anchors.top:
//! notifications.bottom`, `anchors.bottom: utilities.top`), opened from the right edge's
//! band. Its tabs Notes | Scribe | Browser bare on its top (his pick: Caelestia's
//! dashboard way, no box), side by side in `mp_ui::slide`; Scribe records a game call to
//! be turned into words (`scribe.rs`, Scribe plan step 2); Browser an empty box for now
//! (his words: "swapping to the browser panel just goes to an empty panel for right now").
//!
//! Notes (Voice Notes' Notes tab, moved here 2026-11-26): one picked page drawn as Notes
//! draws it (`mp_ui::page`, its acts through `page::reading`), re-read when its file
//! changes; its links open in Notes, web ones in the browser. Its top row: the page's name,
//! the voice button (Voice Notes step 5: while on, `mp-voice` adds each hold's words to the
//! page's end instead of typing them; greyed with no page, his pick) and Pick a Page (the
//! desktop's Open window). No page yet: the top row alone (his pick). Two more before the
//! voice button (his asks 2026-11-26): the time button (lit: each voice line on the page
//! starts with the time in bold, as the top bar's clock writes it; `voice-stamp`, greyed
//! with no page) and the dictionary button (lit while one is picked), its menu None, the
//! dictionaries added, Add a Dictionary (the Open window): a dictionary is a page of words,
//! one a line, that the voice model leans toward on every hold (`voice-words`, read by
//! `mp-voice`). The dictionaries and Scribe's groups are one kind of list (`Pages`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use iced::widget::{Id, column, container, space, text};
use iced::{Element, Length, Point, Rectangle, Size, Task, Vector};
use mp_job::scribe as job;
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::Pair;
use mp_ui::measured::measured;
use mp_ui::page::links::{Dest, Index};
use mp_ui::page::reading::Reading;
use mp_ui::page::{self, Act, Kind, Page, vault};
use mp_ui::style::{BODY, ICON, SECTION_GAP, SPACE_50, SPACE_150, SPACE_200};
use mp_ui::{card, drop, pic, scroll, slide, tabs};
use serde_json::json;

use crate::record::Live;
use crate::{hold, niri, side};

mod scribe;

#[derive(Debug, Clone)]
pub enum Msg {
    Tab(usize),
    /// Pick a Page pressed; the Open window's answer.
    Pick,
    Picked(Option<PathBuf>),
    /// The voice button.
    Voice,
    /// The time button.
    Stamp,
    /// The dictionary button (its menu shown or hidden), where it was laid out.
    Words,
    WordsAt(Rectangle),
    /// A page list's menu (`Pages`): a pick (`None`: none), its Add row and the Open
    /// window's answer, a click off the menu.
    PickPage(Which, Option<usize>),
    AddPage(Which),
    AddedPage(Which, Option<PathBuf>),
    ListShut,
    Page(Act),
    /// The page's room changed: told as its own message, which builds every surface
    /// again (`crate::redraws` builds none for the page's places).
    Room,
    CopyDone(u64),
    Frame(iced::time::Instant),
    /// The page's folder changed (`watch`).
    Changed,
    /// Scribe: a recording started (`true`: with video), paused or stopped (the shell's
    /// own: `capture.rs` runs them); its folder changed (`watch`) and what was read there.
    Record(bool),
    Pause,
    Stop,
    Jobs,
    JobsRead(Option<(Vec<scribe::Job>, scribe::Lengths)>),
    /// Scribe's Setup: the Group, Instructions and AI rows (each its menu at the pointer), a
    /// model picked, the Folder row and the Open window's answer. A recording's Run, a done
    /// one's Run Again (Claude only, step 5), its job seen started (or given up on), a done
    /// one's Open and Answer (its words page or Claude's answer in the Notes tab, his picks
    /// 2026-12-05 / 2026-12-06).
    Group,
    Instructions,
    Model,
    PickModel(usize),
    Folder,
    FolderPicked(Option<PathBuf>),
    Run(PathBuf),
    Again(PathBuf),
    Started(bool),
    Open(PathBuf),
    /// Naming a done job's voices (Scribe plan step 4, his picks 2026-12-06): its Names
    /// button (the naming shown or hidden); a voice's Play (its clip); its name button (the
    /// list at the pointer: the group's names, Someone Else, Skip) for the recording and the
    /// name the page shows; a name picked (`None`: Skip), Someone Else, the typing and its
    /// Enter; `mp-scribe name` done.
    Names(PathBuf),
    Hear(PathBuf),
    NameList(PathBuf, String),
    NamePick(Option<usize>),
    NameElse,
    NameTyped(String),
    NameDone,
    Named,
    /// Type a Group (his ask 2026-12-06: type a group in a pop-up or pick its file): the
    /// pop-up opened, its name and names typed, Enter on the name, Save, Cancel.
    TypeGroup,
    /// Edit Group: the pop-up filled with the picked group (his ask 2026-12-06).
    EditGroup,
    GroupCancel,
    GroupName(String),
    GroupNames(String),
    GroupNext,
    GroupSave,
}

/// A list of pages picked from (`Pages`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Which {
    Words,
    Group,
    Instructions,
    /// A voice's names (Scribe's naming) and Claude's models: not `Pages` lists.
    Voice,
    Model,
}

/// Pages added through the Open window and the one picked: the dictionaries (mp-voice's
/// model leans on the picked one's words, `voice-words`), Scribe's groups (one name a line,
/// the first him: `mp-scribe --group`) and Scribe's instructions (Claude's system prompt:
/// `mp-scribe --instructions`, step 5). One list's code for every such row.
struct Pages {
    /// The pages added, one path a line; the one picked, its path (no file: none).
    list: PathBuf,
    pick: PathBuf,
    /// Those still there, with their names.
    added: Vec<(PathBuf, String)>,
    picked: Option<PathBuf>,
}

impl Pages {
    fn load(list: PathBuf, pick: PathBuf) -> Self {
        let added = std::fs::read_to_string(&list).unwrap_or_default().lines().map(PathBuf::from).filter(|p| p.is_file()).map(|p| (p.clone(), name(&p))).collect();
        let picked = std::fs::read_to_string(&pick).ok().map(|t| PathBuf::from(t.trim_end())).filter(|p| p.is_file());
        Self { list, pick, added, picked }
    }

    /// Page `i` picked, or none.
    fn choose(&mut self, i: Option<usize>) {
        self.picked = i.and_then(|i| self.added.get(i)).map(|d| d.0.clone());
        set_file(&self.pick, self.picked.as_ref().map(|p| p.to_string_lossy().into_owned()).as_deref());
    }

    /// `old` (a page added) now at `new` under its new name, still picked if it was.
    fn moved(&mut self, old: &Path, new: PathBuf) {
        if let Some(d) = self.added.iter_mut().find(|d| d.0 == old) {
            *d = (new.clone(), name(&new));
        }
        let list: String = self.added.iter().map(|d| format!("{}\n", d.0.display())).collect();
        if let Err(e) = mp_save::save(&self.list, list) {
            eprintln!("mp-shell: {}: {e}", self.list.display());
        }
        if self.picked.as_deref() == Some(old) {
            set_file(&self.pick, Some(&new.to_string_lossy()));
            self.picked = Some(new);
        }
    }

    /// `page` added (once) and picked.
    fn add(&mut self, page: PathBuf) {
        if !self.added.iter().any(|d| d.0 == page) {
            self.added.push((page.clone(), name(&page)));
            let list: String = self.added.iter().map(|d| format!("{}\n", d.0.display())).collect();
            if let Err(e) = mp_save::save(&self.list, list) {
                eprintln!("mp-shell: {}: {e}", self.list.display());
            }
        }
        set_file(&self.pick, Some(&page.to_string_lossy()));
        self.picked = Some(page);
    }

    /// Its menu: None, each page, then `add`.
    fn rows<'a>(&'a self, which: Which, add: &'a str) -> Vec<drop::Item<'a, Msg>> {
        let plain = |label: &'a str, picked: bool, pick: Msg| drop::Item::Plain(drop::Plain { label, picked, pick });
        let mut rows = vec![plain("None", self.picked.is_none(), Msg::PickPage(which, None))];
        rows.extend(self.added.iter().enumerate().map(|(i, d)| plain(d.1.as_str(), self.picked.as_ref() == Some(&d.0), Msg::PickPage(which, Some(i)))));
        rows.push(plain(add, false, Msg::AddPage(which)));
        rows
    }
}

/// Its pictures, made with it: the two tabs' (`muted`, lit `accent`), the top row's
/// (`ask::toggle` draws them in its own colours), and the page's own (the round tick's
/// check, a code block's copy picture and its check: Notes').
pub struct Pictures {
    tabs: [Pair; 3],
    mic: Pair,
    clock: Pair,
    book: Pair,
    /// Pick a Page's.
    pick: Pair,
    /// The dictionary menu's check on its pick.
    picked: Pair,
    tick: Pair,
    copy: Pair,
    copied: Pair,
    /// Scribe's Record box: Audio is `mic`'s.
    video: Pair,
    pause: Pair,
    play: Pair,
    stop: Pair,
    /// Scribe's job rows: Run (the tab's own picture: speech to words), Open (the Notes
    /// tab's: the words page goes there).
    run: Pair,
    open: Pair,
    /// A voice's name button and a done job's Names (a voice's Play is `play`).
    name: Pair,
    /// A done job's Answer (Claude's page) and Run Again (Claude only).
    answer: Pair,
    again: Pair,
}

impl Pictures {
    pub fn new(c: &Colours) -> Self {
        let tab = |data: &'static [u8]| Pair::new(data, mp_ui::style::ICON_LG, c.on_surface_variant, c.primary);
        Self {
            tabs: [tab(pic!("bx-file-detail")), tab(pic!("bx-captions")), tab(pic!("bx-globe"))],
            mic: Pair::new(pic!("bx-microphone"), ICON, c.on_surface, c.on_primary),
            clock: Pair::new(pic!("bx-clock"), ICON, c.on_surface, c.on_primary),
            book: Pair::new(pic!("bx-book"), ICON, c.on_surface, c.on_primary),
            pick: Pair::new(pic!("bx-folder-open"), ICON, c.on_surface, c.on_primary),
            picked: Pair::new(pic!("bx-check"), ICON, c.on_surface, c.on_surface),
            tick: Pair::new(pic!("bx-check"), ICON, c.on_primary, c.on_primary),
            copy: Pair::new(pic!("bx-copy"), ICON, c.on_surface_variant, c.on_surface),
            copied: Pair::new(pic!("bx-check"), ICON, c.success, c.success),
            video: Pair::new(pic!("bx-video"), ICON, c.on_surface, c.on_primary),
            pause: Pair::new(pic!("bx-pause"), ICON, c.on_surface, c.on_primary),
            play: Pair::new(pic!("bx-play"), ICON, c.on_surface, c.on_primary),
            stop: Pair::new(pic!("bx-stop"), ICON, c.on_surface, c.on_primary),
            run: Pair::new(pic!("bx-captions"), ICON, c.on_surface, c.on_primary),
            open: Pair::new(pic!("bx-file-detail"), ICON, c.on_surface, c.on_primary),
            name: Pair::new(pic!("bx-user-voice"), ICON, c.on_surface, c.on_primary),
            answer: Pair::new(pic!("bx-message"), ICON, c.on_surface, c.on_primary),
            again: Pair::new(pic!("bx-refresh-cw"), ICON, c.on_surface, c.on_primary),
        }
    }
}

/// What it keeps while shut, for the next open (the reopen-as-shut rule, his pick
/// 2026-11-23): the tab, its lists' scroll spots (read off it as it goes); Scribe's
/// recordings' lengths read.
#[derive(Default)]
pub struct Kept {
    pub tab: usize,
    pub spots: Vec<(Id, Vector)>,
    pub lengths: scribe::Lengths,
}

/// The page in the Notes tab: drawn, or why it couldn't be read.
pub enum Shown {
    Nothing,
    Page(Box<Page>, Option<SystemTime>),
    Unread(String),
}

/// The panel while it shows: made on each open, dropped once it is all the way in.
pub struct Panel {
    /// Why it shows (its band, the pointer on it, shut on purpose): the rule every panel
    /// shares (`crate::hold`); the band and the corner both count as its edge (the tools'
    /// corner sits under its bottom).
    pub hold: hold::Hold,
    pub output: String,
    /// The pointer on its screen's top bar, on the bar's menu there (they hold it, as the
    /// side panel's did: Caelestia Menus step 3), the Open window up (it holds it too).
    pub bar: bool,
    pub menu: bool,
    pub picking: bool,
    /// On its way back into the frame (`MenuEvent::Out`): the bar and its menu hold it no
    /// more (his find 2026-11-22: from the panel to a window and up onto the bar, it slid
    /// out again).
    pub leaving: bool,
    pub pictures: Pictures,
    pub tab: usize,
    pub shown: Shown,
    pub reading: Reading,
    /// The lists' spots to put back on its first layout.
    pub back: Vec<(Id, Vector)>,
    /// The time button lit (`voice-stamp` there).
    stamp: bool,
    /// The dictionaries and Scribe's groups; the list whose menu shows (on the sheet's top
    /// layer), where the pointer was when the Group row opened its; where the dictionary
    /// button was laid out (its menu opens under it).
    words: Pages,
    groups: Pages,
    /// Scribe's instructions pages, and the model's id (`mp_job::scribe::MODELS`).
    instructions: Pages,
    model: String,
    pub list: Option<Which>,
    list_at: Point,
    words_at: Rectangle,
    /// Scribe's recordings, and their lengths read; where words pages go (none: beside the
    /// recordings, his pick 2026-12-05); the recording whose job was asked for, till its
    /// job file shows.
    jobs: Vec<scribe::Job>,
    pub lengths: scribe::Lengths,
    folder: Option<PathBuf>,
    launching: Option<PathBuf>,
    /// The done job whose naming its Names button opened; the voice being named (its
    /// recording and the name the page shows), its list's names (the group's, him left
    /// out: the mic's voice), and Someone Else's typing.
    naming: Option<PathBuf>,
    voice: Option<(PathBuf, String)>,
    voice_names: Vec<String>,
    typed: Option<String>,
    /// The job whose waiting Claude pick was last started (`JobsRead`): not again while the
    /// panel shows, should its start fail.
    asked: Option<PathBuf>,
    /// The Type a Group pop-up (shown in the Scribe tab while some): its name and names as
    /// typed; the group page being edited (none: a new one); why Save failed.
    new_group: Option<(String, String)>,
    editing: Option<PathBuf>,
    /// The voice clip playing (mpv), stopped when another starts (his ask 2026-12-06: never
    /// two at once) or the panel goes.
    playing: Option<Clip>,
    group_error: Option<String>,
}

impl Panel {
    pub fn new(output: String, bar: bool, menu: bool, kept: &Kept, path: Option<&Path>, c: &Colours) -> Self {
        let shown = path.map_or(Shown::Nothing, read);
        Self {
            hold: hold::Hold::new(false, true),
            output,
            bar,
            menu,
            picking: false,
            leaving: false,
            pictures: Pictures::new(c),
            tab: kept.tab,
            shown,
            reading: Reading::default(),
            back: kept.spots.clone(),
            stamp: stamp_file().exists(),
            words: Pages::load(dictionaries_file(), words_file()),
            groups: Pages::load(colours::config_dir().join("mp-shell/scribe-groups"), colours::config_dir().join("mp-shell/scribe-group")),
            instructions: Pages::load(colours::config_dir().join("mp-shell/scribe-instructions-pages"), colours::config_dir().join("mp-shell/scribe-instructions")),
            model: job::model(std::fs::read_to_string(model_file()).ok().as_deref().map(str::trim)).1.to_string(),
            list: None,
            list_at: Point::ORIGIN,
            words_at: Rectangle::default(),
            // What is known now (no length read here: `Msg::Jobs`, sent as it opens).
            jobs: scribe::read(kept.lengths.clone(), false).0,
            lengths: kept.lengths.clone(),
            folder: std::fs::read_to_string(folder_file()).ok().map(|t| PathBuf::from(t.trim_end())).filter(|p| p.is_dir()),
            launching: None,
            naming: None,
            voice: None,
            voice_names: Vec::new(),
            typed: None,
            asked: None,
            new_group: None,
            editing: None,
            playing: None,
            group_error: None,
        }
    }

    /// What holds it besides the rule every panel shares: the bar and the bar's menu over
    /// it, the Open window, and (`tools`) the pointer on the tools or their corner under it
    /// (Caelestia's `inSidebarArea`).
    pub fn open(&self, tools: bool) -> bool {
        self.hold.open(self.bar || self.menu || self.picking || tools)
    }

    /// A press or the page's word; `page` the page picked (`Picked` sets it); `voice` on.
    pub fn update(&mut self, msg: Msg, page: &mut Option<PathBuf>, voice: &mut bool) -> Task<Msg> {
        match msg {
            Msg::Tab(t) => self.tab = t,
            Msg::Pick => {
                self.picking = true;
                return mp_ui::off(|| mp_ui::portal::open("Pick a Page", Some(("Pages", &["text/markdown"])), false).into_iter().next(), |p| Msg::Picked(p.flatten()));
            }
            Msg::Picked(picked) => {
                self.picking = false;
                if let Some(p) = picked {
                    self.shown = read(&p);
                    self.reading = Reading::default();
                    if let Err(e) = mp_save::save(page_file(), p.as_os_str().as_encoded_bytes()) {
                        eprintln!("mp-shell: right panel's page: {e}");
                    }
                    *page = Some(p);
                    // Voice on: its words go to the new page.
                    if *voice {
                        set_voice(page.as_deref());
                    }
                    return scroll_top();
                }
            }
            Msg::Voice => {
                *voice = !*voice && page.is_some();
                set_voice(page.as_deref().filter(|_| *voice));
            }
            Msg::Stamp => {
                self.stamp = !self.stamp;
                set_file(&stamp_file(), self.stamp.then_some(""));
            }
            Msg::Words => self.list = (self.list != Some(Which::Words)).then_some(Which::Words),
            Msg::WordsAt(r) => self.words_at = r,
            Msg::Group => (self.list, self.list_at) = (Some(Which::Group), drop::pointer()),
            Msg::Instructions => (self.list, self.list_at) = (Some(Which::Instructions), drop::pointer()),
            Msg::Model => (self.list, self.list_at) = (Some(Which::Model), drop::pointer()),
            Msg::PickModel(i) => {
                self.list = None;
                if let Some(&(_, id)) = job::MODELS.get(i) {
                    self.model = id.to_string();
                    set_file(&model_file(), Some(id));
                }
            }
            Msg::ListShut => self.list = None,
            Msg::PickPage(which, i) => {
                self.list = None;
                if let Some(pages) = self.pages(which) {
                    pages.choose(i);
                }
            }
            Msg::AddPage(which) => {
                self.list = None;
                self.picking = true;
                let title = add_title(which);
                return mp_ui::off(move || mp_ui::portal::open(title, Some(("Pages", &["text/markdown", "text/plain"])), false).into_iter().next(), move |p| Msg::AddedPage(which, p.flatten()));
            }
            Msg::AddedPage(which, added) => {
                self.picking = false;
                if let Some((pages, p)) = self.pages(which).zip(added) {
                    pages.add(p);
                }
            }
            Msg::Folder => {
                self.picking = true;
                return mp_ui::off(|| mp_ui::portal::folder("Pick a Folder"), |f| Msg::FolderPicked(f.flatten()));
            }
            Msg::FolderPicked(folder) => {
                self.picking = false;
                if let Some(f) = folder {
                    set_file(&folder_file(), Some(&f.to_string_lossy()));
                    self.folder = Some(f);
                }
            }
            Msg::Run(recording) => {
                if self.busy() {
                    return Task::none();
                }
                // A failed run's file goes first: the new job is seen when its file shows.
                let _ = std::fs::remove_file(job::file(&recording));
                let mut command = vec!["mp-scribe".to_string(), "run".into(), recording.to_string_lossy().into_owned()];
                for (flag, value) in [("--to", &self.folder), ("--group", &self.groups.picked), ("--instructions", &self.instructions.picked)] {
                    if let Some(v) = value {
                        command.extend([flag.to_string(), v.to_string_lossy().into_owned()]);
                    }
                }
                command.extend(["--model".into(), self.model.clone()]);
                return self.start(recording, command);
            }
            Msg::Again(recording) => {
                if let Some(instructions) = self.instructions.picked.clone().filter(|_| !self.busy()) {
                    return self.ask(recording, job::Ask { instructions, model: self.model.clone() });
                }
            }
            Msg::Started(seen) => {
                if !seen {
                    eprintln!("mp-shell: mp-scribe did not start: no job file after {:?}", scribe::STARTS);
                }
                self.launching = None;
                return Task::done(Msg::Jobs);
            }
            Msg::Open(words) => {
                self.tab = 0;
                return self.update(Msg::Picked(Some(words)), page, voice);
            }
            Msg::Names(recording) => self.naming = (self.naming.as_ref() != Some(&recording)).then_some(recording),
            Msg::Hear(clip) => {
                self.playing = None;
                let mut mpv = std::process::Command::new("mpv");
                mpv.args(["--no-video", "--really-quiet"]).arg(&clip).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                match mp_child::child(&mut mpv).spawn() {
                    Ok(child) => self.playing = Some(Clip(child)),
                    Err(e) => eprintln!("mp-shell: mpv {}: {e}", clip.display()),
                }
            }
            Msg::NameList(recording, shown) => {
                // The group's names as the list opens (the page may have changed), but the
                // first: him, the mic's voice.
                let group = self.jobs.iter().find(|j| j.path == recording).and_then(|j| match &j.job {
                    Some(job::Job::Done(done)) => done.group.clone(),
                    _ => None,
                });
                self.voice_names = group.and_then(|g| std::fs::read_to_string(g).ok()).map_or(Vec::new(), |t| mp_job::entries(&t).into_iter().skip(1).collect());
                (self.voice, self.typed) = (Some((recording, shown)), None);
                (self.list, self.list_at) = (Some(Which::Voice), drop::pointer());
            }
            Msg::NamePick(i) => {
                self.list = None;
                let name = i.and_then(|i| self.voice_names.get(i).cloned());
                return self.name(name);
            }
            Msg::NameElse => {
                self.list = None;
                self.typed = Some(String::new());
                return iced::widget::operation::focus(scribe::typing());
            }
            Msg::NameTyped(t) => self.typed = Some(t),
            Msg::NameDone => {
                if let Some(t) = self.typed.take().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
                    return self.name(Some(t));
                }
                self.voice = None;
            }
            Msg::Named => return Task::done(Msg::Jobs),
            Msg::TypeGroup => {
                (self.list, self.new_group, self.editing, self.group_error) = (None, Some((String::new(), String::new())), None, None);
                return iced::widget::operation::focus(scribe::group_name());
            }
            Msg::EditGroup => {
                self.list = None;
                if let Some(page) = self.groups.picked.clone() {
                    let names = std::fs::read_to_string(&page).map_or(Vec::new(), |t| mp_job::entries(&t));
                    (self.new_group, self.group_error) = (Some((name(&page), names.join(", "))), None);
                    self.editing = Some(page);
                    return iced::widget::operation::focus(scribe::group_names());
                }
            }
            Msg::GroupCancel => self.new_group = None,
            Msg::GroupName(t) => {
                if let Some(g) = &mut self.new_group {
                    (g.0, self.group_error) = (t, None);
                }
            }
            Msg::GroupNames(t) => {
                if let Some(g) = &mut self.new_group {
                    g.1 = t;
                }
            }
            Msg::GroupNext => return iced::widget::operation::focus(scribe::group_names()),
            Msg::GroupSave => {
                // A page of its own, one name a line, in the pages folder (his pick): beside
                // the recordings until one is picked; never over a page already there.
                let Some((name, names)) = &self.new_group else { return Task::none() };
                let (name, names) = (name.trim(), mp_job::entries(names));
                if name.is_empty() || names.is_empty() {
                    return Task::none();
                }
                if name.contains('/') || name.starts_with('.') {
                    self.group_error = Some("A name can't hold / or start with .".into());
                    return Task::none();
                }
                // An edited group stays in its own folder (his pick 2026-12-06: Save writes the
                // page as its names alone).
                let folder = match &self.editing {
                    Some(old) => old.parent().map(Path::to_path_buf).unwrap_or_default(),
                    None => self.folder.clone().unwrap_or_else(crate::record::scribe_folder),
                };
                let page = folder.join(format!("{name}.md"));
                if page.exists() && self.editing.as_ref() != Some(&page) {
                    self.group_error = Some("A page with this name is there already".into());
                    return Task::none();
                }
                let text: String = names.iter().map(|n| format!("{n}\n")).collect();
                if let Err(e) = mp_save::save(&page, text) {
                    self.group_error = Some(e.to_string());
                    return Task::none();
                }
                self.new_group = None;
                match self.editing.take() {
                    Some(old) if old != page => self.renamed(&old, page),
                    Some(_) => {}
                    None => self.groups.add(page),
                }
            }
            Msg::Page(act) => {
                let Shown::Page(p, _) = &mut self.shown else { return Task::none() };
                let room = p.room;
                let (task, left) = self.reading.act(act, p, Msg::CopyDone);
                let task = if p.room != room { Task::batch([task, Task::done(Msg::Room)]) } else { task };
                match left {
                    Some(Act::Link(link)) => follow(p.dests.get(link), page.as_deref()),
                    // Typing on it saved it: read again, the words typed in found on it.
                    Some(Act::Saved) => {
                        if let Some(path) = page.as_deref() {
                            self.shown = read(path);
                            if let Shown::Page(p, _) = &self.shown {
                                self.reading.reread(p);
                            }
                        }
                    }
                    _ => {}
                }
                return task;
            }
            Msg::Room | Msg::Record(_) | Msg::Pause | Msg::Stop => {}
            Msg::Jobs => {
                let known = self.lengths.clone();
                return mp_ui::off(move || scribe::read(known, true), Msg::JobsRead);
            }
            Msg::JobsRead(read) => {
                if let Some((jobs, lengths)) = read {
                    (self.jobs, self.lengths) = (jobs, lengths);
                }
                // A new answer shows in the Notes tab, once (the plan's: it comes to the
                // front, on the next open if the panel was shut); the newest of several.
                let mut show = None;
                for j in &mut self.jobs {
                    let Some(job::Job::Done(done)) = &mut j.job else { continue };
                    if done.fresh {
                        done.fresh = false;
                        show = show.or_else(|| done.answer.clone());
                        if let Err(e) = job::write(&j.path, &job::Job::Done(done.clone())) {
                            eprintln!("mp-shell: {e}");
                        }
                    }
                }
                if let Some(answer) = show {
                    return self.update(Msg::Open(answer), page, voice);
                }
                // Claude's turn once the last voice is named (his pick 2026-12-06), with the
                // pick the job was run with, as soon as no other job runs (one at a time):
                // read off the job files each time they change, so naming during another job
                // starts it when that one ends (or on the panel's next open).
                if !self.busy() {
                    let waiting = self.jobs.iter().find_map(|j| match &j.job {
                        Some(job::Job::Done(done)) if !done.voices.iter().any(|v| v.open) && self.asked.as_ref() != Some(&j.path) => done.ask.clone().map(|a| (j.path.clone(), a)),
                        _ => None,
                    });
                    if let Some((recording, ask)) = waiting {
                        self.asked = Some(recording.clone());
                        return self.ask(recording, ask);
                    }
                }
            }
            Msg::CopyDone(n) => self.reading.copy_done(n),
            Msg::Frame(now) => self.reading.frame(now),
            // Read again only when its file did change (the folder holds others), and not
            // by a key typed on it (each saves; it is read again when typing ends).
            Msg::Changed => {
                if let Some(p) = page.as_deref() {
                    let stamp = if let Shown::Page(_, s) = &self.shown { *s } else { None };
                    let ours = std::fs::read_to_string(p).is_ok_and(|disk| self.reading.ours(&disk));
                    if (stamp.is_none() || modified(p) != stamp) && !ours {
                        self.shown = read(p);
                        if let Shown::Page(p, _) = &self.shown {
                            self.reading.reread(p);
                        }
                    }
                }
            }
        }
        Task::none()
    }
}

impl Panel {
    fn pages(&mut self, which: Which) -> Option<&mut Pages> {
        match which {
            Which::Words => Some(&mut self.words),
            Which::Group => Some(&mut self.groups),
            Which::Instructions => Some(&mut self.instructions),
            Which::Voice | Which::Model => None,
        }
    }

    /// A group page edited under a new name: the old page gone, the list, its saved prints'
    /// folder and the jobs named from it moved along, so naming them still finds it.
    fn renamed(&mut self, old: &Path, page: PathBuf) {
        if let Err(e) = std::fs::remove_file(old) {
            eprintln!("mp-shell: {}: {e}", old.display());
        }
        let prints = job::prints();
        let from = prints.join(name(old));
        if from.is_dir()
            && let Err(e) = std::fs::rename(&from, prints.join(name(&page)))
        {
            eprintln!("mp-shell: {}: {e}", from.display());
        }
        for j in &mut self.jobs {
            if let Some(job::Job::Done(job::Done { group, .. })) = &mut j.job
                && group.as_deref() == Some(old)
            {
                *group = Some(page.clone());
                if let Err(e) = job::write(&j.path, j.job.as_ref().expect("done")) {
                    eprintln!("mp-shell: {e}");
                }
            }
        }
        self.groups.moved(old, page);
    }

    /// The voice being named given `name`, or with none skipped (`mp-scribe name`, which
    /// changes the page, the prints and the job file, off the drawing thread); the job read
    /// again after (Claude's turn, if it waited on the names: `JobsRead`).
    fn name(&mut self, name: Option<String>) -> Task<Msg> {
        let Some((recording, shown)) = self.voice.take() else { return Task::none() };
        let mut command = std::process::Command::new("mp-scribe");
        command.arg("name").arg(&recording).arg(&shown).args(name);
        mp_ui::off(
            move || match mp_child::child(&mut command).output() {
                Ok(out) if !out.status.success() => eprintln!("mp-shell: mp-scribe name: {}", String::from_utf8_lossy(&out.stderr).trim()),
                Err(e) => eprintln!("mp-shell: mp-scribe name: {e}"),
                Ok(_) => {}
            },
            |_| Msg::Named,
        )
    }

    /// Claude asked about a done job's words page (`mp-scribe ask`): Run Again, or the
    /// job's own pick once its voices are named.
    fn ask(&mut self, recording: PathBuf, ask: job::Ask) -> Task<Msg> {
        let (path, instructions) = (recording.to_string_lossy().into_owned(), ask.instructions.to_string_lossy().into_owned());
        self.start(recording, vec!["mp-scribe".into(), "ask".into(), path, "--instructions".into(), instructions, "--model".into(), ask.model])
    }

    /// `command`, a job on `recording`, started through niri, so it runs on after the shell
    /// restarts (the plan's); Run greyed till its job file changes (`scribe::started`).
    fn start(&mut self, recording: PathBuf, command: Vec<String>) -> Task<Msg> {
        let before = modified(&job::file(&recording));
        niri::act(json!({ "Spawn": { "command": command } }));
        self.launching = Some(recording.clone());
        mp_ui::off(move || scribe::started(&recording, before), |seen| Msg::Started(seen.unwrap_or(false)))
    }

    /// A Scribe job running, Claude writing or one asked for: one at a time (the plan's:
    /// each words job takes most of the graphics card).
    fn busy(&self) -> bool {
        self.launching.is_some() || self.jobs.iter().any(|j| matches!(j.job, Some(job::Job::Running { .. } | job::Job::Done(job::Done { writing: Some(_), .. }))))
    }
}

/// A page list's Add row, and its Open window's title.
fn add_title(which: Which) -> &'static str {
    match which {
        Which::Words => "Add a Dictionary",
        Which::Group => "Pick a Group File",
        Which::Instructions => "Add Instructions",
        // A name not on the group page yet (typed, then added to it).
        Which::Voice => "Someone Else",
        Which::Model => "",
    }
}

/// Claude's model for Scribe, its id (no file: the first, `MODELS`).
fn model_file() -> PathBuf {
    colours::config_dir().join("mp-shell/scribe-model")
}

/// Where Scribe's words pages go, the folder's path (no file: beside the recordings).
fn folder_file() -> PathBuf {
    colours::config_dir().join("mp-shell/scribe-folder")
}

/// The Notes tab's list.
pub fn list() -> Id {
    Id::new("right-notes")
}

fn scroll_top() -> Task<Msg> {
    iced::widget::operation::scroll_to(list(), iced::widget::scrollable::AbsoluteOffset { x: Some(0.0), y: Some(0.0) })
}

/// Where the picked page's path is kept between starts.
fn page_file() -> PathBuf {
    colours::config_dir().join("mp-shell/right-page")
}

/// The page picked last, if any.
pub fn saved_page() -> Option<PathBuf> {
    std::fs::read_to_string(page_file()).ok().map(|t| PathBuf::from(t.trim_end())).filter(|p| !p.as_os_str().is_empty())
}

/// mp-voice's: while it holds a path, each hold's words go to that page's end instead of
/// being typed (`apps/voice` reads the same name).
fn voice_file() -> PathBuf {
    colours::config_dir().join("mp-ui/voice-page")
}

/// Voice into the page on (`Some`: its page) or off.
pub fn voice_on() -> bool {
    voice_file().exists()
}

fn set_voice(page: Option<&Path>) {
    let done = match page {
        Some(p) => mp_save::save(voice_file(), p.as_os_str().as_encoded_bytes()),
        None => std::fs::remove_file(voice_file()).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    };
    if let Err(e) = done {
        eprintln!("mp-shell: voice page: {e}");
    }
}

/// mp-voice's: there, each voice line on the page starts with the time.
fn stamp_file() -> PathBuf {
    colours::config_dir().join("mp-ui/voice-stamp")
}

/// mp-voice's: the dictionary picked, its page's path.
fn words_file() -> PathBuf {
    colours::config_dir().join("mp-ui/voice-words")
}

/// The dictionaries added, one page's path a line.
fn dictionaries_file() -> PathBuf {
    colours::config_dir().join("mp-shell/dictionaries")
}

/// A page's name: its file's, less `.md`.
fn name(page: &Path) -> String {
    page.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A setting file made with `words`, or gone with `None`.
fn set_file(path: &Path, words: Option<&str>) {
    let done = match words {
        Some(w) => mp_save::save(path, w),
        None => std::fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    };
    if let Err(e) = done {
        eprintln!("mp-shell: {}: {e}", path.display());
    }
}

/// What the page's folder watch covers.
pub fn folder(page: &Path) -> Vec<PathBuf> {
    page.parent().map(Path::to_path_buf).into_iter().collect()
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The page at `path`, its links found in its vault (Notes' list, `vault::root`).
fn read(path: &Path) -> Shown {
    let words = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return Shown::Unread(format!("This page can't be read: {e}")),
    };
    let root = vault::root(&vault::vaults(), path).unwrap_or_default();
    let index = Index::new(&root, vault::read(&root).into_iter().filter(|e| e.kind != Kind::Folder).map(|e| e.path));
    let picks = page::icons::Picks::load();
    Shown::Page(Box::new(Page::new(path, &words, &index, &picks, side::inside())), modified(path))
}

/// A link pressed: a page, picture or file opens in Notes (the page itself for one to a
/// place on it), a web address in the browser.
fn follow(dest: Option<&Dest>, page: Option<&Path>) {
    let open = |p: &Path| niri::act(json!({ "Spawn": { "command": ["mp-notes", p] } }));
    match dest {
        Some(Dest::File(p, _)) => open(p),
        Some(Dest::Here(_) | Dest::Note(_)) => page.into_iter().for_each(open),
        Some(Dest::Web(a)) => {
            if let Err(e) = mp_ui::open::web(a) {
                eprintln!("mp-shell: open {a}: {e}");
            }
        }
        Some(Dest::Missing) | None => {}
    }
}

/// The Notes card's padding: nothing is drawn in its bottom band but the card's own
/// face and corners, so the popout slides that band as the panel's foot (`popout.rs`
/// `side_pieces`).
pub const CARD_PAD: f32 = SPACE_200;

/// The panel: its tabs bare on top, then the tab shown, 12 under them, filling the rest.
/// `scribe`: Scribe's recording running and its file, a start awaited (`capture.rs`).
pub fn view<'a>(p: &'a Panel, page: Option<&'a Path>, voice: bool, scribe: (Option<(Live, &'a Path)>, bool), c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    let tabs = tabs::tabs(vec![(&pictures.tabs[0], "Notes"), (&pictures.tabs[1], "Scribe"), (&pictures.tabs[2], "Browser")], p.tab, Msg::Tab, &c);
    let browser = card::section(container(space()).width(Length::Fill).height(Length::Fill), &c);
    let pages = slide::slide(vec![notes(p, page, voice, c), scribe::view(p, scribe.0, scribe.1, c), browser.into()], p.tab);
    column![tabs, pages].spacing(SECTION_GAP).width(Length::Fill).height(Length::Fill).into()
}

/// The Notes tab, two boxes (his asks 2026-12-05): the buttons across the top one's top,
/// the page's name and its details under them (the details scrolling); the page's words
/// in the bottom one, filling the rest.
fn notes<'a>(p: &'a Panel, page: Option<&'a Path>, voice: bool, c: Colours) -> Element<'a, Msg> {
    let pictures = &p.pictures;
    // The music box's button column (his asks 2026-12-05, app step 5): one joined bar of
    // pictures, each of the three on / off buttons lit while on (the book also while its
    // menu shows), the time and voice greyed with no page; Pick a Page a picture too.
    let items = vec![
        bar::picture(&pictures.clock, page.map(|_| Msg::Stamp)).lit(p.stamp && page.is_some()),
        bar::picture(&pictures.book, Some(Msg::Words)).lit(p.words.picked.is_some() || p.list == Some(Which::Words)).wrap(|face| measured(face, Msg::WordsAt).into()),
        bar::picture(&pictures.mic, page.map(|_| Msg::Voice)).lit(voice && page.is_some()),
        bar::picture(&pictures.pick, Some(Msg::Pick)),
    ];
    let look = p.reading.look(c, &pictures.tick, &pictures.copy, &pictures.copied);
    let (head, body): (Element<'a, Msg>, Element<'a, Msg>) = match &p.shown {
        Shown::Nothing => (space().into(), space().into()),
        Shown::Page(page, _) => (page.head(&look).map(Msg::Page), scroll::list(page.body(&look).map(Msg::Page), c).id(list()).height(Length::Fill).into()),
        Shown::Unread(why) => (space().into(), container(text(why.as_str()).size(BODY).color(c.on_surface_variant)).center(Length::Fill).into()),
    };
    // His asks 2026-12-05: the bar across at the box's top, centred; the name and the
    // details under it as tall as the four buttons stood down the box before (`bar::long`),
    // the details scrolling in what the name leaves.
    let bar = container(Bar::new(items, None, &c).across()).center_x(Length::Fill);
    let top = column![bar, container(head).width(Length::Fill).height(bar::long(4))].spacing(SPACE_150);
    let top = card::section(container(top).padding(CARD_PAD).width(Length::Fill), &c);
    let words = card::section(container(body).padding(CARD_PAD).width(Length::Fill).height(Length::Fill), &c);
    column![top, words].spacing(SECTION_GAP).height(Length::Fill).into()
}

/// The menu showing, on the sheet's top layer (`Popout::over`), inside the panel (the
/// pointer on it holds the panel): None, each page, its Add row. The dictionaries' under
/// their button, flush with its right side; the groups' at the pointer, as the calendar's
/// segmented rows open theirs. `room` is the sheet's.
pub fn menu<'a>(p: &'a Panel, room: Size, c: Colours) -> Element<'a, Msg> {
    let Some(which) = p.list else { return space().into() };
    let rows = match which {
        Which::Words => p.words.rows(which, add_title(which)),
        // Two ways to add one (his pick 2026-12-06): typed in a pop-up, or its page picked.
        Which::Group => {
            let mut rows = p.groups.rows(which, add_title(which));
            let plain = |label: &'a str, pick: Msg| drop::Item::Plain(drop::Plain { label, picked: false, pick });
            let mut more = vec![plain("Type a Group", Msg::TypeGroup)];
            if p.groups.picked.is_some() {
                more.insert(0, plain("Edit Group", Msg::EditGroup));
            }
            let at = rows.len() - 1;
            rows.splice(at..at, more);
            rows
        }
        Which::Instructions => p.instructions.rows(which, add_title(which)),
        Which::Model => job::MODELS.iter().enumerate().map(|(i, m)| drop::Item::Plain(drop::Plain { label: m.0, picked: p.model == m.1, pick: Msg::PickModel(i) })).collect(),
        // The group's names (the one shown picked), then Someone Else (typed, added to the
        // group page) and Skip (no name, no print: for a stray voice).
        Which::Voice => {
            let shown = p.voice.as_ref().map(|v| v.1.as_str());
            let plain = |label: &'a str, picked: bool, pick: Msg| drop::Item::Plain(drop::Plain { label, picked, pick });
            let mut rows: Vec<_> = p.voice_names.iter().enumerate().map(|(i, n)| plain(n.as_str(), shown == Some(n.as_str()), Msg::NamePick(Some(i)))).collect();
            rows.extend([plain(add_title(which), false, Msg::NameElse), plain("Skip", false, Msg::NamePick(None))]);
            rows
        }
    };
    let at = match which {
        Which::Words => Point::new(p.words_at.x + p.words_at.width - drop::width(&rows), p.words_at.y + p.words_at.height + SPACE_50),
        Which::Group | Which::Instructions | Which::Voice | Which::Model => drop::at_pointer(&rows, p.list_at, room),
    };
    drop::layer(rows, Some(&p.pictures.picked), c, at, room, Msg::ListShut)
}

/// A voice clip playing (mpv): stopped, and its program reaped, when dropped (another
/// starts, the panel goes).
struct Clip(std::process::Child);

impl Drop for Clip {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
