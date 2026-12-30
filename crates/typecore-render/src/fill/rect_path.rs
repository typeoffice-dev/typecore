//! The two path gradients SVG has no gradient for: rectangles out from a
//! focus box (`path="rect"`, and a `@shadeToTitle` background), and the
//! shape's own outline laid into boxes between where the gradient starts and
//! the shape's box (`path="shape"`).

use typecore_color::ResolvedColor;
use typecore_draw::{
    Affine, DrawError, Fill, FillRule, Group, Item, LinearGradient, Paint, Path, PathBuilder,
    PathItem, Pattern, Point, Rect, Spread, Stops, Stroke,
};

use super::gradient::{Area, end_box, start_box};
use super::stops::colour_at;
use crate::spec::GradientSpec;

/// How many rings a `path="shape"` gradient is drawn in. Sixty-four keep
/// each ring within a sixty-fourth of the gradient's run, a step under one
/// level of the cosine profile's steepest channel over a typical shape.
const SHAPE_RINGS: u32 = 64;

/// A `path="rect"` gradient over the box at `x`, `y`, `w` by `h` running
/// out from the focus box `(left, top, right, bottom)`, as a pattern of four
/// bands, one per side, each running from the focus's matching edge straight
/// to its side. The bands meet along the lines from the focus's corners to
/// the box's, which is where PowerPoint 16.113.4's rings turn
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slide 47: a rectangle's rings
/// ran parallel to each side and met on the diagonals to its centre). The
/// inside of the focus is the first stop: of what a gradient's `a:fillToRect`
/// leaves of the box (PowerPoint 16.114, `testing/powerpoint-probes/overlay-blends`),
/// as of the title's box for a `@shadeToTitle` background
/// (`probes/background.pptx` slide 4). `transform` places the pattern.
///
/// The bands end on the box `end` ([`end_box`](super::gradient::end_box)). Past it lies the last stop,
/// and past a side of it that the focus reaches the first, as in letters and in tall boxes PowerPoint
/// 16.114 drew over a tile of a quarter of them; it left what lies past such a tile bare in square ones
/// (`tile-runs`).
pub fn rect_path_pattern(
    stops: &Stops,
    within: Area,
    end: Area,
    focus: (f64, f64, f64, f64),
    transform: Affine,
) -> Result<Paint, DrawError> {
    // A pattern's items are drawn from its tile's top left corner.
    let (ox, oy, width, height) = within;
    let (mut fl, mut ft, mut fr, mut fb) = (focus.0 - ox, focus.1 - oy, focus.2 - ox, focus.3 - oy);
    let (mut x, mut y) = (end.0 - ox, end.1 - oy);
    let (mut x2, mut y2) = (x + end.2, y + end.3);
    let (left, top) = (x.min(0.0), y.min(0.0));
    let (right, bottom) = (x2.max(width), y2.max(height));
    let reach = |focus: &mut f64, side: &mut f64, past: f64, whole: f64| {
        if (*focus - *side).abs() <= whole * 1e-9 {
            (*focus, *side) = (past, past);
        }
    };
    reach(&mut fl, &mut x, left, end.2);
    reach(&mut fr, &mut x2, right, end.2);
    reach(&mut ft, &mut y, top, end.3);
    reach(&mut fb, &mut y2, bottom, end.3);
    // Each band: the box's side from `a` to `b`, the focus's matching edge
    // from `c` to `d`, and the gradient's run from the focus edge to the
    // side.
    let sides = [
        ((x, y), (x2, y), (fr, ft), (fl, ft), ((fl, ft), (fl, y))),
        ((x2, y), (x2, y2), (fr, fb), (fr, ft), ((fr, ft), (x2, ft))),
        ((x2, y2), (x, y2), (fl, fb), (fr, fb), ((fl, fb), (fl, y2))),
        ((x, y2), (x, y), (fl, ft), (fl, fb), ((fl, ft), (x, ft))),
    ];
    let band_paint = |from: (f64, f64), to: (f64, f64)| {
        Paint::Linear(Box::new(LinearGradient {
            start: Point::new(from.0, from.1),
            end: Point::new(to.0, to.1),
            stops: stops.clone(),
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        }))
    };
    let mut bands = Vec::with_capacity(6);
    if let Some(last) = stops.as_slice().last()
        && (left < x || top < y || right > x2 || bottom > y2)
    {
        let mut around = PathBuilder::new();
        for (l, t, r, b) in [(left, top, right, bottom), (x, y, x2, y2)] {
            around
                .move_to(l, t)
                .line_to(r, t)
                .line_to(r, b)
                .line_to(l, b)
                .close();
        }
        bands.push(Item::Path(PathItem::filled(
            around.finish()?,
            Fill {
                paint: Paint::Solid(last.color),
                rule: FillRule::EvenOdd,
            },
        )));
    }
    for (a, b, c, d, (from, to)) in sides {
        // A side the focus reaches leaves no band to it.
        if from == to {
            continue;
        }
        let paint = band_paint(from, to);
        let mut path = PathBuilder::new();
        path.move_to(a.0, a.1)
            .line_to(b.0, b.1)
            .line_to(c.0, c.1)
            .line_to(d.0, d.1)
            .close();
        let mut band = PathItem::filled(
            path.finish()?,
            Fill {
                paint: paint.clone(),
                rule: FillRule::NonZero,
            },
        );
        // A half-pixel stroke of the band's own paint closes the seam
        // between two bands.
        band.stroke = Some(Stroke::new(paint, 0.5)?);
        bands.push(Item::Path(band));
    }
    if let Some(first) = stops.as_slice().first()
        && fr > fl
        && fb > ft
    {
        bands.push(Item::Path(PathItem::filled(
            Path::rect(Rect::new(fl, ft, fr - fl, fb - ft))?,
            Fill {
                paint: Paint::Solid(first.color),
                rule: FillRule::NonZero,
            },
        )));
    }
    let pattern = Pattern::new(Rect::new(ox, oy, width, height), transform, bands)?;
    Ok(Paint::Pattern(Box::new(pattern)))
}

/// A `path="shape"` gradient over the shape drawn by `outline` (its one
/// path, in the shape's own `w` by `h` box), as a pattern of nested copies of
/// that outline.
///
/// PowerPoint 16.113.4 draws the gradient's rings as the shape's own outline
/// shrunk towards where the gradient starts, the first stop there and the
/// last on the outline (`probes/effects.pptx` slide 48: a triangle drew
/// rings that were triangles, thickest at its base, where a rectangular path
/// gradient drew rings with a flat top). Each ring is the outline laid into a
/// box between the part of the box the gradient's `a:fillToRect` leaves, which
/// holds the first stop, and the box it ends on (PowerPoint 16.114,
/// `testing/powerpoint-probes/overlay-blends`). The pattern lays the rings from the
/// outline in, each its band's colour; the shape's outline clips them as the
/// pattern is a fill.
///
/// `None` where a pattern of copies would draw something else: a gradient
/// with a translucent stop, whose overlapping rings would accumulate their
/// alpha, a box with no area, or a gradient with no stops.
pub fn shape_path_pattern(
    fill: &GradientSpec,
    outline: &Path,
    (w, h): (f64, f64),
) -> Result<Option<Paint>, DrawError> {
    let translucent = fill.stops.iter().any(|stop| stop.color.alpha < 1.0);
    if translucent || w <= 0.0 || h <= 0.0 {
        return Ok(None);
    }
    let area = (0.0, 0.0, w, h);
    let (left, top, right, bottom) = start_box(fill, area);
    let end = end_box(fill, area);
    let ring_colour = |ring: u32| {
        let reach = 1.0 - (f64::from(ring) + 0.5) / f64::from(SHAPE_RINGS);
        colour_at(fill, reach)
    };
    let solid = |color: ResolvedColor| Fill {
        paint: Paint::Solid(color),
        rule: FillRule::NonZero,
    };
    let Some(outer) = ring_colour(0) else {
        return Ok(None);
    };
    let mut rings = vec![Item::Path(PathItem::filled(
        Path::rect(Rect::new(0.0, 0.0, w, h))?,
        solid(outer),
    ))];
    for ring in 1..SHAPE_RINGS {
        // The box this ring's outline is laid into, between the start and the whole box.
        let out = 1.0 - f64::from(ring) / f64::from(SHAPE_RINGS);
        let between = |start: f64, end: f64| start + (end - start) * out;
        let (x, y) = (between(left, end.0), between(top, end.1));
        let across = (between(right, end.0 + end.2) - x) / w;
        let down = (between(bottom, end.1 + end.3) - y) / h;
        let Some(colour) = ring_colour(ring) else {
            return Ok(None);
        };
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            outline.clone(),
            solid(colour),
        ))]);
        group.transform = Affine::translate(x, y).then(Affine::scale(across, down));
        rings.push(Item::Group(group));
    }
    let pattern = Pattern::new(Rect::new(0.0, 0.0, w, h), Affine::IDENTITY, rings)?;
    Ok(Some(Paint::Pattern(Box::new(pattern))))
}
