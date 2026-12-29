//! The bands the axes take between the room the title and the legend leave and the plot, and the
//! plot a manual layout places.

use typecore_model::chart::{LayoutTarget, ManualLayout};

use super::axes::is_factor;
use super::sides::AxisSides;
use crate::chart::common::axis::{AxisText, END_MARGIN};
use crate::chart::layout_metrics::{
    BOTTOM_LABEL_ASCENT_SHARE, BOTTOM_LABEL_FOOT, INSET, LABEL_TITLE_GAP,
};
use crate::chart::scale::{Rect, resolve_layout};

/// Where a plot area laid out in `factor` mode starts before its `x` and `y` move it: the
/// box its stated size gives, centred in the room the title and the legend leave
/// (`region`). A side whose size is not stated keeps the automatic one (`auto`).
///
/// Measured in PowerPoint for Mac 16.113 on a 960 x 540 px column chart with a 39.6 px
/// title band and a right legend from 895.2 px: an inner plot of `w` 0.6 and `h` 0.5 at `x`
/// and `y` 0 was drawn at 159.6, 154.8, the middle of 0..895.2 by 39.6..540, and at 192,
/// 154.8 with no legend; `x` 0.1 and -0.1 moved it by 96 px either way and `y` 0.05 by 27
/// px. An outer box of the same size centred the same way, its plot inside its label bands.
fn factor_auto(layout: &ManualLayout, w: f64, h: f64, region: Rect, auto: Rect) -> Rect {
    let mut placed = auto;
    if let Some(fw) = layout
        .width
        .filter(|v| v.is_finite() && is_factor(layout.width_mode))
    {
        placed.w = w * fw;
        placed.x = region.x + (region.w - placed.w) / 2.0;
    }
    if let Some(fh) = layout
        .height
        .filter(|v| v.is_finite() && is_factor(layout.height_mode))
    {
        placed.h = h * fh;
        placed.y = region.y + (region.h - placed.h) / 2.0;
    }
    placed
}

/// The band labels in `text` reaching `extent` px take under the plot, from the inset, with no
/// title under them ([`BOTTOM_LABEL_FOOT`]): category and value labels alike.
pub(super) fn foot_band(text: &AxisText, extent: f64) -> f64 {
    extent + BOTTOM_LABEL_ASCENT_SHARE * text.metrics.ascent * text.size + BOTTOM_LABEL_FOOT - INSET
        + text.offset
}

/// The room the second pair's value axis takes on each side of the plot: its labels, its
/// title and the gaps its title adds.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct SecondBand {
    pub left: f64,
    pub right: f64,
}

impl SecondBand {
    /// The room on the plot's `(left, right)`.
    pub(super) fn sides(&self) -> (f64, f64) {
        (self.left, self.right)
    }
}

/// The room the axes take between the outer rectangle and the plot. The `left` and
/// `bottom` bands belong to the vertical and the horizontal axis, and `sides` says whether
/// each stands on the far side instead.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Bands {
    pub left_title: f64,
    pub left_labels: f64,
    pub bottom_title: f64,
    pub bottom_labels: f64,
    pub right_overhang: f64,
    pub top_overhang: f64,
    /// How far down the frame the side labels put the plot's automatic top
    /// ([`crate::chart::layout_metrics::SIDE_LABEL_TOP`]).
    pub top_label_reach: f64,
    /// The least room the plot leaves on its left and its right for the labels at the ends of a
    /// value axis along its foot.
    pub edge_left: f64,
    pub edge_right: f64,
    /// The least room the plot leaves for the category names at its ends, from each edge of the
    /// room the chart's title and legend leave: its left and its right, its foot and its top.
    pub name_ends: (f64, f64),
    pub name_ends_up: (f64, f64),
    /// The room over the plot for the labels of a category axis standing inside it that
    /// states `tickLblPos high`.
    pub top_labels: f64,
    /// The vertical axis states `c:tickLblPos val="high"`: its labels stand beyond the
    /// plot's far side, and their band goes with them (measured in PowerPoint 16.113.4 for
    /// Mac on `chart-layout.pptx` slide 6: the plot started at the 11 pt inset and ended
    /// 14.9 pt short of the right inset, the band `nextTo` keeps on the left).
    pub left_labels_high: bool,
    pub sides: AxisSides,
    pub second: SecondBand,
}

impl Bands {
    /// The plot inside `outer`. The automatic layout moves the top below the inset once the
    /// side labels reach past it.
    pub(super) fn inner(&self, outer: Rect, auto: bool) -> Rect {
        let top = if auto {
            (self.top_label_reach - INSET).max(0.0)
        } else {
            0.0
        };
        let (mut left, mut right) = if self.left_labels_high {
            (self.left_title, self.right_overhang + self.left_labels)
        } else {
            (self.left_title + self.left_labels, self.right_overhang)
        };
        if self.sides.vertical_right {
            (left, right) = (right, left);
        }
        let (second_left, second_right) = self.second.sides();
        let (left, right) = (
            (left + second_left)
                .max(self.edge_left)
                .max(self.name_ends.0 - END_MARGIN),
            (right + second_right)
                .max(self.edge_right)
                .max(self.name_ends.1 - END_MARGIN),
        );
        let mut top = top + self.top_labels;
        let mut bottom = self.bottom_title + self.bottom_labels;
        if self.sides.horizontal_top {
            (top, bottom) = (bottom, top);
        }
        let bottom = bottom.max(self.name_ends_up.0 - END_MARGIN);
        let top = top.max(self.name_ends_up.1 - END_MARGIN);
        Rect::new(
            outer.x + left,
            outer.y + top,
            (outer.w - left - right).max(0.0),
            (outer.h - top - bottom).max(0.0),
        )
    }
}

/// The gap added to a labelled band when a title stands beyond it.
pub(super) fn title_gap(titled: bool) -> f64 {
    if titled { LABEL_TITLE_GAP } else { 0.0 }
}

/// Whether `layout` places the plot: one stating neither its place nor its width leaves it where
/// the automatic layout puts it.
pub(super) fn places_plot(layout: &ManualLayout) -> bool {
    layout.x.is_some() || layout.width.is_some()
}

/// The rectangle a manual plot area layout states in a frame `w` by `h` px whose title and legend
/// leave `outer`, the parts of the chart taking `bands`: of the plot itself, or of the plot with
/// its labels.
pub(super) fn manual_box(
    layout: &ManualLayout,
    frame: (f64, f64),
    outer: Rect,
    bands: &Bands,
) -> Rect {
    stated_box(layout, frame, outer, bands.inner(outer, false))
}

/// The rectangle `layout` states in a frame `w` by `h` px whose title and legend leave `outer`, for
/// what the automatic layout puts at `placed`.
pub(super) fn stated_box(
    layout: &ManualLayout,
    (w, h): (f64, f64),
    outer: Rect,
    placed: Rect,
) -> Rect {
    let auto = factor_auto(
        layout,
        w,
        h,
        // The room the title and the legend leave, which the inset then pads.
        Rect::new(
            outer.x - INSET,
            outer.y - INSET,
            outer.w + 2.0 * INSET,
            outer.h + 2.0 * INSET,
        ),
        placed,
    );
    resolve_layout(Some(layout), w, h, auto)
}

/// What the parts of a chart take of each side of the rectangle a manual layout states for the
/// plot with its labels.
pub(super) struct SideRoom {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub foot: f64,
}

/// The rooms of `bands` in the outer rectangle of a manual layout.
///
/// The outer target bounds the plot with its tick labels (not its axis titles, which stand outside
/// it), and keeps the gap between labels and a title on a labelled side even where no title
/// stands: PowerPoint 16.113 for Mac put the plot of two untitled outer layouts 29.2 px in from
/// the left and 25.3 px up from the bottom, where the automatic layout's label bands were 21.2 and
/// 17.3 px, under 10 and 14 pt legends alike.
pub(super) fn outer_rooms(bands: &Bands) -> SideRoom {
    let beside = |labels: f64, title: f64| {
        if labels > 0.0 && title == 0.0 {
            labels + LABEL_TITLE_GAP
        } else {
            labels
        }
    };
    let (second_left, second_right) = bands.second.sides();
    SideRoom {
        left: (beside(bands.left_labels, bands.left_title) + second_left).max(bands.name_ends.0),
        right: (bands.right_overhang + second_right).max(bands.name_ends.1),
        top: bands.top_overhang.max(bands.name_ends_up.1),
        foot: beside(bands.bottom_labels, bands.bottom_title).max(bands.name_ends_up.0),
    }
}

/// The plot a manual plot area layout places in a `frame` whose title and legend leave
/// `outer`, the parts of the chart taking `bands`.
pub(super) fn manual_plot(
    layout: &ManualLayout,
    (w, h): (f64, f64),
    outer: Rect,
    bands: &Bands,
) -> Rect {
    let mut placed = manual_box(layout, (w, h), outer, bands);
    if layout.target == Some(LayoutTarget::Inner) {
        // An inner layout's labels keep the gap beside a side with no title from the frame.
        let kept = |labels: f64, title: f64| {
            if labels > 0.0 && title == 0.0 {
                labels + LABEL_TITLE_GAP
            } else {
                labels + title
            }
        };
        if is_factor(layout.x_mode) {
            // PowerPoint keeps an inner plot's tick labels in the frame: a 0.9-wide plot
            // centred at 15.6 px was drawn at 29.2 px, its 21.2 px label band plus the gap.
            let left = kept(bands.left_labels, bands.left_title);
            placed.x = placed.x.max(left + bands.second.sides().0);
        }
        if is_factor(layout.y_mode) {
            // And a plot pushed down by `y` 0.2 stopped with its category labels at the frame's
            // foot (514.7 px of 540).
            let foot = kept(bands.bottom_labels, bands.bottom_title);
            placed.y = placed.y.min(h - foot - placed.h).max(0.0);
        }
        return placed;
    }
    let room = outer_rooms(bands);
    Rect::new(
        placed.x + room.left,
        placed.y + room.top,
        (placed.w - room.left - room.right).max(0.0),
        (placed.h - room.top - room.foot).max(0.0),
    )
}
