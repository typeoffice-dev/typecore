//! What a shape draws in its own box: its face, filled and outlined, flat or in a 3D scene.

use typecore_draw::kurbo::Shape as _;
use typecore_draw::{
    Affine, DrawError, EdgeMode, FillRule, Item, Paint, Path, PathBuilder, PathEl,
};

use super::face::{Align, Face, strokes_of};
use super::growth::growths;
use super::inset;
use super::painted::{painted, straight_end};
use crate::error::RenderError;
use crate::fill::rect_path::shape_path_pattern;
use crate::fill::{Notes, Placement};
use crate::geometry::{Drawn, Geometry};
use crate::renderer::Renderer;
use crate::spec::{FillSpec, GradientKind, OutlineSpec};
use crate::spec::{line::Compound, line::Join};
use crate::three_d::{self, Open, PictureLook, Solids, ThreeD};
use crate::transform::Frame;

/// How far outward of a true inset PowerPoint's PDF strokes a rectangle's
/// inset line: 3048 EMU, 1/300 inch, in pixels.
const INSET_OUTWARD_PX: f64 = 3048.0 / 9525.0;

/// How far apart, in px, the boxes of a line and of the solid it runs along may stand.
const SAME_BOX: f64 = 1e-3;

/// Whether the line along `strokes` runs along the edge of `solid`, so that it is raised with it,
/// and does not lie on its face alone.
fn runs_along(strokes: &[Path], solid: &Path) -> bool {
    let boxes = strokes.iter().map(|path| path.to_kurbo().bounding_box());
    let Some(lines) = boxes.reduce(|a, b| a.union(b)) else {
        return true;
    };
    let edge = solid.to_kurbo().bounding_box();
    let near = |a: f64, b: f64| (a - b).abs() <= SAME_BOX;
    near(lines.x0, edge.x0)
        && near(lines.y0, edge.y0)
        && near(lines.x1, edge.x1)
        && near(lines.y1, edge.y1)
}

/// What a shape's body is drawn from.
#[derive(Clone, Copy)]
pub(crate) struct BodyInput<'s> {
    pub frame: Frame,
    pub geometry: &'s Geometry,
    pub fill: &'s FillSpec,
    pub background: Option<&'s Paint>,
    /// `p:sp @useBgFill`: the shape paints the background's paint, or
    /// nothing over a picture background.
    pub use_background: bool,
    pub outline: Option<&'s OutlineSpec>,
    pub to_page: Option<Affine>,
    pub stroke_scale: f64,
    /// True when the shape's box lands axis-aligned on the page.
    pub axis_aligned: bool,
    /// The shape's 3D scene, drawn around its face.
    pub three_d: Option<&'s ThreeD>,
    /// Whether that scene neither raises nor lights nor turns it: what its shadows and its
    /// reflection show of it.
    pub flat: bool,
    /// The picture (`p:pic`) between the fill and the line of a solid.
    pub picture: Option<PictureLook<'s>>,
    /// True for a connector (`p:cxnSp`), whose line PowerPoint moves whole
    /// onto the pixel grid rather than side by side.
    pub connector: bool,
}

/// The items of a shape's body in its own box: its face, filled and
/// outlined.
pub(crate) fn body(
    r: &mut Renderer<'_>,
    input: &BodyInput<'_>,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let (w, h) = (input.frame.w, input.frame.h);
    let axis_aligned = input.axis_aligned && !input.flat;
    let paints_fill = input.use_background && input.background.is_some()
        || input.picture.is_some()
        || !matches!(input.fill, FillSpec::None);
    let solid_body = input.three_d.is_some_and(ThreeD::is_solid);
    let raised = match solid_body {
        true => input.geometry.raised(w, h, paints_fill)?,
        false => Vec::new(),
    };
    let ended = raised.iter().any(three_d::has_ends);
    let whole_line = input
        .outline
        .filter(|_| solid_body)
        .map(|line| three_d::whole(line, ended));
    let outline = whole_line.as_ref().or(input.outline);
    // A rectangle's dash pattern starts at its top-left corner and runs
    // clockwise, as its geometry's path does, in PowerPoint 16.114's drawing
    // and its PDF alike (`testing/powerpoint-probes/axis-edges`, `remaining`).
    // In a 3D scene the paths it extrudes make one solid, the others lie
    // flat on its face.
    let line = outline.map(|line| (line, input.stroke_scale));
    let mut open = None;
    // What its paths bound where a solid without a line fills all of it.
    let mut whole = None;
    let (drawn, solid) = match input.three_d {
        Some(_) => {
            let mut solids = Solids {
                work: &mut r.solids,
                notes,
            };
            if ended && paints_fill {
                whole = three_d::bounded(&raised, &mut solids)?;
            }
            if let Some(line) = line.filter(|_| ended) {
                let defaults = &r.drawing_defaults;
                open = match whole.take() {
                    Some(outline) => painted(input.geometry, (w, h), true, Some(line), defaults)?
                        .map(|shown| Open::bounded(outline, line, shown)),
                    // A straight line bounds nothing.
                    None => Open::line(&raised, line, defaults, &mut solids)?,
                };
            }
            let extruded = match &whole {
                Some(_) => None,
                None => input
                    .geometry
                    .drawn_extruded(w, h, paints_fill, &mut solids)?,
            };
            match (&whole, extruded) {
                (Some(whole), _) => (Drawn::Single(whole.clone()), None),
                (None, Some((drawn, solid))) => (drawn, Some(solid)),
                (None, None) => (input.geometry.drawn(w, h, paints_fill)?, None),
            }
        }
        None => (input.geometry.drawn(w, h, paints_fill)?, None),
    };
    // A flipped shape in a 3D scene shows the scene of its mirrored outline,
    // lit and seen as the unflipped one: PowerPoint 16.114 drew a flipped
    // rectangle under `isometricTopUp` and `obliqueTopRight` pixel for pixel
    // as the unflipped one (`testing/powerpoint-probes/three-d-placement`,
    // `turn`), and a picture on it mirrored with it
    // (`testing/powerpoint-probes/three-d-kinds`, `pictures`).
    let flip = match input.three_d {
        Some(_) => input.frame.flip(),
        None => Affine::IDENTITY,
    };
    // PowerPoint's PDF strokes a rectangle's inset line on the rectangle
    // inset by half the line's width less 3048 EMU (1/300 inch), at the
    // stated width (`testing/powerpoint-probes/axis-edges`, `outlines`): the
    // line is drawn there, uncut, over the fill of the whole rectangle, and a
    // thin one reaches outside the edge. Its own drawing places each side on
    // whole device pixels inside the edge (`EdgeMode::Inset`), a compound
    // line a whole pixel further in (`EdgeMode::InsetCompound`), which the
    // raster follows. In a 3D scene the camera leaves upright, PowerPoint
    // draws one line on the same path into the scene's raster
    // (`EdgeMode::SceneInset`); another 3D scene keeps the line cut to inside
    // the rectangle.
    let upright_scene = axis_aligned
        && input
            .three_d
            .is_some_and(|t| t.face_transform(w, h).is_none());
    let inset_line = match outline {
        Some(o)
            if o.inset
                && input.geometry.plain_rect
                && (input.three_d.is_none()
                    || (upright_scene && !solid_body && o.compound == Compound::Single)) =>
        {
            let by = o.width * input.stroke_scale / 2.0 - INSET_OUTWARD_PX;
            let path = rect_from_bottom_left(w - 2.0 * by, h - 2.0 * by)?;
            Some(Drawn::Single(path.transformed(Affine::translate(by, by))))
        }
        // Other geometry with no 3D scene: the line on the geometry moved in
        // by half its width, single or compound (`EdgeMode::InsetShape`).
        Some(o) if o.inset && input.three_d.is_none() => match &drawn {
            Drawn::Single(path) => {
                let half = o.width * input.stroke_scale / 2.0;
                inset::moved_in(path, half, &mut r.solids).map(Drawn::Single)
            }
            Drawn::Layers { .. } => None,
        },
        _ => None,
    };
    let placement = Placement {
        size: Some((w, h)),
        rotation: input.frame.rotation,
        to_page: input.to_page.map(|to_page| to_page.then(flip)),
        tiled_in: None,
    };
    // A `path="shape"` gradient is rings of the shape's own outline, where
    // it is one path and turns with the shape.
    let rings = match (input.fill, &drawn) {
        (FillSpec::Gradient(g), Drawn::Single(path))
            if g.kind == GradientKind::Shape
                && (g.rotate_with_shape || input.frame.rotation == 0.0) =>
        {
            shape_path_pattern(g, path, (w, h))?
        }
        _ => None,
    };
    let background = match (&rings, input.use_background) {
        (Some(paint), _) => Some(paint.clone()),
        (None, true) => input.background.cloned(),
        (None, false) => None,
    };
    let unfilled = FillSpec::None;
    // A face the camera turns is not axis-aligned on the page.
    let on_axis = axis_aligned
        && input
            .three_d
            .is_none_or(|t| t.face_transform(w, h).is_none());
    let crisp = input.geometry.plain_rect && on_axis;
    // PowerPoint draws crisp every straight side along an axis of a shape
    // that lands axis-aligned on the page, turned by a quarter or a half
    // too, whatever its geometry, and its curves and slanted sides
    // anti-aliased at the rounded width; a connector's line it moves whole
    // (`testing/powerpoint-probes/axis-edges`). An inset line it places by a
    // rule of its own, drawn as its PDF states.
    // A shape in a 3D scene PowerPoint renders on whole pixels of its own,
    // its line, inset or not, about its edge at the stated width.
    let outline_edges = match (
        on_axis && !outline.is_some_and(|o| o.inset),
        input.connector,
    ) {
        _ if on_axis && input.three_d.is_some() => EdgeMode::Scene,
        (true, false) => EdgeMode::Crisp,
        (true, true) => EdgeMode::Anchored,
        (false, _) => EdgeMode::Smooth,
    };
    // PowerPoint evaluates the geometry of a crisp outline in the box it
    // moves onto the pixel grid; a geometry that does not stretch with its
    // box is laid out a unit wider and taller beside it, so the raster can
    // lay it out there (`testing/powerpoint-probes/axis-edges`, `remaining`).
    let growth = if outline_edges == EdgeMode::Crisp && !input.geometry.plain_rect {
        growths(
            &drawn,
            &input.geometry.drawn(w + 1.0, h, paints_fill)?,
            &input.geometry.drawn(w, h + 1.0, paints_fill)?,
            (w, h),
        )
    } else {
        Vec::new()
    };
    let clip = match whole {
        Some(whole) => whole,
        None => input.geometry.clip(w, h)?,
    };
    // A solid's bevel is drawn over the part of its line it covers, so an
    // inset line lies under it with the rest of the face. A straight line
    // bounds nothing it could keep to the inside of.
    let align = if inset_line.is_some()
        || outline_edges == EdgeMode::Scene && !solid_body
        || straight_end(&strokes_of(&drawn)).is_some()
    {
        Align::Centre
    } else {
        Align::of(outline)
    };
    let along = match (&drawn, &solid) {
        (Drawn::Layers { strokes, .. }, Some(solid)) => runs_along(strokes, solid),
        _ => true,
    };
    let raised_line = outline
        .filter(|_| solid_body && along)
        .and_then(|o| three_d::Line::of(o, input.stroke_scale, paints_fill));
    let face = Face {
        // A shape showing a picture background paints nothing of its own.
        fill: if input.use_background {
            &unfilled
        } else {
            input.fill
        },
        background: background.as_ref(),
        outline: if inset_line.is_some() { None } else { outline },
        placement,
        stroke_scale: input.stroke_scale,
        drawing_defaults: r.drawing_defaults,
        crisp,
        outline_edges,
        align,
        clip,
        growth: &growth,
        sampled_line: outline_edges != EdgeMode::Scene,
    };
    let shown = three_d::Shown {
        picture: input.picture,
        flip,
        open: open.as_ref(),
    };
    let mut items = match input.three_d {
        Some(_) if input.flat => three_d::unraised(&face, &drawn, shown, &mut r.list, notes)?,
        Some(scene) => three_d::composed(
            scene,
            &face,
            &drawn,
            &three_d::Solid {
                outline: solid.as_ref(),
                fill: input.fill,
                line: raised_line,
            },
            shown,
            &mut r.list,
            &mut Solids {
                work: &mut r.solids,
                notes,
            },
        )?,
        None => face.items(&drawn, &mut r.list, notes)?,
    };
    if let Some(line) = inset_line {
        // PowerPoint 16.114 draws a compound inset line's corners square,
        // whatever join it states (`testing/powerpoint-probes/axis-edges`,
        // `remaining`).
        let mitred = input
            .outline
            .filter(|o| o.compound != Compound::Single)
            .map(|o| OutlineSpec {
                join: Some(Join::Miter),
                ..o.clone()
            });
        let inset_edges = match outline {
            _ if upright_scene => EdgeMode::SceneInset,
            _ if !on_axis => EdgeMode::Smooth,
            // A single line on convex geometry is fitted by its own box, as
            // a rectangle's is; on geometry with a corner bending in, and a
            // compound line on any, by the frame, a pixel further in
            // (`residue3`).
            Some(o) if !input.geometry.plain_rect => match &drawn {
                Drawn::Single(path)
                    if o.compound == Compound::Single && !inset::has_concave_corner(path) =>
                {
                    EdgeMode::Inset
                }
                _ => EdgeMode::InsetShape,
            },
            Some(o) if o.compound != Compound::Single => EdgeMode::InsetCompound,
            _ => EdgeMode::Inset,
        };
        let face = Face {
            fill: &unfilled,
            background: None,
            outline: mitred.as_ref().or(outline),
            crisp: false,
            outline_edges: inset_edges,
            align: Align::Centre,
            ..face
        };
        items.extend(face.items(&line, &mut r.list, notes)?);
    }
    // A picture's own paths keep the rules its file states.
    if input.geometry.preset().is_none() && input.picture.is_none() {
        fill_custom_geometry(&mut items);
    }
    Ok(items)
}

/// What the shape of `input` shows flat in its scene, which its shadows and its reflection there are
/// cast from. What the shape leaves out it has noted already.
pub(crate) fn flat_body(
    r: &mut Renderer<'_>,
    input: &BodyInput<'_>,
) -> Result<Vec<Item>, RenderError> {
    let flat = BodyInput {
        flat: true,
        ..*input
    };
    body(r, &flat, &mut Notes::new())
}

/// The rule that fills a path of a custom geometry: even-odd for a path of several subpaths, as
/// PowerPoint fills it (`testing/powerpoint-probes/path-validity`), so a subpath inside another
/// is a hole whichever way it runs. A path of one subpath keeps the non-zero rule, which paints
/// the same pixels wherever its outline does not cross itself, and so does a preset's path.
fn custom_rule(path: &Path) -> FillRule {
    let subpaths = path
        .elements()
        .iter()
        .filter(|el| matches!(el, PathEl::MoveTo(_)))
        .count();
    if subpaths > 1 {
        FillRule::EvenOdd
    } else {
        FillRule::NonZero
    }
}

/// `items`, the face of a custom geometry, with each fill on the rule of its path.
fn fill_custom_geometry(items: &mut [Item]) {
    for item in items {
        match item {
            Item::Path(path) => {
                if let Some(fill) = path.fill.as_mut() {
                    fill.rule = custom_rule(&path.path);
                }
            }
            Item::Group(group) => fill_custom_geometry(&mut group.items),
            Item::Warp(warp) => fill_custom_geometry(&mut warp.source_mut().items),
            Item::Glyphs(_) | Item::Picture(_) => {}
        }
    }
}

/// A rectangle traced from its bottom-left corner up its left side, then
/// clockwise round the rest, which keeps a compound line's sides in place.
fn rect_from_bottom_left(w: f64, h: f64) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    b.move_to(0.0, h)
        .line_to(0.0, 0.0)
        .line_to(w, 0.0)
        .line_to(w, h)
        .close();
    b.finish()
}
