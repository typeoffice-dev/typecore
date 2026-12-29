//! Picture fills (`a:blipFill` in a shape's or a background's fill) as
//! patterns of the picture: stretched over the painted box, or tiled at the
//! picture's own size.

use std::mem;

use typecore_draw::{
    Affine, DisplayList, DrawError, ImageData, ImageId, Item, Opacity, Paint, Pattern, Picture,
    Rect,
};

use super::tile::TiledPicture;
use super::{Notes, Placement};
use crate::effects::blip::{BlipEffects, filtered};
use crate::error::RenderError;
use crate::fill::gradient::bbox_map;
use crate::spec::PictureSpec;
use crate::spec::fill::{RelRect, TileSpec};
use crate::transform::{counter_rotation, covering_box};

/// Where a stretched picture lies in the unit box it fills, as `(x, y,
/// width, height)`: its `a:srcRect` crop fills the `a:fillRect` of the box,
/// so the whole picture reaches past that rectangle by what the crop cut
/// off. PowerPoint 16.113.4 drew a picture cropped 10 % left, 20 % top, 30 %
/// right and 5 % bottom with its quadrants' meeting point two thirds across
/// and two fifths down the box (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx`
/// slide 43).
pub fn stretched_picture_box(
    crop: Option<&RelRect>,
    fill_rect: Option<&RelRect>,
) -> (f64, f64, f64, f64) {
    let none = RelRect::default();
    let crop = crop.unwrap_or(&none);
    let fill_rect = fill_rect.unwrap_or(&none);
    let axis = |near: f64, far: f64, cut_near: f64, cut_far: f64| {
        let span = 1.0 - near - far;
        let kept = 1.0 - cut_near - cut_far;
        if kept.abs() < f64::EPSILON {
            return (near, span);
        }
        let whole = span / kept;
        (near - cut_near * whole, whole)
    };
    let (x, w) = axis(fill_rect.left, fill_rect.right, crop.left, crop.right);
    let (y, h) = axis(fill_rect.top, fill_rect.bottom, crop.top, crop.bottom);
    (x, y, w, h)
}

/// How large one pixel of `picture`'s source is drawn, in px across and
/// down; `None` for a vector picture, whose pixels have no size.
pub fn source_pixel(picture: &Picture, image: &ImageData) -> Option<(f64, f64)> {
    if image.format.is_svg() {
        return None;
    }
    let (dest, source) = (picture.dest(), picture.source_in(image));
    (source.width > 0.0 && source.height > 0.0)
        .then(|| (dest.width / source.width, dest.height / source.height))
}

/// `picture` with its blip's colour effects and its alpha: the picture
/// faded alone where it has no effects, else a group carrying the effects'
/// filter and the alpha (SlideGlance 1's inner wrapper).
pub fn dressed(
    picture: Picture,
    effects: Option<&BlipEffects>,
    alpha: f64,
    source_pixel: Option<(f64, f64)>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let Some(effects) = effects else {
        let mut picture = picture;
        picture.opacity = Opacity::new(alpha.clamp(0.0, 1.0))?;
        return Ok(vec![Item::Picture(picture)]);
    };
    let dest = picture.dest();
    filtered(
        vec![Item::Picture(picture)],
        Some(effects),
        alpha,
        (dest.width, dest.height),
        source_pixel,
        list,
        notes,
    )
}

/// `items` with every picture in them dressed by [`dressed`].
pub fn dress_all(
    items: Vec<Item>,
    effects: Option<&BlipEffects>,
    alpha: f64,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Item::Picture(p) => out.extend(dressed(p, effects, alpha, None, list, notes)?),
            Item::Group(mut g) => {
                g.items = dress_all(g.items, effects, alpha, list, notes)?;
                out.push(Item::Group(g));
            }
            // A path painted with a tiled picture.
            Item::Path(mut p) => {
                if let Some(Paint::Pattern(pattern)) = p.fill.as_mut().map(|f| &mut f.paint) {
                    pattern.items =
                        dress_all(mem::take(&mut pattern.items), effects, alpha, list, notes)?;
                }
                out.push(Item::Path(p));
            }
            // Render makes no warp; playback lays one over drawn pages.
            other @ (Item::Glyphs(_) | Item::Warp(_)) => out.push(other),
        }
    }
    Ok(out)
}

/// `pattern` with every picture in it dressed by [`dressed`].
fn dress_pattern(
    mut pattern: Pattern,
    fill: &PictureSpec,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Pattern, RenderError> {
    pattern.items = dress_all(
        mem::take(&mut pattern.items),
        fill.effects.as_deref(),
        fill.alpha,
        list,
        notes,
    )?;
    Ok(pattern)
}

/// The paint of a picture fill over the painted path's tight box `bbox`;
/// `None` where it paints nothing (a tile or a stretch of no finite size).
pub fn picture_paint(
    fill: &PictureSpec,
    bbox: Rect,
    placement: Placement,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Option<Paint>, RenderError> {
    let Some(image) = list.add_image(fill.data.image.clone()) else {
        return Ok(None);
    };
    // `rotWithShape="0"` in a turned frame: the pattern is turned back about
    // the frame's centre, and a stretched picture is laid over the box
    // covering the turned frame.
    let upright = placement
        .size
        .filter(|_| !fill.rotate_with_shape && placement.rotation != 0.0)
        .map(|(w, h)| (placement.rotation, w, h));
    let turn = upright.map_or(Affine::IDENTITY, |(rotation, w, h)| {
        counter_rotation(rotation, w, h)
    });
    if let Some(tile) = &fill.tile {
        if let Some((w, h)) = placement.size {
            let own = Rect::new(0.0, 0.0, w, h);
            let within = placement.tiled_in.unwrap_or(own);
            let area = upright.map_or((0.0, 0.0, w, h), |(rotation, w, h)| {
                covering_box(rotation, w, h)
            });
            let natural = fill.data.natural_size();
            let Some(pattern) = image_tile_pattern(image, tile, within, natural, area, turn)?
            else {
                return Ok(None);
            };
            return Ok(Some(Paint::Pattern(Box::new(dress_pattern(
                pattern, fill, list, notes,
            )?))));
        }
        // Without the box the tile is laid as a share of the box. A tile
        // larger than the box is seen once, so the cell stops at the box
        // rather than growing with the tile.
        if !bbox.has_area() {
            return Ok(None);
        }
        let (sx, sy) = (tile.sx.abs(), tile.sy.abs());
        let Ok(picture) = Picture::new(image, Rect::new(0.0, 0.0, sx, sy), None) else {
            return Ok(None);
        };
        let pattern = Pattern::new(
            Rect::new(0.0, 0.0, sx.min(1.0), sy.min(1.0)),
            bbox_map(bbox).then(turn),
            vec![Item::Picture(picture)],
        )?;
        return Ok(Some(Paint::Pattern(Box::new(dress_pattern(
            pattern, fill, list, notes,
        )?))));
    }
    let placed = stretched_picture_box(fill.src_rect.as_ref(), fill.stretch.as_ref());
    let pattern = match upright {
        Some((rotation, w, h)) => {
            let (x, y, width, height) = covering_box(rotation, w, h);
            let Ok(picture) = Picture::new(
                image,
                Rect::new(
                    x + placed.0 * width,
                    y + placed.1 * height,
                    placed.2 * width,
                    placed.3 * height,
                ),
                None,
            ) else {
                return Ok(None);
            };
            Pattern::new(
                Rect::new(x, y, width, height),
                turn,
                vec![Item::Picture(picture)],
            )?
        }
        None => {
            if !bbox.has_area() {
                return Ok(None);
            }
            let Ok(picture) = Picture::new(
                image,
                Rect::new(placed.0, placed.1, placed.2, placed.3),
                None,
            ) else {
                return Ok(None);
            };
            Pattern::new(
                Rect::new(0.0, 0.0, 1.0, 1.0),
                bbox_map(bbox),
                vec![Item::Picture(picture)],
            )?
        }
    };
    Ok(Some(Paint::Pattern(Box::new(dress_pattern(
        pattern, fill, list, notes,
    )?))))
}

/// `a:tile` in the box `within`: the picture at its own size scaled by
/// `@sx` `@sy`, one tile's `@algn` point on the box's, moved by `@tx` `@ty`,
/// and under `@flip` every other tile mirrored, as PowerPoint 16.113.4
/// centred and mirrored the tiles of `SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx`
/// slide 42. The pattern covers `area` and is turned by `transform`. `None`
/// when the tile has no finite size or place.
fn image_tile_pattern(
    image: ImageId,
    tile: &TileSpec,
    within: Rect,
    (nat_w, nat_h): (f64, f64),
    area: (f64, f64, f64, f64),
    transform: Affine,
) -> Result<Option<Pattern>, DrawError> {
    let tw = (nat_w * tile.sx).abs().max(f64::EPSILON);
    let th = (nat_h * tile.sy).abs().max(f64::EPSILON);
    let (ax, ay) = tile.align;
    TiledPicture {
        image,
        tile: (tw, th),
        origin: (
            within.x + ax * (within.width - tw) + tile.tx,
            within.y + ay * (within.height - th) + tile.ty,
        ),
        mirror: (tile.flip.x, tile.flip.y),
        area,
        transform,
    }
    .pattern()
}
