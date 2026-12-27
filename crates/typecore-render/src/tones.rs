//! The colours of output that is not the document's own: what becomes of a colour in grey or in
//! black and white, and of the paint of a shape in a 3D scene, which takes its tone before the
//! scene lights it (PowerPoint 16.114, measured on what it prints).

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::resolve::AppliedLine;

use crate::spec::line::LineFill;
use crate::spec::{FillSpec, GradientSpec, OutlineSpec, Paints, PatternSpec};
use crate::three_d::ThreeD;

/// What becomes of a colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// It stays.
    #[default]
    Keep,
    /// Its grey, the Rec. 709 luma of its sRGB values.
    Grey,
    /// Half way from its grey to white.
    Light,
    /// Its grey turned about the middle.
    Inverse,
    /// One grey whatever it is.
    Fixed(u8),
}

/// The Rec. 709 luma of `rgb`, unrounded.
#[must_use]
pub fn luma(rgb: Rgb) -> f64 {
    0.2126 * f64::from(rgb.r) + 0.7152 * f64::from(rgb.g) + 0.0722 * f64::from(rgb.b)
}

impl Tone {
    /// `color` in this tone, its alpha kept.
    #[must_use]
    pub fn of(self, color: ResolvedColor) -> ResolvedColor {
        let l = luma(color.rgb);
        let v = match self {
            Tone::Keep => return color,
            Tone::Grey => l,
            Tone::Light => (l + 255.0) / 2.0,
            Tone::Inverse => 255.0 - l,
            Tone::Fixed(v) => f64::from(v),
        };
        // Within 0 to 255 by construction.
        let v = v.round().clamp(0.0, 255.0) as u8;
        ResolvedColor::new(Rgb::new(v, v, v), color.alpha)
    }

    fn gradient(self, gradient: &mut GradientSpec) {
        for stop in &mut gradient.stops {
            stop.color = self.of(stop.color);
        }
    }

    fn pattern(self, pattern: &mut PatternSpec) {
        pattern.foreground = self.of(pattern.foreground);
        pattern.background = self.of(pattern.background);
    }
}

/// The tones of a shape a 3D scene lights: its paint is replaced and the scene lights what it
/// became, so a white shape keeps the shades of its bevel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaisedTones {
    pub fill: Tone,
    pub line: Tone,
    /// The sides of an extrusion and the contour.
    pub side: Tone,
    /// Whether a shape that states no line is outlined, in the tone of a line made of black.
    pub outlined: bool,
}

impl RaisedTones {
    /// `fill` in the tone of a fill; a picture stays, toned once it is drawn.
    pub(crate) fn fill(&self, mut fill: FillSpec) -> FillSpec {
        match &mut fill {
            FillSpec::Solid(color) => *color = self.fill.of(*color),
            FillSpec::Gradient(gradient) => self.fill.gradient(gradient),
            FillSpec::Pattern(pattern) => self.fill.pattern(pattern),
            FillSpec::None | FillSpec::Unsupported(_) | FillSpec::Picture(_) => {}
        }
        fill
    }

    /// `outline`, the one `line` states, in the tone of a line.
    pub(crate) fn outline(
        &self,
        outline: Option<OutlineSpec>,
        line: &AppliedLine<'_>,
    ) -> Option<OutlineSpec> {
        let Some(mut outline) = outline else {
            let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
            let paint = || Paints::painted(line, LineFill::Solid(self.line.of(black)));
            return self.outlined.then(paint);
        };
        match &mut outline.fill {
            LineFill::Solid(color) => *color = self.line.of(*color),
            LineFill::Gradient(gradient) => self.line.gradient(gradient),
            LineFill::Pattern(pattern) => self.line.pattern(pattern),
        }
        Some(outline)
    }

    /// The colours `three_d` states in the tone of a side.
    pub(crate) fn scene(&self, three_d: &mut ThreeD) {
        let shape = &mut three_d.shape;
        for color in [&mut shape.extrusion_color, &mut shape.contour_color] {
            *color = color.map(|c| self.side.of(c));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORANGE: ResolvedColor = ResolvedColor {
        rgb: Rgb {
            r: 0xED,
            g: 0x7D,
            b: 0x31,
        },
        alpha: 0.5,
    };

    #[test]
    fn a_tone_keeps_the_alpha_and_makes_a_grey() {
        let grey = |tone: Tone| {
            let color = tone.of(ORANGE);
            assert!((color.alpha - 0.5).abs() < 1e-9);
            assert!(color.rgb.r == color.rgb.g && color.rgb.g == color.rgb.b);
            color.rgb.r
        };
        assert_eq!(grey(Tone::Grey), 143);
        assert_eq!(grey(Tone::Light), 199);
        assert_eq!(grey(Tone::Inverse), 112);
        assert_eq!(grey(Tone::Fixed(255)), 255);
        assert_eq!(Tone::Keep.of(ORANGE), ORANGE);
    }

    #[test]
    fn a_shape_without_a_line_is_outlined_where_its_mode_asks() {
        let tones = |outlined| RaisedTones {
            fill: Tone::Fixed(255),
            line: Tone::Fixed(0),
            side: Tone::Fixed(0),
            outlined,
        };
        let unlined = AppliedLine {
            width: None,
            fill: None,
            dash: None,
            join: None,
            cap: None,
            compound: None,
            alignment: None,
            head_end: None,
            tail_end: None,
        };
        assert_eq!(tones(false).outline(None, &unlined), None);
        let line = tones(true).outline(None, &unlined).expect("a line");
        let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
        assert_eq!(line.fill, LineFill::Solid(black));
        assert!((line.width - 1.0).abs() < 1e-9, "0.75 pt is a pixel");
        let white = tones(true).fill(FillSpec::Solid(ORANGE));
        let half = ResolvedColor::new(Rgb::new(255, 255, 255), 0.5);
        assert_eq!(white, FillSpec::Solid(half));
    }
}
