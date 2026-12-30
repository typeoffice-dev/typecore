//! The area paths cover, as an outline that crosses itself nowhere.

use std::slice;

use kurbo::{BezPath, PathEl};
use linesweeper::topology::{Topology, WindingNumber};

use super::merge::{Cover, accuracy};

/// The outline of what `path` covers: where `covers` holds for how many times it runs around a
/// place, clockwise on a page whose y runs down counted up and the other way counted down. Every
/// subpath is closed as a fill closes it, a curve stays a curve, and no line of the outline
/// crosses another. `None` for a path with a coordinate that is not finite.
pub fn covered(path: &BezPath, covers: impl Fn(i32) -> bool) -> Option<BezPath> {
    if !path.is_finite() {
        return None;
    }
    let path = closed(path);
    let topology = Topology::<i32>::from_path(&path, accuracy(slice::from_ref(&path))).ok()?;
    Some(outline(&topology, |times| covers(*times)))
}

/// [`covered`] over several paths: where `covers` holds for how many times each of `paths` runs
/// around a place, asked by its index.
pub fn combined(
    paths: &[BezPath],
    covers: impl Fn(&dyn Fn(usize) -> i32) -> bool,
) -> Option<BezPath> {
    if !paths.iter().all(BezPath::is_finite) {
        return None;
    }
    let paths: Vec<BezPath> = paths.iter().map(closed).collect();
    let topology = Topology::<Cover>::from_paths(paths.iter().zip(0..), accuracy(&paths)).ok()?;
    Some(outline(&topology, |cover| {
        covers(&|index| cover.times(index))
    }))
}

/// The outline of the faces of `topology` that `kept` holds for.
fn outline<W: WindingNumber>(topology: &Topology<W>, kept: impl Fn(&W) -> bool) -> BezPath {
    let mut out = BezPath::new();
    for contour in topology.contours(kept).contours() {
        out.extend(contour.path.iter());
    }
    out
}

/// `path` with every subpath closed; one of a single point is left out.
fn closed(path: &BezPath) -> BezPath {
    let mut out = BezPath::new();
    let mut subpath: Vec<PathEl> = Vec::new();
    let mut end = |subpath: &mut Vec<PathEl>| {
        if subpath.len() > 1 {
            out.extend(subpath.drain(..).filter(|el| *el != PathEl::ClosePath));
            out.close_path();
        }
        subpath.clear();
    };
    for el in path.iter() {
        if matches!(el, PathEl::MoveTo(_)) {
            end(&mut subpath);
        }
        subpath.push(el);
    }
    end(&mut subpath);
    out
}

#[cfg(test)]
mod tests {
    use kurbo::{Cap, Join, Rect, Shape, Stroke, StrokeOpts, stroke};

    use super::*;

    fn square(from: f64, to: f64) -> BezPath {
        Rect::new(from, from, to, to).to_path(0.1)
    }

    #[test]
    fn shapes_that_overlap_share_one_outline() {
        let mut two = square(0.0, 10.0);
        two.extend(square(5.0, 15.0).iter());
        let whole = covered(&two, |times| times != 0).expect("an area");
        assert!((whole.area().abs() - 175.0).abs() < 1e-6);
        let moves = whole.iter().filter(|el| matches!(el, PathEl::MoveTo(_)));
        assert_eq!(moves.count(), 1);
    }

    #[test]
    fn what_runs_the_other_way_round_is_left_out_where_it_is_not_counted() {
        // A square whose right side has crossed its left one, as an outline moved in too far.
        let mut turned = square(0.0, 10.0);
        turned.extend(square(20.0, 26.0).reverse_subpaths().iter());
        let kept = covered(&turned, |times| times > 0).expect("an area");
        assert!((kept.area().abs() - 100.0).abs() < 1e-6);
        assert_eq!(kept.bounding_box(), Rect::new(0.0, 0.0, 10.0, 10.0));
    }

    #[test]
    fn the_two_sides_of_a_bent_line_make_one_outline() {
        // A line folded back over itself: its stroke runs over some places twice.
        let mut line = BezPath::new();
        line.move_to((0.0, 0.0));
        line.line_to((40.0, 0.0));
        line.line_to((10.0, 8.0));
        let style = Stroke::new(10.0)
            .with_join(Join::Miter)
            .with_caps(Cap::Butt);
        let sides = stroke(line.iter(), &style, &StrokeOpts::default(), 0.01);
        let whole = covered(&sides, |times| times != 0).expect("an area");
        let moves = whole.iter().filter(|el| matches!(el, PathEl::MoveTo(_)));
        assert_eq!(moves.count(), 1, "{}", whole.to_svg());
        for (x, y) in [(5.0, 0.0), (20.0, 5.0), (38.0, 0.0)] {
            assert_ne!(whole.winding((x, y).into()), 0, "({x}, {y})");
        }
        assert_eq!(whole.winding((0.0, 12.0).into()), 0);
    }

    #[test]
    fn several_paths_are_told_apart() {
        // A bar with a window cut through it and a knob on its end.
        let bar = Rect::new(0.0, 0.0, 40.0, 10.0).to_path(0.1);
        let window = Rect::new(10.0, 2.0, 20.0, 8.0).to_path(0.1);
        let knob = Rect::new(35.0, -5.0, 45.0, 15.0).to_path(0.1);
        let kept = combined(&[bar, window.reverse_subpaths(), knob], |times| {
            times(0) != 0 && times(1) == 0 || times(2) != 0
        })
        .expect("an area");
        assert!((kept.area().abs() - (400.0 - 60.0 + 200.0 - 50.0)).abs() < 1e-6);
        assert_eq!(kept.winding((15.0, 5.0).into()), 0);
        assert_ne!(kept.winding((42.0, 12.0).into()), 0);
    }

    #[test]
    fn a_path_that_is_not_finite_has_no_outline() {
        let mut lost = BezPath::new();
        lost.move_to((0.0, 0.0));
        lost.line_to((f64::NAN, 1.0));
        assert_eq!(covered(&lost, |times| times != 0), None);
        let both = [square(0.0, 1.0), lost];
        assert_eq!(combined(&both, |times| times(0) != 0), None);
    }
}
