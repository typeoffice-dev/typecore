//! A surface of a solid lit, cut, and seen from the front or from behind.

use typecore_draw::{
    Affine, Clip, DrawError, EdgeMode, FillRule, Filter, FilterSpace, Group, Input, Item, Path,
    Primitive, Rect, Shade, Transfer,
};

use super::camera::Projection;
use super::light::{Lighting, Vec3};
use crate::effects::{even_opacity, items_bbox};
use crate::fill::tight_bounds;
use crate::polygons::{Polygon, path_of};

/// How far the edge of a line may stray where the box round it is taken, in px.
const LINE_TOLERANCE: f64 = 0.1;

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

/// `items` (the face) lit by `shade`, those painted in one opacity together: what the lights add
/// to a colour depends on how much of it shows. A tone over what an item fills is lit with that, as
/// the colour the two show. Items that paint no area are left unlit.
pub(super) fn lit(items: Vec<Item>, shade: Option<Shade>) -> Result<Vec<Item>, DrawError> {
    let Some(shade) = shade else {
        return Ok(items);
    };
    let opacity = |item: &Item| even_opacity(item).unwrap_or(1.0);
    let mut out: Vec<Item> = Vec::new();
    let mut rest = items.into_iter().peekable();
    while let Some(first) = rest.next() {
        let of = opacity(&first);
        let mut alike = vec![first];
        while let Some(next) = rest.next_if(|next| {
            let as_much = (opacity(next) - of).abs() < 1e-9;
            as_much || alike.last().is_some_and(|last| tones(next, last))
        }) {
            alike.push(next);
        }
        out.extend(under(alike, shade.over(of))?);
    }
    Ok(out)
}

/// Whether `item` is a tone over what `beneath` fills: a fill alone, of the same path.
fn tones(item: &Item, beneath: &Item) -> bool {
    match (item, beneath) {
        (Item::Path(tone), Item::Path(filled)) => {
            tone.stroke.is_none() && filled.fill.is_some() && tone.path == filled.path
        }
        _ => false,
    }
}

/// `items` under one shade: each channel times its gain plus what the lights add, computed in
/// sRGB over all they paint, and their opacity times a translucent material's.
fn under(items: Vec<Item>, shade: Shade) -> Result<Vec<Item>, DrawError> {
    let Some(bbox) = items_bbox(&items) else {
        return Ok(items);
    };
    let mut region = Rect::new(
        bbox.x - bbox.width * 0.1,
        bbox.y - bbox.height * 0.1,
        bbox.width * 1.2,
        bbox.height * 1.2,
    );
    if let Some(lines) = lines_box(&items, Affine::IDENTITY)?
        && !region.contains_rect(lines)
    {
        region = region.union(lines);
    }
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
            a: if shade.is_translucent() {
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

/// The box round what the lines of `items`, placed by `at`, cover; `None` without one.
fn lines_box(items: &[Item], at: Affine) -> Result<Option<Rect>, DrawError> {
    let mut out: Option<Rect> = None;
    for item in items {
        let covered = match item {
            Item::Group(group) => lines_box(&group.items, at.then(group.transform))?,
            Item::Path(drawn) => match &drawn.stroke {
                Some(stroke) => match drawn.path.stroke_outline(stroke, LINE_TOLERANCE) {
                    Ok(line) => Some(tight_bounds(&line.transformed(at))),
                    // A path that goes nowhere has no width between flat ends.
                    Err(DrawError::EmptyPath) => None,
                    Err(error) => return Err(error),
                },
                None => None,
            },
            Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => None,
        };
        out = match (out, covered) {
            (Some(out), Some(covered)) => Some(out.union(covered)),
            (out, covered) => out.or(covered),
        };
    }
    Ok(out)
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

/// The outline's polygons at depth `plane` as the camera draws them, in
/// the shape's coordinates; `None` for an outline of no polygon.
pub(super) fn projected_path(
    polygons: &[Polygon],
    projection: &Projection,
    plane: f64,
    width: f64,
    height: f64,
) -> Result<Option<Path>, DrawError> {
    let (cx, cy) = (width / 2.0, height / 2.0);
    let shown: Vec<Polygon> = polygons
        .iter()
        .map(|poly| {
            poly.iter()
                .map(|p| {
                    let (x, y) = projection.project([p.0 - cx, p.1 - cy, plane]);
                    (x + cx, y + cy)
                })
                .collect()
        })
        .collect();
    path_of(&shown)
}
