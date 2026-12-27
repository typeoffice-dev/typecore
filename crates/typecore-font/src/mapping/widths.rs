//! How wide a replacement face sets text beside the family it stands in for: whether lines break
//! where the named family breaks them.

/// The faces of the app set made to the advance widths of a widely used family, each with the
/// families of those widths, the one a screen names first.
const CLONES: &[(&str, &[&str])] = &[
    ("Carlito", &["Calibri"]),
    ("Liberation Sans", &["Arial", "Helvetica", "Arimo"]),
    ("Liberation Serif", &["Times New Roman", "Times", "Tinos"]),
    ("Liberation Mono", &["Courier New", "Courier", "Cousine"]),
    ("Caladea", &["Cambria"]),
    ("Selawik", &["Segoe UI"]),
];

/// The families a clone is drawn for to keep their cells fixed, whose own widths no clone has:
/// the clone's widths are neither theirs nor those of a family that replaces them.
const FIXED_WIDTH_ONLY: &[&str] = &["Consolas"];

/// How the advance widths of a replacement compare with those of the family it replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplacementWidths {
    /// The family's own: lines break where they do in it.
    Same,
    /// Those of this other family, which stands in for the one named.
    Of(&'static str),
    /// Of no family a clone was made to: lines may break elsewhere.
    Differ,
}

impl ReplacementWidths {
    /// The widths of the app face `used`, drawn in place of `requested`.
    #[must_use]
    pub fn of(requested: &str, used: &str) -> Self {
        let Some((_, families)) = CLONES.iter().find(|(face, _)| *face == used) else {
            return Self::Differ;
        };
        let named = |list: &[&str]| list.iter().any(|f| f.eq_ignore_ascii_case(requested));
        match families.first() {
            _ if named(families) => Self::Same,
            _ if named(FIXED_WIDTH_ONLY) => Self::Differ,
            Some(first) => Self::Of(first),
            None => Self::Differ,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::{get_mapped_font, shared_font_mapping};

    #[test]
    fn every_family_of_a_clones_widths_is_replaced_by_that_clone() {
        for (face, families) in CLONES {
            for family in *families {
                assert_eq!(
                    get_mapped_font(family, shared_font_mapping()).as_deref(),
                    Some(*face),
                    "{family}"
                );
                assert_eq!(
                    ReplacementWidths::of(family, face),
                    ReplacementWidths::Same,
                    "{family}"
                );
            }
        }
    }

    #[test]
    fn a_family_without_a_clone_takes_the_widths_of_the_family_that_stands_in_for_it() {
        assert_eq!(
            ReplacementWidths::of("Aptos", "Liberation Sans"),
            ReplacementWidths::Of("Arial")
        );
        assert_eq!(
            ReplacementWidths::of("Calibri Light", "Carlito"),
            ReplacementWidths::Of("Calibri")
        );
        assert_eq!(
            ReplacementWidths::of("Consolas", "Liberation Mono"),
            ReplacementWidths::Differ
        );
        assert_eq!(
            ReplacementWidths::of("Malgun Gothic", "Noto Sans KR"),
            ReplacementWidths::Differ
        );
    }
}
