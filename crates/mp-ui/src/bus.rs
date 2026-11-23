//! One copy of a program on the session bus: its name held alone. zbus 6 asks for a
//! name with "take it, and let it be taken" by default, so every new start stole the
//! name and ran a copy of its own (found in mp-files 2026-11-03). `alone` asks for
//! neither, so a second start finds the name held; `take` holds it for the program's
//! life, or says another copy has it so the caller hands over and ends. The File
//! Explorer's, Notes' and the music box's own copies, one here since M&P Notes step 1
//! (the player, with no window, keeps its own line: this crate is the window kit). The
//! strip's notices want the other way (a new strip takes over) and don't use it.

/// Another copy of the program holds the name.
pub struct Taken;

/// A session-bus connection whose name is neither taken from another copy nor let go
/// to one.
pub fn alone() -> zbus::connection::Builder<'static> {
    zbus::connection::Builder::session().allow_name_replacements(false).replace_existing_names(false)
}

/// Holds `name` alone with `object` answering at `path`, on a thread of its own for the
/// program's life: `Ok` once held (or with no session bus, the program running alone),
/// `Taken` when another copy holds it.
pub fn take<I: zbus::object_server::Interface>(name: &'static str, path: &'static str, object: I) -> Result<(), Taken> {
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        zbus::block_on(async {
            match alone().serve_at(path, object).name(name).build().await {
                Ok(_conn) => {
                    let _ = said.send(None);
                    std::future::pending::<()>().await;
                }
                Err(e) => {
                    let _ = said.send(Some(e));
                }
            }
        });
    });
    match heard.recv() {
        Ok(Some(zbus::Error::NameTaken)) => Err(Taken),
        Ok(Some(e)) => {
            eprintln!("{name}: session bus: {e}");
            Ok(())
        }
        _ => Ok(()),
    }
}
