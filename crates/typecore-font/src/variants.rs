//! The face a run draws in when it asks for bold, italic or both.
//!
//! A family is several faces, and a run's `<a:rPr @b>` and `@i` name
//! one of them. Three things can answer, in this order: a face the
//! resolver holds as that family's variant; a face supplied under the
//! style's own name, `Arial Bold`, `Arial Italic`, `Arial Bold Italic`,
//! which is how a machine's font files name themselves; and a variable
//! face with its weight or italic axis pinned. Only when none of them
//! answers does the run draw in the regular face and let the renderer
//! embolden or skew it, and then the renderer knows because the face it
//! was handed says it is neither bold nor italic.
//!
//! Both the drawer and the measurer come here through
//! [`crate::candidates::resolve_run_face`], so a bold run is measured
//! in the face it is drawn in.

use std::sync::Arc;

use ttf_parser::Tag;

use crate::font_resolver::FontResolver;
use crate::opentype::FontFace;
use crate::text_measurer::FontStyle;

const AXIS_WGHT: Tag = Tag::from_bytes(b"wght");
const AXIS_ITAL: Tag = Tag::from_bytes(b"ital");
const AXIS_SLNT: Tag = Tag::from_bytes(b"slnt");

/// The names a style's face is supplied under, after the family name.
fn style_suffixes(style: FontStyle) -> &'static [&'static str] {
    match (style.bold, style.italic) {
        (true, true) => &[" Bold Italic", " BoldItalic", " Italic Bold"],
        (true, false) => &[" Bold"],
        (false, true) => &[" Italic"],
        (false, false) => &[],
    }
}

/// A face of `family` that draws `style` itself: the resolver's variant
/// slot, or a face supplied under the style's own name. `None` when no
/// such face exists, which is also the answer for the plain style; the
/// caller then takes the family's regular face and [`pin_axes`] it.
///
/// A bold-italic request that no face answers whole takes a bold face,
/// then an italic one, pinned to the other axis where it is variable.
#[must_use]
pub fn resolve_styled(
    resolver: &dyn FontResolver,
    family: &str,
    style: FontStyle,
) -> Option<Arc<FontFace>> {
    if !style.bold && !style.italic {
        return None;
    }
    if let Some(face) = resolver.resolve_variant_face(family, style) {
        return Some(face);
    }
    for suffix in style_suffixes(style) {
        if let Some(face) = resolver.resolve(&format!("{family}{suffix}")) {
            return Some(face);
        }
    }
    if style.bold && style.italic {
        for partial in [
            FontStyle {
                bold: true,
                italic: false,
            },
            FontStyle {
                bold: false,
                italic: true,
            },
        ] {
            if let Some(face) = resolver.resolve_variant_face(family, partial) {
                return Some(pin_axes(face, style));
            }
            for suffix in style_suffixes(partial) {
                if let Some(face) = resolver.resolve(&format!("{family}{suffix}")) {
                    return Some(pin_axes(face, style));
                }
            }
        }
    }
    None
}

/// `face` with its `wght`, `ital` or `slnt` axis pinned to `style`,
/// where the face is variable and carries the axis and does not already
/// draw the style; otherwise `face` itself.
///
/// The weight axis is pinned for the plain style too: a variable face's
/// default instance is whatever its designer put first, and a family
/// whose default is Thin drew every regular run thin. A run that asks
/// for nothing draws at 400, which is what `Regular` means.
#[must_use]
pub fn pin_axes(face: Arc<FontFace>, style: FontStyle) -> Arc<FontFace> {
    if !face.is_variable() {
        return face;
    }
    let mut pinned: Option<FontFace> = None;
    let wanted_weight: u16 = if style.bold { 700 } else { 400 };
    if face.effective_weight() != wanted_weight && face.has_axis(AXIS_WGHT) {
        pinned
            .get_or_insert_with(|| (*face).clone())
            .set_variation(AXIS_WGHT, f32::from(wanted_weight));
    }
    if style.italic && !face.draws_italic() {
        if face.has_axis(AXIS_ITAL) {
            pinned
                .get_or_insert_with(|| (*face).clone())
                .set_variation(AXIS_ITAL, 1.0);
        } else if face.has_axis(AXIS_SLNT) {
            pinned
                .get_or_insert_with(|| (*face).clone())
                .set_variation(AXIS_SLNT, -12.0);
        }
    }
    pinned.map_or(face, Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_resolver::BufferFontResolver;

    fn dejavu() -> FontFace {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        FontFace::from_bytes(bytes, 0).expect("parse DejaVuSans.ttf")
    }

    /// A face supplied under the style's own name answers a bold run
    /// ahead of the regular face, and the regular face answers a run of
    /// the family alone.
    #[test]
    fn a_face_supplied_under_the_styles_name_answers_the_styled_run() {
        let mut resolver = BufferFontResolver::new();
        let regular = dejavu();
        let bold = dejavu();
        resolver.insert("Nowhere Sans", regular);
        resolver.insert("Nowhere Sans Bold", bold);
        let styled = resolve_styled(
            &resolver,
            "Nowhere Sans",
            FontStyle {
                bold: true,
                italic: false,
            },
        )
        .expect("the family is supplied");
        let expected = resolver.resolve("Nowhere Sans Bold").unwrap();
        assert!(
            Arc::ptr_eq(&styled, &expected),
            "the bold face answers the bold run"
        );
        assert!(
            resolve_styled(&resolver, "Nowhere Sans", FontStyle::default()).is_none(),
            "the plain style has no styled face; the regular face is the caller's"
        );
        assert!(
            resolve_styled(
                &resolver,
                "Absent",
                FontStyle {
                    bold: true,
                    italic: false
                }
            )
            .is_none()
        );
    }

    /// The variant slot the buffer resolver holds answers before a name
    /// lookup, which is where a host that registered a bold face by
    /// family rather than by name keeps it.
    #[test]
    fn the_resolvers_own_variant_slot_answers_first() {
        let mut resolver = BufferFontResolver::new();
        resolver.insert("Nowhere Sans", dejavu());
        resolver.insert_bold_variant("Nowhere Sans", dejavu());
        let style = FontStyle {
            bold: true,
            italic: false,
        };
        let styled = resolve_styled(&resolver, "Nowhere Sans", style).unwrap();
        let slot = resolver
            .resolve_variant_face("Nowhere Sans", style)
            .unwrap();
        assert!(Arc::ptr_eq(&styled, &slot));
    }

    /// A static face is never pinned; a bold request on it comes back
    /// as the face itself, whose weight tells the renderer to embolden.
    #[test]
    fn a_static_face_is_handed_back_as_it_is() {
        let face = Arc::new(dejavu());
        let pinned = pin_axes(
            Arc::clone(&face),
            FontStyle {
                bold: true,
                italic: true,
            },
        );
        assert!(Arc::ptr_eq(&face, &pinned));
        assert!(pinned.effective_weight() < 700);
        assert!(!pinned.draws_italic());
    }
}
