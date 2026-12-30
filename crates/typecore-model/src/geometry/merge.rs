//! Shape merge (PowerPoint's 「도형 병합」): union, combine, fragment, intersect and subtract
//! of the regions several shapes fill, each result a custom geometry with the frame that
//! bounds it.
//!
//! The shapes are given as the contours their filled paths draw, mapped into one space (the
//! slide's, in EMU) by the caller, turn and flip included. Each shape's region is what its
//! contours enclose by the non-zero rule, every contour closed as a fill closes it; a path
//! stating no fill encloses nothing. The regions are cut where their outlines cross
//! (`linesweeper`, which keeps a curve a curve), and every face of the arrangement is known by
//! which shapes cover it:
//!
//! - union keeps a face any shape covers;
//! - intersect keeps a face every shape covers;
//! - subtract keeps a face the first shape covers and no other does;
//! - combine keeps a face an odd number of shapes cover, so two shapes lose their overlap;
//! - fragment answers one result per set of covering shapes, each face kept apart.
//!
//! A result's frame is the box bounding its curves, and its path is written against that box's
//! size with the box's corner as its origin, as a freeform is.

use kurbo::{BezPath, PathEl, Shape};
use linesweeper::topology::{Topology, WindingNumber};

use super::PathFill;
use super::outline::{closed_bez, contours_of, framed};
use super::points::{Contour, EditPath};

/// The merge to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeOp {
    Union,
    Combine,
    Fragment,
    Intersect,
    Subtract,
}

/// One result of a merge: its frame's corner and the path written against the frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// The frame's left and top edges in the space the shapes were given in.
    pub x: f64,
    pub y: f64,
    /// The result's path; its width and height are the frame's.
    pub path: EditPath,
    /// The shapes covering the result, by index, in increasing order.
    pub covered_by: Vec<usize>,
}

/// Why a merge answered nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeError {
    /// A merge takes two shapes or more.
    TooFewShapes,
    /// A coordinate is infinite or not a number.
    NotFinite,
}

/// The shapes covering a point: shape `i`'s winding number at entry `i`, with no zero at the
/// end, so that every point no shape covers has the same, empty, value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Cover(Vec<i32>);

impl Cover {
    fn trimmed(mut v: Vec<i32>) -> Self {
        while v.last() == Some(&0) {
            v.pop();
        }
        Cover(v)
    }

    /// How many times shape `shape` runs around the point.
    pub(super) fn times(&self, shape: usize) -> i32 {
        self.0.get(shape).copied().unwrap_or(0)
    }

    fn covers(&self, shape: usize) -> bool {
        self.times(shape) != 0
    }

    /// The covering shapes, by index.
    fn shapes(&self) -> Vec<usize> {
        (0..self.0.len()).filter(|i| self.covers(*i)).collect()
    }
}

impl std::ops::Add for Cover {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        let n = self.0.len().max(rhs.0.len());
        let at = |v: &[i32], i: usize| v.get(i).copied().unwrap_or(0);
        Cover::trimmed((0..n).map(|i| at(&self.0, i) + at(&rhs.0, i)).collect())
    }
}

impl std::ops::AddAssign for Cover {
    fn add_assign(&mut self, rhs: Self) {
        *self = std::mem::take(self) + rhs;
    }
}

impl WindingNumber for Cover {
    type Tag = usize;

    fn single(tag: usize, positive: bool) -> Self {
        let mut v = vec![0; tag + 1];
        v[tag] = if positive { 1 } else { -1 };
        Cover(v)
    }

    fn of_tag(&self, tag: usize) -> Self {
        let mut v = vec![0; tag + 1];
        v[tag] = self.0.get(tag).copied().unwrap_or(0);
        Cover::trimmed(v)
    }
}

/// `op` over `shapes`, each the contours one shape fills, in one space. Union, combine,
/// intersect and subtract answer one result, or none where nothing is left; fragment answers
/// one per set of covering shapes, from the bottom of the stack up: the sets more shapes cover
/// first, and among sets as large the one naming the lower shapes first.
pub fn merge(shapes: &[Vec<Contour>], op: MergeOp) -> Result<Vec<Merged>, MergeError> {
    if shapes.len() < 2 {
        return Err(MergeError::TooFewShapes);
    }
    let paths: Vec<BezPath> = shapes.iter().map(|s| closed_bez(s)).collect();
    if paths
        .iter()
        .flat_map(|p| p.elements())
        .flat_map(|el| el_points(*el))
        .any(|p| !(p.x.is_finite() && p.y.is_finite()))
    {
        return Err(MergeError::NotFinite);
    }
    let eps = accuracy(&paths);
    let Ok(topology) = Topology::<Cover>::from_paths(paths.iter().zip(0..), eps) else {
        // Every contour is closed before it is given, so no path is refused as open.
        return Err(MergeError::NotFinite);
    };
    let n = shapes.len();
    let kept = |covered: &[usize]| -> bool {
        match op {
            MergeOp::Union | MergeOp::Fragment => !covered.is_empty(),
            MergeOp::Intersect => covered.len() == n,
            MergeOp::Subtract => covered == [0],
            MergeOp::Combine => covered.len() % 2 == 1,
        }
    };
    if op != MergeOp::Fragment {
        let contours = topology.contours(|w| kept(&w.shapes()));
        let covered: Vec<usize> = match op {
            MergeOp::Subtract => vec![0],
            MergeOp::Intersect => (0..n).collect(),
            _ => (0..n).collect(),
        };
        return Ok(merged(contours.contours().map(|c| &c.path), covered)
            .into_iter()
            .collect());
    }
    // Every set of covering shapes some face has, read off both sides of every segment.
    let mut sets: Vec<Vec<usize>> = Vec::new();
    for seg in topology.segment_indices() {
        for half in [seg.first_half(), seg.second_half()] {
            for w in [
                topology.winding_clockwise(half),
                topology.winding_counter_clockwise(half),
            ] {
                let s = w.shapes();
                if !s.is_empty() && !sets.contains(&s) {
                    sets.push(s);
                }
            }
        }
    }
    // PowerPoint 16.114 stacks the pieces of two shapes with the piece both cover lowest, then the
    // first shape's own, then the second's (`testing/powerpoint-probes/shape-editing`).
    sets.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    Ok(sets
        .into_iter()
        .filter_map(|set| {
            let contours = topology.contours(|w| w.shapes() == set);
            merged(contours.contours().map(|c| &c.path), set)
        })
        .collect())
}

/// The accuracy the arrangement is cut to: the bound `linesweeper` takes for its own default,
/// a few dozen ulps of the largest coordinate and never under a millionth.
pub(super) fn accuracy(paths: &[BezPath]) -> f64 {
    let mut m: f64 = 0.0;
    for p in paths {
        let b = p.bounding_box();
        m = m
            .max(b.min_x().abs())
            .max(b.min_y().abs())
            .max(b.max_x().abs())
            .max(b.max_y().abs());
    }
    (m * f64::EPSILON * 64.0).max(1e-6)
}

/// The contours of a result framed as one path; `None` when nothing is left.
fn merged<'a>(
    contours: impl Iterator<Item = &'a BezPath>,
    covered_by: Vec<usize>,
) -> Option<Merged> {
    let all: Vec<Contour> = contours.flat_map(contours_of).collect();
    let ((x, y), path) = framed(all, PathFill::Norm, true)?;
    Some(Merged {
        x,
        y,
        path,
        covered_by,
    })
}

fn el_points(el: PathEl) -> impl Iterator<Item = kurbo::Point> {
    let v: Vec<kurbo::Point> = match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
        PathEl::QuadTo(a, b) => vec![a, b],
        PathEl::CurveTo(a, b, c) => vec![a, b, c],
        PathEl::ClosePath => Vec::new(),
    };
    v.into_iter()
}
