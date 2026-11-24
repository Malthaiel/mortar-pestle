//! The screen, read two ways (Replay Engine plan, step 2, move 1.2). gpu-screen-recorder's
//! capped helper `gsr-kms-server` (protocol 6) hands over the screen's and the pointer's
//! buffers; our own unprivileged DRM reads say when to ask it (a plane's `FB_ID` changed),
//! where the pointer is (its plane's `CRTC_X` / `CRTC_Y`: the helper's own numbers, measured
//! 2026-11-11) and when the screen refreshes.

use drm::Device as _;
use drm::control::{self, Device as _, plane, property};
use std::fs::{self, File};
use std::io::{self, IoSliceMut};
use std::mem::{offset_of, size_of};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The helper's wire, protocol 6 (`kms/kms_shared.h` at gpu-screen-recorder `6da8168`,
/// read 2026-11-11). Mirrored, never copied (it is GPL-3); the asserts are that header's
/// sizes and places, printed by a C file including it.
const VERSION: u32 = 6;
const REPLACE_CONNECTION: i32 = 0;
const GET_KMS: i32 = 1;
const MAX_ITEMS: usize = 8;
const MAX_FDS: usize = MAX_ITEMS * 4;
/// The helper's plane types (not DRM's: there primary is 1 and cursor 2).
const HELPER_PRIMARY: i32 = 0;
const HELPER_CURSOR: i32 = 1;

#[repr(C)]
struct Request {
    version: u32,
    kind: i32,
    new_connection_fd: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DmaBuf {
    fd: i32,
    pitch: u32,
    offset: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Item {
    bufs: [DmaBuf; 4],
    num_bufs: i32,
    width: u32,
    height: u32,
    format: u32,
    modifier: u64,
    connector_id: u32,
    plane_type: i32,
    has_hdr: u8,
    _pad: [u8; 3],
    rotation: i32,
    src: [i32; 4],
    dst_x: i32,
    dst_y: i32,
    dst_w: i32,
    dst_h: i32,
    zpos: i32,
    hdr: [u8; 32],
}

#[repr(C)]
struct Response {
    version: u32,
    result: i32,
    err_msg: [u8; 128],
    items: [Item; MAX_ITEMS],
    num_items: i32,
}

const _: () = assert!(size_of::<Request>() == 12 && size_of::<Item>() == 160 && size_of::<Response>() == 1424);
const _: () = assert!(offset_of!(Response, items) == 136 && offset_of!(Response, num_items) == 1416);
const _: () = assert!(offset_of!(Item, num_bufs) == 48 && offset_of!(Item, modifier) == 64 && offset_of!(Item, plane_type) == 76);
const _: () = assert!(offset_of!(Item, dst_x) == 104 && offset_of!(Item, hdr) == 124);

/// One plane's buffer as the helper hands it: one dma-buf (we own the fd) and how to read it.
pub struct Plane {
    pub fd: OwnedFd,
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub modifier: u64,
    pub pitch: u32,
    pub offset: u32,
}

/// What one ask of the helper gave for our screen. The helper returns every lit plane of
/// every screen; the other screens' fds are shut here.
pub struct Grab {
    pub screen: Option<Plane>,
    pub pointer: Option<Plane>,
    /// Overlay planes on our screen: not in the picture (none seen yet, even under a
    /// full-screen video, 2026-11-11).
    pub overlays: usize,
    /// The format of our screen's plane when it came in several buffers (a video's own YUV
    /// picture shown straight): one the colour pass cannot read, its fds shut here.
    pub unread: Option<u32>,
}

/// `gsr-kms-server`, running as our child. It is the client: it connects to a socket we
/// listen on, then takes one end of a private socket pair (as gpu-screen-recorder does), so a
/// helper that dies reads as the end of the stream.
pub struct Helper {
    child: Child,
    sock: UnixStream,
}

impl Helper {
    pub fn start(card: &Path) -> Result<Helper, String> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
        let path = PathBuf::from(dir).join(format!("mp-replay-kms-{}.sock", std::process::id()));
        let _ = fs::remove_file(&path);
        let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let child = Command::new("/usr/bin/gsr-kms-server").arg(&path).arg(card).stdin(Stdio::null()).spawn().map_err(|e| format!("gsr-kms-server: {e}"))?;
        let (ours, theirs) = UnixStream::pair().map_err(|e| e.to_string())?;
        // From here a failure drops `helper`, which ends the child.
        let mut helper = Helper { child, sock: ours };
        // The listener stays until the answer: the helper counts itself connected only when
        // a second connect() 30 ms after the first says "already connected"; with the file
        // gone it reads "no such file" and keeps retrying (kms_server.c:565-579).
        let replaced = (|| {
            let started = Instant::now();
            let first = loop {
                match listener.accept() {
                    Ok((s, _)) => break s,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(e.to_string()),
                }
                if let Ok(Some(status)) = helper.child.try_wait() {
                    return Err(format!("gsr-kms-server ended at start ({status})"));
                }
                if started.elapsed() > Duration::from_secs(5) {
                    return Err("gsr-kms-server never connected".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            };
            first.set_nonblocking(false).map_err(|e| e.to_string())?;
            send(&first, REPLACE_CONNECTION, Some(theirs.as_fd())).map_err(|e| format!("gsr-kms-server: {e}"))?;
            drop(theirs);
            helper.receive().map(drop)
        })();
        drop(listener);
        let _ = fs::remove_file(&path);
        replaced.map(|()| helper)
    }

    /// Asks for the planes now on the screens and keeps connector `connector`'s.
    pub fn grab(&mut self, connector: u32) -> Result<Grab, String> {
        send(&self.sock, GET_KMS, None).map_err(|e| format!("gsr-kms-server: {e}"))?;
        let (items, fds) = self.receive()?;
        let mut fds = fds.into_iter();
        let mut grab = Grab { screen: None, pointer: None, overlays: 0, unread: None };
        for item in items {
            // Each item's fds come in order; take them all so every one is shut or kept.
            let mine: Vec<OwnedFd> = fds.by_ref().take(item.num_bufs.clamp(0, 4) as usize).collect();
            if item.connector_id != connector {
                continue;
            }
            if item.plane_type != HELPER_PRIMARY && item.plane_type != HELPER_CURSOR {
                grab.overlays += 1;
                continue;
            }
            let Ok([fd]) = <[OwnedFd; 1]>::try_from(mine) else {
                grab.unread = Some(item.format);
                continue;
            };
            let b = item.bufs[0];
            let plane = Plane { fd, width: item.width, height: item.height, format: item.format, modifier: item.modifier, pitch: b.pitch, offset: b.offset };
            if item.plane_type == HELPER_PRIMARY { grab.screen = Some(plane) } else { grab.pointer = Some(plane) }
        }
        Ok(grab)
    }

    /// One answer: its items and every fd that came with it (ours to shut).
    fn receive(&mut self) -> Result<(Vec<Item>, Vec<OwnedFd>), String> {
        let mut wait = libc::pollfd { fd: self.sock.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd for one second.
        if unsafe { libc::poll(&mut wait, 1, 1000) } != 1 {
            return Err(match self.child.try_wait() {
                Ok(Some(status)) => format!("gsr-kms-server ended ({status})"),
                _ => "gsr-kms-server did not answer in 1 s".into(),
            });
        }
        let mut answer = std::mem::MaybeUninit::<Response>::zeroed();
        // SAFETY: the buffer is exactly one Response, zeroed (every field is plain numbers).
        let bytes = unsafe { std::slice::from_raw_parts_mut(answer.as_mut_ptr().cast::<u8>(), size_of::<Response>()) };
        let mut iov = [IoSliceMut::new(bytes)];
        // SAFETY: CMSG_SPACE is a size computation.
        let space = unsafe { libc::CMSG_SPACE((MAX_FDS * size_of::<i32>()) as u32) } as usize;
        let mut control = vec![0u64; space.div_ceil(8)];
        // SAFETY: an all-zero msghdr is valid; its pointers are set below.
        let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
        msg.msg_iov = iov.as_mut_ptr().cast();
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr().cast();
        msg.msg_controllen = space;
        // SAFETY: msg points at live buffers of the sizes given.
        let got = unsafe { libc::recvmsg(self.sock.as_raw_fd(), &mut msg, libc::MSG_WAITALL | libc::MSG_CMSG_CLOEXEC) };
        let mut fds = Vec::new();
        // SAFETY: walking the control buffer recvmsg just filled, by the kernel's own macros;
        // each fd in an SCM_RIGHTS message is new and ours.
        unsafe {
            let mut c = libc::CMSG_FIRSTHDR(&msg);
            while !c.is_null() {
                if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                    let n = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / size_of::<i32>();
                    let data = libc::CMSG_DATA(c).cast::<i32>();
                    fds.extend((0..n).map(|i| OwnedFd::from_raw_fd(data.add(i).read_unaligned())));
                }
                c = libc::CMSG_NXTHDR(&msg, c);
            }
        }
        if got != size_of::<Response>() as isize {
            return Err(if got == 0 { "gsr-kms-server closed the connection".into() } else { format!("gsr-kms-server: answer of {got} bytes") });
        }
        // SAFETY: recvmsg filled all of it.
        let answer = unsafe { answer.assume_init() };
        if answer.version != VERSION || answer.result != 0 {
            let end = answer.err_msg.iter().position(|&b| b == 0).unwrap_or(answer.err_msg.len());
            return Err(format!("gsr-kms-server: version {} result {}: {}", answer.version, answer.result, String::from_utf8_lossy(&answer.err_msg[..end])));
        }
        let n = (answer.num_items.max(0) as usize).min(MAX_ITEMS);
        Ok((answer.items[..n].to_vec(), fds))
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn send(sock: &UnixStream, kind: i32, pass: Option<BorrowedFd>) -> io::Result<()> {
    let request = Request { version: VERSION, kind, new_connection_fd: pass.map_or(0, |f| f.as_raw_fd()) };
    let mut iov = libc::iovec { iov_base: (&raw const request).cast_mut().cast(), iov_len: size_of::<Request>() };
    // SAFETY: CMSG_SPACE is a size computation.
    let space = unsafe { libc::CMSG_SPACE(size_of::<i32>() as u32) } as usize;
    let mut control = [0u64; 4];
    // SAFETY: an all-zero msghdr is valid; its pointers are set below.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    if let Some(fd) = pass {
        msg.msg_control = control.as_mut_ptr().cast();
        msg.msg_controllen = space;
        // SAFETY: the control buffer holds one SCM_RIGHTS message with one fd (space <= 32 bytes).
        unsafe {
            let c = libc::CMSG_FIRSTHDR(&msg);
            (*c).cmsg_level = libc::SOL_SOCKET;
            (*c).cmsg_type = libc::SCM_RIGHTS;
            (*c).cmsg_len = libc::CMSG_LEN(size_of::<i32>() as u32) as usize;
            libc::CMSG_DATA(c).cast::<i32>().write_unaligned(fd.as_raw_fd());
        }
    }
    // SAFETY: msg points at live buffers of the sizes given.
    let sent = unsafe { libc::sendmsg(sock.as_raw_fd(), &msg, libc::MSG_NOSIGNAL) };
    if sent == size_of::<Request>() as isize { Ok(()) } else { Err(io::Error::last_os_error()) }
}

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl drm::Device for Card {}
impl control::Device for Card {}

/// Where the pointer is drawn: its plane's buffer (0 = not on this screen) and corner.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    pub fb: u64,
    pub x: i32,
    pub y: i32,
}

/// One screen, as niri names it (`DP-1`), read through its card without privileges.
pub struct Screen {
    card: Card,
    pub path: PathBuf,
    pub connector: u32,
    /// The CRTC's place in the card's list: which refresh to wait for.
    pipe: u32,
    primary: plane::Handle,
    cursor: plane::Handle,
    cursor_x: property::Handle,
    cursor_y: property::Handle,
    cursor_fb: property::Handle,
}

impl Screen {
    /// Finds screen `name` on whichever card drives it.
    pub fn open(name: &str) -> Result<Screen, String> {
        let mut cards: Vec<PathBuf> = fs::read_dir("/dev/dri").map_err(|e| format!("/dev/dri: {e}"))?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("card"))).collect();
        cards.sort();
        for path in cards {
            if let Some(screen) = Screen::on(&path, name).map_err(|e| format!("{}: {e}", path.display()))? {
                return Ok(screen);
            }
        }
        Err(format!("no lit screen named {name}"))
    }

    fn on(path: &Path, name: &str) -> io::Result<Option<Screen>> {
        let card = Card(File::open(path)?);
        card.set_client_capability(drm::ClientCapability::UniversalPlanes, true)?;
        card.set_client_capability(drm::ClientCapability::Atomic, true)?;
        let res = card.resource_handles()?;
        for &c in res.connectors() {
            let info = card.get_connector(c, false)?;
            if format!("{}-{}", info.interface().as_str(), info.interface_id()) != name {
                continue;
            }
            let Some(crtc) = info.current_encoder().map(|e| card.get_encoder(e)).transpose()?.and_then(|e| e.crtc()) else { return Ok(None) };
            let pipe = res.crtcs().iter().position(|&h| h == crtc).unwrap_or(0) as u32;
            // A screen's own planes are the ones only its CRTC can use: a plane's current
            // CRTC reads 0 while the pointer is on another screen.
            let (mut primary, mut cursor) = (None, None);
            for p in card.plane_handles()? {
                if res.filter_crtcs(card.get_plane(p)?.possible_crtcs()) != [crtc] {
                    continue;
                }
                match prop(&card, p, "type")?.map(|(_, v)| v) {
                    Some(1) => primary = Some(p),
                    Some(2) => cursor = Some(p),
                    _ => {}
                }
            }
            let (Some(primary), Some(cursor)) = (primary, cursor) else { return Err(io::Error::other(format!("{name}: no primary or cursor plane"))) };
            let id = |n: &str| prop(&card, cursor, n)?.map(|(h, _)| h).ok_or_else(|| io::Error::other(format!("cursor plane has no {n}")));
            let (cursor_x, cursor_y, cursor_fb) = (id("CRTC_X")?, id("CRTC_Y")?, id("FB_ID")?);
            return Ok(Some(Screen { connector: c.into(), pipe, primary, cursor, cursor_x, cursor_y, cursor_fb, path: path.to_owned(), card }));
        }
        Ok(None)
    }

    pub fn describe(&self) -> String {
        format!("{} connector {} pipe {} planes {} + {}", self.path.display(), self.connector, self.pipe, u32::from(self.primary), u32::from(self.cursor))
    }

    /// The buffer the screen shows now (0 = none).
    pub fn screen_fb(&self) -> u32 {
        self.card.get_plane(self.primary).ok().and_then(|p| p.framebuffer()).map_or(0, u32::from)
    }

    pub fn pointer(&self) -> Pointer {
        let mut at = Pointer { fb: 0, x: 0, y: 0 };
        if let Ok(set) = self.card.get_properties(self.cursor) {
            let (ids, values) = set.as_props_and_values();
            for (&id, &v) in ids.iter().zip(values) {
                // CRTC_X / CRTC_Y are signed: the pointer can stand past the left or top edge.
                if id == self.cursor_x {
                    at.x = v as i32
                } else if id == self.cursor_y {
                    at.y = v as i32
                } else if id == self.cursor_fb {
                    at.fb = v
                }
            }
        }
        at
    }

    /// Waits for the screen's next refresh, so a buffer is read right after its flip.
    pub fn wait_refresh(&self) {
        let _ = self.card.wait_vblank(drm::VblankWaitTarget::Relative(1), drm::VblankWaitFlags::empty(), self.pipe, 0);
    }
}

/// Property `name` of DRM object `obj`: its id and value now.
fn prop<T: control::ResourceHandle>(card: &Card, obj: T, name: &str) -> io::Result<Option<(property::Handle, u64)>> {
    let set = card.get_properties(obj)?;
    let (ids, values) = set.as_props_and_values();
    for (&id, &v) in ids.iter().zip(values) {
        if card.get_property(id)?.name().to_bytes() == name.as_bytes() {
            return Ok(Some((id, v)));
        }
    }
    Ok(None)
}
