//! A cover picture as every app shows it: the middle square, its corners cut round;
//! or any box (`fill`): a wallpaper's tile in its own shape, or cut to a screen's.

use iced::widget::{container, image};
use iced::{Element, border};

use crate::colours::Colours;

/// Where a cover is missing: a `wash` square `side` wide, corner `corner` (the cover's
/// own, or half the side for a circle), `inside` in its middle (nothing, a playlist's
/// picture, an artist's initials).
pub fn blank<'a, Message: 'a>(inside: impl Into<Element<'a, Message>>, side: f32, corner: f32, c: &Colours) -> Element<'a, Message> {
    let wash = c.secondary_container;
    container(inside).center(side).style(move |_| container::Style { background: Some(wash.into()), border: border::rounded(corner), ..Default::default() }).into()
}

/// `data` (a JPEG or PNG file) as `side` square, as `object-fit: cover`, its corners
/// cut round to `corner` (the box round it less the gap to it: the music box's
/// `page::COVER_CORNER` / `TILE_CORNER`): shrunk as read, no full-size copy (a kept copy
/// cost the shell ~6 MB, measured 2026-10-31).
pub fn square(data: &[u8], side: u32, corner: f32) -> Option<image::Handle> {
    Some(square_of(&::image::load_from_memory(data).ok()?, side, corner))
}

/// The same, from a picture already read (one read for several sizes).
pub fn square_of(picture: &::image::DynamicImage, side: u32, corner: f32) -> image::Handle {
    fill(picture, side, side, corner)
}

/// `picture` as a `w` x `h` box, as `object-fit: cover` (its middle kept, nothing
/// stretched), its corners cut round to `corner`: the Settings Wallpaper page's tiles
/// at the picture's own shape (nothing cut) and its big picture at the screen's
/// (Wallpaper Changer plan).
pub fn fill(picture: &::image::DynamicImage, w: u32, h: u32, corner: f32) -> image::Handle {
    image::Handle::from_rgba(w, h, rounded(picture, w, h, corner).into_raw())
}

/// The same, kept as a small PNG file (see-through corners kept) and unpacked only while
/// it shows: for pictures held by the hundred (PNG kept 63-67% of
/// the raw size on cover photos, measured 2026-10-31). `corner` is the cut's radius,
/// or half the side for a circle.
pub fn square_file(data: &[u8], side: u32, corner: f32) -> Option<image::Handle> {
    Some(image::Handle::from_bytes(square_png(&::image::load_from_memory(data).ok()?, side, corner)?))
}

/// `square_file`'s PNG file itself, from a picture already read (a notice's, kept on
/// disk by the shell).
pub fn square_png(picture: &::image::DynamicImage, side: u32, corner: f32) -> Option<Vec<u8>> {
    use ::image::ImageEncoder;
    use ::image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let cut = rounded(picture, side, side, corner);
    let mut file = Vec::new();
    PngEncoder::new_with_quality(&mut file, CompressionType::Fast, FilterType::Adaptive).write_image(&cut, side, side, ::image::ExtendedColorType::Rgba8).ok()?;
    Some(file)
}

/// `picture` as a `w` x `h` box with its corners cut round, `r` the radius.
fn rounded(picture: &::image::DynamicImage, w: u32, h: u32, r: f32) -> ::image::RgbaImage {
    let mut out = picture.resize_to_fill(w, h, ::image::imageops::FilterType::Triangle).into_rgba8();
    let (nx, ny) = (w as f32, h as f32);
    // Square corners: no pixel to cut.
    if r <= 0.0 {
        return out;
    }
    for (x, y, px) in out.enumerate_pixels_mut() {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (r - cx).max(cx - (nx - r)).max(0.0);
        let dy = (r - cy).max(cy - (ny - r)).max(0.0);
        if dx > 0.0 && dy > 0.0 {
            let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            px.0[3] = (px.0[3] as f32 * cover) as u8;
        }
    }
    out
}
