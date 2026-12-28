//! Typesetting an equation into positioned glyph outlines.
//!
//! The converter modules of this crate move an equation between the two
//! markup languages that carry it. This module draws one: it lays MathML
//! out against the `MATH` table of a face the caller hands it and
//! returns a flat display list of outlines and rules, in points, with
//! the equation's baseline at `y = 0` and y growing downwards, which is
//! what a renderer placing the equation on a text baseline needs.
//!
//! Nothing here consults an installed font: the caller supplies a
//! [`MathFace`] from bytes it chose ([`choose_math_font`] says how to choose among
//! candidates, and [`MathFontSource::bundled`] is the STIX Two Math the
//! crate carries for a caller with none). The result is a function of
//! the markup, the options and that face, so the same equation set with
//! the same face comes out the same on every machine; set with another
//! face it comes out differently, and a caller that wants two renders
//! to agree gives them one face.
//!
//! A caller holding OMML, as a parsed deck does, uses [`typeset_omml_with`];
//! one holding MathML uses [`typeset_mathml_with`].

mod boxes;
mod delimiter;
mod engine_items;
mod font;
mod italic;
mod matrix;
mod nary;
mod parts;
mod pieces;
mod slots;
mod style;

use std::sync::Arc;

use formulary::{Color, Item, LayoutOptions, ParseError, Warning, layout, parse};
use roxmltree::{Document, Node};
use typecore_units::float::det_powi;

pub use boxes::NARY_LIMITS_BESIDE_CLASS;
pub use delimiter::DELIMITER_CLASS;
pub use matrix::MATRIX_CLASS;
pub use nary::NARY_CLASS;

pub use font::{BUNDLED_FAMILY, MathFace, MathFontSource, PREFERRED_FAMILIES, choose_math_font};

use crate::MathError;
use engine_items::*;
use pieces::Pieces;

/// How an equation is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypesetOptions {
    /// The size of the equation's base level, in points. Everything in
    /// the resulting [`Typeset`] is in the same unit.
    pub font_size_pt: f64,
    /// The width the equation breaks into lines at, in points, where its
    /// operators allow; `None` sets it on one line.
    pub max_width_pt: Option<f64>,
}

/// The step PowerPoint rounds the size each glyph of an equation is drawn
/// at to, in points.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: an
/// equation's base level, its scripts (`ScriptPercentScaleDown`, 73 %) and
/// its scripts' scripts (`ScriptScriptPercentScaleDown`, 60 %) are each
/// drawn at the whole point nearest the base size times the level's
/// factor, a half rounding up: at 10 to 54 pt the scripts of `b` squared
/// and of `x` squared over `y` sub 1 are 7, 9, 10, 13, 15, 18, 20, 23, 29
/// and 39 pt, and a degree or a script's script 6, 7, 8, 11, 12, 14, 17,
/// 19, 24 and 32 pt; at 12.5, 17.5, 22.5, 27.5 and 50 pt the base is 13,
/// 18, 23, 28 and 50, the scripts 9, 13, 16, 20 and 37 (36.5 up), and the
/// scripts' scripts 8, 11, 14, 17 and 30 (7.5, 10.5, 13.5 and 16.5 up).
/// A level rounds its own product, never another level's rounded size:
/// 22.5 pt's script is 16 (16.425), where 23 pt's would be 17.
///
/// Only the drawn size is rounded; the boxes, shifts and positions are
/// laid out at the exact products. The lines those boxes set say so: laid
/// out at the rounded sizes, the fraction, nested fraction and `x` squared
/// over `y` sub 1 lines of the room measurement
/// (`typecore_text::EQUATION_ROOM_ABOVE_EM`) miss PowerPoint's whole
/// point 39 times in 90 baselines, and laid out at the exact ones 10.
pub const SIZE_STEP_PT: f64 = 1.0;

/// The step PowerPoint rounds each glyph's advance in an equation to, in
/// points: 1/576 inch, PowerPoint's master unit.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math at 14,
/// 18, 24 and 32 pt (`testing/powerpoint-probes/math-wrap`): every step from
/// one glyph's origin to the next is the glyph's advance at the size it is
/// laid out at, rounded half away from zero to 0.125 pt, plus its italic
/// correction and the space between the atoms, both exact; 3107 steps
/// agree within 0.003 pt. The operators' 0.747 em comes to 13.5 pt at 18 pt
/// and 17.875 pt at 24 pt, and `h`'s 13.3125 pt at 24 pt to 13.375. Only the
/// advance is rounded, not the size it is drawn at ([`SIZE_STEP_PT`]).
/// Scripts and stretched glyphs are unmeasured and take the same step.
pub const ADVANCE_STEP_PT: f64 = 0.125;

/// `advance_pt` rounded half away from zero to [`ADVANCE_STEP_PT`], as the
/// layout rounds every glyph's advance.
pub(crate) fn stepped_advance(advance_pt: f64) -> f64 {
    (advance_pt / ADVANCE_STEP_PT).round() * ADVANCE_STEP_PT
}

impl TypesetOptions {
    /// The size the equation's base level is drawn at, in points:
    /// [`TypesetOptions::font_size_pt`] rounded half up to
    /// [`SIZE_STEP_PT`]. Only a glyph's drawn size takes it; lengths and
    /// positions stay in [`TypesetOptions::font_size_pt`].
    #[must_use]
    pub fn drawn_size_pt(self) -> f64 {
        (self.font_size_pt / SIZE_STEP_PT + 0.5).floor() * SIZE_STEP_PT
    }
}

impl Default for TypesetOptions {
    /// The 18pt PowerPoint sets a body equation at.
    fn default() -> Self {
        Self {
            font_size_pt: 18.0,
            max_width_pt: None,
        }
    }
}

/// A laid-out equation: its extents and what to draw, in points.
///
/// The baseline sits at `y = 0`. [`Typeset::ascent`] is how far the
/// equation reaches above it and [`Typeset::descent`] how far below, both
/// positive. A renderer places the box by putting `y = 0` on the
/// surrounding text's baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct Typeset {
    /// Advance width of the whole equation.
    pub width: f64,
    /// Extent above the baseline, positive.
    pub ascent: f64,
    /// Extent below the baseline, positive.
    pub descent: f64,
    /// How far the equation's last line reaches from its left edge, for
    /// an equation broken into lines; [`Typeset::width`] for one that is
    /// not.
    pub last_line_width: f64,
    /// What to draw, in painter's order: a background is emitted before
    /// the content that sits on it, so drawing the list in order is
    /// correct.
    pub drawables: Vec<Drawable>,
    /// Design units per em of the face the equation was set with, the
    /// divisor [`Glyph::transform`] wants.
    pub units_per_em: f64,
    /// What the MathML parser had to recover from. An equation still
    /// typesets with these present; they say the markup was not fully
    /// understood, which is worth reporting but not worth refusing.
    pub warnings: Vec<String>,
}

impl Typeset {
    /// Total height, [`Typeset::ascent`] plus [`Typeset::descent`].
    #[must_use]
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

/// One thing to draw.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawable {
    /// A glyph outline. [`Glyph::path_data`] is in font units
    /// with y growing upwards, which is how a font stores an outline;
    /// [`Glyph::transform`] gives the transform that puts it in place.
    Glyph(Glyph),
    /// A filled rectangle: a fraction bar, a radical rule, the border of
    /// an error box. `(x, y)` is the top-left corner and `h` extends
    /// downwards.
    Rule(Rule),
    /// A straight stroke between two points: the diagonal strike of a
    /// border box.
    Line(Line),
}

/// A straight stroke, in points, y downwards from the baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Where the stroke starts.
    pub x1: f64,
    /// See [`Line::x1`].
    pub y1: f64,
    /// Where the stroke ends.
    pub x2: f64,
    /// See [`Line::x2`].
    pub y2: f64,
    /// How wide the stroke is, across its length.
    pub thickness: f64,
    /// `#rrggbb` when the markup coloured it, `None` for the surrounding
    /// text's colour.
    pub color: Option<String>,
    /// The alpha the markup asked for, `1.0` when it asked for none.
    pub opacity: f64,
}

/// A positioned glyph outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// The glyph's index in the bundled face. Two glyphs with the same
    /// id have the same [`Glyph::path_data`], which is what lets a
    /// renderer emit the outline once and place it many times.
    pub id: u16,
    /// SVG path data in font units, y upwards.
    pub path_data: Arc<str>,
    /// Where the glyph's baseline origin sits, in points.
    pub x: f64,
    /// Where the glyph's baseline origin sits, in points, y downwards
    /// from the equation's baseline.
    pub y: f64,
    /// The size this glyph is drawn at. Inside a script this is smaller
    /// than the equation's own size.
    pub size: f64,
    /// The glyph's nominal advance at [`Glyph::size`]. Positions are
    /// already final: never add this to place the next glyph.
    pub advance: f64,
    /// Draw the glyph flipped horizontally about its advance box. Fonts
    /// rarely ship a mirrored radical, so right-to-left math asks for
    /// one to be made.
    pub mirrored: bool,
    /// `#rrggbb` when the markup coloured the glyph, `None` when it
    /// takes the surrounding text's colour.
    pub color: Option<String>,
    /// The alpha the markup asked for, `1.0` when it asked for none.
    pub opacity: f64,
}

impl Glyph {
    /// The SVG transform that takes [`Glyph::path_data`] from font units
    /// to its place in the equation, given the face's units per em.
    ///
    /// The y scale is negative because the outline is y-up and the
    /// equation's space is y-down. The scale is written with
    /// seven decimals rather than a coordinate's three: it multiplies
    /// outline coordinates in the thousands, so three decimals of it
    /// would draw a glyph at a size the layout never gave it (20 pt over
    /// 2048 units is 0.0097656, which three decimals make 0.01, a glyph
    /// 2.4 % too large).
    #[must_use]
    pub fn transform(&self, units_per_em: f64) -> String {
        let scale = self.size / units_per_em;
        let (x, sx) = if self.mirrored {
            (self.x + self.advance, -scale)
        } else {
            (self.x, scale)
        };
        format!(
            "translate({} {}) scale({} {})",
            coord(x),
            coord(self.y),
            fine(sx),
            fine(-scale)
        )
    }
}

/// A filled rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Left edge, in points.
    pub x: f64,
    /// Top edge, in points, y downwards from the equation's baseline.
    pub y: f64,
    /// Width, in points.
    pub w: f64,
    /// Height, in points, extending downwards from [`Rule::y`].
    pub h: f64,
    /// `#rrggbb` when the markup coloured the rule, `None` when it takes
    /// the surrounding text's colour.
    pub color: Option<String>,
    /// The alpha the markup asked for, `1.0` when it asked for none.
    pub opacity: f64,
    /// Whether the rule is a `mathbackground` fill rather than part of
    /// the formula. A background is always coloured and is emitted
    /// before what sits on it.
    pub is_background: bool,
}

/// Typeset a MathML Core `<math>` element against `face`.
///
/// Parsing the face costs more than laying one equation out, so a caller
/// setting many equations builds a [`MathFace`] once and passes it to
/// each call.
///
/// # Errors
///
/// [`MathError::Xml`] when the markup is not well-formed,
/// [`MathError::MathMl`] when its root is not `<math>` and
/// [`MathError::Unsupported`] when it takes more to set than an equation may.
pub fn typeset_mathml_with(
    mathml: &str,
    options: TypesetOptions,
    face: &MathFace,
) -> Result<Typeset, MathError> {
    Pieces::new(options, face).whole(mathml)
}

/// `mathml` typeset, what it holds set by `pieces`.
fn typeset(mathml: &str, pieces: &Pieces) -> Result<Typeset, MathError> {
    let (options, face) = (pieces.options, pieces.face);
    // An OMML matrix and a display n-ary operator are laid out by `matrix`
    // and `nary` and stand in the markup as a box of their size (see
    // `parts`); every fill in the markup is numbered as a slot, which is
    // how the loop below tells such a box from a document fill. An OMML
    // delimiter's fences are sized by `delimiter` before that, and each
    // italic letter's correction is written in by `italic` first.
    // Radicals and text-style n-ary operators are then given the room
    // PowerPoint reserves for them by `boxes`.
    let corrected = italic::prepare(mathml, face);
    let boxed = boxes::prepare(&corrected, pieces)?;
    let prepared = delimiter::prepare(&boxed, pieces)?;
    let extracted = parts::extract(&prepared, pieces)?;
    let root = parse(&extracted.markup).map_err(|e| match e {
        ParseError::Xml(inner) => MathError::Xml(inner.to_string()),
        ParseError::NotMath { found } => {
            MathError::MathMl(format!("root element is <{found}>, not <math>"))
        }
    })?;
    let mut warnings: Vec<String> = root.warnings.iter().map(describe_warning).collect();
    warnings.extend(extracted.warnings);
    let mut placed: Vec<Option<parts::Placed>> = extracted.parts.into_iter().map(Some).collect();
    let extracted_slots = extracted.slots;

    #[allow(clippy::cast_possible_truncation)]
    let laid_out = layout(
        &root,
        face.layout(),
        &LayoutOptions {
            font_size: options.font_size_pt as f32,
            size_step: Some(SIZE_STEP_PT as f32),
            advance_step: Some(ADVANCE_STEP_PT as f32),
            max_width: options.max_width_pt.map(|w| w as f32),
        },
    );

    let mut drawables = Vec::with_capacity(laid_out.items.len());
    for item in &laid_out.items {
        match *item {
            Item::Glyph {
                id,
                x,
                y,
                size,
                advance,
                color,
                mirrored,
            } => {
                let Some(path_data) = pieces.outline(id.0) else {
                    // A glyph with no outline draws nothing; a space is
                    // the ordinary case. Its advance is already in the
                    // positions of what follows.
                    continue;
                };
                let (color, opacity) = split_color(color);
                drawables.push(Drawable::Glyph(Glyph {
                    id: id.0,
                    path_data,
                    x: f64::from(x),
                    y: f64::from(y),
                    size: f64::from(size),
                    advance: f64::from(advance),
                    mirrored,
                    color,
                    opacity,
                }));
            }
            Item::Rule { x, y, w, h, color } => {
                let (color, opacity) = split_color(color);
                drawables.push(Drawable::Rule(Rule {
                    x: f64::from(x),
                    y: f64::from(y),
                    w: f64::from(w),
                    h: f64::from(h),
                    color,
                    opacity,
                    is_background: false,
                }));
            }
            Item::Line {
                x1,
                y1,
                x2,
                y2,
                thickness,
                color,
            } => drawables.push(line([x1, y1, x2, y2], thickness, color)),
            Item::Background { x, y, w, h, color } => {
                let rect = [x, y, w, h].map(f64::from);
                draw_fill(&extracted_slots, &mut placed, rect, color, &mut drawables)?;
            }
            // `Item` is non-exhaustive: a drawable kind added upstream
            // must be drawn, not skipped, so refuse the equation rather
            // than return a display list missing part of it.
            ref other => {
                return Err(MathError::Unsupported(format!(
                    "the layout engine returned a drawable this crate does not draw: {other:?}"
                )));
            }
        }
    }

    Ok(Typeset {
        units_per_em: face.units_per_em(),
        width: f64::from(laid_out.width),
        ascent: f64::from(laid_out.ascent),
        descent: f64::from(laid_out.descent),
        last_line_width: f64::from(laid_out.last_line_width),
        drawables,
        warnings,
    })
}

/// Typeset an OMML equation, the `<m:oMathPara>` a parsed deck keeps in
/// a run's properties, against `face`.
///
/// # Errors
///
/// The errors of [`crate::omml_to_mathml`] for the conversion and those
/// of [`typeset_mathml_with`] for the layout.
pub fn typeset_omml_with(
    omml: &str,
    options: TypesetOptions,
    face: &MathFace,
) -> Result<Typeset, MathError> {
    let mathml = crate::omml_to_mathml(omml)?;
    hand_broken_limit(&mathml)?;
    typeset_mathml_with(&mathml, options, face)
}

/// The most hand breaks a displayed equation PowerPoint draws holds.
const MAX_HAND_BREAKS: usize = 100;
/// The operator count from which PowerPoint draws no hand-broken displayed equation.
const HAND_BROKEN_OPERATORS: usize = 200;

/// Refuses a displayed equation broken by hand past what PowerPoint 16.114 draws: more than
/// 100 breaks, or 200 operators or more with any break. PowerPoint drew equations of 101
/// lines and of 199 operators on two lines, and nothing at all, not even the fallback, for
/// 102 lines or 200 operators (`testing/powerpoint-probes/text-gaps`, `math-breaks`,
/// `math-members`, `math-limit`); an equation with no hand break breaks by itself at any
/// length. The bounds are measured; some equations under
/// both bounds also drew nothing there (60 and 67 lines of two terms, 50 of three) while
/// others as long drew (50 lines of two terms, 30 of three, 10 of eleven), and no count of
/// lines, operators and letters measured separates them, so those are drawn here.
///
/// # Errors
///
/// [`MathError::PastLimit`] for such an equation.
pub(crate) fn hand_broken_limit(mathml: &str) -> Result<(), MathError> {
    let Ok(document) = Document::parse(mathml) else {
        return Ok(());
    };
    let root = document.root_element();
    if root.attribute("display") != Some("block") {
        return Ok(());
    }
    let mut breaks = 0;
    let mut operators = 0;
    for node in root.descendants().filter(Node::is_element) {
        match node.tag_name().name() {
            "mspace" if node.attribute("linebreak") == Some("newline") => breaks += 1,
            "mo" => operators += 1,
            _ => {}
        }
    }
    if breaks > MAX_HAND_BREAKS || (breaks > 0 && operators >= HAND_BROKEN_OPERATORS) {
        return Err(MathError::PastLimit(format!(
            "{breaks} hand breaks and {operators} operators"
        )));
    }
    Ok(())
}

/// A parser warning in words.
fn describe_warning(warning: &Warning) -> String {
    match warning {
        Warning::UnknownElement { element } => format!("unknown element <{element}>"),
        Warning::InvalidStructure { element, detail } => {
            format!("<{element}>: {detail}")
        }
    }
}

/// Format a coordinate the same way on every platform.
///
/// Rendering is deterministic, so a coordinate may not be formatted by
/// anything that varies with locale or with the host's float printing.
/// Three decimals is finer than a point of a rendered slide and rounds
/// `-0` to `0`, so two runs that differ only in sign of zero agree.
pub(crate) fn coord(value: f64) -> String {
    decimals(value, 3)
}

/// Format a scale factor the same way on every platform, to seven
/// decimals: a factor multiplies a glyph's outline coordinates, which
/// run to a few thousand font units, so its error is that many times
/// larger than a coordinate's.
fn fine(value: f64) -> String {
    decimals(value, 7)
}

/// `value` rounded to `places` decimals, with trailing zeros, a trailing
/// point and the sign of zero dropped.
fn decimals(value: f64, places: u8) -> String {
    let factor = det_powi(10.0, i32::from(places));
    let rounded = (value * factor).round() / factor;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    let mut s = format!("{rounded:.*}", usize::from(places));
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

#[cfg(test)]
mod layout_rules;

#[cfg(test)]
pub(crate) mod test_sizes;
#[cfg(test)]
mod tests;
