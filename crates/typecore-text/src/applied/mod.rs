//! The text the font crate measures, filled from a text body's effective values.
//!
//! A product's inheritance chain ([`TextChain`]) answers what each property comes to and
//! where from; this module turns those answers into `slideglance_font::text_model` bodies,
//! paragraphs and runs, the measuring subset the font crate reads, and the paint of their
//! runs. What a value names in the document (a relationship, a file, a link) the document
//! answers through [`TextSources`].

mod bullet;
mod paint;
mod run;

use std::fmt;
use std::sync::{Arc, OnceLock};

use slideglance_font::ScriptFontContext;
use slideglance_font::text_model::{
    AutoFit, BodyProperties, BulletFollowsText, BulletType, FontAlignment, HorizontalOverflow,
    Hyperlink, Paragraph, ParagraphAlignment, ParagraphProperties, SpacingValue, TabStop,
    TabStopAlignment, TextBody, TextRun, TextVerticalType, TextWarp, VerticalAnchor,
    VerticalOverflow, WrapMode,
};
use slideglance_math::{drawn_by_powerpoint, inline_omml};
use slideglance_units::{Emu, HundredthPt, Pt};
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{AppliedBody, AppliedParagraph, TextChain};
use typecore_model::resolve::{Source, Theme};
use typecore_model::schema::{a, a14};

pub use paint::{
    Glow, InnerShadow, OuterShadow, ParagraphPaint, RunEffects, RunPaint, TextFill, TextLine,
    body_paint, run_paint,
};

use bullet::bullet;

use crate::math_measurer::math_markup;
use crate::paragraph_room::run_draws_something;
use run::{named, run_properties};

/// A text body refers to something the document does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextError {
    /// A relationship ID that the part the value was stated in does not declare.
    MissingRelationship { id: String },
    /// A picture bullet's relationship points at a file the document does not hold.
    MissingAsset { path: String },
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextError::MissingRelationship { id } => {
                write!(f, "no relationship {id} in the part that states it")
            }
            TextError::MissingAsset { path } => write!(f, "the document holds no file {path}"),
        }
    }
}

impl std::error::Error for TextError {}

/// What a text body's document answers about the parts its values were stated in.
pub trait TextSources<'a> {
    /// The relationships of the part a value from `source` was stated in, where a relationship
    /// ID in that value (a picture bullet's `r:embed`, a link's `r:id`) is looked up.
    fn rels(&self, source: Source<'a>) -> &'a [Relationship];
    /// The bytes of the document's file at `path`, read again where the document released
    /// them; `None` for a file it does not hold.
    fn file(&self, path: &str) -> Option<Arc<[u8]>>;
    /// A run's link `link`, its relationship looked up in `rels`, as the document reads its
    /// target and action; `None` for a link that goes nowhere.
    fn hyperlink(
        &self,
        rels: &'a [Relationship],
        link: &a::Hyperlink,
    ) -> Result<Option<Hyperlink>, TextError>;
}

/// A text body of one empty paragraph and nothing else.
pub fn empty_body() -> &'static a::TextBody {
    static EMPTY: OnceLock<a::TextBody> = OnceLock::new();
    EMPTY.get_or_init(|| a::TextBody {
        p: vec![a::TextParagraph::default()],
        ..a::TextBody::default()
    })
}

/// The theme's per-script faces, which a run whose East Asian or complex-script slot
/// names no face ([`typecore_model::resolve::Typeface::ThemeScripts`]) draws its parts in.
pub fn script_fonts(theme: &Theme<'_>) -> ScriptFontContext {
    let table = |c: Option<&a::FontCollection>| {
        c.map(|c| {
            c.font
                .iter()
                .filter_map(|f| Some((f.script.clone()?, f.typeface.clone()?)))
                .collect()
        })
        .unwrap_or_default()
    };
    let scheme = theme.fonts;
    ScriptFontContext::new(
        table(scheme.and_then(|s| s.major_font.as_deref())),
        table(scheme.and_then(|s| s.minor_font.as_deref())),
    )
}

/// A text body read through `chain`, its parts and links answered by `sources`.
pub fn text_body<'a>(
    sources: &dyn TextSources<'a>,
    chain: &TextChain<'a>,
    body: &'a a::TextBody,
    body_properties: BodyProperties,
) -> Result<TextBody, TextError> {
    let paragraphs = body
        .p
        .iter()
        .map(|para| paragraph(sources, chain, para))
        .collect::<Result<_, _>>()?;
    Ok(TextBody {
        paragraphs,
        body_properties,
    })
}

/// A body's effective `a:bodyPr` as the font crate reads it.
pub fn body_properties(b: &AppliedBody<'_>) -> BodyProperties {
    let (auto_fit, font_scale, ln_spc_reduction) = match b.autofit.as_ref().map(|a| a.value) {
        Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n)) => (
            AutoFit::NormAutofit,
            n.font_scale.map_or(1.0, |v| ratio(v.0)),
            n.ln_spc_reduction.map_or(0.0, |v| ratio(v.0)),
        ),
        Some(a::TextBodyPropertiesChoiceChoice::SpAutoFit(_)) => (AutoFit::SpAutofit, 1.0, 0.0),
        Some(a::TextBodyPropertiesChoiceChoice::NoAutofit(_)) | None => {
            (AutoFit::NoAutofit, 1.0, 0.0)
        }
    };
    BodyProperties {
        anchor: match b.anchor.value {
            a::TextAnchoringType::Ctr => VerticalAnchor::Ctr,
            a::TextAnchoringType::B => VerticalAnchor::B,
            // The font crate anchors at the top, the middle or the bottom; `just` and
            // `dist` set the text from the top as SlideGlance 1 did.
            a::TextAnchoringType::T
            | a::TextAnchoringType::Just
            | a::TextAnchoringType::Dist
            | a::TextAnchoringType::Unknown(_) => VerticalAnchor::T,
        },
        margin_left: Emu::new(b.l_ins.value.0),
        margin_right: Emu::new(b.r_ins.value.0),
        margin_top: Emu::new(b.t_ins.value.0),
        margin_bottom: Emu::new(b.b_ins.value.0),
        wrap: match b.wrap.value {
            a::TextWrappingType::None => WrapMode::None,
            a::TextWrappingType::Square | a::TextWrappingType::Unknown(_) => WrapMode::Square,
        },
        auto_fit,
        font_scale,
        ln_spc_reduction,
        num_col: u32::try_from(b.num_col.value.clamp(1, 16)).unwrap_or(1),
        column_spacing: Emu::new(b.spc_col.value.0),
        rtl_columns: b.rtl_col.value,
        upright: b.upright.value,
        rotation: b.rot.value.0 as f64 / 60_000.0,
        horizontal_overflow: match b.horz_overflow.value {
            a::TextHorzOverflowType::Clip => HorizontalOverflow::Clip,
            a::TextHorzOverflowType::Overflow | a::TextHorzOverflowType::Unknown(_) => {
                HorizontalOverflow::Overflow
            }
        },
        vertical_overflow: match b.vert_overflow.value {
            a::TextVertOverflowType::Clip => VerticalOverflow::Clip,
            a::TextVertOverflowType::Ellipsis => VerticalOverflow::Ellipsis,
            a::TextVertOverflowType::Overflow | a::TextVertOverflowType::Unknown(_) => {
                VerticalOverflow::Overflow
            }
        },
        vert: vertical_type(&b.vert.value),
        spc_first_last_para: b.spc_first_last_para.value,
        compat_ln_spc: b.compat_ln_spc.as_ref().is_some_and(|c| c.value),
        prst_tx_warp: b
            .prst_tx_warp
            .as_ref()
            .and_then(|w| text_warp(w.value, b.from_word_art.value)),
        anchor_center: b.anchor_ctr.value,
        flat_text_z: match b.shape3d.as_ref().map(|s| s.value) {
            Some(a::TextBodyPropertiesChoice2Choice::FlatTx(f)) => {
                Some(Emu::new(f.z.map_or(0, |z| z.0)))
            }
            Some(a::TextBodyPropertiesChoice2Choice::Sp3d(_)) | None => None,
        },
        laid_out_text_height: None,
        face_lines: false,
        force_aa: b.force_aa.value,
    }
}

/// `ST_TextVerticalType` as the font crate reads it; an unknown token reads as `horz`.
pub fn vertical_type(v: &a::TextVerticalType) -> TextVerticalType {
    match v {
        a::TextVerticalType::Vert => TextVerticalType::Vert,
        a::TextVerticalType::Vert270 => TextVerticalType::Vert270,
        a::TextVerticalType::EaVert => TextVerticalType::EaVert,
        a::TextVerticalType::WordArtVert => TextVerticalType::WordArtVert,
        a::TextVerticalType::WordArtVertRtl => TextVerticalType::WordArtVertRtl,
        a::TextVerticalType::MongolianVert => TextVerticalType::MongolianVert,
        a::TextVerticalType::Horz | a::TextVerticalType::Unknown(_) => TextVerticalType::Horz,
    }
}

/// 1/1000 of a percent as a ratio: 100000 is 1.0.
fn ratio(v: i64) -> f64 {
    v as f64 / 100_000.0
}

/// A warp preset with its adjust values and whether the text fills it (`fromWordArt`);
/// `textNoShape` is no warp.
fn text_warp(w: &a::PresetTextShape, from_word_art: bool) -> Option<TextWarp> {
    let preset = slideglance_ooxml::Value::format(w.prst.as_ref()?);
    if preset == "textNoShape" {
        return None;
    }
    let adjust_values = w
        .av_lst
        .iter()
        .flat_map(|l| &l.gd)
        .filter_map(|g| {
            let value = g
                .fmla
                .as_deref()?
                .strip_prefix("val ")?
                .trim()
                .parse()
                .ok()?;
            Some((g.name.clone()?, value))
        })
        .collect();
    Some(TextWarp {
        preset,
        adjust_values,
        from_word_art,
    })
}

fn paragraph<'a>(
    sources: &dyn TextSources<'a>,
    chain: &TextChain<'a>,
    para: &'a a::TextParagraph,
) -> Result<Paragraph, TextError> {
    let applied = chain.paragraph(para);
    let mut runs = Vec::with_capacity(para.choice.len());
    for child in &para.choice {
        let (text, r_pr, field_type) = match child {
            a::TextParagraphChoiceChoice::R(r) => {
                (r.t.clone().unwrap_or_default(), r.r_pr.as_deref(), None)
            }
            a::TextParagraphChoiceChoice::Br(b) => ("\n".to_owned(), b.r_pr.as_deref(), None),
            a::TextParagraphChoiceChoice::Fld(f) => (
                f.t.clone().unwrap_or_default(),
                f.r_pr.as_deref(),
                f.type_.clone(),
            ),
            a::TextParagraphChoiceChoice::M(m) => {
                runs.push(math_run(sources, chain, &applied, m)?);
                continue;
            }
        };
        let properties = run_properties(sources, &chain.run_properties(&applied, r_pr), r_pr)?;
        runs.push(TextRun {
            text,
            properties,
            field_type,
        });
    }
    settle_equations(&mut runs);
    // A paragraph that states no `<a:endParaRPr>` ends in a mark set as its
    // last run is: on the text-metrics probe
    // (`testing/powerpoint-probes/text-metrics`) PowerPoint 16.113 for Mac
    // stood the last line of such a paragraph at the share its last run's
    // Latin face gives, not its list style's face.
    let end_r_pr = para.end_para_r_pr.as_deref();
    let last_run = runs.iter().rev().find(|run| run.properties.math.is_none());
    let end = match (end_r_pr, last_run) {
        (None, Some(last)) => last.properties.clone(),
        _ => run_properties(sources, &chain.run_properties(&applied, end_r_pr), end_r_pr)?,
    };
    Ok(Paragraph {
        runs,
        properties: paragraph_properties(sources, chain, &applied)?,
        end_para_run_properties: Some(end),
    })
}

/// An Office Math run: no text of its own, the equation as OMML, measured at the size
/// its own run properties inside the equation state where they state one.
fn math_run<'a>(
    sources: &dyn TextSources<'a>,
    chain: &TextChain<'a>,
    applied: &AppliedParagraph<'a>,
    m: &a14::TextMath,
) -> Result<TextRun, TextError> {
    let omml = slideglance_ooxml::write_fragment(m, "a14:m");
    let mut properties = run_properties(sources, &chain.run_properties(applied, None), None)?;
    if let Some(size) = omml_run_size(&omml) {
        properties.font_size = Some(size);
    }
    properties.math = Some(omml);
    Ok(TextRun {
        text: String::new(),
        properties,
        field_type: None,
    })
}

/// A paragraph's equations as PowerPoint 16.113 for Mac sets them.
///
/// An equation whose markup states an `m:mathPr` draws nothing, neither the equation nor
/// its fallback, so it loses its markup and takes no room
/// ([`drawn_by_powerpoint`]). An equation sharing its paragraph with any
/// text run, a space included, is set in text style, and one alone in it or beside other
/// equations only in display style ([`inline_omml`]): the choice is
/// written into the markup here, where the paragraph is in hand, so every measurement and
/// drawing of the run agrees on it.
fn settle_equations(runs: &mut [TextRun]) {
    for run in runs.iter_mut() {
        if math_markup(&run.properties).is_some_and(|m| !drawn_by_powerpoint(m)) {
            run.properties.math = None;
            run.text.clear();
        }
    }
    let shares_with_text = runs
        .iter()
        .any(|run| math_markup(&run.properties).is_none() && run_draws_something(run));
    if !shares_with_text {
        return;
    }
    for run in runs.iter_mut() {
        if let Some(markup) = math_markup(&run.properties) {
            run.properties.math = Some(inline_omml(markup));
        }
    }
}

/// The size the first DrawingML run properties (`a:rPr sz`) inside an equation state.
fn omml_run_size(omml: &str) -> Option<Pt> {
    let start = omml.find("<a:rPr")?;
    let tag = &omml[start..start + omml[start..].find('>')?];
    let rest = &tag[tag.find(" sz=\"")? + 5..];
    let hundredths: f64 = rest[..rest.find('"')?].parse().ok()?;
    Some(Pt::new(hundredths / 100.0))
}

fn spacing(s: &a::TextSpacing) -> Option<SpacingValue> {
    match s.choice.as_ref()? {
        a::TextSpacingChoiceChoice::SpcPts(v) => Some(SpacingValue::Pts {
            value: HundredthPt::new(v.val.unwrap_or(0)),
        }),
        a::TextSpacingChoiceChoice::SpcPct(v) => Some(SpacingValue::Pct {
            value: v.val.map_or(0.0, |p| p.0 as f64),
        }),
    }
}

fn paragraph_properties<'a>(
    sources: &dyn TextSources<'a>,
    chain: &TextChain<'a>,
    p: &AppliedParagraph<'a>,
) -> Result<ParagraphProperties, TextError> {
    let (line_spacing, line_spacing_points) =
        match p.ln_spc.as_ref().and_then(|l| l.value.choice.as_ref()) {
            Some(a::TextSpacingChoiceChoice::SpcPct(v)) => (v.val.map(|p| p.0 as f64), None),
            Some(a::TextSpacingChoiceChoice::SpcPts(v)) => (None, v.val.map(HundredthPt::new)),
            None => (None, None),
        };
    let bullet = match &p.bullet {
        Some(b) => Some(bullet(sources, b)?),
        None => None,
    };
    let mut follows = BulletFollowsText::none();
    let mut bullet_font = None;
    let mut bullet_size_pct = None;
    let mut bullet_size_points = None;
    match p.bullet_color.as_ref().map(|c| c.value) {
        Some(a::TextParagraphPropertiesChoiceChoice::BuClrTx(_)) => follows.color = true,
        Some(a::TextParagraphPropertiesChoiceChoice::BuClr(_)) | None => {}
    }
    match p.bullet_size.as_ref().map(|s| s.value) {
        Some(a::TextParagraphPropertiesChoice2Choice::BuSzTx(_)) => follows.size = true,
        Some(a::TextParagraphPropertiesChoice2Choice::BuSzPct(v)) => {
            bullet_size_pct = v.val.map(|p| p.0 as f64);
        }
        Some(a::TextParagraphPropertiesChoice2Choice::BuSzPts(v)) => {
            bullet_size_points = v.val.map(|s| Pt::new(s.0 as f64 / 100.0));
        }
        None => {}
    }
    match p.bullet_font.as_ref().map(|f| f.value) {
        Some(a::TextParagraphPropertiesChoice3Choice::BuFontTx(_)) => follows.font = true,
        // An automatic number is drawn in the first run's own face whatever `buFont`
        // names: PowerPoint 16.113.4 for Mac drew numbers under `buFont` `+mj-lt`,
        // `+mn-lt` and `Courier New` in the runs' Arial, where a character bullet took
        // the face `buFont` names (`testing/powerpoint-probes/vrt-variants`,
        // `bullet-font`).
        Some(a::TextParagraphPropertiesChoice3Choice::BuFont(f))
            if !matches!(bullet, Some(BulletType::AutoNum { .. })) =>
        {
            bullet_font = named(chain.typeface(f, None));
        }
        Some(a::TextParagraphPropertiesChoice3Choice::BuFont(_)) => {}
        None => {}
    }
    Ok(ParagraphProperties {
        alignment: match p.algn.value {
            a::TextAlignType::L => Some(ParagraphAlignment::L),
            a::TextAlignType::Ctr => Some(ParagraphAlignment::Ctr),
            a::TextAlignType::R => Some(ParagraphAlignment::R),
            a::TextAlignType::Just => Some(ParagraphAlignment::Just),
            // The font crate sets four alignments; the distributed ones were left to its
            // default by SlideGlance 1 as well.
            a::TextAlignType::JustLow
            | a::TextAlignType::Dist
            | a::TextAlignType::ThaiDist
            | a::TextAlignType::Unknown(_) => None,
        },
        line_spacing,
        line_spacing_points,
        space_before: p.spc_bef.as_ref().and_then(|s| spacing(s.value)),
        space_after: p.spc_aft.as_ref().and_then(|s| spacing(s.value)),
        level: p.level,
        bullet,
        bullet_font,
        bullet_size_pct,
        bullet_size_points,
        font_alignment: p.font_algn.as_ref().map(|f| match f.value {
            a::TextFontAlignType::T => FontAlignment::Top,
            a::TextFontAlignType::Ctr => FontAlignment::Center,
            a::TextFontAlignType::Base => FontAlignment::Baseline,
            a::TextFontAlignType::B => FontAlignment::Bottom,
            a::TextFontAlignType::Auto | a::TextFontAlignType::Unknown(_) => FontAlignment::Auto,
        }),
        bullet_follows_text: follows,
        margin_left: p.mar_l.as_ref().map(|m| Emu::new(m.value.0)),
        margin_right: p.mar_r.as_ref().map(|m| Emu::new(m.value.0)),
        indent: p.indent.as_ref().map(|m| Emu::new(m.value.0)),
        tab_stops: p.tab_lst.as_ref().map_or_else(Vec::new, |t| {
            t.value
                .tab
                .iter()
                .map(|tab| TabStop {
                    position: Emu::new(tab.pos.map_or(0, |p| p.0)),
                    alignment: match tab.algn {
                        Some(a::TextTabAlignType::Ctr) => TabStopAlignment::Ctr,
                        Some(a::TextTabAlignType::R) => TabStopAlignment::R,
                        Some(a::TextTabAlignType::Dec) => TabStopAlignment::Dec,
                        Some(a::TextTabAlignType::L | a::TextTabAlignType::Unknown(_)) | None => {
                            TabStopAlignment::L
                        }
                    },
                })
                .collect()
        }),
        default_tab_size: p.def_tab_sz.as_ref().map(|m| Emu::new(m.value.0)),
        rtl: p.rtl.as_ref().is_some_and(|r| r.value),
        hanging_punctuation: p.hanging_punct.as_ref().map(|h| h.value),
        latin_line_break: p.latin_ln_brk.as_ref().map(|l| l.value),
        east_asian_line_break: p.ea_ln_brk.as_ref().map(|e| e.value),
        default_run_properties: None,
    })
}
