//! The pictures of a bar whose `c:pictureOptions` stack them.
//!
//! Read from `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 24 and 25, a
//! 32 by 32 picture on a column series, and from `testing/powerpoint-probes/chart-styles`, `own`:
//!
//! - `stack` repeats the picture along the bar from its base, each copy as wide as the bar
//!   and as long as the picture's own proportions make it, the last copy cut off at the
//!   bar's end;
//! - `stackScale` repeats it from the base with each copy standing for `pictureStackUnit`
//!   units of the value axis;
//! - each copy is the whole picture, whatever tile or insets its fill states;
//! - `stretch`, and a series stating no picture format, leaves the picture to its fill: one copy
//!   over the whole bar, or tiles at the picture's own size where it states `a:tile`.

use typecore_draw::{Clip, EdgeMode, FillRule, Group, Item};
use typecore_model::chart::{ChartSeries, PictureFormat};

use crate::chart::context::Chart;
use crate::chart::paint::rect_path;
use crate::chart::scale::Rect;
use crate::error::RenderError;
use crate::spec::fill::RelRect;
use crate::spec::{FillSpec, PictureSpec};

/// The most copies of a picture one bar repeats; past it the bar is drawn as one that stacks none,
/// which is what a stack of hair-thin copies looks like.
const MAX_COPIES: f64 = 2_000.0;

/// The most copies of pictures one chart repeats over its bars; past it each further bar
/// stacks none. A bar's copies are bounded by [`MAX_COPIES`], but a chart can hold any number of
/// bars.
pub(crate) const MAX_CHART_COPIES: usize = 20_000;

/// One bar a picture fill is drawn over.
pub(crate) struct PictureBar {
    /// The bar's box.
    pub rect: Rect,
    /// Whether the value axis runs across the plot (a horizontal bar).
    pub horizontal: bool,
    /// Whether the bar grows towards larger coordinates from its base: right for a
    /// horizontal bar, down for a column (a negative column).
    pub grows_forward: bool,
    /// The pixels one unit of the value axis spans.
    pub px_per_unit: f64,
}

impl Chart<'_, '_> {
    /// Whether one more bar may repeat `copies` copies of its picture within the chart's
    /// [`MAX_CHART_COPIES`], taking them when it may.
    fn take_copies(&self, copies: usize) -> bool {
        let mut sink = self.env.sink.borrow_mut();
        if sink.copies_left >= copies {
            sink.copies_left -= copies;
            true
        } else {
            false
        }
    }

    /// The copies of `picture`, the fill of point `index` of `series`, stacked over `bar`; `None` where
    /// its options stack none.
    pub(crate) fn stacked_picture(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
        picture: &PictureSpec,
        bar: &PictureBar,
    ) -> Result<Option<Vec<Item>>, RenderError> {
        let Rect { x, y, w, h } = bar.rect;
        if !(w > 0.0 && h > 0.0) {
            return Ok(None);
        }
        let own = series.data_point(index).filter(|p| p.look.is_some());
        let options = own
            .and_then(|p| p.picture_options.as_ref())
            .or(series.picture_options.as_ref());
        // The length of one copy along the bar.
        let along = if bar.horizontal { w } else { h };
        let (pw, ph) = (
            f64::from(picture.data.image.width),
            f64::from(picture.data.image.height),
        );
        let copy = match options.and_then(|o| o.format) {
            None | Some(PictureFormat::Stretch) => None,
            Some(PictureFormat::Stack) => (pw > 0.0 && ph > 0.0).then(|| {
                if bar.horizontal {
                    h * pw / ph
                } else {
                    w * ph / pw
                }
            }),
            Some(PictureFormat::StackScale) => options
                .and_then(|o| o.stack_unit)
                .filter(|u| u.is_finite() && *u > 0.0)
                .map(|unit| unit * bar.px_per_unit.abs()),
        };
        // At most `MAX_COPIES`, by the first filter.
        let copies = |len: f64| (along / len).ceil() as usize;
        let Some(len) = copy
            .filter(|len| *len > 0.0 && along / len <= MAX_COPIES)
            .filter(|len| self.take_copies(copies(*len)))
        else {
            return Ok(None);
        };
        let fill = FillSpec::Picture(Box::new(PictureSpec {
            tile: None,
            stretch: Some(RelRect::default()),
            ..picture.clone()
        }));
        let boxes = (0..copies(len)).map(|k| {
            let from = k as f64 * len;
            // Copies run from the base: the bar's start when it grows forward, its end otherwise.
            let start = if bar.grows_forward {
                from
            } else {
                along - from - len
            };
            if bar.horizontal {
                Rect::new(x + start, y, len, h)
            } else {
                Rect::new(x, y + start, w, len)
            }
        });
        let mut body = Vec::with_capacity(copies(len));
        for b in boxes {
            body.extend(self.env.path_item(rect_path(b)?, Some(&fill), None)?);
        }
        // The copies are cut at the bar.
        let mut group = Group::new(body);
        group.clip = Some(Clip {
            path: rect_path(bar.rect)?,
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        });
        Ok(Some(vec![Item::Group(group)]))
    }
}

#[cfg(test)]
mod tests;
