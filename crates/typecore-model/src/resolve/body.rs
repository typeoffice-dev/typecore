//! Text body properties (`a:bodyPr`), each property on its own from the nearest stage that
//! states it, else the schema's default. The product orders the stages.

use super::{Applied, DefaultRule, Source};
use crate::schema::a;
use slideglance_ooxml::value as units;

/// A text body's effective properties. A property the schema gives a default always has
/// a value; the others are `None` where no stage states them.
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedBody<'a> {
    pub rot: Applied<'a, units::Angle>,
    pub spc_first_last_para: Applied<'a, bool>,
    pub vert_overflow: Applied<'a, a::TextVertOverflowType>,
    pub horz_overflow: Applied<'a, a::TextHorzOverflowType>,
    pub vert: Applied<'a, a::TextVerticalType>,
    pub wrap: Applied<'a, a::TextWrappingType>,
    pub l_ins: Applied<'a, units::Emu>,
    pub t_ins: Applied<'a, units::Emu>,
    pub r_ins: Applied<'a, units::Emu>,
    pub b_ins: Applied<'a, units::Emu>,
    pub num_col: Applied<'a, i64>,
    pub spc_col: Applied<'a, units::Emu>,
    pub rtl_col: Applied<'a, bool>,
    pub from_word_art: Applied<'a, bool>,
    pub anchor: Applied<'a, a::TextAnchoringType>,
    pub anchor_ctr: Applied<'a, bool>,
    pub force_aa: Applied<'a, bool>,
    pub upright: Applied<'a, bool>,
    pub compat_ln_spc: Option<Applied<'a, bool>>,
    pub prst_tx_warp: Option<Applied<'a, &'a a::PresetTextShape>>,
    /// `a:noAutofit`, `a:normAutofit` or `a:spAutoFit`; none stated is no autofit.
    pub autofit: Option<Applied<'a, &'a a::TextBodyPropertiesChoiceChoice>>,
    pub scene3d: Option<Applied<'a, &'a a::Scene3D>>,
    pub shape3d: Option<Applied<'a, &'a a::TextBodyPropertiesChoice2Choice>>,
}

impl<'a> AppliedBody<'a> {
    /// The properties `stages` state, nearest first, each from the nearest stage stating it,
    /// else the schema's default.
    pub fn of(stages: &[(Source<'a>, &'a a::TextBodyProperties)]) -> Self {
        macro_rules! with_default {
            ($field:ident, $default:expr) => {
                stages
                    .iter()
                    .find_map(|&(source, b)| b.$field.clone().map(|v| Applied::new(v, source)))
                    .unwrap_or_else(|| Applied::new($default, Source::Default(DefaultRule::Schema)))
            };
        }
        macro_rules! optional {
            ($get:expr) => {
                stages
                    .iter()
                    .find_map(|&(source, b)| ($get)(b).map(|v| Applied::new(v, source)))
            };
        }
        AppliedBody {
            rot: with_default!(rot, units::Angle(0)),
            spc_first_last_para: with_default!(spc_first_last_para, false),
            vert_overflow: with_default!(vert_overflow, a::TextVertOverflowType::Overflow),
            horz_overflow: with_default!(horz_overflow, a::TextHorzOverflowType::Overflow),
            vert: with_default!(vert, a::TextVerticalType::Horz),
            wrap: with_default!(wrap, a::TextWrappingType::Square),
            l_ins: with_default!(l_ins, units::Emu(91440)),
            t_ins: with_default!(t_ins, units::Emu(45720)),
            r_ins: with_default!(r_ins, units::Emu(91440)),
            b_ins: with_default!(b_ins, units::Emu(45720)),
            num_col: with_default!(num_col, 1),
            spc_col: with_default!(spc_col, units::Emu(0)),
            rtl_col: with_default!(rtl_col, false),
            from_word_art: with_default!(from_word_art, false),
            anchor: with_default!(anchor, a::TextAnchoringType::T),
            anchor_ctr: with_default!(anchor_ctr, false),
            force_aa: with_default!(force_aa, false),
            upright: with_default!(upright, false),
            compat_ln_spc: optional!(|b: &'a a::TextBodyProperties| b.compat_ln_spc),
            prst_tx_warp: optional!(|b: &'a a::TextBodyProperties| b.prst_tx_warp.as_deref()),
            autofit: optional!(|b: &'a a::TextBodyProperties| b.choice.as_ref()),
            scene3d: optional!(|b: &'a a::TextBodyProperties| b.scene3d.as_deref()),
            shape3d: optional!(|b: &'a a::TextBodyProperties| b.choice_2.as_ref()),
        }
    }
}
