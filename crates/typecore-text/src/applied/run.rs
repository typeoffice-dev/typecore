//! A run's properties as the font crate measures them, with its links.

use slideglance_font::text_model::{
    RunProperties, StrikeType, TextCaps, TextOutline, UnderlineType,
};
use slideglance_units::{Emu, HundredthPt, Pt};
use typecore_model::resolve::AppliedRun;
use typecore_model::resolve::Typeface;
use typecore_model::resolve::{Applied, Source};
use typecore_model::schema::a;

use crate::drawn::SCRIPT_SHARE;

use super::{TextError, TextSources};

/// A face's name; a theme slot that names none leaves the run's slot empty, which the
/// font crate fills from [`super::script_fonts`] per script.
pub(super) fn named(face: Option<Typeface<'_>>) -> Option<String> {
    match face? {
        Typeface::Named(name) => Some(name.to_owned()),
        Typeface::ThemeScripts(_) => None,
    }
}

fn face(v: &Option<Applied<'_, Typeface<'_>>>) -> Option<String> {
    named(v.as_ref().map(|f| f.value))
}

/// A line drawn around the glyphs or under them: only a solid line draws, at the
/// schema's default width of one point where none is stated, as SlideGlance 1 read it.
fn drawn_line(ln: &a::LineProperties) -> Option<TextOutline> {
    matches!(ln.choice, Some(a::LinePropertiesChoiceChoice::SolidFill(_))).then(|| TextOutline {
        width: Emu::new(ln.w.map_or(12_700, |w| w.0)),
    })
}

pub(super) fn run_properties<'a>(
    sources: &dyn TextSources<'a>,
    r: &AppliedRun<'a>,
    own: Option<&'a a::TextCharacterProperties>,
) -> Result<RunProperties, TextError> {
    let rels = sources.rels(Source::Own);
    let link = |h: Option<&a::Hyperlink>| match h {
        Some(h) => sources.hyperlink(rels, h),
        None => Ok(None),
    };
    let shifted = r.baseline.as_ref().is_some_and(|b| b.value.0 != 0);
    Ok(RunProperties {
        font_size: r
            .sz
            .as_ref()
            .map(|s| Pt::new(s.value.0 as f64 / 100.0 * if shifted { SCRIPT_SHARE } else { 1.0 })),
        font_family: face(&r.latin),
        font_family_ea: face(&r.ea),
        font_family_cs: face(&r.cs),
        bold: r.b.as_ref().map(|v| v.value),
        italic: r.i.as_ref().map(|v| v.value),
        // A linked run is underlined once whatever underline it states: PowerPoint 16.114
        // for Mac drew a click link, a mouse-over link, and links stating `u="none"` and
        // `u="dbl"` alike (`testing/powerpoint-probes/not-drawn`, `hlink2`).
        underline: if linked(own) {
            Some(UnderlineType::Single)
        } else {
            r.u.as_ref().and_then(|u| underline(&u.value))
        },
        underline_line: match r.underline_line.as_ref().map(|u| u.value) {
            Some(a::TextCharacterPropertiesChoice3Choice::ULn(ln)) => drawn_line(ln),
            Some(a::TextCharacterPropertiesChoice3Choice::ULnTx(_)) | None => None,
        },
        kumimoji: r.kumimoji.as_ref().map(|v| v.value),
        normalize_heights: r.normalize_h.as_ref().map(|v| v.value),
        right_to_left: r.rtl.as_ref().map(|v| v.value),
        strike: r.strike.as_ref().and_then(|s| match s.value {
            a::TextStrikeType::NoStrike => Some(StrikeType::None),
            a::TextStrikeType::SngStrike => Some(StrikeType::Single),
            a::TextStrikeType::DblStrike => Some(StrikeType::Double),
            a::TextStrikeType::Unknown(_) => None,
        }),
        baseline: r
            .baseline
            .as_ref()
            .map_or(0.0, |b| b.value.0 as f64 / 1000.0),
        hyperlink: link(own.and_then(|o| o.hlink_click.as_deref()))?,
        outline: r.ln.as_ref().and_then(|l| drawn_line(l.value)),
        font_family_sym: face(&r.sym),
        kern: r.kern.as_ref().map(|k| HundredthPt::new(k.value)),
        caps: r.cap.as_ref().and_then(|c| match c.value {
            a::TextCapsType::None => Some(TextCaps::None),
            a::TextCapsType::Small => Some(TextCaps::Small),
            a::TextCapsType::All => Some(TextCaps::All),
            a::TextCapsType::Unknown(_) => None,
        }),
        char_spacing: r.spc.as_ref().map(|s| HundredthPt::new(s.value.0)),
        lang: r.lang.as_ref().map(|l| l.value.to_owned()),
        alt_lang: r.alt_lang.as_ref().map(|l| l.value.to_owned()),
        mouse_over_hyperlink: link(own.and_then(|o| o.hlink_mouse_over.as_deref()))?,
        math: None,
        math_wrap_width: None,
    })
}

/// Whether a run's own properties link it, on a click or on the mouse passing over it.
pub(super) fn linked(own: Option<&a::TextCharacterProperties>) -> bool {
    own.is_some_and(|o| o.hlink_click.is_some() || o.hlink_mouse_over.is_some())
}

fn underline(u: &a::TextUnderlineType) -> Option<UnderlineType> {
    use a::TextUnderlineType as U;
    Some(match u {
        U::None => UnderlineType::None,
        U::Words => UnderlineType::Words,
        U::Sng => UnderlineType::Single,
        U::Dbl => UnderlineType::Double,
        U::Heavy => UnderlineType::Heavy,
        U::Dotted => UnderlineType::Dotted,
        U::DottedHeavy => UnderlineType::DottedHeavy,
        U::Dash => UnderlineType::Dash,
        U::DashHeavy => UnderlineType::DashHeavy,
        U::DashLong => UnderlineType::DashLong,
        U::DashLongHeavy => UnderlineType::DashLongHeavy,
        U::DotDash => UnderlineType::DotDash,
        U::DotDashHeavy => UnderlineType::DotDashHeavy,
        U::DotDotDash => UnderlineType::DotDotDash,
        U::DotDotDashHeavy => UnderlineType::DotDotDashHeavy,
        U::Wavy => UnderlineType::Wavy,
        U::WavyHeavy => UnderlineType::WavyHeavy,
        U::WavyDbl => UnderlineType::WavyDouble,
        U::Unknown(_) => return None,
    })
}
