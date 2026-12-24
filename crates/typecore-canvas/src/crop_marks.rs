//! Crop mode's marks on the picture being cropped (PowerPoint 16.114, measured): a grey line
//! along its edge with a white one outside it, and inside the edge its eight crop handles, an L
//! in each corner and a bar in the middle of each side, black with a white line around each.
//! They stand on the picture's own sides, turned as it is, and keep their size on the screen at
//! every zoom. The whole picture's handles are drawn as the overlay's own
//! ([`crate::handle::picture_handles`]).

use egui::epaint::{PathShape, PathStroke};
use egui::{Painter, Pos2, Shape, Stroke, Vec2};
use typecore_draw::{Point, Rect as PageRect};
use typecore_render::boxes::edit::ElementGeometry;

use crate::canvas::HANDLE_REACH;
use crate::handle::{Side, box_map};
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// How far a crop handle runs along the edge and how thick it is, screen points.
const GRIP_LENGTH: f32 = 21.5;
const GRIP_THICKNESS: f32 = 4.5;
/// The most of a side one handle takes, so the three on a side of a small picture stand apart.
const GRIP_SHARE: f32 = 1.0 / 3.0;
/// The width of the edge's line, and of the white line outside it and around a handle, screen
/// points.
const LINE: f32 = 1.0;

/// One crop handle, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Grip {
    pub side: Side,
    /// Its outline, clockwise.
    pub outline: Vec<Pos2>,
    /// The bars it is made of, one on a side and two at a corner, the corners of each in order.
    bars: Vec<[Pos2; 4]>,
}

/// The edge and the crop handles of the picture being cropped, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct CropMarks {
    /// The picture's edge: each path its outline fills, clockwise.
    pub edge: Vec<Vec<Pos2>>,
    pub grips: Vec<Grip>,
}

impl CropMarks {
    /// The marks of the picture `e`, as it is drawn, on a page placed by `t`.
    pub(crate) fn of(e: &ElementGeometry, t: &PageTransform) -> Self {
        let screen = |p: Point| t.to_screen(p.x, p.y);
        CropMarks {
            edge: e
                .outline()
                .iter()
                .filter(|part| part.fills)
                .map(|part| clockwise(part.points.iter().map(|p| screen(*p)).collect()))
                .collect(),
            grips: grips(e, &screen),
        }
    }

    /// The crop handle the screen point `p` lands on: the nearest within a handle's reach.
    pub(crate) fn grip_at(&self, p: Pos2) -> Option<Side> {
        let reach = HANDLE_REACH - GRIP_THICKNESS / 2.0;
        self.grips
            .iter()
            .map(|grip| (grip.side, grip.distance(p)))
            .filter(|(_, away)| *away <= reach)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(side, _)| side)
    }

    /// Draws the marks in `style`.
    pub(crate) fn paint(&self, painter: &Painter, style: &OverlayStyle) {
        let outside = |path: &[Pos2], width: f32| {
            let halo = PathStroke::new(width, style.crop_halo).outside();
            PathShape::closed_line(path.to_vec(), halo)
        };
        for path in &self.edge {
            // The grey line stands on the edge, half of it outside.
            painter.add(outside(path, 1.5 * LINE));
            painter.add(PathShape::closed_line(
                path.clone(),
                PathStroke::new(LINE, style.crop_edge),
            ));
        }
        for grip in &self.grips {
            painter.add(outside(&grip.outline, LINE));
            for bar in &grip.bars {
                painter.add(Shape::convex_polygon(
                    bar.to_vec(),
                    style.crop_handle,
                    Stroke::NONE,
                ));
            }
        }
    }
}

impl Grip {
    /// How far the screen point `p` is from the handle; 0 on it.
    fn distance(&self, p: Pos2) -> f32 {
        self.bars
            .iter()
            .map(|bar| {
                let past = |side: Vec2| {
                    let along = (p - bar[0]).dot(side.normalized());
                    (-along).max(along - side.length()).max(0.0)
                };
                egui::vec2(past(bar[1] - bar[0]), past(bar[3] - bar[0])).length()
            })
            .fold(f32::INFINITY, f32::min)
    }
}

/// The crop handles of the picture `e`, `screen` placing a page point: none for a picture with
/// no extent on the screen.
fn grips(e: &ElementGeometry, screen: &dyn Fn(Point) -> Pos2) -> Vec<Grip> {
    let map = box_map(e);
    let whole = PageRect::new(0.0, 0.0, e.frame.width, e.frame.height);
    let at = |side: Side| {
        let (x, y) = side.point(whole);
        screen(map.apply(Point::new(x, y)))
    };
    let (across, down) = (
        at(Side::TopRight) - at(Side::TopLeft),
        at(Side::BottomLeft) - at(Side::TopLeft),
    );
    let shares = (across.length() * GRIP_SHARE, down.length() * GRIP_SHARE);
    let thick = GRIP_THICKNESS.min(shares.0).min(shares.1);
    if thick <= 0.0 {
        return Vec::new();
    }
    let lengths = (GRIP_LENGTH.min(shares.0), GRIP_LENGTH.min(shares.1));
    let (across, down) = (across.normalized(), down.normalized());
    Side::ALL
        .into_iter()
        .map(|side| {
            let p = at(side);
            let [left, top, right, bottom] = side.moves();
            // Into the picture, along each of its sides' directions; none along the side a
            // middle handle lies on.
            let inward = |starts: bool, ends: bool, along: Vec2| match (starts, ends) {
                (true, _) => along,
                (_, true) => -along,
                _ => Vec2::ZERO,
            };
            let (a, b) = (inward(left, right, across), inward(top, bottom, down));
            if side.is_corner() {
                let (tip, foot) = (p + a * lengths.0, p + b * lengths.1);
                let outline = vec![
                    p,
                    tip,
                    tip + b * thick,
                    p + (a + b) * thick,
                    foot + a * thick,
                    foot,
                ];
                let bars = vec![
                    [p, tip, tip + b * thick, p + b * thick],
                    [p, p + a * thick, foot + a * thick, foot],
                ];
                Grip {
                    side,
                    outline: clockwise(outline),
                    bars,
                }
            } else {
                let (half, deep) = match a == Vec2::ZERO {
                    true => (across * (lengths.0 / 2.0), b * thick),
                    false => (down * (lengths.1 / 2.0), a * thick),
                };
                let bar = [p - half, p + half, p + half + deep, p - half + deep];
                Grip {
                    side,
                    outline: clockwise(bar.to_vec()),
                    bars: vec![bar],
                }
            }
        })
        .collect()
}

/// `path` in clockwise order on the screen, the order the outside of a closed line is told by.
fn clockwise(mut path: Vec<Pos2>) -> Vec<Pos2> {
    let mut twice_area = 0.0;
    let mut from = path.last().copied().unwrap_or_default();
    for p in &path {
        twice_area += from.x * p.y - p.x * from.y;
        from = *p;
    }
    if twice_area < 0.0 {
        path.reverse();
    }
    path
}
