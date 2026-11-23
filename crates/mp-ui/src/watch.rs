//! A word each time one of some folders really changes (a name made, gone or moved; a
//! file saved or its details changed), 200 ms batched, while the app asks for it. Our
//! own inotify: `notify`'s watch also heard every open and read of a file there (923
//! wake-ups in 10 s on Home, nothing changed) and its debouncer ticked 20 times a second
//! (measured 2026-11-03); this one sleeps until a real change. One thread and one inotify
//! for all the folders (Notes watches every folder of a vault: the Citadel has 40). The
//! File Explorer's, moved here when Notes became its second user (M&P Notes plan step 1).

use std::hash::Hash;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::time::Duration;

use iced::Subscription;
use iced::futures::StreamExt;
use iced::futures::channel::mpsc;

/// `key` each time one of `folders` changes (not what is inside its folders: each is
/// named). A new list starts a new watch, the old one ending.
pub fn changes<K: Hash + Clone + Send + 'static>(key: K, folders: Vec<PathBuf>) -> Subscription<K> {
    Subscription::run_with((key, folders), |(key, folders)| {
        let (tx, rx) = mpsc::unbounded();
        let key = key.clone();
        let watch = Watch::start(folders, tx);
        rx.map(move |()| {
            let _ = &watch;
            key.clone()
        })
    })
}

/// The watching thread; dropped (the window shut or moved on), it's told to end.
struct Watch(Option<OwnedFd>);

impl Watch {
    fn start(folders: &[PathBuf], tx: mpsc::UnboundedSender<()>) -> Self {
        // SAFETY: plain calls; each descriptor made here is owned right away.
        let made = unsafe {
            let notes = libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK);
            let bell = libc::eventfd(0, libc::EFD_CLOEXEC);
            (notes >= 0 && bell >= 0).then(|| (OwnedFd::from_raw_fd(notes), OwnedFd::from_raw_fd(bell)))
        };
        let Some((notes, bell)) = made else { return Self(None) };
        let mask = libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_ATTRIB | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
        let mut any = false;
        for folder in folders {
            let Ok(path) = std::ffi::CString::new(folder.as_os_str().as_encoded_bytes()) else { continue };
            // SAFETY: a valid descriptor and a NUL-ended path.
            any |= unsafe { libc::inotify_add_watch(notes.as_raw_fd(), path.as_ptr(), mask) } >= 0;
        }
        if !any {
            return Self(None);
        }
        let Ok(ring) = bell.try_clone() else { return Self(None) };
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let drain = |buf: &mut [u8]| {
                // SAFETY: reads into our own buffer from our own descriptor.
                while unsafe { libc::read(notes.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
            };
            loop {
                let mut fds = [libc::pollfd { fd: notes.as_raw_fd(), events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: ring.as_raw_fd(), events: libc::POLLIN, revents: 0 }];
                // SAFETY: two pollfds we own; no timeout, so it sleeps till one is told.
                if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } < 0 || fds[1].revents != 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
                drain(&mut buf);
                if tx.unbounded_send(()).is_err() {
                    break;
                }
            }
        });
        Self(Some(bell))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(bell) = &self.0 {
            // SAFETY: writes the eventfd's 8-byte count from our own value.
            unsafe { libc::write(bell.as_raw_fd(), (&1u64 as *const u64).cast(), 8) };
        }
    }
}
