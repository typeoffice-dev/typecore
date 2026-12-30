//! A surface of a solid lit, cut, and seen from the front or from behind.

use typecore_draw::{
    Clip, DrawError, EdgeMode, FillRule, Filter, FilterSpace, Group, Input, Item, Path, Primitive,
    Rect, Transfer,
};

use super::light::{Lighting, Shade, Vec3};
use crate::effects::items_bbox;

/// `path` as a clip with smooth edges.
pub(super) fn smooth_clip(path: Path) -> Clip {
    Clip {
        path,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    }
}

/// The shade of the face (the front, or the back seen from behind) seen
/// from `view`.
pub(super) fn surface_shade(lighting: &Lighting, front: bool, view: Vec3) -> Shade {
    if front {
        lighting.shade_seen([0.0, 0.0, 1.0], view)
    } else {
        lighting.shade_back([0.0, 0.0, 1.0], mirrored(view))
    }
}

/// A direction reflected through the face's plane: how a back surface's
/// normal and view are handed to the back row.
pub(super) const fn mirrored(v: Vec3) -> Vec3 {
    [v[0], v[1], -v[2]]
}

/// `items` (the face) lit by `shade`: each channel times its gain plus
/// what the lights add, computed in sRGB over the face's box grown by a
/// tenth each side, and its opacity times a translucent material's.
/// Items covering no area are left unlit.
pub(super) fn lit(items: Vec<Item>, shade: Option<Shade>) -> Result<Vec<Item>, DrawError> {
    let Some(shade) = shade else {
        return Ok(items);
    };
    let Some(bbox) = items_bbox(&items) else {
        return Ok(items);
    };
    let region = Rect::new(
        bbox.x - bbox.width * 0.1,
        bbox.y - bbox.height * 0.1,
        bbox.width * 1.2,
        bbox.height * 1.2,
    );
    if !region.has_area() {
        return Ok(items);
    }
    let channel = |k: usize| Transfer::Linear {
        slope: shade.gain[k],
        intercept: shade.added[k] / 255.0,
    };
    let filter = Filter::new(
        region,
        vec![Primitive::ComponentTransfer {
            input: Input::SourceGraphic,
            r: channel(0),
            g: channel(1),
            b: channel(2),
            a: if shade.translucent() {
                Transfer::Linear {
                    slope: shade.alpha,
                    intercept: 0.0,
                }
            } else {
                Transfer::Identity
            },
        }],
    )?
    .with_space(FilterSpace::Srgb);
    let mut group = Group::new(items);
    group.filter = Some(Box::new(filter));
    Ok(vec![Item::Group(group)])
}

/// `items` cut to `clip`, or as they are without one.
pub(super) fn clipped(items: Vec<Item>, clip: Option<Clip>) -> Vec<Item> {
    match clip {
        Some(clip) if !items.is_empty() => {
            let mut group = Group::new(items);
            group.clip = Some(clip);
            vec![Item::Group(group)]
        }
        _ => items,
    }
}
