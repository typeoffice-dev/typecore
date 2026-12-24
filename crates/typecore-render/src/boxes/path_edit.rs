//! An element's path while its points are edited: the outline it draws on the page, and the frame
//! and the path the element is written with once an edit has changed them.

use typecore_draw::{Affine, Path, PathBuilder, Point};
use typecore_model::geometry::{Contour, EditPath, PathFill, Segment};

use super::edit::{ElementFrame, FLATTENING, OutlinePart};
use crate::units::EMU_PER_PX;

/// `path`, stated in an element's own box in EMU, flattened in page px where `at` puts that box
/// ([`ElementGeometry::emu_to_slide`](super::edit::ElementGeometry::emu_to_slide)): one part a
/// contour, in the path's order.
#[must_use]
pub fn path_outline(path: &EditPath, at: Affine) -> Vec<OutlinePart> {
    let mut out = Vec::new();
    for part in &path.parts {
        for contour in &part.contours {
            // A contour with a point that is not finite draws nothing.
            let Some(lines) = placed(contour, at).and_then(|p| p.flatten(FLATTENING).ok()) else {
                continue;
            };
            out.extend(lines.into_iter().map(|l| OutlinePart {
                points: l.points,
                closed: l.closed,
                fills: part.fill != PathFill::None,
                strokes: part.stroke,
            }));
        }
    }
    out
}

/// `contour` as a path of the page.
fn placed(contour: &Contour, at: Affine) -> Option<Path> {
    let on = |(x, y): (f64, f64)| at.apply(Point::new(x, y));
    let start = on(contour.start);
    let mut path = PathBuilder::new();
    path.move_to(start.x, start.y);
    for segment in &contour.segments {
        match *segment {
            Segment::Line { end } => {
                let end = on(end);
                path.line_to(end.x, end.y);
            }
            Segment::Curve {
                control1,
                control2,
                end,
            } => {
                path.cubic_to(on(control1), on(control2), on(end));
            }
        }
    }
    if contour.closed {
        path.close();
    }
    path.finish().ok()
}

impl ElementFrame {
    /// The frame an element takes once its path, stated in this frame's box in EMU, is `path`,
    /// and the path stated in that frame's box ([`EditPath::refit`]): the box bounding the path's
    /// curves, turned and mirrored as this frame is, so that every point stays where it stands
    /// on the page. `None` for a path drawing nothing.
    #[must_use]
    pub fn refitted(&self, path: &EditPath) -> Option<(ElementFrame, EditPath)> {
        let ((x, y), path) = path.refit()?;
        let (width, height) = (path.width / EMU_PER_PX, path.height / EMU_PER_PX);
        let centre = self.affine().apply(Point::new(
            x / EMU_PER_PX + width / 2.0,
            y / EMU_PER_PX + height / 2.0,
        ));
        let frame = ElementFrame {
            x: centre.x - width / 2.0,
            y: centre.y - height / 2.0,
            width,
            height,
            ..*self
        };
        Some((frame, path))
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::geometry::{NodeRef, polygon};

    use super::*;

    /// A rectangle 100 by 50 px, in EMU.
    fn rectangle() -> EditPath {
        let (w, h) = (100.0 * EMU_PER_PX, 50.0 * EMU_PER_PX);
        let ((_, _), path) = polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], true).unwrap();
        path
    }

    fn node(node: usize) -> NodeRef {
        NodeRef {
            part: 0,
            contour: 0,
            node,
        }
    }

    #[test]
    fn a_refitted_frame_leaves_every_point_where_it_stands_on_the_page() {
        for (rotation, flip_h, flip_v) in [
            (0.0, false, false),
            (30.0, false, false),
            (30.0, true, false),
            (200.0, false, true),
            (75.0, true, true),
        ] {
            let frame = ElementFrame {
                x: 40.0,
                y: 60.0,
                width: 100.0,
                height: 50.0,
                rotation,
                flip_h,
                flip_v,
            };
            let mut path = rectangle();
            path.move_node(node(0), (-20.0 * EMU_PER_PX, -10.0 * EMU_PER_PX))
                .unwrap();
            path.move_node(node(2), (90.0 * EMU_PER_PX, 70.0 * EMU_PER_PX))
                .unwrap();
            let (refitted, written) = frame.refitted(&path).unwrap();
            assert_eq!((refitted.width, refitted.height), (120.0, 80.0));
            assert_eq!(
                (refitted.rotation, refitted.flip_h, refitted.flip_v),
                (rotation, flip_h, flip_v)
            );
            let px = Affine::scale(1.0 / EMU_PER_PX, 1.0 / EMU_PER_PX);
            for (was, now) in path.nodes().iter().zip(written.nodes()) {
                let on = |frame: &ElementFrame, p: (f64, f64)| {
                    frame.affine().then(px).apply(Point::new(p.0, p.1))
                };
                let (a, b) = (on(&frame, was.point), on(&refitted, now.point));
                assert!(
                    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6,
                    "{rotation} {flip_h} {flip_v}: {a:?} is drawn at {b:?}"
                );
            }
        }
    }

    #[test]
    fn a_paths_outline_is_drawn_contour_by_contour_where_its_box_stands() {
        let at =
            Affine::translate(10.0, 20.0).then(Affine::scale(1.0 / EMU_PER_PX, 1.0 / EMU_PER_PX));
        let mut path = rectangle();
        path.open_at(node(1)).unwrap();
        let outline = path_outline(&path, at);
        let [part] = outline.as_slice() else {
            panic!("{outline:?}");
        };
        assert!(!part.closed && part.fills && part.strokes);
        // The corners where they stood, from the one opened on, and the last end 0.1 in right of
        // the first and below it.
        let near = |p: Point, (x, y): (f64, f64)| (p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9;
        let corners = [(110.0, 20.0), (110.0, 70.0), (10.0, 70.0), (10.0, 20.0)];
        let [.., last] = part.points.as_slice() else {
            panic!("{part:?}");
        };
        assert!(
            part.points.iter().zip(corners).all(|(p, c)| near(*p, c)),
            "{part:?}"
        );
        assert!(
            part.points.len() > 4 && near(*last, (119.6, 29.6)),
            "{part:?}"
        );
    }
}
