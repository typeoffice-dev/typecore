//! A shape's geometry as display list paths in its own `w` by `h` pixel box.
//!
//! A preset (`a:prstGeom`) or a custom geometry (`a:custGeom`) is evaluated
//! in EMU, where the standard's integer rounding applies, and scaled to
//! pixels. Each path keeps its own `@fill` mode and `@stroke` flag: a shape
//! painting a fill draws every filled path before it strokes any
//! (PowerPoint draws `chartX`'s cross over its box, preset-shapes.pptx slide
//! 4), and the four shaded modes draw the fill under a white or black
//! overlay of the mode's strength (SlideGlance 1's `geometry/mod.rs`).

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, DrawError, Path, PathBuilder, Point, Rect};
use typecore_model::geometry::{
    self, Definition, GeometryPath, PathCommand, PathFill, ShapeSketch,
};
use typecore_model::schema::a;

use crate::page_work::PageWork;
use crate::polygons::even_odd;
use crate::three_d::{Solids, has_ends};
use crate::units::EMU_PER_PX;

/// The overlay a shaded path fill mode paints over the shape's own fill.
/// Measured in PowerPoint for Mac 16.113 on the `can` and `cube` presets
/// over `FFC000` and `5B9BD5`: `lighten` drew the can's top at 40 per cent
/// white, `lightenLess` the cube's top at 20 per cent white and
/// `darkenLess` its side at 20 per cent black. `darken` was not among the
/// measured presets and mirrors `lighten`.
fn shade(mode: PathFill) -> Option<ResolvedColor> {
    let (level, alpha) = match mode {
        PathFill::Lighten => (255, 0.4),
        PathFill::LightenLess => (255, 0.2),
        PathFill::Darken => (0, 0.4),
        PathFill::DarkenLess => (0, 0.2),
        PathFill::None | PathFill::Norm => return None,
    };
    Some(ResolvedColor::new(Rgb::new(level, level, level), alpha))
}

/// What PowerPoint draws as nothing a custom geometry with a path command outside an open
/// subpath ([`Definition::draws_nothing`]).
pub const UNDRAWN_GEOMETRY: &str = "a custom geometry with a path command outside an open subpath";

/// The parts ([`geometry::stated_parts`]) the geometries of one page are evaluated from together:
/// more than the largest part states, so only a geometry many elements inherit reaches it.
pub(crate) const PAGE_PARTS: u64 = 1 << 21;

pub(crate) const GEOMETRY_PAST_PAGE: &str =
    "a geometry past the most path commands of a page, drawn as its box";

/// One path of a geometry in pixels, with what it draws.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryPart {
    pub path: Path,
    pub fill: PathFill,
    pub stroke: bool,
    /// `@extrusionOk`: whether a 3D scene extrudes the path.
    pub extruded: bool,
}

/// What a shape's geometry draws, in the order it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    /// One path filled and stroked as the shape is.
    Single(Path),
    /// Every filled path first, each with the overlay its shaded mode
    /// paints over the fill, then every stroked path, unfilled.
    Layers {
        fills: Vec<(Path, Option<ResolvedColor>)>,
        strokes: Vec<Path>,
    },
}

impl Drawn {
    /// Every path mapped by `at`.
    pub fn transformed(self, at: Affine) -> Self {
        match self {
            Self::Single(path) => Self::Single(path.transformed(at)),
            Self::Layers { fills, strokes } => Self::Layers {
                fills: fills
                    .into_iter()
                    .map(|(path, overlay)| (path.transformed(at), overlay))
                    .collect(),
                strokes: strokes.into_iter().map(|p| p.transformed(at)).collect(),
            },
        }
    }
}

/// A shape's geometry: its definition with its adjust values, or the
/// rectangle a shape stating none, or naming a preset the standard does not
/// define, falls back to.
#[derive(Clone, Debug)]
pub struct Geometry {
    definition: Option<(Definition, BTreeMap<String, f64>)>,
    /// True for the `rect` preset and the fallback: a plain rectangle the
    /// shape draws with crisp edges when it lands axis-aligned.
    pub plain_rect: bool,
}

/// The path a sketch generates in place of a custom geometry (`ask:lineSketchStyleProps`
/// in the line of `sp_pr`, storing a geometry) for an element `w` by `h` pixels; `None` when
/// the line states no sketch or the sketch stores no geometry. PowerPoint 16.114 draws a shape
/// or a picture whose own geometry is custom along this path, whatever paths the custom
/// geometry holds (`testing/powerpoint-probes/sketched-outlines`, `sk-draw`, `sk-picture`).
pub fn sketched(sp_pr: &a::ShapeProperties, w: f64, h: f64) -> Option<Geometry> {
    let whole_emu = |px: f64| (px * EMU_PER_PX).round() as i64;
    // A sketch the generator refuses (`SketchRefusal`) draws the custom geometry as written.
    let sketched = ShapeSketch::of(sp_pr)?
        .sketched(sp_pr, whole_emu(w), whole_emu(h))
        .ok()?;
    Some(Geometry::defined(
        geometry::custom(&sketched.to_custom_geometry()),
        BTreeMap::new(),
    ))
}

impl Geometry {
    /// The geometry a shape-properties geometry choice states; `None` is the
    /// fallback rectangle.
    pub fn of(choice: Option<&a::ShapePropertiesChoiceChoice>) -> Self {
        let definition = choice.and_then(geometry::of_choice);
        let plain_rect = match &definition {
            None => true,
            Some((def, _)) => def.name == "rect",
        };
        Self {
            definition,
            plain_rect,
        }
    }

    /// The geometry `choice` states where the parts it is evaluated from are left in `parts`,
    /// which they are taken from; the fallback rectangle and `false` where they are not.
    pub(crate) fn within(
        parts: &mut PageWork,
        choice: Option<&a::ShapePropertiesChoiceChoice>,
    ) -> (Self, bool) {
        let held = parts.take(choice.map_or(0, geometry::stated_parts) as u64);
        (Self::of(choice.filter(|_| held)), held)
    }

    /// The geometry `definition` draws with the adjust values `adjust`.
    pub fn defined(definition: Definition, adjust: BTreeMap<String, f64>) -> Self {
        let plain_rect = definition.name == "rect";
        Self {
            definition: Some((definition, adjust)),
            plain_rect,
        }
    }

    /// True when PowerPoint draws neither the fill nor the line of a shape of this geometry
    /// ([`Definition::draws_nothing`]); false for the fallback rectangle.
    pub fn draws_nothing(&self) -> bool {
        self.definition
            .as_ref()
            .is_some_and(|(def, _)| def.draws_nothing())
    }

    /// Whether a 3D scene raises any path of the geometry ([`Definition::extrudes`]); the fallback
    /// rectangle it does.
    pub(crate) fn extrudes(&self) -> bool {
        self.definition
            .as_ref()
            .is_none_or(|(def, _)| def.extrudes())
    }

    /// The definition and the adjust values the geometry states; `None` for the fallback
    /// rectangle.
    pub fn definition(&self) -> Option<(&Definition, &BTreeMap<String, f64>)> {
        self.definition.as_ref().map(|(d, a)| (d, a))
    }

    /// The preset the geometry draws, by its `ST_ShapeType` token; `None` for a
    /// custom geometry and the fallback rectangle.
    pub fn preset(&self) -> Option<&str> {
        self.definition
            .as_ref()
            .map(|(def, _)| def.name.as_str())
            .filter(|name| !name.is_empty())
    }

    /// The parts at `w` by `h` pixels; the fallback rectangle when the
    /// definition draws none.
    pub fn parts(&self, w: f64, h: f64) -> Result<Vec<GeometryPart>, DrawError> {
        let parts = match &self.definition {
            Some((def, adj)) if !self.plain_rect => {
                let paths = def.paths(w * EMU_PER_PX, h * EMU_PER_PX, adj);
                paths
                    .iter()
                    .filter_map(|p| part(p, 1.0 / EMU_PER_PX))
                    .collect()
            }
            _ => Vec::new(),
        };
        if parts.is_empty() {
            return Ok(vec![GeometryPart {
                path: rect_path(w, h)?,
                fill: PathFill::Norm,
                stroke: true,
                extruded: true,
            }]);
        }
        Ok(parts)
    }

    /// What the shape draws at `w` by `h`, for a shape painting a fill
    /// (`has_fill`) or none: a shaded mode shades the shape's fill, and a
    /// shape with none has nothing to shade, so every path then draws as
    /// `norm` but for `none`, which still fills nothing.
    pub fn drawn(&self, w: f64, h: f64, has_fill: bool) -> Result<Drawn, DrawError> {
        let parts = self.parts(w, h)?;
        // A path that strokes nothing and fills nothing draws nothing.
        let drawn: Vec<&GeometryPart> = parts
            .iter()
            .filter(|p| p.stroke || (has_fill && p.fill != PathFill::None))
            .collect();
        // A lone path that fills and strokes as the shape does needs no
        // layers, and neither does a lone outline of a shape painting no fill.
        if let [only] = drawn.as_slice()
            && only.stroke
            && (only.fill == PathFill::Norm || !has_fill)
        {
            return Ok(Drawn::Single(only.path.clone()));
        }
        if drawn.is_empty() {
            return Ok(Drawn::Single(rect_path(w, h)?));
        }
        let fills = if has_fill {
            drawn
                .iter()
                .filter(|p| p.fill != PathFill::None)
                .map(|p| (p.path.clone(), shade(p.fill)))
                .collect()
        } else {
            Vec::new()
        };
        let strokes = drawn
            .iter()
            .filter(|p| p.stroke)
            .map(|p| p.path.clone())
            .collect();
        Ok(Drawn::Layers { fills, strokes })
    }

    /// [`Geometry::drawn`] for a shape in a 3D scene, with the paths the
    /// scene extrudes: one solid of every path `@extrusionOk` leaves on, its
    /// paths combined even-odd and filled with the shape's fill whatever
    /// their shaded modes, and the other paths drawn flat on its face as
    /// [`Geometry::drawn`] draws them. Where some of those are filled, the
    /// ones that are not are lines on the solid and no part of it. `None`
    /// when the geometry extrudes the one path it draws. PowerPoint 16.114 drew
    /// a triangle inside a rectangle, both extruded, as a hole with sides,
    /// its `darken` mode unused, and with `@extrusionOk` 0 as a darkened
    /// triangle on the face (`three-d-placement`, `extok`). A preset may leave `@extrusionOk` on for
    /// none of the paths it fills and name its solid with an unfilled one, as `smileyFace` does its
    /// disc: all it fills lies flat on that. `None` too where `solids` has less
    /// left than combining the paths is worth: the shape is then its lit face alone.
    pub fn drawn_extruded(
        &self,
        w: f64,
        h: f64,
        has_fill: bool,
        solids: &mut Solids<'_>,
    ) -> Result<Option<(Drawn, Path)>, DrawError> {
        let parts = self.parts(w, h)?;
        let drawn: Vec<&GeometryPart> = parts
            .iter()
            .filter(|p| p.stroke || (has_fill && p.fill != PathFill::None))
            .collect();
        let mut extruded: Vec<&Path> = drawn
            .iter()
            .filter(|p| p.extruded && p.fill != PathFill::None)
            .map(|p| &p.path)
            .collect();
        let fills_solid = !extruded.is_empty();
        if !fills_solid {
            let of_drawn = drawn.iter().copied().filter(|p| p.extruded);
            extruded = of_drawn.map(|p| &p.path).collect();
            if extruded.is_empty() {
                let undrawn = parts.iter().filter(|p| p.extruded);
                extruded = undrawn.map(|p| &p.path).collect();
            }
            if extruded.iter().any(|path| has_ends(path)) {
                return Ok(None);
            }
        }
        let alone = drawn.len() == 1 && drawn[0].extruded;
        let solid = match extruded.as_slice() {
            [] => return Ok(None),
            [_] if alone => return Ok(None),
            [path] => (*path).clone(),
            paths => {
                let Some(mut cutting) = solids.cutting() else {
                    return Ok(None);
                };
                let Some(solid) = even_odd(paths, &mut cutting)? else {
                    solids.refuse();
                    return Ok(None);
                };
                solids.cut(&cutting);
                solid
            }
        };
        let mut fills = Vec::new();
        if has_fill {
            if fills_solid {
                fills.push((solid.clone(), None));
            }
            fills.extend(
                drawn
                    .iter()
                    .filter(|p| !p.extruded && p.fill != PathFill::None)
                    .map(|p| (p.path.clone(), shade(p.fill))),
            );
        }
        let strokes = drawn
            .iter()
            .filter(|p| p.stroke)
            .map(|p| p.path.clone())
            .collect();
        Ok(Some((Drawn::Layers { fills, strokes }, solid)))
    }

    /// The paths a 3D scene raises (`@extrusionOk`) of those the shape draws at `w` by `h`: the
    /// ones it fills where it paints a fill (`has_fill`), and where those are none the ones it
    /// strokes.
    pub(crate) fn raised(&self, w: f64, h: f64, has_fill: bool) -> Result<Vec<Path>, DrawError> {
        let mut parts = self.parts(w, h)?;
        parts.retain(|part| part.extruded);
        let filled = |part: &GeometryPart| has_fill && part.fill != PathFill::None;
        if parts.iter().any(filled) {
            parts.retain(filled);
        } else {
            parts.retain(|part| part.stroke);
        }
        Ok(parts.into_iter().map(|part| part.path).collect())
    }

    /// How far the geometry's own text rectangle lies inside the box `w` by
    /// `h` pixels, left, top, right and bottom, in pixels: what a rounded
    /// corner or an ellipse adds to the `a:bodyPr` insets, as the layout
    /// measured the words in it. Zero for a geometry whose rectangle is the
    /// box, and never negative.
    pub fn text_insets(&self, w: f64, h: f64) -> (f64, f64, f64, f64) {
        let Some((def, adj)) = &self.definition else {
            return (0.0, 0.0, 0.0, 0.0);
        };
        let (we, he) = (w * EMU_PER_PX, h * EMU_PER_PX);
        let (l, t, r, b) = def.text_rect(we, he, adj).insets(we, he);
        let px = |v: f64| v.max(0.0) / EMU_PER_PX;
        (px(l), px(t), px(r), px(b))
    }

    /// The area the geometry encloses, as one path, for a clip: every path
    /// that fills (a `fill="none"` path encloses no area), the box where
    /// none does.
    pub fn clip(&self, w: f64, h: f64) -> Result<Path, DrawError> {
        let els: Vec<_> = self
            .parts(w, h)?
            .into_iter()
            .filter(|p| p.fill != PathFill::None)
            .flat_map(|p| p.path.elements().to_vec())
            .collect();
        if els.is_empty() {
            return rect_path(w, h);
        }
        Path::new(els)
    }
}

/// The box `w` by `h` at the origin, traced clockwise from its top-left
/// corner as SVG traces a `<rect>`.
pub fn rect_path(w: f64, h: f64) -> Result<Path, DrawError> {
    Path::rect(Rect::new(0.0, 0.0, w, h))
}

/// An evaluated path scaled by `scale`; `None` for one that does not start
/// with a move, which SVG would not draw either.
fn part(path: &GeometryPath, scale: f64) -> Option<GeometryPart> {
    let at = |x: f64, y: f64| Point::new(x * scale, y * scale);
    let mut b = PathBuilder::new();
    for cmd in &path.commands {
        match *cmd {
            PathCommand::MoveTo(x, y) => {
                b.move_to(x * scale, y * scale);
            }
            PathCommand::LineTo(x, y) => {
                b.line_to(x * scale, y * scale);
            }
            PathCommand::QuadTo { control, end } => {
                b.quad_to(at(control.0, control.1), at(end.0, end.1));
            }
            PathCommand::CubicTo {
                control1,
                control2,
                end,
            } => {
                b.cubic_to(
                    at(control1.0, control1.1),
                    at(control2.0, control2.1),
                    at(end.0, end.1),
                );
            }
            PathCommand::ArcTo(arc) => {
                b.arc_to(
                    (arc.rx * scale, arc.ry * scale),
                    0.0,
                    arc.large,
                    arc.sweep,
                    at(arc.end.0, arc.end.1),
                );
            }
            PathCommand::Close => {
                b.close();
            }
        }
    }
    Some(GeometryPart {
        path: b.finish().ok()?,
        fill: path.fill,
        stroke: path.stroke,
        extruded: path.extrusion_ok,
    })
}

#[cfg(test)]
pub(crate) mod tests;
