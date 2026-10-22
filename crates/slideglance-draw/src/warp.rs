//! A warp: one drawing laid onto a plane piecewise, a triangle of it at a time.
//!
//! A [`Warp`] holds a source group and cells, each a triangle of the source drawn onto a
//! triangle of the parent's space by the affine map between the two, then darkened by a
//! shade. A projected or bent surface (a slide turned in perspective, a page curled) is a
//! mesh of such cells. A backend draws the source once and reuses that drawing for every
//! cell: the raster backend renders it into one buffer and draws textured triangles, SVG
//! defines it once and uses it per cell under a clip and a matrix, PDF draws one form per
//! cell under a clip and a matrix.

use crate::error::DrawError;
use crate::geom::{Affine, Point, Rect};
use crate::item::Group;

/// The most cells one warp holds: a mesh of 128 by 128 squares, two triangles each. A
/// backend's work grows with the cells, so the bound keeps one item's work bounded whatever
/// a caller asks for.
pub const MAX_WARP_CELLS: usize = 2 * 128 * 128;

/// One triangle of a warp's source drawn onto a triangle of the parent's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpCell {
    /// The triangle in the source's space.
    pub from: [Point; 3],
    /// Where it lands, in the warp's parent space.
    pub to: [Point; 3],
    /// How much black covers the drawn triangle, 0 none to 1 black.
    pub shade: f64,
}

impl WarpCell {
    /// The affine map taking `from` onto `to`; `None` for a source triangle with no area.
    #[must_use]
    pub fn map(&self) -> Option<Affine> {
        let [a, b, c] = self.from;
        let [p, q, r] = self.to;
        // The map's columns from the two edge vectors of each triangle.
        let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
        let det = ux * vy - uy * vx;
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let (px, py, qx, qy) = (q.x - p.x, q.y - p.y, r.x - p.x, r.y - p.y);
        // Solve [m00 m01; m10 m11] [u v] = [p' q'].
        let m00 = (px * vy - qx * uy) / det;
        let m01 = (qx * ux - px * vx) / det;
        let m10 = (py * vy - qy * uy) / det;
        let m11 = (qy * ux - py * vx) / det;
        let tx = p.x - m00 * a.x - m01 * a.y;
        let ty = p.y - m10 * a.x - m11 * a.y;
        Some(Affine::new([m00, m10, m01, m11, tx, ty]))
    }
}

/// A source group drawn onto the parent's space cell by cell.
#[derive(Clone, Debug, PartialEq)]
pub struct Warp {
    source: Box<Group>,
    area: Rect,
    cells: Vec<WarpCell>,
}

impl Warp {
    /// `source`, of which `area` (in its parent's space, before the warp) is what the cells
    /// read, drawn cell by cell.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoArea`] for an empty or infinite area, [`DrawError::TooManyCells`] past
    /// [`MAX_WARP_CELLS`], [`DrawError::NotFinite`] for a cell point that is not finite,
    /// [`DrawError::CellOutsideSource`] for a source triangle reaching past the area, and
    /// [`DrawError::OpacityOutOfRange`] for a shade outside 0 to 1.
    pub fn new(source: Group, area: Rect, cells: Vec<WarpCell>) -> Result<Self, DrawError> {
        if !(area.width > 0.0 && area.height > 0.0)
            || ![area.x, area.y, area.width, area.height]
                .iter()
                .all(|v| v.is_finite())
        {
            return Err(DrawError::NoArea("warp area"));
        }
        if cells.len() > MAX_WARP_CELLS {
            return Err(DrawError::TooManyCells(cells.len()));
        }
        // A point on the area's edge by rounding counts as inside.
        let slack = 1e-6 * area.width.max(area.height);
        let inside = |p: &Point| {
            p.x >= area.x - slack
                && p.y >= area.y - slack
                && p.x <= area.right() + slack
                && p.y <= area.bottom() + slack
        };
        for (index, cell) in cells.iter().enumerate() {
            if !cell
                .from
                .iter()
                .chain(&cell.to)
                .all(|p| p.x.is_finite() && p.y.is_finite())
            {
                return Err(DrawError::NotFinite("warp cell point"));
            }
            if !cell.from.iter().all(inside) {
                return Err(DrawError::CellOutsideSource(index));
            }
            if !(0.0..=1.0).contains(&cell.shade) {
                return Err(DrawError::OpacityOutOfRange(cell.shade));
            }
        }
        Ok(Self {
            source: Box::new(source),
            area,
            cells,
        })
    }

    /// The drawing the cells read.
    #[must_use]
    pub fn source(&self) -> &Group {
        &self.source
    }

    /// The drawing the cells read, to change in place (a caller renaming its keys).
    pub fn source_mut(&mut self) -> &mut Group {
        &mut self.source
    }

    /// The part of the source the cells read, in the source group's parent space.
    #[must_use]
    pub fn area(&self) -> Rect {
        self.area
    }

    /// The cells, bottom first.
    #[must_use]
    pub fn cells(&self) -> &[WarpCell] {
        &self.cells
    }

    /// The box the cells draw into, in the parent's space; `None` for no cells.
    #[must_use]
    pub fn bounds(&self) -> Option<Rect> {
        let mut points = self.cells.iter().flat_map(|c| c.to.iter());
        let first = points.next()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for p in points {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> [Point; 3] {
        [
            Point::new(a.0, a.1),
            Point::new(b.0, b.1),
            Point::new(c.0, c.1),
        ]
    }

    #[test]
    fn a_cell_maps_its_source_triangle_onto_its_target() {
        let cell = WarpCell {
            from: tri((0.0, 0.0), (10.0, 0.0), (0.0, 10.0)),
            to: tri((5.0, 5.0), (5.0, 25.0), (-5.0, 5.0)),
            shade: 0.0,
        };
        let m = cell.map().expect("a map");
        for (f, t) in cell.from.iter().zip(&cell.to) {
            let p = m.apply(*f);
            assert!(
                (p.x - t.x).abs() < 1e-9 && (p.y - t.y).abs() < 1e-9,
                "{p:?}"
            );
        }
        let flat = WarpCell {
            from: tri((0.0, 0.0), (1.0, 1.0), (2.0, 2.0)),
            ..cell
        };
        assert_eq!(flat.map(), None);
    }

    #[test]
    fn a_warp_refuses_what_a_backend_would_have_to_guess() {
        let area = Rect::new(0.0, 0.0, 100.0, 50.0);
        let ok = WarpCell {
            from: tri((0.0, 0.0), (100.0, 0.0), (0.0, 50.0)),
            to: tri((0.0, 0.0), (90.0, 10.0), (0.0, 50.0)),
            shade: 0.25,
        };
        assert!(Warp::new(Group::default(), area, vec![ok]).is_ok());
        let outside = WarpCell {
            from: tri((0.0, 0.0), (101.0, 0.0), (0.0, 50.0)),
            ..ok
        };
        assert_eq!(
            Warp::new(Group::default(), area, vec![ok, outside]),
            Err(DrawError::CellOutsideSource(1))
        );
        let dark = WarpCell { shade: 1.5, ..ok };
        assert_eq!(
            Warp::new(Group::default(), area, vec![dark]),
            Err(DrawError::OpacityOutOfRange(1.5))
        );
        let lost = WarpCell {
            to: tri((f64::NAN, 0.0), (1.0, 0.0), (0.0, 1.0)),
            ..ok
        };
        assert!(Warp::new(Group::default(), area, vec![lost]).is_err());
        assert!(Warp::new(Group::default(), Rect::new(0.0, 0.0, 0.0, 5.0), vec![]).is_err());
        assert_eq!(
            Warp::new(Group::default(), area, vec![ok; MAX_WARP_CELLS + 1]),
            Err(DrawError::TooManyCells(MAX_WARP_CELLS + 1))
        );
        assert_eq!(
            Warp::new(Group::default(), area, vec![ok])
                .expect("valid")
                .bounds(),
            Some(Rect::new(0.0, 0.0, 90.0, 50.0))
        );
    }
}
