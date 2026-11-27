//! The box a 3D chart is drawn in and how it is seen: the view `c:view3D` states, the box's
//! width, height and depth, and the projection of a point of the box onto the plot.
//!
//! The cameras, the view's ranges and defaults and the field of view are PowerPoint's own,
//! stated where each is used. The margins and the eye's distance are measured on PowerPoint
//! 16.114 for Mac's renders of `testing/powerpoint-probes/chart-3d` (`view`, `bars`), the
//! vector tick marks PowerPoint drew over the 300 dpi picture of each plot.

use slideglance_draw::Point;
use typecore_model::chart::{ChartData, ChartType};

use crate::chart::common::pt_px;

/// A point of the box: `x` across the categories from the left, `y` up the values from the
/// floor, `z` into the depth from the front, px of the box before it is fitted.
pub(super) type P3 = [f64; 3];

/// The view a 3D chart is seen from (`c:view3D`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct View {
    /// `c:rotX`: degrees the box is tilted toward the viewer, positive from above.
    pub rot_x: f64,
    /// `c:rotY`: degrees the box is turned about its upright axis.
    pub rot_y: f64,
    /// `c:rAngAx`: the box keeps its front square to the page and its depth is drawn
    /// oblique.
    pub right_angle: bool,
    /// `c:perspective`.
    pub perspective: f64,
    /// `c:depthPercent`.
    pub depth_percent: f64,
    /// `c:hPercent`, where stated: the box's height as a share of its width.
    pub height_percent: Option<f64>,
}

impl View {
    /// The view `chart` states. A chart stating no `c:view3D` is seen as PowerPoint drew one:
    /// tilted 15 degrees, turned 20, in perspective 30 (`view` slide 15 drew as slide 7).
    pub(super) fn of(chart: &ChartData<'_>) -> Self {
        match chart.view_3d {
            // A flat surface chart is a surface seen from the top.
            None if chart.chart_type == ChartType::Surface && !chart.three_d => Self {
                rot_x: 90.0,
                rot_y: 0.0,
                right_angle: false,
                perspective: 0.0,
                depth_percent: 100.0,
                height_percent: None,
            },
            None => Self {
                rot_x: 15.0,
                rot_y: 20.0,
                right_angle: false,
                perspective: 30.0,
                depth_percent: 100.0,
                height_percent: None,
            },
            Some(v) => Self {
                rot_x: f64::from(v.rotation_x.unwrap_or(0)),
                rot_y: f64::from(v.rotation_y.unwrap_or(0)),
                right_angle: v.right_angle_axes.unwrap_or(false),
                perspective: f64::from(v.perspective.unwrap_or(30)),
                depth_percent: f64::from(v.depth_percent.unwrap_or(100)),
                height_percent: v.height_percent.map(f64::from),
            },
        }
    }
}

/// The room left between the fitted box and the plot's edges, pt: 2.0 under right-angle
/// axes, 4.27 under a turned view (fits over `view` slides 1 to 4, 6 and 11 to 12, and
/// slide 8, within 0.1 pt of every tick mark).
const MARGIN_OBLIQUE_PT: f64 = 2.0;
const MARGIN_TURNED_PT: f64 = 4.27;

/// The eye's distance from the box's centre, in the box's longest sides, at a field of view `f`:
/// `EYE_SCALE / tan(f / 2)`. PowerPoint 16.114 looks through a field of view of `c:perspective`
/// / 2 degrees, halved as a whole number (measured in PowerPoint 16.114: perspectives 2 and 3,
/// 30 and 31, 100 and 101 drew alike, 31 and 32 apart), and of 0.1 degree at perspective 0. The eye's
/// distance is fitted to `view` slide 7 (perspective 30, 1.3 pt root mean square over its tick marks,
/// the box 2.058 times as wide as high);
/// slides 9 and 10 do not fit it.
const EYE_SCALE: f64 = 0.2951;

/// Whether PowerPoint draws nothing of the 3D chart `chart` in its frame: a chart seen in
/// perspective whose `c:perspective` is 1, the one value that halves to no field of view
/// (PowerPoint 16.114 drew the frame of such a chart blank, while perspective 0 and 2 drew it,
/// `testing/powerpoint-probes/chart-3d` `solid` slides 1 to 3).
pub(crate) fn unseen(chart: &ChartData<'_>) -> bool {
    let view = View::of(chart);
    chart.three_d && !view.right_angle && view.perspective == 1.0
}

/// The field of view `c:perspective` gives, degrees.
fn field_of_view(perspective: f64) -> f64 {
    // A whole number of degrees, as PowerPoint halves it.
    let half = (perspective.max(0.0) as i64 / 2) as f64;
    if half > 0.0 { half } else { 0.1 }
}

/// How a point of the box lands on the page before the fit.
#[derive(Debug, Clone, Copy)]
enum Projection {
    /// Right-angle axes: the front stays square and depth runs `(kx, ky)` per unit of `z`.
    Oblique { kx: f64, ky: f64 },
    /// The box turned by `c:rotY` then tilted by `c:rotX` about its centre, seen from `eye`
    /// (none: from infinitely far).
    Turned {
        cos_y: f64,
        sin_y: f64,
        cos_x: f64,
        sin_x: f64,
        eye: Option<f64>,
        centre: P3,
    },
}

/// The box fitted into a plot.
#[derive(Debug, Clone, Copy)]
pub(super) struct Space {
    /// The box's width, height and depth, px before the fit.
    pub w: f64,
    pub h: f64,
    pub d: f64,
    projection: Projection,
    scale: f64,
    origin: (f64, f64),
}

impl Space {
    /// The box `w` by `h` by `d` seen from `view`, the solid from `lo` to `hi` around it
    /// (the box and its walls' and floor's thickness) fitted into `plot` and centred in it.
    pub(super) fn fit(
        view: &View,
        plot: (f64, f64, f64, f64),
        (w, h, d): (f64, f64, f64),
        (lo, hi): (P3, P3),
    ) -> Self {
        let projection = if view.right_angle {
            Projection::Oblique {
                kx: libm::sin(view.rot_y.to_radians()),
                ky: libm::sin(view.rot_x.to_radians()),
            }
        } else {
            let longest = w.max(h).max(d);
            let eye = Some(
                EYE_SCALE / libm::tan((field_of_view(view.perspective) / 2.0).to_radians())
                    * longest,
            );
            Projection::Turned {
                cos_y: libm::cos(view.rot_y.to_radians()),
                sin_y: libm::sin(view.rot_y.to_radians()),
                cos_x: libm::cos(view.rot_x.to_radians()),
                sin_x: libm::sin(view.rot_x.to_radians()),
                eye,
                centre: [
                    f64::midpoint(lo[0], hi[0]),
                    f64::midpoint(lo[1], hi[1]),
                    f64::midpoint(lo[2], hi[2]),
                ],
            }
        };
        let mut space = Self {
            w,
            h,
            d,
            projection,
            scale: 1.0,
            origin: (0.0, 0.0),
        };
        let corners: Vec<(f64, f64)> = [lo[0], hi[0]]
            .iter()
            .flat_map(|&x| [lo[1], hi[1]].map(move |y| (x, y)))
            .flat_map(|(x, y)| [lo[2], hi[2]].map(move |z| space.raw([x, y, z])))
            .collect();
        let (lo_x, hi_x) = extent(corners.iter().map(|c| c.0));
        let (lo_y, hi_y) = extent(corners.iter().map(|c| c.1));
        let margin = pt_px(if view.right_angle {
            MARGIN_OBLIQUE_PT
        } else {
            MARGIN_TURNED_PT
        });
        let (px, py, pw, ph) = plot;
        let fit_w = (pw - 2.0 * margin).max(1.0) / (hi_x - lo_x).max(1e-9);
        let fit_h = (ph - 2.0 * margin).max(1.0) / (hi_y - lo_y).max(1e-9);
        space.scale = fit_w.min(fit_h);
        let (cx, cy) = (f64::midpoint(lo_x, hi_x), f64::midpoint(lo_y, hi_y));
        space.origin = (
            px + pw / 2.0 - cx * space.scale,
            py + ph / 2.0 + cy * space.scale,
        );
        space
    }

    /// Where `p` lands before the fit, y up.
    fn raw(&self, p: P3) -> (f64, f64) {
        match self.projection {
            Projection::Oblique { kx, ky } => (p[0] + p[2] * kx, p[1] + p[2] * ky),
            Projection::Turned {
                cos_y,
                sin_y,
                cos_x,
                sin_x,
                eye,
                centre,
            } => {
                let (x, y, z) = (p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]);
                let across = x * cos_y + z * sin_y;
                let back = -x * sin_y + z * cos_y;
                let up = y * cos_x + back * sin_x;
                let away = -y * sin_x + back * cos_x;
                let f = eye.map_or(1.0, |e| e / (e + away));
                (across * f, up * f)
            }
        }
    }

    /// Where `p` lands on the page.
    pub(super) fn page(&self, p: P3) -> Point {
        let (x, y) = self.raw(p);
        Point::new(
            self.origin.0 + x * self.scale,
            self.origin.1 - y * self.scale,
        )
    }

    /// How far from the viewer `p` stands: larger is farther.
    pub(super) fn depth(&self, p: P3) -> f64 {
        match self.projection {
            Projection::Oblique { .. } => p[2],
            Projection::Turned {
                cos_y,
                sin_y,
                cos_x,
                sin_x,
                centre,
                ..
            } => {
                let (x, y, z) = (p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]);
                let back = -x * sin_y + z * cos_y;
                -y * sin_x + back * cos_x
            }
        }
    }

    /// The page direction a step along `x` moves, for ordering faces side by side: positive
    /// where the box's right lies farther from the viewer than its left.
    pub(super) fn x_recedes(&self) -> bool {
        self.depth([self.w, 0.0, 0.0]) > self.depth([0.0, 0.0, 0.0])
            || matches!(self.projection, Projection::Oblique { kx, .. } if kx < 0.0)
    }

    /// The direction of the box that the view's `v` points along: `v` right, up and toward
    /// the viewer on the page.
    pub(super) fn box_direction(&self, v: P3) -> P3 {
        match self.projection {
            Projection::Oblique { .. } => [v[0], v[1], -v[2]],
            Projection::Turned {
                cos_y,
                sin_y,
                cos_x,
                sin_x,
                ..
            } => {
                // The inverse of `raw`'s turn: undo the tilt, then the turn.
                let (across, up, away) = (v[0], v[1], -v[2]);
                let y = up * cos_x - away * sin_x;
                let back = up * sin_x + away * cos_x;
                let x = across * cos_y - back * sin_y;
                let z = across * sin_y + back * cos_y;
                [x, y, z]
            }
        }
    }

    /// Whether the box's front lies flat on the page, its edges level and upright: under
    /// right-angle axes.
    pub(super) fn front_is_flat(&self) -> bool {
        matches!(self.projection, Projection::Oblique { .. })
    }

    /// Whether the viewer looks at the box from above.
    pub(super) fn seen_from_above(&self) -> bool {
        match self.projection {
            Projection::Oblique { ky, .. } => ky >= 0.0,
            Projection::Turned { sin_x, .. } => sin_x >= 0.0,
        }
    }
}

fn extent(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}
