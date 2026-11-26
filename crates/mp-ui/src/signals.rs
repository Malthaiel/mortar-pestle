//! The taps other programs give ours, one listener for every app (Default Components
//! plan, step 5): mp-theme's SIGUSR2 ("read the colours again": `colours::hold` +
//! `changes`), niri's SIGUSR1 and SIGRTMIN+1 to the strip (the Start menu, the left
//! panel), a second `mp-settings keybinds`' SIGUSR1 to the open Settings.
//!
//! `hold` first in `main`: each signal gets this program's catcher and is blocked on
//! this thread, so every thread started after leaves it alone; `taps` starts a thread
//! that unblocks it for itself only and reads the pipe the catcher writes to. So the
//! tap lands on that thread and interrupts nothing else, as a `sigwait` would. Caught,
//! never waited for: an engine that clears every thread's mask (Chromium's start does,
//! measured in the browser 2026-11-22) leaves the signal free to land on any thread,
//! and the catcher still turns it into a tap instead of the signal ending the program.
//! mp-theme taps only a program that blocks or catches SIGUSR2, so `hold` is also how it
//! knows we listen.

use std::sync::atomic::{AtomicI32, Ordering};

use iced::Subscription;
use iced::futures::channel::mpsc;
use libc::c_int;

/// Each signal's pipe (its number is the index; real-time ones end at 64): the end the
/// catcher writes, the end `taps` reads. -1 = not held.
static WRITE: [AtomicI32; 65] = [const { AtomicI32::new(-1) }; 65];
static READ: [AtomicI32; 65] = [const { AtomicI32::new(-1) }; 65];

extern "C" fn caught(signal: c_int) {
    // SAFETY: write is safe inside a signal catcher; one byte, never waits (O_NONBLOCK).
    // A full pipe drops the byte: a tap already waits there, which covers this one.
    unsafe { libc::write(WRITE[signal as usize].load(Ordering::Relaxed), b"t".as_ptr().cast(), 1) };
}

fn set(signal: c_int) -> libc::sigset_t {
    // SAFETY: the set is emptied before it is filled and read.
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, signal);
        set
    }
}

/// Takes `signals` (which would end the program) for `taps`: first thing in `main`,
/// before any thread starts, so they all inherit the block.
pub fn hold(signals: &[c_int]) {
    for &s in signals {
        let i = s as usize;
        if i >= WRITE.len() || WRITE[i].load(Ordering::Relaxed) >= 0 {
            continue;
        }
        let mut fds = [-1; 2];
        // SAFETY: plain C calls on our own pipe, this program's catcher for one signal and
        // this thread's mask.
        unsafe {
            if libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
                eprintln!("mp-ui: signal {s}: {}", std::io::Error::last_os_error());
                continue;
            }
            libc::fcntl(fds[1], libc::F_SETFL, libc::O_NONBLOCK);
            READ[i].store(fds[0], Ordering::Relaxed);
            WRITE[i].store(fds[1], Ordering::Relaxed);
            let mut act: libc::sigaction = std::mem::zeroed();
            act.sa_sigaction = caught as extern "C" fn(c_int) as libc::sighandler_t;
            // A call the catcher breaks into goes on by itself (the read below, and any
            // thread an engine left open to it).
            act.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut act.sa_mask);
            libc::sigaction(s, &act, std::ptr::null_mut());
            libc::pthread_sigmask(libc::SIG_BLOCK, &set(s), std::ptr::null_mut());
        }
    }
}

/// One message each time `signal` comes (held by `hold`; one subscription per signal).
pub fn taps(signal: c_int) -> Subscription<()> {
    Subscription::run_with(signal, |&s| {
        let (mut tx, rx) = mpsc::channel(1);
        let fd = READ.get(s as usize).map_or(-1, |r| r.load(Ordering::Relaxed));
        if fd >= 0 {
            std::thread::spawn(move || {
                // SAFETY: this thread's mask only: the signal comes here, nowhere else.
                unsafe { libc::pthread_sigmask(libc::SIG_UNBLOCK, &set(s), std::ptr::null_mut()) };
                let mut buf = [0u8; 64];
                // SAFETY: reads into our own buffer from our own pipe.
                while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 && !tx.is_closed() {
                    // Full = a tap is already waiting, which covers this one.
                    let _ = tx.try_send(());
                }
            });
        }
        rx
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_signal_becomes_a_byte_on_its_pipe() {
        // SIGURG: its default is to do nothing, so a failed hold can't end the test run.
        hold(&[libc::SIGURG]);
        let fd = READ[libc::SIGURG as usize].load(Ordering::Relaxed);
        assert!(fd >= 0);
        // SAFETY: the read end left non-blocking (a missed catch fails, never hangs), this
        // thread's block lifted, then the signal sent to this thread.
        unsafe {
            libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &set(libc::SIGURG), std::ptr::null_mut());
            libc::pthread_kill(libc::pthread_self(), libc::SIGURG);
        }
        let mut b = [0u8; 1];
        // SAFETY: one byte into our own buffer.
        assert_eq!(unsafe { libc::read(fd, b.as_mut_ptr().cast(), 1) }, 1);
        assert_eq!(&b, b"t");
    }
}
