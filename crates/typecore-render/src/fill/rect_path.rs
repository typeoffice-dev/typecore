//! The two path gradients SVG has no gradient for: rectangles out from a
//! focus box (`path="rect"`, and a `@shadeToTitle` background), and the
//! shape's own outline shrunk towards its focus (`path="shape"`).

use slideglance_color::ResolvedColor;
use slideglance_draw::{
    Affine, DrawError, Fill, FillRule, Group, Item, LinearGradient, Paint, Path, PathBuilder,
    PathItem, Pattern, Point, Rect, Spread, Stops, Stroke,
};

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
/// ran parallel to each side and met on the diagonals to its centre). A
/// gradient's own focus is a point, a box of no size; a `@shadeToTitle`
/// background's is the title's box, whose inside is the first stop
/// (`probes/background.pptx` slide 4). `transform` places the pattern.
pub fn rect_path_pattern(
    stops: &Stops,
    (x, y, w, h): (f64, f64, f64, f64),
    (fl, ft, fr, fb): (f64, f64, f64, f64),
    transform: Affine,
) -> Result<Paint, DrawError> {
    let (x2, y2) = (x + w, y + h);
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
    let mut bands = Vec::with_capacity(5);
    let mut first_paint = None;
    for (a, b, c, d, (from, to)) in sides {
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
        band.stroke = Some(Stroke::new(paint.clone(), 0.5)?);
        bands.push(Item::Path(band));
        first_paint.get_or_insert(paint);
    }
    if let Some(paint) = first_paint
        && fr > fl
        && fb > ft
    {
        // The focus box itself lies before every band's start, where each
        // gradient pads with its first stop.
        bands.push(Item::Path(PathItem::filled(
            Path::rect(Rect::new(fl, ft, fr - fl, fb - ft))?,
            Fill {
                paint,
                rule: FillRule::NonZero,
            },
        )));
    }
    let pattern = Pattern::new(Rect::new(x, y, w, h), transform, bands)?;
    Ok(Paint::Pattern(Box::new(pattern)))
}

/// A `path="shape"` gradient over the shape drawn by `outline` (its one
/// path, in the shape's own `w` by `h` box), as a pattern of nested copies of
/// that outline.
///
/// PowerPoint 16.113.4 draws the gradient's rings as the shape's own outline
/// shrunk towards the box's centre, the first stop at the centre and the
/// last on the outline (`probes/effects.pptx` slide 48: a triangle drew
/// rings that were triangles, thickest at its base, where a rectangular path
/// gradient drew rings with a flat top). The pattern lays the rings from the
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
    let (fx, fy) = fill.center.unwrap_or((0.5, 0.5));
    let (cx, cy) = (fx * w, fy * h);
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
        let scale = 1.0 - f64::from(ring) / f64::from(SHAPE_RINGS);
        let Some(colour) = ring_colour(ring) else {
            return Ok(None);
        };
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            outline.clone(),
            solid(colour),
        ))]);
        group.transform = Affine::translate(cx, cy)
            .then(Affine::scale(scale, scale))
            .then(Affine::translate(-cx, -cy));
        rings.push(Item::Group(group));
    }
    let pattern = Pattern::new(Rect::new(0.0, 0.0, w, h), Affine::IDENTITY, rings)?;
    Ok(Some(Paint::Pattern(Box::new(pattern))))
}
