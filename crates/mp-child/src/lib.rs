//! A program started as a child of ours: it starts with no signal held and ends with the
//! thread that started it. Rust's std hands a child the starting thread's held signals
//! ("Inherit the signal mask from the parent rather than resetting it",
//! std/src/sys/process/unix/unix.rs, rustc 1.100), so a program holding signals for its
//! signalfd (mp-player, mp-voice) or a tap (`mp_ui::signals`) passed the hold on: a curl
//! outlived the player by 20 minutes, its death signal waiting held (2026-11-01), and
//! mp-voice's pw-record never heard the SIGINT that stops it (2026-11-26).
//!
//! And the other side: a program niri starts (a key press, the strip's helpers) has its own
//! output thrown away (`~/Code/niri/src/utils/spawning.rs`, stdout and stderr to /dev/null),
//! so it says its lines into a file of its own (`log_to`).

use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

/// `cmd`, set to start with no signal held and to get SIGTERM when the thread that started
/// it ends: start it from a thread that waits for it, or that lives as long as it should.
#[allow(clippy::disallowed_methods, reason = "the one wrapped child start every app takes (clippy.toml)")]
pub fn child(cmd: &mut Command) -> &mut Command {
    // SAFETY: async-signal-safe calls only between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        })
    }
}

/// Everything said on stderr from here on goes into `path`, made afresh (a child started
/// after says its lines there too).
#[allow(clippy::disallowed_methods, reason = "the one stderr-to-a-file every app takes (clippy.toml)")]
pub fn log_to(path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // SAFETY: two open fds of ours; the file's own copy closes as `file` drops.
    if unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) } < 0 {
        return Err(format!("{}: {}", path.display(), std::io::Error::last_os_error()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_starts_with_no_signal_held() {
        // SAFETY: this test thread's own mask; the child is started from this thread.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGINT);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }
        let mut sleep = child(Command::new("sleep").arg("5")).spawn().unwrap();
        let status = std::fs::read_to_string(format!("/proc/{}/status", sleep.id())).unwrap();
        sleep.kill().unwrap();
        let _ = sleep.wait();
        let held = status.lines().find_map(|l| l.strip_prefix("SigBlk:")).unwrap().trim();
        assert_eq!(u64::from_str_radix(held, 16).unwrap(), 0);
    }
}
