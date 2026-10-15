//! The catalogue of known faces and the lookups over it.

use super::*;

/// Static catalogue of well-known typefaces the resolver consults
/// before reaching for the optional system font scan.
///
/// Each row has been hand-curated against the upstream font's OS/2
/// table. When you add a new entry: extract the metric ratios with
/// `ttf-parser` from the official binary and add the family name in
/// the spelling PowerPoint uses (Latin name, no locale fullwidth).
const KNOWN_METRIC_FONTS: &[&[StaticMetric]] = &[
    microsoft_latin::ROWS,
    microsoft_cjk::ROWS,
    apple_noto_cjk::ROWS,
    oss_latin::ROWS,
    google_fonts::ROWS,
];

/// Every row of the catalogue, section by section in the order the table lists them.
pub(super) fn known_rows() -> impl Iterator<Item = &'static StaticMetric> {
    KNOWN_METRIC_FONTS.iter().flat_map(|section| section.iter())
}

/// Look up the canonical metric vector for `family` (case-insensitive
/// equality on the Latin spelling). Returns `None` when the family
/// isn't in the static catalogue.
#[must_use]
pub fn metric_for_family(family: &str) -> Option<FontMetricVector> {
    let needle = family.trim().to_ascii_lowercase();
    known_rows()
        .find(|s| s.family.eq_ignore_ascii_case(&needle))
        .map(|s| s.vector)
}

/// The script the catalogue says `family` is cut for, or `None` for a
/// family it does not hold.
#[must_use]
pub fn script_of_family(family: &str) -> Option<FaceScript> {
    row_of(family).map(|s| s.script)
}

/// The shape the catalogue says `family`'s letters take, or `None` for
/// a family it does not hold.
#[must_use]
pub fn letterform_of_family(family: &str) -> Option<Letterform> {
    row_of(family).map(|s| s.form)
}

/// The catalogue's row for `family`, matched on the Latin spelling
/// without regard to case.
fn row_of(family: &str) -> Option<&'static StaticMetric> {
    let needle = family.trim().to_ascii_lowercase();
    known_rows().find(|s| s.family.eq_ignore_ascii_case(&needle))
}

/// Every catalogue face that could stand in for `family`: the ones cut
/// for the same script whose letters take the same shape, `family`
/// itself excluded.
///
/// This is the pool a visual substitute is chosen from, and the two
/// filters are the whole point of it. [`metric_distance`] compares
/// proportions, and proportions cannot tell a Latin text face from the
/// Latin in a face cut for Hangul, nor a serif from a sans. The pool
/// answers both questions before the distance is asked, so no weight
/// can put a wrong answer back.
///
/// A family the catalogue does not hold has no pool: nothing is known
/// about what it sets or how its letters are shaped, and a substitute
/// chosen for it would be chosen on proportions alone.
pub fn metric_siblings_of(
    family: &str,
) -> impl Iterator<Item = (&'static str, &'static FontMetricVector)> + '_ {
    let row = row_of(family);
    known_rows()
        .filter(move |s| row.is_some_and(|row| row.script == s.script && row.form == s.form))
        .filter(move |s| !s.family.eq_ignore_ascii_case(family.trim()))
        .map(|s| (s.family, &s.vector))
}

/// Iterate `(family_name, &FontMetricVector)` over every entry in the
/// static catalogue. Useful for `find_best_metric_match` candidate
/// pools and for test coverage.
pub fn known_metric_fonts() -> impl Iterator<Item = (&'static str, &'static FontMetricVector)> {
    known_rows().map(|s| (s.family, &s.vector))
}

/// Pick the entry from `candidates` whose metric vector is closest to
/// `target`. Returns `None` when `candidates` is empty.
///
/// The order of equally-good candidates depends on iteration order - /// callers should pre-sort if a deterministic tie-break is needed.
pub fn find_best_metric_match<'a, I>(target: &FontMetricVector, candidates: I) -> Option<&'a str>
where
    I: IntoIterator<Item = (&'a str, &'a FontMetricVector)>,
{
    let mut best: Option<(&'a str, f32)> = None;
    for (name, vector) in candidates {
        let dist = metric_distance(target, vector);
        match best {
            Some((_, current)) if dist >= current => {}
            _ => best = Some((name, dist)),
        }
    }
    best.map(|(name, _)| name)
}
