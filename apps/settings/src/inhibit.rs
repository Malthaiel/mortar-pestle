//! Holding niri's shortcuts back while a new one is recorded (Keybinds plan step 2): the
//! Wayland `zwp_keyboard_shortcuts_inhibit_v1` on this window's own surface, so Super+Q
//! reaches the recorder instead of closing the window. niri turns it on at once and then
//! passes every key but Super+Esc (`allow-inhibiting=false`, its way out) to the window.
//! It talks on iced's own Wayland link (the surface lives there), through a queue of its
//! own that nothing reads: the inhibitor's on / off news is not needed.

use std::fmt;

use iced::window::Window;
use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1 as Manager;
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1 as Inhibitor;

struct State;

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(State: Manager);
delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ignore Inhibitor);

/// The window's link to niri's inhibitor: made once, on the first recording.
pub struct Link {
    conn: Connection,
    queue: EventQueue<State>,
    manager: Manager,
    seat: WlSeat,
    surface: WlSurface,
}

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Link")
    }
}

impl Link {
    /// From the window's handles (`iced::window::run`); none when niri has no inhibitor
    /// or the window isn't a Wayland one.
    pub fn new(window: &dyn Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else { return None };
        let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else { return None };
        // SAFETY: iced's display stays open while its window does, and this link lives
        // in the program that owns that window.
        let conn = Connection::from_backend(unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) });
        let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let manager: Manager = globals.bind(&qh, 1..=1, ()).ok()?;
        let seat: WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;
        // SAFETY: the pointer is the window's live wl_surface.
        let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) }.ok()?;
        let surface = WlSurface::from_id(&conn, id).ok()?;
        Some(Self { conn, queue, manager, seat, surface })
    }

    /// niri's shortcuts held back until the `Hold` is dropped.
    pub fn hold(&self) -> Option<Hold> {
        let inhibitor = self.manager.inhibit_shortcuts(&self.surface, &self.seat, &self.queue.handle(), ());
        self.conn.flush().ok()?;
        Some(Hold { inhibitor, conn: self.conn.clone() })
    }
}

/// While held, niri passes its shortcuts to this window.
pub struct Hold {
    inhibitor: Inhibitor,
    conn: Connection,
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.inhibitor.destroy();
        let _ = self.conn.flush();
    }
}
