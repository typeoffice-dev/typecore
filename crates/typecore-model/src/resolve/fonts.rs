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

/// The major or minor collection of the theme.
pub fn collection(scheme: &a::FontScheme, major: bool) -> Option<&a::FontCollection> {
    if major {
        scheme.major_font.as_deref()
    } else {
        scheme.minor_font.as_deref()
    }
}

/// A stated face: a name, or a theme token resolved against `scheme`. A face stating no
/// typeface states nothing, and the walk goes on past it.
pub fn stated<'a>(
    font: &'a a::TextFont,
    scheme: Option<&'a a::FontScheme>,
    lang: Option<&str>,
) -> Option<Typeface<'a>> {
    let name = font.typeface.as_deref()?;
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
        let viet = c
            .font
            .iter()
            .find(|f| f.script.as_deref() == Some("Viet"))
            .and_then(|f| f.typeface.as_deref())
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
        .and_then(|f| f.typeface.as_deref())
        .filter(|t| !t.is_empty())
    {
        Some(name) => Typeface::Named(name),
        None => Typeface::ThemeScripts(c),
    }
}

fn is_vietnamese(lang: &str) -> bool {
    lang.split(['-', '_'])
        .next()
        .is_some_and(|primary| primary.eq_ignore_ascii_case("vi"))
}
