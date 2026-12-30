//! Where a paragraph's lines start and how much of the column they get:
//! its margins, its first-line indent, and the bullet hung in front of it.
//!
//! This is the one statement of those rules. The renderer draws by it,
//! and [`crate::text_block::layout_paragraphs_with`] wraps by it, so the box a layout
//! measures for a paragraph with `marL`, `marR`, `indent` or a bullet is
//! the box the drawing fills.
//!
//! **Which number a paragraph shows.** `PowerPoint` numbers `a:buAutoNum`
//! paragraphs per indent level: consecutive paragraphs at one level with
//! the same scheme and `startAt` count up; a paragraph at that level with
//! another scheme, another start, a character bullet or no bullet ends the
//! sequence; a paragraph at a shallower level ends every deeper sequence,
//! so a sub-list under item 2 starts again at `a.`. An empty paragraph
//! shows no number and neither counts nor interrupts.
//!
//! **Where the text after a bullet starts.** The bullet sits in the hanging
//! indent (`marL + indent`) and the text at `marL`. When the bullet is wider
//! than that indent - a two-digit number, or any number at a large size -
//! `PowerPoint` starts the first line at the bullet's end instead, so the
//! number never runs into its text. Lines after the first return to
//! `marL`. This applies to start-aligned and justified paragraphs; a
//! centred or end-aligned line has no hanging indent to overrun.
//!
//! **A right-to-left paragraph is the mirror image.** `<a:pPr rtl="1">`
//! measures `marL` and `indent` from the right inset, and `marR` narrows
//! the column from the left.

use typecore_font::text_model::{
    AutoNumScheme, BulletType, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties,
    TextRun,
};
use typecore_units::{Emu, Pt};

use crate::math_measurer::math_markup;
use crate::text_block::PX_PER_PT;
use std::borrow::Cow;

use typecore_font::symbol_faces::{is_symbol_face, symbol_equivalents};
use typecore_font::text_measurer::{FontStyle, TextMeasurer};

/// Returns true if `props` describes a paragraph with an active bullet:
/// a character, an auto-number or a picture, but not `<a:buNone/>`.
#[must_use]
pub fn has_visible_bullet(props: &ParagraphProperties) -> bool {
    matches!(
        props.bullet,
        Some(BulletType::Char { .. } | BulletType::AutoNum { .. } | BulletType::Picture { .. })
    )
}

/// Whether a run puts something on the slide: text to draw, or an
/// equation to typeset. A run standing in for an equation may carry an
/// empty `mc:Fallback`, and it still draws.
#[must_use]
pub fn run_draws_something(run: &TextRun) -> bool {
    !run.text.is_empty() || math_markup(&run.properties).is_some()
}

/// Whether any run of `para` puts something on the slide.
#[must_use]
pub fn paragraph_has_text(para: &Paragraph) -> bool {
    para.runs.iter().any(run_draws_something)
}

/// The run a bullet follows when it names no font, colour or size of its
/// own: the paragraph's first run that draws.
#[must_use]
pub fn first_text_run(para: &Paragraph) -> Option<&TextRun> {
    para.runs.iter().find(|run| run_draws_something(run))
}

/// One running auto-number sequence at one indent level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sequence {
    scheme: AutoNumScheme,
    start_at: u32,
    count: u32,
}

/// The auto-number sequences open while one text body is laid out, by
/// indent level.
#[derive(Debug, Default)]
pub struct AutoNumCounters {
    levels: Vec<Option<Sequence>>,
}

impl AutoNumCounters {
    /// Counters for a fresh text body: no sequence open at any level.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The bullet text of the next paragraph, advancing the sequences.
    ///
    /// Call once per paragraph, in order, including paragraphs with no
    /// bullet: those are what end a sequence. `has_text` is whether any
    /// run of the paragraph draws; an empty paragraph draws no bullet
    /// and leaves every sequence as it was.
    pub fn next_bullet(&mut self, props: &ParagraphProperties, has_text: bool) -> Option<String> {
        if !has_text {
            return None;
        }
        let level = usize::from(props.level);
        if self.levels.len() <= level {
            self.levels.resize(level + 1, None);
        }
        // A paragraph at this level closes every deeper sequence.
        for deeper in self.levels.iter_mut().skip(level + 1) {
            *deeper = None;
        }
        let bullet = props.bullet.as_ref().filter(|_| has_visible_bullet(props));
        match bullet {
            Some(BulletType::AutoNum { scheme, start_at }) => {
                let count = match self.levels[level] {
                    Some(open) if open.scheme == *scheme && open.start_at == *start_at => {
                        open.count + 1
                    }
                    _ => 1,
                };
                self.levels[level] = Some(Sequence {
                    scheme: *scheme,
                    start_at: *start_at,
                    count,
                });
                Some(format_auto_num(*scheme, start_at + count - 1))
            }
            Some(BulletType::Char { char }) => {
                self.levels[level] = None;
                Some(char.clone())
            }
            // A picture bullet has no glyph: it is drawn as an image beside
            // the line, so it answers no text, and the numbering restarts
            // as it does for any unnumbered paragraph.
            Some(BulletType::None | BulletType::Picture { .. }) | None => {
                self.levels[level] = None;
                None
            }
        }
    }
}

/// The bullet's size in points, for text drawn at `text_font_size_pt`.
///
/// `<a:buSzPts>` states the size outright and `<a:buSzPct>` states it as a
/// share of the text's; the absolute form wins where both arrive. A
/// paragraph carrying neither draws its bullet at the text's own size.
#[must_use]
pub fn bullet_font_size_pt(props: &ParagraphProperties, text_font_size_pt: f64) -> f64 {
    if let Some(points) = props.bullet_size_points {
        return points.raw();
    }
    props.bullet_size_pct.map_or(text_font_size_pt, |pct| {
        text_font_size_pt * (pct / 100_000.0)
    })
}

/// The side of a picture bullet's square against the bullet's size.
///
/// `PowerPoint` draws a `<a:buBlip>` as a square 12.5 pt on a side beside
/// 18 pt text and 25 pt beside 36 pt, and scales it with `buSzPct` from
/// there: the bullet's size over 1.44, whatever the face.
pub const PICTURE_BULLET_SCALE: f64 = 1.0 / 1.44;

/// The side of the square a picture bullet of `props` draws in, in px,
/// for text drawn at `text_font_size_pt`; `None` for every other kind of
/// bullet and for a picture with no bytes.
#[must_use]
pub fn picture_bullet_size_px(props: &ParagraphProperties, text_font_size_pt: f64) -> Option<f64> {
    let Some(BulletType::Picture { bytes, .. }) = props.bullet.as_ref() else {
        return None;
    };
    if bytes.is_empty() {
        return None;
    }
    Some(bullet_font_size_pt(props, text_font_size_pt) * PICTURE_BULLET_SCALE * PX_PER_PT)
}

/// Whether the bullet of `props` is an automatic number.
fn is_number(props: &ParagraphProperties) -> bool {
    matches!(props.bullet, Some(BulletType::AutoNum { .. }))
}

/// The weight and the slant the bullet of `props` is drawn in beside
/// `first_run`: a number is bold and slanted as the run is, a character
/// stands upright and of the plain weight whatever the run states.
///
/// Measured in PowerPoint 16.114 for Mac
/// (`testing/powerpoint-probes/bullet-look`): a character in Arial and in the
/// run's face, and `1.` in either, beside a plain run, a bold one, a slanted
/// one and one of both.
#[must_use]
pub fn bullet_style(props: &ParagraphProperties, first_run: Option<&RunProperties>) -> FontStyle {
    let followed = first_run.filter(|_| is_number(props));
    FontStyle {
        bold: followed.is_some_and(|run| run.bold == Some(true)),
        italic: followed.is_some_and(|run| run.italic == Some(true)),
    }
}

/// How wide a bullet draws, in pixels.
///
/// Measured in the face the bullet is drawn in ([`bullet_as_drawn`]),
/// falling back to the first run's families, in the weight and the slant of
/// [`bullet_style`]. `chain` is the `font-family` chain the bullet is written
/// with, for a browser-backed measurer; a measurer reading faces ignores it.
#[must_use]
pub fn bullet_width_px(
    bullet_text: &str,
    props: &ParagraphProperties,
    first_run: Option<&RunProperties>,
    text_font_size_pt: f64,
    measurer: &dyn TextMeasurer,
    chain: Option<&str>,
) -> f64 {
    let size_pt = bullet_font_size_pt(props, text_font_size_pt);
    let (bullet_text, face) = bullet_as_drawn(bullet_text, props, first_run, size_pt, measurer);
    let family = face.or_else(|| first_run.and_then(|run| run.font_family.as_deref()));
    // A `buFont` names the bullet's face in both slots, as the bullet is
    // drawn ([`crate::drawn`]'s `bullet_glyphs`).
    let family_ea = face.or_else(|| first_run.and_then(|run| run.font_family_ea.as_deref()));
    measurer.measure_text_width_with_chain(
        &bullet_text,
        size_pt,
        bullet_style(props, first_run),
        family,
        family_ea,
        chain,
    )
}

/// What a bullet of `props` draws: its text and the face its `buFont` names for it, or the text a
/// symbol face's characters stand for and no face, so the first run's faces draw it.
///
/// A number is drawn in the first run's faces whatever `buFont` names: PowerPoint 16.114 for Mac
/// drew `1.` beside a Calibri run in Calibri under a `buFont` of Arial, of Wingdings and of a theme
/// slot (`testing/powerpoint-probes/bullet-look`).
///
/// A symbol face (Wingdings, Symbol and the like, [`symbol_equivalents`]) draws pictures at
/// Latin codes: where no face answers for it, its letters are not drawn but the Unicode
/// characters they stand for, each the first of its equivalents the first run's faces hold
/// (Wingdings `u` is drawn as 「◆」, not as the letter). A character none of whose equivalents
/// those faces hold keeps its letter, never a missing glyph's box. A face that answers, and any
/// other face, keeps the text as written.
#[must_use]
pub fn bullet_as_drawn<'a>(
    text: &'a str,
    props: &'a ParagraphProperties,
    first_run: Option<&RunProperties>,
    size_pt: f64,
    measurer: &dyn TextMeasurer,
) -> (Cow<'a, str>, Option<&'a str>) {
    let face = props.bullet_font.as_deref().filter(|_| !is_number(props));
    let Some(symbol) = face.filter(|f| is_symbol_face(f)) else {
        return (Cow::Borrowed(text), face);
    };
    if measurer.measures_by_ratio() {
        return (Cow::Borrowed(text), face);
    }
    let style = bullet_style(props, first_run);
    let drawn_in = |text: &str, family: Option<String>, family_ea: Option<String>| {
        let props = RunProperties {
            font_family: family,
            font_family_ea: family_ea,
            bold: Some(style.bold),
            italic: Some(style.italic),
            ..RunProperties::default()
        };
        measurer.measure_run_glyphs(text, size_pt, style, &props, None)
    };
    // The face answers when it draws every character itself: a chain that falls back draws the
    // letters in another face.
    let own = drawn_in(text, Some(symbol.to_owned()), Some(symbol.to_owned()));
    let answered = !own.glyphs.is_empty()
        && own.glyphs.iter().all(|g| {
            g.as_ref().is_some_and(|g| {
                g.face
                    .family_name()
                    .is_some_and(|family| family.eq_ignore_ascii_case(symbol))
            })
        });
    if answered {
        return (Cow::Borrowed(text), face);
    }
    let run_family = first_run.and_then(|run| run.font_family.clone());
    let run_family_ea = first_run.and_then(|run| run.font_family_ea.clone());
    let mapped = text
        .chars()
        .map(|c| {
            let equivalents = symbol_equivalents(symbol, c).unwrap_or(&[]);
            equivalents
                .iter()
                .copied()
                .find(|e| {
                    let held = drawn_in(
                        e.encode_utf8(&mut [0; 4]),
                        run_family.clone(),
                        run_family_ea.clone(),
                    );
                    !held.glyphs.is_empty() && held.glyphs.iter().all(Option::is_some)
                })
                .unwrap_or(c)
        })
        .collect();
    (Cow::Owned(mapped), None)
}

/// The size the first line's text of `para` is drawn at, in points.
fn first_run_size_pt(para: &Paragraph, default_font_size: f64, font_scale: f64) -> f64 {
    first_text_run(para)
        .and_then(|run| run.properties.line_size().map(Pt::raw))
        .unwrap_or(default_font_size)
        * font_scale
}

/// The width of a paragraph's bullet: its glyphs measured, or the square
/// a picture bullet draws in, or zero without a bullet.
#[must_use]
pub fn bullet_extent_px(
    para: &Paragraph,
    bullet_text: Option<&str>,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain: Option<&str>,
) -> f64 {
    let first_run = first_text_run(para).map(|run| &run.properties);
    let run_size_pt = first_run_size_pt(para, default_font_size, font_scale);
    match (
        bullet_text,
        picture_bullet_size_px(&para.properties, run_size_pt),
    ) {
        (_, Some(side)) => side,
        (Some(text), None) => bullet_width_px(
            text,
            &para.properties,
            first_run,
            run_size_pt,
            measurer,
            chain,
        ),
        (None, None) => 0.0,
    }
}

/// Whether a paragraph's lines start at the edge its bullet hangs from:
/// left-aligned for a left-to-right paragraph, right-aligned for a
/// right-to-left one, and either where it names no alignment or one that
/// spreads its lines ([`ParagraphAlignment::spreads`]).
#[must_use]
pub fn start_aligned(props: &ParagraphProperties) -> bool {
    match props.alignment {
        None
        | Some(
            ParagraphAlignment::Just
            | ParagraphAlignment::JustLow
            | ParagraphAlignment::Dist
            | ParagraphAlignment::ThaiDist,
        ) => true,
        Some(ParagraphAlignment::L) => !props.rtl,
        Some(ParagraphAlignment::R) => props.rtl,
        Some(ParagraphAlignment::Ctr) => false,
    }
}

/// Where the first line of a bulleted paragraph starts its text, in the
/// paragraph's own direction: coordinates grow away from the edge the
/// bullet hangs from, so a right-to-left paragraph hands in its
/// positions mirrored (negated) and reads the answer back the same way.
///
/// `text_start_x` is where the text starts when the bullet fits its
/// hanging indent and `bullet_end_x` where the bullet's drawing ends. The
/// answer is `text_start_x` when the bullet ends before it, otherwise the
/// bullet's end, where the text follows it directly. PowerPoint 16.114
/// pushes the text of a centred and of an end-aligned paragraph the same
/// way: the line of a centred one is centred behind the bullet, and the
/// bullet and the first word of any alignment must fit the column together
/// (`testing/powerpoint-probes/bullet-align`).
#[must_use]
pub fn first_line_text_x(text_start_x: f64, bullet_end_x: f64) -> f64 {
    // A hair of tolerance: a measured width that lands on the margin to
    // within rounding has not overrun it.
    if bullet_end_x <= text_start_x + 0.01 {
        return text_start_x;
    }
    bullet_end_x
}

mod column;
mod numbering;

pub use numbering::format_auto_num;

#[cfg(test)]
mod tests;

pub use column::*;
