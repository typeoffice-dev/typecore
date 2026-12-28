//! `a:scene3d` and `a:sp3d` drawn as `PowerPoint` draws them (TypeSlides
//! 1's `three_d/`).
//!
//! A 3D shape is a face seen through a camera and lit by a rig:
//!
//! | The file says | This draws |
//! | --- | --- |
//! | `a:camera` and its `a:rot` | the face turned by the camera's rotation and, through a perspective lens, drawn as the projected path of its outline; or its depth sheared onto the page by an oblique camera, or drawn toward the eye of a legacy perspective one |
//! | `a:lightRig` and `@prstMaterial` | every surface lit by the measured rig, turned by its direction or by its own `a:rot`: the face, each side and each part of a bevel by the direction it faces in the shape's own space, since the rig turns with the shape |
//! | `@extrusionH` | the sides between the face and its back, the ones facing the viewer, in the extrusion colour lit by the pair's side row as the eye sees each |
//! | `a:bevelT` | a band inside the outline whose colour follows the preset's profile; under any camera but one looking straight at the face, the profile in depth, from the outline as far behind the face as the bevel is high up to the face, the extrusion's sides starting behind it |
//! | a camera behind the shape | its back face, with `a:bevelB` as its band, in place of the front, lit by the rig's back lights |
//! | `a:ln` | paint on the solid, which ends at the line's outer side: bevel, sides and contour start there, and the line is lit by the bevel's slope |
//! | `@contourW` | a stroke around the solid's front |
//! | `@prstMaterial="legacyWireframe"` | the solid's edges alone, in black hairlines, with the contour |
//!
//! A shape with an `a:sp3d` and no `a:scene3d` is drawn flat: that is
//! what PowerPoint drew for a bevel with no scene. The numbers are rows of
//! [`table`].
//!
//! # What it does not do
//!
//! Under a perspective camera the face's text, picture fill and bevel
//! keep the nearest affine matrix, since a display list has no projective
//! one. Straight on a bevel lies flat on its face, the sides run the whole
//! depth, and `a:bevelB` is drawn only when the camera shows the back.

mod bevel;
mod body;
mod budget;
pub(crate) mod camera;
mod compose;
mod light;
mod sheen;
mod sides;
mod slope;
pub mod spec;
/// The preset rows; a chart style bar's bevel reads its profile through
/// [`table::bevel_slopes`] and [`table::BEVEL_SAMPLES`].
pub(crate) mod table;
mod wire;
pub(crate) mod words;

#[cfg(test)]
mod tests;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, DrawError, EdgeMode, FillRule, Filter, FilterSpace, Group, Input, Item, Paint,
    Path, PathItem, Primitive, Rect, Stroke, Transfer,
};

use crate::effects::items_bbox;
use crate::polygons::{self, Cutting, Polygon};
use crate::spec::FillSpec;
use bevel::{BevelLight, Raised};
use camera::Projection;
use light::{Lighting, Shade, Vec3};
use sheen::Face;
use sides::Extrusion;

pub use body::Line;
pub(crate) use body::whole;
pub(crate) use budget::PAGE_PLANES;
pub use budget::Solids;
pub use compose::{Solid, compose};
pub use spec::{ThreeD, of_cell, read};

/// What a shape's 3D scene adds, in the order it is painted.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Scene {
    /// Painted before the face, in the shape's own coordinates: the
    /// extrusion's sides.
    pub behind: Vec<Item>,
    /// Painted after the face, in the face's coordinates (inside
    /// [`Scene::face_transform`]): the bevel and the contour.
    pub over: Vec<Item>,
    /// The shade lighting the face (its fill and its line).
    pub face_shade: Option<Shade>,
    /// The map turning the face, its bevel and its text as the camera sees
    /// them, or `None` when the camera shows the face as it is.
    pub face_transform: Option<Affine>,
    /// The visible face (the front, or the back when the camera stands
    /// behind the shape) projected onto the page, in the shape's own
    /// coordinates: what the face is painted as in place of its geometry
    /// inside [`Scene::face_transform`], which no affine map draws exactly
    /// under perspective or from behind. `None` when the map is exact.
    pub face_path: Option<Path>,
    /// The area a projected face's fill covers where it is not
    /// [`Scene::face_path`]: past the edge, under a clear line.
    pub face_fill: Option<Path>,
    /// Painted over the projected face, in the shape's own coordinates:
    /// the face's colour across it where the eye's direction changes from
    /// point to point under perspective; `None` when the face is one
    /// colour.
    pub face_sheen: Option<Item>,
    /// Where the flat face shows when a translucent material's bevel
    /// would otherwise lie over it: the outline inset by the bevel's
    /// width, in the face's coordinates; a projected face takes it mapped
    /// by [`Scene::face_transform`], where the bevel is drawn. `None` when
    /// the bevel covers the face it lies on.
    pub face_clip: Option<Clip>,
    /// Where a projected face shows, in the shape's own coordinates.
    pub projected_clip: Option<Clip>,
}

/// The paths a shape's geometry draws, and what its 3D scene is lit from.
pub(crate) struct Outline<'a> {
    /// Every path the geometry fills or strokes.
    pub paths: &'a [&'a Path],
    /// The paths it strokes, which a contour follows.
    pub strokes: &'a [&'a Path],
    /// The area the geometry encloses, which cuts the bevel.
    pub clip: &'a Clip,
    /// The shape's own fill: the bevel is lit from its colour, the
    /// extrusion takes it where `a:extrusionClr` names none, and a solid
    /// one shades a projected face.
    pub fill: &'a FillSpec,
    /// The shape's line, which the solid is raised with.
    pub line: Option<Line>,
    pub width: f64,
    pub height: f64,
}

impl ThreeD {
    /// The map turning a face `w` by `h` (and its text) as the camera sees
    /// it: what the shape's text is drawn under, after the scene's own
    /// items. `None` when the camera shows the face as it is.
    pub(crate) fn face_transform(&self, w: f64, h: f64) -> Option<Affine> {
        let projection = Projection::of(&self.scene, self.placing, w, h);
        let front = projection.shows_front();
        if projection.is_perspective() || !front {
            Some(Affine::new(projection.plane_matrix(
                w,
                h,
                self.plane(front),
            )))
        } else {
            projection.face_matrix(w, h).map(Affine::new)
        }
    }

    /// Whether the shape is a solid: it has a depth, a bevel or a contour,
    /// and not only a camera and lights.
    pub(crate) fn is_solid(&self) -> bool {
        let s = &self.shape;
        s.extrusion > 0.0
            || s.contour_width > 0.0
            || s.bevel_top.is_some()
            || s.bevel_bottom.is_some()
    }

    /// How far the extrusion and both bevels reach behind the face.
    fn depth(&self) -> f64 {
        let s = &self.shape;
        s.extrusion
            + s.bevel_top.as_ref().map_or(0.0, |b| b.height)
            + s.bevel_bottom.as_ref().map_or(0.0, |b| b.height)
    }

    /// The plane of the face the camera sees: the front, or the back as
    /// far back as the extrusion and both bevels reach.
    fn plane(&self, front: bool) -> f64 {
        if front { 0.0 } else { -self.depth() }
    }
}

/// `face`, the items painting the flat `path` (its fill in `fill`) in a box `w` by `h` px,
/// drawn inside `three_d`'s scene: the sides behind it, the face lit, its bevel over it. For
/// a drawing that is no shape, such as a chart's 3D bubble.
pub(crate) fn lit_face(
    three_d: &ThreeD,
    path: &Path,
    fill: &FillSpec,
    (width, height): (f64, f64),
    face: Vec<Item>,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, DrawError> {
    let clip = Clip {
        path: path.clone(),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    };
    let paths = [path];
    let outline = Outline {
        paths: &paths,
        strokes: &paths,
        clip: &clip,
        fill,
        line: None,
        width,
        height,
    };
    let scene = scene(three_d, &outline, solids)?;
    let mut out = scene.behind;
    let mut inner = clipped(lit(face, scene.face_shade)?, scene.face_clip);
    inner.extend(scene.over);
    match scene.face_transform {
        Some(transform) if !inner.is_empty() => {
            let mut group = Group::new(inner);
            group.transform = transform;
            out.push(Item::Group(group));
        }
        _ => out.extend(inner),
    }
    Ok(out)
}

/// The scene `three_d` adds around a face whose geometry is `outline`: the lit face alone where
/// its planes are more than `solids` has left.
pub(crate) fn scene(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    solids: &mut Solids<'_>,
) -> Result<Scene, DrawError> {
    let mut out = Scene::default();
    if outline.paths.is_empty() {
        return Ok(out);
    }
    let (width, height) = (outline.width, outline.height);
    let projection = Projection::of(&three_d.scene, three_d.placing, width, height);
    let shape = &three_d.shape;
    let depth = three_d.depth();
    let lighting = Lighting::new(
        &three_d.scene.rig,
        &three_d.scene.direction,
        &shape.material,
    )
    .turned(three_d.scene.rig_rotation.as_ref());
    let lighting = if depth > 0.0 {
        lighting
    } else {
        lighting.without_depth()
    };

    let front = projection.shows_front();
    let base = fill_colour(outline.fill)
        .unwrap_or_else(|| ResolvedColor::opaque(Rgb::new(0x9E, 0x9E, 0x9E)));
    let plane = three_d.plane(front);
    // The rig turns with the shape: a face turned by 30 or 40 degrees kept
    // the colour it has seen straight on, so every surface is lit by its
    // own direction in the shape's space, and seen from the eye's
    // direction there, which moves only the specular lobes.
    let view = projection.view_at([0.0, 0.0, plane]);
    out.face_shade = Some(surface_shade(&lighting, front, view));
    out.face_transform = three_d.face_transform(width, height);
    let in_depth = projection.turns_depth();
    // A camera that moves depth shows both bevels, another the seen face's alone.
    let bevels = [
        shape.bevel_top.as_ref().filter(|_| in_depth || front),
        shape.bevel_bottom.as_ref().filter(|_| in_depth || !front),
    ];
    let bevelled = bevels.iter().any(Option::is_some);
    let Some(cut) = Cut::of(three_d, outline, bevelled, in_depth, solids)? else {
        return Ok(out);
    };
    if !solids.take(budget::planes(
        three_d,
        &cut,
        bevels,
        in_depth,
        outline.line.is_some(),
    )) {
        return Ok(out);
    }
    if in_depth {
        raised(
            three_d,
            outline,
            &projection,
            &lighting,
            base,
            &cut,
            &mut out,
        )?;
    } else {
        flat(
            three_d,
            outline,
            &projection,
            &lighting,
            base,
            &cut,
            &mut out,
        )?;
    }
    Ok(out)
}

/// The outline of a solid as closed polygons.
struct Cut {
    /// The shape's edge, which the face covers.
    polygons: Vec<Polygon>,
    /// What the sides run along: the edge moved out to the outer side of the shape's line.
    solid: Vec<Polygon>,
    /// What the bevels are drawn along, finer; none without a bevel.
    fine: Vec<Polygon>,
    /// What the contour follows: in depth, and along the outer side of a line, finer. None for a
    /// solid seen straight on whose contour runs along the shape's own edge.
    strokes: Vec<Polygon>,
}

impl Cut {
    /// `outline` cut for a solid that is `bevelled`, or `raised` in depth; `None` where `solids`
    /// has fewer planes left than the cutting is worth. What it was worth is taken from them.
    fn of(
        three_d: &ThreeD,
        outline: &Outline<'_>,
        bevelled: bool,
        raised: bool,
        solids: &mut Solids<'_>,
    ) -> Result<Option<Self>, DrawError> {
        let Some(mut cutting) = solids.cutting() else {
            return Ok(None);
        };
        let Some(cut) = Self::within(three_d, outline, bevelled, raised, &mut cutting)? else {
            solids.refuse();
            return Ok(None);
        };
        solids.cut(&cutting);
        Ok(Some(cut))
    }

    fn within(
        three_d: &ThreeD,
        outline: &Outline<'_>,
        bevelled: bool,
        raised: bool,
        cutting: &mut Cutting,
    ) -> Result<Option<Self>, DrawError> {
        let Some(polygons) = polygons::polygons(outline.paths, cutting)?
            .filter(|polygons| outline.moves(polygons, cutting))
        else {
            return Ok(None);
        };
        let solid = outline.solid(&polygons);
        let fine = if bevelled {
            bevel_outline(outline, cutting)?
        } else {
            Some(Vec::new())
        };
        let strokes = if raised {
            polygons::polygons(outline.strokes, cutting)?
        } else if three_d.shape.contour_width > 0.0 && outline.reaches_out() {
            outline.fine(outline.strokes, cutting)?
        } else {
            Some(Vec::new())
        };
        let strokes = strokes
            .filter(|strokes| outline.moves(strokes, cutting))
            .map(|strokes| outline.outer_side(&strokes));
        Ok(fine.zip(strokes).map(|(fine, strokes)| Self {
            polygons,
            solid,
            fine,
            strokes,
        }))
    }
}

/// The rest of a scene whose camera looks straight at the face: the sides as deep as the extrusion and both bevels, from
/// the face back, and the visible face's bevel flat on it.
fn flat(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    projection: &Projection,
    lighting: &Lighting,
    base: ResolvedColor,
    cut: &Cut,
    out: &mut Scene,
) -> Result<(), DrawError> {
    let polygons = cut.polygons.as_slice();
    let (width, height) = (outline.width, outline.height);
    let shape = &three_d.shape;
    let front = projection.shows_front();
    let plane = three_d.plane(front);
    let depth = three_d.depth();
    let view = projection.view_at([0.0, 0.0, plane]);
    if projection.view_varies() || !front {
        let path = sides::projected_path(polygons, projection, plane, width, height)?;
        let bare = outline.inside_line(polygons, outline.line.map_or(0.0, |l| l.outside));
        out.face_sheen = face_sheen(outline, &bare, projection, lighting, front, plane)?;
        // A legacy perspective camera draws the face where it is: only its
        // colour changes across it, so the geometry stays the face.
        if !projection.is_vanishing() {
            out.face_path = path;
            if let Some(fill) = outline.beneath(polygons) {
                out.face_fill = sides::projected_path(&fill, projection, plane, width, height)?;
            }
        }
    }
    if depth > 0.0 {
        out.behind = sides::extrusion_sides(&Extrusion {
            polygons: &cut.solid,
            projection,
            lighting,
            colour: shape
                .extrusion_color
                .unwrap_or_else(|| outline.side_colour(base)),
            seen_through: outline.shows_through(),
            near: 0.0,
            depth,
            width,
            height,
        })?;
    }
    out.over.extend(contour_of(three_d, outline, cut)?);
    let bevel = if front {
        shape.bevel_top.as_ref()
    } else {
        shape.bevel_bottom.as_ref()
    };
    if let Some(bevel) = bevel {
        let light = BevelLight {
            bevel,
            colour: base,
            line: outline.line.as_ref(),
            lighting,
            max_width: outline.widest_bevel(),
            back: !front,
            view: if front { view } else { mirrored(view) },
        };
        let clip = outline.solid_clip(&cut.fine)?;
        if let Some(band) = bevel::bevel(&cut.fine, &light, &clip)? {
            out.over.push(band.item);
            // A clear line lies over the page past the fill, not over the
            // face below it.
            if lighting.translucent() || outline.shows_through() {
                let clip = smooth_clip(band.inner);
                out.projected_clip = Some(match out.face_transform {
                    Some(turn) => smooth_clip(clip.path.transformed(turn)),
                    None => clip.clone(),
                });
                out.face_clip = Some(clip);
            }
        }
    }
    Ok(())
}

/// The rest of a scene whose camera moves depth on the page (turned,
/// perspective, oblique or legacy perspective), built as PowerPoint 16.114
/// builds the solid (probe documents `tbevdepth` and `tbevcams`): a top
/// bevel rises from the outline, as far behind the face as it is high, to
/// the face; the sides run from there as deep as the extrusion; a bottom
/// bevel closes them to the back face. A bevel alone draws no side: a
/// matte square with a 20 pt bevel and no extrusion seen from (0, 45)
/// ended at its outline on the far side, where sides as deep as the
/// bevel drew 10 px past it, and its near edge lay where the bevel's
/// profile bulges at that depth.
fn raised(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    projection: &Projection,
    lighting: &Lighting,
    base: ResolvedColor,
    cut: &Cut,
    out: &mut Scene,
) -> Result<(), DrawError> {
    let polygons = cut.polygons.as_slice();
    let (width, height) = (outline.width, outline.height);
    let shape = &three_d.shape;
    let front = projection.shows_front();
    let plane = three_d.plane(front);
    let top = shape.bevel_top.as_ref().map_or(0.0, |b| b.height);
    let extrusion = shape.extrusion;
    let mut pieces = Vec::new();
    if extrusion > 0.0 {
        pieces.extend(sides::extrusion_pieces(&Extrusion {
            polygons: &cut.solid,
            projection,
            lighting,
            colour: shape
                .extrusion_color
                .unwrap_or_else(|| outline.side_colour(base)),
            seen_through: outline.shows_through(),
            near: -top,
            depth: extrusion,
            width,
            height,
        })?);
    }
    let mut face_inner = None;
    for (bevel, back, outer, inner) in [
        (shape.bevel_top.as_ref(), false, -top, 0.0),
        (
            shape.bevel_bottom.as_ref(),
            true,
            -top - extrusion,
            -three_d.depth(),
        ),
    ] {
        let Some(bevel) = bevel else { continue };
        let view = projection.view_at([0.0, 0.0, inner]);
        let light = BevelLight {
            bevel,
            colour: base,
            line: outline.line.as_ref(),
            lighting,
            max_width: outline.widest_bevel(),
            back,
            view: if back { mirrored(view) } else { view },
        };
        let at = Raised {
            projection,
            centre: (width / 2.0, height / 2.0),
            outer,
            inner,
        };
        if let Some(band) = bevel::raised_bevel(&cut.fine, &light, &at)? {
            pieces.extend(band.pieces);
            if back != front {
                face_inner = Some((band.inner, band.inner_polygons, light.width()));
            }
        }
    }
    out.behind = sides::painted(pieces);
    let face_polygons = face_inner
        .as_ref()
        .map_or(polygons, |(_, p, _)| p.as_slice());
    if projection.view_varies() || !front {
        // A face with a line is stroked along the shape's own edge and cut
        // to the part inside the bevel, one without is that part.
        let edge = if outline.line.is_some() {
            polygons
        } else {
            face_polygons
        };
        let path = |p: &[Polygon]| sides::projected_path(p, projection, plane, width, height);
        let within = face_inner
            .as_ref()
            .map_or(outline.line.map_or(0.0, |l| l.outside), |(.., width)| {
                *width
            });
        let bare = outline.inside_line(face_polygons, within);
        out.face_sheen = face_sheen(outline, &bare, projection, lighting, front, plane)?;
        // A legacy perspective camera draws the face where it is.
        if !projection.is_vanishing() {
            out.face_path = path(edge)?;
            if let Some(fill) = outline.beneath(polygons) {
                out.face_fill = path(&fill)?;
            }
            if outline.line.is_some() && face_inner.is_some() {
                out.projected_clip = path(face_polygons)?.map(smooth_clip);
            }
        }
    }
    if let Some((inner, ..)) = face_inner {
        out.face_clip = Some(smooth_clip(inner));
    }
    // The contour follows the outline where it lies in depth: in front of
    // the top bevel's edge, or of the back's from behind. PowerPoint drew
    // an oblique contour round the sheared outline, not over the bevel on
    // the face.
    let edge = if front { -top } else { -top - extrusion };
    if let Some(path) = sides::projected_path(&cut.strokes, projection, edge, width, height)? {
        out.behind.extend(contour(three_d, &[&path])?);
    }
    Ok(())
}

/// The outline a bevel is drawn along. A bevel's strip along each
/// flattened edge is lit as one plane, so a curve is flattened finely
/// enough that neighbouring strips turn by at most about 2 degrees on a
/// circle as wide as the shape's shorter side; at the outline's own
/// tolerance a domed 3D bubble showed its strips as facets.
fn bevel_outline(
    outline: &Outline<'_>,
    cutting: &mut Cutting,
) -> Result<Option<Vec<Polygon>>, DrawError> {
    let fine = outline.fine(outline.paths, cutting)?;
    Ok(fine
        .filter(|fine| outline.moves(fine, cutting))
        .map(|fine| outline.solid(&fine)))
}

/// How many times the outline of a shape with a line is moved, out to the line's outer side, in to
/// its inner one or under it.
const MOVES: u64 = 4;

impl Outline<'_> {
    /// Takes from `cutting` what moving `polygons` along the shape's line takes: whether it was
    /// left. An outline moves away from the solid, so each is held against all the others.
    fn moves(&self, polygons: &[Polygon], cutting: &mut Cutting) -> bool {
        self.line.is_none() || cutting.look(polygons, MOVES)
    }

    /// The outline of the solid raised over `polygons`.
    fn solid(&self, polygons: &[Polygon]) -> Vec<Polygon> {
        match &self.line {
            Some(line) => body::solid(polygons, line),
            None => polygons.to_vec(),
        }
    }

    /// `polygons` moved out to the outer side of the shape's line.
    fn outer_side(&self, polygons: &[Polygon]) -> Vec<Polygon> {
        match &self.line {
            Some(line) => body::grown(polygons, line.outside, line),
            None => polygons.to_vec(),
        }
    }

    /// Whether the solid ends outside the shape's edge, at its line's outer side.
    fn reaches_out(&self) -> bool {
        self.line.is_some_and(|line| line.outside > 0.0)
    }

    /// Whether the fill shows past the shape's edge under a clear line.
    fn shows_beneath(&self) -> bool {
        self.line
            .is_some_and(|line| line.is_clear() && line.filled && line.beneath() > 0.0)
    }

    /// The area the fill covers under a clear line, `polygons` moved out by
    /// as far as it reaches past the shape's edge; `None` where the line
    /// hides it or the shape has none.
    fn beneath(&self, polygons: &[Polygon]) -> Option<Vec<Polygon>> {
        let line = self.line.as_ref().filter(|_| self.shows_beneath())?;
        Some(body::grown(polygons, line.beneath(), line))
    }

    /// The colour of an extrusion that states none: the line's, the solid's
    /// outer surface, else the fill's (PowerPoint 16.114).
    fn side_colour(&self, fill: ResolvedColor) -> ResolvedColor {
        self.line.map_or(fill, |line| line.colour)
    }

    /// Whether the sides facing away show through the front: under a clear
    /// line.
    fn shows_through(&self) -> bool {
        self.line.is_some_and(|line| line.is_clear())
    }

    /// The part of the flat face inside the shape's line: `polygons`, which
    /// lie `within` px inside the solid's outline, moved in to the line's
    /// inner side.
    fn inside_line(&self, polygons: &[Polygon], within: f64) -> Vec<Polygon> {
        let by = self.line.map_or(0.0, |line| line.width) - within;
        if by <= 0.0 {
            return polygons.to_vec();
        }
        (0..polygons.len())
            .map(|k| bevel::inset_of(&polygons[k], body::facing(polygons, k), by).1)
            .collect()
    }

    /// `paths` flattened finely enough for a bevel ([`bevel_outline`]);
    /// `None` where that takes more than `cutting` has left.
    fn fine(
        &self,
        paths: &[&Path],
        cutting: &mut Cutting,
    ) -> Result<Option<Vec<Polygon>>, DrawError> {
        let radius = self.width.min(self.height) / 2.0;
        polygons::polygons_within(
            paths,
            (radius * BEVEL_TURN).clamp(MIN_TOLERANCE, polygons::TOLERANCE),
            cutting,
        )
    }

    /// The area the solid's front covers, `solid` being its outline.
    fn solid_clip(&self, solid: &[Polygon]) -> Result<Clip, DrawError> {
        let path = match &self.line {
            Some(line) if line.outside > 0.0 || !line.filled => polygons::path_of(solid)?,
            _ => None,
        };
        Ok(match path {
            Some(path) => Clip {
                path,
                ..self.clip.clone()
            },
            None => self.clip.clone(),
        })
    }

    /// The widest a bevel may be: half the solid's shorter side, and half
    /// the line of a shape raised as its line alone.
    fn widest_bevel(&self) -> f64 {
        let half = self.width.min(self.height) / 2.0;
        match &self.line {
            Some(line) if !line.filled => line.width / 2.0,
            Some(line) => half + line.outside,
            None => half,
        }
    }
}

/// `path` as a clip with smooth edges.
fn smooth_clip(path: Path) -> Clip {
    Clip {
        path,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    }
}

/// A solid face's colour across it where the eye's direction changes
/// over it, painted over `polygons`: the flat face inside the shape's line.
fn face_sheen(
    outline: &Outline<'_>,
    polygons: &[Polygon],
    projection: &Projection,
    lighting: &Lighting,
    front: bool,
    plane: f64,
) -> Result<Option<Item>, DrawError> {
    let FillSpec::Solid(colour) = outline.fill else {
        return Ok(None);
    };
    let (width, height) = (outline.width, outline.height);
    let Some(path) = sides::projected_path(polygons, projection, plane, width, height)? else {
        return Ok(None);
    };
    let face = Face {
        polygons,
        projection,
        lighting,
        front,
        plane,
        width: outline.width,
        height: outline.height,
    };
    sheen::face_sheen(&face, *colour, &path)
}

/// How far a flattened curve may stray, as a share of the radius, for its
/// edges to turn by 2 degrees: `1 - cos 1 degree`.
const BEVEL_TURN: f64 = 1.523e-4;

/// The finest a bevel's outline is flattened, in px.
const MIN_TOLERANCE: f64 = 0.004;

/// The shade of the face (the front, or the back seen from behind) seen
/// from `view`.
fn surface_shade(lighting: &Lighting, front: bool, view: Vec3) -> Shade {
    if front {
        lighting.shade_seen([0.0, 0.0, 1.0], view)
    } else {
        lighting.shade_back([0.0, 0.0, 1.0], mirrored(view))
    }
}

/// A direction reflected through the face's plane: how a back surface's
/// normal and view are handed to the back row.
const fn mirrored(v: Vec3) -> Vec3 {
    [v[0], v[1], -v[2]]
}

/// `items` (the face) lit by `shade`: each channel times its gain plus
/// what the lights add, computed in sRGB over the face's box grown by a
/// tenth each side, and its opacity times a translucent material's.
/// Items covering no area are left unlit.
fn lit(items: Vec<Item>, shade: Option<Shade>) -> Result<Vec<Item>, DrawError> {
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
fn clipped(items: Vec<Item>, clip: Option<Clip>) -> Vec<Item> {
    match clip {
        Some(clip) if !items.is_empty() => {
            let mut group = Group::new(items);
            group.clip = Some(clip);
            vec![Item::Group(group)]
        }
        _ => items,
    }
}

/// The contour of a face seen straight on, along the outline of its solid, which `cut` holds.
fn contour_of(three_d: &ThreeD, outline: &Outline<'_>, cut: &Cut) -> Result<Vec<Item>, DrawError> {
    if !outline.reaches_out() {
        return contour(three_d, outline.strokes);
    }
    match polygons::path_of(&cut.strokes)? {
        Some(path) => contour(three_d, &[&path]),
        None => Ok(Vec::new()),
    }
}

/// The contour: each stroked path of the geometry stroked at the contour's
/// width in its colour (black where it names none), unfilled.
fn contour(three_d: &ThreeD, strokes: &[&Path]) -> Result<Vec<Item>, DrawError> {
    let width = three_d.shape.contour_width;
    if width <= 0.0 {
        return Ok(Vec::new());
    }
    let colour = three_d
        .shape
        .contour_color
        .map_or_else(|| ResolvedColor::opaque(Rgb::new(0, 0, 0)), bevel::opaque);
    strokes
        .iter()
        .map(|path| {
            Ok(Item::Path(PathItem::stroked(
                (*path).clone(),
                Stroke::new(Paint::Solid(colour), width)?,
            )))
        })
        .collect()
}

/// The shape's own fill colour, what a bevel is lit from and an
/// extrusion defaults to: a solid fill's colour, a gradient's first stop
/// as stated.
fn fill_colour(fill: &FillSpec) -> Option<ResolvedColor> {
    match fill {
        FillSpec::Solid(colour) => Some(*colour),
        FillSpec::Gradient(gradient) => gradient.stops.first().map(|stop| stop.color),
        _ => None,
    }
}

impl ThreeD {
    /// Where a shadow of the shape `w` by `h` is drawn: the map laying the
    /// flat shadow, in the shape's box, on the backdrop plane as the camera
    /// sees it, or `None` when the plane faces away from the camera, which
    /// draws no shadow. The plane passes through the shape's top-left
    /// corner moved by the backdrop's anchor, at the anchor's depth, or
    /// without a backdrop at the back of the shape's depth facing the
    /// viewer; the shadow's downward axis lies along `up` and its across
    /// axis along `up × norm`.
    ///
    /// Measured in PowerPoint 16.114 (`three-d-placement`, `shadow`): an
    /// anchor of one inch across or down moved the shadow 96 px, an `up`
    /// along `x`, `-x` or `-y` turned it about the shape's top-left corner
    /// by a quarter turn either way or a half turn, a plane tilted 45
    /// degrees drew it 0.707 times as tall under `orthographicFront`, one
    /// facing away drew none, and under `perspectiveFront` a shape 1 inch
    /// deep drew its shadow as small as a backdrop anchored 1 inch behind.
    pub(crate) fn shadow_plane(&self, w: f64, h: f64) -> Option<Affine> {
        let backdrop = self.scene.backdrop;
        let (anchor, norm, up) = match backdrop {
            Some(b) => (b.anchor, b.norm, b.up),
            None => ([0.0, 0.0, -self.depth()], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        };
        let n = unit(norm)?;
        let along = light::dot(up, n);
        let y = unit([
            up[0] - along * n[0],
            up[1] - along * n[1],
            up[2] - along * n[2],
        ])?;
        let x = cross(y, n);
        let projection = Projection::of(&self.scene, self.placing, w, h);
        let origin = [anchor[0] - w / 2.0, anchor[1] - h / 2.0, anchor[2]];
        if !projection.faces_viewer_at(n, origin) {
            return None;
        }
        let at = |u: f64, v: f64| {
            let p = [
                origin[0] + u * x[0] + v * y[0],
                origin[1] + u * x[1] + v * y[1],
                origin[2] + u * x[2] + v * y[2],
            ];
            let (px, py) = projection.project(p);
            (px + w / 2.0, py + h / 2.0)
        };
        Some(Affine::new(fit_corners(at, w, h)))
    }
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = light::dot(v, v).sqrt();
    (len > f64::EPSILON).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The affine map (`a b c d e f`) nearest, by least squares over the four
/// corners of a box `w` by `h`, to `at`: exact where `at` is affine.
// The matrix entries keep the names SVG gives them.
#[allow(clippy::many_single_char_names)]
fn fit_corners(at: impl Fn(f64, f64) -> (f64, f64), w: f64, h: f64) -> [f64; 6] {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let corners = [(-cx, -cy), (cx, -cy), (cx, cy), (-cx, cy)];
    let mapped = corners.map(|(u, v)| at(u + cx, v + cy));
    let mean = |k: fn((f64, f64)) -> f64| mapped.iter().map(|&p| k(p)).sum::<f64>() / 4.0;
    let (mx, my) = (mean(|p| p.0), mean(|p| p.1));
    let along = |k: fn((f64, f64)) -> f64, axis: usize, span: f64| {
        if span <= f64::EPSILON {
            0.0
        } else {
            corners
                .iter()
                .zip(mapped)
                .map(|(&c, p)| if axis == 0 { c.0 } else { c.1 } * k(p))
                .sum::<f64>()
                / (4.0 * span * span)
        }
    };
    let (a, c) = (along(|p| p.0, 0, cx), along(|p| p.0, 1, cy));
    let (b, d) = (along(|p| p.1, 0, cx), along(|p| p.1, 1, cy));
    [a, b, c, d, mx - a * cx - c * cy, my - b * cx - d * cy]
}
