//! A chart element's fill, line and effects read with the page's palette, and the paths,
//! strokes and fills a chart draws with (SlideGlance 1's chart SVG attributes as items).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::kurbo::{Circle, RoundedRect, Shape as _};
use typecore_draw::{
    Affine, Coverage, EdgeMode, Fill as DrawFill, FillRule, Group, Item, Paint, Path, PathBuilder,
    PathItem, Point, Rect as DrawRect, Stroke,
};
use typecore_model::chart::ShapeLook;
use typecore_model::resolve::{Applied, AppliedLine, Source};
use typecore_model::resolve::{Effects, Fill, Themed};
use typecore_model::schema::a;

use super::context::Env;
use super::scale::Rect;
use super::snap;
use crate::effects::spec::EffectsSpec;
use crate::error::RenderError;
use crate::fill::compound::stroke_mask;
use crate::fill::gradient::gradient_paint;
use crate::fill::outline::stroke;
use crate::fill::{Placement, paint, tight_bounds};
use crate::spec::{FillSpec, OutlineSpec, Paints};
use crate::spec::{
    line::ArrowEnd, line::Cap, line::Compound, line::DashStyle, line::Join, line::LineFill,
};

/// A line a chart element states, kept in its place where it states `a:noFill` or no
/// fill at all, its fill then `None`: the first draws nothing, the second takes the element's
/// automatic colour ([`line_or`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outline {
    /// The width in px: as stated, else the schema's 1 pt.
    pub width: f64,
    /// Whether `a:ln @w` is stated.
    pub width_stated: bool,
    pub fill: Option<LineFill>,
    /// `a:ln` holds `a:noFill`.
    pub no_fill: bool,
    pub dash: DashStyle,
    /// Whether `a:prstDash` is stated.
    pub dash_stated: bool,
    pub custom_dash: Option<Vec<f64>>,
    pub cap: Option<Cap>,
    pub join: Option<Join>,
    pub miter_limit: Option<f64>,
    pub compound: Compound,
    pub inset: bool,
    pub head: Option<ArrowEnd>,
    pub tail: Option<ArrowEnd>,
}

impl Outline {
    /// The line as drawn, `None` where its fill draws nothing.
    pub(crate) fn spec(&self) -> Option<OutlineSpec> {
        let fill = self.fill.clone()?;
        Some(self.spec_with(fill, self.width))
    }

    /// The line drawn with `fill` at `width` px.
    pub(crate) fn spec_with(&self, fill: LineFill, width: f64) -> OutlineSpec {
        OutlineSpec {
            width,
            fill,
            dash: self.dash,
            custom_dash: self.custom_dash.clone(),
            cap: self.cap,
            join: self.join,
            miter_limit: self.miter_limit,
            compound: self.compound,
            inset: self.inset,
            head: self.head,
            tail: self.tail,
        }
    }

    /// Its solid colour, where its fill is one.
    pub(crate) fn solid(&self) -> Option<ResolvedColor> {
        match &self.fill {
            Some(LineFill::Solid(c)) => Some(*c),
            _ => None,
        }
    }
}

/// A solid line `width` px wide in `color`, with no dash, cap or join stated.
pub(crate) fn plain_line(color: ResolvedColor, width: f64) -> OutlineSpec {
    OutlineSpec {
        width,
        fill: LineFill::Solid(color),
        dash: DashStyle::Solid,
        custom_dash: None,
        cap: None,
        join: None,
        miter_limit: None,
        compound: Compound::Single,
        inset: false,
        head: None,
        tail: None,
    }
}

/// A solid black fill.
fn black() -> a::SolidColorFillProperties {
    a::SolidColorFillProperties {
        choice: Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(Box::new(
            a::SRgbColor {
                val: Some("000000".to_owned()),
                ..a::SRgbColor::default()
            },
        ))),
        ..a::SolidColorFillProperties::default()
    }
}

/// `ln` as an applied line of its own, every property stated where it stands.
fn applied(ln: &a::LineProperties) -> AppliedLine<'_> {
    AppliedLine {
        width: ln.w.map(|w| Applied::new(w.0, Source::Own)),
        fill: ln.choice.as_ref().map(|c| {
            Applied::new(
                Themed {
                    value: Fill::from(c),
                    placeholder_color: None,
                },
                Source::Own,
            )
        }),
        dash: ln.choice_2.as_ref().map(|v| Applied::new(v, Source::Own)),
        join: ln.choice_3.as_ref().map(|v| Applied::new(v, Source::Own)),
        cap: ln.cap.as_ref().map(|v| Applied::new(v, Source::Own)),
        compound: ln.cmpd.as_ref().map(|v| Applied::new(v, Source::Own)),
        alignment: ln.algn.as_ref().map(|v| Applied::new(v, Source::Own)),
        head_end: ln.head_end.as_deref().map(|v| Applied::new(v, Source::Own)),
        tail_end: ln.tail_end.as_deref().map(|v| Applied::new(v, Source::Own)),
    }
}

/// The line `ln` states, read against `paints`; a line of no fill keeps its width, dash,
/// ends and corners with no fill.
pub(crate) fn outline_of(
    paints: &Paints<'_>,
    ln: &a::LineProperties,
) -> Result<Outline, RenderError> {
    let no_fill = matches!(ln.choice, Some(a::LinePropertiesChoiceChoice::NoFill(_)));
    let drawn = paints.outline(&applied(ln))?;
    let fill = drawn.as_ref().map(|s| s.fill.clone());
    // A line drawing nothing still states its width, dash, ends and corners, read as a
    // drawn line's.
    let geometry = match drawn {
        Some(spec) => spec,
        None => {
            let mut probe = ln.clone();
            probe.choice = Some(a::LinePropertiesChoiceChoice::SolidFill(Box::new(black())));
            paints
                .outline(&applied(&probe))?
                .unwrap_or_else(|| plain_line(ResolvedColor::opaque(Rgb::new(0, 0, 0)), 0.0))
        }
    };
    Ok(Outline {
        width: geometry.width,
        width_stated: ln.w.is_some(),
        fill,
        no_fill,
        dash: geometry.dash,
        dash_stated: matches!(
            ln.choice_2,
            Some(a::LinePropertiesChoice2Choice::PrstDash(_))
        ),
        custom_dash: geometry.custom_dash,
        cap: geometry.cap,
        join: geometry.join,
        miter_limit: geometry.miter_limit,
        compound: geometry.compound,
        inset: geometry.inset,
        head: geometry.head,
        tail: geometry.tail,
    })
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
        let mut stroke = self.stroke(at, &path, line)?;
        if let Some(stroke) = &mut stroke {
            stroke.coverage = Coverage::Eighths;
        }
        let edges = if stroke.is_some() {
            EdgeMode::Whole
        } else {
            EdgeMode::Smooth
        };
        self.item(at, path, fill, stroke, edges)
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
        let stroke = self.stroke(at, &path, line)?;
        let stroke = stroke.filter(|stroke| stroke.width() > 0.0);
        self.item(at, path, fill, stroke, EdgeMode::Smooth)
    }

    /// The stroke `line` draws along `path`, which its caller moves to `at` in the chart.
    fn stroke(
        &self,
        at: (f64, f64),
        path: &Path,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Stroke>, RenderError> {
        let Some(line) = line else {
            return Ok(None);
        };
        let defaults = &self.drawing_defaults;
        Ok(stroke(line, path, 1.0, 1.0, Some(on_page(at)), defaults)?)
    }

    /// `path`, which its caller moves to `at` in the chart, filled with `fill` and stroked with
    /// `stroke`, its edges drawn as `edges`; `None` where neither draws.
    fn item(
        &self,
        at: (f64, f64),
        path: Path,
        fill: Option<&FillSpec>,
        stroke: Option<Stroke>,
        edges: EdgeMode,
    ) -> Result<Option<Item>, RenderError> {
        let fill = match fill {
            Some(f) => self.paint(f, &path, on_page(at))?.map(|paint| DrawFill {
                paint,
                rule: FillRule::NonZero,
            }),
            None => None,
        };
        if fill.is_none() && stroke.is_none() {
            return Ok(None);
        }
        Ok(Some(Item::Path(PathItem {
            path,
            fill,
            stroke,
            stroke_first: false,
            edges,
            frame: None,
            growth: None,
        })))
    }

    /// The border `line` of a shape of outline `path`, which its caller moves to `at` in the chart: a
    /// gradient in it laid over `over`, the outline's own box where that is `None`, and a line of several
    /// (`@cmpd`) as those.
    ///
    /// PowerPoint 16.114 for Mac drew the borders of columns, slices and their keys so
    /// (`testing/powerpoint-probes/chart-styles`, `beside`).
    pub(crate) fn border_item(
        &self,
        at: (f64, f64),
        path: Path,
        line: &OutlineSpec,
        over: Option<Rect>,
    ) -> Result<Option<Item>, RenderError> {
        let bounds = tight_bounds(&path);
        let split = line.compound != Compound::Single;
        // The gaps of a line of several are cut in the frame of the outline's own box.
        let (x, y) = if split {
            (bounds.x, bounds.y)
        } else {
            (0.0, 0.0)
        };
        let path = path.transformed(Affine::translate(-x, -y));
        let stands = (at.0 + x, at.1 + y);
        let Some(mut item) = self.path_item_at(stands, path.clone(), None, Some(line))? else {
            return Ok(None);
        };
        if let (LineFill::Gradient(gradient), Some(over), Item::Path(drawn)) =
            (&line.fill, over, &mut item)
            && let Some(stroke) = &mut drawn.stroke
        {
            let over = DrawRect::new(over.x - x, over.y - y, over.w, over.h);
            if let Some(paint) = gradient_paint(gradient, over, None)? {
                stroke.paint = paint;
            }
        }
        if !split {
            return Ok(Some(item));
        }
        let mut group = Group::new(vec![item]);
        group.transform = Affine::translate(x, y);
        group.mask = stroke_mask(
            line,
            &[&path],
            line.width,
            bounds.width,
            bounds.height,
            &self.drawing_defaults,
        )?
        .map(Box::new);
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
        let path = if corner > 0.0 {
            rounded_rect(rect, corner)?
        } else {
            rect_path(rect)?
        };
        let spec = line.and_then(Outline::spec);
        self.path_item(path, fill, spec.as_ref())
    }

    /// What `look` states of a fill and a line, the line kept where it draws nothing.
    pub(crate) fn look(
        &self,
        look: &ShapeLook<'_>,
    ) -> Result<(Option<FillSpec>, Option<Outline>), RenderError> {
        Ok((self.fill(look.fill)?, self.outline(look.line)?))
    }
}

/// The map onto the page of what stands at `at` in the chart.
///
/// A pattern tiles from the page's grid, as a shape's does: PowerPoint 16.114 for Mac drew a
/// chart's patterned series lines, gridlines, axis line and column outlines as tiled strokes
/// (`testing/powerpoint-probes/chart-3d`, `patterns`).
fn on_page(at: (f64, f64)) -> Affine {
    let (x, y) = snap::origin();
    Affine::translate(x + at.0, y + at.1)
}

/// The line `outline` states: in `default` where it states no fill, `default_px` wide where it
/// states no width, and both where there is none. A line of no fill draws nothing, and one painted
/// with a gradient is drawn as the default.
///
/// PowerPoint 16.114 for Mac drew axis lines, gridlines, high-low lines, up-down bars, error bars,
/// trendlines and the outlines of markers that stated a width, a colour or a dash and nothing else
/// so, what they left out as a line that states nothing has it
/// (`testing/powerpoint-probes/side-legend`).
pub(crate) fn line_or(
    outline: Option<&Outline>,
    default: ResolvedColor,
    default_px: f64,
) -> Option<OutlineSpec> {
    let Some(outline) = outline else {
        return Some(plain_line(default, default_px));
    };
    let width = if outline.width_stated {
        outline.width
    } else {
        default_px
    };
    match &outline.fill {
        None if outline.no_fill => None,
        None => Some(outline.spec_with(LineFill::Solid(default), width)),
        Some(LineFill::Gradient(_)) => Some(plain_line(default, default_px)),
        Some(fill) => Some(outline.spec_with(fill.clone(), width)),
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
