//! A run standing in for an equation, drawn: its markup typeset in the
//! equation face at the run's size and broken at the width its body gave
//! it, every glyph a glyph run in that face and every rule and stroke a
//! filled path, laid from the piece's place on the line's baseline
//! (SlideGlance 1's `render_math_run` of `text/math.rs`).
//!
//! A part the markup colours keeps its colour; the rest take the run's
//! paint, a gradient laid over the line among them, as PowerPoint 16.113 for
//! Mac paints an equation's runs. A part's own opacity stands in place of
//! the run's. Markup whose structure is broken draws nothing, as PowerPoint
//! draws it; the placement draws the fallback text of markup that cannot be
//! typeset at all, so such markup reaching here draws nothing and is
//! reported.

use std::collections::BTreeSet;
use std::sync::Arc;

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, DisplayList, DrawError, Fill, FillRule, Glyph, GlyphRun, Group, Item, Opacity, Paint,
    Path, PathBuilder, PathItem, Point,
};
use slideglance_font::FontFace;
use slideglance_math::MathError;
use slideglance_math::typeset::Rule;
use slideglance_math::typeset::{
    Drawable, MathFace, MathFontSource, TypesetOptions, typeset_omml_with,
};
use slideglance_units::Pt;
use typecore_text::drawn::{DrawnPiece, MATH_REFUSED};
use typecore_text::math_measurer::math_markup;

use super::decoration::rect;
use super::faces::Faces;
use crate::fill::Notes;

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// The face equations are set and drawn in: parsed for the typesetter, and
/// as a face the display list names.
pub(crate) struct EquationFont<'f> {
    parsed: MathFace<'f>,
    face: Arc<FontFace>,
}

impl<'f> EquationFont<'f> {
    /// The face `source` holds, or `None` when its bytes do not parse.
    pub(crate) fn of(source: &'f MathFontSource) -> Option<Self> {
        Some(Self {
            parsed: source.face().ok()?,
            face: Arc::new(FontFace::from_shared(Arc::clone(&source.data), source.index).ok()?),
        })
    }
}

/// What the run paints an equation's uncoloured parts with, and the
/// opacity those parts take when they state none.
pub(crate) struct RunFill {
    pub paint: Paint,
    pub alpha: f64,
}

/// One part's fill: its own colour or the run's paint, at its own opacity
/// where it states one below 1 and the run's otherwise. A translucent
/// gradient is answered with the opacity its item is drawn at.
pub(crate) fn part_fill(own: Option<&str>, opacity: f64, run: &RunFill) -> (Fill, f64) {
    let alpha = if opacity < 1.0 {
        opacity.max(0.0)
    } else {
        run.alpha
    };
    let own = own.and_then(|hex| Rgb::from_hex(hex.trim_start_matches('#')).ok());
    let (paint, faded) = match (own, &run.paint) {
        (Some(rgb), _) => (Paint::Solid(ResolvedColor::new(rgb, alpha)), 1.0),
        (None, Paint::Solid(color)) => (Paint::Solid(ResolvedColor { alpha, ..*color }), 1.0),
        (None, gradient) => (gradient.clone(), alpha),
    };
    (
        Fill {
            paint,
            rule: FillRule::NonZero,
        },
        faded,
    )
}

/// `item` drawn at `opacity`.
fn faded(item: Item, opacity: f64) -> Result<Item, DrawError> {
    if opacity >= 1.0 {
        return Ok(item);
    }
    let mut group = Group::new(vec![item]);
    group.opacity = Opacity::new(opacity)?;
    Ok(Item::Group(group))
}

/// The items of the equation `piece` stands for, its uncoloured parts
/// painted with `run`.
pub(crate) fn equation(
    piece: &DrawnPiece,
    font: &EquationFont<'_>,
    run: &RunFill,
    (list, faces, notes): (&mut DisplayList, &mut Faces, &mut Notes),
) -> Result<Vec<Item>, DrawError> {
    let Some(markup) = math_markup(&piece.props) else {
        return Ok(Vec::new());
    };
    let set = match typeset_omml_with(
        markup,
        TypesetOptions {
            font_size_pt: piece.size_pt,
            max_width_pt: piece.props.math_wrap_width.map(Pt::raw),
        },
        &font.parsed,
    ) {
        Ok(set) => set,
        // Broken structure, or a hand-broken equation past PowerPoint's
        // limit: PowerPoint draws nothing, not even the fallback.
        Err(MathError::MathMl(_) | MathError::PastLimit(_)) => return Ok(Vec::new()),
        Err(_) => {
            notes.push(MATH_REFUSED);
            return Ok(Vec::new());
        }
    };
    let ids: BTreeSet<u16> = set
        .drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => Some(g.id),
            Drawable::Rule(_) | Drawable::Line(_) => None,
        })
        .collect();
    let characters = font.parsed.characters_of(&ids);
    let at = |x: f64, y: f64| Point::new(piece.x + x * PX_PER_PT, piece.baseline + y * PX_PER_PT);
    let mut items = Vec::new();
    // Painter's order: a background before what sits on it, as the
    // typesetter listed them.
    for drawable in &set.drawables {
        match drawable {
            Drawable::Glyph(g) => {
                if g.size <= 0.0 {
                    continue;
                }
                let Some(face) = faces.id_of(list, &font.face) else {
                    continue;
                };
                let origin = at(g.x, g.y);
                let advance = g.advance * PX_PER_PT;
                let text = characters.get(&g.id).copied().unwrap_or('\u{FFFD}');
                let mut glyphs = GlyphRun::new(
                    face,
                    g.size * PX_PER_PT,
                    origin,
                    text.to_string(),
                    vec![Glyph {
                        id: g.id,
                        cluster: 0,
                        x: 0.0,
                        y: 0.0,
                        advance,
                        rotate: 0.0,
                    }],
                )?;
                let (fill, opacity) = part_fill(g.color.as_deref(), g.opacity, run);
                glyphs.fill = Some(fill);
                let mut item = Item::Glyphs(glyphs);
                // A mirrored glyph (right-to-left math's radical) is flipped
                // across its advance.
                if g.mirrored {
                    let mut group = Group::new(vec![item]);
                    group.transform = Affine::translate(2.0 * origin.x + advance, 0.0)
                        .then(Affine::scale(-1.0, 1.0));
                    item = Item::Group(group);
                }
                items.push(faded(item, opacity)?);
            }
            Drawable::Rule(r) => items.extend(rule(r, at(r.x, r.y), run)?),
            Drawable::Line(l) => {
                let (dx, dy) = (l.x2 - l.x1, l.y2 - l.y1);
                let length = libm::hypot(dx, dy);
                if length <= 0.0 || l.thickness <= 0.0 {
                    continue;
                }
                // The filled quadrilateral the stroke covers, so it paints
                // as a rule does: half the thickness across the stroke.
                let (nx, ny) = (
                    -dy / length * l.thickness / 2.0,
                    dx / length * l.thickness / 2.0,
                );
                let path = quad([
                    at(l.x1 + nx, l.y1 + ny),
                    at(l.x2 + nx, l.y2 + ny),
                    at(l.x2 - nx, l.y2 - ny),
                    at(l.x1 - nx, l.y1 - ny),
                ])?;
                let (fill, opacity) = part_fill(l.color.as_deref(), l.opacity, run);
                items.push(faded(Item::Path(PathItem::filled(path, fill)), opacity)?);
            }
        }
    }
    Ok(items)
}

/// A rule (a fraction bar, a radical's rule, the background behind a
/// coloured sub-expression) from `corner`; nothing for one with no area.
pub(crate) fn rule(r: &Rule, corner: Point, run: &RunFill) -> Result<Option<Item>, DrawError> {
    if r.w <= 0.0 || r.h <= 0.0 {
        return Ok(None);
    }
    let (fill, opacity) = part_fill(r.color.as_deref(), r.opacity, run);
    let path = rect(corner.x, corner.y, r.w * PX_PER_PT, r.h * PX_PER_PT)?;
    Ok(Some(faded(
        Item::Path(PathItem::filled(path, fill)),
        opacity,
    )?))
}

fn quad(corners: [Point; 4]) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    b.move_to(corners[0].x, corners[0].y);
    for c in &corners[1..] {
        b.line_to(c.x, c.y);
    }
    b.close();
    b.finish()
}
