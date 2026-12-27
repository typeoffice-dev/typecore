//! A bar drawn in its series' chart-style paint and effects, and the shadows and glows a
//! series' own effects draw under its marks (SlideGlance 1's chart `common.rs`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item, PathBuilder};
use typecore_model::chart::ChartSeries;

use crate::chart::bar_bevel::{bevel_overlay, face_light};
use crate::chart::context::{Chart, Env};
use crate::chart::paint::{rect_path, solid};
use crate::chart::scale::Rect;
use crate::chart::style::SeriesStyle;
use crate::effects::spec::{EffectList, EffectsSpec};
use crate::effects::{self, items_bbox};
use crate::error::RenderError;
use crate::spec::fill::Stop;
use crate::spec::{FillSpec, GradientSpec};
use crate::three_d::spec::bevel;
use crate::transform::Frame;

/// How far a style bar's two-stop gradient has gone from its first colour to its last, in
/// sRGB, at each twentieth of the way along it.
///
/// Read from PowerPoint 16.113.2's PDF export at 300 dpi, over 63 channel profiles through
/// the middle of the bars of styles 17, 25 to 32 and 41 (the Office 2007 theme's third fill
/// style, from the colour at the bottom to a 50% tint with `satMod 350%` at the top), with
/// and without the style's bevel, on bar colours from 59 to 206 per channel. Each entry is
/// the mean share of the channel's range covered at that height; no entry's standard
/// deviation across the 63 exceeds 0.01, so the curve does not depend on the colour. It
/// rises faster than a straight run and flattens at the top, close to `1 - (1 - t)^1.9`,
/// and unlike the half cosine a shape's two-stop gradient takes.
const STYLE_BAR_GRADIENT: [f64; 21] = [
    0.0, 0.0924, 0.1838, 0.2685, 0.3496, 0.4249, 0.4943, 0.5614, 0.6243, 0.6798, 0.7316, 0.7818,
    0.8273, 0.8618, 0.8966, 0.9290, 0.9515, 0.9711, 0.9887, 0.9958, 1.0,
];

/// The effects of a series' own list that PowerPoint draws around the mark and under every
/// mark of the plot: the outer shadow, the preset shadow and the glow. PowerPoint 16.113.2
/// drew a column series' own shadow and glow under the next series' bar, as it draws a
/// style's shadow, and none below the category axis. An effect graph is drawn whole under
/// the marks.
fn under_effects(effects: &EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return Some(effects.clone());
    };
    let under = EffectList {
        outer_shadow: list.outer_shadow.clone(),
        preset_shadow: list.preset_shadow.clone(),
        glow: list.glow,
        ..EffectList::default()
    };
    (!under.is_empty()).then(|| EffectsSpec::List(Box::new(under)))
}

/// The effects of a series' own list that PowerPoint draws on the mark itself: the soft
/// edge (a bar faded inward from every edge, its bottom too), the inner shadow and the
/// fill overlay.
fn body_effects(effects: &EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return None;
    };
    let body = EffectList {
        soft_edge: list.soft_edge,
        inner_shadow: list.inner_shadow.clone(),
        fill_overlay: list.fill_overlay.clone(),
        ..EffectList::default()
    };
    (!body.is_empty()).then(|| EffectsSpec::List(Box::new(body)))
}

/// Whether a shadow of `effects` scales or skews its silhouette.
fn transformed(effects: &EffectsSpec) -> bool {
    match effects {
        EffectsSpec::List(list) => list
            .outer_shadow
            .as_ref()
            .is_some_and(|sh| sh.scale != (1.0, 1.0) || sh.skew.0 != 0.0 || sh.skew.1 != 0.0),
        EffectsSpec::Dag(_) => false,
    }
}

/// `items` moved so that `rect`'s corner is their origin.
fn moved(items: Vec<Item>, x: f64, y: f64) -> Item {
    let mut group = Group::new(items);
    group.transform = Affine::translate(x, y);
    Item::Group(group)
}

impl Env<'_> {
    /// `body`, drawn in its own `w` by `h` box, with the effects of `spec`: the copies behind it, then
    /// the body under the filter.
    pub(crate) fn effected(
        &self,
        spec: &EffectsSpec,
        body: Vec<Item>,
        w: f64,
        h: f64,
    ) -> Result<Vec<Item>, RenderError> {
        let frame = Frame {
            w,
            h,
            ..Frame::default()
        };
        let mut sink = self.sink.borrow_mut();
        let sink = &mut *sink;
        effects::apply(spec, body, &frame, None, sink.list, &mut sink.notes)
    }

    /// What `spec` draws under `body`, drawn in its own `w` by `h` box, for a caller that draws the
    /// body itself.
    pub(crate) fn under(
        &self,
        spec: &EffectsSpec,
        body: &[Item],
        w: f64,
        h: f64,
    ) -> Result<Vec<Item>, RenderError> {
        let frame = Frame {
            w,
            h,
            ..Frame::default()
        };
        let mut sink = self.sink.borrow_mut();
        let sink = &mut *sink;
        effects::under(spec, body, &frame, None, sink.list, &mut sink.notes)
    }
}

/// A bar [`Chart::style_painted_bar`] drew: the bar itself, and its shadow for the caller
/// to draw under the plot's bars.
pub(crate) struct StyledBar {
    /// The bar, its fill, outline and bevel.
    pub body: Vec<Item>,
    /// The bar's shadow, or nothing.
    pub shadow: Vec<Item>,
}

/// `fill` as a bar draws it, the style's gradient and a series' own alike: a gradient whose
/// only two stops sit at its ends is laid out along [`STYLE_BAR_GRADIENT`] as twenty-one
/// stops, each run straight in sRGB to the next; any other fill is unchanged, and a
/// gradient of three or more stops, or of two stops short of the ends, runs straight in
/// sRGB between its stops as the shapes' gradients do.
///
/// Measured in PowerPoint 16.113.2's PDF export at 300 dpi on column series stating their
/// own `<a:gradFill>`: two stops at the ends, 1F3864 to F4B183, running down each bar or
/// across it, covered the same share of their range at every twentieth as a style bar's
/// gradient, within 0.011 once the drawn end colours were taken as the ends; three stops,
/// 1F3864, white and C00000 at 0, 50% and 100%, and two at 20% and 60% ran straight in
/// sRGB between their stops (0.10 of the way at each tenth of a segment, within 0.004) and
/// flat beyond the outer stops.
pub(crate) fn style_bar_fill(fill: &FillSpec) -> FillSpec {
    let FillSpec::Gradient(gradient) = fill else {
        return fill.clone();
    };
    let [first, last] = gradient.stops.as_slice() else {
        return fill.clone();
    };
    let (first, last) = if first.position <= last.position {
        (first, last)
    } else {
        (last, first)
    };
    if first.position != 0.0 || last.position != 1.0 {
        return fill.clone();
    }
    let channel = |from: u8, to: u8, share: f64| -> u8 {
        let value = f64::from(from) + (f64::from(to) - f64::from(from)) * share;
        // Between two bytes by construction.
        value.round().clamp(0.0, 255.0) as u8
    };
    let (a, b) = (first.color, last.color);
    let stops = STYLE_BAR_GRADIENT
        .iter()
        .enumerate()
        .map(|(i, &share)| Stop {
            position: i as f64 / 20.0,
            color: ResolvedColor {
                rgb: Rgb::new(
                    channel(a.rgb.r, b.rgb.r, share),
                    channel(a.rgb.g, b.rgb.g, share),
                    channel(a.rgb.b, b.rgb.b, share),
                ),
                alpha: a.alpha + (b.alpha - a.alpha) * share,
            },
        })
        .collect();
    FillSpec::Gradient(GradientSpec {
        stops,
        ..gradient.clone()
    })
}

/// What [`Chart::style_painted_bar`] draws for one point: whether the bar takes the
/// series' own and style paint, and the effects it takes, the point's own before the
/// series'.
struct BarPaint {
    styled: bool,
    own: Option<EffectsSpec>,
}

impl Chart<'_, '_> {
    /// What the chart's style draws on `series`.
    pub(crate) fn series_style(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<SeriesStyle, RenderError> {
        crate::chart::style::series_style(
            self.data,
            series,
            &self.env.paints(),
            self.env.schemes.formats,
        )
    }

    /// The effects a data point's own `c:spPr` states, found by `index`.
    fn point_effects(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
    ) -> Result<Option<EffectsSpec>, RenderError> {
        match series.data_points.iter().find(|p| p.idx == index) {
            Some(p) => self.env.effects(p.look.effects),
            None => Ok(None),
        }
    }

    /// What [`Chart::style_painted_bar`] draws for point `index` of `series` in the colour
    /// `point`; `None` where it draws nothing of its own: an inverted bar, a point coloured
    /// apart with no effects of its own, or a series with no paint beyond its colour.
    fn bar_paint(
        &self,
        series: &ChartSeries<'_>,
        style: &SeriesStyle,
        index: u32,
        point: &ResolvedColor,
        inverted: bool,
    ) -> Result<Option<BarPaint>, RenderError> {
        if inverted {
            return Ok(None);
        }
        let point_effects = self.point_effects(series, index)?;
        let styled = *point == series.color;
        if !styled && point_effects.is_none() {
            return Ok(None);
        }
        let own = match point_effects {
            Some(e) => Some(e),
            None => self.env.effects(series.look.effects)?,
        };
        let painted = !styled
            || matches!(
                self.shaded_fill(series, index)?,
                Some(FillSpec::Gradient(_))
            )
            || style.fill.is_some()
            || style.outline.is_some()
            || style.effects.is_some()
            || style.bevel.is_some()
            || own.is_some();
        Ok(painted.then_some(BarPaint { styled, own }))
    }

    /// A bar drawn in its series' chart-style fill and outline, or `None` where those do
    /// not apply: the series has neither, the point takes a colour other than the series'
    /// own (a point override or varied colours), or the bar is a negative one drawn
    /// inverted.
    ///
    /// A gradient is laid over the bar itself, so the bar is drawn in its own frame at
    /// `rect`'s corner. The series' own gradient takes the place of the style's and is
    /// drawn the same way ([`style_bar_fill`]).
    ///
    /// The style's effects come back apart from the bar as [`StyledBar::shadow`], for the
    /// caller to draw under every bar of the plot and inside it: PowerPoint 16.113 for Mac
    /// drew a column's shadow under the next column rather than over it, and none below the
    /// category axis. The style's top bevel is drawn over the bar as the strips
    /// [`bevel_overlay`] computes from the bevel's shape, over its face lit by
    /// [`face_light`] (see [`crate::chart::bar_bevel`]).
    ///
    /// A series' own effects take the place of the style's: their outer shadow and glow
    /// join [`StyledBar::shadow`], and their soft edge and inner shadow are drawn on the
    /// bar's face. Under a soft edge the shadow keeps off the bar's rectangle, so the faded
    /// edge shows what lies behind the bar rather than the shadow's own copy of it.
    ///
    /// A data point's own effects (its `c:dPt` effect list, found by `index`) take the place
    /// of the series' on its bar, and are drawn on a point of any colour: PowerPoint
    /// 16.113.2 drew a column point's own glow and a differently coloured point's own
    /// shadow around those bars alone. Such a point takes none of the style's fill, outline
    /// or bevel.
    pub(crate) fn style_painted_bar(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
        point: &ResolvedColor,
        inverted: bool,
        rect: Rect,
    ) -> Result<Option<StyledBar>, RenderError> {
        let style = self.series_style(series)?;
        let Some(paint) = self.bar_paint(series, &style, index, point, inverted)? else {
            return Ok(None);
        };
        let (w, h) = (rect.w, rect.h);
        let under = match &paint.own {
            Some(own) => under_effects(own),
            None => style.effects.clone(),
        };
        let body = paint.own.as_ref().and_then(body_effects);
        let softened = matches!(&body, Some(EffectsSpec::List(l)) if l.soft_edge.is_some());
        let shaded = self.shaded_fill(series, index)?;
        let fill = match shaded
            .as_ref()
            .or(style.fill.as_ref())
            .filter(|_| paint.styled)
        {
            Some(fill) => style_bar_fill(fill),
            None => solid(*point),
        };
        let outline = style
            .outline
            .as_ref()
            .filter(|_| paint.styled)
            .and_then(|o| o.spec());
        let local = Rect::new(0.0, 0.0, w, h);
        let mut face: Vec<Item> = self
            .env
            .path_item_at(
                (rect.x, rect.y),
                rect_path(local)?,
                Some(&fill),
                outline.as_ref(),
            )?
            .into_iter()
            .collect();
        if let Some(body) = &body {
            face = self.env.effected(body, face, w, h)?;
        }
        let bevelled = style.bevel.as_ref().filter(|_| paint.styled).map(bevel);
        let mut out = Vec::new();
        match bevelled {
            Some(b) => {
                let mut lit = Group::new(face);
                lit.filter = Some(Box::new(face_light(w, h)?));
                out.push(Item::Group(lit));
                out.extend(bevel_overlay(w, h, &b)?);
            }
            None => out.extend(face),
        }
        let shadow = match &under {
            Some(under) => self.bar_shadow(under, softened, rect)?,
            None => Vec::new(),
        };
        Ok(Some(StyledBar {
            body: vec![moved(out, rect.x, rect.y)],
            shadow,
        }))
    }

    /// The layer [`StyledBar::shadow`] holds for a bar at `rect`: the bar's rectangle under
    /// `effects`, kept off the rectangle itself where the bar is `softened` (see
    /// [`Chart::style_painted_bar`]).
    ///
    /// A shadow that scales or skews is a copy of the rectangle drawn under its own filter
    /// and transform, as a shape's is: PowerPoint 16.113.2 drew a column series' shadow of
    /// `@sy` 50% and `@kx` -20 degrees aligned `bl` as each bar's silhouette flattened to
    /// half its height and leaning right from the bar's foot.
    fn bar_shadow(
        &self,
        effects: &EffectsSpec,
        softened: bool,
        rect: Rect,
    ) -> Result<Vec<Item>, RenderError> {
        let (w, h) = (rect.w, rect.h);
        let black = solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)));
        let Some(silhouette) =
            self.env
                .path_item(rect_path(Rect::new(0.0, 0.0, w, h))?, Some(&black), None)?
        else {
            return Ok(Vec::new());
        };
        let drawn = self.env.under(effects, &[silhouette], w, h)?;
        if drawn.is_empty() {
            return Ok(Vec::new());
        }
        let drawn = if softened {
            let far = 100_000.0;
            let mut b = PathBuilder::new();
            b.move_to(-far, -far)
                .line_to(far, -far)
                .line_to(far, far)
                .line_to(-far, far);
            b.close();
            b.move_to(0.0, 0.0)
                .line_to(w, 0.0)
                .line_to(w, h)
                .line_to(0.0, h);
            b.close();
            let mut cut = Group::new(drawn);
            cut.clip = Some(Clip {
                path: b.finish()?,
                rule: FillRule::EvenOdd,
                edges: EdgeMode::Smooth,
            });
            vec![Item::Group(cut)]
        } else {
            drawn
        };
        Ok(vec![moved(drawn, rect.x, rect.y)])
    }

    /// The series' own outer shadow and glow ([`under_effects`]) of `content`, its line or
    /// slices, for the caller to put under the series; nothing where the series states
    /// neither. A shadow that scales or skews is left to [`Chart::series_shadow_copies`]. The
    /// content is not in it, so that the antialiased edge of a mark is drawn once.
    pub(crate) fn series_under_layer(
        &self,
        series: &ChartSeries<'_>,
        content: &[Item],
    ) -> Result<Vec<Item>, RenderError> {
        let Some(own) = self.env.effects(series.look.effects)? else {
            return Ok(Vec::new());
        };
        let Some(mut under) = under_effects(&own) else {
            return Ok(Vec::new());
        };
        if transformed(&under)
            && let EffectsSpec::List(list) = &mut under
        {
            list.outer_shadow = None;
            if list.is_empty() {
                return Ok(Vec::new());
            }
        }
        let Some(bounds) = items_bbox(content) else {
            return Ok(Vec::new());
        };
        let (w, h) = (bounds.x + bounds.width, bounds.y + bounds.height);
        self.env.under(&under, content, w, h)
    }

    /// The copies a series' own scaled or skewed outer shadow draws, one for each of
    /// `pieces` (a mark and its box), for the caller to put under the series; nothing where
    /// the series' shadow neither scales nor skews.
    ///
    /// Measured in PowerPoint 16.113.2's PDF export: a line series' shadow of `@sx @sy` 80%
    /// at `ctr` was one picture of the whole line centred on the box of its points, 572.88
    /// pt wide for a line 701.66 pt wide stroked 4 pt (80% of both, and the blur); a pie's
    /// shadow of 80% at `ctr` was one picture per slice centred on that slice's own box,
    /// and one flipped at `b` with `@kx` 20 degrees leaned each slice's copy from the
    /// bottom of its own box.
    pub(crate) fn series_shadow_copies(
        &self,
        series: &ChartSeries<'_>,
        pieces: &[ShadowPiece],
    ) -> Result<Vec<Item>, RenderError> {
        let Some(EffectsSpec::List(list)) = self.env.effects(series.look.effects)? else {
            return Ok(Vec::new());
        };
        let Some(shadow) = list.outer_shadow.clone() else {
            return Ok(Vec::new());
        };
        let only = EffectsSpec::List(Box::new(EffectList {
            outer_shadow: Some(shadow),
            ..EffectList::default()
        }));
        if !transformed(&only) {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for piece in pieces {
            let r = piece.rect;
            let body = vec![moved(piece.body.clone(), -r.x, -r.y)];
            let copies = self.env.under(&only, &body, r.w, r.h)?;
            if !copies.is_empty() {
                out.push(moved(copies, r.x, r.y));
            }
        }
        Ok(out)
    }
}

/// A mark of a series and the box a transformed shadow's copy of it is anchored on. The two
/// travel together because a copy anchored on another mark's box is drawn in the wrong
/// place with nothing to show it.
pub(crate) struct ShadowPiece {
    /// The mark as drawn, in the drawing's frame.
    pub body: Vec<Item>,
    /// Its box, in the same frame.
    pub rect: Rect,
}

/// `items` clipped to `rect`; nothing for no items.
pub(crate) fn clipped_to(items: Vec<Item>, rect: Rect) -> Result<Vec<Item>, RenderError> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let mut group = Group::new(items);
    group.clip = Some(Clip {
        path: rect_path(rect)?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    Ok(vec![Item::Group(group)])
}
