//! What a built-in chart style (`c:style` 1 to 48) draws beyond the automatic colours: the
//! fills, outlines, effects and bevel of the series that state no fill, and the frame,
//! plot area and text colour of a chart that states none (SlideGlance 1's
//! `chart_style.rs`).
//!
//! Measured in PowerPoint 16.113 for Mac on column charts of three and seven series under
//! every style from 17 to 48, saved as PDF and read back as vectors, under the Office 2007
//! theme and under a copy whose third fill style and third effect style were replaced. The
//! 48 styles run in six rows of eight (`typecore_color::styled_chart_color` reads the
//! place in the row):
//!
//! - Rows 3, 4 and 6 (17 to 32, 41 to 48) fill each bar with the theme's third fill style
//!   in the series' colour. Row 3 adds the theme's second effect style and rows 4 and 6 the
//!   third with its 3D (a shadow, and a top bevel under the third).
//! - Row 5 (33 to 40) fills the frame with `bg1` and borders it in the first line style in
//!   `tx1` at a 75% tint, fills the plot with `tx1` at a 20% tint in places 1 and 2 and with
//!   the place's accent in places 3 to 8, and outlines each bar in the first line style in
//!   its base colour shaded by half: `tx1` in place 1, the series' colour in place 2, the
//!   place's accent in places 3 to 8.
//! - Row 6 (41 to 48) fills the frame with `tx1`, the plot with `tx1` at a 95% tint, and
//!   draws unstated text in `bg1`.
//!
//! Whatever the chart or a series states of its own wins; these apply only where nothing is
//! stated.

use typecore_color::{
    ColorRef, ColorResolver, ColorTransform, PerMille, ResolvedColor, apply_color_transforms,
};
use typecore_model::chart::{ChartData, ChartSeries};
use typecore_model::resolve::{
    ColorError, Effects, Fill, Palette, SchemaColor, Theme, color_ref,
};
use typecore_model::schema::a;

use super::paint::Outline;
use crate::effects::spec::EffectsSpec;
use crate::error::RenderError;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, Paints};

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

/// What the chart's style draws on a series stating no fill of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SeriesStyle {
    pub fill: Option<FillSpec>,
    pub outline: Option<Outline>,
    pub effects: Option<EffectsSpec>,
    /// The top bevel of the effect style's 3D, where it states a scene and a shape.
    pub bevel: Option<a::Bevel>,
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

/// `color` as an `a:srgbClr` a style reference names for `phClr`.
fn srgb(color: ResolvedColor) -> a::SRgbColor {
    a::SRgbColor {
        val: Some(format!(
            "{:02X}{:02X}{:02X}",
            color.rgb.r, color.rgb.g, color.rgb.b
        )),
        ..a::SRgbColor::default()
    }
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
                srgb(color),
            ))),
            ..a::SolidColorFillProperties::default()
        },
    )));
    let mut outline = super::paint::outline_of(paints, &probe)?;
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
    let drawn = match folded {
        Some(c) => LineFill::Solid(c),
        None => {
            let base = if tint.is_none() && shade.is_none() {
                color
            } else {
                moved(color, tint, shade)
            };
            let base_srgb = srgb(base);
            match &ln.choice {
                Some(a::LinePropertiesChoiceChoice::SolidFill(f)) => LineFill::Solid(
                    paints
                        .palette
                        .solid(f, Some(SchemaColor::Srgb(&base_srgb)))?,
                ),
                Some(a::LinePropertiesChoiceChoice::GradFill(g)) => {
                    LineFill::Gradient(crate::spec::fill::gradient(
                        paints.palette,
                        g,
                        Some(SchemaColor::Srgb(&base_srgb)),
                    )?)
                }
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

/// What the chart's style draws on `series` (a series stating a fill takes nothing), by the
/// formats of `theme`, whose pictures are found where the formats are stated.
pub(crate) fn series_style(
    data: &ChartData<'_>,
    series: &ChartSeries<'_>,
    paints: &Paints<'_>,
    theme: &Theme<'_>,
) -> Result<SeriesStyle, RenderError> {
    let (Some((row, place)), Some(fmt)) = (data.style.and_then(row_and_place), theme.formats)
    else {
        return Ok(SeriesStyle::default());
    };
    if series.color_stated {
        return Ok(SeriesStyle::default());
    }
    let paints = &paints.found_in(theme.format_rels);
    let color = series.color;
    let color_srgb = srgb(color);
    match row {
        3 | 4 | 6 => {
            let fill = fmt
                .fill_style_lst
                .as_deref()
                .and_then(|l| l.choice.get(2))
                .map(|c| paints.fill(Fill::from(c), Some(SchemaColor::Srgb(&color_srgb))))
                .transpose()?;
            // Row 3 takes the second effect style and rows 4 and 6 the third with its 3D:
            // with the third replaced by a red shadow and no 3D, styles 25, 41 and 45 drew
            // the red shadow and no bevel while styles 17 and 20 kept theirs.
            let index = if row == 3 { 1 } else { 2 };
            let style = fmt
                .effect_style_lst
                .as_deref()
                .and_then(|l| l.effect_style.get(index));
            let placeholder = a::StyleMatrixReferenceChoiceChoice::SrgbClr(Box::new(srgb(color)));
            let effects = match style.and_then(|s| s.choice.as_ref()) {
                Some(a::EffectStyleItemChoiceChoice::EffectLst(l)) => {
                    crate::effects::read(paints, Effects::List(l), Some(&placeholder))?
                }
                Some(a::EffectStyleItemChoiceChoice::EffectDag(d)) => {
                    crate::effects::read(paints, Effects::Container(d), Some(&placeholder))?
                }
                None => None,
            };
            let bevel = style
                .filter(|s| s.scene3d.is_some())
                .and_then(|s| s.sp3d.as_deref())
                .and_then(|s| s.bevel_t.as_deref())
                .cloned();
            Ok(SeriesStyle {
                fill,
                outline: None,
                effects,
                bevel,
            })
        }
        5 => {
            let text = scheme(paints.palette, "tx1")?;
            let base = match place {
                1 => text,
                2 => color,
                _ => scheme(paints.palette, &format!("accent{}", place - 2))?,
            };
            Ok(SeriesStyle {
                outline: first_line_style(paints, fmt, base, None, Some(50_000))?,
                ..SeriesStyle::default()
            })
        }
        _ => Ok(SeriesStyle::default()),
    }
}
