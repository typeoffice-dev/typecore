//! Outline commands and their SVG form.

use super::*;

/// One command of a glyph outline placed on the page, in px with `y`
/// growing down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineCommand {
    /// Start a contour at `x`, `y`.
    MoveTo(f64, f64),
    /// A line to `x`, `y`.
    LineTo(f64, f64),
    /// A quadratic curve through the control point (the first pair) to
    /// the end point (the second pair), as TrueType outlines state curves.
    QuadTo(f64, f64, f64, f64),
    /// A cubic curve through two control points to the end point, as CFF
    /// outlines state curves.
    CubicTo(f64, f64, f64, f64, f64, f64),
    /// Close the contour.
    Close,
}

/// `outline` as SVG path data, each coordinate written with
/// `decimal_places` decimals: `M` and `L` with one pair, `Q` with two,
/// `C` with three, `Z` closing, separated by spaces.
#[must_use]
pub fn outline_to_svg_path(outline: &[OutlineCommand], decimal_places: u8) -> String {
    let places = usize::from(decimal_places);
    let mut out = String::new();
    for command in outline {
        let (letter, coords): (char, &[f64]) = match command {
            OutlineCommand::MoveTo(x, y) | OutlineCommand::LineTo(x, y) => {
                let letter = if matches!(command, OutlineCommand::MoveTo(..)) {
                    'M'
                } else {
                    'L'
                };
                (letter, &[*x, *y])
            }
            OutlineCommand::QuadTo(cx, cy, x, y) => ('Q', &[*cx, *cy, *x, *y]),
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                ('C', &[*c1x, *c1y, *c2x, *c2y, *x, *y])
            }
            OutlineCommand::Close => ('Z', &[]),
        };
        if !out.is_empty() {
            out.push(' ');
        }
        out.push(letter);
        for (i, value) in coords.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let _ = write!(&mut out, "{value:.places$}");
        }
    }
    out
}

/// `ttf-parser` [`OutlineBuilder`] that collects a glyph's outline as
/// [`OutlineCommand`]s.
///
/// Coordinates are scaled and translated using the active origin (set
/// per glyph by [`glyphs_to_outline`]) and y is flipped so the outline
/// stands upright on a page whose y grows down.
pub(super) struct OutlineCollector {
    pub(super) commands: Vec<OutlineCommand>,
    origin_x: f64,
    origin_y: f64,
    scale: f64,
}

impl OutlineCollector {
    pub(super) fn new() -> Self {
        Self {
            commands: Vec::new(),
            origin_x: 0.0,
            origin_y: 0.0,
            scale: 1.0,
        }
    }

    pub(super) fn set_origin(&mut self, x: f64, y: f64, scale: f64) {
        self.origin_x = x;
        self.origin_y = y;
        self.scale = scale;
    }

    fn xform_x(&self, glyph_x: f32) -> f64 {
        self.origin_x + f64::from(glyph_x) * self.scale
    }

    /// Glyph y axis points up in font space; the page's y axis points
    /// down. Subtract from the baseline origin so positive glyph y becomes
    /// upward on the page.
    fn xform_y(&self, glyph_y: f32) -> f64 {
        self.origin_y - f64::from(glyph_y) * self.scale
    }
}

impl OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        let command = OutlineCommand::MoveTo(self.xform_x(x), self.xform_y(y));
        self.commands.push(command);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let command = OutlineCommand::LineTo(self.xform_x(x), self.xform_y(y));
        self.commands.push(command);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let command = OutlineCommand::QuadTo(
            self.xform_x(cx),
            self.xform_y(cy),
            self.xform_x(x),
            self.xform_y(y),
        );
        self.commands.push(command);
    }

    #[allow(clippy::similar_names)] // cx1/cy1/cx2/cy2 are the OpenType
    // cubic-Bézier control-point names;
    // renaming them obscures parity with
    // the ttf-parser callback signature.
    fn curve_to(&mut self, cx1: f32, cy1: f32, cx2: f32, cy2: f32, x: f32, y: f32) {
        let command = OutlineCommand::CubicTo(
            self.xform_x(cx1),
            self.xform_y(cy1),
            self.xform_x(cx2),
            self.xform_y(cy2),
            self.xform_x(x),
            self.xform_y(y),
        );
        self.commands.push(command);
    }

    fn close(&mut self) {
        self.commands.push(OutlineCommand::Close);
    }
}
