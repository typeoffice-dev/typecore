//! A warp: one drawing laid onto a surface piecewise.
//!
//! A [`Warp`] holds a source group and the [`Surface`] it is laid onto. A projected or bent sheet
//! (a slide turned in perspective, a page curled) is a mesh of cells, each a triangle of the
//! source drawn onto a triangle of the parent's space by the affine map between the two, then
//! darkened by a shade. A [`Solid`] is made of planes that hide one another, each under its own
//! light.
//!
//! A backend draws the source once and reuses that drawing for every piece: the raster backend
//! renders it into one buffer and reads that; SVG defines it once and uses it per cell under a
//! clip and a matrix, PDF draws one form per cell under a clip and a matrix. Neither can tell
//! which of two planes is nearer, so both place a solid as the raster backend's pixels.

use crate::error::DrawError;
use crate::geom::{Affine, Point, Rect};
use crate::item::Group;
use crate::solid::Solid;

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

/// What a warp's source is laid onto.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    /// A sheet: its cells, bottom first.
    Sheet(Vec<WarpCell>),
    /// The planes of a solid.
    Solid(Solid),
}

/// A source group drawn onto the parent's space piece by piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Warp {
    source: Box<Group>,
    area: Rect,
    surface: Surface,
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
        if !area.has_area() {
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
            surface: Surface::Sheet(cells),
        })
    }

    /// `source`, of which `area` is what the planes of `solid` show, laid over them. A plane that
    /// reaches past the area shows its edge there.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoArea`] for an empty or infinite area.
    pub fn over(source: Group, area: Rect, solid: Solid) -> Result<Self, DrawError> {
        if !area.has_area() {
            return Err(DrawError::NoArea("warp area"));
        }
        Ok(Self {
            source: Box::new(source),
            area,
            surface: Surface::Solid(solid),
        })
    }

    /// The drawing laid onto the surface.
    #[must_use]
    pub fn source(&self) -> &Group {
        &self.source
    }

    /// The drawing laid onto the surface, to change in place (a caller renaming its keys).
    pub fn source_mut(&mut self) -> &mut Group {
        &mut self.source
    }

    /// What the source is laid onto, to change in place (a caller printing without colour).
    pub fn surface_mut(&mut self) -> &mut Surface {
        &mut self.surface
    }

    /// The part of the source the surface shows, in the source group's parent space.
    #[must_use]
    pub fn area(&self) -> Rect {
        self.area
    }

    /// What the source is laid onto.
    #[must_use]
    pub const fn surface(&self) -> &Surface {
        &self.surface
    }

    /// The cells of a sheet, bottom first; none for a solid.
    #[must_use]
    pub fn cells(&self) -> &[WarpCell] {
        match &self.surface {
            Surface::Sheet(cells) => cells,
            Surface::Solid(_) => &[],
        }
    }

    /// How many cells or planes the source is laid onto.
    #[must_use]
    pub fn pieces(&self) -> usize {
        match &self.surface {
            Surface::Sheet(cells) => cells.len(),
            Surface::Solid(solid) => solid.planes().len(),
        }
    }

    /// The box the surface covers in the parent's space; `None` for one without cells or planes.
    #[must_use]
    pub fn bounds(&self) -> Option<Rect> {
        match &self.surface {
            Surface::Sheet(cells) => Rect::covering(cells.iter().flat_map(|c| c.to)),
            Surface::Solid(solid) => solid.bounds(),
        }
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
