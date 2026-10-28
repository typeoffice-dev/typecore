//! Primitives computed together rather than one plane after another.
//!
//! An offset read only by merges in its own colour space, over the whole buffer,
//! is not made: each merge draws its input moved instead, and the input is kept
//! as long as the offset would have been. A glow's dilation merges dozens of such
//! offsets. A result whose colour channels are all zero (the source alpha, its
//! moves, merges, composites, morphologies and box blurs, and a colour matrix
//! giving no colour) is merged, grown or shrunk and blurred by its alpha alone. Both give the pixels the primitives one by one
//! give.

use std::borrow::Cow;

use slideglance_draw::{ColorMatrix, CompositeOp, Filter, Input, Primitive};

use super::blur;
use super::ops;
use super::plane::Plane;
use super::roi::Demand;

/// Which primitives of a filter are computed together.
pub(crate) struct Fusion {
    /// The results whose colour channels are all zero.
    bare: Vec<bool>,
    /// The offsets each merge reading them draws itself: the input and the move in
    /// whole pixels.
    moved: Vec<Option<(Input, isize, isize)>>,
}

impl Fusion {
    /// The fusion of `filter`, `readers[j]` being the primitives reading result `j`,
    /// lengths scaled by `(sx, sy)`; `last_read` is extended to keep a moved offset's
    /// input as long as the offset.
    pub(crate) fn of(
        filter: &Filter,
        readers: &[Vec<usize>],
        (sx, sy): (f64, f64),
        last_read: &mut [usize],
    ) -> Self {
        let primitives = filter.primitives();
        let mut bare = vec![false; primitives.len()];
        for (i, p) in primitives.iter().enumerate() {
            let input_bare = |input: &Input| match input {
                Input::SourceAlpha => true,
                Input::Result(j) => bare[*j],
                Input::SourceGraphic => false,
            };
            bare[i] = match p {
                Primitive::Offset { input, .. }
                | Primitive::GaussianBlur { input, .. }
                | Primitive::Morphology { input, .. } => input_bare(input),
                // Over, in, out, atop and xor weigh the inputs' channels, so zero colour
                // stays zero; arithmetic adds a constant.
                Primitive::Composite { input, input2, op } => {
                    !matches!(op, CompositeOp::Arithmetic { .. })
                        && input_bare(input)
                        && input_bare(input2)
                }
                Primitive::Merge { inputs } => !inputs.is_empty() && inputs.iter().all(input_bare),
                Primitive::ColorMatrix {
                    matrix: ColorMatrix::Matrix(m),
                    ..
                } => m[..15].iter().all(|v| *v == 0.0),
                _ => false,
            };
        }
        let mut moved = vec![None; primitives.len()];
        for (i, p) in primitives.iter().enumerate() {
            let Primitive::Offset { input, dx, dy } = p else {
                continue;
            };
            let merged_only = !readers[i].is_empty()
                && readers[i].iter().all(|&r| {
                    matches!(primitives[r], Primitive::Merge { .. })
                        && filter.space_of(r) == filter.space_of(i)
                });
            if merged_only && filter.subregion(i).is_none() {
                // Rounded as an offset rounds them.
                moved[i] = Some((
                    *input,
                    (dx * sx).round() as isize,
                    (dy * sy).round() as isize,
                ));
                if let Input::Result(j) = input {
                    last_read[*j] = last_read[*j].max(last_read[i]);
                }
            }
        }
        Self { bare, moved }
    }

    /// True when offset `i` is drawn by the merges reading it.
    pub(crate) fn is_moved(&self, i: usize) -> bool {
        self.moved[i].is_some()
    }

    /// Merge `i` of `inputs` on the tiles `need` asks of it, in a `w` by `h` buffer,
    /// `read` giving an input in the merge's colour space.
    pub(crate) fn merge<'a>(
        &self,
        i: usize,
        inputs: &[Input],
        need: &Demand,
        (w, h): (usize, usize),
        read: &dyn Fn(Input) -> Cow<'a, Plane>,
    ) -> Plane {
        let planes: Vec<(Cow<'_, Plane>, isize, isize)> = self
            .layers(inputs)
            .iter()
            .map(|(input, dx, dy)| (read(*input), *dx, *dy))
            .collect();
        let refs: Vec<(&Plane, isize, isize)> = planes
            .iter()
            .map(|(p, dx, dy)| (p.as_ref(), *dx, *dy))
            .collect();
        ops::merge(w, h, &refs, &need.results[i].spans())
    }

    /// A merge's layers: each input, or the input of a moved offset, and its move.
    fn layers(&self, inputs: &[Input]) -> Vec<(Input, isize, isize)> {
        inputs
            .iter()
            .map(|input| match input {
                Input::Result(j) => self.moved[*j].unwrap_or((*input, 0, 0)),
                _ => (*input, 0, 0),
            })
            .collect()
    }

    /// The alpha of primitive `p` (result `i`), whose colour channels are all zero, on
    /// the tiles `need` asks of it in a `w` by `h` buffer, lengths scaled by `scale`,
    /// `alpha` giving an input's alpha; `None` when `p` is not computed so (a blur that
    /// is not boxes, an arithmetic composite, any other primitive).
    pub(crate) fn alpha<'a>(
        &self,
        (i, p): (usize, &Primitive),
        filter: &Filter,
        need: &Demand,
        (w, h): (usize, usize),
        (sx, sy): (f64, f64),
        alpha: &dyn Fn(Input) -> Cow<'a, [f32]>,
    ) -> Option<Vec<f32>> {
        if !self.bare[i] {
            return None;
        }
        let roi = &need.results[i];
        match p {
            Primitive::GaussianBlur {
                input,
                std_dev_x,
                std_dev_y,
            } => blur::blur_alpha(
                &alpha(*input),
                (w, h),
                (std_dev_x * sx, std_dev_y * sy),
                filter.kind(),
            ),
            Primitive::Morphology {
                input,
                op,
                radius_x,
                radius_y,
            } => {
                let window = ops::morphology_window((*radius_x, *radius_y), (sx, sy), (w, h))?;
                Some(ops::morphology_alpha(
                    &alpha(*input),
                    (w, h),
                    *op,
                    window,
                    roi,
                ))
            }
            Primitive::Composite { input, input2, op } => {
                ops::composite_alpha(&alpha(*input), &alpha(*input2), *op, w, &roi.spans())
            }
            Primitive::Merge { inputs } => {
                let layers = self.layers(inputs);
                // Each input's alpha read once, however many layers move it.
                let mut alphas: Vec<(Input, Cow<'_, [f32]>)> = Vec::new();
                for (input, _, _) in &layers {
                    if !alphas.iter().any(|(a, _)| a == input) {
                        alphas.push((*input, alpha(*input)));
                    }
                }
                let refs: Vec<(&[f32], isize, isize)> = layers
                    .iter()
                    .filter_map(|(input, dx, dy)| {
                        alphas
                            .iter()
                            .find(|(a, _)| a == input)
                            .map(|(_, a)| (a.as_ref(), *dx, *dy))
                    })
                    .collect();
                Some(ops::merge_alpha(w, h, &refs, &roi.spans()))
            }
            _ => None,
        }
    }
}
