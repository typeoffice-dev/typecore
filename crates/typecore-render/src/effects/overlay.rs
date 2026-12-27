//! `a:fillOverlay`: one more fill painted over an element and mixed with its colours.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{ColorMatrix, CompositeOp, Input, Primitive, Transfer};

use super::chain::{ChainCx, blend_mode, fill_image};
use super::graph::Graph;
use super::spec::{Blend, FillOverlay};
use crate::error::RenderError;

/// The primitives of one `a:fillOverlay` over `base`; `None` with nothing
/// added for an overlay that paints nothing (a picture whose bytes the document
/// does not hold, a box with no area), which PowerPoint 16.113.4 for Mac
/// draws as nothing: a red box under a picture overlay with no blip, or one
/// naming a relationship the page does not hold, stayed red
/// (`testing/powerpoint-probes/fills-and-shadows`, `overlay-picture-no-blip`,
/// `overlay-picture-dangling`).
///
/// PowerPoint 16.114 lays an overlay over the whole silhouette at the overlay's own opacity,
/// whatever the opacity of the fill under it, a solid one as a gradient
/// (`testing/powerpoint-probes/overlay-blends`). `mult`, `screen`, `darken` and `lighten` are the
/// blend modes of those names; `over` is [`over`].
pub fn fill_overlay(
    g: &mut Graph,
    overlay: &FillOverlay,
    base: Input,
    cx: &mut ChainCx<'_>,
) -> Result<Option<Input>, RenderError> {
    let Some(paint) = fill_image(g, &overlay.fill, cx)? else {
        return Ok(None);
    };
    if overlay.blend != Blend::Over {
        let silhouette = g.silhouette(base, cx.opacity);
        let clipped = g.composite(paint, silhouette, CompositeOp::In);
        return Ok(Some(g.push(Primitive::Blend {
            input: clipped,
            input2: base,
            mode: blend_mode(overlay.blend),
        })));
    }
    if cx.opacity < 1.0 {
        let silhouette = g.silhouette(base, cx.opacity);
        let clipped = g.composite(paint, silhouette, CompositeOp::In);
        return Ok(Some(over(g, clipped, base)));
    }
    // The rule takes the colour of an opaque fill whole and the edges of the element afterwards, so
    // that a pixel the outline covers in part takes the colour of the ones beside it.
    let whole = g.painted(base);
    let clipped = g.composite(paint, whole, CompositeOp::In);
    let mixed = over(g, clipped, whole);
    Ok(Some(g.composite(mixed, base, CompositeOp::In)))
}

/// `overlay` over `fill` by the mode `over`.
///
/// With `p` and `s` a channel of the fill and of the overlay times their opacities `A` and `a`, the
/// result times its opacity `a + A - a A` is `2 p (1 - a + s) + s (1 - A)` where `p` is under a half
/// and `2 p - 1 + 2 s (1 - p)` elsewhere, and its opacity at most. That is within 2 levels of
/// PowerPoint 16.114 on 19 opaque fills under four solid overlays, and within 4 on three half
/// transparent ones (`testing/powerpoint-probes/overlay-blends`).
fn over(g: &mut Graph, overlay: Input, fill: Input) -> Input {
    let sum = |k1, k2, k3, k4| CompositeOp::Arithmetic { k1, k2, k3, k4 };
    let step = |low, high| {
        let steps = || Transfer::Discrete(vec![low, high]);
        (steps(), steps(), steps())
    };
    // Over black an image is opaque and its channels are the colour times the opacity.
    let black = g.flood(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0));
    let p = g.composite(fill, black, CompositeOp::Over);
    let s = g.composite(overlay, black, CompositeOp::Over);
    let fill_clear = g.push(clear_share(fill));
    let overlay_clear = g.push(clear_share(overlay));

    let room = g.composite(s, overlay_clear, sum(0.0, 1.0, 1.0, 0.0));
    let doubled = g.composite(p, room, sum(2.0, 0.0, 0.0, 0.0));
    let bare = g.composite(s, fill_clear, sum(1.0, 0.0, 0.0, 0.0));
    let dark = g.composite(doubled, bare, sum(0.0, 1.0, 1.0, 0.0));
    let bright = g.composite(p, s, sum(-2.0, 2.0, 2.0, -1.0));

    let mut where_the_fill_is = |(r, green, b)| {
        g.push(Primitive::ComponentTransfer {
            input: p,
            r,
            g: green,
            b,
            a: Transfer::Identity,
        })
    };
    let (is_dark, is_bright) = (
        where_the_fill_is(step(1.0, 0.0)),
        where_the_fill_is(step(0.0, 1.0)),
    );
    let dark = g.composite(dark, is_dark, sum(1.0, 0.0, 0.0, 0.0));
    let bright = g.composite(bright, is_bright, sum(1.0, 0.0, 0.0, 0.0));
    let mixed = g.composite(dark, bright, sum(0.0, 1.0, 1.0, 0.0));

    let covered = g.composite(overlay, fill, CompositeOp::Over);
    let clear = g.push(black_where_clear(covered));
    g.composite(mixed, clear, sum(0.0, 1.0, -1.0, 0.0))
}

/// The share of a pixel `input` leaves clear, as an opaque grey.
fn clear_share(input: Input) -> Primitive {
    from_alpha(input, (-1.0, 1.0), (0.0, 1.0))
}

/// Black over what `input` leaves clear.
fn black_where_clear(input: Input) -> Primitive {
    from_alpha(input, (0.0, 0.0), (-1.0, 1.0))
}

/// The grey `grey.0 x + grey.1` at the opacity `opacity.0 x + opacity.1`, `x` the alpha of `input`.
fn from_alpha(input: Input, grey: (f64, f64), opacity: (f64, f64)) -> Primitive {
    let mut matrix = [0.0; 20];
    for (row, (share, constant)) in [grey, grey, grey, opacity].into_iter().enumerate() {
        matrix[row * 5 + 3] = share;
        matrix[row * 5 + 4] = constant;
    }
    Primitive::ColorMatrix {
        input,
        matrix: ColorMatrix::Matrix(Box::new(matrix)),
    }
}
