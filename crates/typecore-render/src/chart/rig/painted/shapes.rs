//! The shapes a drawing paints, as a page of PowerPoint's states them.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, EdgeMode, GradientStop, Group, Item, Paint, Path, PathEl, PathItem, Pattern,
    Point, Primitive, Rect, Stops,
};

use crate::chart::common::pt_px;
use crate::chart::common::within::BEFORE_THE_EDGE;
use crate::fill::tight_bounds;

/// How far two copies of a stacked picture may be apart and one, pt.
const STACKED_WITHIN: f64 = 0.01;

/// How near the outline of a line is told, px.
const OUTLINED_WITHIN: f64 = 0.01;

/// What a shape is painted in, its lengths in pt.
#[derive(Clone, Debug)]
pub(super) enum What {
    Fill(ResolvedColor),
    Line {
        colour: ResolvedColor,
        width: f64,
    },
    /// A gradient: the colours at the ends of its run, and where it begins and ends or, of a round one, its
    /// middle and its radius.
    Shade {
        ends: [Rgb; 2],
        run: Vec<f64>,
    },
    /// A preset pattern of two colours.
    Hatch(Vec<Rgb>),
    /// A picture: the box it is laid in and the one its copies repeat by, two copies wide or high where every
    /// other one is turned over, each its left, its top, its width and its height.
    Picture {
        laid: [f64; 4],
        cell: [f64; 4],
    },
    /// The shadow of an opaque shape, or those of shapes one after another, without a blur.
    Shadow(ResolvedColor),
}

/// A shape a chart paints: what in, and the left, the top, the right and the foot of what shows of it, pt.
#[derive(Clone, Debug)]
pub(super) struct Painted {
    pub(super) what: What,
    pub(super) shape: [f64; 4],
}

fn pt(px: f64) -> f64 {
    px / pt_px(1.0)
}

/// The sides of `bounds`, pt.
fn sides(bounds: Rect) -> [f64; 4] {
    [bounds.x, bounds.y, bounds.right(), bounds.bottom()].map(pt)
}

/// `bounds` as its left, its top, its width and its height, pt.
fn laid(bounds: Rect) -> [f64; 4] {
    [bounds.x, bounds.y, bounds.width, bounds.height].map(pt)
}

/// The box round the boxes `a` and `b`, each its left, its top, its right and its foot.
pub(super) fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [left, top] = [0, 1].map(|side| a[side].min(b[side]));
    let [right, foot] = [2, 3].map(|side| a[side].max(b[side]));
    [left, top, right, foot]
}

/// The box `a` and `b` have in common, `None` for none.
fn shared(a: Rect, b: Rect) -> Option<Rect> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, foot) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (left <= right && top <= foot).then(|| Rect::new(left, top, right - left, foot - top))
}

/// The box `clip` cuts what is laid `at` at. PowerPoint's page moves each edge of the box that cuts what a
/// chart draws to the last whole point before it, where a drawing cuts at a whole pixel.
fn cut_at(clip: &Clip, at: Affine) -> Rect {
    let held = at.covering(tight_bounds(&clip.path));
    if clip.edges != EdgeMode::Crisp {
        return held;
    }
    let whole = |edge: f64| pt_px((pt(edge + BEFORE_THE_EDGE) + 1e-6).floor());
    let (left, top) = (whole(held.x), whole(held.y));
    let (right, foot) = (whole(held.right()), whole(held.bottom()));
    Rect::new(left, top, right - left, foot - top)
}

/// The pieces of `path`, each from where the pen is set down.
fn pieces(path: &Path) -> Vec<Path> {
    let mut out: Vec<Vec<PathEl>> = Vec::new();
    for element in path.elements() {
        match out.last_mut() {
            Some(piece) if !matches!(element, PathEl::MoveTo(_)) => piece.push(*element),
            _ => out.push(vec![*element]),
        }
    }
    let pieces = out.into_iter().filter(|piece| piece.len() > 1);
    pieces
        .map(|piece| Path::new(piece).expect("a piece"))
        .collect()
}

/// The colours a run begins and ends in.
fn ends(stops: &Stops) -> [Rgb; 2] {
    let stops = stops.as_slice();
    let end = |stop: Option<&GradientStop>| stop.expect("a stop").color.rgb;
    [end(stops.first()), end(stops.last())]
}

impl Painted {
    /// What `items` paint, in the order they do. What lies in a group with a filter or a mask is a picture on
    /// PowerPoint's page and left out, but for the shadow of an opaque shape without a blur.
    pub(super) fn all(items: &[Item]) -> Vec<Self> {
        let mut out = Vec::new();
        Self::walk(items, Affine::IDENTITY, None, &mut out);
        out
    }

    fn walk(items: &[Item], at: Affine, cut: Option<Rect>, out: &mut Vec<Self>) {
        for item in items {
            match item {
                Item::Path(path) => Self::path(path, at, cut, out),
                Item::Group(group) if group.filter.is_none() && group.mask.is_none() => {
                    let at = at.then(group.transform);
                    let own = group.clip.as_ref().map(|clip| cut_at(clip, at));
                    let cut = match (cut, own) {
                        (Some(a), Some(b)) => match shared(a, b) {
                            Some(cut) => Some(cut),
                            None => continue,
                        },
                        (a, b) => a.or(b),
                    };
                    Self::walk(&group.items, at, cut, out);
                }
                Item::Group(group) => Self::shadow(group, at, cut, out),
                Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => {}
            }
        }
    }

    /// Puts what `path` paints into `out`: each piece in one colour by itself, and what holds more than one
    /// colour over all of them.
    fn path(path: &PathItem, at: Affine, cut: Option<Rect>, out: &mut Vec<Self>) {
        let shown = |path: &Path| {
            let held = at.covering(tight_bounds(path));
            let left = cut.map_or(Some(held), |cut| shared(held, cut));
            left.map(sides)
        };
        let boxes = || {
            let pieces = pieces(&path.path).into_iter();
            pieces.filter_map(|piece| shown(&piece))
        };
        match path.fill.as_ref().map(|fill| &fill.paint) {
            Some(Paint::Solid(colour)) if colour.alpha > 0.0 => {
                let what = What::Fill(*colour);
                out.extend(boxes().map(|shape| Self {
                    what: what.clone(),
                    shape,
                }));
            }
            None | Some(Paint::Solid(_)) => {}
            Some(paint) => {
                if let Some(shape) = shown(&path.path) {
                    let what = What::of(paint, at);
                    Self { what, shape }.stacked(out);
                }
            }
        }
        // A page in PDF holds no line of width 0.
        let Some(stroke) = path.stroke.as_ref().filter(|stroke| stroke.width() > 0.0) else {
            return;
        };
        let (across, _) = at.axis_scales();
        let width = stroke.width() * across;
        if let Paint::Solid(colour) = &stroke.paint {
            let what = What::Line {
                colour: *colour,
                width: pt(width),
            };
            out.extend(boxes().map(|shape| Self {
                what: what.clone(),
                shape,
            }));
        } else {
            let ruled = path.path.stroke_outline(stroke, OUTLINED_WITHIN);
            if let Some(shape) = shown(&ruled.expect("the outline of a line")) {
                let what = What::of(&stroke.paint, at);
                out.push(Self { what, shape });
            }
        }
    }

    /// Puts this into `out`, one with the copy of a stacked picture that it stands on or beside.
    fn stacked(self, out: &mut Vec<Self>) {
        if let (
            What::Picture { laid: own, .. },
            Some(Self {
                what: What::Picture { laid, .. },
                shape,
            }),
        ) = (&self.what, out.last_mut())
        {
            let near = |a: f64, b: f64| (a - b).abs() <= STACKED_WITHIN;
            let [left, top, right, foot] = self.shape;
            let one_copy =
                right - left <= own[2] + STACKED_WITHIN && foot - top <= own[3] + STACKED_WITHIN;
            let beside = near(right, shape[0]) || near(left, shape[2]);
            let over = near(foot, shape[1]) || near(top, shape[3]);
            let sized = near(own[2], laid[2]) && near(own[3], laid[3]);
            if one_copy && sized && (beside || over) {
                *shape = union(*shape, self.shape);
                return;
            }
        }
        out.push(self);
    }

    /// Puts the shadow `group` draws into `out` where it is one without a blur, one with the shadow before it.
    /// The shadow of what shows what lies behind it is a picture on PowerPoint's page.
    fn shadow(group: &Group, at: Affine, cut: Option<Rect>, out: &mut Vec<Self>) {
        let primitives = group.filter.as_ref().map(|filter| filter.primitives());
        // A preset shadow is a copy that has no blur to state.
        let Some(
            [
                Primitive::GaussianBlur {
                    std_dev_x: 0.0,
                    std_dev_y: 0.0,
                    ..
                },
                Primitive::Flood { color },
                Primitive::Composite { .. },
            ]
            | [Primitive::Flood { color }, Primitive::Composite { .. }],
        ) = primitives
        else {
            return;
        };
        let mut cast = Vec::new();
        Self::walk(&group.items, at.then(group.transform), cut, &mut cast);
        let grown = |one: &Self| {
            let by = match one.what {
                What::Line { width, .. } => width / 2.0,
                _ => 0.0,
            };
            let [left, top, right, foot] = one.shape;
            let grown = [left - by, top - by, right + by, foot + by].map(pt_px);
            let [left, top, right, foot] = grown;
            let grown = Rect::new(left, top, right - left, foot - top);
            cut.map_or(Some(grown), |cut| shared(grown, cut)).map(sides)
        };
        let opaque = cast.iter().all(|one| match one.what {
            What::Fill(colour) | What::Line { colour, .. } => colour.alpha >= 1.0,
            _ => true,
        });
        let Some(shape) = cast.iter().filter_map(grown).reduce(union) else {
            return;
        };
        if !opaque {
            return;
        }
        match out.last_mut() {
            Some(Self {
                what: What::Shadow(before),
                shape: held,
            }) if before == color => *held = union(*held, shape),
            _ => out.push(Self {
                what: What::Shadow(*color),
                shape,
            }),
        }
    }
}

impl What {
    /// `paint` of more than one colour, laid `at`.
    fn of(paint: &Paint, at: Affine) -> Self {
        match paint {
            Paint::Solid(colour) => Self::Fill(*colour),
            Paint::Linear(run) => {
                let at = at.then(run.transform);
                let (dx, dy) = (run.end.x - run.start.x, run.end.y - run.start.y);
                let [start, end, beside] = [
                    run.start,
                    run.end,
                    Point::new(run.start.x - dy, run.start.y + dx),
                ]
                .map(|point| at.apply(point));
                // The run stands square to the lines of one colour, which a map that stretches one way more
                // than the other leaves square to the line between the ends no longer.
                let (across, down) = (beside.x - start.x, beside.y - start.y);
                let size = libm::hypot(across, down);
                let (nx, ny) = (down / size, -across / size);
                let length = (end.x - start.x) * nx + (end.y - start.y) * ny;
                let (x, y) = (start.x + nx * length, start.y + ny * length);
                Self::Shade {
                    ends: ends(&run.stops),
                    run: [start.x, start.y, x, y].map(pt).to_vec(),
                }
            }
            Paint::Radial(round) => {
                let at = at.then(round.transform);
                let center = round.center();
                let middle = at.apply(center);
                let rim = at.apply(Point::new(center.x + round.radius(), center.y));
                let radius = libm::hypot(rim.x - middle.x, rim.y - middle.y);
                Self::Shade {
                    ends: ends(&round.stops),
                    run: [middle.x, middle.y, radius].map(pt).to_vec(),
                }
            }
            Paint::Pattern(pattern) => Self::pattern(pattern, at),
        }
    }

    /// The copies of a picture `pattern` holds, or the colours of a preset one.
    fn pattern(pattern: &Pattern, at: Affine) -> Self {
        let (mut picture, mut colours) = (None, Vec::new());
        for item in &pattern.items {
            item.visit(&mut |item| {
                match item {
                    Item::Picture(one) => picture = picture.or(Some(one.dest())),
                    Item::Path(path) => {
                        if let Some(Paint::Solid(colour)) = path.fill.as_ref().map(|f| &f.paint)
                            && !colours.contains(&colour.rgb)
                        {
                            colours.push(colour.rgb);
                        }
                    }
                    _ => {}
                }
                Ok(())
            })
            .expect("a walk");
        }
        let Some(dest) = picture else {
            return Self::Hatch(colours);
        };
        // The pictures of a pattern stand from the corner of its tile.
        let tile = pattern.tile();
        let dest = Rect::new(tile.x + dest.x, tile.y + dest.y, dest.width, dest.height);
        let way = at.then(pattern.transform);
        Self::Picture {
            laid: laid(way.covering(dest)),
            cell: laid(way.covering(tile)),
        }
    }
}
