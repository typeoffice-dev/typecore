//! Which sides of the box a 3D chart's walls and axes stand on, by the quarter it is seen from.

use typecore_model::chart::ChartSurface;

use super::space::{P3, Space, View};
use crate::chart::context::Chart;

/// How thick the walls and the floor are, px of the box before the fit.
///
/// `walls` slides 3 and 7 (`testing/powerpoint-probes/chart-3d`): a floor of `c:thickness`
/// 10 and 20 hung 10 and 20 percent of the box's height below it, its front a strip down to
/// the category axis's tick marks, and a side wall of 10 stood out 10 percent of the height
/// to the left of the value axis. The rule is the measurement.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Walls {
    pub floor: f64,
    pub side: f64,
    pub back: f64,
    /// The side wall stands at the box's right: its depth runs left (`view` slide 5).
    pub side_right: bool,
    /// The back wall stands at the box's front: the axes turned with the box, it is seen from
    /// behind (`sides` slides 1, 2 and 4). Under right-angle axes the box is never turned, and
    /// the front stays in front past 90 degrees too (`sides` slides 6 and 7).
    pub from_behind: bool,
}

impl Walls {
    pub(super) fn of(chart: &Chart<'_, '_>, view: &View, h: f64) -> Self {
        let thick = |surface: Option<&ChartSurface<'_>>| {
            surface
                .and_then(|s| s.thickness)
                .map_or(0.0, |t| f64::from(t) / 100.0 * h)
        };
        let turn = view.rot_y.rem_euclid(360.0);
        Self {
            floor: thick(chart.floor.as_ref()),
            side: thick(chart.side_wall.as_ref()),
            back: thick(chart.back_wall.as_ref()),
            side_right: turn > 180.0,
            from_behind: !view.right_angle && (90.0..270.0).contains(&turn),
        }
    }

    /// The solid the box and its slabs fill, from its lowest corner to its highest, around a
    /// box `w` by `h` by `d`.
    pub(super) fn bounds(&self, (w, h, d): (f64, f64, f64)) -> (P3, P3) {
        let (left, right) = if self.side_right {
            (0.0, w + self.side)
        } else {
            (-self.side, w)
        };
        let (front, end) = if self.from_behind {
            (-self.back, d)
        } else {
            (0.0, d + self.back)
        };
        ([left, -self.floor, front], [right, h, end])
    }

    /// Where the side wall's inner face stands across the box.
    pub(super) fn side_x(&self, space: &Space) -> f64 {
        if self.side_right { space.w } else { 0.0 }
    }

    /// The side of the box across from the side wall.
    pub(super) fn open_x(&self, space: &Space) -> f64 {
        space.w - self.side_x(space)
    }

    /// Where the back wall's inner face stands into the box.
    pub(super) fn back_z(&self, space: &Space) -> f64 {
        if self.from_behind { 0.0 } else { space.d }
    }

    /// The side of the box across from the back wall.
    pub(super) fn open_z(&self, space: &Space) -> f64 {
        space.d - self.back_z(space)
    }

    /// Where an axis up the box stands into it, `x` across it: at the outer edge of the side wall,
    /// and along the back wall anywhere else.
    fn upright_z(&self, space: &Space, x: f64) -> f64 {
        if (x - self.side_x(space)).abs() < 1e-9 {
            self.open_z(space)
        } else {
            self.back_z(space)
        }
    }

    /// The axis up the box, `share` of the way across it, the axis along the floor starting at the
    /// share `low`. Its names stand on the side of the page the edge is on. Inside the box it
    /// stands as deep in it, and carries its names on the same side, as it would at that start
    /// (`crossed` slides 2 to 4).
    pub(super) fn upright(&self, space: &Space, share: f64, low: f64) -> Edge {
        let x = share * space.w;
        let end = if share > 0.0 && share < 1.0 {
            low
        } else {
            share
        };
        let z = self.upright_z(space, end * space.w);
        Edge {
            from: [x, 0.0, z],
            to: [x, space.h, z],
            stand: Stand::Upright {
                right: self.from_behind != (end >= 1.0),
            },
        }
    }

    /// The height of a plane `share` of the way up the box, that of the floor at the foot of its
    /// slab.
    pub(super) fn plane(&self, space: &Space, share: f64) -> f64 {
        if share > 0.0 {
            share * space.h
        } else {
            -self.floor
        }
    }

    /// The axis across the box, `share` of the way up it: along the open side of the floor or of a
    /// plane inside the box, and along the back wall at the box's top.
    pub(super) fn level(&self, space: &Space, share: f64) -> Edge {
        let over = share >= 1.0;
        let y = self.plane(space, share);
        let z = if over {
            self.back_z(space)
        } else {
            self.open_z(space)
        };
        Edge {
            from: [0.0, y, z],
            to: [space.w, y, z],
            stand: Stand::Level { over },
        }
    }

    /// The axis into the depth, `share` of the way up the box: along the side across from the side
    /// wall, and along the side wall at the box's top.
    pub(super) fn receding(&self, space: &Space, share: f64) -> Edge {
        let over = share >= 1.0;
        let y = self.plane(space, share);
        let x = if over {
            self.side_x(space)
        } else {
            self.open_x(space)
        };
        Edge {
            from: [x, y, 0.0],
            to: [x, y, space.d],
            stand: Stand::Level { over },
        }
    }
}

/// What an axis along an edge of the box carries its names beside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stand {
    /// Up the box: its names on the page's left, or on its right.
    Upright { right: bool },
    /// Across the box or into its depth: its names under the edge, or `over` one at the box's top,
    /// or beside one that is steep on the page.
    Level { over: bool },
}

/// An axis along the box's edge from `from` to `to`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    pub from: P3,
    pub to: P3,
    pub stand: Stand,
}

impl Edge {
    /// The point `share` of the way along the edge.
    pub(super) fn at(&self, share: f64) -> P3 {
        std::array::from_fn(|k| self.from[k] + (self.to[k] - self.from[k]) * share)
    }
}
