//! The one place a page holds pixels: a filtered group, or one adding an item to the others, drawn by
//! `typecore-raster` and placed as an image with an alpha mask.
//!
//! The whole group is drawn, its clip, mask and opacity with its filter, so
//! the pixels are the ones a PNG of the slide holds there.

use pdf_writer::Name;
use typecore_draw::{Affine, DisplayList, Group, Item};
use typecore_raster::render_items_within;
use typecore_text::outline::covering;

use crate::draw::{Walk, no_face};
use crate::error::PageError;
use crate::images::write_samples;
use crate::page::Canvas;

/// Raster pixels per slide pixel. Two keeps a blurred shadow smooth when
/// the page is read at twice the slide's size.
pub const RASTER_SCALE: f64 = 2.0;

/// The longest side a raster may have; a larger group is drawn at the
/// scale that fits.
const MAX_SIDE: f64 = 8192.0;

/// The most pixels the groups of one page drawn into pixels are drawn at together: eight of the
/// largest, and 145 of a slide's size.
pub(crate) const PAGE_PIXELS: f64 = 8.0 * MAX_SIDE * MAX_SIDE;

/// The part of the pixels left that one group may take: a page of more of them draws the later
/// ones at a coarser scale.
const SHARE: f64 = 8.0;

/// Draw `group`, placed by `at` (its parent's space to the page's px), into pixels over the box its
/// filter's region, or without a filter its items, cover on the page, and place them there.
pub(crate) fn render_rasterized(
    group: &Group,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let area = match &group.filter {
        // The filter draws inside its region and nowhere else.
        Some(filter) => Some(filter.region()),
        None => covering(&group.items, walk.faces).map_err(no_face)?,
    };
    let Some(area) = area else {
        return Ok(());
    };
    let layer = at.then(group.transform).covering(area);
    // A cell laid out on a line or a point shows nothing.
    if !layer.has_area() || walk.unit <= 0.0 {
        return Ok(());
    }
    let mut scale = RASTER_SCALE * walk.unit;
    let side = layer.width.max(layer.height);
    if side * scale > MAX_SIDE {
        scale = MAX_SIDE / side;
    }
    let area = layer.width * layer.height;
    scale = scale.min((walk.raster_pixels / SHARE / area).sqrt());
    // Between 1 and MAX_SIDE + 1 by the scale chosen, so the casts are exact.
    let width = (layer.width * scale).ceil().max(1.0) as u32;
    let height = (layer.height * scale).ceil().max(1.0) as u32;
    walk.raster_pixels = (walk.raster_pixels - f64::from(width) * f64::from(height)).max(1.0);
    let to_raster = Affine::scale(scale, scale)
        .then(Affine::translate(-layer.x, -layer.y))
        .then(at);
    let item = [Item::Group(group.clone())];
    let raster = render_items_within(
        scope,
        walk.faces,
        &item,
        to_raster,
        width,
        height,
        &mut walk.work,
    )
    .map_err(PageError::Raster)?;
    walk.lose_svg(raster.losses.len());
    for _ in &raster.undrawn {
        walk.lose_picture();
    }

    let straight = raster.straight();
    let mut rgb = Vec::with_capacity(straight.len() / 4 * 3);
    let mut alpha = Vec::with_capacity(straight.len() / 4);
    for p in straight.as_chunks::<4>().0 {
        rgb.extend_from_slice(&p[..3]);
        alpha.push(p[3]);
    }
    let id = write_samples(walk.writer, width, height, false, &rgb, Some(&alpha));
    let name = canvas.x_object(id);
    // The raster covers exactly the pixels it holds, so its box is the
    // pixel count back at the slide's scale rather than the layer box.
    let (w, h) = (
        (f64::from(width) / scale) as f32,
        (f64::from(height) / scale) as f32,
    );
    let content = &mut canvas.content;
    content.save_state();
    content.transform([w, 0.0, 0.0, -h, layer.x as f32, layer.y as f32 + h]);
    content.x_object(Name(name.as_bytes()));
    content.restore_state();
    Ok(())
}
