//! A chart element's fill, line and effects read with the page's palette, and the paths,
//! strokes and fills a chart draws with (SlideGlance 1's chart SVG attributes as items).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::kurbo::{BezPath, Circle, PathEl, Rect as KurboRect, RoundedRect, Shape as _};
use typecore_draw::{
    Affine, Coverage, EdgeMode, Fill as DrawFill, FillRule, Group, Item, Paint, Path, PathBuilder,
    PathItem, Point, Rect as DrawRect, Stroke,
};
use typecore_model::chart::ShapeLook;
use typecore_model::resolve::{Effects, Fill};
use typecore_model::schema::a;

use super::context::Env;
use super::scale::Rect;
use super::snap;
use crate::effects::spec::EffectsSpec;
use crate::error::RenderError;
use crate::fill::compound::stroke_mask;
use crate::fill::gradient::gradient_paint;
use crate::fill::outline::{by_area, stroke};
use crate::fill::{Placement, paint, tight_bounds};
use crate::shape::inset::moved_in;
use crate::spec::line::{Cap, Compound, LineFill};
use crate::spec::{FillSpec, OutlineSpec};

mod line;

pub(crate) use self::line::{
    Outline, UNSTATED_LINE_PT, line_or, outline_in, outline_of, plain_line,
};

/// The map from a path its caller moves to `at` in the chart to the page.
fn on_page(at: (f64, f64)) -> Affine {
    let (x, y) = snap::origin();
    Affine::translate(x + at.0, y + at.1)
}

/// `stroke` a whole number of pixels wide, at least one, each of them covered as its samples are.
fn in_whole_pixels(mut stroke: Stroke) -> Stroke {
    stroke.coverage = Coverage::Eighths;
    stroke
}

/// `path` in `fill` and `stroke`, each where given; `None` for neither. A stroke whose coverage is counted by
/// samples is drawn in whole pixels.
fn item(path: Path, fill: Option<DrawFill>, stroke: Option<Stroke>) -> Option<Item> {
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    let sampled = stroke
        .as_ref()
        .is_some_and(|stroke| stroke.coverage == Coverage::Eighths);
    Some(Item::Path(PathItem {
        path,
        fill,
        stroke,
        stroke_first: false,
        edges: if sampled {
            EdgeMode::Whole
        } else {
            EdgeMode::Smooth
        },
        frame: None,
        growth: None,
    }))
}

/// Whether `line` is drawn apart from the fill of the shape it runs round: in several lines, or moved into
/// the shape.
fn lies_apart(line: &OutlineSpec) -> bool {
    line.compound != Compound::Single || line.inset
}

/// The box a gradient in `line` runs over along `path` where that is made of straight strokes with flat ends:
/// what they cover, and past the end of each, not its start, half the width of the line. `None` for any other
/// path.
///
/// PowerPoint 16.114 for Mac ran the gradient of gridlines 222.4 pt long and 4 pt wide over 224.4 pt from
/// their left, that of tick marks from the end away from the axis to 2 pt past it, that of the slanted lines
/// between stacked bars over what they cover and 2 pt past their left ends, and that of a series line, whose
/// ends are round, 2 pt past either of them (`testing/powerpoint-probes/chart-styles`, `ruled`).
fn covered_by(path: &Path, line: &OutlineSpec) -> Option<DrawRect> {
    if !matches!(line.cap, None | Some(Cap::Butt)) {
        return None;
    }
    let half = line.width / 2.0;
    let mut covered: Option<KurboRect> = None;
    let mut start = None;
    for element in path.to_kurbo().elements() {
        match *element {
            PathEl::MoveTo(at) => start = Some(at),
            PathEl::LineTo(end) => {
                let from = start.take()?;
                let along = end - from;
                let length = along.hypot();
                if length <= 0.0 {
                    return None;
                }
                let (reach_x, reach_y) =
                    (half * along.y.abs() / length, half * along.x.abs() / length);
                let past = KurboRect::from_center_size(end, (line.width, line.width));
                let own = KurboRect::from_points(from, end)
                    .inflate(reach_x, reach_y)
                    .union(past);
                covered = Some(covered.map_or(own, |held| held.union(own)));
            }
            _ => return None,
        }
    }
    covered.map(|held| DrawRect::new(held.x0, held.y0, held.width(), held.height()))
}

/// `paths` as one path, none where there are none.
fn joined(paths: &[Path]) -> Result<Vec<Path>, RenderError> {
    let elements = paths.iter().flat_map(|path| path.to_kurbo().into_iter());
    let whole = BezPath::from_vec(elements.collect());
    if whole.elements().is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![Path::from_kurbo(&whole)?])
}

impl Env<'_> {
    /// The line `ln` states, a line of no fill kept in its place
    /// ([`Outline::fill`] `None`).
    pub(crate) fn outline(
        &self,
        ln: Option<&a::LineProperties>,
    ) -> Result<Option<Outline>, RenderError> {
        ln.map(|ln| outline_of(&self.paints(), ln)).transpose()
    }

    /// The line `ln` states, `None` where it states `a:noFill` (SlideGlance 1's
    /// `outline`, which drops such a line).
    pub(crate) fn drawn_outline(
        &self,
        ln: Option<&a::LineProperties>,
    ) -> Result<Option<Outline>, RenderError> {
        Ok(self.outline(ln)?.filter(|o| !o.no_fill))
    }

    /// The fill `fill` states; `None` where it states none.
    pub(crate) fn fill(&self, fill: Option<Fill<'_>>) -> Result<Option<FillSpec>, RenderError> {
        fill.map(|f| self.paints().fill(f, None)).transpose()
    }

    /// The effects `effects` states; `None` where it states none or an empty list.
    pub(crate) fn effects(
        &self,
        effects: Option<Effects<'_>>,
    ) -> Result<Option<EffectsSpec>, RenderError> {
        match effects {
            Some(e) => crate::effects::read(&self.paints(), e, None),
            None => Ok(None),
        }
    }

    /// The paint `fill` puts on `path`, whose points stand `to_page` on the page.
    fn paint(
        &self,
        fill: &FillSpec,
        path: &Path,
        to_page: Affine,
    ) -> Result<Option<Paint>, RenderError> {
        let mut sink = self.sink.borrow_mut();
        let sink = &mut *sink;
        let placement = Placement {
            to_page: Some(to_page),
            ..Placement::default()
        };
        paint(fill, path, placement, sink.list, &mut sink.notes)
    }

    /// `path` filled with `fill` and stroked with `line`, each where given and drawing
    /// something; `None` for neither. Pixels show the line a whole number of them wide, at least
    /// one ([`EdgeMode::Whole`]).
    ///
    /// PowerPoint 16.114 drew every line of a flat chart so in its pictures, slanted ones and ones
    /// stating `w="0"` too: gridlines, axes, the outlines of columns and the lines of series, from
    /// 0 to 2 pt wide (`testing/powerpoint-probes/text-outline-width`, `other-outlines`).
    pub(crate) fn path_item(
        &self,
        path: Path,
        fill: Option<&FillSpec>,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        self.path_item_at((0.0, 0.0), path, fill, line)
    }

    /// [`Self::path_item`] for a path whose caller moves it to `at` in the chart.
    pub(crate) fn path_item_at(
        &self,
        at: (f64, f64),
        path: Path,
        fill: Option<&FillSpec>,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        let fill = self.filled(at, &path, fill)?;
        if let Some(line) = line.filter(|line| lies_apart(line)) {
            let body = fill.map(|fill| Item::Path(PathItem::filled(path.clone(), fill)));
            let border = self.border_item(at, path, line, None)?;
            return Ok(match (body, border) {
                (Some(body), Some(border)) => Some(Item::Group(Group::new(vec![body, border]))),
                (body, border) => body.or(border),
            });
        }
        let stroke = match line {
            Some(line) => self.stroke(at, &path, line, None)?,
            None => None,
        };
        Ok(item(path, fill, stroke.map(in_whole_pixels)))
    }

    /// [`Self::path_item`] with the line exactly as wide as it states, fainter below a pixel and
    /// not drawn at width 0.
    ///
    /// PowerPoint 16.114 drew the lines of an extended chart so in its pictures: gridlines and the
    /// outlines of columns a quarter of a pixel wide at 500 EMU, three and a half at 0.75 pt
    /// (`testing/powerpoint-probes/chartex-drawing`, `lines`).
    pub(crate) fn path_item_as_stated(
        &self,
        path: Path,
        fill: Option<&FillSpec>,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        let at = (0.0, 0.0);
        let fill = self.filled(at, &path, fill)?;
        let stroke = match line {
            Some(line) => self.stroke(at, &path, line, None)?,
            None => None,
        };
        Ok(item(path, fill, stroke.filter(|s| s.width() > 0.0)))
    }

    /// What `fill` fills `path` with, whose caller moves it to `at` in the chart.
    fn filled(
        &self,
        at: (f64, f64),
        path: &Path,
        fill: Option<&FillSpec>,
    ) -> Result<Option<DrawFill>, RenderError> {
        let Some(fill) = fill else {
            return Ok(None);
        };
        let paint = self.paint(fill, path, on_page(at))?;
        Ok(paint.map(|paint| DrawFill {
            paint,
            rule: FillRule::NonZero,
        }))
    }

    /// The lines `paths` in `line`, which are stroked at once: a gradient or a pattern in it lies over all of
    /// them together.
    ///
    /// PowerPoint 16.114 for Mac laid one run of a gradient over all major gridlines of an axis, one over its
    /// minor ones, one over its major tick marks, one over its minor ones, one over the error bar of a point
    /// with its ends and one over the lines between the bars of a stacked series
    /// (`testing/powerpoint-probes/chart-styles`, `ruled` and `graded`).
    pub(crate) fn stroked_at_once(
        &self,
        paths: Vec<Path>,
        line: Option<&OutlineSpec>,
    ) -> Result<Vec<Item>, RenderError> {
        let plain = line.is_none_or(|line| matches!(line.fill, LineFill::Solid(_)));
        let paths = if plain { paths } else { joined(&paths)? };
        let items = paths
            .into_iter()
            .map(|path| self.path_item(path, None, line));
        let items: Result<Vec<Option<Item>>, RenderError> = items.collect();
        Ok(items?.into_iter().flatten().collect())
    }

    /// The stroke of `line` along `path`, whose caller moves it to `at` in the chart. A gradient in it runs
    /// over the box of what the line covers ([`covered_by`]), or over `over` and as far past it as the line
    /// reaches; a pattern tiles from the page's grid, as a shape's does.
    ///
    /// PowerPoint 16.114 for Mac: a gradient ran so along axis lines, gridlines, error bars, series lines
    /// and the borders of shapes, across the width of an upright line
    /// (`testing/powerpoint-probes/chart-styles`, `ruled`), and patterned series lines, gridlines, axis lines
    /// and column outlines were tiled strokes (`testing/powerpoint-probes/chart-3d`, `patterns`).
    fn stroke(
        &self,
        at: (f64, f64),
        path: &Path,
        line: &OutlineSpec,
        over: Option<Rect>,
    ) -> Result<Option<Stroke>, RenderError> {
        let defaults = &self.drawing_defaults;
        let LineFill::Gradient(gradient) = &line.fill else {
            return Ok(stroke(line, path, 1.0, 1.0, Some(on_page(at)), defaults)?);
        };
        let whole = OutlineSpec {
            fill: LineFill::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            ..line.clone()
        };
        let Some(mut stroke) = stroke(&whole, path, 1.0, 1.0, None, defaults)? else {
            return Ok(None);
        };
        let half = line.width / 2.0;
        let grown = |x: f64, y: f64, w: f64, h: f64| {
            DrawRect::new(x - half, y - half, w + line.width, h + line.width)
        };
        let over = match over {
            Some(Rect { x, y, w, h }) => grown(x, y, w, h),
            None => covered_by(path, line).unwrap_or_else(|| {
                let bounds = tight_bounds(path);
                grown(bounds.x, bounds.y, bounds.width, bounds.height)
            }),
        };
        Ok(gradient_paint(gradient, over, None)?.map(|paint| {
            stroke.paint = paint;
            stroke
        }))
    }

    /// The border `line` of a shape of outline `path`, which its caller moves to `at` in the chart: a
    /// gradient in it laid over `over`, the outline's own box where that is `None`, one inside the shape
    /// (`@algn` `in`) moved into it by half its width, and a line of several (`@cmpd`) as those.
    ///
    /// PowerPoint 16.114 for Mac drew the borders of columns, slices and their keys so
    /// (`testing/powerpoint-probes/chart-styles`, `beside` and `doubled`).
    pub(crate) fn border_item(
        &self,
        at: (f64, f64),
        path: Path,
        line: &OutlineSpec,
        over: Option<Rect>,
    ) -> Result<Option<Item>, RenderError> {
        let path = if line.inset {
            let mut sink = self.sink.borrow_mut();
            moved_in(&path, line.width / 2.0, sink.solids).unwrap_or(path)
        } else {
            path
        };
        if line.compound == Compound::Single {
            let stroke = self.stroke(at, &path, line, over)?;
            return Ok(item(path, None, stroke.map(in_whole_pixels)));
        }
        // The gaps of a line of several are cut in the frame of the outline's own box.
        let bounds = tight_bounds(&path);
        let (x, y) = (bounds.x, bounds.y);
        let path = path.transformed(Affine::translate(-x, -y));
        let over = over.map(|over| Rect::new(over.x - x, over.y - y, over.w, over.h));
        let Some(stroke) = self.stroke((at.0 + x, at.1 + y), &path, line, over)? else {
            return Ok(None);
        };
        let gaps = stroke_mask(
            line,
            &[&path],
            line.width,
            bounds.width,
            bounds.height,
            &self.drawing_defaults,
        )?;
        let mut group = Group::new(
            item(path, None, Some(by_area(stroke)))
                .into_iter()
                .collect(),
        );
        group.transform = Affine::translate(x, y);
        group.mask = gaps.map(Box::new);
        Ok(Some(Item::Group(group)))
    }

    /// A rectangle drawn in the fill and line an element's `c:spPr` states, with corners
    /// rounded by `corner` px; an unstated fill or line draws none (SlideGlance 1's
    /// `stated_rect`).
    pub(crate) fn stated_rect(
        &self,
        fill: Option<&FillSpec>,
        line: Option<&Outline>,
        rect: Rect,
        corner: f64,
    ) -> Result<Option<Item>, RenderError> {
        let line = line.and_then(|line| line.over(None));
        self.rect_item(fill, line.as_ref(), rect, corner)
    }

    /// A rectangle in `fill` and `line`, each where given, with corners rounded by `corner` px.
    pub(crate) fn rect_item(
        &self,
        fill: Option<&FillSpec>,
        line: Option<&OutlineSpec>,
        rect: Rect,
        corner: f64,
    ) -> Result<Option<Item>, RenderError> {
        let path = if corner > 0.0 {
            rounded_rect(rect, corner)?
        } else {
            rect_path(rect)?
        };
        self.path_item(path, fill, line)
    }

    /// What `look` states of a fill and a line, the line kept where it draws nothing.
    pub(crate) fn look(
        &self,
        look: &ShapeLook<'_>,
    ) -> Result<(Option<FillSpec>, Option<Outline>), RenderError> {
        Ok((self.fill(look.fill)?, self.outline(look.line)?))
    }
}

/// The rectangle `rect` as a path.
pub(crate) fn rect_path(rect: Rect) -> Result<Path, RenderError> {
    Ok(Path::rect(DrawRect::new(rect.x, rect.y, rect.w, rect.h))?)
}

/// The rectangle `rect` with its corners rounded by `radius` px.
pub(crate) fn rounded_rect(rect: Rect, radius: f64) -> Result<Path, RenderError> {
    let shape = RoundedRect::new(rect.x, rect.y, rect.x + rect.w, rect.y + rect.h, radius);
    Ok(Path::from_kurbo(&shape.to_path(0.1))?)
}

/// The circle of radius `radius` about `(cx, cy)`.
pub(crate) fn circle(cx: f64, cy: f64, radius: f64) -> Result<Path, RenderError> {
    Ok(Path::from_kurbo(
        &Circle::new((cx, cy), radius).to_path(0.1),
    )?)
}

/// The segment from `(x1, y1)` to `(x2, y2)`.
pub(crate) fn segment(x1: f64, y1: f64, x2: f64, y2: f64) -> Result<Path, RenderError> {
    Ok(PathBuilder::new()
        .move_to(x1, y1)
        .line_to(x2, y2)
        .finish()?)
}

/// The open polyline through `points`; `None` for fewer than two.
pub(crate) fn polyline(points: &[(f64, f64)]) -> Result<Option<Path>, RenderError> {
    let [first, rest @ ..] = points else {
        return Ok(None);
    };
    if rest.is_empty() {
        return Ok(None);
    }
    let mut b = PathBuilder::new();
    b.move_to(first.0, first.1);
    for p in rest {
        b.line_to(p.0, p.1);
    }
    Ok(Some(b.finish()?))
}

/// The closed polygon through `points`; `None` for fewer than three.
pub(crate) fn polygon(points: &[(f64, f64)]) -> Result<Option<Path>, RenderError> {
    if points.len() < 3 {
        return Ok(None);
    }
    closed_line(points)
}

/// The closed line through `points`, there and back through two; `None` for fewer.
pub(crate) fn closed_line(points: &[(f64, f64)]) -> Result<Option<Path>, RenderError> {
    if points.len() < 2 {
        return Ok(None);
    }
    let mut b = PathBuilder::new();
    for (i, p) in points.iter().enumerate() {
        if i == 0 {
            b.move_to(p.0, p.1);
        } else {
            b.line_to(p.0, p.1);
        }
    }
    b.close();
    Ok(Some(b.finish()?))
}

/// A point of the draw crate.
pub(crate) fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// `color` as a solid fill.
pub(crate) fn solid(color: ResolvedColor) -> FillSpec {
    FillSpec::Solid(color)
}
