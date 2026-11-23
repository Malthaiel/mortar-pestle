//! The replay on the session bus (move 3.4): `dev.malthaiel.MortarPestle.Replay`, the four calls
//! the strip makes. The strip names every file (its folder and its `Clip from <date>` names), so
//! each call that makes one takes its full path: one place owns the names. zbus on its own thread
//! (its one-thread runtime); the calls are plain, as each is short: a save holds the kept
//! stretch's lock only while it lists the clip (`ring::Clip` keeps its files open), then writes
//! it here, the pictures and sound going on meanwhile.

use crate::enc::Params;
use crate::now_us;
use crate::record::{Kept, Recording};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak, mpsc};
use zbus::fdo;

const NAME: &str = "dev.malthaiel.MortarPestle.Replay";
const PATH: &str = "/dev/malthaiel/MortarPestle/Replay";

/// What the calls reach.
pub struct Replay {
    /// Weak: the picture loop owns the kept stretch, so it is dropped (and its folder wiped) when
    /// the program ends, whatever the bus thread holds.
    pub kept: Weak<Mutex<Kept>>,
    /// The streams' settings: pictures, then sound when it is on.
    pub streams: Arc<[Params]>,
    /// Asks the picture loop for a keyframe at once (a recording starts or goes on from it).
    pub key: Arc<AtomicBool>,
}

fn failed(e: impl Into<String>) -> fdo::Error {
    fdo::Error::Failed(e.into())
}

impl Replay {
    fn kept(&self) -> fdo::Result<Arc<Mutex<Kept>>> {
        self.kept.upgrade().ok_or_else(|| failed("the replay is ending"))
    }
}

#[zbus::interface(name = "dev.malthaiel.MortarPestle.Replay")]
impl Replay {
    /// Writes the kept stretch, up to now, into the mp4 file `path`.
    fn save(&self, path: String) -> fdo::Result<()> {
        let now = now_us();
        let clip = self.kept()?.lock().unwrap().ring.clip(now).ok_or_else(|| failed("nothing kept yet"))?;
        eprintln!("mp-replay: {}", crate::save::clip(&clip, &self.streams, Path::new(&path), now).map_err(failed)?);
        Ok(())
    }

    /// Starts recording into the mp4 file `path`, from a keyframe made now.
    fn record(&self, path: String) -> fdo::Result<()> {
        let kept = self.kept()?;
        if kept.lock().unwrap().rec.is_some() {
            return Err(failed("already recording"));
        }
        let rec = Recording::new(PathBuf::from(path), &self.streams).map_err(failed)?;
        kept.lock().unwrap().rec = Some(rec);
        self.key.store(true, Relaxed);
        Ok(())
    }

    /// Pauses the recording (`on`) or goes on with it.
    fn pause(&self, on: bool) -> fdo::Result<()> {
        let kept = self.kept()?;
        let mut kept = kept.lock().unwrap();
        let rec = kept.rec.as_mut().ok_or_else(|| failed("not recording"))?;
        if rec.pause(on, now_us()) {
            self.key.store(true, Relaxed);
        }
        Ok(())
    }

    /// Ends the recording: its file's path.
    fn stop_record(&self) -> fdo::Result<String> {
        let rec = self.kept()?.lock().unwrap().rec.take().ok_or_else(|| failed("not recording"))?;
        rec.stop(now_us()).map(|p| p.to_string_lossy().into_owned()).map_err(failed)
    }
}

/// The bus name, held for the program's life; the calls are answered once `serve` hands over
/// what they reach.
pub struct Bus(mpsc::Sender<Replay>);

/// Takes the replay's name first, so a second copy ends before it wipes the first's kept
/// stretch. zbus asks "take it, and let it be taken" by default (a second start stole the name:
/// mp-files 2026-11-03), so neither. Err when another copy holds it; no session bus at all: the
/// replay runs without calls.
pub fn start() -> Result<Bus, String> {
    let (said, heard) = mpsc::channel();
    let (give, given) = mpsc::channel::<Replay>();
    std::thread::Builder::new()
        .name("bus".into())
        .spawn(move || {
            zbus::block_on(async move {
                let built = zbus::connection::Builder::session().allow_name_replacements(false).replace_existing_names(false).name(NAME).build().await;
                let conn = match built {
                    Ok(c) => c,
                    Err(e) => return drop(said.send(Some(e))),
                };
                let _ = said.send(None);
                let Ok(replay) = given.recv() else { return };
                if let Err(e) = conn.object_server().at(PATH, replay).await {
                    eprintln!("mp-replay: session bus: {e}");
                }
                std::future::pending::<()>().await;
            });
        })
        .map_err(|e| format!("bus thread: {e}"))?;
    match heard.recv() {
        Ok(Some(zbus::Error::NameTaken)) => Err(format!("another mp-replay holds {NAME}")),
        Ok(Some(e)) => {
            eprintln!("mp-replay: session bus: {e}");
            Ok(Bus(give))
        }
        _ => Ok(Bus(give)),
    }
}

impl Bus {
    pub fn serve(self, replay: Replay) {
        let _ = self.0.send(replay);
    }
}
