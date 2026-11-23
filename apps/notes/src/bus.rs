//! One Notes for every start: the first takes `dev.malthaiel.MortarPestle.Notes` on the
//! session bus; a second start (Super+N, a `.md` opened from the File Explorer) hands
//! its file to the first through `Open`, brings its window forward (`niri::focus`) and
//! ends.
//!
//! ```text
//! busctl --user call dev.malthaiel.MortarPestle.Notes /dev/malthaiel/MortarPestle/Notes dev.malthaiel.MortarPestle.Notes Open s /home/me/page.md
//! ```

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use iced::Subscription;
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};

const NAME: &str = "dev.malthaiel.MortarPestle.Notes";
const PATH: &str = "/dev/malthaiel/MortarPestle/Notes";

struct Door(UnboundedSender<PathBuf>);

#[zbus::interface(name = "dev.malthaiel.MortarPestle.Notes")]
impl Door {
    /// Shows this page (or this folder as the vault).
    fn open(&self, path: String) {
        let _ = self.0.unbounded_send(PathBuf::from(path));
    }
}

static CALLS: Mutex<Option<UnboundedReceiver<PathBuf>>> = Mutex::new(None);

/// Takes the name, or says another Notes has it (`mp_ui::bus::take`).
pub fn take() -> Result<(), mp_ui::bus::Taken> {
    let (tx, rx) = mpsc::unbounded();
    mp_ui::bus::take(NAME, PATH, Door(tx))?;
    *CALLS.lock().unwrap() = Some(rx);
    Ok(())
}

/// Asks the open Notes to show `file`.
pub fn open(file: &Path) {
    let call = async {
        let conn = zbus::Connection::session().await?;
        conn.call_method(Some(NAME), PATH, Some(NAME), "Open", &(file.to_string_lossy().into_owned(),)).await
    };
    if let Err(e) = zbus::block_on(call) {
        eprintln!("mp-notes: the open Notes didn't answer: {e}");
    }
}

/// The files handed over, in the order they came.
pub fn calls() -> Subscription<PathBuf> {
    Subscription::run(|| CALLS.lock().unwrap().take().unwrap_or_else(|| mpsc::unbounded().1))
}
