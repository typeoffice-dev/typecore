//! A flat drawing laid over the solid a 3D scene raises from its outline.
//!
//! PowerPoint 16.114 draws what a shape shows flat straight through its solid: the face, the
//! bevels and the sides show the place each stands over, lit as it lies, a side the outline's own
//! colour all along its depth (`testing/powerpoint-probes/three-d-kinds`). So the drawing and the
//! planes of the solid are one item, whose backend finds which plane it sees at every place.

use std::mem;

use typecore_draw::{
    DisplayList, DrawError, Group, Item, Path, PlanePaint, Point, Rect, Solid, Warp,
};

use super::body::{grown, oriented};
use super::budget::{self, Solids};
use super::contour::{contour, contour_of};
use super::look::{Look, Reach};
use super::open::Open;
use super::outline::{Cut, Outline};
use super::planes::{self, Behind, Edge, Planes, SKIRT};
use super::scene::Stage;
use super::sheen::face_light;
use super::spec::{BevelSpec, ThreeD};
use super::surface::{clipped, lit, projected_path, smooth_clip};
use crate::effects::{grown as wider, items_bbox};
use crate::error::RenderError;
use crate::polygons::{Polygon, path_of, polygons};
use crate::spec::FillSpec;

/// How far past the box of what a shape paints flat its picture reaches, in px: two pixels of the
/// 300 to the inch PowerPoint 16.114 draws a solid in for its PDF.
const PAST_BOX: f64 = 2.0 * 96.0 / 300.0;

/// `look` over the solid `three_d` raises from `outline`, that of `open` where the shape's line has
/// ends; on its face alone where the scene raises nothing or the solid is made of more planes than
/// `solids` has left.
pub(super) fn laid(
    three_d: &ThreeD,
    look: &Look<'_, '_>,
    outline: &Outline<'_>,
    open: Option<&Open>,
    list: &mut DisplayList,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, RenderError> {
    let size = (outline.width, outline.height);
    let stage = Stage::of(three_d, size.0, size.1);
    if three_d.is_solid() {
        let stage = match look.is_one_coloured() {
            true => stage,
            false => Stage {
                lighting: stage.lighting.painted(),
                ..stage
            },
        };
        let bevelled = stage.bevels(three_d).iter().any(Option::is_some);
        let fine = stage.in_depth || bevelled || outline.shows_beneath();
        if let Some(mut cut) = Cut::of(three_d, outline, fine, stage.in_depth, solids)? {
            let solid = Raised {
                three_d,
                outline,
                open,
                stage: &stage,
                outlines: mem::take(&mut cut.fine),
                cut: &cut,
                size,
            };
            let drawn = if stage.in_depth {
                solid.turned(look, list, solids)?
            } else {
                solid.upright(look, list, solids)?
            };
            if let Some(items) = drawn {
                return Ok(solid.kept(items, look)?);
            }
        }
    }
    let drawing = look.drawn(&Reach::NONE, list, solids.notes)?;
    Ok(sheet(three_d, &stage, drawing, size)?)
}

/// `drawing`, all of the one colour `outline` is filled with and none of it short of its edge, over
/// the solid `three_d` raises from it before `stage`'s camera, which moves depth on the page.
/// `None` where the solid is made of more planes than `solids` has left.
pub(super) fn raised(
    three_d: &ThreeD,
    stage: &Stage,
    outline: &Outline<'_>,
    drawing: Vec<Item>,
    solids: &mut Solids<'_>,
) -> Result<Option<Vec<Item>>, DrawError> {
    let Some(mut cut) = Cut::of(three_d, outline, true, true, solids)? else {
        return Ok(None);
    };
    let solid = Raised {
        three_d,
        outline,
        open: None,
        stage,
        outlines: mem::take(&mut cut.fine),
        cut: &cut,
        size: (outline.width, outline.height),
    };
    let Some(area) = boxed(&solid.outlines) else {
        return Ok(Some(Vec::new()));
    };
    let clear = matches!(outline.fill, FillSpec::Solid(colour) if colour.alpha < 1.0);
    let sides = three_d.shape.extrusion_color;
    let sides = sides.map_or(PlanePaint::Drawing, PlanePaint::Colour);
    let Some(planes) = solid.planes(clear, sides, solids)? else {
        return Ok(None);
    };
    let mut items = over(planes, drawing, area)?;
    items.extend(solid.contour()?);
    Ok(Some(items))
}

/// `drawing`, flat in a box of `size`, on a scene that raises nothing: lit as a sheet of paper is
/// and seen as `stage`'s camera shows it.
pub(super) fn sheet(
    three_d: &ThreeD,
    stage: &Stage,
    drawing: Vec<Item>,
    size: (f64, f64),
) -> Result<Vec<Item>, DrawError> {
    if !stage.projection.view_varies() {
        return Ok(on_face(
            three_d,
            size,
            lit(drawing, Some(stage.face_shade()))?,
        ));
    }
    let Some(shown) = items_bbox(&drawing).filter(|shown| shown.has_area()) else {
        return Ok(Vec::new());
    };
    let area = wider(shown, SKIRT);
    let light = face_light(stage, &[corners(shown).to_vec()], size)?;
    let mut planes = Planes::new(
        &stage.projection,
        size,
        PlanePaint::Drawing,
        Behind::Nothing,
    );
    planes.face(&[corners(area).to_vec()], stage.plane, light);
    over(planes.solid()?, drawing, area)
}

/// `items`, drawn on the face of a shape of `size`, as the camera shows it.
fn on_face(three_d: &ThreeD, size: (f64, f64), items: Vec<Item>) -> Vec<Item> {
    match three_d.face_transform(size.0, size.1) {
        Some(transform) if !items.is_empty() => {
            let mut group = Group::new(items);
            group.transform = transform;
            vec![Item::Group(group)]
        }
        _ => items,
    }
}

/// `drawing`, of which `area` is seen, over `solid`.
fn over(solid: Option<Solid>, drawing: Vec<Item>, area: Rect) -> Result<Vec<Item>, DrawError> {
    let Some(solid) = solid else {
        return Ok(Vec::new());
    };
    Ok(vec![Item::Warp(Warp::over(
        Group::new(drawing),
        area,
        solid,
    )?)])
}

/// A solid to be raised, and what it is raised from.
struct Raised<'a> {
    three_d: &'a ThreeD,
    outline: &'a Outline<'a>,
    open: Option<&'a Open>,
    stage: &'a Stage,
    cut: &'a Cut,
    /// The outlines of the solid, each run so that it faces out of it on the left.
    outlines: Vec<Polygon>,
    size: (f64, f64),
}

impl Raised<'_> {
    /// `look` over the solid seen by a camera that moves no depth on the page: the light of its
    /// bevel and its face on the drawing where it lies. `None` where `solids` has too few planes
    /// left.
    fn upright(
        &self,
        look: &Look<'_, '_>,
        list: &mut DisplayList,
        solids: &mut Solids<'_>,
    ) -> Result<Option<Vec<Item>>, RenderError> {
        let [top, bottom] = self.stage.bevels(self.three_d);
        let relief = top
            .or(bottom)
            .map(|bevel| {
                self.stage
                    .relief(bevel, self.outline, !self.stage.front, self.stage.plane)
            })
            .filter(|relief| relief.width() > 0.0);
        let area = boxed(&self.outlines).filter(|_| relief.is_some());
        if area.is_some() && !solids.take_item(budget::laid(&self.outlines, planes::LYING)) {
            return Ok(None);
        }
        let bounded = self.open.is_some_and(|open| !open.is_line());
        let reach = Reach {
            by: self.laid_past(),
            fill: if bounded { None } else { self.fill_edge()? },
            line: None,
            solid: self.shown(),
        };
        let drawing = look.drawn(&reach, list, solids.notes)?;
        let mut items = match (relief, area) {
            (Some(relief), Some(area)) => {
                let area = wider(area, SKIRT);
                let light = face_light(self.stage, &self.outlines, self.size)?;
                let solid = planes::lying(&self.outlines, &relief, light, area)?;
                over(Some(solid), drawing, area)?
            }
            _ => lit(drawing, Some(self.stage.face_shade()))?,
        };
        if bounded {
            // What the shape paints flat reaches past the solid.
            let edge = path_of(&self.outlines)?;
            items = clipped(items, edge.map(smooth_clip));
        }
        items.extend(contour_of(self.three_d, self.outline, self.cut)?);
        Ok(Some(on_face(self.three_d, self.size, items)))
    }

    /// `look` over the solid seen by a camera that moves depth on the page. `None` where `solids`
    /// has too few planes left.
    fn turned(
        &self,
        look: &Look<'_, '_>,
        list: &mut DisplayList,
        solids: &mut Solids<'_>,
    ) -> Result<Option<Vec<Item>>, RenderError> {
        let Some(area) = boxed(&self.outlines) else {
            return Ok(Some(Vec::new()));
        };
        let Some(planes) = self.planes(look.is_clear(), self.side_paint(look), solids)? else {
            return Ok(None);
        };
        let drawing = look.drawn(&self.reach(area)?, list, solids.notes)?;
        let mut items = over(planes, drawing, area)?;
        items.extend(self.contour()?);
        Ok(Some(items))
    }

    /// The planes of the solid as a camera that moves depth on the page sees them, its sides
    /// showing `sides`, where the drawing over it is `clear` or hides what lies behind it. `None`
    /// where `solids` has too few left.
    fn planes(
        &self,
        clear: bool,
        sides: PlanePaint,
        solids: &mut Solids<'_>,
    ) -> Result<Option<Option<Solid>>, DrawError> {
        let (shape, stage) = (&self.three_d.shape, self.stage);
        let edges = self.edges();
        // An edge of a bevel turns twice for each that ends beside it.
        let walls = usize::from(shape.extrusion > 0.0);
        let across = edges.iter().map(|(_, edge)| edge.profile.len() + 1);
        let across = across.sum::<usize>() + walls;
        if !solids.take_item(budget::laid(&self.outlines, across)) {
            return Ok(None);
        }
        let behind = if stage.lighting.translucent() {
            Behind::All
        } else if shape.extrusion_color.is_some_and(|c| c.alpha >= 1.0) && clear {
            Behind::Sides
        } else {
            Behind::Nothing
        };
        let mut planes = Planes::new(&stage.projection, self.size, PlanePaint::Drawing, behind);
        let mut face = None;
        for (front, edge) in &edges {
            let ends = planes.bevel(&self.outlines, edge)?;
            if *front == stage.front {
                let Some(within) = inside(ends, solids)? else {
                    return Ok(None);
                };
                face = Some(within);
            }
        }
        if walls > 0 {
            planes.sides(&self.outlines, self.walls(), &stage.lighting, sides)?;
        }
        let face = face.as_ref().unwrap_or(&self.outlines);
        if !face.is_empty() {
            planes.face(face, stage.plane, face_light(stage, face, self.size)?);
        }
        planes.solid().map(Some)
    }

    /// The bevels of the solid in depth, each with whether it lies around the front.
    fn edges(&self) -> Vec<(bool, Edge<'_>)> {
        let shape = &self.three_d.shape;
        let bevels = [
            (true, shape.bevel_top.as_ref()),
            (false, shape.bevel_bottom.as_ref()),
        ];
        bevels
            .into_iter()
            .filter_map(|(front, bevel)| Some((front, self.edge(front, bevel?)?)))
            .collect()
    }

    /// The bevel `bevel` in depth, around the `front` or the back; `None` for one of no width.
    fn edge<'e>(&'e self, front: bool, bevel: &'e BevelSpec) -> Option<Edge<'e>> {
        let plane = self.three_d.plane(front);
        let relief = self.stage.relief(bevel, self.outline, !front, plane);
        if relief.width() <= 0.0 {
            return None;
        }
        let (highest, up) = if front {
            (0.0, 1.0)
        } else {
            (-self.three_d.depth(), -1.0)
        };
        let profile = relief.profile().into_iter();
        let profile = profile.map(|(at, height)| (at, height.mul_add(up, highest)));
        Some(Edge {
            profile: profile.collect(),
            relief,
            up,
        })
    }

    /// The depths the sides of the extrusion run between: from the outline of the top bevel to
    /// that of the bottom one.
    fn walls(&self) -> (f64, f64) {
        let shape = &self.three_d.shape;
        let near = -shape.bevel_top.as_ref().map_or(0.0, |bevel| bevel.height);
        (near, near - shape.extrusion)
    }

    /// The contour of the solid in depth, along the outline of the bevel nearer the viewer.
    fn contour(&self) -> Result<Vec<Item>, DrawError> {
        let (near, far) = self.walls();
        let edge = if self.stage.front { near } else { far };
        let (w, h) = self.size;
        match projected_path(&self.cut.strokes, &self.stage.projection, edge, w, h)? {
            Some(path) => contour(self.three_d, &[&path]),
            None => Ok(Vec::new()),
        }
    }

    /// What the sides show: the extrusion's own colour, else what the shape shows at its edge.
    fn side_paint(&self, look: &Look<'_, '_>) -> PlanePaint {
        // A line with ends does not run all along the outline.
        let line = || self.open.is_none().then(|| look.edge_colour()).flatten();
        self.three_d
            .shape
            .extrusion_color
            .or_else(line)
            .map_or(PlanePaint::Drawing, PlanePaint::Colour)
    }

    /// How far the shape drawn flat reaches past the solid, of which `area` is seen, so that
    /// nothing it draws ends where the solid does.
    fn reach(&self, area: Rect) -> Result<Reach, DrawError> {
        let (fill, line) = match self.open {
            Some(open) if open.is_line() => (None, Some(Path::rect(area)?)),
            // It ends within the solid, or past it as it is.
            Some(_) => (None, None),
            None => (
                match self.fill_edge()? {
                    Some(edge) => Some(edge),
                    None => Some(Path::rect(area)?),
                },
                self.line_past(area)?,
            ),
        };
        Ok(Reach {
            by: self.laid_past(),
            fill,
            line,
            solid: self.shown(),
        })
    }

    /// The box of what the shape paints flat, its line's corners sharp.
    fn shown(&self) -> Option<Rect> {
        self.open
            .and_then(Open::kept_in)
            .or_else(|| boxed(&self.outlines))
    }

    /// `items`, the solid as the camera shows it, cut to the box of what `look` paints flat, seen
    /// through the depth of the solid, where the shape's line has ends over a fill.
    fn kept(&self, items: Vec<Item>, look: &Look<'_, '_>) -> Result<Vec<Item>, DrawError> {
        let Some(area) = self.open.and_then(Open::kept_in) else {
            return Ok(items);
        };
        let (cx, cy) = (self.size.0 / 2.0, self.size.1 / 2.0);
        let project = |at: Point, z: f64| {
            let at = look.flip.apply(at);
            let (x, y) = self.stage.projection.project([at.x - cx, at.y - cy, z]);
            Point::new(x + cx, y + cy)
        };
        let ends = [0.0, -self.three_d.depth()];
        let corners = ends
            .into_iter()
            .flat_map(|z| area.corners().map(|corner| project(corner, z)));
        let shown = Rect::covering(corners).map(|shown| wider(shown, PAST_BOX));
        let clip = shown.filter(|shown| shown.has_area());
        let clip = clip.map(Path::rect).transpose()?;
        Ok(clipped(items, clip.map(smooth_clip)))
    }

    /// How far past the shape's box its fill is laid out.
    fn laid_past(&self) -> f64 {
        self.outline.line.map_or(0.0, |line| line.laid_past())
    }

    /// The outline of what the fill covers under a line that shows it; `None` where the line hides
    /// its edge.
    fn fill_edge(&self) -> Result<Option<Path>, DrawError> {
        match &self.outline.line {
            Some(line) if line.is_clear() && line.filled => {
                let by = line.beneath() - line.outside;
                path_of(&grown(&self.outlines, by, line))
            }
            _ => Ok(None),
        }
    }

    /// What the line covers of `area` from its inner side out; `None` without a line.
    fn line_past(&self, area: Rect) -> Result<Option<Path>, DrawError> {
        let Some(line) = &self.outline.line else {
            return Ok(None);
        };
        // All of it but what lies inside the line, which runs the other way round.
        let mut edge = vec![corners(area).to_vec()];
        if line.filled {
            let inner = grown(&self.outlines, -line.width, line);
            edge.extend(inner.into_iter().map(|mut inner| {
                inner.reverse();
                inner
            }));
        }
        path_of(&edge)
    }
}

/// The part of the face inside `ends`, the inner sides of a bevel. Two that have passed one another,
/// across a neck of the solid or between its outline and a hole in it, bound nothing there. `None`
/// where `solids` has too few planes left to find it.
fn inside(ends: Vec<Polygon>, solids: &mut Solids<'_>) -> Result<Option<Vec<Polygon>>, DrawError> {
    if ends.len() <= 1 && ends.iter().all(bends_one_way) {
        return Ok(Some(ends));
    }
    let Some(path) = path_of(&ends)? else {
        return Ok(Some(ends));
    };
    let Some(mut cutting) = solids.cutting() else {
        return Ok(None);
    };
    let kept = match cutting.combined(&[path.to_kurbo()], |times| times(0) > 0) {
        Some(kept) if kept.is_empty() => Some(Vec::new()),
        Some(kept) => polygons(&[&Path::from_kurbo(&kept)?], &mut cutting)?,
        None => None,
    };
    if kept.is_none() {
        solids.refuse();
        return Ok(None);
    }
    solids.cut(&cutting);
    Ok(kept.map(oriented))
}

/// Whether `outline`, which faces out on the left of its run, has no corner bending into what it
/// bounds.
fn bends_one_way(outline: &Polygon) -> bool {
    let count = outline.len();
    (0..count).all(|i| {
        let (a, b, c) = (
            outline[i],
            outline[(i + 1) % count],
            outline[(i + 2) % count],
        );
        (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) >= 0.0
    })
}

/// The box around `outlines`; `None` for one without area.
fn boxed(outlines: &[Polygon]) -> Option<Rect> {
    let points = outlines.iter().flatten().map(|&(x, y)| Point::new(x, y));
    Rect::covering(points).filter(|area| area.has_area())
}

/// The corners of `area`, clockwise from its top left.
fn corners(area: Rect) -> [(f64, f64); 4] {
    [
        (area.x, area.y),
        (area.right(), area.y),
        (area.right(), area.bottom()),
        (area.x, area.bottom()),
    ]
}
