//! Filters: the graph of image operations shadows, glows, soft edges, blurs
//! and picture recolouring are drawn with.
//!
//! A filter is a list of primitives, each reading the group's own drawing
//! ([`Input::SourceGraphic`]), its alpha ([`Input::SourceAlpha`]) or the
//! result of a primitive before it, as SVG's filter primitives do. The
//! last primitive's result is what the group draws. Effects are carried as
//! this graph rather than as named effects, so the SVG backend writes it
//! unchanged and the raster and PDF backends decide each primitive alone.

use slideglance_color::ResolvedColor;

mod ops;

pub use ops::{BlendMode, ColorMatrix, CompositeOp, MorphologyOp, Transfer};

use crate::error::{DrawError, finite, non_negative};
use crate::geom::Rect;
use crate::item::Item;
use ops::check_transfer;

/// What a filter primitive reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The group's drawing, before the filter.
    SourceGraphic,
    /// The alpha of the group's drawing, as black of that alpha.
    SourceAlpha,
    /// The result of the primitive at this index, which lies before the reader.
    Result(usize),
}

/// One operation of a filter.
#[derive(Clone, Debug, PartialEq)]
pub enum Primitive {
    /// A Gaussian blur with a standard deviation per axis, in px.
    GaussianBlur {
        /// What is blurred.
        input: Input,
        /// The deviation along x.
        std_dev_x: f64,
        /// The deviation along y.
        std_dev_y: f64,
    },
    /// The input moved by `dx`, `dy` px.
    Offset {
        /// What is moved.
        input: Input,
        /// The move along x.
        dx: f64,
        /// The move along y.
        dy: f64,
    },
    /// A colour filling the primitive's subregion, or the filter region.
    Flood {
        /// The colour, its alpha the flood's opacity.
        color: ResolvedColor,
    },
    /// Two images combined by a Porter-Duff operator.
    Composite {
        /// The first image.
        input: Input,
        /// The second image.
        input2: Input,
        /// How they combine.
        op: CompositeOp,
    },
    /// Two images' colours mixed, `input` on top.
    Blend {
        /// The top image.
        input: Input,
        /// The bottom image.
        input2: Input,
        /// How the colours mix.
        mode: BlendMode,
    },
    /// Images drawn one over another, the first at the bottom.
    Merge {
        /// The images, bottom first.
        inputs: Vec<Input>,
    },
    /// The input's colours through a matrix.
    ColorMatrix {
        /// What is recoloured.
        input: Input,
        /// The matrix.
        matrix: ColorMatrix,
    },
    /// Each channel of the input through its own function.
    ComponentTransfer {
        /// What is mapped.
        input: Input,
        /// The red channel's function.
        r: Transfer,
        /// The green channel's function.
        g: Transfer,
        /// The blue channel's function.
        b: Transfer,
        /// The alpha channel's function.
        a: Transfer,
    },
    /// Shapes grown or shrunk by a radius per axis, in px.
    Morphology {
        /// What is grown or shrunk.
        input: Input,
        /// Grow or shrink.
        op: MorphologyOp,
        /// The radius along x.
        radius_x: f64,
        /// The radius along y.
        radius_y: f64,
    },
    /// Items drawn as an image, in the group's user space (SVG's `feImage`
    /// naming an element).
    Image {
        /// What is drawn.
        items: Vec<Item>,
    },
}

impl Primitive {
    /// Every input the primitive reads.
    #[must_use]
    pub fn inputs(&self) -> Vec<Input> {
        match self {
            Self::GaussianBlur { input, .. }
            | Self::Offset { input, .. }
            | Self::ColorMatrix { input, .. }
            | Self::ComponentTransfer { input, .. }
            | Self::Morphology { input, .. } => vec![*input],
            Self::Composite { input, input2, .. } | Self::Blend { input, input2, .. } => {
                vec![*input, *input2]
            }
            Self::Merge { inputs } => inputs.clone(),
            Self::Flood { .. } | Self::Image { .. } => Vec::new(),
        }
    }

    /// `Ok` when the primitive's own numbers hold.
    fn check(&self) -> Result<(), DrawError> {
        match self {
            Self::GaussianBlur {
                std_dev_x,
                std_dev_y,
                ..
            } => {
                non_negative(*std_dev_x, "a blur's deviation")?;
                non_negative(*std_dev_y, "a blur's deviation")?;
            }
            Self::Offset { dx, dy, .. } => {
                finite(*dx, "an offset")?;
                finite(*dy, "an offset")?;
            }
            Self::Flood { color } => {
                if !(0.0..=1.0).contains(&color.alpha) {
                    return Err(DrawError::OpacityOutOfRange(color.alpha));
                }
            }
            Self::Composite {
                op: CompositeOp::Arithmetic { k1, k2, k3, k4 },
                ..
            } => {
                for k in [k1, k2, k3, k4] {
                    finite(*k, "an arithmetic factor")?;
                }
            }
            Self::Merge { inputs } if inputs.is_empty() => {
                return Err(DrawError::EmptyList("a merge"));
            }
            Self::ColorMatrix { matrix, .. } => match matrix {
                ColorMatrix::Matrix(values) => {
                    for v in values.iter() {
                        finite(*v, "a colour matrix entry")?;
                    }
                }
                ColorMatrix::Saturate(v) | ColorMatrix::HueRotate(v) => {
                    finite(*v, "a colour matrix factor")?;
                }
                ColorMatrix::LuminanceToAlpha => {}
            },
            Self::ComponentTransfer { r, g, b, a, .. } => {
                for f in [r, g, b, a] {
                    check_transfer(f)?;
                }
            }
            Self::Morphology {
                radius_x, radius_y, ..
            } => {
                non_negative(*radius_x, "a morphology radius")?;
                non_negative(*radius_y, "a morphology radius")?;
            }
            Self::Composite { .. }
            | Self::Blend { .. }
            | Self::Merge { .. }
            | Self::Image { .. } => {}
        }
        Ok(())
    }
}

/// The colour space a filter's primitives compute in (SVG's
/// `color-interpolation-filters`).
///
/// Blurs, composites, blends, merges, colour matrices, component transfers
/// and morphology read and write channel values in this space: a backend
/// converts each input into it and the result back to sRGB. A flood's
/// colour is stated in sRGB and converted like an input. SlideGlance 1 sets
/// `sRGB` on 11 of its 29 filters (shadows and glows whose colour must stay
/// the colour the deck names) and leaves the rest at SVG's default, so both
/// are in use and the choice is the filter's, never the backend's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterSpace {
    /// Linear light, SVG's default: a 50 % blur of black over white is
    /// lighter than in sRGB.
    #[default]
    LinearRgb,
    /// The gamma-encoded values the colours are stated in.
    Srgb,
}

/// A filter: a region and the primitives drawn in it, in order.
///
/// Invariants, checked by [`Filter::new`]: the region covers some area, at
/// least one primitive, every primitive's numbers finite and in range, and
/// every [`Input::Result`] naming a primitive before the reader, so the
/// graph has no cycle and every result exists when it is read.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    region: Rect,
    primitives: Vec<Primitive>,
    space: FilterSpace,
}

impl Filter {
    /// The filter drawing `primitives` in `region`, a rectangle in the
    /// filtered group's user space past which nothing the filter makes is
    /// drawn, computing in [`FilterSpace::LinearRgb`] as SVG does.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoArea`], [`DrawError::EmptyFilter`],
    /// [`DrawError::FilterForwardReference`] or a primitive's own error
    /// when an invariant does not hold.
    pub fn new(region: Rect, primitives: Vec<Primitive>) -> Result<Self, DrawError> {
        if !region.has_area() {
            return Err(DrawError::NoArea("a filter region"));
        }
        if primitives.is_empty() {
            return Err(DrawError::EmptyFilter);
        }
        for (index, primitive) in primitives.iter().enumerate() {
            primitive.check()?;
            for input in primitive.inputs() {
                if let Input::Result(read) = input
                    && read >= index
                {
                    return Err(DrawError::FilterForwardReference {
                        primitive: index,
                        input: read,
                    });
                }
            }
        }
        Ok(Self {
            region,
            primitives,
            space: FilterSpace::default(),
        })
    }

    /// The region, in the filtered group's user space.
    #[must_use]
    pub fn region(&self) -> Rect {
        self.region
    }

    /// The primitives, in order; the last one's result is drawn.
    #[must_use]
    pub fn primitives(&self) -> &[Primitive] {
        &self.primitives
    }

    /// The colour space the primitives compute in.
    #[must_use]
    pub fn space(&self) -> FilterSpace {
        self.space
    }

    /// The filter computing in `space`.
    #[must_use]
    pub fn with_space(mut self, space: FilterSpace) -> Self {
        self.space = space;
        self
    }
}

#[cfg(test)]
mod tests {
    use slideglance_color::Rgb;

    use super::*;

    fn region() -> Rect {
        Rect::new(-10.0, -10.0, 120.0, 120.0)
    }

    /// The outer shadow SlideGlance 1 draws: blur the alpha, move it, flood
    /// a colour, keep the flood where the moved blur is, and merge the
    /// drawing over it.
    fn shadow() -> Vec<Primitive> {
        vec![
            Primitive::GaussianBlur {
                input: Input::SourceAlpha,
                std_dev_x: 2.0,
                std_dev_y: 2.0,
            },
            Primitive::Offset {
                input: Input::Result(0),
                dx: 3.0,
                dy: 3.0,
            },
            Primitive::Flood {
                color: ResolvedColor::new(Rgb::new(0, 0, 0), 0.4),
            },
            Primitive::Composite {
                input: Input::Result(2),
                input2: Input::Result(1),
                op: CompositeOp::In,
            },
            Primitive::Merge {
                inputs: vec![Input::Result(3), Input::SourceGraphic],
            },
        ]
    }

    #[test]
    fn a_shadow_graph_reads_only_results_before_each_primitive() {
        let filter = Filter::new(region(), shadow()).expect("valid");
        assert_eq!(filter.primitives().len(), 5);
    }

    #[test]
    fn a_filter_computes_in_linear_light_unless_it_names_srgb() {
        let filter = Filter::new(region(), shadow()).expect("valid");
        assert_eq!(filter.space(), FilterSpace::LinearRgb);
        let srgb = filter.clone().with_space(FilterSpace::Srgb);
        assert_eq!(srgb.space(), FilterSpace::Srgb);
        // The space is part of what the filter draws, so two filters that
        // differ only in it are different filters.
        assert_ne!(srgb, filter);
    }

    #[test]
    fn a_primitive_reading_itself_or_a_later_result_is_refused() {
        let mut graph = shadow();
        graph[1] = Primitive::Offset {
            input: Input::Result(1),
            dx: 0.0,
            dy: 0.0,
        };
        assert_eq!(
            Filter::new(region(), graph),
            Err(DrawError::FilterForwardReference {
                primitive: 1,
                input: 1
            })
        );
        // A merge, which reads many inputs, is checked on each of them.
        let mut graph = shadow();
        graph[4] = Primitive::Merge {
            inputs: vec![Input::SourceGraphic, Input::Result(7)],
        };
        assert_eq!(
            Filter::new(region(), graph),
            Err(DrawError::FilterForwardReference {
                primitive: 4,
                input: 7
            })
        );
    }

    #[test]
    fn the_second_input_of_a_composite_or_a_blend_is_checked_too() {
        let mut graph = shadow();
        graph[3] = Primitive::Composite {
            input: Input::Result(2),
            input2: Input::Result(3),
            op: CompositeOp::In,
        };
        assert_eq!(
            Filter::new(region(), graph),
            Err(DrawError::FilterForwardReference {
                primitive: 3,
                input: 3
            })
        );
        let blend = Primitive::Blend {
            input: Input::SourceGraphic,
            input2: Input::Result(1),
            mode: BlendMode::Multiply,
        };
        assert_eq!(
            Filter::new(region(), vec![blend]),
            Err(DrawError::FilterForwardReference {
                primitive: 0,
                input: 1
            })
        );
    }

    #[test]
    fn a_filter_has_a_region_and_a_primitive() {
        assert_eq!(
            Filter::new(region(), Vec::new()),
            Err(DrawError::EmptyFilter)
        );
        assert_eq!(
            Filter::new(Rect::new(0.0, 0.0, 0.0, 10.0), shadow()),
            Err(DrawError::NoArea("a filter region"))
        );
    }

    #[test]
    fn each_primitive_checks_its_own_numbers() {
        let one = |p: Primitive| Filter::new(region(), vec![p]);
        assert!(
            one(Primitive::GaussianBlur {
                input: Input::SourceGraphic,
                std_dev_x: -1.0,
                std_dev_y: 0.0,
            })
            .is_err()
        );
        assert!(one(Primitive::Merge { inputs: Vec::new() }).is_err());
        assert!(
            one(Primitive::ComponentTransfer {
                input: Input::SourceGraphic,
                r: Transfer::Identity,
                g: Transfer::Identity,
                b: Transfer::Identity,
                a: Transfer::Table(Vec::new()),
            })
            .is_err()
        );
        assert!(
            one(Primitive::Flood {
                color: ResolvedColor::new(Rgb::new(0, 0, 0), 2.0),
            })
            .is_err()
        );
        assert!(
            one(Primitive::ColorMatrix {
                input: Input::SourceGraphic,
                matrix: ColorMatrix::Saturate(f64::NAN),
            })
            .is_err()
        );
        assert!(
            one(Primitive::Morphology {
                input: Input::SourceAlpha,
                op: MorphologyOp::Dilate,
                radius_x: 2.0,
                radius_y: 2.0,
            })
            .is_ok()
        );
    }
}
