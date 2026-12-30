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
//! height. A contour and the text are drawn as on any shape, and nothing
//! hides the contour's far side.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    DrawError, Group, Item, Paint, PathBuilder, PathItem, PlanePaint, Stroke, Warp,
};

use super::budget::Solids;
use super::contour::Contour;
use super::laid::boxed;
use super::outline::{Cut, Outline};
use super::planes::{Behind, Planes};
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
    let projection = three_d.projection(width, height);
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
    items.extend(contour(three_d, outline, solids)?);
    Ok(Some(items))
}

/// The contour of `three_d`'s solid over `outline` by itself; `None` for a solid without one, and
/// where `solids` has too few planes left for it.
fn contour(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    solids: &mut Solids<'_>,
) -> Result<Option<Item>, DrawError> {
    let Some(contour) = Contour::of(three_d) else {
        return Ok(None);
    };
    let Some(Cut { fine, .. }) = Cut::of(three_d, outline, true, solids)? else {
        return Ok(None);
    };
    let size = (outline.width, outline.height);
    let projection = three_d.projection(size.0, size.1);
    let taken = solids.take_item(Contour::planes(&fine, three_d.shape.extrusion > 0.0));
    let Some(area) = boxed(&fine).filter(|_| taken) else {
        return Ok(None);
    };
    let mut planes = Planes::new(&projection, size, PlanePaint::Drawing, Behind::Nothing);
    contour.lay(&mut planes, &fine, three_d.walls());
    let Some(solid) = planes.solid()? else {
        return Ok(None);
    };
    Warp::over(Group::default(), area, solid)
        .map(Item::Warp)
        .map(Some)
}
