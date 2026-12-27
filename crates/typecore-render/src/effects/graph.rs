//! A filter graph built primitive by primitive, and the pieces TypeSlides
//! 1's effects share: a disc dilation, a disc erosion, an alpha painted in a
//! colour.

use std::f64::consts::TAU;

use typecore_color::ResolvedColor;
use typecore_draw::{
    ColorMatrix, CompositeOp, Fill, FillRule, Input, Item, MorphologyOp, Paint, Path, PathItem,
    Primitive, Rect, Transfer,
};

use crate::error::RenderError;

/// `v` rounded to a hundredth, SlideGlance 1's per-effect rounding.
pub fn round_2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// `v` to three decimals, a negative zero written as zero.
pub fn round_3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

/// `v` rounded to a ten-thousandth.
pub fn round_4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

/// The primitives of a filter, each reading results before it.
#[derive(Debug, Default)]
pub struct Graph {
    pub primitives: Vec<Primitive>,
}

impl Graph {
    /// Adds `primitive` and returns its result as an input.
    pub fn push(&mut self, primitive: Primitive) -> Input {
        self.primitives.push(primitive);
        Input::Result(self.primitives.len() - 1)
    }

    /// `input`'s alpha as black of that alpha.
    pub fn alpha_of(&mut self, input: Input) -> Input {
        let mut m = [0.0; 20];
        m[18] = 1.0;
        self.push(Primitive::ColorMatrix {
            input,
            matrix: ColorMatrix::Matrix(Box::new(m)),
        })
    }

    pub fn blur(&mut self, input: Input, deviation: f64) -> Input {
        self.push(Primitive::GaussianBlur {
            input,
            std_dev_x: deviation,
            std_dev_y: deviation,
        })
    }

    pub fn offset(&mut self, input: Input, dx: f64, dy: f64) -> Input {
        self.push(Primitive::Offset { input, dx, dy })
    }

    pub fn flood(&mut self, color: ResolvedColor) -> Input {
        self.push(Primitive::Flood { color })
    }

    pub fn composite(&mut self, input: Input, input2: Input, op: CompositeOp) -> Input {
        self.push(Primitive::Composite { input, input2, op })
    }

    pub fn merge(&mut self, inputs: Vec<Input>) -> Input {
        self.push(Primitive::Merge { inputs })
    }

    /// `input` with its alpha mapped by `alpha`, colour unchanged.
    pub fn alpha_map(&mut self, input: Input, alpha: Transfer) -> Input {
        self.push(Primitive::ComponentTransfer {
            input,
            r: Transfer::Identity,
            g: Transfer::Identity,
            b: Transfer::Identity,
            a: alpha,
        })
    }

    /// `input`'s alpha painted in `color`, blurred by `blur` px and offset by
    /// `(dx, dy)`: a shadow or a glow cast by `input`.
    pub fn coloured_alpha(
        &mut self,
        input: Input,
        blur: f64,
        (dx, dy): (f64, f64),
        color: ResolvedColor,
    ) -> Input {
        let mut current = self.alpha_of(input);
        if blur > 0.0 {
            current = self.blur(current, round_2(blur));
        }
        if dx != 0.0 || dy != 0.0 {
            current = self.offset(current, round_2(dx), round_2(dy));
        }
        let flood = self.flood(color);
        self.composite(flood, current, CompositeOp::In)
    }

    /// The alpha of `input` dilated by a disc of `radius` px: the input
    /// merged with copies of itself moved to [`ROUND_DILATION_POINTS`] points
    /// on the circle of that radius and on the circle of half of it, the
    /// inner ring filling what a mark narrower than the circle's diameter
    /// leaves open.
    ///
    /// A glow spreads as far from an edge at every angle: PowerPoint 16.113.2
    /// drew an area's 10 pt glow as far out from its sloped top edges
    /// (normals 32 to 38 degrees off the horizontal, half strength 7 px out)
    /// as from a vertical side (6.5 px). A morphology dilates by a square,
    /// which pushes an edge whose normal is at angle `a` out by
    /// `|cos a| + |sin a|` of its radius, 1.38 of it at 32 degrees, and so
    /// reached 2 px further on every slope.
    pub fn round_dilation(&mut self, input: Input, radius: f64) -> Input {
        let mut nodes = vec![input];
        for reach in [radius, radius / 2.0] {
            for k in 0..ROUND_DILATION_POINTS {
                let angle = TAU * f64::from(k) / f64::from(ROUND_DILATION_POINTS);
                nodes.push(self.offset(
                    input,
                    round_3(reach * libm::cos(angle)),
                    round_3(reach * libm::sin(angle)),
                ));
            }
        }
        self.merge(nodes)
    }

    /// Every pixel `input` paints at all, opaque.
    pub fn painted(&mut self, input: Input) -> Input {
        let mut table = vec![1.0; 20];
        table[0] = 0.0;
        self.alpha_map(input, Transfer::Discrete(table))
    }

    /// The silhouette of the source, whose alpha is `input`, painted at `opacity` or more. Its edge
    /// keeps the share the outline covers of each pixel, which [`Graph::painted`] takes for the
    /// whole pixel.
    pub fn silhouette(&mut self, input: Input, opacity: f64) -> Input {
        if opacity >= 1.0 {
            return input;
        }
        let whole = Transfer::Linear {
            slope: round_4(1.0 / opacity),
            intercept: 0.0,
        };
        self.alpha_map(input, whole)
    }

    /// The silhouette of the source eroded by a disc of radius `erode` px.
    ///
    /// A morphology erodes only by a rectangle. Eroding by a square pointed
    /// the ends of a soft-edged ellipse where PowerPoint 16.113.2 kept them
    /// round, and a depth read from a blur rounded a rectangle's corners
    /// where PowerPoint kept them square; a disc does neither. Eroding by a
    /// union of rectangles is eroding by each and keeping what all of them
    /// keep, so the [`SOFT_EDGE_KERNELS`] erosions are multiplied together.
    pub fn disc_erosion(&mut self, input: Input, erode: f64) -> Input {
        let cores: Vec<Input> = SOFT_EDGE_KERNELS
            .iter()
            .map(|(a, b)| {
                self.push(Primitive::Morphology {
                    input,
                    op: MorphologyOp::Erode,
                    radius_x: round_2(erode * a),
                    radius_y: round_2(erode * b),
                })
            })
            .collect();
        let mut current = cores[0];
        for core in &cores[1..] {
            current = self.composite(current, *core, CompositeOp::In);
        }
        current
    }

    /// An image of the box `(0, 0, w, h)` painted with `paint`, standing for
    /// SVG's flood or image cut to a subregion.
    pub fn box_image(&mut self, w: f64, h: f64, paint: Paint) -> Result<Input, RenderError> {
        let rect = PathItem::filled(
            Path::rect(Rect::new(0.0, 0.0, w, h))?,
            Fill {
                paint,
                rule: FillRule::NonZero,
            },
        );
        Ok(self.push(Primitive::Image {
            items: vec![Item::Path(rect)],
        }))
    }
}

/// How many points on the circle [`Graph::round_dilation`] moves its input
/// to. Sixteen leave a gap of 11.25 degrees between neighbours, so an edge at
/// any angle is pushed out at least `cos(11.25 deg)`, 98.1% of the radius.
const ROUND_DILATION_POINTS: u32 = 16;

/// The rectangles, as half-widths and half-heights over the erosion's
/// radius, whose union stands in for the disc a soft edge erodes by: each
/// has its corner on the circle, at 11.25, 33.75, 56.25 and 78.75 degrees.
const SOFT_EDGE_KERNELS: [(f64, f64); 4] = [
    (0.981, 0.195),
    (0.831, 0.556),
    (0.556, 0.831),
    (0.195, 0.981),
];
