//! What a display list holds, as the drawing tests assert it: its paths with their boxes,
//! fills and lines, its runs of text, and what its groups carry.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Item, LineCap, Paint, PathEl, Point, Primitive, Rect};

use crate::fill::tight_bounds;

/// The colour `hex` names, opaque.
pub fn colour(hex: &str) -> ResolvedColor {
    ResolvedColor::opaque(Rgb::from_hex(hex).expect("a colour"))
}

/// One path a drawing drew: its box on the frame, its fill and its line.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub bounds: Rect,
    pub fill: Option<ResolvedColor>,
    pub stroke: Option<(ResolvedColor, f64)>,
    /// Whether a group above it carries a filter or a mask.
    pub filtered: bool,
    /// Whether the path holds a curve.
    pub curved: bool,
    /// The stroke's dash lengths, px; empty for a solid line.
    pub dash: Vec<f64>,
    /// The end point of each of the path's elements, on the frame.
    pub points: Vec<(f64, f64)>,
    /// The stroke's cap.
    pub cap: Option<LineCap>,
    /// Whether the fill is a linear gradient.
    pub linear: bool,
    /// Whether the fill is a pattern, which a picture fill paints with.
    pub pattern: bool,
}

/// A path or a run of text a drawing drew.
#[derive(Clone, Debug)]
pub enum Leaf {
    Path(Drawn),
    Run(Run),
}

/// Every path and every run of text of `items`, groups entered and their transforms applied, in drawing
/// order.
pub fn leaves(items: &[Item]) -> Vec<Leaf> {
    let mut out = Vec::new();
    walk(items, Affine::IDENTITY, false, &mut out);
    out
}

/// Every path of `items`, groups entered and their transforms applied, in drawing order.
pub fn paths(items: &[Item]) -> Vec<Drawn> {
    let path = |leaf| match leaf {
        Leaf::Path(path) => Some(path),
        Leaf::Run(_) => None,
    };
    leaves(items).into_iter().filter_map(path).collect()
}

fn walk(items: &[Item], at: Affine, filtered: bool, out: &mut Vec<Leaf>) {
    for item in items {
        match item {
            Item::Path(p) => {
                let solid = |paint: &Paint| match paint {
                    Paint::Solid(c) => Some(*c),
                    _ => None,
                };
                out.push(Leaf::Path(Drawn {
                    bounds: at.covering(tight_bounds(&p.path)),
                    fill: p.fill.as_ref().and_then(|f| solid(&f.paint)),
                    stroke: p
                        .stroke
                        .as_ref()
                        .and_then(|s| solid(&s.paint).map(|c| (c, s.width()))),
                    filtered,
                    curved: p
                        .path
                        .elements()
                        .iter()
                        .any(|e| matches!(e, PathEl::CubicTo(..) | PathEl::QuadTo(..))),
                    dash: p
                        .stroke
                        .as_ref()
                        .and_then(|s| s.dash.as_ref())
                        .map(|d| d.lengths().to_vec())
                        .unwrap_or_default(),
                    points: p
                        .path
                        .elements()
                        .iter()
                        .filter_map(|e| match e {
                            PathEl::MoveTo(q) | PathEl::LineTo(q) | PathEl::QuadTo(_, q) => {
                                Some(*q)
                            }
                            PathEl::CubicTo(_, _, q) => Some(*q),
                            PathEl::Close => None,
                        })
                        .map(|q| {
                            let q = at.apply(q);
                            (q.x, q.y)
                        })
                        .collect(),
                    cap: p.stroke.as_ref().map(|s| s.cap),
                    linear: p
                        .fill
                        .as_ref()
                        .is_some_and(|f| matches!(f.paint, Paint::Linear(_))),
                    pattern: p
                        .fill
                        .as_ref()
                        .is_some_and(|f| matches!(f.paint, Paint::Pattern(_))),
                }));
            }
            Item::Glyphs(run) => {
                let o = at.apply(run.origin());
                let (from, along) = (
                    at.apply(Point::new(0.0, 0.0)),
                    at.apply(Point::new(1.0, 0.0)),
                );
                let turn = libm::atan2(along.y - from.y, along.x - from.x).to_degrees();
                out.push(Leaf::Run(Run {
                    text: run.text().to_owned(),
                    x: o.x,
                    y: o.y,
                    size: run.size(),
                    fill: run.fill.as_ref().and_then(|f| match &f.paint {
                        Paint::Solid(c) => Some(*c),
                        _ => None,
                    }),
                    turned: along.y != from.y,
                    turn,
                }));
            }
            Item::Group(g) => walk(
                &g.items,
                at.then(g.transform),
                filtered || g.filter.is_some() || g.mask.is_some(),
                out,
            ),
            Item::Picture(_) | Item::Warp(_) => {}
        }
    }
}

/// The paths of `items` filled with `hex`.
pub fn filled(items: &[Item], hex: &str) -> Vec<Drawn> {
    let c = colour(hex);
    paths(items)
        .into_iter()
        .filter(|d| d.fill.is_some_and(|f| f.rgb == c.rgb))
        .collect()
}

/// The paths of `items` stroked in `hex`.
pub fn stroked(items: &[Item], hex: &str) -> Vec<Drawn> {
    let c = colour(hex);
    paths(items)
        .into_iter()
        .filter(|d| d.stroke.is_some_and(|(s, _)| s.rgb == c.rgb))
        .collect()
}

/// Whether `a` and `b` are within `tolerance` of each other.
pub fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

/// One run of text a drawing drew: what it says, where its pen starts on the frame, its size
/// in px and its colour.
#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub fill: Option<ResolvedColor>,
    /// Whether a group above it turns it.
    pub turned: bool,
    /// How far the groups above it turn it, degrees clockwise.
    pub turn: f64,
}

/// Every run of text of `items`, groups entered, in drawing order.
pub fn runs(items: &[Item]) -> Vec<Run> {
    let run = |leaf| match leaf {
        Leaf::Run(run) => Some(run),
        Leaf::Path(_) => None,
    };
    leaves(items).into_iter().filter_map(run).collect()
}

/// The runs of `items` that say `text`.
pub fn runs_of(items: &[Item], text: &str) -> Vec<Run> {
    runs(items).into_iter().filter(|r| r.text == text).collect()
}

/// The numbers among the runs of `items`, with where each starts, in drawing order.
pub fn numbers(items: &[Item]) -> Vec<(f64, f64, f64)> {
    runs(items)
        .into_iter()
        .filter_map(|r| r.text.parse::<f64>().ok().map(|v| (v, r.x, r.y)))
        .collect()
}

/// The filled paths of `items`, in drawing order: the bars, slices and areas of a plot with
/// no legend and no marker.
pub fn fills(items: &[Item]) -> Vec<Drawn> {
    paths(items)
        .into_iter()
        .filter(|d| d.fill.is_some())
        .collect()
}

/// The fill of `d` as `RRGGBB`.
pub fn hex(d: &Drawn) -> String {
    d.fill.map_or_else(String::new, |c| {
        format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b)
    })
}

/// What the groups of `items` carry, groups entered: the colours their filters flood, how
/// many lean or squash what they hold (a scaled or skewed shadow's copy), and how many cut
/// what they hold.
#[derive(Debug, Default)]
pub struct Groups {
    pub floods: Vec<Rgb>,
    pub leaning: usize,
    pub clipped: usize,
}

/// The [`Groups`] of `items`.
pub fn groups(items: &[Item]) -> Groups {
    let mut out = Groups::default();
    walk_groups(items, &mut out);
    out
}

fn walk_groups(items: &[Item], out: &mut Groups) {
    for item in items {
        if let Item::Group(g) = item {
            if let Some(filter) = &g.filter {
                for p in filter.primitives() {
                    if let Primitive::Flood { color } = p {
                        out.floods.push(color.rgb);
                    }
                }
            }
            if !g.transform.is_axis_aligned() {
                out.leaning += 1;
            }
            if g.clip.is_some() {
                out.clipped += 1;
            }
            walk_groups(&g.items, out);
        }
    }
}

/// The unfilled two-point lines of `items`: `(x1, y1, x2, y2)` and the stroke's colour.
pub fn segments(items: &[Item]) -> Vec<(f64, f64, f64, f64, String)> {
    paths(items)
        .into_iter()
        .filter(|d| d.fill.is_none() && d.points.len() == 2)
        .filter_map(|d| {
            let (c, _) = d.stroke?;
            let (a, b) = (d.points[0], d.points[1]);
            Some((
                a.0,
                a.1,
                b.0,
                b.1,
                format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b),
            ))
        })
        .collect()
}

/// The advance of the glyphs of the last run of `items` saying `text`.
pub fn last_width(items: &[Item], text: &str) -> f64 {
    fn walk(items: &[Item], text: &str, last: &mut f64) {
        for item in items {
            match item {
                Item::Glyphs(run) if run.text() == text => {
                    *last = run.glyphs().iter().map(|g| g.advance).sum();
                }
                Item::Group(g) => walk(&g.items, text, last),
                _ => {}
            }
        }
    }
    let mut last = 0.0;
    walk(items, text, &mut last);
    last
}
