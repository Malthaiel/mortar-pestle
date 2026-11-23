//! One File Explorer for every window (GNOME Files' way): the first start takes
//! `org.freedesktop.FileManager1` on the session bus, the name other programs call
//! to show a folder or a file ("show in folder"); a second start (Super+E, the
//! Start menu) hands its folder to the first through that same call and ends. The
//! bus starts the program on a call while none runs
//! (`~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service`, `--bus`).
//!
//! ```text
//! busctl --user call org.freedesktop.FileManager1 /org/freedesktop/FileManager1 org.freedesktop.FileManager1 ShowFolders ass 1 file:///home 0
//! ```

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use iced::Subscription;
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};

const NAME: &str = "org.freedesktop.FileManager1";
const PATH: &str = "/org/freedesktop/FileManager1";

#[derive(Debug, Clone)]
pub enum Call {
    /// Open these folders, a window each.
    Folders(Vec<PathBuf>),
    /// Show these files picked in their folders (Properties waits for step 6).
    Items(Vec<PathBuf>),
}

struct Manager(UnboundedSender<Call>);

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl Manager {
    fn show_folders(&self, uris: Vec<String>, _startup_id: String) {
        let _ = self.0.unbounded_send(Call::Folders(paths(&uris)));
    }
    fn show_items(&self, uris: Vec<String>, _startup_id: String) {
        let _ = self.0.unbounded_send(Call::Items(paths(&uris)));
    }
    fn show_item_properties(&self, uris: Vec<String>, _startup_id: String) {
        let _ = self.0.unbounded_send(Call::Items(paths(&uris)));
    }
}

fn paths(uris: &[String]) -> Vec<PathBuf> {
    uris.iter().map(|u| mp_ui::portal::path(u)).collect()
}

static CALLS: Mutex<Option<UnboundedReceiver<Call>>> = Mutex::new(None);

/// Takes the name, or says another File Explorer has it (`mp_ui::bus::take`).
pub fn take() -> Result<(), mp_ui::bus::Taken> {
    let (tx, rx) = mpsc::unbounded();
    mp_ui::bus::take(NAME, PATH, Manager(tx))?;
    *CALLS.lock().unwrap() = Some(rx);
    Ok(())
}

/// Asks the running File Explorer for a window on `folder`.
pub fn show(folder: &Path) {
    let call = async {
        let conn = zbus::Connection::session().await?;
        conn.call_method(Some(NAME), PATH, Some(NAME), "ShowFolders", &(vec![mp_ui::portal::address(folder)], "")).await
    };
    if let Err(e) = zbus::block_on(call) {
        eprintln!("mp-files: the running File Explorer didn't answer: {e}");
    }
}

/// The calls, in the order they came.
pub fn calls() -> Subscription<Call> {
    Subscription::run(|| CALLS.lock().unwrap().take().unwrap_or_else(|| mpsc::unbounded().1))
}
