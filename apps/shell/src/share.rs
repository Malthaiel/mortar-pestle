//! Screen sharing (Screen Sharing plan step 1, Malthaiel's picks 2026-11-22): the strip
//! is the desktop's screen-share helper, `mp` to xdg-desktop-portal (`mp.portal` in its
//! system folder, `ScreenCast=mp` in dots' `niri-portals.conf`; the GNOME one would have
//! brought 63 packages). An app (Discord) asks the portal, the portal asks here, and the
//! share card shows on every screen (`capture::Card::Share`): that screen, or a window
//! picked with niri's own picker. niri then casts it itself (`org.gnome.Mutter.ScreenCast`,
//! a picture only when something changed) and the app is handed niri's PipeWire stream.
//! Nothing is remembered: the card shows on every share (his pick). One bus connection
//! on its own thread, as `notices.rs`; the rules are the portal's own,
//! `/usr/share/dbus-1/interfaces/org.freedesktop.impl.portal.{ScreenCast,Session,Request}.xml`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::thread;

use iced::Subscription;
use iced::futures::StreamExt;
use iced::futures::channel::{mpsc, oneshot};
use zbus::fdo::RequestNameFlags;
use zbus::message::Type;
use zbus::object_server::{ObjectServer, SignalEmitter};
use zbus::{Connection, MatchRule, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

const NAME: &str = "org.freedesktop.impl.portal.desktop.mp";
const PATH: &str = "/org/freedesktop/portal/desktop";
/// The portal's source kinds, a screen and a window, both of which niri casts.
const SCREEN: u32 = 1;
const WINDOW: u32 = 2;
/// The portal's pointer modes: left out, drawn into the picture, sent beside it. niri
/// does all three (its own 0, 1, 2).
const HIDDEN: u32 = 1;
const EMBEDDED: u32 = 2;
const METADATA: u32 = 4;

type Results = HashMap<String, OwnedVariant>;

/// What the card picked: a screen by niri's name, a window (niri's picker comes next),
/// or nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    Screen(String),
    Window,
    Cancel,
}

/// The share waiting on the card, and what its app takes (`SCREEN`, `WINDOW`).
static WAITING: Mutex<Option<oneshot::Sender<Pick>>> = Mutex::new(None);
static KINDS: AtomicU32 = AtomicU32::new(SCREEN);
static WAKE: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);

/// Wakes the shell when a share starts or stops waiting on the card (`waiting`).
pub fn events() -> Subscription<()> {
    Subscription::run(|| {
        let (tx, rx) = mpsc::channel(1);
        *WAKE.lock().unwrap() = Some(tx);
        thread::spawn(|| {
            if let Err(e) = zbus::block_on(run()) {
                eprintln!("mp-shell: share: {e}");
            }
        });
        rx
    })
}

/// A share waits on the card.
pub fn waiting() -> bool {
    WAITING.lock().unwrap().is_some()
}

/// The waiting app takes a window too (else the card's window tile is greyed).
pub fn windows() -> bool {
    KINDS.load(Relaxed) & WINDOW != 0
}

/// The card's answer to the waiting share.
pub fn answer(pick: Pick) {
    if let Some(tx) = WAITING.lock().unwrap().take() {
        let _ = tx.send(pick);
    }
    wake();
}

fn wake() {
    if let Some(tx) = WAKE.lock().unwrap().as_mut() {
        let _ = tx.try_send(());
    }
}

async fn run() -> zbus::Result<()> {
    let conn = zbus::connection::Builder::session().serve_at(PATH, Cast).build().await?;
    // A strip started again takes the name from the one before, as the notices do.
    conn.request_name_with_flags(NAME, RequestNameFlags::REPLACE_EXISTING).await?;
    std::future::pending::<()>().await;
    Ok(())
}

struct Cast;

#[zbus::interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl Cast {
    /// A session for the app: an object of its own, which hears the app's end.
    async fn create_session(&self, _handle: OwnedObjectPath, session_handle: OwnedObjectPath, _app_id: String, _options: Results, #[zbus(object_server)] server: &ObjectServer) -> (u32, Results) {
        let session = Session { path: session_handle.clone(), kinds: AtomicU32::new(SCREEN), pointer: AtomicU32::new(HIDDEN), niri: Mutex::new(None) };
        let made = matches!(server.at(&session_handle, session).await, Ok(None));
        (if made { 0 } else { 2 }, Results::new())
    }

    /// What the app takes (a screen, a window) and how the pointer shows.
    async fn select_sources(&self, _handle: OwnedObjectPath, session_handle: OwnedObjectPath, _app_id: String, options: Results, #[zbus(object_server)] server: &ObjectServer) -> (u32, Results) {
        let Ok(session) = server.interface::<_, Session>(&session_handle).await else { return (2, Results::new()) };
        let s = session.get().await;
        s.kinds.store(number(&options, "types").unwrap_or(SCREEN), Relaxed);
        s.pointer.store(number(&options, "cursor_mode").unwrap_or(HIDDEN), Relaxed);
        (0, Results::new())
    }

    /// The share: the card, then niri's cast of what it picked. Cancelled (Esc, a click
    /// off the card, niri's picker left, the portal's Close) answers 1.
    #[allow(clippy::too_many_arguments)]
    async fn start(&self, handle: OwnedObjectPath, session_handle: OwnedObjectPath, _app_id: String, _parent_window: String, _options: Results, #[zbus(connection)] conn: &Connection, #[zbus(object_server)] server: &ObjectServer) -> (u32, Results) {
        let Ok(session) = server.interface::<_, Session>(&session_handle).await else { return (2, Results::new()) };
        let (kinds, pointer) = {
            let s = session.get().await;
            (s.kinds.load(Relaxed), s.pointer.load(Relaxed))
        };
        let (tx, rx) = oneshot::channel();
        KINDS.store(kinds, Relaxed);
        // One card at a time: a share still waiting on it (another app's) is cancelled.
        let before = WAITING.lock().unwrap().replace(tx);
        if let Some(before) = before {
            let _ = before.send(Pick::Cancel);
        }
        let request = matches!(server.at(&handle, Request).await, Ok(None));
        wake();
        let pick = rx.await.unwrap_or(Pick::Cancel);
        if request {
            let _ = server.remove::<Request, _>(&handle).await;
        }
        let target = match pick {
            Pick::Screen(name) => Target::Screen(name),
            Pick::Window => match window().await {
                Some(id) => Target::Window(id),
                None => return (1, Results::new()),
            },
            Pick::Cancel => return (1, Results::new()),
        };
        match cast(conn, &target, pointer).await {
            Ok(running) => {
                let reply = reply(&running, &target);
                session.get().await.niri.lock().unwrap().replace(running.session.clone());
                watch(conn.clone(), running.session, session_handle);
                (0, reply)
            }
            Err(e) => {
                eprintln!("mp-shell: share: niri's cast: {e}");
                (2, Results::new())
            }
        }
    }

    #[zbus(property)]
    fn available_source_types(&self) -> u32 {
        SCREEN | WINDOW
    }

    #[zbus(property)]
    fn available_cursor_modes(&self) -> u32 {
        HIDDEN | EMBEDDED | METADATA
    }

    /// 4: no saved choices are handed back (`persist_mode` 0), so the card shows every time.
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }
}

/// The portal's hold on a share waiting on the card: its Close (the app gave up)
/// cancels the share.
struct Request;

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self) {
        answer(Pick::Cancel);
    }
}

/// An app's share session: what it takes, how the pointer shows, and niri's cast once
/// it runs.
struct Session {
    path: OwnedObjectPath,
    kinds: AtomicU32,
    pointer: AtomicU32,
    niri: Mutex<Option<OwnedObjectPath>>,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl Session {
    /// The app is done: niri's cast stops (it would run on with no one watching) and the
    /// session goes (as niri's own session removes itself).
    async fn close(&self, #[zbus(connection)] conn: &Connection, #[zbus(object_server)] server: &ObjectServer) {
        let niri = self.niri.lock().unwrap().take();
        if let Some(niri) = niri {
            stop(conn, niri).await;
        }
        let _ = server.remove::<Session, _>(&self.path).await;
    }

    #[zbus(signal)]
    async fn closed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

/// niri's cast, under GNOME's names (niri serves them itself).
const NIRI: &str = "org.gnome.Mutter.ScreenCast";
const NIRI_SESSION: &str = "org.gnome.Mutter.ScreenCast.Session";
const NIRI_STREAM: &str = "org.gnome.Mutter.ScreenCast.Stream";

/// The first signal `member` niri sends from `path` on `interface`, once listened for.
async fn niri_signal(conn: &Connection, path: &str, interface: &'static str, member: &'static str) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(NIRI).path(path.to_string()).interface(interface).member(member).build()?;
    MessageStream::for_match_rule(rule, conn, None).await
}

enum Target {
    Screen(String),
    Window(u64),
}

/// niri's cast running: its session (stopped when the share ends), its PipeWire node,
/// and a screen's place and size (niri's own numbers, read from the stream).
struct Running {
    session: OwnedObjectPath,
    node: u32,
    place: Option<((i32, i32), (i32, i32))>,
}

/// niri casts `target`: a session, its stream, started, its node once niri has made it.
/// A cast that fails part way is stopped, so niri keeps no session for it.
async fn cast(conn: &Connection, target: &Target, pointer: u32) -> zbus::Result<Running> {
    let reply = conn.call_method(Some(NIRI), "/org/gnome/Mutter/ScreenCast", Some(NIRI), "CreateSession", &(HashMap::<&str, Variant<'_>>::new(),)).await?;
    let path: OwnedObjectPath = reply.body().deserialize()?;
    let running = async {
        // The portal's pointer bit as niri's number.
        let mode = || Variant::from(match pointer {
            EMBEDDED => 1u32,
            METADATA => 2,
            _ => 0,
        });
        let reply = match target {
            Target::Screen(name) => conn.call_method(Some(NIRI), path.as_str(), Some(NIRI_SESSION), "RecordMonitor", &(name.as_str(), HashMap::from([("cursor-mode", mode())]))).await?,
            Target::Window(id) => conn.call_method(Some(NIRI), path.as_str(), Some(NIRI_SESSION), "RecordWindow", &(HashMap::from([("window-id", Variant::from(*id)), ("cursor-mode", mode())]),)).await?,
        };
        let stream: OwnedObjectPath = reply.body().deserialize()?;
        let mut added = niri_signal(conn, stream.as_str(), NIRI_STREAM, "PipeWireStreamAdded").await?;
        conn.call_method(Some(NIRI), path.as_str(), Some(NIRI_SESSION), "Start", &()).await?;
        let node: u32 = added.next().await.ok_or_else(|| zbus::Error::Failure("niri made no stream".into()))??.body().deserialize()?;
        // A screen's place and size, read from niri's stream (none for a window).
        let place = match target {
            Target::Screen(_) => conn
                .call_method(Some(NIRI), stream.as_str(), Some("org.freedesktop.DBus.Properties"), "Get", &(NIRI_STREAM, "Parameters"))
                .await
                .ok()
                .and_then(|reply| reply.body().deserialize::<OwnedVariant>().ok())
                .and_then(|v| HashMap::<String, OwnedVariant>::try_from(v).ok())
                .and_then(|p| Some((pair(&p, "position")?, pair(&p, "size")?))),
            Target::Window(_) => None,
        };
        Ok(Running { session: path.clone(), node, place })
    }
    .await;
    if running.is_err() {
        stop(conn, path).await;
    }
    running
}

/// niri's own picker, off the bus thread (it waits for the click).
async fn window() -> Option<u64> {
    let (tx, rx) = oneshot::channel();
    thread::spawn(move || {
        let _ = tx.send(mp_ui::niri::pick_window());
    });
    rx.await.ok().flatten()
}

async fn stop(conn: &Connection, niri: OwnedObjectPath) {
    if let Err(e) = conn.call_method(Some(NIRI), niri.as_str(), Some(NIRI_SESSION), "Stop", &()).await {
        eprintln!("mp-shell: share: stopping niri's cast: {e}");
    }
}

/// niri's cast ending by itself (its window closed, its screen unplugged) ends the app's
/// session, with the Closed the portal's rules ask for; one the app closed first is gone
/// already, so nothing is sent.
fn watch(conn: Connection, niri: OwnedObjectPath, ours: OwnedObjectPath) {
    thread::spawn(move || {
        let watched = zbus::block_on(async {
            let mut closed = niri_signal(&conn, niri.as_str(), NIRI_SESSION, "Closed").await?;
            closed.next().await;
            if conn.object_server().remove::<Session, _>(&ours).await? {
                Session::closed(&SignalEmitter::new(&conn, ours)?).await?;
            }
            zbus::Result::Ok(())
        });
        if let Err(e) = watched {
            eprintln!("mp-shell: share: {e}");
        }
    });
}

/// The app's answer: niri's stream, what it shows, a screen's place and size; nothing
/// kept for next time.
fn reply(running: &Running, target: &Target) -> Results {
    let owned = |v: Variant<'_>| OwnedVariant::try_from(v).expect("no file handles in a number");
    let mut stream = Results::new();
    stream.insert("source_type".into(), OwnedVariant::from(if matches!(target, Target::Screen(_)) { SCREEN } else { WINDOW }));
    if let Some((position, size)) = running.place {
        stream.insert("position".into(), owned(Variant::from(position)));
        stream.insert("size".into(), owned(Variant::from(size)));
    }
    Results::from([("streams".into(), owned(Variant::from(vec![(running.node, stream)]))), ("persist_mode".into(), OwnedVariant::from(0u32))])
}

/// A number the app sent, as `u`.
fn number(options: &Results, key: &str) -> Option<u32> {
    match &**options.get(key)? {
        Variant::U32(n) => Some(*n),
        _ => None,
    }
}

/// Two whole numbers niri sent, as `(ii)`.
fn pair(values: &Results, key: &str) -> Option<(i32, i32)> {
    match &**values.get(key)? {
        Variant::Structure(s) => match s.fields() {
            [Variant::I32(a), Variant::I32(b)] => Some((*a, *b)),
            _ => None,
        },
        _ => None,
    }
}
