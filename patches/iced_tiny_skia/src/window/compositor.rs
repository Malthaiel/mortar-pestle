use crate::core::{Color, Rectangle, Size};
use crate::graphics::compositor::{self, Information};
use crate::graphics::damage;
use crate::graphics::error::{self, Error};
use crate::graphics::{self, Shell, Viewport};
use crate::{Layer, Renderer, Settings, sheet};

use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::sync::LazyLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// M&P: while `MP_FRAME_TIMES` is set (read once, at the first picture), one
/// line a picture to stderr: `mpframe <wall ms> <w>x<h> took <ms> sheets <n>
/// <ms> told <dots> patches <n> <dots> draw <ms> layers <n>` (awk fields $2 wall,
/// $3 size, $5 took, $8 sheet ms, $10 told, $12 patches, $15 draw ms). The gaps
/// between one size's lines are its frame times; the strip's self-drive
/// (`pkill -RTMIN+6 -x mp-shell`) plays its motions to read them. Off, it costs
/// one check a picture.
static FRAME_TIMES: LazyLock<bool> =
    LazyLock::new(|| std::env::var_os("MP_FRAME_TIMES").is_some());

pub struct Compositor {
    context: softbuffer::Context<Box<dyn compositor::Display>>,
    settings: Settings,
    // M&P: the sheets' connection (`sheet.rs`), made when first asked for;
    // `Some(None)` when it could not be.
    link: Option<Option<sheet::Link>>,
}

pub struct Surface {
    // M&P: first, so the sheets go before the window's surface they sit on.
    sheets: Option<sheet::Sheets>,
    window: softbuffer::Surface<
        Box<dyn compositor::Display>,
        Box<dyn compositor::Window>,
    >,
    clip_mask: tiny_skia::Mask,
    // mortar-pestle: each frame keeps the background it was painted with, as on
    // iced master (Frame.background); see the root Cargo.toml [patch].
    layer_stack: VecDeque<(Vec<Layer>, Color)>,
    max_age: u8,
}

impl crate::graphics::Compositor for Compositor {
    type Renderer = Renderer;
    type Surface = Surface;

    async fn with_backend(
        settings: graphics::Settings,
        display: impl compositor::Display,
        _compatible_window: impl compositor::Window,
        _shell: Shell,
        backend: Option<&str>,
    ) -> Result<Self, Error> {
        match backend {
            None | Some("tiny-skia") | Some("tiny_skia") => {
                Ok(new(settings.into(), display))
            }
            Some(backend) => Err(Error::GraphicsAdapterNotFound {
                backend: "tiny-skia",
                reason: error::Reason::DidNotMatch {
                    preferred_backend: backend.to_owned(),
                },
            }),
        }
    }

    fn create_renderer(&self) -> Self::Renderer {
        Renderer::new(
            self.settings.default_font,
            self.settings.default_text_size,
        )
    }

    fn create_surface<W: compositor::Window + Clone>(
        &mut self,
        window: W,
        width: u32,
        height: u32,
    ) -> Self::Surface {
        let window = softbuffer::Surface::new(
            &self.context,
            Box::new(window.clone()) as _,
        )
        .expect("Create softbuffer surface for window");

        let mut surface = Surface {
            sheets: None,
            window,
            clip_mask: tiny_skia::Mask::new(1, 1).expect("Create clip mask"),
            layer_stack: VecDeque::new(),
            max_age: 0,
        };

        if width > 0 && height > 0 {
            self.configure_surface(&mut surface, width, height);
        }

        surface
    }

    fn configure_surface(
        &mut self,
        surface: &mut Self::Surface,
        width: u32,
        height: u32,
    ) {
        surface
            .window
            .resize(
                NonZeroU32::new(width).expect("Non-zero width"),
                NonZeroU32::new(height).expect("Non-zero height"),
            )
            .expect("Resize surface");

        surface.clip_mask =
            tiny_skia::Mask::new(width, height).expect("Create clip mask");
        surface.layer_stack.clear();
    }

    fn information(&self) -> Information {
        Information {
            adapter: String::from("CPU"),
            backend: String::from("tiny-skia"),
        }
    }

    fn present(
        &mut self,
        renderer: &mut Self::Renderer,
        surface: &mut Self::Surface,
        viewport: &Viewport,
        background_color: Color,
        on_pre_present: impl FnOnce(),
    ) -> Result<(), compositor::SurfaceError> {
        present(
            renderer,
            surface,
            viewport,
            background_color,
            on_pre_present,
            &mut self.link,
        )
    }

    fn screenshot(
        &mut self,
        renderer: &mut Self::Renderer,
        viewport: &Viewport,
        background_color: Color,
    ) -> Vec<u8> {
        screenshot(renderer, viewport, background_color)
    }
}

pub fn new(
    settings: Settings,
    display: impl compositor::Display,
) -> Compositor {
    #[allow(unsafe_code)]
    let context = softbuffer::Context::new(Box::new(display) as _)
        .expect("Create softbuffer context");

    Compositor {
        context,
        settings,
        link: None,
    }
}

pub fn present(
    renderer: &mut Renderer,
    surface: &mut Surface,
    viewport: &Viewport,
    background_color: Color,
    on_pre_present: impl FnOnce(),
    link: &mut Option<Option<sheet::Link>>,
) -> Result<(), compositor::SurfaceError> {
    let physical_size = viewport.physical_size();
    let timed = (*FRAME_TIMES).then(Instant::now);

    // M&P: the sheets first; each waits for the window's commit below.
    if !renderer.sheets().is_empty() || surface.sheets.is_some() {
        if let Some((link, sheets)) =
            sheets(link, &mut surface.sheets, surface.window.window().as_ref())
        {
            let asks = renderer.sheets().to_vec();
            sheets.present(link, renderer, &asks, viewport.scale_factor());
        }
    }

    let sheets_done = timed.map(|_| Instant::now());

    // M&P: the window's own layers, without the sheets'.
    let layers: Vec<Layer> = renderer
        .layers()
        .iter()
        .filter(|layer| layer.sheet.is_none())
        .cloned()
        .collect();

    let mut buffer = surface
        .window
        .buffer_mut()
        .map_err(|_| compositor::SurfaceError::Lost)?;

    let last_layers = {
        let age = buffer.age();

        surface.max_age = surface.max_age.max(age);
        surface.layer_stack.truncate(surface.max_age as usize);

        if age > 0 {
            surface.layer_stack.get(age as usize - 1)
        } else {
            None
        }
    };

    fn painted_with(last: Option<&(Vec<Layer>, Color)>, background: Color) -> Option<&[Layer]> {
        last.filter(|(_, last)| *last == background).map(|(layers, _)| layers.as_slice())
    }
    let (damage, since_shown) = changes(
        painted_with(last_layers, background_color),
        painted_with(surface.layer_stack.front(), background_color),
        &layers,
        Rectangle::with_size(viewport.logical_size()),
    );

    // M&P: niri is told only what changed (`present` told it all, so it took
    // the whole picture again every frame: ~19 MB a frame on a full-size
    // panel); what is painted is the one patch round it, below.
    let told: Vec<softbuffer::Rect> = since_shown
        .iter()
        .filter_map(|r| sheet::physical(*r * viewport.scale_factor(), physical_size))
        .collect();

    // M&P: nothing changed since the picture niri shows: no buffer goes, a bare commit carries the sheets'
    // changes and the frame callback. A buffer handed over with nothing told is
    // copied WHOLE by niri (smithay's `import_shm_buffer` uploads in full on
    // empty damage): a self-drive handed it ~12.6 GB of such copies, 254 of
    // them 19 MB (the full-size panel) while only its sheets moved.
    if told.is_empty() {
        drop(buffer);
        if let Some((link, sheets)) =
            sheets(link, &mut surface.sheets, surface.window.window().as_ref())
        {
            if let (Some(start), Some(sheets_done)) = (timed, sheets_done) {
                let wall = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_secs_f64() * 1e3);
                eprintln!(
                    "mpframe {wall:.1} {}x{} took {:.2} sheets {} {:.2} told 0 patches 0 0 draw 0.00 layers {} bare",
                    physical_size.width,
                    physical_size.height,
                    ms(start),
                    renderer.sheets().len(),
                    (sheets_done - start).as_secs_f64() * 1e3,
                    layers.len(),
                );
            }
            on_pre_present();
            sheets.commit(link);
            return Ok(());
        }
        buffer = surface
            .window
            .buffer_mut()
            .map_err(|_| compositor::SurfaceError::Lost)?;
    }

    let layer_count = layers.len();
    let mut painted = (0, 0.0, 0.0);

    // The buffer at hand holds these layers once painted, whatever it held.
    surface
        .layer_stack
        .push_front((layers, background_color));

    if !damage.is_empty() {
        let damage = patches(damage, Rectangle::with_size(viewport.logical_size()));
        let drawing = timed.map(|_| Instant::now());

        let mut pixels = tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut buffer),
            physical_size.width,
            physical_size.height,
        )
        .expect("Create pixel map");

        renderer.draw(
            &mut pixels,
            &mut surface.clip_mask,
            viewport,
            &damage,
            background_color,
        );

        if let Some(drawing) = drawing {
            let scale = viewport.scale_factor() * viewport.scale_factor();
            let area = damage.iter().map(|r| r.area() * scale).sum::<f32>();
            painted = (damage.len(), area, ms(drawing));
        }
    }

    if let (Some(start), Some(sheets_done)) = (timed, sheets_done) {
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64() * 1e3);
        let told_area: u64 = told
            .iter()
            .map(|r| u64::from(r.width.get()) * u64::from(r.height.get()))
            .sum();
        eprintln!(
            "mpframe {wall:.1} {}x{} took {:.2} sheets {} {:.2} told {told_area} patches {} {:.0} draw {:.2} layers {layer_count}",
            physical_size.width,
            physical_size.height,
            ms(start),
            renderer.sheets().len(),
            (sheets_done - start).as_secs_f64() * 1e3,
            painted.0,
            painted.1,
            painted.2,
        );
    }

    on_pre_present();
    buffer
        .present_with_damage(&told)
        .map_err(|_| compositor::SurfaceError::Lost)
}

/// M&P: the window's link to niri and its sheets, made when first asked for.
fn sheets<'a>(
    link: &'a mut Option<Option<sheet::Link>>,
    sheets: &'a mut Option<sheet::Sheets>,
    window: &dyn compositor::Window,
) -> Option<(&'a mut sheet::Link, &'a mut sheet::Sheets)> {
    let link = link
        .get_or_insert_with(|| {
            let link = sheet::Link::new(window);
            if link.is_none() {
                log::warn!("niri's sheets are unavailable: sheets stay unseen");
            }
            link
        })
        .as_mut()?;

    if sheets.is_none() {
        *sheets = sheet::Sheets::new(link, window);
    }

    Some((link, sheets.as_mut()?))
}

/// M&P: milliseconds since `start` (`FRAME_TIMES`).
fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

/// M&P: what to paint, and what to tell niri. Two buffers take turns, so the one
/// at hand holds the picture from two presents ago (`held`) while niri shows the
/// last one presented (`shown`): what changed since `held` is painted, what
/// changed since `shown` is told. Telling the first left a menu row's hover light
/// on screen: pointer on New Folder, then Pin, then New Folder again matched
/// `held`, so nothing went to niri and Pin stayed lit (Files, filmed 2026-12-01).
/// `None` (no picture, another background): the whole of `all`.
pub(crate) fn changes(
    held: Option<&[Layer]>,
    shown: Option<&[Layer]>,
    layers: &[Layer],
    all: Rectangle,
) -> (Vec<Rectangle>, Vec<Rectangle>) {
    let since = |last: Option<&[Layer]>| {
        last.map_or_else(
            || vec![all],
            // A stretched layer reaches past its bounds (`footprint`).
            |last| damage::diff(last, layers, Layer::footprint, Layer::damage),
        )
    };
    (since(held), since(shown))
}

/// M&P: the patches painted: iced's groups, then any two joined whose one patch
/// round both holds at most twice what they do (a list's rows gliding); more than
/// `PATCHES` left, one patch round all. A box only partly inside a patch is
/// painted whole under the clip mask (tiny-skia fills the full path; dots are
/// cut to it, `engine::draw_dots`), so each extra patch paints every big box
/// again: a glide down M&P Library's Home made 66 patches and 85 ms a frame. One patch round all, always, painted the whole
/// big screen for a full-size panel's moving edges (its top, bottom and right
/// sides: ~1 Mpx changed inside a 4.8 Mpx patch, 2-3 ms a picture, 2026-11-26).
/// The sheets' too (`sheet.rs`).
pub(crate) fn patches(damage: Vec<Rectangle>, bounds: Rectangle) -> Vec<Rectangle> {
    const PATCHES: usize = 4;

    let mut patches = damage::group(damage, bounds);

    // Few enough to try every pair (iced's groups are seldom more).
    while patches.len() <= 4 * PATCHES
        && let Some((i, j)) = (0..patches.len())
            .flat_map(|i| (i + 1..patches.len()).map(move |j| (i, j)))
            .find(|&(i, j)| {
                patches[i].union(&patches[j]).area()
                    <= 2.0 * (patches[i].area() + patches[j].area())
            })
    {
        patches[i] = patches[i].union(&patches[j]);
        let _ = patches.swap_remove(j);
    }

    if patches.len() > PATCHES {
        patches = patches.into_iter().reduce(|a, b| a.union(&b)).into_iter().collect();
    }

    patches
}

pub fn screenshot(
    renderer: &mut Renderer,
    viewport: &Viewport,
    background_color: Color,
) -> Vec<u8> {
    let size = viewport.physical_size();

    let mut offscreen_buffer: Vec<u32> =
        vec![0; size.width as usize * size.height as usize];

    let mut clip_mask = tiny_skia::Mask::new(size.width, size.height)
        .expect("Create clip mask");

    renderer.draw(
        &mut tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut offscreen_buffer),
            size.width,
            size.height,
        )
        .expect("Create offscreen pixel map"),
        &mut clip_mask,
        viewport,
        &[Rectangle::with_size(Size::new(
            size.width as f32,
            size.height as f32,
        ))],
        background_color,
    );

    offscreen_buffer.iter().fold(
        Vec::with_capacity(offscreen_buffer.len() * 4),
        |mut acc, pixel| {
            const A_MASK: u32 = 0xFF_00_00_00;
            const R_MASK: u32 = 0x00_FF_00_00;
            const G_MASK: u32 = 0x00_00_FF_00;
            const B_MASK: u32 = 0x00_00_00_FF;

            let a = ((A_MASK & pixel) >> 24) as u8;
            let r = ((R_MASK & pixel) >> 16) as u8;
            let g = ((G_MASK & pixel) >> 8) as u8;
            let b = (B_MASK & pixel) as u8;

            acc.extend([r, g, b, a]);
            acc
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{changes, patches};
    use crate::core::Rectangle;

    #[test]
    fn a_light_lit_in_the_picture_shown_is_told_when_it_goes() {
        use crate::core::{Background, Color, Transformation, renderer::Quad};
        use crate::graphics::Layer as _;
        let all = Rectangle { x: 0.0, y: 0.0, width: 200.0, height: 200.0 };
        let row = |i: usize| Rectangle { x: 10.0, y: 10.0 + 44.0 * i as f32, width: 170.0, height: 44.0 };
        // A menu of rows, row `lit` under the hover light.
        let menu = |lit: usize| {
            let mut layer = crate::Layer::with_bounds(all);
            layer.draw_quad(Quad { bounds: row(lit), ..Quad::default() }, Background::Color(Color::WHITE), Transformation::IDENTITY);
            vec![layer]
        };
        // New Folder (0), Pin (1), New Folder again: the buffer at hand holds
        // the first picture, niri shows the second.
        let (painted, told) = changes(Some(menu(0).as_slice()), Some(menu(1).as_slice()), &menu(0), all);
        assert!(painted.is_empty(), "{painted:?}");
        assert!(told.iter().any(|r| r.intersection(&row(1)) == Some(row(1))), "{told:?}");
    }

    #[test]
    fn patches_far_apart_stay_apart_and_many_become_one() {
        let screen = Rectangle::new(crate::core::Point::ORIGIN, crate::core::Size::new(3440.0, 1392.0));
        let r = |x, y, w, h| Rectangle { x, y, width: w, height: h };
        // A full-size panel's top, bottom and right edges: three patches.
        let edges = vec![r(0.0, 0.0, 3440.0, 70.0), r(0.0, 1322.0, 3440.0, 70.0), r(3300.0, 70.0, 140.0, 1252.0)];
        assert_eq!(patches(edges, screen).len(), 3);
        // A list's rows, one under the other: one patch.
        let rows: Vec<_> = (0..8).map(|i| r(100.0, 100.0 + 40.0 * i as f32, 600.0, 40.0)).collect();
        assert_eq!(patches(rows, screen), vec![r(100.0, 100.0, 600.0, 320.0)]);
        // Ten small spots strewn about: one patch round all, as before.
        let spots: Vec<_> = (0..10).map(|i| r(300.0 * i as f32, 130.0 * i as f32, 10.0, 10.0)).collect();
        assert_eq!(patches(spots, screen).len(), 1);
    }
}
