//! `<a:rPr @cap>` resolution: turning a stated casing rule into the
//! literal text and size the rest of the pipeline already knows how to
//! lay out and draw.
//!
//! `TextCaps` states a drawing rule and never a change to the stored
//! characters (see the doc comment on the model type), so this pass is
//! where the rule becomes characters. Every consumer downstream of it -
//! measurement, wrapping, autofit and both drawing modes - sees an
//! ordinary run with ordinary text and an ordinary size, and needs no
//! idea `@cap` exists. Shared between text mode and path mode so the
//! two draw the same letters at the same sizes, run once before either
//! mode's own body-transform chain.
//!
//! `all` case-folds every letter to its uppercase form in place, at the
//! run's own size: ECMA-376 draws every character as a capital and
//! changes nothing else.
//!
//! `small` is the one that needs a size. A letter that was already
//! uppercase draws unchanged; a letter that was lowercase draws as its
//! uppercase form at [`SMALL_CAPS_SHARE`] of the size, so the run is split
//! at every place the two alternate. Its line stays as high as the run's
//! own size makes it ([`RunProperties::capital_size`]). A raised or lowered
//! run is not split: its letters are capitals of the one size its script
//! has. Measured in PowerPoint 16.114 for Mac
//! (`testing/powerpoint-probes/small-capitals`).
//!
//! [`RunProperties::capital_size`]: crate::text_model::RunProperties::capital_size

use typecore_units::{HundredthPt, Pt};

use crate::line_metrics::DEFAULT_FONT_SIZE;
use crate::text_model::{Paragraph, TextBody, TextCaps, TextRun};

/// How large a small capital is drawn and how far its run's tracking moves the letter behind it,
/// as a share of the run's own.
const SMALL_CAPS_SHARE: f64 = 0.8;

/// The tracking of a small capital whose run states `tracking`.
fn small_tracking(tracking: HundredthPt) -> HundredthPt {
    // A tracking is a few thousand hundredths of a point at most.
    #[expect(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let share = (tracking.raw() as f64 * SMALL_CAPS_SHARE).round() as i64;
    HundredthPt::new(share)
}

/// The letter a lowercase `ch` is drawn as in small capitals: its capital
/// where that is one letter, the first letter of a Latin ligature's, and
/// `ch` itself where the capital is written with several (`\u{df}`).
#[must_use]
pub fn small_capital(ch: char) -> char {
    let mut capital = ch.to_uppercase();
    match (capital.next(), capital.next()) {
        (Some(one), None) => one,
        (Some(first), Some(_)) if ('\u{fb00}'..='\u{fb06}').contains(&ch) => first,
        _ => ch,
    }
}

/// Resolve every run's `@cap` into literal text and size, leaving a run
/// that states none (`None`, the model's rest state) or `TextCaps::None`
/// (the file's own refusal to inherit one) untouched.
#[must_use]
pub fn resolve_caps(mut body: TextBody) -> TextBody {
    resolve_caps_in(&mut body.paragraphs);
    body
}

/// [`resolve_caps`] over paragraphs alone: what a layout measuring the
/// paragraphs a frame will hold resolves before it measures them, so a
/// box is sized for the capitals that are drawn in it.
pub fn resolve_caps_in(paragraphs: &mut [Paragraph]) {
    resolve_caps_in_tracked(paragraphs);
}

/// [`resolve_caps_in`], answering for every paragraph the index of the run
/// each resolved run came from: a `small` run splits into several, so a
/// reader holding something per stated run (its paint) finds it through
/// this. A paragraph no run of which states a casing maps every run to
/// itself.
pub fn resolve_caps_in_tracked(paragraphs: &mut [Paragraph]) -> Vec<Vec<usize>> {
    let has_caps = paragraphs
        .iter()
        .any(|p| p.runs.iter().any(|r| r.properties.caps.is_some()));
    if !has_caps {
        return paragraphs
            .iter()
            .map(|p| (0..p.runs.len()).collect())
            .collect();
    }
    paragraphs.iter_mut().map(resolve_paragraph_caps).collect()
}

fn resolve_paragraph_caps(paragraph: &mut Paragraph) -> Vec<usize> {
    let mut resolved = Vec::with_capacity(paragraph.runs.len());
    let mut origins = Vec::with_capacity(paragraph.runs.len());
    for (index, run) in paragraph.runs.drain(..).enumerate() {
        match run.properties.caps {
            Some(TextCaps::All) => resolved.push(all_caps_run(run)),
            Some(TextCaps::Small) => {
                small_caps_runs(&run, &mut resolved);
            }
            Some(TextCaps::None) | None => resolved.push(run),
        }
        origins.resize(resolved.len(), index);
    }
    paragraph.runs = resolved;
    origins
}

/// `cap="all"`: every letter drawn as a capital, at the run's own size.
fn all_caps_run(mut run: TextRun) -> TextRun {
    run.text = run.text.chars().flat_map(char::to_uppercase).collect();
    run.properties.caps = None;
    run
}

/// `cap="small"`: split the run at every place a lowercase letter meets
/// a character that is not one, so the lowercase stretches draw smaller
/// than the rest. A run with no lowercase letter at all, and a raised or
/// lowered one, comes back unsplit at its own size.
fn small_caps_runs(run: &TextRun, out: &mut Vec<TextRun>) {
    let effective_size = run.properties.font_size.map_or(DEFAULT_FONT_SIZE, |s| s.0);
    if run.properties.baseline != 0.0 {
        let mut raised = run.clone();
        raised.text = run.text.chars().map(small_capital).collect();
        raised.properties.caps = None;
        out.push(raised);
        return;
    }
    let mut current = String::new();
    let mut current_is_lower = false;
    let mut first = true;
    let flush = |current: &mut String, is_lower: bool, out: &mut Vec<TextRun>| {
        if current.is_empty() {
            return;
        }
        let mut properties = run.properties.clone();
        properties.caps = None;
        let text = if is_lower {
            properties.font_size = Some(Pt::new(effective_size * SMALL_CAPS_SHARE));
            properties.capital_size = Some(Pt::new(effective_size));
            properties.char_spacing = properties.char_spacing.map(small_tracking);
            std::mem::take(current).chars().map(small_capital).collect()
        } else {
            std::mem::take(current)
        };
        out.push(TextRun {
            text,
            properties,
            field_type: run.field_type.clone(),
        });
    };
    for ch in run.text.chars() {
        let is_lower = ch.is_lowercase();
        if !first && is_lower != current_is_lower {
            flush(&mut current, current_is_lower, out);
        }
        current.push(ch);
        current_is_lower = is_lower;
        first = false;
    }
    flush(&mut current, current_is_lower, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_model::{ParagraphProperties, RunProperties};

    fn run(text: &str, caps: Option<TextCaps>, font_size: Option<Pt>) -> TextRun {
        TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                caps,
                font_size,
                ..RunProperties::default()
            },
            field_type: None,
        }
    }

    fn body_of(runs: Vec<TextRun>) -> TextBody {
        TextBody {
            paragraphs: vec![Paragraph {
                runs,
                properties: ParagraphProperties::default(),
                end_para_run_properties: None,
            }],
            body_properties: crate::text_model::BodyProperties::default(),
        }
    }

    #[test]
    fn a_run_stating_no_casing_is_untouched() {
        let body = body_of(vec![run("Quiet Text", None, Some(Pt(18.0)))]);
        let out = resolve_caps(body);
        assert_eq!(out.paragraphs[0].runs.len(), 1);
        assert_eq!(out.paragraphs[0].runs[0].text, "Quiet Text");
        assert_eq!(
            out.paragraphs[0].runs[0].properties.font_size,
            Some(Pt(18.0))
        );
    }

    /// A small-caps run splits in three, and the runs around it keep their
    /// own indices, so a paint held per stated run is found for each.
    #[test]
    fn each_resolved_run_names_the_run_it_came_from() {
        let mut body = body_of(vec![
            run("A", None, None),
            run("PowerPoint", Some(TextCaps::Small), Some(Pt(20.0))),
            run("z", Some(TextCaps::All), None),
        ]);
        let origins = resolve_caps_in_tracked(&mut body.paragraphs);
        assert_eq!(origins, vec![vec![0, 1, 1, 1, 1, 2]]);
        assert_eq!(body.paragraphs[0].runs.len(), 6);
        let mut plain = body_of(vec![run("a", None, None), run("b", None, None)]);
        assert_eq!(
            resolve_caps_in_tracked(&mut plain.paragraphs),
            vec![vec![0, 1]]
        );
    }

    #[test]
    fn all_caps_uppercases_the_whole_run_at_its_own_size() {
        let body = body_of(vec![run("Loud Text", Some(TextCaps::All), Some(Pt(18.0)))]);
        let out = resolve_caps(body);
        assert_eq!(out.paragraphs[0].runs.len(), 1);
        let r = &out.paragraphs[0].runs[0];
        assert_eq!(r.text, "LOUD TEXT");
        assert_eq!(r.properties.font_size, Some(Pt(18.0)));
        assert_eq!(r.properties.caps, None);
    }

    #[test]
    fn small_caps_shrinks_only_the_letters_that_were_lowercase() {
        let body = body_of(vec![run(
            "PowerPoint",
            Some(TextCaps::Small),
            Some(Pt(20.0)),
        )]);
        let out = resolve_caps(body);
        let runs = &out.paragraphs[0].runs;
        // "P" (cap, full size) "ower" (was lower, shrunk) "P" (cap, full
        // size) "oint" (was lower, shrunk).
        let texts: Vec<&str> = runs.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, vec!["P", "OWER", "P", "OINT"]);
        assert_eq!(runs[0].properties.font_size, Some(Pt(20.0)));
        assert_eq!(runs[2].properties.font_size, Some(Pt(20.0)));
        assert_eq!(runs[1].properties.font_size, Some(Pt(16.0)));
        assert_eq!(runs[3].properties.font_size, Some(Pt(16.0)));
        for r in runs {
            assert_eq!(r.properties.caps, None, "the rule is already spent");
            assert_eq!(r.properties.line_size(), Some(Pt(20.0)));
        }
    }

    /// Measured in PowerPoint 16.114 for Mac
    /// (`testing/powerpoint-probes/small-capitals`).
    #[test]
    fn a_small_capital_is_one_letter() {
        let drawn = |text: &str| {
            let run = run(text, Some(TextCaps::Small), Some(Pt(20.0)));
            let body = resolve_caps(body_of(vec![run]));
            body.paragraphs[0].runs[0].text.clone()
        };
        assert_eq!(drawn("\u{e9}\u{3b1}\u{434}"), "\u{c9}\u{391}\u{414}");
        assert_eq!(drawn("\u{df}"), "\u{df}");
        assert_eq!(drawn("\u{fb01}"), "F");
        assert_eq!(drawn("\u{131}"), "I");
    }

    /// Measured in PowerPoint 16.114 for Mac
    /// (`testing/powerpoint-probes/small-capitals`): `Ab cd Ef` at 20 pt
    /// under `spc="200"` starts its letters 2 pt behind a capital and a
    /// space and 1.6 pt behind a small capital.
    #[test]
    fn small_capitals_are_tracked_by_the_share_they_are_drawn_at() {
        let mut tracked = run("Ab", Some(TextCaps::Small), Some(Pt(20.0)));
        tracked.properties.char_spacing = Some(HundredthPt::new(200));
        let out = resolve_caps(body_of(vec![tracked]));
        let spacing: Vec<_> = out.paragraphs[0]
            .runs
            .iter()
            .map(|r| r.properties.char_spacing)
            .collect();
        assert_eq!(
            spacing,
            [Some(HundredthPt::new(200)), Some(HundredthPt::new(160))]
        );
    }

    /// Measured in PowerPoint 16.114 for Mac
    /// (`testing/powerpoint-probes/small-capitals`): the letters of a run
    /// raised by 30 % all stand at the size of its script.
    #[test]
    fn a_raised_small_caps_run_keeps_one_size() {
        let mut raised = run("Ab cd", Some(TextCaps::Small), Some(Pt(12.0)));
        raised.properties.baseline = 30.0;
        let out = resolve_caps(body_of(vec![raised]));
        let runs = &out.paragraphs[0].runs;
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "AB CD");
        assert_eq!(runs[0].properties.font_size, Some(Pt(12.0)));
        assert_eq!(runs[0].properties.caps, None);
    }

    #[test]
    fn a_small_caps_run_with_no_lowercase_letter_is_not_split() {
        let body = body_of(vec![run("USA 2026", Some(TextCaps::Small), Some(Pt(14.0)))]);
        let out = resolve_caps(body);
        let runs = &out.paragraphs[0].runs;
        assert_eq!(runs.len(), 1, "nothing to shrink, so nothing to split");
        assert_eq!(runs[0].text, "USA 2026");
        assert_eq!(runs[0].properties.font_size, Some(Pt(14.0)));
    }

    #[test]
    fn a_run_stating_the_refusal_draws_unchanged() {
        let body = body_of(vec![run(
            "plain text",
            Some(TextCaps::None),
            Some(Pt(12.0)),
        )]);
        let out = resolve_caps(body);
        assert_eq!(out.paragraphs[0].runs.len(), 1);
        assert_eq!(out.paragraphs[0].runs[0].text, "plain text");
    }

    #[test]
    fn a_run_with_no_stated_size_scales_off_the_default() {
        let large = run("LARGE", None, Some(Pt(40.0)));
        let body = body_of(vec![large, run("small", Some(TextCaps::Small), None)]);
        let out = resolve_caps(body);
        let shrunk = out.paragraphs[0].runs[1].properties.font_size;
        assert_eq!(shrunk, Some(Pt(DEFAULT_FONT_SIZE * SMALL_CAPS_SHARE)));
    }
}
