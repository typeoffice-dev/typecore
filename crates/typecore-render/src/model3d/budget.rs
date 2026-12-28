//! What drawing the models of one page may take.
//!
//! A page shows as many models as its file states, each with as many triangles, vertices,
//! lights and pixels as it states, and the time to draw them is the product of those. So the
//! work of each model is counted before it is done, and a page has one amount of it: a model
//! that would pass what is left is drawn from the picture the document stores of it. A picture
//! that comes from the cache counts as if it were drawn, so a page draws the same whether or
//! not it was drawn before.

use super::pose::Posing;
use super::raster::Reach;

/// One unit is the time a triangle takes to look at one pixel of its box, about 20 ns. What
/// the other steps take in it:
const BYTES_A_UNIT: u64 = 16;
const READ_PIXEL: u64 = 1;
const VERTEX: u64 = 8;
const TRIANGLE: u64 = 16;
const JOINT: u64 = 8;
/// A pixel of the picture costs its four samples and its place in memory.
const PICTURE_PIXEL: u64 = 8;
const SHADED_PIXEL: u64 = 12;
const LIGHT: u64 = 3;

/// The units one page's models may take together: about 40 seconds, twenty times what a model
/// four inches across takes.
pub(crate) const PAGE: u64 = 1 << 31;

/// What a file that is no model is counted as, whatever kept it from being one.
pub(super) const UNREADABLE: u64 = 1 << 26;

/// What looking up a file of `bytes` takes.
pub(super) fn looking_up(bytes: usize) -> u64 {
    1 + bytes as u64 / BYTES_A_UNIT
}

/// What reading a model that takes `bytes` in memory and `pixels` of its pictures' files
/// takes.
pub(super) fn reading(bytes: usize, pixels: u64) -> u64 {
    (bytes as u64 / BYTES_A_UNIT).saturating_add(pixels.saturating_mul(READ_PIXEL))
}

/// What posing and placing a model takes.
pub(super) fn posing(of: Posing) -> u64 {
    (of.vertices as u64)
        .saturating_mul(VERTEX)
        .saturating_add(of.morph_offsets as u64)
        .saturating_add((of.triangles as u64).saturating_mul(TRIANGLE))
        .saturating_add((of.joints as u64).saturating_mul(JOINT))
}

/// What drawing triangles that reach `reach` on a picture of `pixels` lit by `lights` lights
/// takes. The nearest opaque surface alone is shaded, once a pixel but where edges meet; a
/// see-through one is shaded wherever it lies, which is half its box.
pub(super) fn drawing(reach: Reach, pixels: usize, lights: usize) -> u64 {
    let pixels = pixels as u64;
    let shaded = (reach.see_through / 2).saturating_add(reach.opaque.min(pixels * 2));
    let shade = SHADED_PIXEL.saturating_add(LIGHT.saturating_mul(lights as u64));
    pixels
        .saturating_mul(PICTURE_PIXEL)
        .saturating_add(reach.opaque)
        .saturating_add(reach.see_through)
        .saturating_add(shaded.saturating_mul(shade))
}
