//! Adjust handles (`a:ahLst`, ECMA-376 Part 1 §20.1.9.1 to §20.1.9.3): where each handle of a
//! geometry stands at a size, the range of every adjust value it drives, and the adjust values
//! a handle moved to a point gives.
//!
//! A handle's position is two guide references (`a:pos`), so it moves when the adjust value it
//! drives changes. The adjust value for a point is found by searching the handle's range for
//! the value whose position lies nearest the point, the position evaluated through the
//! geometry's own guides: an `ahXY` axis by bisection on the coordinate it drives, which moves
//! one way through its range in every preset, and an `ahPolar` axis, whose angle wraps, by
//! sampling its range and narrowing the best interval. The value is held to the range the
//! handle states, which is the standard's rule; how PowerPoint treats a drag past the range is
//! an open reading (`slideglance-editor` interactions.md, 「측정 항목」).

use std::collections::BTreeMap;

use super::formula::resolve_value;
use super::{AxisDef, Definition, HandleDef};

/// The adjust value one axis of a handle drives, its range and its value at the size the
/// handle was evaluated at.
#[derive(Debug, Clone, PartialEq)]
pub struct HandleRange {
    /// The adjust value (`a:avLst` guide name) the axis sets.
    pub guide: String,
    /// The least and the greatest value the handle may set, in the guide's units; an unstated
    /// bound is unbounded.
    pub min: f64,
    pub max: f64,
    /// The value the guide holds now.
    pub value: f64,
}

/// One adjust handle at a size: where it stands in the box, in the box's units, and the
/// adjust values its axes drive. An axis that drives nothing is `None`.
#[derive(Debug, Clone, PartialEq)]
pub enum AdjustHandle {
    /// `a:ahXY`: dragging across moves `x`, dragging up and down moves `y`.
    Xy {
        position: (f64, f64),
        x: Option<HandleRange>,
        y: Option<HandleRange>,
    },
    /// `a:ahPolar`: `radius` and `angle` (60,000ths of a degree) about the point the geometry's
    /// guides measure them from.
    Polar {
        position: (f64, f64),
        radius: Option<HandleRange>,
        angle: Option<HandleRange>,
    },
}

impl AdjustHandle {
    /// Where the handle stands, in the units of the box it was evaluated in.
    #[must_use]
    pub fn position(&self) -> (f64, f64) {
        match self {
            AdjustHandle::Xy { position, .. } | AdjustHandle::Polar { position, .. } => *position,
        }
    }

    /// The axes that drive an adjust value, the x axis or radius first.
    pub fn ranges(&self) -> impl Iterator<Item = &HandleRange> {
        let (a, b) = match self {
            AdjustHandle::Xy { x, y, .. } => (x, y),
            AdjustHandle::Polar { radius, angle, .. } => (radius, angle),
        };
        a.iter().chain(b.iter())
    }
}

/// How many points an axis with no monotone coordinate is sampled at before the best interval
/// is narrowed: a 10 degree step over a full turn.
const SAMPLES: usize = 36;

/// Golden sections the best sampled interval is narrowed by at most; 40 bring two steps of a
/// full turn (1,200,000) under one unit.
const NARROWING: usize = 40;

/// Rounds of settling one axis with the other held, for a handle that drives two values.
const ROUNDS: usize = 2;

impl Definition {
    /// Every adjust handle the geometry declares, in its order, at `w` by `h` with the adjust
    /// values `adjust` (the defaults where it names none). The positions and ranges are in the
    /// units the size is given in, EMU for a shape.
    #[must_use]
    pub fn adjust_handles(
        &self,
        w: f64,
        h: f64,
        adjust: &BTreeMap<String, f64>,
    ) -> Vec<AdjustHandle> {
        let vars = self.guides(w, h, adjust);
        self.ah.iter().map(|def| evaluated(def, &vars)).collect()
    }

    /// The adjust values handle `index` sets when moved to `point` (in the box's units) on a
    /// `w` by `h` box whose adjust values are `adjust`: `adjust` with each value the handle
    /// drives replaced by the whole number, within the handle's range, that brings the handle
    /// nearest the point. `None` for an index the geometry has no handle at.
    ///
    /// Each trial evaluates the geometry's guides once: about 35 trials an `ahXY` axis and 80
    /// an `ahPolar` axis, twice over for a handle that drives two values. It reads nothing
    /// but the one geometry, so a drag's cost per pointer move does not grow with the slide.
    #[must_use]
    pub fn adjust_to(
        &self,
        index: usize,
        w: f64,
        h: f64,
        adjust: &BTreeMap<String, f64>,
        point: (f64, f64),
    ) -> Option<BTreeMap<String, f64>> {
        let def = self.ah.get(index)?;
        let mut values = self.current(w, h, adjust);
        let axes: Vec<(&AxisDef, Axis)> = [(&def.a, Axis::First), (&def.b, Axis::Second)]
            .into_iter()
            .filter(|(axis, _)| axis.guide.is_some())
            .collect();
        let rounds = if axes.len() > 1 { ROUNDS } else { 1 };
        for _ in 0..rounds {
            for (axis, which) in &axes {
                let Some(guide) = axis.guide.as_deref() else {
                    continue;
                };
                let vars = self.guides(w, h, &values);
                let (lo, hi) = bounds(axis, &vars);
                // An angle is read at the greatest radius the handle allows, so a handle
                // standing on its centre still has a direction to take.
                let mut base = values.clone();
                if def.polar
                    && matches!(which, Axis::Second)
                    && let Some(radius) = def.a.guide.as_deref()
                {
                    let (_, top) = bounds(&def.a, &vars);
                    if top.is_finite() {
                        base.insert(radius.to_owned(), top);
                    }
                }
                let at = |v: f64| {
                    let mut trial = base.clone();
                    trial.insert(guide.to_owned(), v);
                    let vars = self.guides(w, h, &trial);
                    (
                        resolve_value(&def.pos.0, &vars),
                        resolve_value(&def.pos.1, &vars),
                    )
                };
                let value = match (def.polar, which) {
                    // An `ahXY` axis moves its own coordinate.
                    (false, Axis::First) => bisect(lo, hi, point.0, |v| at(v).0),
                    (false, Axis::Second) => bisect(lo, hi, point.1, |v| at(v).1),
                    (true, _) => nearest(lo, hi, |v| distance(at(v), point)),
                };
                values.insert(guide.to_owned(), whole(value, lo, hi));
            }
        }
        let mut out = adjust.clone();
        for (axis, _) in &axes {
            if let Some(guide) = axis.guide.as_deref()
                && let Some(v) = values.get(guide)
            {
                out.insert(guide.to_owned(), *v);
            }
        }
        Some(out)
    }

    /// Every adjust value the geometry declares, `adjust`'s where it names one and the default
    /// where it does not.
    fn current(&self, w: f64, h: f64, adjust: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
        let vars = self.guides(w, h, adjust);
        self.av
            .iter()
            .map(|(name, _)| (name.clone(), vars.get(name).copied().unwrap_or(0.0)))
            .collect()
    }
}

#[derive(Clone, Copy)]
enum Axis {
    First,
    Second,
}

/// A handle's range: its stated bounds through the guides, an unstated one unbounded, in
/// increasing order.
fn bounds(axis: &AxisDef, vars: &BTreeMap<String, f64>) -> (f64, f64) {
    let bound = |token: &Option<String>, unstated: f64| {
        token
            .as_deref()
            .map(|t| resolve_value(t, vars))
            .filter(|v| v.is_finite())
            .unwrap_or(unstated)
    };
    let (min, max) = (
        bound(&axis.min, f64::NEG_INFINITY),
        bound(&axis.max, f64::INFINITY),
    );
    if min <= max { (min, max) } else { (max, min) }
}

fn evaluated(def: &HandleDef, vars: &BTreeMap<String, f64>) -> AdjustHandle {
    let range = |axis: &AxisDef| {
        let guide = axis.guide.clone()?;
        let (min, max) = bounds(axis, vars);
        let value = vars.get(&guide).copied().unwrap_or(0.0);
        Some(HandleRange {
            guide,
            min,
            max,
            value,
        })
    };
    let position = (
        resolve_value(&def.pos.0, vars),
        resolve_value(&def.pos.1, vars),
    );
    if def.polar {
        AdjustHandle::Polar {
            position,
            radius: range(&def.a),
            angle: range(&def.b),
        }
    } else {
        AdjustHandle::Xy {
            position,
            x: range(&def.a),
            y: range(&def.b),
        }
    }
}

/// `v`, found within `lo..=hi`, as the nearest whole number inside the range.
fn whole(v: f64, lo: f64, hi: f64) -> f64 {
    let r = v.round();
    if r > hi {
        r - 1.0
    } else if r < lo {
        r + 1.0
    } else {
        r
    }
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    libm::hypot(a.0 - b.0, a.1 - b.1)
}

/// The largest magnitude an unbounded axis is searched to: the range a 32-bit adjust value
/// holds, which is what the standard's callout handles state as their bounds.
const UNBOUNDED: f64 = 2_147_483_647.0;

/// The value in `lo..=hi` at which `f`, a coordinate moving one way through the range, reaches
/// `target`; the end nearer `target` when it never does.
fn bisect(lo: f64, hi: f64, target: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut lo, mut hi) = (lo.max(-UNBOUNDED), hi.min(UNBOUNDED));
    let (f_lo, f_hi) = (f(lo), f(hi));
    if f_lo == f_hi {
        return if (target - f_lo).abs() <= (target - f_hi).abs() {
            lo
        } else {
            hi
        };
    }
    let rising = f_hi > f_lo;
    // Past either end the nearer end is the answer.
    if (rising && target <= f_lo) || (!rising && target >= f_lo) {
        return lo;
    }
    if (rising && target >= f_hi) || (!rising && target <= f_hi) {
        return hi;
    }
    while hi - lo > 0.5 {
        let mid = (lo + hi) / 2.0;
        let below = f(mid) < target;
        if below == rising {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// The value in `lo..=hi` where `cost` is least: the range sampled at [`SAMPLES`] points and
/// the interval around the best narrowed by golden sections.
fn nearest(lo: f64, hi: f64, cost: impl Fn(f64) -> f64) -> f64 {
    let (lo, hi) = (lo.max(-UNBOUNDED), hi.min(UNBOUNDED));
    if hi <= lo {
        return lo;
    }
    let step = (hi - lo) / SAMPLES as f64;
    let mut best = (lo, cost(lo));
    for i in 1..=SAMPLES {
        let v = lo + step * i as f64;
        let c = cost(v);
        if c < best.1 {
            best = (v, c);
        }
    }
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = ((best.0 - step).max(lo), (best.0 + step).min(hi));
    let (mut m1, mut m2) = (b - ratio * (b - a), a + ratio * (b - a));
    let (mut c1, mut c2) = (cost(m1), cost(m2));
    for _ in 0..NARROWING {
        if b - a <= 0.5 {
            break;
        }
        if c1 <= c2 {
            b = m2;
            (m2, c2) = (m1, c1);
            m1 = b - ratio * (b - a);
            c1 = cost(m1);
        } else {
            a = m1;
            (m1, c1) = (m2, c2);
            m2 = a + ratio * (b - a);
            c2 = cost(m2);
        }
    }
    let mid = (a + b) / 2.0;
    if cost(mid) <= best.1 { mid } else { best.0 }
}
