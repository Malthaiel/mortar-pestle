//! What the tabs cost (his ask 2026-12-08): each awake tab's page processes and the whole
//! browser, read from `/proc` every `EVERY` on the engine's own wakes (no timer of its own).
//! Memory is Chromium's own private footprint on Linux, `RssAnon + VmSwap` from
//! `/proc/<pid>/status` (`queued_request_dispatcher.cc` `CalculatePrivateFootprintKb`, read
//! 2026-12-08): two lines, no walk of the page tables. Processor: the `utime + stime` change
//! over the wall time, as a share of every core. A page process is found by the number the
//! browser gives it, `--renderer-client-id`, on its command line (the engine tells which
//! tab each one draws for: `engine::Event::Renderer`), as the sandbox gives it process
//! numbers of its own.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// How often the numbers are read.
pub const EVERY: Duration = Duration::from_secs(2);

/// A process of ours: its client number (a page process), whether it starts others, its
/// processor ticks at the last reading.
struct Proc {
    client: Option<i32>,
    parent: bool,
    ticks: Option<u64>,
}

#[derive(Default)]
pub struct Meter {
    known: HashMap<u32, Proc>,
    at: Option<Instant>,
    /// Each process's last reading: private memory in bytes, share of all cores.
    now: HashMap<u32, (u64, f32)>,
}

impl Meter {
    /// Due for a reading at `now`.
    pub fn due(&self, now: Instant) -> bool {
        self.at.is_none_or(|t| now.duration_since(t) >= EVERY)
    }

    /// Reads every process of ours: the tree from this one down (`/proc/<pid>/task/*/children`,
    /// not into the processes that start none).
    pub fn read(&mut self, now: Instant) {
        let gone = self.at.map(|t| now.duration_since(t).as_secs_f32());
        self.at = Some(now);
        let (tick, cores) = (clock_ticks(), std::thread::available_parallelism().map_or(1, |n| n.get()) as f32);
        let mut seen = HashSet::new();
        let mut todo = vec![std::process::id()];
        self.now.clear();
        while let Some(pid) = todo.pop() {
            if !seen.insert(pid) {
                continue;
            }
            let p = self.known.entry(pid).or_insert_with(|| {
                let (kind, client) = std::fs::read(format!("/proc/{pid}/cmdline")).map(|c| kind(&c)).unwrap_or_default();
                Proc { client, parent: !matches!(kind.as_deref(), Some("renderer" | "gpu-process" | "utility")), ticks: None }
            });
            let Some(memory) = std::fs::read_to_string(format!("/proc/{pid}/status")).ok().and_then(|s| footprint(&s)) else { continue };
            let ticks = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|s| busy(&s));
            let share = match (gone, p.ticks, ticks) {
                (Some(g), Some(a), Some(b)) if g > 0.0 => (b.saturating_sub(a) as f32 / tick) / (g * cores),
                _ => 0.0,
            };
            p.ticks = ticks;
            self.now.insert(pid, (memory, share));
            if p.parent {
                todo.extend(children(pid));
            }
        }
        self.known.retain(|pid, _| seen.contains(pid));
    }

    /// The processes drawing for `clients` together: memory, share of all cores (none read yet:
    /// `None`).
    pub fn of(&self, clients: &HashSet<i32>) -> Option<(u64, f32)> {
        let mine: Vec<_> = self.known.iter().filter(|(_, p)| p.client.is_some_and(|c| clients.contains(&c))).filter_map(|(pid, _)| self.now.get(pid)).collect();
        (!mine.is_empty()).then(|| mine.iter().fold((0, 0.0), |(m, s), (a, b)| (m + a, s + b)))
    }
}

/// Every child of `pid`, over all its threads.
fn children(pid: u32) -> Vec<u32> {
    let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return Vec::new() };
    tasks.flatten().filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok()).flat_map(|s| s.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<_>>()).collect()
}

/// The processor's clock ticks a second.
fn clock_ticks() -> f32 {
    // SAFETY: sysconf only reads a setting.
    (unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).max(1) as f32
}

/// A Chromium process's `--type` and `--renderer-client-id` from its command line.
fn kind(cmdline: &[u8]) -> (Option<String>, Option<i32>) {
    let (mut kind, mut client) = (None, None);
    for arg in cmdline.split(|&b| b == 0).map(String::from_utf8_lossy) {
        if let Some(v) = arg.strip_prefix("--type=") {
            kind = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--renderer-client-id=") {
            client = v.parse().ok();
        }
    }
    (kind, client)
}

/// `RssAnon + VmSwap` in bytes from `/proc/<pid>/status`.
fn footprint(status: &str) -> Option<u64> {
    let kb = |key: &str| status.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok());
    Some((kb("RssAnon:")? + kb("VmSwap:").unwrap_or(0)) * 1024)
}

/// `utime + stime` from `/proc/<pid>/stat` (fields 14 and 15; the name may hold spaces).
fn busy(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

/// Memory in at most four characters: `640M`, `1.2G`, `12G` (1024s).
/// shortcut: always 1024s, not Settings' data-size pick; read `mp_ui::time::region` when a
/// second app shows sizes.
pub fn size(bytes: u64) -> String {
    let m = bytes as f32 / (1024.0 * 1024.0);
    if m < 999.5 {
        format!("{}M", m.round())
    } else if m < 9.95 * 1024.0 {
        format!("{:.1}G", m / 1024.0)
    } else {
        format!("{}G", (m / 1024.0).round().min(999.0))
    }
}

/// A share of all cores: `0%` to `100%`.
pub fn percent(share: f32) -> String {
    format!("{}%", (share * 100.0).round().clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_proc_lines() {
        assert_eq!(footprint("Name:\tx\nRssAnon:\t  2048 kB\nVmSwap:\t  1024 kB\n"), Some(3 * 1024 * 1024));
        assert_eq!(footprint("RssAnon:\t 10 kB\n"), Some(10 * 1024));
        assert_eq!(busy("42 (mp browser) S 1 2 3 4 5 6 7 8 9 10 70 30 0 0"), Some(100));
        assert_eq!(kind(b"/x/mp-browser\0--type=renderer\0--renderer-client-id=7\0"), (Some("renderer".into()), Some(7)));
    }

    #[test]
    fn numbers_stay_four_letters() {
        for b in [0, 999 * 1024 * 1024, 1000 * 1024 * 1024, 9_999 * 1024 * 1024, 900_000 * 1024 * 1024] {
            assert!(size(b).len() <= 4, "{}", size(b));
        }
        assert_eq!(size(640 * 1024 * 1024), "640M");
        assert_eq!(size(1229 * 1024 * 1024), "1.2G");
        assert_eq!(percent(1.2), "100%");
    }
}
