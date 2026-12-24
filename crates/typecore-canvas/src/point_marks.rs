//! The marks of point editing ([`crate::edit::Points`]): the path of the element, a square at
//! every vertex of it, and the handles of the vertex selected, each a square at the end of a line
//! from the vertex. Sizes are screen points at every zoom.

use egui::{Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use typecore_draw::Point;
use typecore_model::geometry::{EditPath, HandleSide, NodeRef};
use typecore_render::boxes::path_edit::path_outline;

use crate::edit::{Dragged, Points};
use crate::style::OverlayStyle;

/// What point editing draws over the element, in screen points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointMarks {
    /// The path, contour by contour, and whether each closes.
    pub lines: Vec<(Vec<Pos2>, bool)>,
    /// Every vertex, in the path's order, with the square it is drawn in.
    pub nodes: Vec<(NodeRef, Rect)>,
    /// The handles of the vertex selected: its side, the line it stands at the end of, from the
    /// vertex, and the square it is drawn in.
    pub handles: Vec<(HandleSide, [Pos2; 2], Rect)>,
}

/// The marks of `points`, or of what the drag in progress `dragged` would leave them, `screen`
/// placing a page point and `size` the side of a square; `None` before the path is read.
pub(crate) fn marks(
    points: &Points,
    dragged: Option<&Dragged>,
    size: Vec2,
    screen: &dyn Fn(Point) -> Pos2,
) -> Option<PointMarks> {
    let (shown, to_page) = points.path()?;
    let (path, selected): (&EditPath, Option<NodeRef>) = match dragged {
        Some(Dragged::Points { path, node }) => (path, Some(*node)),
        _ => (shown, points.node),
    };
    let at = |(x, y): (f64, f64)| screen(to_page.apply(Point::new(x, y)));
    let square = |p: Pos2| Rect::from_center_size(p, size);
    let nodes = path.nodes();
    let handles = nodes
        .iter()
        .filter(|v| Some(v.at) == selected)
        .flat_map(|v| {
            let from = at(v.point);
            [(HandleSide::Before, v.before), (HandleSide::After, v.after)]
                .into_iter()
                .filter_map(move |(side, h)| Some((side, from, h?)))
        })
        .map(|(side, from, h)| {
            let to = at(h);
            (side, [from, to], square(to))
        })
        .collect();
    Some(PointMarks {
        lines: path_outline(path, to_page)
            .into_iter()
            .map(|part| (part.points.into_iter().map(screen).collect(), part.closed))
            .collect(),
        nodes: nodes.iter().map(|v| (v.at, square(at(v.point)))).collect(),
        handles,
    })
}

impl PointMarks {
    /// The marks with every square `size` screen points across, about the same centre.
    #[must_use]
    pub(crate) fn with_size(mut self, size: f32) -> Self {
        let squares = self
            .nodes
            .iter_mut()
            .map(|(_, r)| r)
            .chain(self.handles.iter_mut().map(|(.., r)| r));
        for r in squares {
            *r = Rect::from_center_size(r.center(), Vec2::splat(size));
        }
        self
    }

    /// Draws the marks in `style`.
    pub(crate) fn paint(&self, painter: &Painter, style: &OverlayStyle) {
        let path = Stroke::new(style.stroke, style.point_path);
        for (points, closed) in &self.lines {
            painter.add(match closed {
                true => Shape::closed_line(points.clone(), path),
                false => Shape::line(points.clone(), path),
            });
        }
        for (_, r) in &self.nodes {
            painter.rect_filled(*r, 0.0, style.point_fill);
        }
        let handle = Stroke::new(style.stroke, style.point_handle);
        let edge = Stroke::new(style.stroke, style.point_fill);
        for (_, line, r) in &self.handles {
            painter.line_segment(*line, handle);
            painter.rect_filled(*r, 0.0, style.handle_fill);
            painter.rect_stroke(*r, 0.0, edge, StrokeKind::Inside);
        }
    }
}
