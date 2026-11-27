//! The pattern a tiled picture (`a:tile`) is drawn with, shared by shape
//! fills and slide backgrounds.
//!
//! A tile's size is the picture's own size scaled by the stated `sx` and
//! `sy`, so a document can ask for a tile far larger than the area it fills. A
//! rasteriser draws a pattern's whole cell before tiling it, which for such
//! a tile is an allocation the size of the tile, not of the area. Along an
//! axis where the cell is longer than the area, at most three tiles can be
//! seen, so the pattern there takes the area as its period and carries
//! those tiles at their own places; the drawing is the same and the cell is
//! never longer than the area.

use slideglance_draw::{Affine, DrawError, Group, ImageId, Item, Pattern, Picture, Rect};

/// The tiles one axis of a pattern cell carries.
#[derive(Debug, Clone, PartialEq)]
struct TileAxis {
    /// Where the cell starts.
    start: f64,
    /// The cell's length, the pattern's period along the axis.
    period: f64,
    /// Each tile's start within the cell, and whether it is mirrored.
    copies: Vec<(f64, bool)>,
}

/// The most tiles an area can show along an axis where the cell is longer
/// than the area: a mirrored cell of two tiles longer than the area makes
/// each tile longer than half of it, so three can meet it.
const MAX_SEEN: usize = 3;

/// One axis of a tiled picture: tiles `tile` long, the first starting at
/// `origin`, every other one mirrored when `mirror`, over an area from
/// `area_start` that is `area_len` long. `None` when a length is not a
/// positive finite number or the origin is not finite.
fn tile_axis(
    origin: f64,
    tile: f64,
    mirror: bool,
    area_start: f64,
    area_len: f64,
) -> Option<TileAxis> {
    if !(tile.is_finite() && tile > 0.0 && origin.is_finite() && area_start.is_finite()) {
        return None;
    }
    let cell = if mirror { tile * 2.0 } else { tile };
    if !(area_len.is_finite() && area_len > 0.0) || cell <= area_len {
        let mut copies = vec![(0.0, false)];
        if mirror {
            copies.push((tile, true));
        }
        return Some(TileAxis {
            start: origin,
            period: cell,
            copies,
        });
    }
    let first = ((area_start - origin) / tile).floor();
    if !first.is_finite() {
        return None;
    }
    let end = area_start + area_len;
    let copies = (0..MAX_SEEN)
        .map(|i| first + i as f64)
        .map(|k| (origin + k * tile, mirror && k.rem_euclid(2.0) == 1.0))
        .take_while(|(at, _)| *at < end)
        .map(|(at, mirrored)| (at - area_start, mirrored))
        .collect();
    Some(TileAxis {
        start: area_start,
        period: area_len,
        copies,
    })
}

/// A tiled picture as a pattern in user space.
#[derive(Debug, Clone, Copy)]
pub struct TiledPicture {
    /// The picture, in the display list's image table.
    pub image: ImageId,
    /// One tile's width and height.
    pub tile: (f64, f64),
    /// Where the first tile's top-left corner is.
    pub origin: (f64, f64),
    /// Whether every other tile is mirrored across and down.
    pub mirror: (bool, bool),
    /// The area the pattern fills, in the pattern's own space:
    /// `(x, y, width, height)`.
    pub area: (f64, f64, f64, f64),
    /// The pattern's own transform.
    pub transform: Affine,
}

impl TiledPicture {
    /// The pattern; `None` when a tile or its origin is not a finite size
    /// or place.
    pub fn pattern(&self) -> Result<Option<Pattern>, DrawError> {
        let (ax, ay, aw, ah) = self.area;
        let (Some(x), Some(y)) = (
            tile_axis(self.origin.0, self.tile.0, self.mirror.0, ax, aw),
            tile_axis(self.origin.1, self.tile.1, self.mirror.1, ay, ah),
        ) else {
            return Ok(None);
        };
        let mut pictures = Vec::with_capacity(x.copies.len() * y.copies.len());
        for &(oy, my) in &y.copies {
            for &(ox, mx) in &x.copies {
                let picture = Item::Picture(Picture::new(
                    self.image,
                    Rect::new(0.0, 0.0, self.tile.0, self.tile.1),
                    None,
                )?);
                if mx || my || ox != 0.0 || oy != 0.0 {
                    // A mirrored tile turns about its own far edge, which
                    // keeps it in its own place.
                    let mut group = Group::new(vec![picture]);
                    group.transform = Affine::translate(
                        if mx { ox + self.tile.0 } else { ox },
                        if my { oy + self.tile.1 } else { oy },
                    )
                    .then(Affine::scale(
                        if mx { -1.0 } else { 1.0 },
                        if my { -1.0 } else { 1.0 },
                    ));
                    pictures.push(Item::Group(group));
                } else {
                    pictures.push(picture);
                }
            }
        }
        Pattern::new(
            Rect::new(x.start, y.start, x.period, y.period),
            self.transform,
            pictures,
        )
        .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use slideglance_draw::{DisplayList, ImageData, ImageFormat};

    use super::*;

    fn image() -> ImageId {
        let mut list = DisplayList::new(10.0, 10.0).expect("a list");
        list.add_image(ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(&b"p"[..]),
            width: 1,
            height: 1,
        })
        .expect("an image")
    }

    fn picture(tile: (f64, f64), origin: (f64, f64), mirror: (bool, bool)) -> TiledPicture {
        TiledPicture {
            image: image(),
            tile,
            origin,
            mirror,
            area: (0.0, 0.0, 300.0, 200.0),
            transform: Affine::IDENTITY,
        }
    }

    fn pictures(pattern: &Pattern) -> usize {
        let mut count = 0;
        for item in &pattern.items {
            let _ = item.visit(&mut |i| {
                if matches!(i, Item::Picture(_)) {
                    count += 1;
                }
                Ok(())
            });
        }
        count
    }

    /// A tile shorter than the area is one cell, repeated by the pattern.
    #[test]
    fn a_tile_inside_the_area_is_its_own_period() {
        let pattern = picture((40.0, 30.0), (10.0, 20.0), (false, false))
            .pattern()
            .expect("valid")
            .expect("a pattern");
        assert_eq!(pattern.tile(), Rect::new(10.0, 20.0, 40.0, 30.0));
        assert_eq!(pictures(&pattern), 1);
    }

    /// A tile a million times the area's size makes a cell no larger than
    /// the area, holding the tiles that meet it at their own places.
    #[test]
    fn a_tile_far_larger_than_the_area_is_cut_to_the_area() {
        for mirror in [(false, false), (true, false), (false, true), (true, true)] {
            let pattern = picture((3.0e8, 2.0e8), (-1.5e8 + 150.0, -1.0e8 + 100.0), mirror)
                .pattern()
                .expect("valid")
                .expect("a pattern");
            let tile = pattern.tile();
            assert!(
                tile.width <= 300.0 && tile.height <= 200.0,
                "{mirror:?}: a cell of {} by {}",
                tile.width,
                tile.height
            );
            assert!(pictures(&pattern) <= MAX_SEEN * MAX_SEEN);
        }
    }

    /// A mirrored axis whose cell outgrows the area keeps every other tile
    /// mirrored at its own place: three tiles of 120 from -60 over 300 are
    /// plain, mirrored, plain.
    #[test]
    fn a_cut_axis_keeps_the_mirrored_tiles_in_their_places() {
        let x = tile_axis(-60.0, 120.0, true, 0.0, 200.0).expect("an axis");
        assert_eq!(x.period, 200.0);
        assert_eq!(x.copies, vec![(-60.0, false), (60.0, true), (180.0, false)]);
        let x = tile_axis(-200.0, 120.0, true, 0.0, 200.0).expect("an axis");
        assert_eq!(x.copies, vec![(-80.0, true), (40.0, false), (160.0, true)]);
    }

    /// A tile with no finite size draws nothing rather than a pattern of an
    /// unbounded cell.
    #[test]
    fn a_tile_of_no_finite_size_is_not_drawn() {
        for (tile, origin) in [
            ((f64::INFINITY, 30.0), (0.0, 0.0)),
            ((40.0, f64::NAN), (0.0, 0.0)),
            ((40.0, 30.0), (f64::INFINITY, 0.0)),
        ] {
            assert_eq!(picture(tile, origin, (false, false)).pattern(), Ok(None));
        }
    }
}
