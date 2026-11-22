//! mp-theme's tap (SIGUSR2: "read the colours again"). The other apps block it and wait
//! for it (`colours::hold` + `colours::changes`), but the engine's start clears every
//! thread's signal mask (Chromium's own start-up does), which left the browser unheard
//! by mp-theme and, had the tap come, ended by it. So the browser catches it instead, for
//! the whole program, whichever thread it lands on: the catcher writes a byte down a pipe
//! and `taps` makes each into a message.

use std::sync::atomic::{AtomicI32, Ordering};

use iced::futures::Stream;
use libc::c_int;

static WRITE: AtomicI32 = AtomicI32::new(-1);
static READ: AtomicI32 = AtomicI32::new(-1);

extern "C" fn caught(_: c_int) {
    // SAFETY: write is safe inside a signal catcher; one byte, never waits (O_NONBLOCK).
    unsafe { libc::write(WRITE.load(Ordering::Relaxed), b"t".as_ptr().cast(), 1) };
}

/// Starts catching the tap: after `engine::start`, whose start clears the mask.
pub fn catch() {
    let mut fds = [-1; 2];
    // SAFETY: plain C calls on our own pipe and this program's catcher for one signal.
    unsafe {
        if libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
            return;
        }
        libc::fcntl(fds[1], libc::F_SETFL, libc::O_NONBLOCK);
        READ.store(fds[0], Ordering::Relaxed);
        WRITE.store(fds[1], Ordering::Relaxed);
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = caught as extern "C" fn(c_int) as libc::sighandler_t;
        act.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut act.sa_mask);
        libc::sigaction(libc::SIGUSR2, &act, std::ptr::null_mut());
    }
}

/// One item per tap.
pub fn taps() -> impl Stream<Item = ()> {
    iced::stream::channel(1, async |mut out| {
        let fd = READ.load(Ordering::Relaxed);
        if fd >= 0 {
            std::thread::spawn(move || {
                let mut buf = [0u8; 64];
                // SAFETY: reads into our own buffer from our own pipe.
                while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {
                    // Full = a re-read is already waiting, which covers this one.
                    if out.try_send(()).is_err() && out.is_closed() {
                        return;
                    }
                }
            });
        }
        std::future::pending::<()>().await
    })
}
