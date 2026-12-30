//! The one place a page holds pixels: a filtered group, one adding an item to the others, or a
//! solid, drawn by `typecore-raster` and placed as an image with an alpha mask.
//!
//! The whole group is drawn, its clip, mask and opacity with its filter, so
//! the pixels are the ones a PNG of the slide holds there.

use pdf_writer::Name;
use typecore_draw::{Affine, DisplayList, Group, Item, Rect, Warp};
use typecore_raster::render_items_within;
use typecore_text::outline::covering;

use crate::draw::{Walk, no_face};
use crate::error::PageError;
use crate::images::write_samples;
use crate::page::Canvas;

/// Raster pixels per slide pixel. Two keeps a blurred shadow smooth when
/// the page is read at twice the slide's size.
pub const RASTER_SCALE: f64 = 2.0;

/// Raster pixels per slide pixel of a solid, whose edges and whose drawing are sharp: 300 to the
/// inch of a page at the slide's size, as many as the ones PowerPoint writes for its own.
pub const SOLID_SCALE: f64 = 300.0 / 96.0;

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
    let layer = Layer {
        area: at.then(group.transform).covering(area),
        scale: RASTER_SCALE,
        sharp: false,
    };
    place(Item::Group(group.clone()), &layer, scope, at, canvas, walk)
}

/// Draw `warp`, a solid placed by `at`, into pixels over the box it covers on the page, and place
/// them there.
pub(crate) fn render_solid(
    warp: &Warp,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let Some(area) = warp.bounds() else {
        return Ok(());
    };
    let layer = Layer {
        area: at.covering(area),
        scale: SOLID_SCALE,
        sharp: true,
    };
    place(Item::Warp(warp.clone()), &layer, scope, at, canvas, walk)
}

/// The part of a page an item is drawn into pixels over.
struct Layer {
    area: Rect,
    /// Pixels per slide pixel, where the page has as many left.
    scale: f64,
    /// Whether the item ends at sharp edges.
    sharp: bool,
}

/// Gives each clear pixel beside one that `alpha` shows the colour of those about it. A viewer that
/// blends the pixels of an image blends its colours apart from its mask, and what stands past a
/// sharp edge would show along it.
fn spread_colours(rgb: &mut [u8], alpha: &[u8], width: usize) {
    let height = alpha.len() / width;
    let colours = rgb.to_vec();
    for (at, _) in alpha.iter().enumerate().filter(|(_, alpha)| **alpha == 0) {
        let (x, y) = (at % width, at / width);
        let (mut sum, mut weight) = ([0; 3], 0);
        for row in y.saturating_sub(1)..(y + 2).min(height) {
            for beside in row * width + x.saturating_sub(1)..row * width + (x + 2).min(width) {
                let shown = u32::from(alpha[beside]);
                weight += shown;
                for (sum, of) in sum.iter_mut().zip(&colours[beside * 3..]) {
                    *sum += u32::from(*of) * shown;
                }
            }
        }
        for (to, sum) in rgb[at * 3..].iter_mut().zip(sum) {
            if let Some(mean) = (sum + weight / 2).checked_div(weight) {
                *to = mean as u8;
            }
        }
    }
}

/// Draw `item`, placed by `at`, over `layer`, and place the pixels there.
fn place(
    item: Item,
    layer: &Layer,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let Layer {
        area: layer,
        scale,
        sharp,
    } = *layer;
    // A cell laid out on a line or a point shows nothing.
    if !layer.has_area() || walk.unit <= 0.0 {
        return Ok(());
    }
    let mut scale = scale * walk.unit;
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
    let raster = render_items_within(
        scope,
        walk.faces,
        &[item],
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
    if sharp {
        spread_colours(&mut rgb, &alpha, width as usize);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clear_pixel_beside_a_drawn_one_takes_its_colour_and_no_other_does() {
        // One row: two clear, one half drawn, one drawn, two clear.
        let mut rgb = [0; 18];
        rgb[6..9].copy_from_slice(&[200, 100, 40]);
        rgb[9..12].copy_from_slice(&[100, 100, 40]);
        spread_colours(&mut rgb, &[0, 0, 128, 255, 0, 0], 6);
        let of = |at: usize| [rgb[at * 3], rgb[at * 3 + 1], rgb[at * 3 + 2]];
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(of),
            [
                [0, 0, 0],
                [200, 100, 40],
                [200, 100, 40],
                [100, 100, 40],
                [100, 100, 40],
                [0, 0, 0],
            ]
        );
    }

    #[test]
    fn a_clear_corner_takes_the_mean_of_what_stands_about_it() {
        // Two rows of two: the lower right clear, the others drawn more and less.
        let mut rgb = [90, 0, 0, 0, 90, 0, 0, 0, 90, 0, 0, 0];
        spread_colours(&mut rgb, &[255, 255, 255, 0], 2);
        assert_eq!(rgb[9..], [30, 30, 30]);
    }
}
