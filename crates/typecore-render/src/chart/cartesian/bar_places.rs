//! Where the bars of a bar or column chart stand, whichever way they run.

use super::axes::{category_reversed, horizontal_bars};
use super::grid::{CategorySlots, snapped_span};
use crate::chart::common::values::{BarSlots, bar_slots};
use crate::chart::context::Chart;
use crate::chart::scale::{AxisScale, Rect};
use crate::chart::snap::{along_x, along_y, bar_end};

/// The categories and the bars of a plot at `(x, y, w, h)`, px.
pub(super) struct BarPlaces<'p> {
    rect: (f64, f64, f64, f64),
    scale: &'p AxisScale,
    horizontal: bool,
    reversed: bool,
    cat_count: usize,
    /// The slot of the first category.
    first: usize,
    pub cats: CategorySlots,
    slots: BarSlots,
}

/// How many times as long as the plot a bar is drawn past either end of the value axis at most. The plot
/// shows none of it, and a bar as long as its number says may not fit a coordinate.
const FURTHEST: f64 = 64.0;

/// Where one bar stands, px, whole though it reach out of the plot, which cuts it.
pub(super) struct BarPlace {
    /// The bar, its edges on the grid but for one on the plot's own.
    pub rect: Rect,
    /// Its two sides across its category.
    pub sides: (f64, f64),
    /// Its end at its value and the one it grows from, along the value axis: what the plot leaves of a bar
    /// that grows from past an end of the axis starts there.
    pub tip: f64,
    pub base: f64,
    /// Whether its end at its value is the one further along the page.
    pub grows_forward: bool,
    /// Whether its value is the one it grows from. PowerPoint 16.114 drew nothing of such a bar at an end of
    /// the axis, neither the line round it (`testing/powerpoint-probes/chart-drawing`, `layers`).
    pub empty: bool,
}

impl BarPlace {
    /// Its middle across its category.
    pub(super) fn middle(&self) -> f64 {
        f64::midpoint(self.sides.0, self.sides.1)
    }
}

impl<'p> BarPlaces<'p> {
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        scale: &'p AxisScale,
        rect: (f64, f64, f64, f64),
        cat_count: usize,
    ) -> Self {
        let horizontal = horizontal_bars(chart);
        let cats = CategorySlots::of(chart, if horizontal { rect.3 } else { rect.2 }, cat_count);
        let bars = chart.series.len();
        Self {
            rect,
            scale,
            horizontal,
            reversed: category_reversed(chart),
            cat_count,
            first: chart.empty.before,
            cats,
            slots: bar_slots(cats.size, bars, chart.gap_width, chart.overlap),
        }
    }

    /// Where `value` stands along the value axis, px.
    pub(super) fn along(&self, value: f64) -> f64 {
        self.along_ratio(self.scale.ratio(value))
    }

    /// Where the share `ratio` of the value axis stands along it, px.
    pub(super) fn along_ratio(&self, ratio: f64) -> f64 {
        let (x, y, w, h) = self.rect;
        if self.horizontal {
            x + ratio * w
        } else {
            y + h - ratio * h
        }
    }

    /// How far one unit of the value axis reaches, px.
    pub(super) fn px_per_unit(&self) -> f64 {
        let length = if self.horizontal {
            self.rect.2
        } else {
            self.rect.3
        };
        (self.scale.ratio(1.0) - self.scale.ratio(0.0)) * length
    }

    /// The point `across` the categories and `along` the value axis, px.
    pub(super) fn point(&self, across: f64, along: f64) -> (f64, f64) {
        if self.horizontal {
            (along, across)
        } else {
            (across, along)
        }
    }

    /// The row of the slot `c`, counted from the top. A bar chart's category axis runs up from the value
    /// axis, so the first category is the bottom row and the first series the lowest bar of its cluster;
    /// `maxMin` turns both top down (PowerPoint for Mac 16.113 on a two-series, four-category bar chart: Q1
    /// at the bottom, series 1 under series 2 in each row; 16.114 with the axis turned round: Q1 at the top,
    /// series 1 over series 2, `testing/powerpoint-probes/chart-drawing`, `layers`).
    fn row(&self, c: usize) -> usize {
        if self.reversed {
            c
        } else {
            self.cat_count - 1 - c
        }
    }

    /// The middle of the slot `c`, px across the categories.
    pub(super) fn middle(&self, c: usize) -> f64 {
        let (x, y, w, _) = self.rect;
        if self.horizontal {
            y + self.cats.middle(self.row(c))
        } else if self.reversed {
            x + w - self.cats.middle(c)
        } else {
            x + self.cats.middle(c)
        }
    }

    /// The middle of the category numbered `number`, the first 1, px across the categories: a trendline
    /// runs through numbers between two categories and past the last.
    pub(super) fn middle_of(&self, number: f64) -> f64 {
        let (x, y, w, h) = self.rect;
        let from_first = self.cats.middle(self.first) + (number - 1.0) * self.cats.size;
        match (self.horizontal, self.reversed) {
            (true, false) => y + h - from_first,
            (true, true) => y + from_first,
            (false, false) => x + from_first,
            (false, true) => x + w - from_first,
        }
    }

    /// The bar of the series numbered `s` in the category slot `slot` that runs from `base` to `top`: its fill
    /// and its line are those of the whole bar where it passes an end of the value axis or a side of the plot
    /// (PowerPoint 16.114, `testing/powerpoint-probes/chart-drawing`, `layers`, columns and bars with a line
    /// round them past the ends of the axis). One that is `turned` to its inverted fill stands where it is, any
    /// other on the grid (`pairs`: white columns 64.99 to 159.18 pt, coloured ones 65.04 to 159.12).
    pub(super) fn bar(
        &self,
        s: usize,
        slot: usize,
        (base, top): (f64, f64),
        turned: bool,
    ) -> BarPlace {
        let (x, y, w, h) = self.rect;
        let from_first = self.slots.offset + s as f64 * self.slots.step;
        let size = self.slots.size;
        // The bars of a category follow one another as the categories do: from the bottom of its row or from
        // its left, and turned round from the other end.
        let side = match (self.horizontal, self.reversed) {
            (true, false) => {
                y + self.cats.start(self.row(slot)) + self.cats.size - from_first - size
            }
            (true, true) => y + self.cats.start(self.row(slot)) + from_first,
            (false, false) => x + self.cats.start(slot) + from_first,
            (false, true) => x + w - self.cats.start(slot) - from_first - size,
        };
        let (from, to) = (self.scale.ratio(base), self.scale.ratio(top));
        let drawn = |ratio: f64| ratio.clamp(-FURTHEST, FURTHEST);
        let (low, high) = (drawn(from.min(to)), drawn(from.max(to)));
        let span = |start: f64, len: f64, plot: (f64, f64), snapped: fn(f64, f64, f64) -> f64| {
            if turned {
                (start, len)
            } else {
                snapped_span(start, len, plot, snapped)
            }
        };
        let (across, along) = if self.horizontal {
            (
                span(side, size, (y, y + h), along_y),
                span(x + low * w, (high - low) * w, (x, x + w), bar_end),
            )
        } else {
            (
                span(side, size, (x, x + w), along_x),
                span(y + h - high * h, (high - low) * h, (y, y + h), along_y),
            )
        };
        let rect = if self.horizontal {
            Rect::new(along.0, across.0, along.1, across.1)
        } else {
            Rect::new(across.0, along.0, across.1, along.1)
        };
        BarPlace {
            rect,
            sides: (side, side + size),
            tip: self.along(top),
            base: self.along_ratio(from.clamp(0.0, 1.0)),
            grows_forward: if self.horizontal {
                to >= from
            } else {
                to < from
            },
            empty: (to - from).abs() < 1e-9,
        }
    }
}
