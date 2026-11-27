//! A text leaf: a shape's text body as the frame autofit fits ([`FitFrame`]),
//! and the two things a box's text decides for it: the frame of a shape that resizes to its
//! text (`a:spAutoFit`) and the settings of one that shrinks its text to fit
//! (`a:normAutofit@fontScale`, `@lnSpcReduction`).
//!
//! The layout writes both into a built document, and an input method's composition drawn
//! before its commit is built reckons them through the same functions, so the words drawn while
//! composing are the words the build draws after the commit.

use slideglance_font::text_model::{AutoFit, TextBody};
use typecore_model::geometry::of_choice;
use typecore_model::resolve::AppliedShape;

use crate::autofit::{FitFrame, NormalFit, ShapeFrame, fit_shape, fit_text, request_with};
use crate::body::{MeasureContext, TextRequest};

/// A text leaf: its frame, whether it shrinks to fit (`normAutofit`) or resizes its shape to
/// fit (`spAutoFit`).
#[derive(Debug, Clone)]
pub struct TextLeaf {
    pub frame: FitFrame,
    /// Whether the text shrinks to its box (`a:normAutofit`).
    pub shrink: bool,
    /// Whether the shape resizes to its text (`a:spAutoFit`).
    pub fit_shape: bool,
}

impl TextLeaf {
    /// The leaf of `body` in a shape whose applied properties are `applied`.
    pub fn of_applied(applied: &AppliedShape<'_>, body: &TextBody) -> Self {
        let geometry = applied.geometry.as_ref().and_then(|g| of_choice(g.value));
        TextLeaf {
            shrink: body.body_properties.auto_fit == AutoFit::NormAutofit,
            fit_shape: body.body_properties.auto_fit == AutoFit::SpAutofit,
            frame: FitFrame::of_body(body, geometry),
        }
    }

    /// The request the words are measured with: the body's, with the geometry's text
    /// rectangle added to its insets, the rectangle taken at the box's size: the size given,
    /// or the size the words take where an axis is open. Sizes are in EMU.
    pub fn with_geometry(
        &self,
        width: Option<f64>,
        height: Option<f64>,
        ctx: &mut MeasureContext<'_>,
    ) -> TextRequest {
        self.frame.request_at(ctx, width, height)
    }

    /// [`Self::with_geometry`] as the text is drawn: a shrinking text at the settings it
    /// states, its runs on the whole points those settings draw them at.
    pub fn drawn(
        &self,
        width: Option<f64>,
        height: Option<f64>,
        ctx: &mut MeasureContext<'_>,
    ) -> TextRequest {
        let request = self.with_geometry(width, height, ctx);
        if self.shrink {
            request_with(&request, NormalFit::of_request(&request))
        } else {
            request
        }
    }

    /// The frame autofit gives a shape that resizes to its text, `width` EMU wide, from
    /// `placed`, the frame it stands in; `None` for a frame autofit leaves as it is.
    /// Without a frame to start from (a layout still measuring it), autofit sizes it from
    /// no height, which it always resizes.
    pub fn fitted_frame(
        &self,
        ctx: &mut MeasureContext<'_>,
        width: f64,
        placed: Option<ShapeFrame>,
    ) -> Option<ShapeFrame> {
        let before = placed.unwrap_or(ShapeFrame {
            x: 0,
            y: 0,
            cx: width.round_ties_even() as i64,
            cy: 0,
            rotated: false,
        });
        let after = fit_shape(ctx, &self.frame, before);
        (after != before).then_some(after)
    }

    /// The height, in whole EMU, autofit gives a shape `width` EMU wide that resizes to its
    /// text and wraps it.
    pub fn fitted_height(&self, ctx: &mut MeasureContext<'_>, width: f64) -> i64 {
        self.fitted_frame(ctx, width, None).map_or(0, |f| f.cy)
    }

    /// The settings autofit gives a shrinking text in a box `width` by `height` EMU, climbed
    /// from the settings its body states.
    pub fn fitted_settings(
        &self,
        ctx: &mut MeasureContext<'_>,
        width: f64,
        height: f64,
    ) -> NormalFit {
        fit_text(
            ctx,
            &self.frame,
            (width, height),
            NormalFit::of_request(&self.frame.request),
        )
    }
}
