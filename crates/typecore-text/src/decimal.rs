//! Which characters a decimal tab stop aligns on, by the language of the
//! text.
//!
//! `PowerPoint` treats both `.` and `,` as a decimal separator except the
//! one the language groups thousands with: `1,5` in `en-US` has no
//! separator and ends at the stop, while `1,5` in `de-DE` puts its comma
//! on it, and `1.5` in `de-DE` ends at the stop. A language that groups
//! with a space or an apostrophe (`ru-RU`, `sv-SE`, `de-CH`, `en-ZA`)
//! takes both. The language is the one of the run holding the character,
//! a run naming none reads as `en-US`, and Arabic also takes `٫`
//! (U+066B). Measured in `PowerPoint` 16 for 89 language tags, and again
//! for 172 (every `es-*` region, the tags a primary subtag alone had
//! decided, and regions of the languages already listed), `1,5` and
//! `1.5` after a decimal stop, saved as PDF and read back; the tables
//! below are those measurements. A tag `PowerPoint` does not know, such
//! as `pt-AO` or `it-SM`, groups with a comma as `en-US` does.

/// The character a language groups thousands with, as far as a decimal
/// stop is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grouping {
    /// `1,234.5`: only `.` is a separator.
    Comma,
    /// `1.234,5`: only `,` is a separator.
    Dot,
    /// A space, an apostrophe or another script's mark: both are.
    Neither,
}

/// Primary language subtags that group with `.`.
const DOT_GROUPING: &[&str] = &[
    "az", "bs", "ca", "da", "de", "el", "es", "eu", "fo", "fy", "gl", "hr", "id", "is", "it", "kl",
    "lb", "lo", "mk", "nl", "pt", "ro", "sl", "sr", "tr", "vi", "wo",
];

/// Primary language subtags that group with neither `.` nor `,`.
const NEITHER_GROUPING: &[&str] = &[
    "af", "ar", "be", "bg", "br", "cs", "et", "fa", "fi", "fr", "hu", "hy", "ka", "kk", "ku", "ky",
    "lt", "lv", "nb", "nn", "no", "oc", "pl", "ps", "rm", "ru", "sah", "se", "sk", "smn", "sq",
    "sv", "tg", "tk", "tt", "uk", "uz", "xh",
];

/// Whole tags whose region groups otherwise than its language does.
const REGION_GROUPING: &[(&str, Grouping)] = &[
    ("de-ch", Grouping::Neither),
    ("de-li", Grouping::Neither),
    ("it-ch", Grouping::Neither),
    ("fr-lu", Grouping::Dot),
    ("fr-ma", Grouping::Dot),
    ("ar-ma", Grouping::Dot),
    ("ar-dz", Grouping::Dot),
    ("ar-tn", Grouping::Dot),
    ("ms-bn", Grouping::Dot),
    ("pt-ao", Grouping::Comma),
    ("it-sm", Grouping::Comma),
    ("pt-pt", Grouping::Neither),
    ("en-za", Grouping::Neither),
    ("es-419", Grouping::Comma),
    ("es-mx", Grouping::Comma),
    ("es-pe", Grouping::Comma),
    ("es-us", Grouping::Comma),
    ("es-cu", Grouping::Comma),
    ("es-do", Grouping::Comma),
    ("es-sv", Grouping::Comma),
    ("es-gt", Grouping::Comma),
    ("es-hn", Grouping::Comma),
    ("es-ni", Grouping::Comma),
    ("es-pa", Grouping::Comma),
    ("es-pr", Grouping::Comma),
    ("es-gq", Grouping::Comma),
    ("es-ph", Grouping::Comma),
];

fn grouping(lang: Option<&str>) -> Grouping {
    let Some(tag) = lang.map(str::to_ascii_lowercase) else {
        return Grouping::Comma;
    };
    let mut subtags = tag.split(['-', '_']);
    let primary = subtags.next().unwrap_or_default();
    // The region is the last subtag of two letters or three digits, after
    // any script subtag (`sr-Latn-RS`).
    if let Some(region) =
        subtags.rfind(|s| s.len() == 2 || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit())))
    {
        let whole = format!("{primary}-{region}");
        if let Some((_, grouping)) = REGION_GROUPING.iter().find(|(t, _)| *t == whole) {
            return *grouping;
        }
    }
    if DOT_GROUPING.contains(&primary) {
        Grouping::Dot
    } else if NEITHER_GROUPING.contains(&primary) {
        Grouping::Neither
    } else {
        Grouping::Comma
    }
}

/// Whether `ch`, in text of the language `lang`, is a character a decimal
/// tab stop aligns on.
pub(crate) fn is_decimal_separator(ch: char, lang: Option<&str>) -> bool {
    match ch {
        '.' => grouping(lang) != Grouping::Dot,
        ',' => grouping(lang) != Grouping::Comma,
        '\u{066B}' => lang.is_some_and(|tag| {
            tag.split(['-', '_'])
                .next()
                .is_some_and(|p| p.eq_ignore_ascii_case("ar"))
        }),
        _ => false,
    }
}

/// Whether `ch`, in text of the language `lang`, sets the thousands of a
/// number apart, so a decimal tab stop reads on past it.
pub(crate) fn is_digit_grouping(ch: char, lang: Option<&str>) -> bool {
    match ch {
        ',' => grouping(lang) == Grouping::Comma,
        '.' => grouping(lang) == Grouping::Dot,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each row as `PowerPoint` set `1,5` and `1.5` after a decimal stop:
    /// whether the comma, and whether the dot, landed on the stop.
    #[test]
    fn each_language_takes_the_separators_powerpoint_aligned_on() {
        let rows: &[(Option<&str>, bool, bool)] = &[
            (Some("en-US"), false, true),
            (Some("en-GB"), false, true),
            (Some("ko-KR"), false, true),
            (Some("ja-JP"), false, true),
            (Some("zh-CN"), false, true),
            (Some("zh-TW"), false, true),
            (Some("de-DE"), true, false),
            (Some("de-AT"), true, false),
            (Some("de-CH"), true, true),
            (Some("de-LI"), true, true),
            (Some("it-IT"), true, false),
            (Some("it-CH"), true, true),
            (Some("fr-FR"), true, true),
            (Some("fr-LU"), true, false),
            (Some("es-ES"), true, false),
            (Some("es-AR"), true, false),
            (Some("es-MX"), false, true),
            (Some("es-419"), false, true),
            (Some("pt-BR"), true, false),
            (Some("pt-PT"), true, true),
            (Some("ru-RU"), true, true),
            (Some("sv-SE"), true, true),
            (Some("pl-PL"), true, true),
            (Some("en-ZA"), true, true),
            (Some("ar-SA"), true, true),
            (Some("sr-Latn-RS"), true, false),
            (Some("uz-Latn-UZ"), true, true),
            (Some("nl-BE"), true, false),
            (Some("es-GT"), false, true),
            (Some("es-CU"), false, true),
            (Some("es-PA"), false, true),
            (Some("es-PR"), false, true),
            (Some("es-CO"), true, false),
            (Some("es-UY"), true, false),
            (Some("bs-Latn-BA"), true, false),
            (Some("fo-FO"), true, false),
            (Some("ky-KG"), true, true),
            (Some("tt-RU"), true, true),
            (Some("xh-ZA"), true, true),
            (Some("ar-MA"), true, false),
            (Some("fr-MA"), true, false),
            (Some("ms-BN"), true, false),
            (Some("ms-MY"), false, true),
            (Some("pt-AO"), false, true),
            (Some("it-SM"), false, true),
            (Some("he-IL"), false, true),
            (Some("xx-YY"), false, true),
            (None, false, true),
        ];
        for (lang, comma, dot) in rows {
            assert_eq!(is_decimal_separator(',', *lang), *comma, "{lang:?} ,");
            assert_eq!(is_decimal_separator('.', *lang), *dot, "{lang:?} .");
        }
    }

    #[test]
    fn arabic_also_takes_the_arabic_decimal_separator() {
        assert!(is_decimal_separator('\u{066B}', Some("ar-SA")));
        assert!(!is_decimal_separator('\u{066B}', Some("en-US")));
        assert!(!is_decimal_separator('5', Some("ar-SA")));
    }
}
