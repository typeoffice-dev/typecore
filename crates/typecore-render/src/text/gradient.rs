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
//!   stretches it with the box; otherwise the angle holds on the slide.
//!   Either way the gradient starts at the box's corner first along it and
//!   ends at the corner last along it.
//! - **Past the box the gradient repeats**, a flip mirroring every other
//!   copy.
//! - A path gradient centres in the box where its `fillToRect` puts it and
//!   ends on the circle through the box's corners, as a shape's does.

use slideglance_draw::{
    Affine, DrawError, LinearGradient, Paint, Point, RadialGradient, Rect, Spread,
};
use typecore_text::applied::TextFill;
use typecore_text::drawn::DrawnLine;

use crate::fill::stops::gradient_stops;
use crate::fill::{gradient::POINT_PX, gradient::end_radius, gradient::linear_ends};
use crate::spec::fill::gradient_of;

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
    let spec = gradient_of(stops, fill);
    let Some(stops) = gradient_stops(&spec)? else {
        return Ok(None);
    };
    if !b.has_area() {
        return Ok(None);
    }
    if spec.kind.is_path() {
        let (fx, fy) = spec.center.unwrap_or((0.5, 0.5));
        let r = end_radius(
            b.width,
            b.height,
            (fx - 0.5) * b.width,
            (fy - 0.5) * b.height,
            POINT_PX,
        );
        let g = RadialGradient::new(
            Point::new(b.x + b.width / 2.0, b.y + b.height / 2.0),
            r,
            Point::new(b.x + fx * b.width, b.y + fy * b.height),
            0.0,
            stops,
        )?;
        return Ok(Some(Paint::Radial(Box::new(g))));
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
