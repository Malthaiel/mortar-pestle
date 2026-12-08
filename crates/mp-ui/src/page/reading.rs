//! What a window keeps beside the page it shows, and its answer to the page's acts: the
//! code block under the pointer and the one just copied (its check for a second), each
//! fold's glide, the details' heading pointed at, the room the words were measured in.
//! Notes' own until the shell's right panel drew a page too (Right Panel Split step 3,
//! 2026-11-26): one copy for every app showing a page.
//!
//! Typing on the page (his ask 2026-11-26: "type and delete ... both in this notes panel
//! and in the main notes app"): a click on a page-level block turns it into its words
//! (Obsidian's source view, that block only), the rest of the page drawn as it was; each
//! key saves the page at once (`mp_save`), spliced into its words as they are on the
//! drive, so a line voice added meanwhile stays. A click on another block, under the last
//! one, or Esc leaves the words, and the window reads the page again (`Act::Saved`).
//!
//! Selecting (his ask 2026-12-04, his pick "Drag selects, click types"): a press dragged
//! over the drawn words selects them, across blocks; a plain click still types in that
//! block. Ctrl+A selects every text, Ctrl+C copies the words as drawn, Esc or a click
//! clears it (the window's keys: `select_all`, `copy`, `deselect`).

use std::collections::HashMap;
use std::time::Duration;

use iced::Task;
use iced::time::Instant;
use iced::widget::text_editor::{self, Content};

use super::{Act, Fold, Look, Mark, Page, Spot, doc, fold};
use crate::colours::Colours;
use crate::icon::Pair;
use crate::motion::Tween;

/// Obsidian's copy button shows its check this long (`setTimeout(..., 1e3)`).
const COPIED: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Reading {
    /// The code block under the pointer; the one just copied (and which copy).
    hover: Option<usize>,
    copied: Option<(usize, u64)>,
    copies: u64,
    /// Each fold moved, gliding, and how open it is now (0 shut, 1 open).
    folds: HashMap<Fold, Tween>,
    open: HashMap<Fold, f32>,
    details_over: bool,
    edit: Option<Edit>,
    /// A new page's name in its box (the window renames the file).
    name: Option<String>,
    /// Selecting: where a press over words landed (its `Act::Point` comes just before
    /// its `Act::Down`), the press held (its page-level block, for a click to type in)
    /// and whether it moved, and the selection from where it started to where it is now.
    /// shortcut: a let go off every pressable part sends no `Act::Up`, so the press
    /// stays "held" till the next one; only a drag begun off the page and moved over
    /// its words then moves the selection.
    pressed_at: Option<Mark>,
    held: Option<Option<usize>>,
    moved: bool,
    select: Option<(Mark, Mark)>,
}

/// The words being typed in: where they start in the page's words (as on the drive),
/// how long they stand on the page as drawn (it is read again only on leaving or another
/// program's change), the words as last saved, the words being typed, and the page as
/// last saved (its change on the drive is ours: no read needed).
struct Edit {
    start: usize,
    drawn: usize,
    saved: String,
    content: Content,
    whole: String,
}

impl Edit {
    /// A place on the page as drawn as a place on the drive: one after the words typed in
    /// moves on by what they changed.
    fn on_drive(&self, at: usize) -> usize {
        if at >= self.start + self.drawn { at - self.drawn + self.saved.len() } else { at }
    }
}

/// The words being typed in: one at a time, so one name (its keys asked for on a click).
pub fn typing() -> iced::widget::Id {
    iced::widget::Id::new("mp-ui-page-typing")
}

impl Reading {
    /// What the page is drawn with: the colours, the round tick's check, the code block's
    /// copy picture and its check.
    pub fn look<'a>(&'a self, c: Colours, check: &'a Pair, copy: &'a Pair, copied: &'a Pair) -> Look<'a> {
        let edit = self.edit.as_ref().map(|e| (e.start..e.start + e.drawn, &e.content));
        Look { c, check, copy, copied, hover: self.hover, done: self.copied.map(|(at, _)| at), open: &self.open, details_over: self.details_over, edit, name: self.name.as_deref(), select: self.selected() }
    }

    /// The page's act on `page`: answered here, or handed back for the window (a link to
    /// follow, a measured spot to jump to; the page's top also sets its room). A copy
    /// writes the block's words and says `done(n)` a second later (`copy_done`).
    pub fn act<M: Send + 'static>(&mut self, act: Act, page: &mut Page, done: impl Fn(u64) -> M + Send + 'static) -> (Task<M>, Option<Act>) {
        // A press's point is its `Down`'s only (one that pressed a fold or a copy button
        // made no `Down`).
        if !matches!(act, Act::Point(..) | Act::Down(_)) {
            self.pressed_at = None;
        }
        match act {
            Act::Point(n, at, true) => self.pressed_at = Some((n, at)),
            Act::Point(n, at, false) => {
                if self.held.is_some() {
                    // A press off the words starts the selection where the drag first meets them.
                    let from = self.select.map_or((n, at), |(from, _)| from);
                    self.select = Some((from, (n, at)));
                    self.moved = true;
                }
            }
            Act::Down(block) => {
                self.held = Some(block);
                self.moved = false;
                self.select = self.pressed_at.take().map(|m| (m, m));
            }
            Act::Up => {
                if let Some(block) = self.held.take()
                    && !self.moved
                {
                    self.select = None;
                    if let Some(i) = block {
                        return self.act(Act::Edit(i), page, done);
                    }
                }
            }
            Act::CodeIn(at) => self.hover = at,
            Act::DetailsOver(over) => self.details_over = over,
            Act::Fold(f, was_open) => {
                let now = Instant::now();
                let (to, motion) = if was_open { (0.0, fold::SHUT) } else { (1.0, fold::OPEN) };
                let t = self.folds.entry(f).or_insert_with(|| Tween::new(if was_open { 1.0 } else { 0.0 }, motion));
                t.go_with(to, now, motion);
                self.open.insert(f, t.value(now));
            }
            Act::Copy(at) => {
                let words = code_text(&page.doc.blocks, at).unwrap_or_default();
                self.copies += 1;
                self.copied = Some((at, self.copies));
                let n = self.copies;
                return (Task::batch([iced::clipboard::write(words), crate::off(move || std::thread::sleep(COPIED), move |_| done(n))]), None);
            }
            Act::Spot(Spot::Top, r) => {
                if (page.room - r.width).abs() >= 1.0 {
                    page.room = r.width;
                }
                return (Task::none(), Some(act));
            }
            Act::Edit(i) => {
                let Some(span) = page.doc.spans.get(i).cloned() else { return (Task::none(), None) };
                return self.start(page, span.start, span.end);
            }
            Act::EditEnd => {
                self.select = None;
                let end = page.source.len();
                return self.start(page, end, end);
            }
            Act::Type(action) => {
                let Some(e) = self.edit.as_mut() else { return (Task::none(), None) };
                let edit = action.is_edit();
                e.content.perform(action);
                if edit && let Err(why) = save(e, &page.path) {
                    eprintln!("mp-ui: typing on {}: {why}", page.path.display());
                    self.edit = None;
                    return (Task::none(), Some(Act::Saved));
                }
            }
            Act::Leave => {
                if self.edit.take().is_some() {
                    return (Task::none(), Some(Act::Saved));
                }
            }
            // A list tick (piece D, the plan's decision 7): flipped in the file, only if the
            // file is still the page as drawn (as typing left it, while typing: the tick
            // stood outside the words typed in, so typing goes on, Obsidian's).
            Act::Tick(at) => {
                // Its press made no `Down`: the let go's `Up` is no click to type with.
                self.held = None;
                let (known, at) = match &self.edit {
                    Some(e) => (e.whole.as_str(), e.on_drive(at)),
                    None => (page.source.as_str(), at),
                };
                match flip(known, &page.path, at) {
                    Ok(whole) => {
                        if let Some(e) = self.edit.as_mut() {
                            // A letter of more than a byte made one (`[✓]`): what follows
                            // it moves back by as much (never below it).
                            if at < e.start {
                                e.start = e.start + whole.len() - e.whole.len();
                            }
                            e.whole = whole;
                        }
                    }
                    Err(why) => eprintln!("mp-ui: ticking on {}: {why}", page.path.display()),
                }
                // The typing box lost its keys to the press (any press outside it does).
                let keys = if self.edit.is_some() { iced::widget::operation::focus(typing()) } else { Task::none() };
                return (keys, Some(Act::Saved));
            }
            Act::Saved => {}
            Act::Name(words) => {
                if self.name.is_some() {
                    self.name = Some(words);
                }
            }
            Act::Link(_) | Act::Spot(..) | Act::Named => return (Task::none(), Some(act)),
        }
        (Task::none(), None)
    }

    /// Typing begins at `start..end` of the page as drawn (a block, or the end): its words
    /// as on the drive now, the keys asked for, the cursor at their end. Words typed in
    /// before were saved with each key: the page as drawn is behind the drive by what they
    /// changed, so a place after them moves on by as much.
    fn start<M: Send + 'static>(&mut self, page: &Page, mut start: usize, mut end: usize) -> (Task<M>, Option<Act>) {
        let behind = self.edit.take();
        if let Some(b) = &behind
            && start >= b.start + b.drawn
        {
            (start, end) = (b.on_drive(start), b.on_drive(end));
        }
        let disk = std::fs::read_to_string(&page.path).unwrap_or_else(|_| page.source.clone());
        let (start, end) = (start.min(disk.len()), end.min(disk.len()));
        // A block's words without the line ends after them.
        let end = start + disk.get(start..end).unwrap_or_default().trim_end_matches(['\n', '\r']).len();
        let saved = disk.get(start..end).unwrap_or_default().to_string();
        let mut content = Content::with_text(&saved);
        content.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        self.edit = Some(Edit { start, drawn: end - start, saved, content, whole: disk });
        // After other words typed in, the page is read again at once (`reread` then finds
        // these on it).
        (iced::widget::operation::focus(typing()), behind.map(|_| Act::Saved))
    }

    /// The page was read again (`Act::Saved`, or another program changed it): the words
    /// typed in stand on it as last saved (their length on it now), or, changed from
    /// elsewhere, typing ends there.
    pub fn reread(&mut self, page: &Page) {
        // Its texts may stand elsewhere now.
        self.select = None;
        let Some(e) = self.edit.as_mut() else { return };
        if page.source.get(e.start..e.start + e.saved.len()) == Some(e.saved.as_str()) {
            e.drawn = e.saved.len();
            e.whole = page.source.clone();
        } else {
            self.edit = None;
        }
    }

    /// The selection, first mark first; none when it holds nothing.
    fn selected(&self) -> Option<(Mark, Mark)> {
        let (a, b) = self.select?;
        (a != b).then(|| (a.min(b), a.max(b)))
    }

    /// Ctrl+A: every text on `page` as last drawn.
    pub fn select_all(&mut self, page: &Page) {
        let texts = page.texts.borrow();
        self.select = texts.list.last().map(|last| ((0, 0), (texts.list.len() - 1, last.words.len())));
    }

    /// Ctrl+C: the words selected, as drawn, onto the clipboard.
    pub fn copy<M: Send + 'static>(&self, page: &Page) -> Task<M> {
        match self.selected() {
            Some(s) => iced::clipboard::write(super::copied(&page.texts.borrow().list, s)),
            None => Task::none(),
        }
    }

    /// Esc: the selection gone.
    pub fn deselect(&mut self) {
        self.select = None;
    }

    /// A new page's name box opened with `words` (none: shut).
    pub fn naming(&mut self, words: Option<String>) {
        self.name = words;
    }

    /// The words in the name box, while it is open.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The page on the drive is as typing last saved it: its change was ours (each key
    /// saves), so the window need not read it again.
    pub fn ours(&self, disk: &str) -> bool {
        self.edit.as_ref().is_some_and(|e| e.whole == disk)
    }

    /// Copy `n`'s second is up: its check goes, unless a newer copy took it.
    pub fn copy_done(&mut self, n: u64) {
        if self.copied.is_some_and(|(_, c)| c == n) {
            self.copied = None;
        }
    }

    /// A frame while a fold moves (`moving`): each fold where it is now.
    pub fn frame(&mut self, now: Instant) {
        for (f, t) in &self.folds {
            self.open.insert(*f, t.value(now));
        }
    }

    /// A fold still moving, or one frame past its end so it lands there: frames wanted.
    pub fn moving(&self, now: Instant) -> bool {
        self.folds.iter().any(|(f, t)| t.moving(now) || self.open.get(f) != Some(&t.value(now)))
    }
}

/// The words of the page's code block `at` (counted as `doc` counts them).
fn code_text(blocks: &[doc::Block], at: usize) -> Option<String> {
    blocks.iter().find_map(|b| match b {
        doc::Block::Code { text, at: a } if *a == at => Some(text.clone()),
        doc::Block::Quote(inner) | doc::Block::Callout { blocks: inner, .. } => code_text(inner, at),
        doc::Block::List { items, .. } => items.iter().find_map(|i| code_text(&i.blocks, at)),
        _ => None,
    })
}

/// Saves the words typed in: spliced into the page as on the drive now, where they were
/// last saved. Changed there from elsewhere (not a line added after them), refused.
fn save(e: &mut Edit, path: &std::path::Path) -> Result<(), String> {
    let disk = std::fs::read_to_string(path).map_err(|why| why.to_string())?;
    let end = e.start + e.saved.len();
    if disk.get(e.start..end) != Some(e.saved.as_str()) {
        return Err("the page changed there meanwhile".into());
    }
    let words = e.content.text();
    // A new block at the end of the words before it: a blank line between.
    let gap = if e.saved.is_empty() && e.start == disk.len() && !disk.is_empty() && !words.is_empty() {
        if disk.ends_with("\n\n") {
            ""
        } else if disk.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        }
    } else {
        ""
    };
    let whole = format!("{}{gap}{words}{}", &disk[..e.start], &disk[end..]);
    mp_save::save(path, &whole).map_err(|why| why.to_string())?;
    e.start += gap.len();
    e.saved = words;
    e.whole = whole;
    Ok(())
}

/// Flips the tick whose letter is at `at`: a space (or tab) made `x`, any other letter a
/// space. Refused unless the page on the drive is `known`, the page its tick was read
/// from. The page as saved.
fn flip(known: &str, path: &std::path::Path, at: usize) -> Result<String, String> {
    let disk = std::fs::read_to_string(path).map_err(|why| why.to_string())?;
    if disk != known {
        return Err("the page changed meanwhile".into());
    }
    let letter = disk.get(at..).and_then(|s| s.chars().next()).ok_or("no tick there")?;
    let to = if letter.is_whitespace() { "x" } else { " " };
    let whole = format!("{}{to}{}", &disk[..at], &disk[at + letter.len_utf8()..]);
    mp_save::save(path, &whole).map_err(|why| why.to_string())?;
    Ok(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: usize, saved: &str) -> Edit {
        Edit { start, drawn: saved.len(), saved: saved.into(), content: Content::with_text(saved), whole: String::new() }
    }

    #[test]
    fn typing_splices_into_the_page_as_on_the_drive() {
        let dir = std::env::temp_dir().join(format!("mp-ui-typing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.md");
        mp_save::save(&path, "# A\n\nold words\n\nlast\n").unwrap();
        // A block typed in: its words changed, a line added at the end meanwhile kept.
        let mut e = edit(5, "old words");
        mp_save::save(&path, "# A\n\nold words\n\nlast\nvoice\n").unwrap();
        e.content = Content::with_text("new\nwords");
        save(&mut e, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# A\n\nnew\nwords\n\nlast\nvoice\n");
        // Changed there from elsewhere: refused, the page as it is.
        mp_save::save(&path, "# A\n\nother\n").unwrap();
        assert!(save(&mut e, &path).is_err());
        // A new block at the end: a blank line before it.
        let mut e = edit(11, "");
        e.content = Content::with_text("more");
        save(&mut e, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# A\n\nother\n\nmore");
        assert_eq!(e.start, 12);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_tick_flips_only_on_the_page_drawn() {
        let dir = std::env::temp_dir().join(format!("mp-ui-tick-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.md");
        let page = "- [ ] a\n- [x] b\n- [~] c\n";
        mp_save::save(&path, page).unwrap();
        let page = flip(page, &path, 3).unwrap();
        let page = flip(&page, &path, 11).unwrap();
        let page = flip(&page, &path, 19).unwrap();
        assert_eq!(page, "- [x] a\n- [ ] b\n- [ ] c\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), page);
        // Changed on the drive since: refused, the page as it is.
        mp_save::save(&path, "- [ ] a\nnew\n").unwrap();
        assert!(flip(&page, &path, 3).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "- [ ] a\nnew\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
