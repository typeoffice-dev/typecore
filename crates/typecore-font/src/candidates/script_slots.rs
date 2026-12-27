//! Splitting a run by script and resolving the face that draws each slot.

use super::*;
use crate::hold::RunHold;

/// Whether a run's parts can draw in different faces, so each part has
/// to find its own.
///
/// A run whose Latin and East Asian families differ always can. A run
/// holding a complex-script part can when it names a complex-script
/// family, `<a:cs>`, other than its Latin one, or when the deck's theme
/// declares an entry for that part's script; a run holding a
/// Symbol-range part can when it names a symbol family. Those slots
/// lead their own kind of segment and are never consulted for a run
/// drawn whole.
pub fn needs_script_split(
    props: &RunProperties,
    parts: &[TextPart],
    script_fonts: &ScriptFontContext,
) -> bool {
    let latin = props.font_family.as_deref();
    if matches!((latin, props.font_family_ea.as_deref()), (Some(l), Some(ea)) if l != ea) {
        return true;
    }
    // A run naming no East Asian family draws its East Asian parts in the
    // theme's entry for their script and every other part in its Latin
    // family, so a run mixing the two splits as one naming both does.
    // Measured in PowerPoint 16.113.4 for Mac: in a `ko-KR` run inheriting
    // Calibri and an empty `+mn-ea`, the digits of `1446년에` and the `,`
    // and `.` among the Hangul were drawn in Calibri and the Hangul in the
    // theme's `Hang` entry, Malgun Gothic (corpus
    // `generated/inherit-korean` slide 1). The rule reads the parts' kind,
    // not their script, so kana, Hangul and Han split alike (CJK
    // equality).
    if latin.is_some()
        && props.font_family_ea.is_none()
        && parts.iter().any(|part| part.script.is_ea())
        && parts.iter().any(|part| !part.script.is_ea())
    {
        return true;
    }
    let cs_differs = props
        .font_family_cs
        .as_deref()
        .is_some_and(|cs| Some(cs) != latin);
    let sym_named = props.font_family_sym.is_some();
    parts.iter().any(|part| {
        let complex_with_a_face = part.script.is_complex()
            && (cs_differs
                || part
                    .script
                    .code()
                    .is_some_and(|code| script_fonts.fallback_font(code).is_some()));
        complex_with_a_face || (sym_named && part.script == Script::Symbol)
    })
}

/// The families a segment of `script` may draw in, in the order the
/// standard puts them.
///
/// An East Asian segment takes the run's East Asian family, then
/// `theme_fallback`, then its Latin family. A complex-script segment,
/// Arabic, Hebrew, Thai or an Indic script, takes the run's
/// complex-script family, `<a:cs>`, then `theme_fallback`, then its
/// Latin family: `<a:cs>` is the standard's slot for those characters
/// and not a fallback for Latin, so it leads its own kind of segment
/// and never trails another's. A segment of the Symbol and Wingdings
/// Private Use range takes the run's symbol family first, since those
/// codepoints mean nothing in any other face. A Latin one takes the
/// Latin family and then the East Asian.
///
/// `theme_fallback` is passed in rather than read here because the
/// caller holds the run, and both modes hand over the same thing: the
/// entry for the script the whole run is written in, which
/// [`crate::ScriptFontContext::fallback_for_run`] answers. A Han
/// segment cannot say which of the three Han-writing languages it
/// belongs to, and the run still can, in its kana, its Hangul or its
/// `@altLang`, so a segment is never asked a question only the run can
/// answer.
#[must_use]
pub fn script_font_slots<'a>(
    script: Script,
    text: &str,
    props: &'a RunProperties,
    theme_fallback: Option<&'a str>,
) -> Vec<Option<&'a str>> {
    if script.is_ea() {
        return vec![
            props.font_family_ea.as_deref(),
            theme_fallback,
            props.font_family.as_deref(),
        ];
    }
    if script.is_complex() {
        return vec![
            props.font_family_cs.as_deref(),
            theme_fallback,
            props.font_family.as_deref(),
        ];
    }
    // The classifier makes a segment of the Symbol range on its own;
    // the character test remains for a caller that splits differently.
    if props.font_family_sym.is_some()
        && (script == Script::Symbol
            || text
                .chars()
                .all(|c| crate::text_measure::is_sym_pua_codepoint(c as u32)))
    {
        return vec![
            props.font_family_sym.as_deref(),
            props.font_family.as_deref(),
        ];
    }
    vec![
        props.font_family.as_deref(),
        props.font_family_ea.as_deref(),
    ]
}

/// The face a segment draws with, and whether a real italic face took
/// the place of the skew.
///
/// Both the renderer's path mode and the measurer that sizes its lines
/// come here with the same resolver and the same `candidates`, which is
/// what makes a line laid out in the face it is drawn in.
///
/// `candidates` is the list text mode builds its `font-family`
/// attribute from, so a run reaches the same faces in the same order
/// whichever mode draws it. The deck's own `<a:fontScheme>` entry is
/// among them and is asked through [`FontResolver::resolve_theme`], so
/// the replacement is recorded against the family the run named.
///
/// Last comes [`FontResolver::last_resort_for_text`], which takes the
/// segment's text and so can hand a Hangul segment the bundled face
/// that draws Hangul. The answer is never `None` on a resolver that has
/// one: a segment reaching the end draws in a face the deck did not
/// name, and never draws nothing.
pub fn resolve_run_face(
    resolver: &dyn FontResolver,
    props: &RunProperties,
    font_family: Option<&str>,
    font_family_ea: Option<&str>,
    theme_fallback: Option<&str>,
    candidates: &[FontCandidate],
    text: &str,
) -> (Option<Arc<FontFace>>, bool) {
    choose_run_face(
        resolver,
        props,
        font_family,
        font_family_ea,
        theme_fallback,
        candidates,
    )
    .face_for(resolver, text)
}

/// What [`resolve_run_face`] decides before it reads the segment's text.
///
/// Every lookup of the chain answers for a family name and a style, so a
/// run's segments that share their families, their theme entry and their
/// style reach the same answer whatever they say; only the two steps that
/// read the characters ([`Self::face_for`]) are taken per segment. A
/// measurer asking word after word of one paragraph keeps this and asks
/// the chain once.
#[derive(Clone)]
pub struct RunFaceChoice {
    requested: String,
    style: crate::text_measurer::FontStyle,
    chosen: Chosen,
    /// Whether a hosted face the run asked for had not arrived: the app set asks for no file
    /// on its behalf ([`crate::hold`]).
    held: bool,
}

#[derive(Clone)]
enum Chosen {
    /// A face of the run's own family that draws the style itself.
    Styled(Arc<FontFace>),
    /// A candidate answered: its face with the style's axes pinned, and
    /// the styled face of its family where the face does not draw the
    /// style, which takes over where it draws every character the face
    /// draws.
    Candidate {
        face: Arc<FontFace>,
        styled: Option<Arc<FontFace>>,
    },
    /// No candidate answered: the end of the chain picks by the text.
    LastResort,
}

/// [`resolve_run_face`] up to the steps that read the segment's text.
pub fn choose_run_face(
    resolver: &dyn FontResolver,
    props: &RunProperties,
    font_family: Option<&str>,
    font_family_ea: Option<&str>,
    theme_fallback: Option<&str>,
    candidates: &[FontCandidate],
) -> RunFaceChoice {
    let style = crate::text_measurer::FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    };
    // The name the deck asked for, which is what a substitution is
    // recorded against. An empty string stands for a run that names no
    // family at all, so the row still says a face was replaced.
    let requested = font_family.or(font_family_ea).unwrap_or_default();
    let hold = RunHold::start(false);
    let choice = |chosen| RunFaceChoice {
        requested: requested.to_owned(),
        style,
        chosen,
        held: hold.held(),
    };
    // A face that draws the style itself, the run's Latin family first
    // and its East Asian family second, answers before any candidate:
    // the run asked for that face, and a bold face supplied under the
    // family's name is the deck's own word.
    if style.bold || style.italic {
        for family in [font_family, font_family_ea].into_iter().flatten() {
            if let Some(face) = crate::variants::resolve_styled(resolver, family, style) {
                crate::drawn_fonts::note_own(family);
                return choice(Chosen::Styled(face));
            }
        }
    }
    let mut face = None;
    let mut hit_name: Option<&str> = None;
    for candidate in candidates {
        // The deck's own theme entry is recorded as the replacement it
        // is; every other candidate carries the step the chain builder
        // put it there for, so a hit on any of them is reported too.
        let hit = if Some(candidate.name.as_str()) == theme_fallback {
            resolver.resolve_theme(requested, &candidate.name)
        } else {
            resolver.resolve_candidate(requested, &candidate.name, candidate.step)
        };
        if hit.is_some() {
            face = hit;
            hit_name = Some(candidate.name.as_str());
            break;
        }
    }
    let Some(found) = face else {
        return choice(Chosen::LastResort);
    };
    // A bold or italic run drawn in a candidate face draws in that
    // family's own styled face where one is installed, as it does in the
    // family it names: PowerPoint draws a bold run whose Hangul, kana or
    // Han falls to the theme's script font in MalgunGothicBold,
    // YuGothic-Bold, MicrosoftYaHei-Bold or MicrosoftJhengHeiBold, and a
    // bold Latin run reaching Calibri or Century Gothic through the theme
    // in Calibri-Bold or CenturyGothic-Bold (usecases `product-plan-ko`,
    // `-ja`, `-zh-hans`, `-zh-hant` slide 3, `investor-pitch` slide 7).
    // The styled face is asked under the candidate's name and under the
    // family the hit face reports, so a localized name (`맑은 고딕`) finds
    // the bold face registered under the English one. Every script is
    // asked alike (CJK equality: Hang, Jpan, Hans, Hant).
    let already =
        (!style.bold || found.effective_weight() >= 600) && (!style.italic || found.draws_italic());
    let styled = if (style.bold || style.italic) && !already {
        let family = found.family_name();
        hit_name
            .into_iter()
            .chain(family.as_deref())
            .find_map(|name| crate::variants::resolve_styled(resolver, name, style))
    } else {
        None
    };
    // A variable face pinned to the style's axes is the styled face;
    // a static one comes back as it is and its weight tells the
    // renderer to embolden or skew.
    choice(Chosen::Candidate {
        face: crate::variants::pin_axes(found, style),
        styled: styled.map(|styled| crate::variants::pin_axes(styled, style)),
    })
}

impl RunFaceChoice {
    /// The face a segment saying `text` draws with, and whether a real
    /// italic face took the place of the skew: the styled face of the
    /// candidate's family where it draws every character of `text` the
    /// candidate draws, and the end of the chain's face for the text
    /// where no candidate answered.
    pub fn face_for(
        &self,
        resolver: &dyn FontResolver,
        text: &str,
    ) -> (Option<Arc<FontFace>>, bool) {
        let face = match &self.chosen {
            Chosen::Styled(face) => Some(Arc::clone(face)),
            Chosen::Candidate { face, styled } => Some(Arc::clone(
                styled
                    .as_ref()
                    // Pinning the axes leaves the character map as it is.
                    .filter(|styled| {
                        text.chars()
                            .filter(|&c| face.glyph_index(c).is_some())
                            .all(|c| styled.glyph_index(c).is_some())
                    })
                    .unwrap_or(face),
            )),
            Chosen::LastResort => {
                let _hold = RunHold::start(self.held);
                resolver
                    .last_resort_for_text(&self.requested, text)
                    .map(|face| crate::variants::pin_axes(face, self.style))
            }
        };
        let italic_drawn = face.as_ref().is_some_and(|f| f.draws_italic());
        (face, italic_drawn)
    }
}
