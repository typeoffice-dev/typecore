//! The outline a solid is raised from: its paths cut into polygons, moved out to the outer side of
//! the shape's line, and flattened finely enough for a bevel.

use typecore_color::ResolvedColor;
use typecore_draw::{Clip, DrawError, Path};

use super::bevel;
use super::body::{self, Line};
use super::budget::Solids;
use super::spec::ThreeD;
use crate::polygons::{self, Cutting, Polygon};
use crate::spec::FillSpec;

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
    /// The widest a bevel may be where that is not for the shape's box and its line to say.
    pub widest: Option<f64>,
    pub width: f64,
    pub height: f64,
}

/// The outline of a solid as closed polygons.
pub(super) struct Cut {
    /// The shape's edge, which the face covers.
    pub polygons: Vec<Polygon>,
    /// What the sides run along: the edge moved out to the outer side of the shape's line.
    pub solid: Vec<Polygon>,
    /// What the bevels are drawn along, finer, each facing out of the solid on the left of its
    /// run; none without a bevel.
    pub fine: Vec<Polygon>,
    /// What the contour follows: in depth, and along the outer side of a line, finer. None for a
    /// solid seen straight on whose contour runs along the shape's own edge.
    pub strokes: Vec<Polygon>,
}

impl Cut {
    /// `outline` cut for a solid that is `bevelled`, or `raised` in depth; `None` where `solids`
    /// has fewer planes left than the cutting is worth. What it was worth is taken from them.
    pub(super) fn of(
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
        .map(|fine| outline.solid(&body::oriented(fine))))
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
    pub(super) fn reaches_out(&self) -> bool {
        self.line.is_some_and(|line| line.outside > 0.0)
    }

    /// Whether the fill shows past the shape's edge under a clear line.
    pub(super) fn shows_beneath(&self) -> bool {
        self.line
            .is_some_and(|line| line.is_clear() && line.filled && line.beneath() > 0.0)
    }

    /// The area the fill covers under a clear line, `polygons` moved out by
    /// as far as it reaches past the shape's edge; `None` where the line
    /// hides it or the shape has none.
    pub(super) fn beneath(&self, polygons: &[Polygon]) -> Option<Vec<Polygon>> {
        let line = self.line.as_ref().filter(|_| self.shows_beneath())?;
        Some(body::grown(polygons, line.beneath(), line))
    }

    /// The colour of an extrusion that states none: the line's, the solid's
    /// outer surface, else the fill's (PowerPoint 16.114).
    pub(super) fn side_colour(&self, fill: ResolvedColor) -> ResolvedColor {
        self.line.map_or(fill, |line| line.colour)
    }

    /// Whether the sides facing away show through the front: under a clear
    /// line.
    pub(super) fn shows_through(&self) -> bool {
        self.line.is_some_and(|line| line.is_clear())
    }

    /// The part of the flat face inside the shape's line: `polygons`, which
    /// lie `within` px inside the solid's outline, moved in to the line's
    /// inner side.
    pub(super) fn inside_line(&self, polygons: &[Polygon], within: f64) -> Vec<Polygon> {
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
    pub(super) fn fine(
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
    pub(super) fn solid_clip(&self, solid: &[Polygon]) -> Result<Clip, DrawError> {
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
    pub(super) fn widest_bevel(&self) -> f64 {
        if let Some(widest) = self.widest {
            return widest;
        }
        let half = self.width.min(self.height) / 2.0;
        match &self.line {
            Some(line) if !line.filled => line.width / 2.0,
            Some(line) => half + line.outside,
            None => half,
        }
    }
}

/// How far a flattened curve may stray, as a share of the radius, for its
/// edges to turn by 2 degrees: `1 - cos 1 degree`.
const BEVEL_TURN: f64 = 1.523e-4;

/// The finest a bevel's outline is flattened, in px.
const MIN_TOLERANCE: f64 = 0.004;
