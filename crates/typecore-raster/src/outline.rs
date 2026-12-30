//! Strokes as PowerPoint draws its lines (`testing/powerpoint-probes/axis-edges`):
//! a whole number of target pixels wide, at least one, the dashes keeping
//! the lengths of the stated width.
//!
//! - A shape's outline ([`EdgeMode::Crisp`]): the geometry fitted to its box
//!   with each of the box's edges moved to `floor(c + 0.5) - floor(n / 2) +
//!   n / 2`, where a band of `n` pixels about an edge at `c` centres, then
//!   anti-aliased: a side on the box is crisp at every phase, a side inside
//!   it lies where the fitted geometry puts it, a fraction of a pixel off
//!   the grid as often as not.
//! - A connector's line ([`EdgeMode::Anchored`]): the path moved whole so the
//!   top-left corner of its bounds lands where a band's centre would, then
//!   anti-aliased: its first segment is crisp, a segment a fractional number
//!   of pixels from the corner is not.
//! - A picture's line ([`EdgeMode::Outside`]): the line's path fitted to a box
//!   whose every edge is centred on the frame's edge rounded to a whole
//!   pixel and moved out by half the stated width, on a quarter pixel, then
//!   anti-aliased.
//! - A rectangle's inset line ([`EdgeMode::Inset`]): each side a band of
//!   `n` pixels centred on `E + floor((n - 1) / 2)` on the left and top and
//!   `E + 1 - floor(n / 2)` on the right and bottom, `E` the edge rounded
//!   to a whole pixel; a compound one ([`EdgeMode::InsetCompound`]) a whole
//!   pixel further in.
//! - The line round letters and a chart's lines ([`EdgeMode::Whole`]): the
//!   path left where it is ([`placed_width`]).
//!
//! A line's arrowheads and the mask splitting it into compound lines move
//! with it ([`Fit`], `typecore_draw::Snap`).

use typecore_draw::{EdgeMode, whole_width};
use vello_cpu::kurbo::{self, BezPath};

/// How near two target coordinates or scales are to be one.
const SAME: f64 = 1e-6;

/// Where a line drawn on the target's pixels goes: the map that moves its
/// path, once mapped through the item's transform, onto the target's
/// pixels, the whole width it is drawn at, and the scale its dashes take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    pub(crate) map: kurbo::Affine,
    pub(crate) width: f64,
    pub(crate) scale: f64,
    /// What the widths of the strokes moved with the line are multiplied
    /// by: the whole width over the stated one, as PowerPoint 16.114 draws
    /// a compound line's gaps at their fractions of the whole width and an
    /// open arrowhead's arms the whole width wide
    /// (`testing/powerpoint-probes/axis-edges`, `residue` and `residue2`).
    pub(crate) widen: f64,
    /// True when a widened stroke of two segments mitred where they meet
    /// (an open arrowhead) is moved so its miter's outer point stays where
    /// it was: the arrow's tip stays on the line's end.
    pub(crate) keep_tip: bool,
    /// True when the line is stroked before the map and stretched with it,
    /// as a line PowerPoint draws into a 3D scene's raster is.
    pub(crate) stretched: bool,
}

impl Fit {
    /// `path` and `style` as the target draws them under this fit, `at`
    /// mapping the path's space onto the target.
    pub(crate) fn stroke(
        &self,
        path: &BezPath,
        style: &kurbo::Stroke,
        at: kurbo::Affine,
    ) -> (BezPath, kurbo::Stroke) {
        let device = at * path.clone();
        (
            if self.stretched {
                device
            } else {
                self.map * device
            },
            target_style(style, self.scale, self.width),
        )
    }

    /// The transform a stroke from [`Fit::stroke`] or [`Fit::regrown`] is
    /// drawn through: the map for a stretched line, none otherwise.
    pub(crate) fn drawn_through(&self) -> kurbo::Affine {
        if self.stretched {
            self.map
        } else {
            kurbo::Affine::IDENTITY
        }
    }

    /// `path` laid out again in the box this fit moves `frame` to, from
    /// the same geometry laid out one unit `wider` and one unit `taller`
    /// (`typecore_draw::Growth`), mapped through `at` onto the target:
    /// where PowerPoint evaluates the geometry, in the moved box, rather
    /// than the geometry stretched on each axis. `None` when the three
    /// paths are not laid out element for element alike.
    pub(crate) fn regrown(
        &self,
        path: &BezPath,
        (wider, taller): (&BezPath, &BezPath),
        at: kurbo::Affine,
        frame: kurbo::Rect,
    ) -> Option<BezPath> {
        use kurbo::PathEl as E;
        let moved = at
            .inverse()
            .transform_rect_bbox((self.map * at).transform_rect_bbox(frame));
        let (dw, dh) = (
            moved.width() - frame.width(),
            moved.height() - frame.height(),
        );
        let shift = kurbo::Vec2::new(moved.x0 - frame.x0, moved.y0 - frame.y0);
        let point = |p: kurbo::Point, a: kurbo::Point, b: kurbo::Point| {
            p + (a - p) * dw + (b - p) * dh + shift
        };
        let (els, ws, ts) = (path.elements(), wider.elements(), taller.elements());
        if els.len() != ws.len() || els.len() != ts.len() {
            return None;
        }
        let mut out = BezPath::new();
        for ((el, w), t) in els.iter().zip(ws).zip(ts) {
            out.push(match (*el, *w, *t) {
                (E::MoveTo(p), E::MoveTo(a), E::MoveTo(b)) => E::MoveTo(point(p, a, b)),
                (E::LineTo(p), E::LineTo(a), E::LineTo(b)) => E::LineTo(point(p, a, b)),
                (E::QuadTo(c, p), E::QuadTo(ca, a), E::QuadTo(cb, b)) => {
                    E::QuadTo(point(c, ca, cb), point(p, a, b))
                }
                (E::CurveTo(c1, c2, p), E::CurveTo(c1a, c2a, a), E::CurveTo(c1b, c2b, b)) => {
                    E::CurveTo(point(c1, c1a, c1b), point(c2, c2a, c2b), point(p, a, b))
                }
                (E::ClosePath, E::ClosePath, E::ClosePath) => E::ClosePath,
                _ => return None,
            });
        }
        Some(at * out)
    }

    /// `style` as the target draws it under this fit.
    pub(crate) fn style(&self, style: &kurbo::Stroke) -> kurbo::Stroke {
        target_style(style, self.scale, self.width)
    }

    /// `path` and `style` of a stroke moved with the line (a mask's band
    /// that cuts a compound line's gap, an open arrowhead) as the target
    /// draws them: the path through the fit's map, the width `widen` times
    /// the stated one on the target, unscaled by the map, so a gap keeps its
    /// fraction of the line's whole width across a box the map stretches. A
    /// stroke of no width is as wide as the line, which has none either.
    /// `None` when `at` scales the two axes apart.
    pub(crate) fn moved_stroke(
        &self,
        path: &BezPath,
        style: &kurbo::Stroke,
        at: kurbo::Affine,
    ) -> Option<(BezPath, kurbo::Stroke)> {
        let scale = uniform_scale(at)?;
        let width = style.width * scale;
        let drawn = if width > 0.0 {
            width * self.widen
        } else {
            self.width
        };
        let target = target_style(style, scale, drawn);
        let mut device = self.map * at * path.clone();
        if self.keep_tip
            && style.join == kurbo::Join::Miter
            && let Some(shift) = tip_shift(&device, width, target.width)
        {
            device.apply_affine(kurbo::Affine::translate(shift));
        }
        Some((device, target))
    }
}

impl Fit {
    /// The fit with the strokes moved with the line widened as the line
    /// is: for its mask, or, with `keep_tip`, for its arrowheads.
    pub(crate) fn widened(self, stated: f64, keep_tip: bool) -> Self {
        let on_target = stated * self.scale;
        Self {
            // A line of no width states none to widen the strokes moved with
            // it by.
            widen: if on_target > 0.0 {
                self.width / on_target
            } else {
                1.0
            },
            keep_tip,
            ..self
        }
    }
}

/// The width, in the units of its path, of a line stated `stated` wide that
/// stays where its path puts it on the target `at` maps the path onto: whole
/// pixels for [`EdgeMode::Whole`], and for another one at least a pixel where
/// it is `sampled` (`typecore_draw::Coverage::Eighths`).
///
/// A map that scales the axes apart is read by the area it gives a pixel, and
/// one onto a line or a point leaves the width as it is.
pub(crate) fn placed_width(edges: EdgeMode, stated: f64, at: kurbo::Affine, sampled: bool) -> f64 {
    let scale = libm::sqrt(at.determinant().abs());
    if !scale.is_finite() || scale <= SAME {
        return stated;
    }
    match edges {
        EdgeMode::Whole => whole_width(stated, scale) / scale,
        _ if sampled => stated.max(scale.recip()),
        _ => stated,
    }
}

/// The fit of a line `width` wide along `path` whose edges are drawn by
/// `edges`, `at` mapping its space onto the target and `frame` the box its
/// geometry was laid out in: `None` for a line that stays where its path
/// puts it, or when `at` scales the two axes apart, which gives a stroke two
/// widths.
///
/// - [`EdgeMode::Crisp`]: the geometry fitted to `frame` (the path's bounds
///   when `None`) with each of its edges moved to where its band centres.
/// - [`EdgeMode::Anchored`]: the path moved whole so the top-left corner of
///   its bounds lands on a band's centre.
/// - [`EdgeMode::Outside`]: the path's box fitted to the box whose every
///   edge is centred on the frame's edge rounded to a whole pixel and moved
///   out by half the stated width, on a quarter pixel.
/// - [`EdgeMode::Inset`] and [`EdgeMode::InsetCompound`]: the path, a
///   rectangle, fitted to the band centres inside `frame`'s edges.
/// - [`EdgeMode::InsetShape`]: `frame` moved in by half the line's width
///   fitted to the band centres [`EdgeMode::InsetCompound`] places inside
///   its edges, the path (the geometry moved in by half the width) with it.
/// - [`EdgeMode::Scene`]: `frame` (the path's bounds when `None`) grown by
///   half the line's width fitted to that box rounded out to whole pixels,
///   the line stroked at its stated width, or a pixel wide for one of no
///   width, and stretched with the box.
/// - [`EdgeMode::SceneInset`]: the path's box grown by half the line's width
///   fitted to that box with each edge on the nearest whole pixel, stroked
///   and stretched as [`EdgeMode::Scene`] is.
pub(crate) fn line_fit(
    edges: EdgeMode,
    path: &BezPath,
    width: f64,
    at: kurbo::Affine,
    frame: Option<kurbo::Rect>,
) -> Option<Fit> {
    let scale = uniform_scale(at)?;
    let n = match edges {
        // One of no width is a pixel wide in a scene as well.
        EdgeMode::Scene | EdgeMode::SceneInset if width > 0.0 => width * scale,
        _ => (width * scale).round().max(1.0),
    };
    let bounds = kurbo::Shape::bounding_box(&(at * path.clone()));
    let map = match edges {
        EdgeMode::Smooth | EdgeMode::Whole => return None,
        EdgeMode::Crisp => {
            let from = device_box(frame, bounds, at);
            let to = kurbo::Rect::new(
                band_centre(from.x0, n),
                band_centre(from.y0, n),
                band_centre(from.x1, n),
                band_centre(from.y1, n),
            );
            fit_box(from, to)
        }
        EdgeMode::Anchored => kurbo::Affine::translate((
            band_centre(bounds.x0, n) - bounds.x0,
            band_centre(bounds.y0, n) - bounds.y0,
        )),
        EdgeMode::Outside => {
            let half = width * scale / 2.0;
            // Each edge of the line's box is centred on the frame's edge
            // rounded to a whole pixel and moved out by half the stated
            // width.
            let low = |c: f64| quarter((c + half + 0.5).floor() - half);
            let high = |c: f64| quarter((c - half + 0.5).floor() + half);
            let to = kurbo::Rect::new(
                low(bounds.x0),
                low(bounds.y0),
                high(bounds.x1),
                high(bounds.y1),
            );
            fit_box(bounds, to)
        }
        EdgeMode::Scene => {
            let half = n / 2.0;
            let from = device_box(frame, bounds, at).inflate(half, half);
            let to = kurbo::Rect::new(
                from.x0.floor(),
                from.y0.floor(),
                from.x1.ceil(),
                from.y1.ceil(),
            );
            fit_box(from, to)
        }
        EdgeMode::SceneInset => {
            let half = n / 2.0;
            let from = bounds.inflate(half, half);
            let near = |c: f64| (c + 0.5).floor();
            fit_box(
                from,
                kurbo::Rect::new(near(from.x0), near(from.y0), near(from.x1), near(from.y1)),
            )
        }
        EdgeMode::InsetShape => {
            let b = device_box(frame, bounds, at);
            let low = |e: f64| (e + 0.5).floor() + ((n - 1.0) / 2.0).floor() + 1.0;
            let high = |e: f64| (e + 0.5).floor() - (n / 2.0).floor();
            let half = width * scale / 2.0;
            fit_box(
                b.inset(-half),
                kurbo::Rect::new(low(b.x0), low(b.y0), high(b.x1), high(b.y1)),
            )
        }
        EdgeMode::Inset | EdgeMode::InsetCompound => {
            let b = device_box(frame, bounds, at);
            // A compound line lies a whole pixel further in than one line.
            let inward = if edges == EdgeMode::InsetCompound {
                1.0
            } else {
                0.0
            };
            let low = |e: f64| (e + 0.5).floor() + ((n - 1.0) / 2.0).floor() + inward;
            let high = |e: f64| (e + 0.5).floor() + 1.0 - (n / 2.0).floor() - inward;
            fit_box(
                bounds,
                kurbo::Rect::new(low(b.x0), low(b.y0), high(b.x1), high(b.y1)),
            )
        }
    };
    Some(Fit {
        map,
        width: n,
        scale,
        widen: 1.0,
        keep_tip: false,
        stretched: matches!(edges, EdgeMode::Scene | EdgeMode::SceneInset),
    })
}

/// The map taking `from`'s edges onto `to`'s on each axis; a box with no
/// extent on an axis is moved along it.
fn fit_box(from: kurbo::Rect, to: kurbo::Rect) -> kurbo::Affine {
    let fit = |lo: f64, hi: f64, a: f64, b: f64| {
        if hi - lo > SAME {
            let k = (b - a) / (hi - lo);
            (k, a - lo * k)
        } else {
            (1.0, a - lo)
        }
    };
    let (kx, ox) = fit(from.x0, from.x1, to.x0, to.x1);
    let (ky, oy) = fit(from.y0, from.y1, to.y0, to.y1);
    kurbo::Affine::new([kx, 0.0, 0.0, ky, ox, oy])
}

/// The target box of `frame` mapped through `at`, or `bounds` when there
/// is no frame.
fn device_box(frame: Option<kurbo::Rect>, bounds: kurbo::Rect, at: kurbo::Affine) -> kurbo::Rect {
    match frame {
        Some(f) => at.transform_rect_bbox(f),
        None => bounds,
    }
}

/// The scale `at` maps both axes by; `None` when it scales them apart,
/// which gives a stroke two widths, or not at all.
fn uniform_scale(at: kurbo::Affine) -> Option<f64> {
    let [a, b, c, d, _, _] = at.as_coeffs();
    let (sx, sy) = (libm::hypot(a, b), libm::hypot(c, d));
    if (sx - sy).abs() > SAME * sx.max(sy) || sx <= 0.0 {
        return None;
    }
    Some(sx)
}

/// The centre line of a band of `n` pixels about `c`, the band starting at
/// floor(c + 0.5) - floor(n / 2): a pixel's centre for an odd n, a pixel's
/// edge for an even one.
fn band_centre(c: f64, n: f64) -> f64 {
    (c + 0.5).floor() - (n / 2.0).floor() + n / 2.0
}

/// `c` on the nearest quarter pixel, a tie going up.
fn quarter(c: f64) -> f64 {
    (c * 4.0 + 0.5).floor() / 4.0
}

/// `style` on the target: `n` pixels wide, its dashes scaled by `scale`,
/// so they keep the lengths of the stated width.
fn target_style(style: &kurbo::Stroke, scale: f64, n: f64) -> kurbo::Stroke {
    let mut target = style.clone();
    target.width = n;
    target.dash_offset *= scale;
    for length in &mut target.dash_pattern {
        *length *= scale;
    }
    target
}

/// How far a stroke of two segments `a -> t -> b` mitred at `t` moves when
/// it widens from `from` to `to` so its miter's outer point stays put:
/// along the bisector into the opening, half the growth over the sine of
/// half the opening's angle. `None` for another path.
fn tip_shift(path: &BezPath, from: f64, to: f64) -> Option<kurbo::Vec2> {
    let [
        kurbo::PathEl::MoveTo(a),
        kurbo::PathEl::LineTo(t),
        kurbo::PathEl::LineTo(b),
    ] = path.elements()
    else {
        return None;
    };
    let (ua, ub) = ((*a - *t), (*b - *t));
    if ua.hypot() <= SAME || ub.hypot() <= SAME {
        return None;
    }
    let (ua, ub) = (ua / ua.hypot(), ub / ub.hypot());
    let bisector = ua + ub;
    if bisector.hypot() <= SAME {
        return None;
    }
    let sin_half = ua.cross(ub).abs() / bisector.hypot();
    if sin_half <= SAME {
        return None;
    }
    Some(bisector / bisector.hypot() * ((to - from) / 2.0 / sin_half))
}
