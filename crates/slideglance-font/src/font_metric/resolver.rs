//! The resolver that picks the closest catalogue face as a substitute.

use super::*;

/// Resolver over the static catalogue that picks the best visual substitute for a target
/// typeface. Construct via [`MetricResolver::new`].
#[derive(Default)]
pub struct MetricResolver {
    candidates: Vec<(String, FontMetricVector)>,
}

impl MetricResolver {
    /// Build a resolver backed by the static catalogue alone - every
    /// entry in [`known_metric_fonts`] becomes a candidate. Determinism
    /// preserved: same input → same best match on every machine.
    #[must_use]
    pub fn new() -> Self {
        let mut candidates: Vec<(String, FontMetricVector)> = known_metric_fonts()
            .map(|(name, vec)| (name.to_string(), *vec))
            .collect();
        // Sort so the iteration order in `find_best_metric_match` is
        // stable across builds (HashMap<&str, _>'s order would not be).
        candidates.sort_by(|(a, _), (b, _)| a.cmp(b));
        Self { candidates }
    }

    /// Return the family name whose metrics are closest to `target`.
    /// Returns `None` only when the resolver has no candidates (e.g.
    /// constructed from an empty list).
    #[must_use]
    pub fn best_match(&self, target: &FontMetricVector) -> Option<&str> {
        find_best_metric_match(target, self.candidates.iter().map(|(n, v)| (n.as_str(), v)))
    }

    /// Convenience: take a target *family name* (string), look it up
    /// in the catalogue to get its metric vector, then ask for the best
    /// substitute among the faces cut for the same script. Returns
    /// `None` when the family is not catalogued.
    ///
    /// A candidate the catalogue does not name - a face the host scan
    /// found - is kept. The catalogue can say a face is cut for another
    /// script; a scanned face says nothing, and this does not invent an
    /// answer for it.
    #[must_use]
    pub fn best_substitute_for(&self, family: &str) -> Option<&str> {
        let target = metric_for_family(family)?;
        let script = script_of_family(family);
        find_best_metric_match(
            &target,
            self.candidates
                .iter()
                .filter(|(name, _)| !name.eq_ignore_ascii_case(family.trim()))
                .filter(|(name, _)| match script_of_family(name) {
                    Some(candidate) => Some(candidate) == script,
                    None => true,
                })
                .map(|(n, v)| (n.as_str(), v)),
        )
    }
}

/// The family a host face is catalogued under: its first `name` record
/// with the family id that decodes, on either platform, so a face
/// named through Macintosh records alone is catalogued too.
#[must_use]
pub fn family_of(face: &ttf_parser::Face<'_>) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
        .find_map(|n| crate::name_table::name_record_text(&n))
}
