//! The sheets of paper an app composes pages for, and the one usual where a person is. The system's
//! own print window offers the printer's further sheets and scales the pages to the one chosen there.

/// A sheet of paper by its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PaperSize {
    A3,
    #[default]
    A4,
    A5,
    /// ISO B5.
    B5,
    /// JIS B5, which is not the ISO one.
    JisB5,
    /// US Letter.
    Letter,
    /// US Legal.
    Legal,
    /// US Tabloid.
    Tabloid,
}

impl PaperSize {
    /// Every sheet, in the order a list names them.
    pub const ALL: [PaperSize; 8] = [
        PaperSize::A3,
        PaperSize::A4,
        PaperSize::A5,
        PaperSize::B5,
        PaperSize::JisB5,
        PaperSize::Letter,
        PaperSize::Legal,
        PaperSize::Tabloid,
    ];

    /// The sheet's name in an app's data.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            PaperSize::A3 => "a3",
            PaperSize::A4 => "a4",
            PaperSize::A5 => "a5",
            PaperSize::B5 => "b5",
            PaperSize::JisB5 => "jis-b5",
            PaperSize::Letter => "letter",
            PaperSize::Legal => "legal",
            PaperSize::Tabloid => "tabloid",
        }
    }

    /// The sheet `id` names ([`PaperSize::id`]).
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.id() == id)
    }

    /// The width and the height of the sheet standing upright, in points.
    #[must_use]
    pub fn points(self) -> (f64, f64) {
        /// Points in a millimetre.
        const MM: f64 = 72.0 / 25.4;
        match self {
            PaperSize::A3 => (297.0 * MM, 420.0 * MM),
            PaperSize::A4 => (210.0 * MM, 297.0 * MM),
            PaperSize::A5 => (148.0 * MM, 210.0 * MM),
            PaperSize::B5 => (176.0 * MM, 250.0 * MM),
            PaperSize::JisB5 => (182.0 * MM, 257.0 * MM),
            PaperSize::Letter => (612.0, 792.0),
            PaperSize::Legal => (612.0, 1008.0),
            PaperSize::Tabloid => (792.0, 1224.0),
        }
    }

    /// The sheet usual where a person whose system languages are `languages` is: Letter in the
    /// regions CLDR names it for, A4 everywhere else. The first language that names a region
    /// decides.
    #[must_use]
    pub fn usual<'a>(languages: impl IntoIterator<Item = &'a str>) -> Self {
        let region = languages.into_iter().find_map(region_of);
        match region {
            Some(region)
                if LETTER_REGIONS
                    .iter()
                    .any(|r| region.eq_ignore_ascii_case(r)) =>
            {
                PaperSize::Letter
            }
            _ => PaperSize::A4,
        }
    }
}

/// The regions whose usual paper is US Letter (CLDR `paperSize`, supplemental measurement data).
const LETTER_REGIONS: [&str; 14] = [
    "BZ", "CA", "CL", "CO", "CR", "GT", "MX", "NI", "PA", "PH", "PR", "SV", "US", "VE",
];

/// The region of a language tag (`en-US`, `zh-Hans-CN`, `es-419`): the first subtag after the
/// language of two letters or three digits.
fn region_of(tag: &str) -> Option<&str> {
    tag.split(['-', '_']).skip(1).find(|part| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
            || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_paper_follows_the_first_language_that_names_a_region() {
        let usual = |tags: &[&str]| PaperSize::usual(tags.iter().copied());
        assert_eq!(usual(&["ko-KR", "en-US"]), PaperSize::A4);
        assert_eq!(usual(&["en-US", "ko-KR"]), PaperSize::Letter);
        assert_eq!(usual(&["en", "fr-CA"]), PaperSize::Letter);
        assert_eq!(usual(&["es-419", "en-US"]), PaperSize::A4);
        assert_eq!(usual(&["zh-Hans-CN"]), PaperSize::A4);
        assert_eq!(usual(&["en_GB"]), PaperSize::A4);
        assert_eq!(usual(&[]), PaperSize::A4);
    }

    #[test]
    fn a_sheet_is_found_again_by_its_name_and_stands_upright() {
        for size in PaperSize::ALL {
            assert_eq!(PaperSize::from_id(size.id()), Some(size));
            let (width, height) = size.points();
            assert!(width < height, "{size:?}");
        }
        assert_eq!(PaperSize::from_id("a0"), None);
    }
}
