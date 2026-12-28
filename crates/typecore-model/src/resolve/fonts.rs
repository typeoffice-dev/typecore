//! Theme font references (`+mj-lt`, `+mn-ea`, a shape's `a:fontRef`) resolved against
//! the theme's font scheme.

use crate::schema::a;

/// The face a run's slot comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Typeface<'a> {
    /// A face named directly, or by a theme slot that names one.
    Named(&'a str),
    /// A theme slot that names no face. An empty East Asian or complex-script slot is
    /// how a theme says "per script": the run takes the collection's `a:font script`
    /// entry for its own script, which only the text layer knows. Picking one entry here,
    /// by any order of the list, would send every script's runs to the same face.
    ThemeScripts(&'a a::FontCollection),
}

/// Which slot of a run a face fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Latin,
    EastAsian,
    ComplexScript,
}

/// The longest name a face has, in bytes. Every run holds the names of its faces again, whether
/// it states or inherits them; the longest names of installed faces are under a hundred bytes.
const MOST_NAME_BYTES: usize = 255;

/// The most scripts a theme names a face for: more than the standard has codes for (ISO 15924).
const MOST_SCRIPTS: usize = 256;

/// `typeface` as the name of a face: `None` for one longer than a face is named.
pub fn face_name(typeface: Option<&str>) -> Option<&str> {
    typeface.filter(|name| name.len() <= MOST_NAME_BYTES)
}

/// The face `collection` names for each script (`a:font`), by the script's code.
pub fn script_faces(collection: &a::FontCollection) -> impl Iterator<Item = (&str, &str)> {
    let stated = collection.font.iter().take(MOST_SCRIPTS);
    stated.filter_map(|f| {
        Some((
            face_name(f.script.as_deref())?,
            face_name(f.typeface.as_deref())?,
        ))
    })
}

/// The major or minor collection of the theme.
pub fn collection(scheme: &a::FontScheme, major: bool) -> Option<&a::FontCollection> {
    if major {
        scheme.major_font.as_deref()
    } else {
        scheme.minor_font.as_deref()
    }
}

/// A stated face: a name, or a theme token resolved against `scheme`. A face stating no
/// typeface, or one longer than a face is named, states nothing, and the walk goes on past it.
pub fn stated<'a>(
    font: &'a a::TextFont,
    scheme: Option<&'a a::FontScheme>,
    lang: Option<&str>,
) -> Option<Typeface<'a>> {
    let name = face_name(font.typeface.as_deref())?;
    let token = match name {
        "+mj-lt" => Some((true, Slot::Latin)),
        "+mn-lt" => Some((false, Slot::Latin)),
        "+mj-ea" => Some((true, Slot::EastAsian)),
        "+mn-ea" => Some((false, Slot::EastAsian)),
        "+mj-cs" => Some((true, Slot::ComplexScript)),
        "+mn-cs" => Some((false, Slot::ComplexScript)),
        _ => None,
    };
    match (token, scheme) {
        (Some((major, slot)), Some(scheme)) => match collection(scheme, major) {
            Some(c) => Some(theme_slot(c, slot, lang)),
            None => Some(Typeface::Named(name)),
        },
        // Without a theme a token is a name like any other.
        _ => Some(Typeface::Named(name)),
    }
}

/// One slot of a theme collection for a run written in `lang`.
///
/// The Latin slot is the collection's `a:font script="Viet"` entry for a Vietnamese run
/// where the collection declares one. Measured in PowerPoint 16.113.4 for Mac: a `vi-VN`
/// run inheriting `+mn-lt` (and a title inheriting `+mj-lt`) under a theme whose Latin
/// fonts are Calibri and Calibri Light and whose `Viet` entries are Times New Roman was
/// drawn in Times New Roman (SlideGlance 1 corpus `generated/inherit-vietnamese` slide 1).
/// Vietnamese is the language the default theme declares a Latin-script entry for; a run
/// in any other language takes the Latin slot as it is.
pub fn theme_slot<'a>(c: &'a a::FontCollection, slot: Slot, lang: Option<&str>) -> Typeface<'a> {
    if slot == Slot::Latin && lang.is_some_and(is_vietnamese) {
        let viet = script_faces(c)
            .find(|(script, _)| *script == "Viet")
            .map(|(_, face)| face)
            .filter(|t| !t.is_empty());
        if let Some(face) = viet {
            return Typeface::Named(face);
        }
    }
    let face = match slot {
        Slot::Latin => c.latin.as_deref(),
        Slot::EastAsian => c.ea.as_deref(),
        Slot::ComplexScript => c.cs.as_deref(),
    };
    match face
        .and_then(|f| face_name(f.typeface.as_deref()))
        .filter(|t| !t.is_empty())
    {
        Some(name) => Typeface::Named(name),
        None => Typeface::ThemeScripts(c),
    }
}

/// The longest tag of a language, in bytes: RFC 5646 asks for buffers of 35 characters at least.
const MOST_LANGUAGE_BYTES: usize = 85;

/// `lang` as the tag of a language: `None` for one longer than a tag is.
pub fn language(lang: Option<&str>) -> Option<&str> {
    lang.filter(|tag| tag.len() <= MOST_LANGUAGE_BYTES)
}

fn is_vietnamese(lang: &str) -> bool {
    lang.split(['-', '_'])
        .next()
        .is_some_and(|primary| primary.eq_ignore_ascii_case("vi"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(name: String) -> a::TextFont {
        a::TextFont {
            typeface: Some(name),
            ..a::TextFont::default()
        }
    }

    /// Every run inherits the names again, so one no face has is not a name.
    #[test]
    fn a_name_longer_than_a_face_has_states_no_face() {
        let named = face("n".repeat(MOST_NAME_BYTES));
        assert!(matches!(
            stated(&named, None, None),
            Some(Typeface::Named(_))
        ));
        let long = face("n".repeat(MOST_NAME_BYTES + 1));
        assert_eq!(stated(&long, None, None), None);
        let theme = a::FontCollection {
            latin: Some(Box::new(long)),
            ..a::FontCollection::default()
        };
        let slot = theme_slot(&theme, Slot::Latin, Some("en-US"));
        assert!(matches!(slot, Typeface::ThemeScripts(_)));
    }

    #[test]
    fn a_theme_names_faces_for_a_bounded_number_of_scripts() {
        let entry = |script: &str, face: String| a::SupplementalFont {
            script: Some(script.to_owned()),
            typeface: Some(face),
            ..a::SupplementalFont::default()
        };
        let long = "n".repeat(MOST_NAME_BYTES + 1);
        let mut theme = a::FontCollection {
            font: vec![entry("Hang", long), entry("Jpan", "Meiryo".to_owned())],
            ..a::FontCollection::default()
        };
        assert!(script_faces(&theme).eq([("Jpan", "Meiryo")]));
        theme
            .font
            .extend((0..100_000).map(|n| entry(&n.to_string(), "Arial".to_owned())));
        assert_eq!(script_faces(&theme).count(), MOST_SCRIPTS - 1);
        assert_eq!(language(Some("ko-KR")), Some("ko-KR"));
        assert_eq!(language(Some(&"k".repeat(MOST_LANGUAGE_BYTES + 1))), None);
    }
}
