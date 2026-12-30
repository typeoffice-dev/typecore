//! What a built-in chart style (`c:style` 1 to 48) draws beyond the automatic colours: the fill, the
//! border, the effects and the bevel of the shapes of a chart's series, and the frame, the plot area
//! and the text colour of a chart that states none.
//!
//! The 48 styles run in six rows of eight, of which `typecore_color::styled_chart_color` reads the
//! place in the row; a chart that states no style, or one outside them, is drawn in style 2. Read from
//! the pages PowerPoint 16.114 for Mac saved as PDF under themes whose three fill, line and effect
//! styles can be told apart, and under the Office 2007 theme (`testing/powerpoint-probes/chart-styles`):
//!
//! - A shape is filled with the theme's first fill style in its own automatic colour in rows 1, 2 and 5
//!   and with the third in rows 3, 4 and 6 (17 to 32, 41 to 48).
//! - Its border is the theme's first line style, in `lt1` in row 2 (9 to 16), and in row 5 (33 to 40) in
//!   a colour shaded by half: `dk1` in place 1, the shape's own in place 2, the place's accent in places
//!   3 to 8. The other rows give it none.
//! - Its effects are those of the first effect style in row 2, of the second in row 3 and of the third in
//!   rows 4 and 6, whose top bevel is drawn too. Rows 1 and 5 give it none.
//! - Row 5 fills the frame with `bg1` and borders it in the first line style in `tx1` at a 75% tint, and
//!   fills the plot with `tx1` at a 20% tint in places 1 and 2 and with the place's accent in places 3
//!   to 8. Row 6 (41 to 48) fills the frame with `tx1`, the plot with `tx1` at a 95% tint, and draws
//!   unstated text in `bg1`.
//!
//! Whatever the chart or a series states of its own wins; these apply only where nothing is stated,
//! part by part ([`crate::chart::dress`]).

use typecore_color::{
    ColorRef, ColorResolver, ColorTransform, PerMille, ResolvedColor, apply_color_transforms,
};
use typecore_model::chart::ChartData;
use typecore_model::resolve::{
    ColorError, Effects, Fill, Palette, SchemaColor, Theme, color_ref, srgb_color,
};
use typecore_model::schema::a;

use super::paint::{Outline, outline_of};
use crate::effects::{read as read_effects, spec::EffectsSpec};
use crate::error::RenderError;
use crate::spec::fill::gradient;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, OutlineSpec, Paints};
use crate::three_d::spec::{BevelSpec, bevel};

/// The row (1 to 6) and the place in the row (1 to 8) of a built-in style, or `None`
/// outside 1 to 48.
pub(crate) fn row_and_place(style: u32) -> Option<(u32, u32)> {
    (1..=48)
        .contains(&style)
        .then(|| ((style - 1) / 8 + 1, (style - 1) % 8 + 1))
}

/// `color` with one `tint` or `shade` (hundred-thousandths).
pub(crate) fn moved(color: ResolvedColor, tint: Option<i32>, shade: Option<i32>) -> ResolvedColor {
    let transform = ColorTransform {
        tint: tint.map(PerMille::new),
        shade: shade.map(PerMille::new),
        ..ColorTransform::default()
    };
    apply_color_transforms(color, &transform)
}

/// What the chart's style draws of the chart itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StyleLook {
    /// The frame's fill, border, the plot's fill and the text colour rows 5 and 6 draw
    /// where the chart states none; `None` in the other rows.
    pub look: Option<ChartLook>,
    /// The line a minor gridline stating none is drawn with: the theme's first line style
    /// in `tx1` at a 50% tint, or a 90% tint in row 6.
    pub minor_gridline: Option<Outline>,
}

/// The look rows 5 and 6 give a chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ChartLook {
    pub space_fill: Option<FillSpec>,
    pub space_outline: Option<Outline>,
    pub plot_area_fill: Option<FillSpec>,
    pub text_color: Option<ResolvedColor>,
}

/// What the chart's style draws of one shape of a series (a bar, a slice, an area, a bubble), in the
/// place of each part the shape's own `c:spPr` leaves out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShapeStyle {
    pub fill: Option<FillSpec>,
    pub border: Option<OutlineSpec>,
    pub effects: Option<EffectsSpec>,
    /// Whether the effect style states a scene, whose light falls on the shape.
    pub scene: bool,
    /// The top bevel the effect style draws under its scene ([`top_bevel`]).
    pub bevel: Option<BevelSpec>,
}

/// The top bevel `solid` states, one of no width where it states none.
pub(crate) fn top_bevel(solid: &a::Shape3D) -> BevelSpec {
    solid.bevel_t.as_deref().map_or(
        BevelSpec {
            width: 0.0,
            height: 0.0,
            ..BevelSpec::default()
        },
        bevel,
    )
}

/// The colour of scheme slot `name` under `palette`.
pub(crate) fn scheme(palette: &Palette, name: &str) -> Result<ResolvedColor, ColorError> {
    let scheme = palette.scheme.ok_or(ColorError::NoColorScheme)?;
    let map = palette.map.ok_or(ColorError::NoColorMap)?;
    Ok(ColorResolver::new(scheme, map).resolve(&ColorRef::Scheme {
        name: name.to_owned(),
        transform: ColorTransform::default(),
    }))
}

/// The transforms a `phClr` carries.
fn placeholder_transforms(c: &a::SchemeColor) -> Result<ColorTransform, ColorError> {
    let mut named = c.clone();
    named.val = Some(a::SchemeColorVal::Tx1);
    match color_ref(SchemaColor::Scheme(&named))? {
        ColorRef::Scheme { transform, .. } => Ok(transform),
        _ => Ok(ColorTransform::default()),
    }
}

/// The theme's first line style drawn in `color` tinted by `tint` and shaded by `shade`
/// (hundred-thousandths, `None` for neither), as an `a:lnRef idx="1"` naming it would.
///
/// PowerPoint carries the moved colour into the line style's own transforms in linear
/// light, never rounding it to a byte in between, so where the line style's placeholder
/// tints or shades first the two of a kind fold into one: 4F81BD shaded by half under the
/// Office 2007 line style's `shade 95%` and `satMod 105%` draws 345B89, where rounding to a
/// byte between them draws 355B89; `tx1` black at a 50% tint draws B7B7B7, not B8B8B8.
pub(crate) fn first_line_style(
    paints: &Paints<'_>,
    fmt: &a::StyleMatrix,
    color: ResolvedColor,
    tint: Option<i32>,
    shade: Option<i32>,
) -> Result<Option<Outline>, RenderError> {
    let Some(ln) = fmt.ln_style_lst.as_deref().and_then(|l| l.ln.first()) else {
        return Ok(None);
    };
    // The line's width, dash and corners, read as a drawn line's.
    let mut probe = ln.clone();
    probe.choice = Some(a::LinePropertiesChoiceChoice::SolidFill(Box::new(
        a::SolidColorFillProperties {
            choice: Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(Box::new(
                srgb_color(color.rgb),
            ))),
            ..a::SolidColorFillProperties::default()
        },
    )));
    let mut outline = outline_of(paints, &probe)?;
    let placeholder = match &ln.choice {
        Some(a::LinePropertiesChoiceChoice::SolidFill(f)) => match f.choice.as_ref() {
            Some(a::SolidColorFillPropertiesChoiceChoice::SchemeClr(c))
                if c.val == Some(a::SchemeColorVal::PhClr) =>
            {
                Some(placeholder_transforms(c)?)
            }
            _ => None,
        },
        _ => None,
    };
    let folded = placeholder
        .as_ref()
        .and_then(|t| fold(color, t, tint, shade));
    let drawn =
        match folded {
            Some(c) => LineFill::Solid(c),
            None => {
                let base = if tint.is_none() && shade.is_none() {
                    color
                } else {
                    moved(color, tint, shade)
                };
                let base_srgb = srgb_color(base.rgb);
                match &ln.choice {
                    Some(a::LinePropertiesChoiceChoice::SolidFill(f)) => LineFill::Solid(
                        paints
                            .palette
                            .solid(f, Some(SchemaColor::Srgb(&base_srgb)))?,
                    ),
                    Some(a::LinePropertiesChoiceChoice::GradFill(g)) => LineFill::Gradient(
                        gradient(paints.palette, g, Some(SchemaColor::Srgb(&base_srgb)))?,
                    ),
                    _ => LineFill::Solid(base),
                }
            }
        };
    outline.fill = Some(drawn);
    outline.no_fill = false;
    Ok(Some(outline))
}

/// `color` under `transform` (a placeholder's) with `tint` and `shade` carried in ahead
/// of it, two of a kind folding to their product in linear light; `None` where neither is
/// given, or where the placeholder cannot take them first.
fn fold(
    color: ResolvedColor,
    transform: &ColorTransform,
    tint: Option<i32>,
    shade: Option<i32>,
) -> Option<ResolvedColor> {
    if tint.is_none() && shade.is_none() {
        return None;
    }
    let fold_one = |own: Option<PerMille>, ours: Option<i32>| -> Option<Option<PerMille>> {
        let Some(ours) = ours else {
            return Some(own);
        };
        let own = own.map_or(Some(100_000), |s| {
            transform.order.blend_leads().then_some(s.0)
        })?;
        let product = i32::try_from(i64::from(own) * i64::from(ours) / 100_000).ok()?;
        Some(Some(PerMille::new(product)))
    };
    let mut folded = *transform;
    folded.tint = fold_one(transform.tint, tint)?;
    folded.shade = fold_one(transform.shade, shade)?;
    Some(apply_color_transforms(color, &folded.with_blend_first()))
}

impl StyleLook {
    /// The looks `data`'s style and the theme's format scheme `fmt` give it.
    pub(crate) fn read(
        data: &ChartData<'_>,
        paints: &Paints<'_>,
        fmt: Option<&a::StyleMatrix>,
    ) -> Result<Self, RenderError> {
        let text = scheme(paints.palette, "tx1")?;
        let row_of_style = data.style.and_then(row_and_place).map(|(row, _)| row);
        let minor_gridline = match fmt {
            Some(f) => {
                let tint = if row_of_style == Some(6) {
                    90_000
                } else {
                    50_000
                };
                first_line_style(paints, f, text, Some(tint), None)?
            }
            None => None,
        };
        let Some((row, place)) = data.style.and_then(row_and_place) else {
            return Ok(Self {
                look: None,
                minor_gridline,
            });
        };
        let background = scheme(paints.palette, "bg1")?;
        let place_accent = if place >= 3 {
            Some(scheme(paints.palette, &format!("accent{}", place - 2))?)
        } else {
            None
        };
        let look = match row {
            5 => Some(ChartLook {
                space_fill: Some(FillSpec::Solid(background)),
                space_outline: match fmt {
                    Some(f) => {
                        first_line_style(paints, f, moved(text, Some(75_000), None), None, None)?
                    }
                    None => None,
                },
                plot_area_fill: Some(FillSpec::Solid(
                    place_accent.unwrap_or_else(|| moved(text, Some(20_000), None)),
                )),
                text_color: None,
            }),
            6 => Some(ChartLook {
                space_fill: Some(FillSpec::Solid(text)),
                space_outline: None,
                plot_area_fill: Some(FillSpec::Solid(moved(text, Some(95_000), None))),
                text_color: Some(background),
            }),
            _ => None,
        };
        Ok(Self {
            look,
            minor_gridline,
        })
    }
}

/// The style a chart that states none is drawn in.
const DEFAULT_STYLE: u32 = 2;

/// What the chart's style draws of a shape whose automatic colour is `color`, by the formats of `theme`,
/// whose pictures are found where the formats are stated.
pub(crate) fn shape_style(
    data: &ChartData<'_>,
    color: ResolvedColor,
    paints: &Paints<'_>,
    theme: &Theme<'_>,
) -> Result<ShapeStyle, RenderError> {
    let style = data.style.and_then(row_and_place);
    let (Some((row, place)), Some(fmt)) = (
        style.or_else(|| row_and_place(DEFAULT_STYLE)),
        theme.formats,
    ) else {
        return Ok(ShapeStyle::default());
    };
    let paints = &paints.found_in(theme.format_rels);
    let own = srgb_color(color.rgb);
    let fills = fmt.fill_style_lst.as_deref();
    let fill = fills
        .and_then(|list| {
            list.choice
                .get(if matches!(row, 3 | 4 | 6) { 2 } else { 0 })
        })
        .map(|fill| paints.fill(Fill::from(fill), Some(SchemaColor::Srgb(&own))))
        .transpose()?;
    let border = match (row, place) {
        (2, _) => {
            let light = scheme(paints.palette, "lt1")?;
            first_line_style(paints, fmt, light, None, None)?
        }
        (5, place) => {
            let base = match place {
                1 => scheme(paints.palette, "dk1")?,
                2 => color,
                _ => scheme(paints.palette, &format!("accent{}", place - 2))?,
            };
            first_line_style(paints, fmt, base, None, Some(50_000))?
        }
        _ => None,
    };
    let effect_styles = fmt.effect_style_lst.as_deref();
    let effect_style = match row {
        2 => Some(0),
        3 => Some(1),
        4 | 6 => Some(2),
        _ => None,
    }
    .and_then(|index| effect_styles?.effect_style.get(index));
    let placeholder = a::StyleMatrixReferenceChoiceChoice::SrgbClr(Box::new(own));
    let effects = match effect_style.and_then(|style| style.choice.as_ref()) {
        Some(a::EffectStyleItemChoiceChoice::EffectLst(list)) => {
            read_effects(paints, Effects::List(list), Some(&placeholder))?
        }
        Some(a::EffectStyleItemChoiceChoice::EffectDag(graph)) => {
            read_effects(paints, Effects::Container(graph), Some(&placeholder))?
        }
        None => None,
    };
    let lit = effect_style.filter(|style| style.scene3d.is_some());
    let bevel = lit.and_then(|style| style.sp3d.as_deref()).map(top_bevel);
    Ok(ShapeStyle {
        fill,
        border: border.and_then(|line| line.spec()),
        effects,
        scene: lit.is_some(),
        bevel,
    })
}
