//! Every namespace prefix the Open XML SDK's namespace table names, with its URI, and the
//! namespace of each supplementary description in testing/schemas/ms-pptx.
//! Transcribed from testing/schemas/open-xml-sdk/namespaces.json, every entry but the one with
//! an empty prefix, and from each supplementary description's `Prefix` and `TargetNamespace`,
//! sorted by prefix. No tool writes it (select_namespaces.py writes only selection.json): when
//! the SDK commit in testing/schemas/README.md moves or a description is added, the two halves
//! are edited to match.

mod first_half;
mod second_half;

/// `(prefix, uri)` pairs, sorted by prefix.
pub const NAMESPACES: &[(&str, &str)] = &JOINED;

/// The two halves of the table, one after the other.
const JOINED: [(&str, &str); first_half::PAIRS.len() + second_half::PAIRS.len()] =
    join(first_half::PAIRS, second_half::PAIRS);

const fn join<const N: usize>(
    first: &[(&'static str, &'static str)],
    second: &[(&'static str, &'static str)],
) -> [(&'static str, &'static str); N] {
    let mut joined = [("", ""); N];
    let mut i = 0;
    while i < first.len() {
        joined[i] = first[i];
        i += 1;
    }
    let mut j = 0;
    while j < second.len() {
        joined[first.len() + j] = second[j];
        j += 1;
    }
    joined
}
