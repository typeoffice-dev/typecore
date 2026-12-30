//! The box a 3D chart is drawn in and how it is seen: the view `c:view3D` states, the box's
//! width, height and depth, and the projection of a point of the box onto the plot.
//!
//! The cameras, the view's ranges and defaults and the field of view are PowerPoint's own,
//! stated where each is used. The margin and the eye's distance are measured on PowerPoint
//! 16.114 for Mac's renders of `testing/powerpoint-probes/chart-3d` (`view`, `light`, `bars`,
//! `kinds`, `walls`), the vector tick marks PowerPoint drew over the 300 dpi picture of each plot.

use typecore_draw::Point;
use typecore_model::chart::{ChartData, ChartType};

use crate::chart::label_place::Level;

#[cfg(test)]
pub(super) mod tests;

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
                // A value past the format's range, which only a damaged file states, counts as its
                // nearest end: a box thousands of times as high as wide would hold as many ticks.
                depth_percent: f64::from(v.depth_percent.unwrap_or(100).clamp(20, 2000)),
                height_percent: v.height_percent.map(|p| f64::from(p.clamp(5, 500))),
            },
        }
    }

    /// The way from a turned box to the viewer, a unit vector of the box.
    fn viewer(&self) -> P3 {
        let (sin_x, cos_x) = libm::sincos(self.rot_x.to_radians());
        let (sin_y, cos_y) = libm::sincos(self.rot_y.to_radians());
        [cos_x * sin_y, sin_x, -cos_x * cos_y]
    }
}

/// How much larger than a box under right-angle axes the solid is that fills the plot, pt of the box
/// before the fit: as much across, up and into the depth, there all of it behind the box and
/// [`OBLIQUE_DEPTH`] more.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `scales`: each end of the axes
/// of 128 columns and bars, in frames 200 to 700 pt wide and 100 to 400 high, lies within 0.02 pt of it.
pub(super) const DRAWN_ROOM_PT: f64 = 4.0;

/// The same of the box PowerPoint measures the value axis in before it chooses the axis's unit, the plot
/// of that box reaching [`MEASURED_PAST_PT`] past the room of the plot at each side: every value from 15.25
/// to 16.25 gives each of those slides its unit.
pub(super) const MEASURED_ROOM_PT: f64 = 16.0;

/// See [`MEASURED_ROOM_PT`]. A box whose axes turn with it is measured in the room itself.
pub(super) const MEASURED_PAST_PT: f64 = 5.5;

/// How much further into the depth that solid reaches, as a share of the box's width.
const OBLIQUE_DEPTH: f64 = 0.00265;

/// How far the eye stands from the middle of a turned solid, in the least distance at which its
/// field of view, as high as the plot, holds the whole solid. The eye moves beside the middle
/// until the solid stands evenly between the field's edges, which a solid near it, larger on its
/// near side, needs.
///
/// Measured in PowerPoint 16.114: with this one share each tick mark of the 27 turned columns of
/// `view` and `light`, at perspective 0, 30 and 100, of the surfaces of `kinds` (slides 8 and 11)
/// and of the walls 10 thick (`walls` slide 4) lies within 0.3 pt, and the outline of the nine
/// pies of `light` within 0.5 pt.
const EYE_BACK: f64 = 1.029;

/// Whether PowerPoint draws nothing of the 3D chart `chart` in its frame: a chart seen in
/// perspective whose `c:perspective` is 1, the one value that halves to no field of view
/// (PowerPoint 16.114 drew the frame of such a chart blank, while perspective 0 and 2 drew it,
/// `testing/powerpoint-probes/chart-3d` `solid` slides 1 to 3).
pub(crate) fn unseen(chart: &ChartData<'_>) -> bool {
    let view = View::of(chart);
    chart.three_d && !view.right_angle && view.perspective == 1.0
}

/// The least width of a line in the scene, px of the box before the fit: 1 pt.
const LEAST_LINE: f64 = 96.0 / 72.0;

/// The field of view of a chart seen without perspective, degrees: the viewer stands so far off
/// that every part of the box is seen the same way.
const FAR_FIELD: f64 = 0.1;

/// The largest `c:perspective` the format allows.
const MAX_PERSPECTIVE: f64 = 240.0;

/// The field of view `c:perspective` gives, degrees. A larger value than the format allows counts
/// as its largest: a field of 180 degrees and more holds no picture.
fn field_of_view(perspective: f64) -> f64 {
    // A whole number of degrees, as PowerPoint halves it.
    let half = (perspective.clamp(0.0, MAX_PERSPECTIVE) as i64 / 2) as f64;
    if half > 0.0 { half } else { FAR_FIELD }
}

/// How a point of the box lands on the page before the fit.
#[derive(Debug, Clone, Copy)]
enum Projection {
    /// Right-angle axes: the front stays square and depth runs `(kx, ky)` per unit of `z`.
    Oblique { kx: f64, ky: f64 },
    /// The box turned by `c:rotY` then tilted by `c:rotX` about `centre`, seen from `distance`
    /// before it and `beside` it, right and up on the page.
    Turned {
        cos_y: f64,
        sin_y: f64,
        cos_x: f64,
        sin_x: f64,
        centre: P3,
        distance: f64,
        beside: (f64, f64),
    },
}

/// Where the viewer stands, in the box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Eye {
    /// Infinitely far, this way: a unit vector.
    Far(P3),
    /// At this point.
    Near(P3),
}

impl Eye {
    /// The way from `p` to the viewer, a unit vector.
    pub(super) fn from(&self, p: P3) -> P3 {
        match *self {
            Self::Far(way) => way,
            Self::Near(eye) => unit([eye[0] - p[0], eye[1] - p[1], eye[2] - p[2]]),
        }
    }
}

/// `v` at the length 1, and as it is where it has none.
pub(super) fn unit(v: P3) -> P3 {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 0.0 {
        v.map(|c| c / length)
    } else {
        v
    }
}

/// The box fitted into a plot.
#[derive(Debug, Clone, Copy)]
pub(super) struct Space {
    /// The box's width, height and depth, px before the fit.
    pub w: f64,
    pub h: f64,
    pub d: f64,
    projection: Projection,
    eye: Eye,
    scale: f64,
    origin: (f64, f64),
}

impl Space {
    /// The box `w` by `h` by `d` seen from `view`, the solid from `lo` to `hi` around it
    /// (the box and its walls' and floor's thickness) fitted into `plot`, `room` px of it kept free
    /// under right-angle axes ([`DRAWN_ROOM_PT`]).
    pub(super) fn fit(
        view: &View,
        plot: (f64, f64, f64, f64),
        size: (f64, f64, f64),
        (lo, hi): (P3, P3),
        room: f64,
    ) -> Self {
        let corners: Vec<P3> = [lo[0], hi[0]]
            .iter()
            .flat_map(|&x| [lo[1], hi[1]].map(move |y| (x, y)))
            .flat_map(|(x, y)| [lo[2], hi[2]].map(move |z| [x, y, z]))
            .collect();
        if view.right_angle {
            return Self::oblique(view, plot, size, &corners, room);
        }
        let middle = std::array::from_fn(|k| f64::midpoint(lo[k], hi[k]));
        Self::turned(view, plot, size, (middle, &corners))
    }

    /// [`Space::fit`] under right-angle axes, the solid of `points` in the box.
    fn oblique(
        view: &View,
        (px, py, pw, ph): (f64, f64, f64, f64),
        (w, h, d): (f64, f64, f64),
        points: &[P3],
        room: f64,
    ) -> Self {
        let kx = libm::sin(view.rot_y.to_radians());
        let ky = libm::sin(view.rot_x.to_radians());
        let mut space = Self {
            w,
            h,
            d,
            projection: Projection::Oblique { kx, ky },
            // The box is not turned: it is looked at along its own slanting depth.
            eye: Eye::Far(unit([kx, ky, -1.0])),
            scale: 1.0,
            origin: (0.0, 0.0),
        };
        let behind = room + OBLIQUE_DEPTH * w;
        let filled = |way: fn((f64, f64)) -> f64, slant: f64| {
            let (lo, hi) = extent(points.iter().map(|p| way(space.raw(*p))));
            (
                lo - room / 2.0 + (behind * slant).min(0.0),
                hi + room / 2.0 + (behind * slant).max(0.0),
            )
        };
        let (lo_x, hi_x) = filled(|at| at.0, kx);
        let (lo_y, hi_y) = filled(|at| at.1, ky);
        space.scale = (pw / (hi_x - lo_x).max(1e-9)).min(ph / (hi_y - lo_y).max(1e-9));
        let (cx, cy) = (f64::midpoint(lo_x, hi_x), f64::midpoint(lo_y, hi_y));
        space.origin = (
            px + pw / 2.0 - cx * space.scale,
            py + ph / 2.0 + cy * space.scale,
        );
        space
    }

    /// The box `w` by `h` by `d` seen from `view` through the field of view `c:perspective` gives
    /// ([`EYE_BACK`]), its axes turned with it, the solid of `points` about `centre` fitted into
    /// `plot`.
    pub(super) fn turned(
        view: &View,
        (px, py, pw, ph): (f64, f64, f64, f64),
        (w, h, d): (f64, f64, f64),
        (centre, points): (P3, &[P3]),
    ) -> Self {
        let field = field_of_view(view.perspective);
        // How far the field reaches up and across at the distance 1.
        let up = libm::tan((field / 2.0).to_radians());
        let across = up * pw / ph.max(1e-9);
        let (sin_y, cos_y) = libm::sincos(view.rot_y.to_radians());
        let (sin_x, cos_x) = libm::sincos(view.rot_x.to_radians());
        let mut space = Self {
            w,
            h,
            d,
            projection: Projection::Turned {
                cos_y,
                sin_y,
                cos_x,
                sin_x,
                centre,
                distance: 1.0,
                beside: (0.0, 0.0),
            },
            eye: Eye::Far(view.viewer()),
            scale: 1.0,
            origin: (px + pw / 2.0, py + ph / 2.0),
        };
        // The least distance at which `reach` holds the points along one way of the page, and how
        // far beside the middle the eye stands there.
        let holds = |way: fn(P3) -> f64, reach: f64| {
            let edge = |sign: f64| {
                points
                    .iter()
                    .map(|p| space.seen(*p))
                    .map(|q| sign * way(q) - reach * q[2])
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let (hi, lo) = (edge(1.0), edge(-1.0));
            ((hi + lo) / 2.0 / reach.max(1e-9), (hi - lo) / 2.0)
        };
        let (wide, right) = holds(|q| q[0], across);
        let (high, over) = holds(|q| q[1], up);
        let distance = EYE_BACK * wide.max(high).max(1e-9);
        if field > FAR_FIELD {
            let way = space.box_direction([right, over, distance]);
            space.eye = Eye::Near(std::array::from_fn(|k| centre[k] + way[k]));
        }
        space.projection = Projection::Turned {
            cos_y,
            sin_y,
            cos_x,
            sin_x,
            centre,
            distance,
            beside: (right, over),
        };
        space.scale = ph / 2.0 / up / distance;
        space
    }

    /// Where `p` stands before the viewer: right and up on the page and away from the viewer,
    /// from the middle of a turned box.
    fn seen(&self, p: P3) -> P3 {
        match self.projection {
            Projection::Oblique { kx, ky } => [p[0] + p[2] * kx, p[1] + p[2] * ky, p[2]],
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
                [
                    x * cos_y + z * sin_y,
                    y * cos_x + back * sin_x,
                    -y * sin_x + back * cos_x,
                ]
            }
        }
    }

    /// Where `p` lands before the fit, y up.
    fn raw(&self, p: P3) -> (f64, f64) {
        let [across, up, away] = self.seen(p);
        match self.projection {
            Projection::Oblique { .. } => (across, up),
            Projection::Turned { beside, .. } => {
                let near = self.near(away);
                ((across - beside.0) * near, (up - beside.1) * near)
            }
        }
    }

    /// How much larger than at the middle of a turned box a length `away` from the viewer, as
    /// [`Space::seen`] tells it, is seen; 1 under right-angle axes.
    fn near(&self, away: f64) -> f64 {
        match self.projection {
            Projection::Oblique { .. } => 1.0,
            Projection::Turned { distance, .. } => distance / (distance + away),
        }
    }

    /// How wide a line stating `width` px is on the page where it runs along `points` of the box.
    ///
    /// The line lies in the scene: the fit makes it smaller with the box and the perspective larger
    /// the nearer it runs to the viewer, here by the mean along its way, and it is [`LEAST_LINE`]
    /// wide there at least. Measured in PowerPoint 16.114's pictures of
    /// `testing/powerpoint-probes/text-outline-width`: the gridlines 1 and 2 pt wide of boxes of six
    /// sizes in four views (`solid-sizes`) are within 4 percent of it, and lines stating no width, 0
    /// and up to 1 pt are one width (`solid-outlines`).
    pub(super) fn line_width(&self, width: f64, points: &[P3]) -> f64 {
        let (mut long, mut seen) = (0.0, 0.0);
        for (a, b) in points.iter().zip(points.iter().skip(1)) {
            let (from, to) = (self.page(*a), self.page(*b));
            let length = libm::hypot(to.x - from.x, to.y - from.y);
            let near = f64::midpoint(self.near(self.depth(*a)), self.near(self.depth(*b)));
            long += length;
            seen += length * near;
        }
        let near = if long > 0.0 { seen / long } else { 1.0 };
        width.max(LEAST_LINE) * self.scale * near
    }

    /// Where `p` lands on the page.
    pub(super) fn page(&self, p: P3) -> Point {
        let (x, y) = self.raw(p);
        Point::new(
            self.origin.0 + x * self.scale,
            self.origin.1 - y * self.scale,
        )
    }

    /// How the page lies on the level `height` of a turned box; none under right-angle axes, and none
    /// where the viewer sees that level edge on.
    pub(super) fn level(&self, height: f64) -> Option<Level> {
        let Projection::Turned {
            cos_y,
            sin_y,
            cos_x,
            sin_x,
            centre,
            distance,
            beside,
        } = self.projection
        else {
            return None;
        };
        // A page point's way from the eye, and how far along it the level lies: `reach` over
        // `(0, cos_x, -distance sin_x)` of the way.
        let reach = height - centre[1] - beside.1 * cos_x - distance * sin_x;
        if reach.abs() < 1e-9 * distance {
            return None;
        }
        let across = [1.0 / self.scale, 0.0, -self.origin.0 / self.scale];
        let up = [0.0, -1.0 / self.scale, self.origin.1 / self.scale];
        let one = [0.0, 0.0, 1.0];
        let sum = |parts: [([f64; 3], f64); 3]| -> [f64; 3] {
            std::array::from_fn(|k| parts.iter().map(|(row, by)| row[k] * by).sum())
        };
        let by = sum([
            (up, cos_x * reach.signum()),
            (one, -distance * sin_x * reach.signum()),
            (across, 0.0),
        ]);
        let reach = reach.abs();
        // The box turned back: the tilt undone, then the turn, as in `box_direction`.
        let beside_x = sum([(across, reach), (by, beside.0), (up, 0.0)]);
        let back = sum([
            (up, reach * sin_x),
            (one, reach * distance * cos_x),
            (by, beside.1 * sin_x - distance * cos_x),
        ]);
        Some(Level([
            sum([(beside_x, cos_y), (back, -sin_y), (by, centre[0])]),
            sum([(beside_x, sin_y), (back, cos_y), (by, centre[2])]),
            by,
        ]))
    }

    /// Where the viewer stands.
    pub(super) fn eye(&self) -> Eye {
        self.eye
    }

    /// The sine and the cosine of the turn about the upright axis; none under right-angle axes,
    /// whose box is not turned.
    pub(super) fn turn(&self) -> Option<(f64, f64)> {
        match self.projection {
            Projection::Oblique { .. } => None,
            Projection::Turned { sin_y, cos_y, .. } => Some((sin_y, cos_y)),
        }
    }

    /// How far from the viewer `p` stands: larger is farther.
    pub(super) fn depth(&self, p: P3) -> f64 {
        self.seen(p)[2]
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
