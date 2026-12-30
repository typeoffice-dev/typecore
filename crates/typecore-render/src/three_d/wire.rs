//! `legacyWireframe`: the shape drawn as the edges of its solid alone.
//!
//! PowerPoint drew neither the fill, the line, the bevel nor the lit
//! sides: only black lines one pixel of its 300 ppi image wide along the
//! face's outline, the back's outline as far behind as the depth reaches,
//! and an edge from each corner of the one to the same corner of the
//! other, the hidden ones included (an isometric box drew all twelve). A
//! curve has a corner at every point of `PowerPoint`'s own flattening of
//! it ([`polygons::powerpoint_polygons`]): a disc 3 in across drew 136
//! edges along its side. A bevel with no extrusion is as deep as its
//! height. A contour and the text are drawn as on any shape.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DrawError, Item, Paint, PathBuilder, PathItem, Stroke};

use super::budget::Solids;
use super::camera::Projection;
use super::contour::contour;
use super::outline::Outline;
use super::spec::ThreeD;
use crate::polygons;
use crate::polygons::Polygon;

/// The width of a wire, in pixels: one pixel at 300 ppi.
const WIRE: f64 = 96.0 / 300.0;

/// The points of an outline whose wires hold as much as a solid's plane.
const WIRES_A_PLANE: u64 = 4;

/// The wires of `three_d`'s solid over `outline`, and its contour; `None` where `solids` has
/// too few planes left for them.
pub(crate) fn wireframe(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    solids: &mut Solids<'_>,
) -> Result<Option<Vec<Item>>, DrawError> {
    // The cutting has a bound of its own, and each point of it takes a share of a plane below.
    if solids.cutting().is_none() {
        return Ok(None);
    }
    let (width, height) = (outline.width, outline.height);
    let polygons = polygons::powerpoint_polygons(outline.paths)?;
    let projection = Projection::of(&three_d.scene, three_d.placing, width, height);
    let depth = three_d.depth();
    let (cx, cy) = (width / 2.0, height / 2.0);
    let at = |p: (f64, f64), z: f64| {
        let (x, y) = projection.project([p.0 - cx, p.1 - cy, z]);
        (x + cx, y + cy)
    };
    let mut builder = PathBuilder::new();
    let mut any = false;
    let ring = |builder: &mut PathBuilder, poly: &Polygon, z: f64| {
        for (k, p) in poly.iter().enumerate() {
            let (x, y) = at(*p, z);
            if k == 0 {
                builder.move_to(x, y);
            } else {
                builder.line_to(x, y);
            }
        }
        builder.close();
    };
    let wires = polygons.iter().map(Vec::len).sum::<usize>() as u64;
    if !solids.take(wires / WIRES_A_PLANE) {
        return Ok(None);
    }
    for poly in polygons.iter().filter(|p| !p.is_empty()) {
        any = true;
        ring(&mut builder, poly, 0.0);
        if depth > 0.0 {
            ring(&mut builder, poly, -depth);
            for p in poly {
                let ((x0, y0), (x1, y1)) = (at(*p, 0.0), at(*p, -depth));
                builder.move_to(x0, y0).line_to(x1, y1);
            }
        }
    }
    let mut items = Vec::new();
    if any {
        let black = Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)));
        items.push(Item::Path(PathItem::stroked(
            builder.finish()?,
            Stroke::new(black, WIRE)?,
        )));
    }
    items.extend(contour(three_d, outline.strokes)?);
    Ok(Some(items))
}
