//! The models and pictures drawn lately, kept so that an edit elsewhere on a page does not read
//! a model's file or draw its picture again.
//!
//! A model is keyed by its file's bytes, a picture by those, its scene, its moment and its
//! layout: an edit that changes any of them misses and draws anew, and nothing is kept per
//! document. The models kept are a few, and models and pictures are bounded by their bytes. Each
//! list drops its oldest entries first.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

use super::asset::{Asset, AssetError};
use super::scene::{Light, Projection, Scene, Viewport};
use super::{Drawn, Layout};
use crate::error::RenderError;
use crate::page_work::PageWork;

/// Models kept.
const ASSETS: usize = 4;
/// The most bytes of models kept, but for the latest.
const ASSET_BYTES: usize = 512 * 1024 * 1024;
/// The most bytes of pictures kept: about six 4 inch object viewports, or two window viewports
/// as large as the page.
const PICTURE_BYTES: usize = 48 * 1024 * 1024;
/// The most outcomes of a drawing kept, those that drew no picture counted too.
const PICTURES: usize = 1024;

type Kept<T> = Mutex<Vec<(u64, T)>>;

static ASSET_CACHE: Kept<Result<Arc<Asset>, AssetError>> = Mutex::new(Vec::new());
static PICTURE_CACHE: Kept<Drawn> = Mutex::new(Vec::new());

fn bytes_key(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn get<T: Clone>(cache: &Kept<T>, key: u64) -> Option<T> {
    let list = cache.lock().unwrap_or_else(PoisonError::into_inner);
    list.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
}

/// Keeps `value` as the latest of `cache`, which holds at most `count` entries of `most` bytes
/// together, the latest always.
fn put<T>(
    cache: &Kept<T>,
    key: u64,
    value: T,
    bytes: impl Fn(&T) -> usize,
    (count, most): (usize, usize),
) {
    let mut list = cache.lock().unwrap_or_else(PoisonError::into_inner);
    list.retain(|(k, _)| *k != key);
    list.push((key, value));
    let total = |list: &[(u64, T)]| {
        list.iter()
            .fold(0usize, |sum, (_, v)| sum.saturating_add(bytes(v)))
    };
    while list.len() > count || (list.len() > 1 && total(&list) > most) {
        list.remove(0);
    }
}

/// The model in `bytes`, read once while it stays among the latest.
pub(crate) fn asset(bytes: &[u8]) -> Result<Arc<Asset>, AssetError> {
    let key = bytes_key(bytes);
    if let Some(kept) = get(&ASSET_CACHE, key) {
        return kept;
    }
    let read = Asset::read(bytes).map(Arc::new);
    put(
        &ASSET_CACHE,
        key,
        read.clone(),
        |kept| kept.as_ref().map_or(0, |asset| asset.bytes),
        (ASSETS, ASSET_BYTES),
    );
    read
}

fn hash_f64(h: &mut DefaultHasher, v: f64) {
    v.to_bits().hash(h);
}

fn scene_key(bytes: &[u8], scene: &Scene, moment: Option<(usize, f64)>, layout: &Layout) -> u64 {
    let mut h = DefaultHasher::new();
    bytes_key(bytes).hash(&mut h);
    let v3 = |h: &mut DefaultHasher, v: super::math::V3| {
        hash_f64(h, v.x);
        hash_f64(h, v.y);
        hash_f64(h, v.z);
    };
    v3(&mut h, scene.camera.pos);
    v3(&mut h, scene.camera.look_at);
    v3(&mut h, scene.camera.up);
    match scene.camera.projection {
        Projection::Perspective { fov } => {
            0u8.hash(&mut h);
            hash_f64(&mut h, fov);
        }
        Projection::Orthographic { size } => {
            1u8.hash(&mut h);
            hash_f64(&mut h, size);
        }
    }
    let p = &scene.placement;
    hash_f64(&mut h, p.metres_per_unit);
    for v in [p.pre, p.scale, p.turn, p.post] {
        v3(&mut h, v);
    }
    match scene.viewport {
        Viewport::Object { size } => (0u8, size).hash(&mut h),
        Viewport::Window => 1u8.hash(&mut h),
    }
    v3(&mut h, scene.ambient);
    for light in &scene.lights {
        match *light {
            Light::Point {
                pos,
                radiance,
                radius,
            } => {
                0u8.hash(&mut h);
                v3(&mut h, pos);
                v3(&mut h, radiance);
                hash_f64(&mut h, radius);
            }
            Light::Spot {
                pos,
                dir,
                radiance,
                radius,
                cos_half,
            } => {
                1u8.hash(&mut h);
                v3(&mut h, pos);
                v3(&mut h, dir);
                v3(&mut h, radiance);
                hash_f64(&mut h, radius);
                hash_f64(&mut h, cos_half);
            }
            Light::Directional {
                towards,
                radiance,
                size,
            } => {
                2u8.hash(&mut h);
                v3(&mut h, towards);
                v3(&mut h, radiance);
                hash_f64(&mut h, size);
            }
        }
    }
    match moment {
        Some((i, t)) => {
            (1u8, i).hash(&mut h);
            hash_f64(&mut h, t);
        }
        None => 0u8.hash(&mut h),
    }
    (layout.width, layout.height).hash(&mut h);
    for v in [
        layout.centre.0,
        layout.centre.1,
        layout.span,
        layout.clip.0,
        layout.clip.1,
        layout.clip.2,
        layout.clip.3,
    ] {
        hash_f64(&mut h, v);
    }
    h.finish()
}

/// The picture of the model in `bytes` in `scene`, drawn by `draw` unless it is among the
/// latest drawn. One that took more work than was left when it was drawn is drawn anew only
/// where `left` holds it.
pub(crate) fn picture(
    bytes: &[u8],
    scene: &Scene,
    moment: Option<(usize, f64)>,
    layout: &Layout,
    left: PageWork,
    draw: impl FnOnce() -> Result<Drawn, RenderError>,
) -> Result<Drawn, RenderError> {
    let key = scene_key(bytes, scene, moment, layout);
    if let Some(kept) = get(&PICTURE_CACHE, key)
        && (kept.image.is_some() || !left.holds(kept.units))
    {
        return Ok(kept);
    }
    let drawn = draw()?;
    put(
        &PICTURE_CACHE,
        key,
        drawn.clone(),
        |kept| kept.image.as_ref().map_or(0, |image| image.bytes.len()),
        (PICTURES, PICTURE_BYTES),
    );
    Ok(drawn)
}
