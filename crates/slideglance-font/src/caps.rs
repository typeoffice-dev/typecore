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
//! uppercase form at a reduced size, so the run is split at every place
//! the two alternate. The reduction is a single, stated ratio, the
//! x-height to cap-height of DejaVu Sans, rather than the
//! actually-resolved face's own metric. Reading the resolved face here
//! would mean rebuilding the same candidate list and resolver call the
//! drawing code further down the pipeline already makes for the same
//! run, and running that resolution twice is the class of defect
//! "pairing means one lookup, not two lookups configured alike" names.
//! A fixed ratio keeps the measured size and the drawn size in agreement
//! by construction, because both come from the one `font_size` this
//! pass writes onto the sub-run; the known cost is that a small-caps
//! run drawn in a face far from DejaVu's proportions is not sized as
//! precisely as PowerPoint's own choice of face would size it.

use crate::text_model::{Paragraph, TextBody, TextCaps, TextRun};

use crate::line_metrics::default_font_size_of;

/// The reference face every `small` run is scaled against, chosen
/// because it is the one face this crate can always resolve.
const SMALL_CAPS_REFERENCE_FACE: &str = "DejaVu Sans";

/// The x-height to cap-height ratio of [`SMALL_CAPS_REFERENCE_FACE`],
/// read from the crate's own measured metric table rather than
/// transcribed, so a later correction to that table reaches here too.
fn small_caps_scale() -> f64 {
    let metric = crate::font_metric::metric_for_family(SMALL_CAPS_REFERENCE_FACE)
        .expect("DejaVu Sans is a permanent row of the static metric table");
    f64::from(metric.x_height_ratio) / f64::from(metric.cap_height_ratio)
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
    let default_font_size = default_font_size_of(paragraphs);
    paragraphs
        .iter_mut()
        .map(|paragraph| resolve_paragraph_caps(paragraph, default_font_size))
        .collect()
}

fn resolve_paragraph_caps(paragraph: &mut Paragraph, default_font_size: f64) -> Vec<usize> {
    let mut resolved = Vec::with_capacity(paragraph.runs.len());
    let mut origins = Vec::with_capacity(paragraph.runs.len());
    for (index, run) in paragraph.runs.drain(..).enumerate() {
        match run.properties.caps {
            Some(TextCaps::All) => resolved.push(all_caps_run(run)),
            Some(TextCaps::Small) => {
                small_caps_runs(&run, default_font_size, &mut resolved);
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
/// than the rest. A run with no lowercase letter at all comes back
/// unsplit, `caps` cleared and nothing else touched.
fn small_caps_runs(run: &TextRun, default_font_size: f64, out: &mut Vec<TextRun>) {
    let effective_size = run.properties.font_size.map_or(default_font_size, |s| s.0);
    let small_size = effective_size * small_caps_scale();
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
            properties.font_size = Some(slideglance_units::Pt(small_size));
            std::mem::take(current)
                .chars()
                .flat_map(char::to_uppercase)
                .collect()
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
    use slideglance_units::Pt;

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
        let shrunk = small_caps_scale() * 20.0;
        assert_eq!(runs[1].properties.font_size, Some(Pt(shrunk)));
        assert_eq!(runs[3].properties.font_size, Some(Pt(shrunk)));
        assert!(
            shrunk < 20.0,
            "the small-caps letters are smaller than the caps beside them"
        );
        for r in runs {
            assert_eq!(r.properties.caps, None, "the rule is already spent");
        }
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
    fn a_run_with_no_stated_size_scales_off_the_bodys_default() {
        // No run in the body names a size, so `default_font_size_of`
        // falls back to `crate::line_metrics::DEFAULT_FONT_SIZE`, and the
        // shrunk letters scale off that.
        let body = body_of(vec![run("small", Some(TextCaps::Small), None)]);
        let out = resolve_caps(body);
        let shrunk = out.paragraphs[0].runs[0].properties.font_size;
        assert_eq!(
            shrunk,
            Some(Pt(
                crate::line_metrics::DEFAULT_FONT_SIZE * small_caps_scale()
            ))
        );
    }
}
