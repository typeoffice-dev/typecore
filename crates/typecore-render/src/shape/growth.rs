//! How a geometry that does not stretch with its box grows with it.

use typecore_draw::{Growth, Path, PathEl};

use super::face::strokes_of;
use crate::geometry::Drawn;

/// Each path `drawn` strokes with the same geometry laid out one unit
/// `wider` and one unit `taller` beside it, in a box `w` by `h`: `None`
/// where the three are not laid out element for element alike, or where
/// the geometry stretches with its box, which fitting the box gives.
pub(crate) fn growths(
    drawn: &Drawn,
    wider: &Drawn,
    taller: &Drawn,
    (w, h): (f64, f64),
) -> Vec<Option<Box<Growth>>> {
    let (ws, ts) = (strokes_of(wider), strokes_of(taller));
    strokes_of(drawn)
        .into_iter()
        .enumerate()
        .map(|(i, path)| {
            let (wide, tall) = (ws.get(i)?, ts.get(i)?);
            // Each element's kind and points.
            let points = |p: &Path| -> Vec<(u8, Vec<_>)> {
                p.elements()
                    .iter()
                    .map(|el| match *el {
                        PathEl::MoveTo(a) => (0, vec![a]),
                        PathEl::LineTo(a) => (1, vec![a]),
                        PathEl::QuadTo(c, a) => (2, vec![c, a]),
                        PathEl::CubicTo(c1, c2, a) => (3, vec![c1, c2, a]),
                        PathEl::Close => (4, Vec::new()),
                    })
                    .collect()
            };
            let (p, a, b) = (points(path), points(wide), points(tall));
            if p.len() != a.len() || p.len() != b.len() || w <= 0.0 || h <= 0.0 {
                return None;
            }
            let mut stretches = true;
            for ((pe, ae), be) in p.iter().zip(&a).zip(&b) {
                if pe.0 != ae.0 || pe.0 != be.0 {
                    return None;
                }
                for ((q, qa), qb) in pe.1.iter().zip(&ae.1).zip(&be.1) {
                    // Stretched with the box, a point moves in proportion
                    // to its place along each axis.
                    let off_w = (qa.x - q.x * (w + 1.0) / w).abs() + (qa.y - q.y).abs();
                    let off_h = (qb.x - q.x).abs() + (qb.y - q.y * (h + 1.0) / h).abs();
                    if off_w > STRETCHED || off_h > STRETCHED {
                        stretches = false;
                    }
                }
            }
            (!stretches).then(|| {
                Box::new(Growth {
                    wider: (*wide).clone(),
                    taller: (*tall).clone(),
                })
            })
        })
        .collect()
}

/// How far, in px, a point may lie from where stretching its box puts it
/// and still count as stretched.
const STRETCHED: f64 = 1e-9;
