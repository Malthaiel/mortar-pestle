//! The File Explorer's step 2 views: the left column (Apple's side list: Recents, the
//! places, the Bin and pinned folders), the Recents page (copies at work on top with a bar
//! and a stop button, then every action with its Undo or Redo), the Bin page, the
//! right-click menus, and the boxes (rename under the file, new folder, delete forever,
//! empty the Bin, a name clash), all `mp_ui::ask`.

use iced::widget::{Column, column, container, image, mouse_area, pin, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, Pixels, Point, border, mouse, window};
use mp_ui::ask;
use mp_ui::colours;
use mp_ui::drag::{self, Reorder};
use mp_ui::drop::{self, Item};
use mp_ui::icon::Pair;
use mp_ui::style::apple;
use mp_ui::style::{BODY, ICON, SPACE_100};
use mp_ui::{progress, rail, toolbar};

use crate::acts::{key, name_note};
use crate::ops::{Kind, Pick};
use crate::recents::Act;
use crate::{
    Ask, DATE_W, DRAG_SEEN, Do, Drag, Dragged, Files, GRID, Message, Page, RECENT_LINE, ROWS, SORTS, Spot, TABLE_CELL_IN, TABLE_CORNER, TABLE_IN, TABLE_NAME_IN, TABLE_OUT, TABLE_PICTURE_IN, Table, Target, Win, folder, kind, row_height,
    show_name,
};

const WHERE_W: f32 = 220.0;
/// The drag count badge's room round its number, over and under / each side (ours).
const BADGE_ROOM: [f32; 2] = [2.0, 6.0];

impl Files {
    /// The left column (Apple Look step 5, his picks 2026-12-09): Apple's side list as
    /// Finder's, "Favorites" over Recents, the places and the Bin, "Pinned" over the pins,
    /// each `rail::item` (its picture in the accent, the kit's tint), the shown one on the
    /// quiet patch (a folder inside one marks it: the longest match). A place under a drag
    /// lights and takes the drop, a half-second rest opens it (`Message::Spot`, `Rest`); a
    /// hold lifts a pin to drag it into order; a pin's right click opens its menu.
    pub(crate) fn side<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        // Each place: its picture, its name, where it goes, where a drop on it lands (Recents takes none).
        let mut rows: Vec<(&Pair, String, Message, Option<Spot>)> = vec![(&pic.history, "Recents".into(), Message::Page(id, Page::Recents), None)];
        rows.extend(self.places.iter().map(|p| (&pic.places[p.picture], show_name(&p.path), Message::Go(id, p.path.clone()), Some(Spot::Folder(p.path.clone())))));
        rows.push((&pic.trash, "Bin".into(), Message::Page(id, Page::Bin), Some(Spot::Bin)));
        let fixed = rows.len();
        rows.extend(self.pins.iter().map(|p| (&pic.pinned, show_name(p), Message::Go(id, p.clone()), Some(Spot::Folder(p.clone())))));
        let here = match w.page {
            Page::Recents => Some(0),
            Page::Bin => Some(fixed - 1),
            Page::Folder => {
                let places = self.places.iter().enumerate().map(|(i, p)| (i + 1, &p.path));
                let pins = self.pins.iter().enumerate().map(|(i, p)| (i + fixed, p));
                places.chain(pins).filter(|(_, p)| w.folder.starts_with(p)).max_by_key(|(_, p)| p.components().count()).map(|(i, _)| i)
            }
        };
        let over = w.drag.as_ref().and_then(|d| d.over.as_ref());
        let mut items: Vec<Element<'a, Message>> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (pair, name, go, spot))| {
                // The shown place, and the place a drag would drop into, on the patch.
                let lit = here == Some(i) || (spot.is_some() && spot.as_ref() == over);
                let picture = image(pair.tinted(rail::PICTURE, c.primary)).width(rail::PICTURE as f32).height(rail::PICTURE as f32);
                let row = rail::item(picture, rail::label(name, c.on_surface), None, lit, Some(go), &c);
                // A pin's press shared, so a hold still lifts it (`drag::Reorder`).
                let pin = i.checked_sub(fixed);
                let mut m = mouse_area(Element::from(if pin.is_some() { row.shared() } else { row }));
                if let Some(p) = pin {
                    m = m.on_right_press(Message::PinMenu(id, p));
                }
                if let Some(s) = spot {
                    m = m.on_enter(Message::Spot(id, s.clone(), true)).on_exit(Message::Spot(id, s, false));
                }
                m.into()
            })
            .collect();
        let pins = items.split_off(fixed);
        let mut list = column![rail::title("Favorites", &c), Column::with_children(items).spacing(rail::APART)];
        if !pins.is_empty() {
            let pins = Reorder::new(pins).spacing(rail::APART).lift(rail::patch(&c), rail::CORNER, drag::ROW_LEVEL).on_drag(move |i| Message::Lift(id, fixed + i), move |from, to| Message::MovePin(id, from, to));
            list = list.push(rail::title("Pinned", &c)).push(pins);
        }
        mp_ui::scroll::list(list, c).height(Length::Fill).into()
    }

    /// The dragged things (Finder's drag, AppKit's "no formation", his pick 2026-12-09,
    /// Apple Look step 12; GNOME Files' pile of four pictures before): each picked thing in
    /// sight as the grid or the list draws it, unpicked and `DRAG_SEEN` strong, kept where
    /// it sat round the pointer; with two or more, Finder's red count badge `SPACE_100`
    /// right of and under the pointer.
    pub(crate) fn drag_view<'a>(&'a self, d: &'a Drag) -> Element<'a, Message> {
        let c = self.colours;
        let mut layers: Vec<Element<'a, Message>> = d
            .items
            .iter()
            .map(|t| {
                let at = d.at + t.from;
                let face = if self.grid { self.grid_thing((t.kind, t.name.clone(), false, 1.0, false), false, DRAG_SEEN, t.size) } else { self.row_thing(t) };
                pin(face).position(at).into()
            })
            .collect();
        if d.paths.len() > 1 {
            let count = if d.paths.len() > 9999 { "9999+".to_string() } else { d.paths.len().to_string() };
            // Finder's drag count (his pick 2026-12-09, Apple Look step 12): a red round
            // badge, the number in Headline; its room ours (`BADGE_ROOM`).
            let role = apple::HEADLINE;
            let number = text(count).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(c.on_error);
            let badge = container(number).padding(BADGE_ROOM).style(move |_| container::Style { background: Some(c.error.into()), border: border::rounded(role.line / 2.0 + BADGE_ROOM[0]), ..Default::default() });
            layers.push(pin(badge).position(d.at + iced::Vector::new(SPACE_100, SPACE_100)).into());
        }
        stack(layers).width(Length::Fill).height(Length::Fill).into()
    }

    /// A dragged list row: its picture and name where `table_row` puts them, no ground,
    /// `DRAG_SEEN` strong.
    fn row_thing<'a>(&self, t: &Dragged) -> Element<'a, Message> {
        let c = self.colours;
        let side = ROWS[self.rows_zoom] as f32;
        let role = apple::BODY;
        let name = text(t.name.clone()).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(c.on_surface.scale_alpha(DRAG_SEEN)).wrapping(text::Wrapping::None);
        let picture = image(self.pictures.kinds[t.kind as usize].get(false)).width(side).height(side).opacity(DRAG_SEEN);
        row![space().width(TABLE_PICTURE_IN), picture, space().width(TABLE_NAME_IN), container(name).width(Length::Fill).clip(true)].align_y(Alignment::Center).width(t.size.width).height(t.size.height).into()
    }

    /// Recents: copies at work first (a bar, the share done, a stop button), then every
    /// action newest first with when, and Undo or Redo while it can be. Apple Look step 12
    /// (his picks 2026-12-09): Files' list rows (`Lists/Tables`: every other row Fills
    /// Quinary, Body words, the rest in the secondary grey), `RECENT_LINE` tall to hold
    /// Apple's push button (Undo / Redo, `ask::choice`), Apple's progress bar.
    pub(crate) fn recents_view<'a>(&'a self, id: window::Id, w: &'a Win) -> Element<'a, Message> {
        let c = self.colours;
        let pic = &self.pictures;
        let soft = c.secondary_label();
        let body = |s: String, colour: Color| {
            let role = apple::BODY;
            text(s).size(role.size).line_height(Pixels(role.line)).font(role.font()).color(colour).wrapping(text::Wrapping::None)
        };
        let picture = |p: &Pair| image(p.tinted(ICON, soft)).width(ICON as f32).height(ICON as f32);
        // A row's room: the list rows' ground, the picture and name where theirs sit.
        let line = |inside: Element<'a, Message>, odd: bool| -> Element<'a, Message> {
            let ground = odd.then(|| c.grey(colours::apple::FILL_QUINARY));
            let face = container(inside).width(Length::Fill).style(move |_| container::Style { background: ground.map(Into::into), border: border::rounded(TABLE_CORNER), ..Default::default() });
            container(face).padding(iced::Padding { left: TABLE_IN, right: TABLE_OUT, ..iced::Padding::ZERO }).into()
        };
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        for j in &self.jobs {
            let names: Vec<String> = j.pairs.iter().filter_map(|(f, _)| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
            let what = if names.len() == 1 { format!("\u{201c}{}\u{201d}", names[0]) } else { format!("{} items", names.len()) };
            let to = j.pairs.first().and_then(|(_, t)| t.parent()).map(show_name).unwrap_or_default();
            let verb = if j.kind == Kind::Copy { "Copying" } else { "Moving" };
            let share = if j.total > 0 { (j.done as f32 / j.total as f32).min(1.0) } else { 0.0 };
            let top = row![
                space().width(TABLE_PICTURE_IN),
                picture(if j.kind == Kind::Copy { &pic.copy } else { &pic.cut }),
                space().width(TABLE_NAME_IN),
                container(body(format!("{verb} {what} to {to}"), c.grey(colours::apple::LABEL))).width(Length::Fill).clip(true),
                body(format!("{}%", (share * 100.0) as u32), soft),
                toolbar::button(&pic.stop, Some(Message::Stop(j.id)), &c),
            ]
            .align_y(Alignment::Center)
            .height(RECENT_LINE);
            // The bar under the words, from where they start to the row's end.
            let thin = container(progress::bar(share, &c)).padding(iced::Padding { left: TABLE_PICTURE_IN, right: TABLE_NAME_IN, bottom: TABLE_NAME_IN, ..iced::Padding::ZERO });
            parts.push(line(column![top, thin].into(), false));
        }
        if self.recents.is_empty() {
            if parts.is_empty() {
                return mp_ui::empty::view(mp_ui::empty::Kind::Nothing, "Nothing done yet", &c);
            }
            return column(parts).into();
        }
        let list = self.long(id, w, self.recents.len(), RECENT_LINE, move |i| {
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
            let button: Element<'a, Message> = match &l.act {
                Act::Delete(_) => space().width(Length::Shrink).into(),
                _ if l.undone => ask::choice("Redo", ask::Kind::Tonal, ok.then_some(Message::Line(id, l.id, true)), &c),
                _ => ask::choice("Undo", ask::Kind::Tonal, ok.then_some(Message::Line(id, l.id, false)), &c),
            };
            let shown = if l.undone { soft } else { c.grey(colours::apple::LABEL) };
            let mut said = row![body(words, shown)].spacing(TABLE_NAME_IN);
            if let Some(why) = why {
                said = said.push(body(format!("\u{2014} {why}"), c.grey(colours::apple::TERTIARY_LABEL)));
            }
            let inside = row![
                space().width(TABLE_PICTURE_IN),
                picture(icon),
                space().width(TABLE_NAME_IN),
                container(said).width(Length::Fill).clip(true),
                container(body(folder::date(l.at), soft)).padding(iced::Padding { left: TABLE_CELL_IN, ..iced::Padding::ZERO }).width(DATE_W).clip(true),
                button,
                space().width(TABLE_CELL_IN),
            ]
            .align_y(Alignment::Center)
            .height(RECENT_LINE);
            line(inside.into(), i % 2 == 1)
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
        let home = mp_ui::desktop::home();
        let picked_at = move |i: usize| self.binned.get(i).is_some_and(|b| w.picked.contains(&key(&b.binned)));
        let list = self.long(id, w, self.binned.len(), line, move |at| {
            let item = &self.binned[at];
            let name = item.binned.from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let up = item.binned.from.parent().map(|p| match p.strip_prefix(&home) {
                Ok(rest) if rest.as_os_str().is_empty() => "Home".to_string(),
                Ok(rest) => format!("~/{}", rest.display()),
                Err(_) => p.display().to_string(),
            });
            let row = Table {
                at,
                kind: kind::of(&name, item.dir),
                faded: 1.0,
                name,
                rest: [(up.unwrap_or_default(), WHERE_W), (folder::date(item.when), DATE_W)],
                picked: picked_at(at),
                above: at > 0 && picked_at(at - 1),
                below: picked_at(at + 1),
                target: false,
            };
            self.table_row(id, w, line, row)
        });
        column![self.table_head(side, [("Original Location", WHERE_W), ("Deleted", DATE_W)]), list].into()
    }

    /// The right-click menu for what was clicked.
    pub(crate) fn context_items(&self, id: window::Id, w: &Win, target: Target) -> Vec<Item<'_, Message>> {
        let pic = &self.pictures;
        let entry = |icon: &Pair, label: &'static str, d: Do| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked: false, pick: Message::Do(id, d) }).keys(crate::keys_of(&d));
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
                // The watch face's other tools came here (Apple Look step 5, his pick: Finder's
                // way); one that can't act is left out (the HIG's Context menus).
                let act = |icon: &Pair, label: &'static str, picked: bool, pick: Message| Item::Row(drop::Row { icon: icon.clone(), label, after: None, picked, pick });
                let (zoom, most) = if self.grid { (self.grid_zoom, GRID.len() - 1) } else { (self.rows_zoom, ROWS.len() - 1) };
                let mut v = vec![entry(&pic.folder_plus, "New Folder\u{2026}", Do::NewFolder), entry(&pic.file_plus, "New File\u{2026}", Do::NewFile), Item::Section];
                if self.clipboard.is_some() {
                    v.push(entry(&pic.paste, "Paste", Do::Paste));
                }
                v.push(entry(&pic.select_all, "Select All", Do::All));
                v.push(Item::Section);
                v.push(act(&pic.eye, "Show Hidden Files", self.hidden, Message::Hidden).keys(&["Ctrl", "H"]));
                if zoom < most {
                    v.push(act(&pic.bigger, "Zoom In", false, Message::Zoom(1)).keys(&["Ctrl", "="]));
                }
                if zoom > 0 {
                    v.push(act(&pic.smaller, "Zoom Out", false, Message::Zoom(-1)).keys(&["Ctrl", "-"]));
                }
                v.push(Item::Section);
                if !self.pins.contains(&w.folder) {
                    v.push(entry(&pic.pin, "Pin", Do::PinHere));
                }
                v.push(act(&pic.terminal, "Open in Terminal", false, Message::Terminal(id)));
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
