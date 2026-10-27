//! Primitives computed together rather than one plane after another.
//!
//! An offset read only by merges in its own colour space, over the whole buffer,
//! is not made: each merge draws its input moved instead, and the input is kept
//! as long as the offset would have been. A glow's dilation merges dozens of such
//! offsets. A result whose colour channels are all zero (the source alpha, its
//! moves, merges and box blurs, and a colour matrix giving no colour) is merged
//! and blurred by its alpha alone. Both give the pixels the primitives one by one
//! give.

use std::borrow::Cow;

use slideglance_draw::{ColorMatrix, Filter, Input, Primitive};

use super::ops;
use super::parallel;
use super::plane::Plane;
use super::pool;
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
                Primitive::Offset { input, .. } | Primitive::GaussianBlur { input, .. } => {
                    input_bare(input)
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

    /// True when `input`'s colour channels are all zero.
    pub(crate) fn is_bare(&self, input: &Input) -> bool {
        match input {
            Input::SourceAlpha => true,
            Input::Result(j) => self.bare[*j],
            Input::SourceGraphic => false,
        }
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
        let spans = need.results[i].spans();
        let layers: Vec<(Input, isize, isize)> = inputs
            .iter()
            .map(|input| match input {
                Input::Result(j) => self.moved[*j].unwrap_or((*input, 0, 0)),
                _ => (*input, 0, 0),
            })
            .collect();
        if !self.bare[i] {
            let planes: Vec<(Cow<'_, Plane>, isize, isize)> = layers
                .iter()
                .map(|(input, dx, dy)| (read(*input), *dx, *dy))
                .collect();
            let refs: Vec<(&Plane, isize, isize)> = planes
                .iter()
                .map(|(p, dx, dy)| (p.as_ref(), *dx, *dy))
                .collect();
            return ops::merge(w, h, &refs, &spans);
        }
        // Each input's alpha taken once, however many layers move it, where it is needed.
        let mut alphas: Vec<(Input, Vec<f32>)> = Vec::new();
        for (input, _, _) in &layers {
            if !alphas.iter().any(|(a, _)| a == input) {
                let plane = read(*input);
                let read_spans = match input {
                    Input::Result(j) => need.results[*j].spans(),
                    Input::SourceAlpha => need.alpha.spans(),
                    Input::SourceGraphic => need.graphic.spans(),
                };
                let alpha = parallel::generate_in(w * h, w, &read_spans, |k| plane.px[k][3]);
                alphas.push((*input, alpha));
            }
        }
        let refs: Vec<(&[f32], isize, isize)> = layers
            .iter()
            .filter_map(|(input, dx, dy)| {
                alphas
                    .iter()
                    .find(|(a, _)| a == input)
                    .map(|(_, a)| (a.as_slice(), *dx, *dy))
            })
            .collect();
        let alpha = ops::merge_alpha(w, h, &refs, &spans);
        drop(refs);
        for (_, a) in alphas {
            pool::give(a);
        }
        let out = Plane {
            width: w,
            height: h,
            px: parallel::generate_in(w * h, w, &spans, |k| [0.0, 0.0, 0.0, alpha[k]]),
        };
        pool::give(alpha);
        out
    }
}
