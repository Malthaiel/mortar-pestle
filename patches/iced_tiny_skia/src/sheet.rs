//! M&P (Fast Panel Motion, his pick 2026-11-26): sheets. What
//! `Renderer::with_sheet` draws goes onto a picture of its own, which niri shows
//! above the window as a Wayland subsurface: placed, cut (the `wp_viewport`
//! source) and stretched (its destination) by niri, so a panel that slides or
//! wobbles is painted again only where what it holds changes, never because it
//! moved. `Renderer::fill_sheet` is one dot of a colour niri stretches over an
//! area (a panel's solid middle). Measured before, on the 3440 x 1440 screen: a
//! full-size panel painted again and bent every frame cost 13-28 ms a frame.
//! niri cannot fade a surface (`wp_alpha_modifier_v1`, niri issue #619, open
//! 2026-11-26), so a sheet shows whole or not at all.
//!
//! The sheets speak to niri on the window's own connection, as softbuffer does
//! (a foreign display), from a queue of their own. A subsurface is synchronized:
//! what a sheet is sent waits for the window's next commit, so every sheet moves
//! in the same frame as the window's own picture. The pointer goes through them
//! (an empty input region) to the window, which lays the parts out as before.

use crate::core::{Color, Point, Rectangle, Size};
use crate::graphics::compositor;
use crate::graphics::damage;
use crate::{Layer, Renderer, engine};

use raw_window_handle as rwh;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::num::NonZeroU32;
use std::ptr::NonNull;
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;
use wayland_client::protocol::wl_subsurface::WlSubsurface;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;

/// The biggest picture a sheet takes, either way.
const MOST: u32 = 16_384;

/// A sheet asked for this frame; they lie in the order asked, the first lowest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ask {
    pub id: u32,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A picture of `bounds` (the window's dots) holding the layers drawn
    /// inside; `place` shows its part `from` (whole dots inside `bounds`) at
    /// `to` (whole dots), stretched to fit, or keeps it painted but unseen.
    Painted {
        bounds: Rectangle,
        place: Option<(Rectangle, Rectangle)>,
    },
    /// One dot of `colour` stretched over `to` (whole dots).
    Colour { to: Rectangle, colour: Color },
}

/// The connection every window's sheets share.
pub struct Link {
    context: softbuffer::Context<Handle>,
    compositor: WlCompositor,
    subcompositor: WlSubcompositor,
    viewporter: WpViewporter,
    display: usize,
    qh: QueueHandle<State>,
    queue: EventQueue<State>,
    conn: Connection,
}

impl Link {
    /// On `window`'s connection; None off Wayland or when niri lacks a part.
    pub fn new(window: &dyn compositor::Window) -> Option<Self> {
        let rwh::RawDisplayHandle::Wayland(display) =
            window.display_handle().ok()?.as_raw()
        else {
            return None;
        };

        // SAFETY: the window's own display, open while it is (softbuffer
        // takes it the same way).
        #[allow(unsafe_code)]
        let backend = unsafe {
            Backend::from_foreign_display(display.display.as_ptr().cast())
        };
        let conn = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let display = display.display.as_ptr() as usize;

        Some(Self {
            // Version 4 for `damage_buffer`, which softbuffer uses from it.
            compositor: globals.bind(&qh, 4..=6, ()).ok()?,
            subcompositor: globals.bind(&qh, 1..=1, ()).ok()?,
            viewporter: globals.bind(&qh, 1..=1, ()).ok()?,
            context: softbuffer::Context::new(Handle {
                display,
                surface: 0,
            })
            .ok()?,
            display,
            qh,
            queue,
            conn,
        })
    }
}

/// One window's sheets.
pub struct Sheets {
    /// In the order last asked; those not asked any more after them, put away.
    entries: Vec<Entry>,
    parent: WlSurface,
}

impl Sheets {
    pub fn new(link: &Link, window: &dyn compositor::Window) -> Option<Self> {
        let rwh::RawWindowHandle::Wayland(handle) =
            window.window_handle().ok()?.as_raw()
        else {
            return None;
        };

        // SAFETY: the window's own surface, alive while the window is
        // (softbuffer takes it the same way).
        #[allow(unsafe_code)]
        let id = unsafe {
            ObjectId::from_ptr(
                WlSurface::interface(),
                handle.surface.as_ptr().cast(),
            )
        }
        .ok()?;

        Some(Self {
            entries: Vec::new(),
            parent: WlSurface::from_id(&link.conn, id).ok()?,
        })
    }

    /// The window committed with no new picture of its own: the sheets'
    /// changes and the frame callback go, and niri copies nothing (a buffer
    /// handed over with nothing told is copied whole).
    pub fn commit(&self, link: &Link) {
        self.parent.commit();
        let _ = link.conn.flush();
    }

    /// This frame's sheets, before the window's own picture commits them.
    pub fn present(
        &mut self,
        link: &mut Link,
        renderer: &mut Renderer,
        asks: &[Ask],
        scale: f32,
    ) {
        let _ = link.queue.dispatch_pending(&mut State);

        // Each sheet asked for in the order asked, then the rest.
        let mut next = 0;
        let mut restack = false;
        let mut kept = Vec::with_capacity(asks.len());

        for ask in asks {
            let at = match self.entries.iter().position(|e| e.id == ask.id) {
                Some(at) => at,
                None => {
                    let Some(entry) = Entry::new(link, &self.parent, ask.id)
                    else {
                        continue;
                    };
                    self.entries.push(entry);
                    restack = true;
                    self.entries.len() - 1
                }
            };

            if at != next {
                let entry = self.entries.remove(at);
                self.entries.insert(next, entry);
                restack = true;
            }

            next += 1;
            kept.push(ask.kind);
        }

        if restack {
            let mut below = self.parent.clone();

            for entry in &self.entries[..next] {
                entry.subsurface.place_above(&below);
                below = entry.surface.clone();
            }
        }

        for entry in &mut self.entries[next..] {
            entry.hide();
        }

        for (entry, kind) in self.entries.iter_mut().zip(kept) {
            match kind {
                Kind::Painted { bounds, place } => {
                    entry.painted(renderer, bounds, place, scale);
                }
                Kind::Colour { to, colour } => entry.colour(to, colour),
            }
        }
    }
}

/// One sheet: its surface, its place and its picture.
struct Entry {
    id: u32,
    window: Option<softbuffer::Surface<Handle, Handle>>,
    viewport: WpViewport,
    subsurface: WlSubsurface,
    surface: WlSurface,
    picture: Picture,
    shown: bool,
    sent: Option<Place>,
}

/// A sheet's picture: where its dots lie on the window, and what each of its
/// buffers was painted with, newest first (the window's own bookkeeping).
struct Picture {
    area: Area,
    mask: tiny_skia::Mask,
    stack: VecDeque<Vec<Layer>>,
    max_age: u8,
    /// What the back buffer holds when painted but not shown yet.
    back: Option<Vec<Layer>>,
    /// The colour a one-dot sheet shows.
    colour: Option<Color>,
}

/// x, y, width and height in the window's dots.
type Area = (i32, i32, u32, u32);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    source: [i32; 4],
    to: [i32; 4],
}

impl Place {
    /// `from` (the window's dots) inside the picture at `area`, shown at `to`.
    /// Both on whole dots: a source past the picture is an error that ends the
    /// program, and whole numbers survive the protocol's 1/256 steps exactly.
    fn new(from: Rectangle, to: Rectangle, area: Area) -> Option<Self> {
        let (x, y, w, h) = area;
        let edge = |v: f32, origin: i32, most: u32| {
            (v.round() as i64 - i64::from(origin)).clamp(0, i64::from(most))
                as i32
        };
        let (x0, x1) = (edge(from.x, x, w), edge(from.x + from.width, x, w));
        let (y0, y1) = (edge(from.y, y, h), edge(from.y + from.height, y, h));
        let (tx, ty) = (to.x.round(), to.y.round());
        let tw = ((to.x + to.width).round() - tx) as i32;
        let th = ((to.y + to.height).round() - ty) as i32;

        (x1 > x0 && y1 > y0 && tw > 0 && th > 0).then_some(Self {
            source: [x0, y0, x1 - x0, y1 - y0],
            to: [tx as i32, ty as i32, tw, th],
        })
    }
}

impl Entry {
    fn new(link: &Link, parent: &WlSurface, id: u32) -> Option<Self> {
        let surface = link.compositor.create_surface(&link.qh, ());
        let region = link.compositor.create_region(&link.qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();

        let subsurface =
            link.subcompositor
                .get_subsurface(&surface, parent, &link.qh, ());
        let viewport = link.viewporter.get_viewport(&surface, &link.qh, ());
        let window = softbuffer::Surface::new(
            &link.context,
            Handle {
                display: link.display,
                surface: surface.id().as_ptr() as usize,
            },
        )
        .ok();

        Some(Self {
            id,
            window,
            viewport,
            subsurface,
            surface,
            picture: Picture {
                area: (0, 0, 0, 0),
                mask: tiny_skia::Mask::new(1, 1)?,
                stack: VecDeque::new(),
                max_age: 0,
                back: None,
                colour: None,
            },
            shown: false,
            sent: None,
        })
    }

    /// The picture's dots at `area`, new buffers when that changed.
    fn resize(&mut self, area: Area) -> bool {
        if self.picture.area == area {
            return true;
        }

        let (_, _, w, h) = area;
        let (Some(window), Some(width), Some(height), Some(mask)) = (
            &mut self.window,
            NonZeroU32::new(w),
            NonZeroU32::new(h),
            tiny_skia::Mask::new(w, h),
        ) else {
            return false;
        };

        if window.resize(width, height).is_err() {
            return false;
        }

        self.picture = Picture {
            area,
            mask,
            stack: VecDeque::new(),
            max_age: 0,
            back: None,
            colour: None,
        };
        true
    }

    fn painted(
        &mut self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        place: Option<(Rectangle, Rectangle)>,
        scale: f32,
    ) {
        let Some(area) = whole(bounds * scale) else {
            return self.hide();
        };

        if !self.resize(area) {
            return self.hide();
        }

        let layers: Vec<Layer> = renderer
            .layers()
            .iter()
            .filter(|layer| layer.sheet == Some(self.id))
            .cloned()
            .collect();
        let last = self.picture.back.as_ref().or(self.picture.stack.front());
        let changed = last.is_none_or(|last| {
            !damage::diff(last, &layers, Layer::footprint, Layer::damage)
                .is_empty()
        });

        let Some(place) = place.and_then(|(from, to)| {
            Place::new(from * scale, to, area)
        }) else {
            self.hide();

            // Painted while unseen, so it shows at once when asked.
            if changed {
                self.paint(renderer, layers, bounds, scale, false);
            }
            return;
        };

        let moved = self.send(place);

        if !self.shown || changed {
            self.paint(renderer, layers, bounds, scale, true);
        } else if moved {
            self.surface.commit();
        }
    }

    /// Paints what changed since the buffer at hand was painted, and shows it
    /// (`show`) or keeps it for when it shows.
    fn paint(
        &mut self,
        renderer: &mut Renderer,
        layers: Vec<Layer>,
        bounds: Rectangle,
        scale: f32,
        show: bool,
    ) {
        let attach = show && !self.shown;
        let Some(window) = &mut self.window else {
            return;
        };
        let p = &mut self.picture;
        let (x, y, w, h) = p.area;
        let Ok(mut buffer) = window.buffer_mut() else {
            return;
        };

        let age = buffer.age();
        let held = match &p.back {
            Some(back) => Some(back),
            None => {
                p.max_age = p.max_age.max(age);
                p.stack.truncate(p.max_age as usize);
                (age > 0).then(|| p.stack.get(age as usize - 1)).flatten()
            }
        };
        // Painted: since the buffer at hand; told: since what niri shows
        // (`compositor::changes`).
        let (damage, since_shown) = crate::window::compositor::changes(
            held.map(Vec::as_slice),
            p.stack.front().map(Vec::as_slice),
            &layers,
            bounds,
        );
        let within = |damage: Vec<Rectangle>| -> Vec<Rectangle> {
            damage.into_iter().filter_map(|r| r.intersection(&bounds)).collect()
        };
        let damage = within(damage);

        let size = Size::new(w, h);
        let rects: Vec<softbuffer::Rect> = if attach {
            physical(Rectangle::with_size(Size::new(w as f32, h as f32)), size)
                .into_iter()
                .collect()
        } else {
            within(since_shown)
                .iter()
                .filter_map(|r| {
                    physical(
                        *r * scale
                            - crate::core::Vector::new(x as f32, y as f32),
                        size,
                    )
                })
                .collect()
        };

        // Nothing told: a buffer handed over so is copied whole by niri, and
        // what shows is already this picture; the back buffer keeps its paint
        // (and its place in `stack`) for its turn.
        if show && rects.is_empty() {
            return;
        }

        // The window's patches, not one round all: the music box's turning cover,
        // its playback bar and a picture 1,400 dots apart repainted ~0.43 Mpx a
        // picture as one (2.2 ms, its open at ~half pace on the big screen,
        // self-drive 2026-11-29).
        if !damage.is_empty()
            && let Some(mut pixels) = tiny_skia::PixmapMut::from_bytes(
                bytemuck::cast_slice_mut(&mut buffer),
                w,
                h,
            )
        {
            for patch in crate::window::compositor::patches(damage.clone(), bounds) {
                renderer.draw_sheet(
                    self.id,
                    &mut pixels,
                    &mut p.mask,
                    Point::new(x as f32, y as f32),
                    patch,
                    scale,
                );
            }
        }

        if !show {
            p.back = Some(layers);
            return;
        }

        if buffer.present_with_damage(&rects).is_ok() {
            p.stack.push_front(layers);
            p.back = None;
            self.shown = true;
        }
    }

    fn colour(&mut self, to: Rectangle, colour: Color) {
        let dot = (0, 0, 1, 1);

        if !self.resize(dot) {
            return self.hide();
        }

        let Some(place) = Place::new(Rectangle::new(Point::ORIGIN, Size::new(1.0, 1.0)), to, dot) else {
            return self.hide();
        };

        let moved = self.send(place);

        if self.shown && self.picture.colour == Some(colour) {
            if moved {
                self.surface.commit();
            }
            return;
        }

        let Some(window) = &mut self.window else {
            return;
        };
        let Ok(mut buffer) = window.buffer_mut() else {
            return;
        };

        // As the window's own dots hold it (`engine::into_color` swaps red
        // and blue for the window's order), so the two meet dot for dot.
        let c = engine::into_color(colour).premultiply().to_color_u8();
        buffer[0] = u32::from_le_bytes([c.red(), c.green(), c.blue(), c.alpha()]);

        if buffer
            .present_with_damage(&physical(Rectangle::with_size(Size::new(1.0, 1.0)), Size::new(1, 1)).into_iter().collect::<Vec<_>>())
            .is_ok()
        {
            self.picture.colour = Some(colour);
            self.shown = true;
        }
    }

    /// Sends a new place; true when one went.
    fn send(&mut self, place: Place) -> bool {
        if self.sent == Some(place) {
            return false;
        }

        let [x, y, w, h] = place.source;
        self.viewport
            .set_source(f64::from(x), f64::from(y), f64::from(w), f64::from(h));
        self.viewport.set_destination(place.to[2], place.to[3]);
        self.subsurface.set_position(place.to[0], place.to[1]);
        self.sent = Some(place);
        true
    }

    fn hide(&mut self) {
        if self.shown {
            self.surface.attach(None, 0, 0);
            self.surface.commit();
            self.shown = false;
        }
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        // softbuffer's buffers first, then what is built on the surface.
        drop(self.window.take());
        self.viewport.destroy();
        self.subsurface.destroy();
        self.surface.destroy();
    }
}

/// Out to whole dots; None when empty or past `MOST`.
fn whole(r: Rectangle) -> Option<Area> {
    let (x0, y0) = (r.x.floor(), r.y.floor());
    let (x1, y1) = ((r.x + r.width).ceil(), (r.y + r.height).ceil());
    let (w, h) = (x1 - x0, y1 - y0);

    (w >= 1.0 && h >= 1.0 && w <= MOST as f32 && h <= MOST as f32)
        .then(|| (x0 as i32, y0 as i32, w as u32, h as u32))
}

/// A sheet's place given inside another's picture (`from` and `to` in its
/// dots), on the window: cut to the part of it `outer` shows, then moved and
/// stretched as `outer` is (`Renderer::with_inner_sheet`). `Place::new` puts
/// the edges on whole dots.
pub fn within(
    (from, to): (Rectangle, Rectangle),
    (outer_from, outer_to): (Rectangle, Rectangle),
) -> Option<(Rectangle, Rectangle)> {
    let cut = to.intersection(&outer_from)?;
    let (kx, ky) = (from.width / to.width, from.height / to.height);
    let (sx, sy) = (
        outer_to.width / outer_from.width,
        outer_to.height / outer_from.height,
    );

    Some((
        Rectangle {
            x: from.x + (cut.x - to.x) * kx,
            y: from.y + (cut.y - to.y) * ky,
            width: cut.width * kx,
            height: cut.height * ky,
        },
        Rectangle {
            x: outer_to.x + (cut.x - outer_from.x) * sx,
            y: outer_to.y + (cut.y - outer_from.y) * sy,
            width: cut.width * sx,
            height: cut.height * sy,
        },
    ))
}

/// A rectangle in a picture's dots, out to whole dots and cut to `size`.
pub fn physical(r: Rectangle, size: Size<u32>) -> Option<softbuffer::Rect> {
    let cut = |v: f32, most: u32| v.clamp(0.0, most as f32) as u32;
    let (x0, y0) = (cut(r.x.floor(), size.width), cut(r.y.floor(), size.height));
    let x1 = cut((r.x + r.width).ceil(), size.width);
    let y1 = cut((r.y + r.height).ceil(), size.height);

    Some(softbuffer::Rect {
        x: x0,
        y: y0,
        width: NonZeroU32::new(x1.saturating_sub(x0))?,
        height: NonZeroU32::new(y1.saturating_sub(y0))?,
    })
}

/// A sheet's surface and niri's display, as softbuffer takes them.
#[derive(Debug, Clone, Copy)]
struct Handle {
    display: usize,
    surface: usize,
}

impl rwh::HasDisplayHandle for Handle {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        let display = NonNull::new(self.display as *mut c_void)
            .ok_or(rwh::HandleError::Unavailable)?;

        // SAFETY: the window's display, open while any sheet is.
        #[allow(unsafe_code)]
        Ok(unsafe {
            rwh::DisplayHandle::borrow_raw(
                rwh::WaylandDisplayHandle::new(display).into(),
            )
        })
    }
}

impl rwh::HasWindowHandle for Handle {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        let surface = NonNull::new(self.surface as *mut c_void)
            .ok_or(rwh::HandleError::Unavailable)?;

        // SAFETY: the sheet's surface, destroyed only after its softbuffer
        // surface (`Entry`'s drop).
        #[allow(unsafe_code)]
        Ok(unsafe {
            rwh::WindowHandle::borrow_raw(
                rwh::WaylandWindowHandle::new(surface).into(),
            )
        })
    }
}

/// The sheets hear nothing they act on.
struct State;

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlSubcompositor);
delegate_noop!(State: WlSubsurface);
delegate_noop!(State: WlRegion);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: ignore WlSurface);

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
        Rectangle { x, y, width, height }
    }

    #[test]
    fn an_inner_place_is_cut_moved_and_stretched_with_its_outer() {
        // The outer sheet's part (0, 0) 100 x 100 shown at (50, 20), twice as tall.
        let outer = (r(0.0, 0.0, 100.0, 100.0), r(50.0, 20.0, 100.0, 200.0));
        // A page 40 wide slid 70 right: its right 10 lies past what the outer shows.
        let page = (r(0.0, 10.0, 40.0, 30.0), r(70.0, 10.0, 40.0, 30.0));
        let (from, to) = within(page, outer).expect("partly shown");
        assert_eq!(from, r(0.0, 10.0, 30.0, 30.0));
        assert_eq!(to, r(120.0, 40.0, 30.0, 60.0));
        // All of it past the outer's part: not shown.
        assert!(within((r(0.0, 0.0, 10.0, 10.0), r(200.0, 0.0, 10.0, 10.0)), outer).is_none());
        // An outer shown as it rests leaves the place as given.
        let rest = (r(0.0, 0.0, 100.0, 100.0), r(0.0, 0.0, 100.0, 100.0));
        assert_eq!(within(page, rest), Some((r(0.0, 10.0, 30.0, 30.0), r(70.0, 10.0, 30.0, 30.0))));
    }
}
