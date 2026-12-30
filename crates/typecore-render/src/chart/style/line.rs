//! The first line style of a theme in a colour of the chart's style.

use typecore_color::{ColorRef, ColorTransform, PerMille, ResolvedColor, apply_color_transforms};
use typecore_model::resolve::{ColorError, SchemaColor, color_ref, srgb_color};
use typecore_model::schema::a;

use super::moved;
use crate::chart::paint::outline_in;
use crate::error::RenderError;
use crate::spec::line::LineFill;
use crate::spec::{OutlineSpec, Paints};

/// The transforms a `phClr` carries.
fn placeholder_transforms(c: &a::SchemeColor) -> Result<ColorTransform, ColorError> {
    let mut named = c.clone();
    named.val = Some(a::SchemeColorVal::Tx1);
    match color_ref(SchemaColor::Scheme(&named))? {
        ColorRef::Scheme { transform, .. } => Ok(transform),
        _ => Ok(ColorTransform::default()),
    }
}

/// The theme's first line style `ln` drawn in `color` tinted by `tint` and shaded by `shade`
/// (hundred-thousandths, `None` for neither), as an `a:lnRef idx="1"` naming it would; `None` where it
/// draws nothing.
///
/// PowerPoint carries the moved colour into the line style's own transforms in linear
/// light, never rounding it to a byte in between, so where the line style's placeholder
/// tints or shades first the two of a kind fold into one: 4F81BD shaded by half under the
/// Office 2007 line style's `shade 95%` and `satMod 105%` draws 345B89, where rounding to a
/// byte between them draws 355B89; `tx1` black at a 50% tint draws B7B7B7, not B8B8B8.
pub(crate) fn first_line_style(
    paints: &Paints<'_>,
    ln: &a::LineProperties,
    color: ResolvedColor,
    tint: Option<i32>,
    shade: Option<i32>,
) -> Result<Option<OutlineSpec>, RenderError> {
    let base = if tint.is_none() && shade.is_none() {
        color
    } else {
        moved(color, tint, shade)
    };
    let placeholder = a::StyleMatrixReferenceChoiceChoice::SrgbClr(Box::new(srgb_color(base.rgb)));
    let mut outline = outline_in(paints, ln, Some(&placeholder))?;
    if let Some(a::LinePropertiesChoiceChoice::SolidFill(fill)) = &ln.choice
        && let Some(a::SolidColorFillPropertiesChoiceChoice::SchemeClr(c)) = &fill.choice
        && c.val == Some(a::SchemeColorVal::PhClr)
        && let Some(folded) = fold(color, &placeholder_transforms(c)?, tint, shade)
    {
        outline.fill = Some(LineFill::Solid(folded));
    }
    Ok(outline.over(None))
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
