//! Picture fills on a bar: a series' `a:blipFill` laid over each bar as its
//! `c:pictureOptions` says.
//!
//! Read from `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 23 to 25, a 32 by 32
//! picture on a column series:
//!
//! - `stretch` (and a series stating no picture format) stretches one copy of the picture
//!   over the whole bar;
//! - `stack` repeats the picture along the bar from its base, each copy as wide as the bar
//!   and as long as the picture's own proportions make it, the last copy cut off at the
//!   bar's end;
//! - `stackScale` repeats it from the base with each copy standing for `pictureStackUnit`
//!   units of the value axis.

use typecore_draw::{Clip, EdgeMode, FillRule, Group, Item};
use typecore_model::chart::{ChartSeries, PictureFormat};

use crate::chart::context::Chart;
use crate::chart::paint::rect_path;
use crate::chart::scale::Rect;
use crate::error::RenderError;
use crate::spec::FillSpec;
use crate::spec::fill::RelRect;

/// The most copies of a picture one bar repeats; past it the bar is drawn stretched, which
/// is what a stack of hair-thin copies looks like.
const MAX_COPIES: f64 = 2_000.0;

/// The most copies of pictures one chart repeats over its bars; past it each further bar
/// is drawn stretched. A bar's copies are bounded by [`MAX_COPIES`], but a chart can hold
/// any number of bars.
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

    /// The picture point `index` of `series` is filled with over `bar`, its own or its series'; `None`
    /// when it is filled with none (or one whose bytes are not in the document).
    pub(crate) fn picture_bar(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
        bar: &PictureBar,
    ) -> Result<Option<Vec<Item>>, RenderError> {
        let Some(mut picture) = self.picture_fill(&series.point_look(index))? else {
            return Ok(None);
        };
        // Each copy is the whole picture stretched over its own box.
        picture.tile = None;
        picture.stretch = Some(RelRect::default());
        let Rect { x, y, w, h } = bar.rect;
        if !(w > 0.0 && h > 0.0) {
            return Ok(Some(Vec::new()));
        }
        let own = series.data_point(index).filter(|p| p.look.is_some());
        let options = own
            .and_then(|p| p.picture_options.as_ref())
            .or(series.picture_options.as_ref());
        let format = options
            .and_then(|o| o.format)
            .unwrap_or(PictureFormat::Stretch);
        // The length of one copy along the bar.
        let along = if bar.horizontal { w } else { h };
        let (pw, ph) = (
            f64::from(picture.data.image.width),
            f64::from(picture.data.image.height),
        );
        let copy = match format {
            PictureFormat::Stretch => None,
            PictureFormat::Stack => (pw > 0.0 && ph > 0.0).then(|| {
                if bar.horizontal {
                    h * pw / ph
                } else {
                    w * ph / pw
                }
            }),
            PictureFormat::StackScale => options
                .and_then(|o| o.stack_unit)
                .filter(|u| u.is_finite() && *u > 0.0)
                .map(|unit| unit * bar.px_per_unit.abs()),
        }
        .filter(|len| *len > 0.0 && along / len <= MAX_COPIES)
        // At most `MAX_COPIES`, by the filter above.
        .filter(|len| self.take_copies((along / len).ceil() as usize));

        let fill = FillSpec::Picture(picture);
        let mut boxes = Vec::new();
        match copy {
            None => boxes.push(Rect::new(x, y, w, h)),
            Some(len) => {
                // At most `MAX_COPIES`, by the filter above.
                let copies = (along / len).ceil() as usize;
                for k in 0..copies {
                    let from = k as f64 * len;
                    // Copies run from the base: the bar's start when it grows forward, its
                    // end otherwise.
                    let start = if bar.grows_forward {
                        from
                    } else {
                        along - from - len
                    };
                    boxes.push(if bar.horizontal {
                        Rect::new(x + start, y, len, h)
                    } else {
                        Rect::new(x, y + start, w, len)
                    });
                }
            }
        }
        let mut body = Vec::with_capacity(boxes.len());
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
