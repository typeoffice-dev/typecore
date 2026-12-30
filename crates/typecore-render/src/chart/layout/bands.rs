//! The bands the axes take between the room the title and the legend leave and the plot, and the
//! plot a manual layout places.

use typecore_model::chart::{LayoutTarget, ManualLayout};

use super::axes::is_factor;
use super::sides::AxisSides;
use crate::chart::common::axis::{AxisText, END_MARGIN};
use crate::chart::layout_metrics::{
    BOTTOM_LABEL_ASCENT_SHARE, BOTTOM_LABEL_FOOT, INSET, LABEL_TITLE_GAP, SIDE_LABEL_LEFT,
    SIDE_LABEL_TOP,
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

/// The band labels in `text` reaching `extent` px take beside the plot, from the inset, with no title beyond
/// them: they start [`SIDE_LABEL_LEFT`] in from the frame where the plot would start at the inset, and the
/// plot stands their offset past the widest.
pub(super) fn side_band(text: &AxisText, extent: f64) -> f64 {
    extent + SIDE_LABEL_LEFT - INSET + text.side_offset()
}

/// The room the second pair's axes take on each side of the plot: their labels, their
/// titles and the gaps these add.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct SecondBand {
    pub left: f64,
    pub right: f64,
    pub foot: f64,
    pub top: f64,
    /// What their labels take of each, without their titles and the gaps beside titles.
    pub labels: SideRoom,
}

/// What the parts of a chart take of each side of a rectangle that holds them.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct SideRoom {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub foot: f64,
}

/// The room the axes take between the outer rectangle and the plot. The `left` and
/// `bottom` bands belong to the vertical and the horizontal axis, and `sides` says whether the
/// axis with its title and the axis's labels each stand on the far side instead.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Bands {
    pub left_title: f64,
    /// The labels hold the gap beside their title where it stands beyond them.
    pub left_labels: f64,
    pub bottom_title: f64,
    pub bottom_labels: f64,
    /// The room for the names of a 3D chart that stand on the right of its box or over it.
    pub right_labels: f64,
    pub top_labels: f64,
    /// How far the labels at the ends of the value axes reach past the plot, which leaves them
    /// that room on a side whose own labels and titles take less.
    pub ends: SideRoom,
    /// The least room the plot leaves for the category names at its ends, from each edge of the
    /// room the chart's title and legend leave: its left and its right, its foot and its top.
    pub name_ends: (f64, f64),
    pub name_ends_up: (f64, f64),
    pub sides: AxisSides,
    pub second: SecondBand,
}

impl Bands {
    /// The plot inside `outer`.
    ///
    /// A side of the plot leaves the larger of what stands along it and what the labels at the ends
    /// of the axes across it reach past it; over and under the plot the automatic layout keeps
    /// [`SIDE_LABEL_TOP`] between those labels and the frame. In PowerPoint 16.114
    /// (`testing/powerpoint-probes/chart-drawing`, `layers` and `scatters`) an 18 pt value axis up a
    /// plot with nothing under it stood the plot's foot 15.98 pt over the frame's as its top 15.98 pt
    /// under it, and one along the foot its sides half of its first and its last label in. Labels of 1 and 2 pt
    /// (`scales`) leave the plot at the edges of `outer`.
    pub(super) fn inner(&self, outer: Rect, auto: bool) -> Rect {
        let mut room = self.labels();
        *(if self.sides.vertical_right {
            &mut room.right
        } else {
            &mut room.left
        }) += self.left_title;
        *(if self.sides.horizontal_top {
            &mut room.top
        } else {
            &mut room.foot
        }) += self.bottom_title;
        let clear = |reach: f64| {
            if auto && reach > 0.0 {
                (SIDE_LABEL_TOP + reach - INSET).max(0.0)
            } else {
                0.0
            }
        };
        let left = (room.left + self.second.left)
            .max(self.ends.left)
            .max(self.name_ends.0 - END_MARGIN);
        let right = (room.right + self.second.right)
            .max(self.ends.right)
            .max(self.name_ends.1 - END_MARGIN);
        let foot = (room.foot + self.second.foot)
            .max(clear(self.ends.foot))
            .max(self.name_ends_up.0 - END_MARGIN);
        let top = (room.top + self.second.top)
            .max(clear(self.ends.top))
            .max(self.name_ends_up.1 - END_MARGIN);
        Rect::new(
            outer.x + left,
            outer.y + top,
            (outer.w - left - right).max(0.0),
            (outer.h - top - foot).max(0.0),
        )
    }

    /// The first pair's labels on the sides they stand on.
    fn labels(&self) -> SideRoom {
        let mut room = SideRoom {
            right: self.right_labels,
            top: self.top_labels,
            ..SideRoom::default()
        };
        *(if self.sides.labels_right {
            &mut room.right
        } else {
            &mut room.left
        }) += self.left_labels;
        *(if self.sides.labels_top {
            &mut room.top
        } else {
            &mut room.foot
        }) += self.bottom_labels;
        room
    }

    /// Whether the title of the axis up the plot, and of the one across it, stands beyond the axis's
    /// labels, which then hold the gap between them.
    pub(super) fn titles_beyond(&self) -> (bool, bool) {
        (
            self.left_title > 0.0 && self.sides.labels_right == self.sides.vertical_right,
            self.bottom_title > 0.0 && self.sides.labels_top == self.sides.horizontal_top,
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

/// The rooms of `bands` in the outer rectangle of a manual layout.
///
/// The outer target bounds the plot with its tick labels (not its axis titles, which stand outside
/// it), and keeps the gap between labels and a title on a labelled side even where no title
/// stands: PowerPoint 16.113 for Mac put the plot of two untitled outer layouts 29.2 px in from
/// the left and 25.3 px up from the bottom, where the automatic layout's label bands were 21.2 and
/// 17.3 px, under 10 and 14 pt legends alike. The labels of a second value axis keep it as well, and
/// the end labels of a value axis along the foot [`END_MARGIN`]; those of an axis up the side
/// stand on the rectangle's edge (16.114, `testing/powerpoint-probes/chart-drawing`, `layers` and
/// `scatters`).
pub(super) fn outer_rooms(bands: &Bands) -> SideRoom {
    let labels = bands.labels();
    let (up_held, across_held) = bands.titles_beyond();
    // The labels on a side, of which those of the first axis hold the gap already or not.
    let beside = |first: f64, held: bool, second: f64| {
        if first + second > 0.0 && !(held && first > 0.0) {
            first + second + LABEL_TITLE_GAP
        } else {
            first + second
        }
    };
    let past = |reach: f64| if reach > 0.0 { reach + END_MARGIN } else { 0.0 };
    let solid = (bands.right_labels, bands.top_labels);
    let second = bands.second.labels;
    SideRoom {
        left: beside(labels.left, up_held, second.left)
            .max(past(bands.ends.left))
            .max(bands.name_ends.0),
        right: (solid.0 + beside(labels.right - solid.0, up_held, second.right))
            .max(past(bands.ends.right))
            .max(bands.name_ends.1),
        top: (solid.1 + beside(labels.top - solid.1, across_held, second.top))
            .max(bands.ends.top)
            .max(bands.name_ends_up.1),
        foot: beside(labels.foot, across_held, second.foot)
            .max(bands.ends.foot)
            .max(bands.name_ends_up.0),
    }
}

/// Where a side of a plot from `at`, `size` long, stands in a frame `whole` long so that `before` and
/// `after` of it are left: moved in whole while it fits, and then cut.
fn kept(at: f64, size: f64, (before, after): (f64, f64), whole: f64) -> (f64, f64) {
    let at = at.max(before);
    let moved = (at - (at + size + after - whole).max(0.0)).max(before);
    (moved, size.min(whole - after - moved).max(0.0))
}

/// What `room` leaves of `rect`.
pub(super) fn within(rect: Rect, room: SideRoom) -> Rect {
    Rect::new(
        rect.x + room.left,
        rect.y + room.top,
        (rect.w - room.left - room.right).max(0.0),
        (rect.h - room.top - room.foot).max(0.0),
    )
}

/// The plot a manual plot area layout places in a `frame` whose title and legend leave
/// `outer`, the parts of the chart taking `bands`, and the rectangle it stands in with its labels where they
/// did not fit in the frame beside it.
///
/// The labels of a plot stated by itself stay in the frame, with the room they have in an outer
/// rectangle: the plot moves for them, and where it is too large for that it is cut. The axis titles
/// have no part in it. PowerPoint 16.114 did so with plots of 0.5 by 0.4 of the frame at each of its
/// edges and one as large as the frame (`testing/powerpoint-probes/chart-drawing`, `layers` and
/// `scatters`), and 16.113 with one centred too near the left edge and one pushed below the foot.
pub(super) fn manual_plot(
    layout: &ManualLayout,
    (w, h): (f64, f64),
    outer: Rect,
    bands: &Bands,
) -> (Rect, Option<Rect>) {
    let placed = manual_box(layout, (w, h), outer, bands);
    let room = outer_rooms(bands);
    if layout.target == Some(LayoutTarget::Inner) {
        let (x, width) = kept(placed.x, placed.w, (room.left, room.right), w);
        let (y, height) = kept(placed.y, placed.h, (room.top, room.foot), h);
        let plot = Rect::new(x, y, width, height);
        let moved = (plot != placed).then(|| {
            Rect::new(
                x - room.left,
                y - room.top,
                width + room.left + room.right,
                height + room.top + room.foot,
            )
        });
        return (plot, moved);
    }
    (within(placed, room), None)
}
