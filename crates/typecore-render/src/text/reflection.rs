//! A run's own reflection (`a:rPr/a:effectLst/a:reflection`), which each line lays of the run's
//! part on it.

use typecore_draw::{Clip, EdgeMode, FillRule, Group, Item, Path, Rect};
use typecore_model::schema::a;
use typecore_text::drawn::{DrawnLine, DrawnPiece};

use super::runs::PX_PER_PT;
use super::{CLIP_REACH, REACH_BESIDE_EM, REACH_OVER_EM, SINGLE_LINE_PITCH_EM};
use crate::effects::spec::reflection;
use crate::effects::{Extent, Outline, reflect};
use crate::error::RenderError;
use crate::transform::Frame;

/// The `@dist`, in pt, whose copy begins at the foot of the line; at 0 it begins at the baseline.
///
/// Between them and past them the copy begins in proportion, whatever the letters' size: 0, 0.5, 4,
/// 8 and 20 pt under 60 pt letters and 8 pt under letters of 20 and 40 pt in PowerPoint 16.114
/// (`testing/powerpoint-probes/reflections`).
const FOOT_DISTANCE_PT: f64 = 8.0;

/// Where a run stands on a line, in px.
#[derive(Debug, Clone, Copy)]
pub(super) struct RunLine {
    /// Where the run's part of the line begins and ends.
    pub across: (f64, f64),
    /// The run's size.
    pub em: f64,
    /// The top of the line, its baseline and its foot, by the largest letters on it.
    pub top: f64,
    pub baseline: f64,
    pub foot: f64,
}

impl RunLine {
    /// The place of the run `piece` is a part of. The parts of one run share it, so that a body
    /// drawn letter by letter is reflected as one drawn whole.
    pub(super) fn of(line: &DrawnLine, piece: &DrawnPiece) -> Self {
        let own = (piece.x, piece.x + piece.width);
        let across = line
            .pieces
            .iter()
            .filter(|other| other.run == piece.run)
            .fold(own, |(left, right), other| {
                (left.min(other.x), right.max(other.x + other.width))
            });
        let em = line.size_pt * PX_PER_PT;
        let top = line.baseline - line.ascender_ratio * em;
        Self {
            across,
            em: piece.size_pt * PX_PER_PT,
            top,
            baseline: line.baseline,
            foot: top + SINGLE_LINE_PITCH_EM * em,
        }
    }
}

/// `items`, what a run draws at `at` with its glow and shadows, over its reflection `stated`.
///
/// `@dist` says how much of the run is reflected and how far the copy is moved, both by the depth
/// it stands for under the baseline ([`FOOT_DISTANCE_PT`]): what lies deeper than that is left
/// out, the rest is turned over about a point of the line's box down to the baseline, which
/// `@algn` names, and the copy is moved by twice the depth along `@dir`. The copy turns with the
/// words whatever `@rotWithShape` states.
///
/// The fade runs across the line's box down to that depth and past its top by what a run's picture
/// reaches over it, and `@stPos` and `@endPos` are shares of that part of its way the box without
/// the reach takes up of its height: a fade down the copy ended at the top of the line, and one
/// across it, whichever way, short of the far side by the same share (`grouped-effects`).
pub(super) fn reflected(
    items: Vec<Item>,
    stated: &a::ReflectionEffect,
    at: RunLine,
) -> Result<Vec<Item>, RenderError> {
    if items.is_empty() {
        return Ok(items);
    }
    let mut stated = reflection(stated);
    let depth = stated.distance / (FOOT_DISTANCE_PT * PX_PER_PT) * (at.foot - at.baseline);
    stated.distance = 2.0 * depth;
    stated.rotate_with_shape = true;
    let beside = REACH_BESIDE_EM * at.em;
    let (left, right) = (at.across.0 - beside, at.across.1 + beside);
    let above = |foot: f64| Rect::new(left, at.top, right - left, foot - at.top);
    let end = at.baseline + depth;
    let over = REACH_OVER_EM * at.em;
    let share = (end - at.top) / (end - at.top + over);
    stated.start_position *= share;
    stated.end_position *= share;
    let mut kept = Group::new(items.clone());
    kept.clip = Some(Clip {
        path: Path::rect(Rect::new(
            -CLIP_REACH,
            end - 2.0 * CLIP_REACH,
            2.0 * CLIP_REACH,
            2.0 * CLIP_REACH,
        ))?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let frame = Frame {
        x: 0.0,
        y: 0.0,
        w: right - left,
        h: end - at.top,
        rotation: 0.0,
        flip_h: false,
        flip_v: false,
    };
    let extent = Extent {
        frame: &frame,
        outlines: vec![Outline {
            path: Path::rect(above(at.baseline))?,
            outside: 0.0,
        }],
        words: Some(Rect::new(
            left,
            at.top - over,
            right - left,
            end - at.top + over,
        )),
    };
    let copy = reflect(&stated, &[Item::Group(kept)], &extent)?;
    Ok(copy.into_iter().chain(items).collect())
}
