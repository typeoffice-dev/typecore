//! Filters: the graph of image operations shadows, glows, soft edges, blurs
//! and picture recolouring are drawn with.
//!
//! A filter is a list of primitives, each reading the group's own drawing
//! ([`Input::SourceGraphic`]), its alpha ([`Input::SourceAlpha`]) or the
//! result of a primitive before it, as SVG's filter primitives do. The
//! last primitive's result is what the group draws. Effects are carried as
//! this graph rather than as named effects, so the SVG backend writes it
//! unchanged and the raster and PDF backends decide each primitive alone.

use typecore_color::ResolvedColor;

mod check;
mod ops;

pub use ops::{
    BlendMode, Channel, ColorMatrix, CompositeOp, ConvolveEdge, Light, MorphologyOp, NoiseKind,
    Transfer,
};

use crate::error::{DrawError, finite, non_negative};
use crate::geom::Rect;
use crate::item::Item;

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
    /// Perlin noise, as SVG's `feTurbulence` states it, sampled at the group's user space
    /// coordinates.
    Turbulence {
        /// Sums of absolute or of signed octaves.
        kind: NoiseKind,
        /// The base frequency along x, per user space unit.
        base_frequency_x: f64,
        /// The base frequency along y, per user space unit.
        base_frequency_y: f64,
        /// How many octaves are summed, at most [`MAX_OCTAVES`].
        octaves: u32,
        /// The seed of the noise's random lattice.
        seed: i32,
        /// Whether the noise is made to tile at the primitive's subregion.
        stitch_tiles: bool,
    },
    /// The input's alpha as a height map lit by a light, matte (SVG's
    /// `feDiffuseLighting`); the result is opaque.
    DiffuseLighting {
        /// The height map.
        input: Input,
        /// The height of an opaque pixel.
        surface_scale: f64,
        /// The share of the light reflected.
        diffuse_constant: f64,
        /// The light's colour, stated in sRGB.
        color: ResolvedColor,
        /// The light.
        light: Light,
    },
    /// The input's alpha as a height map lit by a light, shiny (SVG's
    /// `feSpecularLighting`); each pixel's alpha is its brightest channel.
    SpecularLighting {
        /// The height map.
        input: Input,
        /// The height of an opaque pixel.
        surface_scale: f64,
        /// The share of the light reflected.
        specular_constant: f64,
        /// How shiny the surface is.
        specular_exponent: f64,
        /// The light's colour, stated in sRGB.
        color: ResolvedColor,
        /// The light.
        light: Light,
    },
    /// The input's pixels moved by a map's channels (SVG's `feDisplacementMap`).
    DisplacementMap {
        /// What is moved.
        input: Input,
        /// The map.
        input2: Input,
        /// The largest move, in user space units, for a channel's full range.
        scale: f64,
        /// The map's channel that moves along x.
        x_channel: Channel,
        /// The map's channel that moves along y.
        y_channel: Channel,
    },
    /// The input convolved with a kernel (SVG's `feConvolveMatrix`), in pixels.
    ConvolveMatrix {
        /// What is convolved.
        input: Input,
        /// The kernel's columns.
        order_x: u32,
        /// The kernel's rows.
        order_y: u32,
        /// The kernel, row by row, `order_x * order_y` entries, at most [`MAX_KERNEL`].
        kernel: Vec<f64>,
        /// What each sum is divided by; never zero.
        divisor: f64,
        /// What is added to each sum.
        bias: f64,
        /// The kernel column over the pixel computed.
        target_x: u32,
        /// The kernel row over the pixel computed.
        target_y: u32,
        /// What is read past the input's edge.
        edge: ConvolveEdge,
        /// Whether alpha is kept and colour convolved unpremultiplied.
        preserve_alpha: bool,
    },
    /// The input's subregion repeated across this primitive's (SVG's `feTile`).
    Tile {
        /// What is repeated, as far as its subregion reaches.
        input: Input,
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
            | Self::Morphology { input, .. }
            | Self::DiffuseLighting { input, .. }
            | Self::SpecularLighting { input, .. }
            | Self::ConvolveMatrix { input, .. }
            | Self::Tile { input } => vec![*input],
            Self::Composite { input, input2, .. }
            | Self::Blend { input, input2, .. }
            | Self::DisplacementMap { input, input2, .. } => {
                vec![*input, *input2]
            }
            Self::Merge { inputs } => inputs.clone(),
            Self::Flood { .. } | Self::Image { .. } | Self::Turbulence { .. } => Vec::new(),
        }
    }
}

/// The most octaves a noise sums, each computed at every pixel. An octave adds half of what the
/// one before it does, so all those past this one together add less than a hundredth of an 8-bit
/// level.
pub const MAX_OCTAVES: u32 = 16;

/// The most entries a convolution's kernel holds, each read at every pixel: 32 columns by 32 rows,
/// where drawing programs write 3 by 3 to 9 by 9.
pub const MAX_KERNEL: usize = 1024;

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
    /// Each primitive's subregion, past which its result is transparent; `None` for the
    /// region.
    subregions: Vec<Option<Rect>>,
    /// Each primitive's colour space; `None` for the filter's.
    spaces: Vec<Option<FilterSpace>>,
    kind: FilterKind,
}

/// Whose filter it is, which decides how some primitives are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilterKind {
    /// One of PowerPoint's own effects (a shadow, a glow, a soft edge): a Gaussian blur of 2
    /// pixels' deviation or more is three box blurs of the width Filter Effects 1 gives, some
    /// 6 % narrower than stated.
    #[default]
    Effect,
    /// An SVG picture's filter, drawn as PowerPoint 16.114 draws it
    /// (`testing/powerpoint-probes/frames-and-pictures`, decks `svg`, `svg-filters` and
    /// `svg-maps`): a Gaussian blur is a Gaussian kernel of the stated deviation (a 6 unit blur
    /// at 9.375 raster pixels a unit fits 56.4 pixels against 56.25 stated, where the
    /// specification's boxes give 53).
    SvgPicture,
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
        let count = primitives.len();
        Ok(Self {
            region,
            primitives,
            space: FilterSpace::default(),
            subregions: vec![None; count],
            spaces: vec![None; count],
            kind: FilterKind::default(),
        })
    }

    /// The filter with each primitive's subregion, a rectangle in the filtered group's user
    /// space, `None` standing for the region.
    ///
    /// # Errors
    ///
    /// [`DrawError::CountMismatch`] when there is not one entry a primitive, and
    /// [`DrawError::NotFinite`] or [`DrawError::Negative`] for a rectangle that is not one.
    pub fn with_subregions(mut self, subregions: Vec<Option<Rect>>) -> Result<Self, DrawError> {
        if subregions.len() != self.primitives.len() {
            return Err(DrawError::CountMismatch {
                what: "a filter's subregions",
                expected: self.primitives.len(),
                found: subregions.len(),
            });
        }
        for r in subregions.iter().flatten() {
            finite(r.x, "a filter subregion")?;
            finite(r.y, "a filter subregion")?;
            non_negative(r.width, "a filter subregion's width")?;
            non_negative(r.height, "a filter subregion's height")?;
        }
        self.subregions = subregions;
        Ok(self)
    }

    /// The filter with each primitive's colour space, `None` standing for the filter's.
    ///
    /// # Errors
    ///
    /// [`DrawError::CountMismatch`] when there is not one entry a primitive.
    pub fn with_primitive_spaces(
        mut self,
        spaces: Vec<Option<FilterSpace>>,
    ) -> Result<Self, DrawError> {
        if spaces.len() != self.primitives.len() {
            return Err(DrawError::CountMismatch {
                what: "a filter's colour spaces",
                expected: self.primitives.len(),
                found: spaces.len(),
            });
        }
        self.spaces = spaces;
        Ok(self)
    }

    /// The subregion primitive `index` states, in the filtered group's user space; `None`
    /// when it states none and the region bounds it.
    #[must_use]
    pub fn subregion(&self, index: usize) -> Option<Rect> {
        self.subregions.get(index).copied().flatten()
    }

    /// The colour space primitive `index` computes in.
    #[must_use]
    pub fn space_of(&self, index: usize) -> FilterSpace {
        self.spaces
            .get(index)
            .copied()
            .flatten()
            .unwrap_or(self.space)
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

    /// Whose filter it is.
    #[must_use]
    pub fn kind(&self) -> FilterKind {
        self.kind
    }

    /// The filter drawn as `kind`'s.
    #[must_use]
    pub fn with_kind(mut self, kind: FilterKind) -> Self {
        self.kind = kind;
        self
    }
}

#[cfg(test)]
mod tests;
