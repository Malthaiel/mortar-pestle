//! The File Explorer's step 2 views: the left column (the watch face's tools, then Recents,
//! the places, the Bin and pinned folders as buttons), the Recents page (copies at work on top with a bar and a stop
//! button, then every action with its Undo or Redo), the Bin page, the right-click
//! menus, and the boxes (rename under the file, new folder, delete forever, empty
//! the Bin, a name clash), all `mp_ui::ask`.

use iced::widget::{column, container, image, mouse_area, progress_bar, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, Point, border, mouse, window};
use mp_ui::ask;
use mp_ui::bar::{self, Bar};
use mp_ui::drag::{self, Reorder};
use mp_ui::drop::{self, Item};
use mp_ui::face;
use mp_ui::icon::Pair;
use mp_ui::pic;
use mp_ui::style::{BODY, CORNER_MEDIUM, ICON, LINE_TIGHT, SMALL, SPACE_25, SPACE_50, SPACE_100, SPACE_150, TOUCH};

use crate::acts::{key, name_note};
use crate::ops::{Kind, Pick};
use crate::recents::Act;
use crate::{Ask, DATE_W, DRAG_PICTURE, Do, Drag, Files, GRID, Message, Page, ROWS, SORTS, Spot, Target, Win, folder, kind, row_height, show_name};

const WHERE_W: f32 = 220.0;

impl Files {
    /// The left column (Side List Look plan, his asks 2026-12-08): the watch face with Files'
    /// less-common tools on its ring (`tools`), then the places as the music box's joined
    /// buttons in a grid of 3, only the group's outer corners round (`bar::Bar::grid`, his
    /// asks 2026-12-08, after Android's quick-settings tiles as `press::toggle`): Recents, the places, the Bin, the pins (their folder's first letter), the shown one
    /// picked (a folder inside one marks it: the longest match). A place under a drag lights
    /// and takes the drop, a half-second rest opens it (`Message::Spot`, `Rest`); a hold lifts
    /// a pin to drag it into order; a pin's right click opens its menu.
    /// shortcut: the edge arcs and the pill show made-up numbers till the readers (plan step 5).
    pub(crate) fn side<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let made_up = |mark, share: f32, words: &str| face::Gauge { mark, share: Some(share), words: words.into() };
        // Drive used, Files' memory share, this folder's size against free space, the Bin against 1 GB.
        let gauges = [made_up(pic!("bx-server"), 0.64, "64%"), made_up(pic!("bx-chip"), 0.04, "4%"), made_up(pic!("bx-folder"), 0.3, "2.1G"), made_up(pic!("bx-trash"), 0.2, "208M")];
        let pill = face::Pill { mark: pic!("bx-history"), words: face::age(0.7), widest: face::widest_age() };
        let dial = face::face(self.tools(id, w), gauges, pill, c);
        // Each place: its picture or letter, where it goes, where a drop on it lands (Recents
        // takes none), its pin.
        let mut rows: Vec<(&Pair, Option<char>, Message, Option<Spot>, Option<usize>)> = vec![(&pic.history, None, Message::Page(id, Page::Recents), None, None)];
        rows.extend(self.places.iter().map(|p| (&pic.places[p.picture], None, Message::Go(id, p.path.clone()), Some(Spot::Folder(p.path.clone())), None)));
        rows.push((&pic.trash, None, Message::Page(id, Page::Bin), Some(Spot::Bin), None));
        rows.extend(self.pins.iter().enumerate().map(|(i, p)| (&pic.pinned, show_name(p).chars().next().and_then(|ch| ch.to_uppercase().next()), Message::Go(id, p.clone()), Some(Spot::Folder(p.clone())), Some(i))));
        let here = match w.page {
            Page::Recents => Some(0),
            Page::Bin => Some(self.places.len() + 1),
            Page::Folder => {
                let fixed = self.places.iter().enumerate().map(|(i, p)| (i + 1, &p.path));
                let pins = self.pins.iter().enumerate().map(|(i, p)| (i + self.places.len() + 2, p));
                fixed.chain(pins).filter(|(_, p)| w.folder.starts_with(p)).max_by_key(|(_, p)| p.components().count()).map(|(i, _)| i)
            }
        };
        let over = w.drag.as_ref().and_then(|d| d.over.as_ref());
        let items = rows
            .into_iter()
            .enumerate()
            .map(|(i, (pair, letter, go, spot, pin))| {
                // The held pin, and the place a drag would drop into, lit as the pick.
                let lit = w.lifted == Some(i) || (spot.is_some() && spot.as_ref() == over);
                let item = match letter {
                    Some(ch) => bar::letter(ch, Some(go)),
                    None => bar::picture(pair, Some(go)),
                }
                .lit(lit);
                if pin.is_none() && spot.is_none() {
                    return item;
                }
                item.wrap(move |face| {
                    let mut m = mouse_area(face);
                    if let Some(p) = pin {
                        m = m.on_right_press(Message::PinMenu(id, p));
                    }
                    if let Some(s) = spot {
                        m = m.on_enter(Message::Spot(id, s.clone(), true)).on_exit(Message::Spot(id, s, false));
                    }
                    m.into()
                })
            })
            .collect();
        // Recents, the places and the Bin stay put; the pins after them move. The music
        // box's joined buttons as a grid of 3 (his asks 2026-12-08), Material's touch target
        // tall, on the face's circles' colour; `buttons()` shares their presses so a hold still lifts a pin.
        let fixed = self.places.len() + 2;
        let places = Reorder::new(Bar::new(items, here, &c).grid(3).height(TOUCH).face(c.surface_container_highest).buttons())
            .across(3)
            .spacing(SPACE_25)
            .pinned(fixed)
            .lift(c.primary, bar::INNER_HELD, drag::ROW_LEVEL)
            .on_drag(move |i| Message::Lift(id, i), move |from, to| Message::MovePin(id, from.saturating_sub(fixed), to.saturating_sub(fixed)));
        // Under the face the window edge's gap, as above it (his ask 2026-12-08).
        column![Element::from(dial), places].spacing(mp_ui::drawer::PAD).into()
    }

    /// The watch face's tools, in ring order (his picks 2026-12-08: what isn't common enough
    /// for a key): new folder, new file, the view swap (the other view's picture), zoom in and
    /// out (greyed at their ends), sort (the sort in use's picture; its list at the pointer),
    /// hidden files and pin this folder (lit while on), a terminal here. Folder-only tools
    /// grey on Recents and the Bin.
    fn tools(&self, id: window::Id, w: &Win) -> Vec<face::Tool<Message>> {
        let pic = &self.pictures;
        let folder = w.page == Page::Folder;
        let (zoom, most) = if self.grid { (self.grid_zoom, GRID.len() - 1) } else { (self.rows_zoom, ROWS.len() - 1) };
        let sort = SORTS.iter().position(|(s, _)| *s == self.sort).unwrap_or(0);
        let pinned = self.pins.iter().position(|p| *p == w.folder);
        let tool = |pair: &Pair, lit: bool, on: Option<Message>| face::Tool { mark: pair.data(), lit, on };
        vec![
            tool(&pic.folder_plus, false, folder.then_some(Message::Do(id, Do::NewFolder))),
            tool(&pic.file_plus, false, folder.then_some(Message::Do(id, Do::NewFile))),
            tool(if self.grid { &pic.rows } else { &pic.grid }, false, Some(Message::Toggle)),
            tool(&pic.bigger, false, (zoom < most).then_some(Message::Zoom(1))),
            tool(&pic.smaller, false, (zoom > 0).then_some(Message::Zoom(-1))),
            tool(&pic.sorts[sort], false, Some(Message::SortMenu(id))),
            tool(&pic.eye, self.hidden, Some(Message::Hidden)),
            tool(&pic.pin, pinned.is_some(), folder.then_some(Message::Do(id, pinned.map_or(Do::PinHere, Do::Unpin)))),
            tool(&pic.terminal, false, folder.then_some(Message::Terminal(id))),
        ]
    }

    /// The dragged things under the pointer (GNOME Files' pile): up to four pictures,
    /// the first on top, each under it a step down and the other way across (10 px
    /// for two, 6 for three, 4 for more; 6 across), and when there are two or more
    /// their count on the accent at the pile's foot. Hung a gap from the pointer.
    pub(crate) fn drag_view<'a>(&'a self, d: &'a Drag) -> Element<'a, Message> {
        let c = self.colours;
        let n = d.pictures.len();
        let down = match n {
            2 => 10.0,
            3 => 6.0,
            4.. => 4.0,
            _ => 0.0,
        };
        let side = DRAG_PICTURE as f32;
        let (width, height) = (side + 6.0, side + down * n.saturating_sub(1) as f32);
        let place = |left: f32, top: f32| iced::Padding { left, top, ..iced::Padding::ZERO };
        let mut pile: Vec<Element<'a, Message>> = (0..n).rev().map(|k| container(image(d.pictures[k].get(false)).width(side).height(side)).padding(place(if k % 2 == 1 { 6.0 } else { 0.0 }, down * k as f32)).into()).collect();
        if d.paths.len() > 1 {
            let count = if d.paths.len() > 9999 { "9999+".to_string() } else { d.paths.len().to_string() };
            let badge = container(text(count).size(SMALL).line_height(LINE_TIGHT).color(c.surface_container)).padding([SPACE_50, SPACE_100]).style(move |_| container::Style {
                background: Some(c.on_surface.into()),
                border: border::rounded(CORNER_MEDIUM),
                ..Default::default()
            });
            pile.push(container(badge).width(width).height(height).align_x(Alignment::End).align_y(Alignment::End).into());
        }
        let pile = stack(pile).width(width).height(height);
        container(container(pile).padding(place(d.at.x + SPACE_100, d.at.y + SPACE_100))).width(Length::Fill).height(Length::Fill).into()
    }

    /// A small text button on the default bar (Undo, Redo, Empty Bin); faded and
    /// still when it can't be used.
    pub(crate) fn word_button<'a>(&self, words: &'a str, on: Option<Message>) -> Element<'a, Message> {
        Bar::new(vec![bar::words(words, on)], None, &self.colours).across().into()
    }

    /// Recents: copies at work first (a bar, the share done, a stop button), then
    /// every action newest first with when, and Undo or Redo while it can be.
    pub(crate) fn recents_view<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        for j in &self.jobs {
            let names: Vec<String> = j.pairs.iter().filter_map(|(f, _)| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
            let what = if names.len() == 1 { format!("\u{201c}{}\u{201d}", names[0]) } else { format!("{} items", names.len()) };
            let to = j.pairs.first().and_then(|(_, t)| t.parent()).map(show_name).unwrap_or_default();
            let verb = if j.kind == Kind::Copy { "Copying" } else { "Moving" };
            let share = if j.total > 0 { (j.done as f32 / j.total as f32).min(1.0) } else { 0.0 };
            let top = row![
                image(if j.kind == Kind::Copy { &pic.copy } else { &pic.cut }.get(false)).width(ICON as f32).height(ICON as f32),
                text(format!("{verb} {what} to {to}")).size(BODY).line_height(LINE_TIGHT).color(c.on_surface).wrapping(text::Wrapping::None).width(Length::Fill),
                text(format!("{}%", (share * 100.0) as u32)).size(SMALL).color(c.on_surface_variant),
                Bar::new(vec![bar::picture(&pic.stop, Some(Message::Stop(j.id)))], None, &c).across(),
            ]
            .spacing(SPACE_150)
            .align_y(Alignment::Center);
            let thin = progress_bar(0.0..=1.0, share).girth(SPACE_50).style(move |_| progress_bar::Style { background: c.secondary_container.into(), bar: c.primary.into(), border: border::rounded(SPACE_50 / 2.0) });
            parts.push(container(column![top, thin].spacing(SPACE_100)).padding([SPACE_100, SPACE_150]).into());
        }
        if self.recents.is_empty() {
            if parts.is_empty() {
                return mp_ui::empty::view(mp_ui::empty::Kind::Nothing, "Nothing done yet", &c);
            }
            return column(parts).into();
        }
        let line = crate::RECENT_LINE;
        let list = self.long(id, w, self.recents.len(), line, move |i| {
            let l = &self.recents[i];
            // Its button works, or why not (a deletion forever has no button).
            let blocked = self.can.get(i);
            let ok = matches!(blocked, Some(None));
            let why = blocked.cloned().flatten().filter(|_| !matches!(l.act, Act::Delete(_)));
            let icon = match &l.act {
                Act::Put(Kind::Copy, _) => &pic.copy,
                Act::Put(Kind::Move, _) => &pic.cut,
                Act::Rename(..) => &pic.rename,
                Act::Make(_) => &pic.folder_plus,
                Act::MakeFile(_) => &pic.file_plus,
                Act::Bin(_) => &pic.trash,
                Act::Restore(_) => &pic.undo,
                Act::Delete(_) => &pic.trash_x,
            };
            let mut words = l.words();
            if let Some(first) = l.errors.first() {
                words += &format!(" \u{2014} {} failed: {first}", l.errors.len());
            }
            if l.stopped {
                words += " \u{2014} stopped";
            }
            let button = match &l.act {
                Act::Delete(_) => space().width(Length::Shrink).into(),
                _ if l.undone => self.word_button("Redo", ok.then_some(Message::Line(id, l.id, true))),
                _ => self.word_button("Undo", ok.then_some(Message::Line(id, l.id, false))),
            };
            let shown = if l.undone { c.on_surface_variant } else { c.on_surface };
            let mut said = row![text(words).size(BODY).line_height(LINE_TIGHT).color(shown).wrapping(text::Wrapping::None)].spacing(SPACE_100);
            if let Some(why) = why {
                said = said.push(text(format!("\u{2014} {why}")).size(BODY).line_height(LINE_TIGHT).color(c.outline).wrapping(text::Wrapping::None));
            }
            row![image(icon.get(false)).width(ICON as f32).height(ICON as f32), container(said).width(Length::Fill).clip(true), text(folder::date(l.at)).size(BODY).color(c.on_surface_variant).width(DATE_W), button,]
                .spacing(SPACE_150)
                .align_y(Alignment::Center)
                .padding([0.0, SPACE_150])
                .height(line)
                .into()
        });
        parts.push(list);
        column(parts).into()
    }

    /// The Bin: in the grid, each thing's picture and name, as a folder; in rows,
    /// with where it came from and when it was binned.
    pub(crate) fn bin_view<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        if self.binned.is_empty() {
            return mp_ui::empty::view(mp_ui::empty::Kind::Nothing, "The Bin is empty", &c);
        }
        if self.grid {
            return self.grid(id, w, self.binned.len(), move |at| {
                let b = &self.binned[at];
                let name = b.binned.from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                (kind::of(&name, b.dir), name, w.picked.contains(&key(&b.binned)), 1.0, false)
            });
        }
        let side = ROWS[self.rows_zoom];
        let line = row_height(side);
        let head = |s: &'static str, width: Length| container(text(s).size(SMALL).color(c.outline)).width(width);
        let header = row![space().width(side as f32), head("Name", Length::Fill), head("Original Location", Length::Fixed(WHERE_W)), head("Deleted", Length::Fixed(DATE_W))].spacing(SPACE_150).padding([SPACE_100, SPACE_150]);
        let home = mp_ui::desktop::home();
        let list = self.long(id, w, self.binned.len(), line, move |at| {
            let item = &self.binned[at];
            let name = item.binned.from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let picked = w.picked.contains(&key(&item.binned));
            let (strong, soft) = if picked { (c.on_surface, c.on_surface) } else { (c.on_surface, c.on_surface_variant) };
            let up = item.binned.from.parent().map(|p| match p.strip_prefix(&home) {
                Ok(rest) if rest.as_os_str().is_empty() => "Home".to_string(),
                Ok(rest) => format!("~/{}", rest.display()),
                Err(_) => p.display().to_string(),
            });
            let cell = |s: String, width: Length, colour: Color| container(text(s).size(BODY).line_height(LINE_TIGHT).color(colour).wrapping(text::Wrapping::None)).width(width).clip(true);
            let inside = row![
                image(self.pictures.kinds[kind::of(&name, item.dir) as usize].get(picked)).width(side as f32).height(side as f32),
                cell(name, Length::Fill, strong),
                cell(up.unwrap_or_default(), Length::Fixed(WHERE_W), soft),
                cell(folder::date(item.when), Length::Fixed(DATE_W), soft),
            ]
            .spacing(SPACE_150)
            .align_y(Alignment::Center)
            .padding([0.0, SPACE_150]);
            let face = self.face(picked, w.hover == Some(at), false, inside).width(Length::Fill).height(line - SPACE_50).align_y(Alignment::Center);
            container(self.cell(id, at, face)).padding([0.0, SPACE_50]).height(line).into()
        });
        column![header, list].into()
    }

    /// The right-click menu for what was clicked.
    pub(crate) fn context_items(&self, id: window::Id, w: &Win, target: Target) -> Vec<Item<'_, Message>> {
        let pic = &self.pictures;
        let entry = |icon: &Pair, label: &'static str, d: Do| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked: false, pick: Message::Do(id, d) });
        match (w.page, target) {
            (_, Target::Pin(i)) => vec![entry(&pic.unpin, "Unpin", Do::Unpin(i))],
            (_, Target::Sort) => SORTS.iter().enumerate().map(|(i, (sort, label))| Item::Row(drop::Row { icon: pic.sorts[i].clone(), label, after: None, picked: self.sort == *sort, pick: Message::Sort(*sort) })).collect(),
            (Page::Folder, Target::Picks) => {
                let picked = self.picked_paths(w);
                // Open takes every pick (GNOME's `open-with-default-application`).
                let mut v = vec![entry(&pic.open, "Open", Do::Open), entry(&pic.cut, "Cut", Do::Cut), entry(&pic.copy, "Copy", Do::Copy)];
                if picked.len() == 1 {
                    v.push(entry(&pic.rename, "Rename\u{2026}", Do::Rename));
                }
                v.push(entry(&pic.trash, "Move to Bin", Do::Bin));
                if let [one] = picked.as_slice()
                    && one.is_dir()
                {
                    v.push(match self.pins.iter().position(|p| p == one) {
                        Some(i) => entry(&pic.unpin, "Unpin", Do::Unpin(i)),
                        None => entry(&pic.pin, "Pin", Do::Pin),
                    });
                }
                v
            }
            (Page::Folder, Target::Here) => {
                let mut v = vec![entry(&pic.folder_plus, "New Folder\u{2026}", Do::NewFolder)];
                if self.clipboard.is_some() {
                    v.push(entry(&pic.paste, "Paste", Do::Paste));
                }
                v.push(entry(&pic.select_all, "Select All", Do::All));
                if !self.pins.contains(&w.folder) {
                    v.push(entry(&pic.pin, "Pin", Do::Pin));
                }
                v
            }
            (Page::Bin, Target::Picks) => vec![entry(&pic.undo, "Restore", Do::Restore), entry(&pic.trash_x, "Delete Forever", Do::Delete)],
            (Page::Bin, Target::Here) if !self.binned.is_empty() => vec![entry(&pic.select_all, "Select All", Do::All), entry(&pic.trash_x, "Empty Bin", Do::Empty)],
            _ => Vec::new(),
        }
    }

    /// The text box in a box (rename, new folder): the shared one (`field::boxed`), `note`
    /// under it (`true` = what is typed can't be used).
    fn field<'a>(&self, id: window::Id, w: &'a Win, value: &'a str, label: &'a str, note: Option<(String, bool)>) -> Element<'a, Message> {
        let line = mp_ui::field::bare("", value, &self.colours).id(w.field_id.clone()).on_input(move |t| Message::Field(id, t)).on_submit(Message::Confirm(id));
        // A box with a field is Material's widest, so the words under it never resize it.
        container(mp_ui::field::boxed(label, line, note, ask::ground(&self.colours), &self.colours)).width(ask::MOST - 2.0 * ask::PAD).into()
    }

    pub(crate) fn ask_view<'a>(&'a self, id: window::Id, w: &'a Win, a: &'a Ask) -> Element<'a, Message> {
        let c = self.colours;
        let cancel = || ask::choice("Cancel", ask::Kind::Text, Some(Message::Ask(id)), &c);
        let things = |n: usize, one: &dyn Fn() -> String| if n == 1 { format!("\u{201c}{}\u{201d}", one()) } else { format!("{n} Items") };
        match a {
            Ask::Rename { old, text: typed, error } => {
                let (said, ok) = name_note(typed, &w.folder, Some(old));
                let dir = w.folder.join(old).is_dir();
                let inside = self.field(id, w, typed, "Name", error.clone().map(|e| (e, true)).or_else(|| said.map(|s| (s, !ok))));
                let card = ask::card(if dir { "Rename Folder" } else { "Rename File" }, None, Some(inside), vec![ask::choice("Rename", ask::Kind::Filled, ok.then_some(Message::Confirm(id)), &c)], &c);
                // Under the file, as GNOME's: its box in the window.
                let at = (0..self.count(w)).find(|&i| self.key_at(w, i).as_deref() == Some(old.as_str())).map(|i| self.rect(w, i));
                let r = at.map(|r| iced::Rectangle { x: r.x + w.area.x, y: r.y + w.area.y - w.offset, ..r }).unwrap_or(iced::Rectangle { x: w.size.width / 2.0, y: w.size.height / 3.0, width: 0.0, height: 0.0 });
                ask::under(card, Point::new(r.center_x(), r.y + r.height), r.y, Message::Ask(id))
            }
            Ask::New { file, text: typed, error } => {
                let (said, ok) = name_note(typed, &w.folder, None);
                let hint = if *file { "File name" } else { "Folder name" };
                let inside = self.field(id, w, typed, hint, error.clone().map(|e| (e, true)).or_else(|| said.map(|s| (s, !ok))));
                let card = ask::card(if *file { "New File" } else { "New Folder" }, None, Some(inside), vec![cancel(), ask::choice("Create", ask::Kind::Filled, ok.then_some(Message::Confirm(id)), &c)], &c);
                ask::over(card, Message::Ask(id), &c)
            }
            Ask::Delete(paths) => {
                let title = format!("Permanently Delete {}?", things(paths.len(), &|| show_name(&paths[0])));
                let card = ask::card(title, Some("If you delete an item, it will be permanently lost.".into()), None, vec![cancel(), ask::choice("Delete", ask::Kind::Danger, Some(Message::Confirm(id)), &c)], &c);
                ask::over(card, Message::Ask(id), &c)
            }
            Ask::Forget(items) => {
                let title = format!("Permanently Delete {}?", things(items.len(), &|| show_name(&items[0].from)));
                let card = ask::card(title, Some("If you delete an item, it will be permanently lost.".into()), None, vec![cancel(), ask::choice("Delete", ask::Kind::Danger, Some(Message::Confirm(id)), &c)], &c);
                ask::over(card, Message::Ask(id), &c)
            }
            Ask::Empty => {
                let card = ask::card("Empty the Bin?", Some("All items in the Bin will be permanently deleted.".into()), None, vec![cancel(), ask::choice("Empty Bin", ask::Kind::Danger, Some(Message::Confirm(id)), &c)], &c);
                ask::over(card, Message::Ask(id), &c)
            }
            // GNOME Files' Select App joins it with Open With (step 6); its OK only
            // closed the box, so it goes.
            Ask::Note(title, words) => ask::over(ask::card(title.as_str(), Some(words.clone()), None, Vec::new(), &c), Message::Ask(id), &c),
            // GNOME Files' words (`show_confirm_multiple`); no tabs yet, so all windows.
            Ask::OpenAll(_, n) => {
                let card = ask::card("Are you sure you want to open all files?", Some(format!("This will open {n} separate windows.")), None, vec![cancel(), ask::choice("Open All", ask::Kind::Filled, Some(Message::Confirm(id)), &c)], &c);
                ask::over(card, Message::Ask(id), &c)
            }
            Ask::Clash { to, dir, bins, all, .. } => {
                let there = to.parent().map(show_name).unwrap_or_default();
                let thing = show_name(to);
                let (title, words, main) = if *dir {
                    (format!("Merge Folder \u{201c}{thing}\u{201d}?"), format!("A folder with the same name already exists in \u{201c}{there}\u{201d}. Merging asks before replacing any file inside it with the same name."), "Merge")
                } else if *bins {
                    // A file onto a folder or the other way: what's there isn't lost.
                    let (old, moved) = if to.symlink_metadata().is_ok_and(|m| m.is_dir()) { ("folder", "the folder and everything in it") } else { ("file", "that file") };
                    (format!("Replace \u{201c}{thing}\u{201d}?"), format!("A {old} with the same name already exists in \u{201c}{there}\u{201d}. Replacing it moves {moved} to the Bin."), "Replace")
                } else {
                    (format!("Replace \u{201c}{thing}\u{201d}?"), format!("A file with the same name already exists in \u{201c}{there}\u{201d}. Replacing it overwrites what's in it."), "Replace")
                };
                let tick = if *all { &self.pictures.checked } else { &self.pictures.checkbox };
                let toggle = mouse_area(row![image(tick.get(false)).width(ICON as f32).height(ICON as f32), text("Apply to all").size(BODY).color(c.on_surface)].spacing(SPACE_100).align_y(Alignment::Center))
                    .on_press(Message::All(id))
                    .interaction(mouse::Interaction::Pointer);
                let choices = vec![
                    ask::choice("Stop", ask::Kind::Text, Some(Message::Clash(id, None)), &c),
                    ask::choice("Skip", ask::Kind::Tonal, Some(Message::Clash(id, Some(Pick::Skip))), &c),
                    ask::choice("Keep Both", ask::Kind::Tonal, Some(Message::Clash(id, Some(Pick::Both))), &c),
                    ask::choice(main, ask::Kind::Filled, Some(Message::Clash(id, Some(Pick::Replace))), &c),
                ];
                ask::over(ask::card(title, Some(words), Some(toggle.into()), choices, &c), Message::Nothing, &c)
            }
        }
    }
}
