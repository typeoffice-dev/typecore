//! `a:rPr/a:gradFill`: a run painted with a gradient laid over the line it
//! is drawn on (SlideGlance 1's `text/gradient.rs`).
//!
//! Measured in PowerPoint 16.113 for Mac, in the PDFs it saves (Arial Bold
//! 54 pt `M`s in boxes inset 0.1 in at the sides and 0.05 in at the top):
//!
//! - **One line, one box.** A run's gradient is laid over the line it sits
//!   on, never over the run, the paragraph or the body: a run that wraps
//!   draws the whole gradient on each line, two gradient runs on one line
//!   share one shading across it, and a gradient run after a black one is
//!   painted with the gradient's second half only.
//! - **Across: the line's words.** From where the line's first character
//!   starts, its bullet's when it has one, to where its last character's
//!   advance ends, trailing spaces left out.
//! - **Down: the single-spaced line about the baseline.** 1.2 of the line's
//!   largest size tall, the line's ascender share of it above the baseline,
//!   whatever the spacing.
//! - **The angle.** `scaled` lays the angle in the box's unit square and
//!   stretches it with the box; otherwise the angle holds on the page.
//!   Either way the gradient starts at the box's corner first along it and
//!   ends at the corner last along it.
//! - **Past the box the gradient repeats**, a flip mirroring every other
//!   copy.
//! - A circle centres in the box where its `fillToRect` puts it and ends on
//!   the circle through the box's corners, as a shape's does. Where the
//!   `fillToRect` leaves a part of the box, it starts on the circle through
//!   that part's corners and draws the first of stops at one place alone
//!   (16.114, `testing/powerpoint-probes/overlay-blends`, `letter-runs`).
//! - A rectangular path, and one along the shape alike, runs out from the
//!   part of the box its `fillToRect` leaves, as a shape's does (the same).

use typecore_draw::{
    Affine, DrawError, LinearGradient, Paint, Point, RadialGradient, Rect, Spread, Stops,
};
use typecore_text::applied::TextFill;
use typecore_text::drawn::DrawnLine;

use crate::fill::gradient::{Area, POINT_PX, end_box, end_radius, linear_ends, start_box};
use crate::fill::rect_path::rect_path_pattern;
use crate::fill::stops::{gradient_stops, keep_first};
use crate::spec::fill::gradient_of;
use crate::spec::{GradientKind, GradientSpec};

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// What a single-spaced line is tall, as a share of its size.
const SINGLE_LINE_PITCH_EM: f64 = 1.2;

/// The box `line`'s gradients are laid over.
pub(crate) fn line_box(line: &DrawnLine) -> Rect {
    let size_px = line.size_pt * PX_PER_PT;
    let (left, right) = line.words;
    Rect::new(
        left.min(right),
        line.baseline - size_px * line.ascender_ratio,
        (right - left).abs(),
        size_px * SINGLE_LINE_PITCH_EM,
    )
}

/// The paint of a run filled with `fill` laid over the box `b`; `None` for a
/// fill that is no gradient, a gradient with no stops or a box with no area.
pub(crate) fn gradient_over(fill: &TextFill<'_>, b: Rect) -> Result<Option<Paint>, DrawError> {
    let TextFill::Gradient { stops, fill } = fill else {
        return Ok(None);
    };
    let mut spec = gradient_of(stops, fill);
    let area = (b.x, b.y, b.width, b.height);
    let (start, end) = (start_box(&spec, area), end_box(&spec, area));
    let from = libm::hypot(start.2 - start.0, start.3 - start.1) / 2.0;
    if spec.kind == GradientKind::Circle && spec.start.is_some() && from > 0.0 {
        spec.stops.sort_by(|a, b| a.position.total_cmp(&b.position));
        keep_first(&mut spec.stops);
    }
    let Some(stops) = gradient_stops(&spec)? else {
        return Ok(None);
    };
    if !b.has_area() {
        return Ok(None);
    }
    match spec.kind {
        GradientKind::Linear => {}
        GradientKind::Circle => return circle_over(&spec, end, start, stops).map(Some),
        GradientKind::Rectangle | GradientKind::Shape => {
            return rect_path_pattern(&stops, area, end, start, Affine::IDENTITY).map(Some);
        }
    }
    let ((x1, y1), (x2, y2)) = linear_ends(&spec, b.x, b.y, b.width, b.height);
    let spread = if spec.flip.x || spec.flip.y {
        Spread::Reflect
    } else {
        Spread::Repeat
    };
    Ok(Some(Paint::Linear(Box::new(LinearGradient {
        start: Point::new(x1, y1),
        end: Point::new(x2, y2),
        stops,
        spread,
        transform: Affine::IDENTITY,
    }))))
}

/// A circular gradient from the circle round `start`, the part of the box it runs out from, to the one
/// round the box it ends on, which grows where it does not hold the other.
fn circle_over(
    spec: &GradientSpec,
    (x, y, width, height): Area,
    (left, top, right, bottom): (f64, f64, f64, f64),
    stops: Stops,
) -> Result<Paint, DrawError> {
    let (focus, from) = match spec.start {
        Some(_) => (
            Point::new(f64::midpoint(left, right), f64::midpoint(top, bottom)),
            libm::hypot(right - left, bottom - top) / 2.0,
        ),
        None => (Point::new(left, top), 0.0),
    };
    let centre = Point::new(x + width / 2.0, y + height / 2.0);
    let (dx, dy) = (focus.x - centre.x, focus.y - centre.y);
    let round = end_radius(width, height, dx, dy, POINT_PX);
    // The part is the whole box, to a rounding.
    if from >= round * (1.0 - 1e-9)
        && let Some(first) = stops.as_slice().first()
    {
        return Ok(Paint::Solid(first.color));
    }
    let reach = match from > 0.0 {
        true => round.max(libm::hypot(dx, dy) + from),
        false => round,
    };
    let g = RadialGradient::new(centre, reach, focus, from, stops)?;
    Ok(Paint::Radial(Box::new(g)))
}
