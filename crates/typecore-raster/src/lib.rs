//! The raster backend: a display list drawn into pixels, for the screen and for PNG.
//!
//! The backend reads only the display list (`typecore-draw`), so its
//! pixels draw what the SVG and the PDF draw. Paths, paints, clips, masks
//! and group opacity are drawn by `vello_cpu`; a filter's primitives are
//! computed here on the pixels of the filtered group ([`filter`]), since
//! the engine offers only a few of them. A glyph run is drawn as the
//! outlines of its glyphs from the faces the caller hands beside the list
//! (index for index with its face table), the same outlines the SVG writer
//! writes. A picture is decoded by `typecore-image`; an SVG picture is
//! read into display list items there and drawn by this same code.
//!
//! Determinism: the engine runs single-threaded at its scalar level on
//! every target (`fearless_simd`'s fallback, never the level a machine
//! detects), and the colour-space conversions and kernels of the filters
//! use `libm`, so the same list gives the same pixels everywhere this code
//! runs. The curve stroker and flattener are `kurbo`'s.
//!
//! Memory: the target holds width times height times four bytes, at most
//! [`MAX_PIXELS`] pixels. Each mask nesting level holds one more buffer the
//! size of the target it draws into, each pattern one tile no larger than
//! the target, and a filter one 16-byte-a-pixel plane per live primitive
//! result over its region cut to what can reach the target, at most
//! [`MAX_PIXELS`] pixels. A picture file is decoded once per call however
//! often the list draws it, and held until the call returns: one decoded
//! copy per distinct picture of the list (at most
//! `typecore_image::MAX_PIXELS` pixels each), counted in
//! [`Raster::decoded`]. The faces and the picture bytes the caller hands
//! over are referenced only while the call runs. [`render`] keeps nothing
//! between calls. [`print_raster`], the PDF backend's raster of an
//! SVG picture, keeps each raster in a cache the process shares, bounded by
//! [`PRINT_CACHE_BYTES`], the rasters used longest ago released first, and
//! all released by [`release_print_rasters`]; keyed by the content ids of
//! the picture and its faces and by the raster's size and place, so a
//! picture an edit leaves as it was takes its raster from the cache. A
//! warp's source is drawn into a buffer kept the same way in a second cache,
//! bounded by [`WARP_CACHE_BYTES`] and released by [`release_warp_sources`],
//! keyed by the source's content and the buffer's size and place: the frames
//! of a transition draw each slide once, and an edited slide draws again.

mod canvas;
mod convert;
mod curves;
mod error;
mod filter;
mod group;
mod image_cache;
mod outline;
mod output;
mod paint;
mod picture;
mod print;
mod sampled;
mod warp;

pub use error::RasterError;
pub use image_cache::{IMAGE_CACHE_BYTES, ImageCache};
pub use output::{Raster, UndrawnPicture};
pub use print::{
    PRINT_CACHE_BYTES, PRINT_DPI, PrintBox, PrintKey, print_area, print_box, print_raster_bytes,
    release_print_rasters,
};
pub use warp::{WARP_CACHE_BYTES, release_warp_sources, warp_source_bytes};

use std::sync::Arc;

use typecore_draw::{Affine, DisplayList, ImageData, Item, Rect};
use typecore_font::FontFace;
use typecore_image::{PictureWork, SvgPicture};

/// An SVG picture as PowerPoint prints it: its raster, the box on
/// the print grid it covers, and the key it is cached under (equal keys,
/// equal pixels, so a writer places one image for each).
#[derive(Clone, Debug)]
pub struct PrintRaster {
    /// The pixels.
    pub raster: Raster,
    /// Where they lie on the print grid.
    pub print: PrintBox,
    /// The cache key.
    pub key: PrintKey,
}

/// `svg`, the SVG picture `image` holds, drawn as PowerPoint
/// prints it: into the raster [`print_area`] gives for the box `place` (the
/// image's pixels to slide px) lays the image on, cut to `visible` (slide
/// px), its text set in `faces`; `None` when none of it is visible. The
/// raster comes from the print raster cache when an earlier call drew it.
///
/// # Errors
///
/// The errors of [`render`].
pub fn print_raster(
    image: &ImageData,
    svg: &SvgPicture,
    faces: &[Arc<FontFace>],
    place: Affine,
    visible: Rect,
) -> Result<Option<PrintRaster>, RasterError> {
    svg.list.validate()?;
    let laid = place.covering(svg.list.bounds());
    let Some(print) = print_area(laid, visible) else {
        return Ok(None);
    };
    let mut painter = canvas::Painter::new(faces);
    let (pixmap, key) = painter.print_pixmap(image, svg, convert::affine(place), print)?;
    let finished = painter.finish();
    Ok(Some(PrintRaster {
        raster: Raster::new(
            print.width,
            print.height,
            pixmap,
            finished.losses,
            finished.undrawn,
            finished.counts,
        ),
        print,
        key,
    }))
}

/// The most pixels a target or a filter's working area may hold:
/// 2^26, 8192 by 8192.
pub const MAX_PIXELS: u64 = 1 << 26;

/// The longest side a target may have, the engine's limit.
const MAX_SIDE: u32 = u16::MAX as u32;

/// `list` drawn at `scale` device pixels to the slide's px, its glyph runs
/// drawn from `faces` (`faces[i]` for the list's face `i`). The target is
/// the slide's size times `scale`, each side rounded to the nearest pixel
/// and at least one, transparent where nothing is drawn.
///
/// # Errors
///
/// [`RasterError::Invalid`] when the list breaks one of its own rules,
/// [`RasterError::Scale`] for a scale that is not a number above zero,
/// [`RasterError::TooLarge`] past [`MAX_PIXELS`], and [`RasterError::NoFace`]
/// for a glyph run whose face `faces` does not hold. A picture that cannot be
/// decoded is a white box named in [`Raster::undrawn`].
pub fn render(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    scale: f64,
) -> Result<Raster, RasterError> {
    render_cached(list, faces, scale, None)
}

/// [`render`], taking decoded pictures from `cache` and keeping the ones it decodes there;
/// the pixels are the same as without it.
///
/// # Errors
///
/// The errors of [`render`].
pub fn render_cached(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    scale: f64,
    cache: Option<&ImageCache>,
) -> Result<Raster, RasterError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(RasterError::Scale(scale));
    }
    let bounds = list.bounds();
    let side = |v: f64| {
        let px = (v * scale).round().max(1.0);
        if px > f64::from(MAX_SIDE) {
            u32::MAX
        } else {
            // Rounded and within the engine's side, so the cast is exact.
            px as u32
        }
    };
    let (width, height) = (side(bounds.width), side(bounds.height));
    render_items_cached(
        list,
        faces,
        &list.items,
        Affine::scale(scale, scale),
        width,
        height,
        cache,
    )
}

/// `items`, which name `list`'s faces and images, drawn through
/// `transform` (their space to device pixels) into a target `width` by
/// `height` pixels. What a PDF page draws as pixels (a filtered group)
/// goes through here, so it holds the same pixels a PNG of the slide does.
///
/// # Errors
///
/// The errors of [`render`], with [`RasterError::TooLarge`] for a target
/// with a side of zero or past the limits.
pub fn render_items(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    items: &[Item],
    transform: Affine,
    width: u32,
    height: u32,
) -> Result<Raster, RasterError> {
    render_items_cached(list, faces, items, transform, width, height, None)
}

/// [`render_items`] with the decoded pictures of `cache`, as [`render_cached`] takes them.
///
/// # Errors
///
/// The errors of [`render_items`].
pub fn render_items_cached(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    items: &[Item],
    transform: Affine,
    width: u32,
    height: u32,
    cache: Option<&ImageCache>,
) -> Result<Raster, RasterError> {
    let mut painter = canvas::Painter::new(faces);
    painter.cache = cache;
    items_of(painter, list, items, transform, (width, height), None)
}

/// [`render_items`] as one of several rasters of a page: its pictures are read within what the
/// page has left for them.
///
/// # Errors
///
/// The errors of [`render_items`].
pub fn render_items_within(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    items: &[Item],
    transform: Affine,
    width: u32,
    height: u32,
    work: &mut PictureWork,
) -> Result<Raster, RasterError> {
    let mut painter = canvas::Painter::new(faces);
    painter.work = work.clone();
    items_of(painter, list, items, transform, (width, height), Some(work))
}

/// `items` drawn by `painter` on a target of `size`; what it read of pictures is taken from
/// `work` too.
fn items_of(
    mut painter: canvas::Painter<'_>,
    list: &DisplayList,
    items: &[Item],
    transform: Affine,
    (width, height): (u32, u32),
    work: Option<&mut PictureWork>,
) -> Result<Raster, RasterError> {
    list.validate()?;
    let mut target = canvas::Target::new(width, height)?;
    // The planes one filter frees are kept for the next until the drawing ends.
    filter::keeping_planes(|| painter.items(&mut target, list, items, convert::affine(transform)))?;
    let pixels = target.finish();
    if let Some(work) = work {
        work.go_on_from(&painter.work);
    }
    let finished = painter.finish();
    Ok(Raster::new(
        u32::from(pixels.width()),
        u32::from(pixels.height()),
        Arc::new(pixels),
        finished.losses,
        finished.undrawn,
        finished.counts,
    ))
}

#[cfg(test)]
mod tests;
