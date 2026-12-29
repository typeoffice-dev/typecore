//! The theme a build unit draws with: its colour, font and format schemes after every
//! override, and its colour map. A theme is data a drawer reads without the inheritance
//! that chose it; the product's inheritance gives a build unit's.

use super::fonts::{self, Typeface};
use crate::parts::ThemeOverride;
use crate::relationship::Relationship;
use crate::schema::a;

/// The schemes and colour map one build unit draws with.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Theme<'a> {
    pub colors: Option<&'a a::ColorScheme>,
    pub fonts: Option<&'a a::FontScheme>,
    pub formats: Option<&'a a::StyleMatrix>,
    /// The relationships of the part `formats` is stated in, which the pictures of its fills
    /// are found through.
    pub format_rels: &'a [Relationship],
    pub color_map: Option<&'a a::ColorMapping>,
}

impl<'a> Theme<'a> {
    /// The schemes `styles` states, a theme part whose relationships are `rels`.
    pub fn of(styles: Option<&'a a::BaseStyles>, rels: &'a [Relationship]) -> Self {
        let Some(styles) = styles else {
            return Theme::default();
        };
        Theme {
            colors: styles.clr_scheme.as_deref(),
            fonts: styles.font_scheme.as_deref(),
            formats: styles.fmt_scheme.as_deref(),
            format_rels: rels,
            color_map: None,
        }
    }

    /// This theme under the override `over`, itself where there is none: each scheme the
    /// override states stands in place of the theme's, the others and the colour map stay.
    /// PowerPoint 16.114 takes the schemes apart so for a slide, a layout and a chart
    /// (`testing/powerpoint-probes/theme-overrides`).
    #[must_use]
    pub fn overridden(self, over: Option<&'a ThemeOverride>) -> Self {
        let Some(ThemeOverride { styles, rels }) = over else {
            return self;
        };
        let (formats, format_rels) = match styles.fmt_scheme.as_deref() {
            Some(formats) => (Some(formats), rels.as_slice()),
            None => (self.formats, self.format_rels),
        };
        Theme {
            colors: styles.clr_scheme.as_deref().or(self.colors),
            fonts: styles.font_scheme.as_deref().or(self.fonts),
            formats,
            format_rels,
            color_map: self.color_map,
        }
    }

    /// A stated face, a theme token resolved against the font scheme for a run in `lang`.
    pub fn typeface(&self, font: &'a a::TextFont, lang: Option<&str>) -> Option<Typeface<'a>> {
        fonts::stated(font, self.fonts, lang)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relationship::{RelKind, RelTarget};

    fn picture_of(part: &str) -> Vec<Relationship> {
        vec![Relationship {
            id: "rId1".to_owned(),
            kind: RelKind::Image,
            target: RelTarget::Asset(format!("{part}.png")),
        }]
    }

    fn colors(name: &str) -> Option<Box<a::ColorScheme>> {
        Some(Box::new(a::ColorScheme {
            name: Some(name.to_owned()),
            ..a::ColorScheme::default()
        }))
    }

    fn fonts(name: &str) -> Option<Box<a::FontScheme>> {
        Some(Box::new(a::FontScheme {
            name: Some(name.to_owned()),
            ..a::FontScheme::default()
        }))
    }

    fn formats(name: &str) -> Option<Box<a::StyleMatrix>> {
        Some(Box::new(a::StyleMatrix {
            name: Some(name.to_owned()),
            ..a::StyleMatrix::default()
        }))
    }

    #[test]
    fn a_scheme_an_override_states_stands_in_place_of_the_themes_by_itself() {
        let styles = a::BaseStyles {
            clr_scheme: colors("theme"),
            font_scheme: fonts("theme"),
            fmt_scheme: formats("theme"),
            ..a::BaseStyles::default()
        };
        let over = |name: &str, styles: a::BaseStylesOverride| ThemeOverride {
            styles,
            rels: picture_of(name),
        };
        let recolored = over(
            "recolored",
            a::BaseStylesOverride {
                clr_scheme: colors("recolored"),
                ..a::BaseStylesOverride::default()
            },
        );
        let formatted = over(
            "formatted",
            a::BaseStylesOverride {
                font_scheme: fonts("formatted"),
                fmt_scheme: formats("formatted"),
                ..a::BaseStylesOverride::default()
            },
        );
        let map = a::ColorMapping::default();
        let (rels, of_formatted) = (picture_of("theme"), picture_of("formatted"));
        let theme = Theme {
            color_map: Some(&map),
            ..Theme::of(Some(&styles), &rels)
        };

        let stated = |theme: &Theme<'_>| {
            [
                theme.colors.and_then(|s| s.name.clone()),
                theme.fonts.and_then(|s| s.name.clone()),
                theme.formats.and_then(|s| s.name.clone()),
            ]
            .map(Option::unwrap_or_default)
        };
        assert_eq!(theme.overridden(None), theme);
        let once = theme.overridden(Some(&recolored));
        assert_eq!(stated(&once), ["recolored", "theme", "theme"]);
        // The pictures of the formats stay those of the part that states the formats.
        assert_eq!(once.format_rels, rels);
        let twice = once.overridden(Some(&formatted));
        assert_eq!(stated(&twice), ["recolored", "formatted", "formatted"]);
        assert_eq!(twice.format_rels, of_formatted);
        assert_eq!(twice.color_map, Some(&map));
    }
}
