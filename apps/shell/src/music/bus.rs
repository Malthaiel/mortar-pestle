//! The music box's name on the session bus: niri's Mod+Shift+D calls `Key` (the box
//! holds the whole top drawer), Mod+M and the Start menu's Music row `Window` (the big
//! window). The strip serves it from its start.
//!
//! ```text
//! busctl --user call dev.malthaiel.MortarPestle.Music /dev/malthaiel/MortarPestle/Music dev.malthaiel.MortarPestle.Music Key
//! ```

use std::thread;

use iced::Subscription;
use iced::futures::channel::mpsc::{self, UnboundedSender};

const NAME: &str = "dev.malthaiel.MortarPestle.Music";
const PATH: &str = "/dev/malthaiel/MortarPestle/Music";

#[derive(Debug, Clone)]
pub enum Call {
    /// The shortcut: the box opens on the mouse's screen, or closes.
    Key,
    /// Super+M and the Start menu's Music row: the big window opens, comes forward, or
    /// closes when in front (Music Window plan step 2).
    Window,
}

struct Music(UnboundedSender<Call>);

#[zbus::interface(name = "dev.malthaiel.MortarPestle.Music")]
impl Music {
    fn key(&self) {
        let _ = self.0.unbounded_send(Call::Key);
    }

    fn window(&self) {
        let _ = self.0.unbounded_send(Call::Window);
    }
}

/// The calls, in the order they came (a leave never overtakes its enter). The name is
/// taken once the program runs, so a call that started it waits on the bus till then.
pub fn calls() -> Subscription<Call> {
    Subscription::run(|| {
        let (tx, rx) = mpsc::unbounded();
        thread::spawn(move || {
            let serve = async {
                // Held alone (`mp_ui::bus`): a second strip's ask ends below.
                let _conn = mp_ui::bus::alone().serve_at(PATH, Music(tx)).name(NAME).build().await?;
                std::future::pending::<zbus::Result<()>>().await
            };
            // Another copy holding the name (NameTaken) takes the shortcut; the strip
            // goes on, its bar's page buttons still open its own box.
            if let Err(e) = zbus::block_on(serve) {
                eprintln!("mp-shell: music: session bus: {e}");
            }
        });
        rx
    })
}
