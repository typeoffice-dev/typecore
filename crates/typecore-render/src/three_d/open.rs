//! The solid of a shape whose line has ends.
//!
//! PowerPoint 16.114 raises such a line as a shape of the line's own outline: with the ends it
//! states, its corners sharp, without its dashes, each stripe of a compound line by itself, the
//! heads one with it. Over a fill it raises what each stretch of the line bounds, closed from its
//! end to its start, as it raises a closed shape: half the line further out all round, that side
//! too. What the shape paints flat lies over that solid and leaves it open where it paints
//! nothing, its line running half its width past its ends and a point wider at either side. The
//! picture ends at the box of what the shape paints, seen through its depth
//! (`testing/powerpoint-probes/three-d-kinds`, `lines` and `flats`).

use typecore_color::ResolvedColor;
use typecore_draw::kurbo::BezPath;
use typecore_draw::{DrawError, Path, PathEl, Point, Rect};
use typecore_model::resolve::DrawingDefaults;

use super::body::BENEATH;
use super::budget::Solids;
use super::look::Look;
use crate::fill::compound::line_area;
use crate::polygons::Cutting;
use crate::shape::face::Face;
use crate::spec::OutlineSpec;
use crate::spec::line::{Cap, Compound};

/// How near its start a path ends that closes without saying so, in px.
const SAME: f64 = 1e-6;

/// The solid of a shape whose line has ends, in the shape's own box.
pub(crate) enum Open {
    /// A line without a fill: what it covers, and how wide it is, in px.
    Line { area: Path, width: f64 },
    /// What the stretches of a line bound over a fill.
    Bounded {
        outline: Path,
        /// The line as it lies over the solid.
        line: OutlineSpec,
        /// The box of what the shape paints flat.
        painted: Rect,
    },
}

impl Open {
    /// The solid of `line`, as wide as stated times the scale beside it, along `paths`. `None`
    /// where the line covers nothing or `solids` has too few planes left to cut it.
    pub(crate) fn line(
        paths: &[Path],
        (line, scale): (&OutlineSpec, f64),
        defaults: &DrawingDefaults,
        solids: &mut Solids<'_>,
    ) -> Result<Option<Self>, DrawError> {
        let (paths, width): (Vec<&Path>, f64) = (paths.iter().collect(), line.width * scale);
        let area = cut(solids, |cutting| {
            line_area(line, &paths, width, defaults, cutting)
        })?;
        Ok(area.map(|area| Self::Line { area, width }))
    }

    /// The solid of what `line` bounds along `outline`, the box of what the shape paints flat
    /// being `painted`.
    pub(crate) fn bounded(
        outline: Path,
        (line, scale): (&OutlineSpec, f64),
        painted: Rect,
    ) -> Self {
        Self::Bounded {
            outline,
            line: OutlineSpec {
                width: line.width + 2.0 * BENEATH / scale,
                cap: Some(Cap::Square),
                compound: Compound::Single,
                ..line.clone()
            },
            painted,
        }
    }

    /// The outline of the solid, within the shape's line.
    pub(super) fn outline(&self) -> &Path {
        match self {
            Self::Line { area, .. } => area,
            Self::Bounded { outline, .. } => outline,
        }
    }

    /// Whether the solid is the line alone.
    pub(super) fn is_line(&self) -> bool {
        matches!(self, Self::Line { .. })
    }

    /// The one colour of the solid where it is a line of one alone.
    pub(super) fn colour(&self, look: &Look<'_, '_>) -> Option<ResolvedColor> {
        self.is_line().then(|| look.edge_colour()).flatten()
    }

    /// The widest a bevel may be where the line is all there is: half of it.
    pub(super) fn widest_bevel(&self) -> Option<f64> {
        match self {
            Self::Line { width, .. } => Some(width / 2.0),
            Self::Bounded { .. } => None,
        }
    }

    /// `face` with the line that lies over the solid.
    pub(super) fn over<'a>(&'a self, face: &Face<'a>) -> Face<'a> {
        match self {
            Self::Line { .. } => face.clone(),
            Self::Bounded { line, .. } => Face {
                outline: Some(line),
                ..face.clone()
            },
        }
    }

    /// The box of what the shape paints flat, which its picture is kept in.
    pub(super) fn kept_in(&self) -> Option<Rect> {
        match self {
            Self::Line { .. } => None,
            Self::Bounded { painted, .. } => Some(*painted),
        }
    }
}

/// What `paths`, each of their stretches closed from its end to its start, bound, whether filled
/// alone or raised with a line. `None` where they bound nothing or `solids` has too few planes
/// left to cut them.
pub(crate) fn bounded(paths: &[Path], solids: &mut Solids<'_>) -> Result<Option<Path>, DrawError> {
    let mut stretches = BezPath::new();
    for path in paths {
        stretches.extend(path.to_kurbo().iter());
    }
    cut(solids, |cutting| {
        let bounded = cutting.combined(&[stretches], |times| times(0) % 2 != 0);
        match bounded.filter(|bounded| !bounded.is_empty()) {
            Some(bounded) => Path::from_kurbo(&bounded).map(Some),
            None => Ok(None),
        }
    })
}

/// What `find` cuts with what `solids` has left; `None`, and the shape noted, where that is too
/// little.
fn cut(
    solids: &mut Solids<'_>,
    find: impl FnOnce(&mut Cutting) -> Result<Option<Path>, DrawError>,
) -> Result<Option<Path>, DrawError> {
    let Some(mut cutting) = solids.cutting() else {
        return Ok(None);
    };
    let found = find(&mut cutting)?;
    if cutting.left() == 0 {
        solids.refuse();
        return Ok(None);
    }
    solids.cut(&cutting);
    Ok(found)
}

/// Whether a subpath of `path` ends elsewhere than where it starts.
pub(crate) fn has_ends(path: &Path) -> bool {
    let mut start = Point::default();
    let mut pen = start;
    let apart = |a: Point, b: Point| (a.x - b.x).abs() > SAME || (a.y - b.y).abs() > SAME;
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                if apart(start, pen) {
                    return true;
                }
                (start, pen) = (p, p);
            }
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CubicTo(_, _, p) => pen = p,
            PathEl::Close => pen = start,
        }
    }
    apart(start, pen)
}

#[cfg(test)]
mod tests {
    use typecore_draw::PathBuilder;
    use typecore_draw::kurbo::Shape;

    use super::*;
    use crate::fill::Notes;
    use crate::page_work::PageWork;
    use crate::three_d::PAGE_PLANES;

    /// A path through `stretches`, each from its first point on.
    fn path(stretches: &[&[(f64, f64)]]) -> Path {
        let mut b = PathBuilder::new();
        for stretch in stretches {
            for (k, &(x, y)) in stretch.iter().enumerate() {
                if k == 0 {
                    b.move_to(x, y);
                } else {
                    b.line_to(x, y);
                }
            }
        }
        b.finish().expect("a path")
    }

    /// What [`bounded`] finds of `paths` with `planes` left.
    fn found(paths: &[Path], planes: u64) -> (Option<Path>, usize) {
        let (mut work, mut notes) = (PageWork::new(planes), Notes::new());
        let mut solids = Solids {
            work: &mut work,
            notes: &mut notes,
        };
        let found = bounded(paths, &mut solids).expect("valid");
        (found, notes.len())
    }

    #[test]
    fn a_path_has_ends_where_a_stretch_of_it_stops_short_of_its_start() {
        let open: &[(f64, f64)] = &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let back: &[(f64, f64)] = &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 0.0)];
        assert!(has_ends(&path(&[open])));
        assert!(!has_ends(&path(&[back])));
        assert!(has_ends(&path(&[back, open])) && has_ends(&path(&[open, back])));
    }

    #[test]
    fn a_stretch_bounds_what_lies_between_it_and_its_chord() {
        // Two brackets, whose chords stand 20 and 80 px across.
        let left: &[(f64, f64)] = &[(20.0, 0.0), (0.0, 0.0), (0.0, 50.0), (20.0, 50.0)];
        let right: &[(f64, f64)] = &[(80.0, 0.0), (100.0, 0.0), (100.0, 50.0), (80.0, 50.0)];
        let (found_of, noted) = found(&[path(&[left, right])], PAGE_PLANES);
        let area = found_of.expect("an area").to_kurbo().area().abs();
        assert!((area - 2000.0).abs() < 1e-3 && noted == 0, "{area}");
    }

    #[test]
    fn a_straight_stretch_bounds_nothing() {
        let straight = path(&[&[(0.0, 0.0), (100.0, 40.0)]]);
        assert_eq!(found(&[straight], PAGE_PLANES), (None, 0));
    }

    #[test]
    fn a_page_with_no_planes_left_notes_the_shape() {
        let bent = path(&[&[(0.0, 0.0), (100.0, 0.0), (100.0, 40.0)]]);
        assert_eq!(found(&[bent], 0), (None, 1));
    }
}
