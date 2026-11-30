//! Where an n-ary operator's limits and scripts stand off it: the script shifts,
//! the inline limits' shifts and the gaps between the parts.

use super::*;
use crate::typeset::font::NaryConstants;

/// How far the upper limit's baseline rises and the lower one's drops when
/// they stand beside the operator: the script rules of the `MATH` table,
/// with the operator's box as the base.
pub(super) fn script_shifts(
    c: &NaryConstants,
    size: f64,
    base: &Operator,
    sup: Option<&Typeset>,
    sub: Option<&Typeset>,
    cramped: bool,
) -> (f64, f64) {
    let em = |v: f64| v * size;
    let mut sup_shift = 0.0;
    if let Some(sup) = sup {
        let preferred = if cramped {
            c.superscript_shift_up_cramped
        } else {
            c.superscript_shift_up
        };
        sup_shift = em(preferred)
            .max(base.ascent - em(c.superscript_baseline_drop_max))
            .max(em(c.superscript_bottom_min) + sup.descent);
    }
    let mut sub_shift = 0.0;
    if let Some(sub) = sub {
        sub_shift = em(c.subscript_shift_down)
            .max(base.descent + em(c.subscript_baseline_drop_min))
            .max(sub.ascent - em(c.subscript_top_max));
    }
    resolve_gap(c, size, sup, sub, sup_shift, sub_shift)
}

/// How far the upper limit's baseline rises and the lower one's drops
/// beside a text-style operator: the script shifts moved
/// [`INLINE_LIMIT_SPREAD_EM`] further out, held off the baseline by the
/// script rules that do not read the base.
pub(super) fn text_limit_shifts(
    c: &NaryConstants,
    size: f64,
    sup: Option<&Typeset>,
    sub: Option<&Typeset>,
    cramped: bool,
) -> (f64, f64) {
    let em = |v: f64| v * size;
    let spread = em(INLINE_LIMIT_SPREAD_EM);
    let sup_shift = sup.map_or(0.0, |sup| {
        let preferred = if cramped {
            c.superscript_shift_up_cramped
        } else {
            c.superscript_shift_up
        };
        (em(preferred) + spread).max(em(c.superscript_bottom_min) + sup.descent)
    });
    let sub_shift = sub.map_or(0.0, |sub| {
        (em(c.subscript_shift_down) + spread).max(sub.ascent - em(c.subscript_top_max))
    });
    resolve_gap(c, size, sup, sub, sup_shift, sub_shift)
}

/// The shifts with `SubSuperscriptGapMin` kept between the two limits:
/// the upper one raised as far as `SuperscriptBottomMaxWithSubscript`
/// allows, and the lower one lowered by the rest.
pub(super) fn resolve_gap(
    c: &NaryConstants,
    size: f64,
    sup: Option<&Typeset>,
    sub: Option<&Typeset>,
    mut sup_shift: f64,
    mut sub_shift: f64,
) -> (f64, f64) {
    let em = |v: f64| v * size;
    if let (Some(sup), Some(sub)) = (sup, sub) {
        let gap = (sup_shift - sup.descent) + (sub_shift - sub.ascent);
        let mut deficit = em(c.sub_superscript_gap_min) - gap;
        if deficit > 0.0 {
            let headroom = em(c.superscript_bottom_max_with_subscript) - (sup_shift - sup.descent);
            if headroom > 0.0 {
                let up = deficit.min(headroom);
                sup_shift += up;
                deficit -= up;
            }
            sub_shift += deficit.max(0.0);
        }
    }
    (sup_shift, sub_shift)
}
