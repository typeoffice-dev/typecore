use std::slice;

use egui::Modifiers;
use typecore_draw::Rect;
use typecore_model::geometry::{NodeKind, polygon};

use super::*;
use crate::edit::tests::Boxes;
use crate::edit::{Asked, Dragged};

/// EMU a px.
const EMU: f64 = 9525.0;

fn node(node: usize) -> NodeRef {
    NodeRef {
        part: 0,
        contour: 0,
        node,
    }
}

/// A box 100 by 50 px with its top left at (40, 60), turned by `rotation` degrees.
fn frame(rotation: f64) -> ElementFrame {
    ElementFrame {
        x: 40.0,
        y: 60.0,
        width: 100.0,
        height: 50.0,
        rotation,
        ..ElementFrame::default()
    }
}

/// `path` in the box of `frame`, on a page that is the frame's own space.
fn stood(frame: ElementFrame, path: EditPath) -> Stood {
    Stood {
        path,
        frame,
        to_page: frame.affine().then(Affine::scale(1.0 / EMU, 1.0 / EMU)),
    }
}

/// The rectangle that fills the box of `frame`.
fn rectangle(frame: ElementFrame) -> Stood {
    let (w, h) = (frame.width * EMU, frame.height * EMU);
    let ((_, _), path) = polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], true).unwrap();
    stood(frame, path)
}

/// Point editing of `e` showing `stood`.
fn editing(stood: Stood) -> EditState {
    let key = NodeKey::new("e").unwrap();
    let mut state = EditState {
        selected: vec![key],
        scale: 1.0,
        ..EditState::default()
    };
    assert!(state.start_points());
    state.points.as_mut().unwrap().follow(stood);
    state
}

fn points(state: &EditState) -> &Points {
    state.points.as_ref().expect("the mode is on")
}

/// The kinds of the one contour shown.
fn kinds(state: &EditState) -> Vec<NodeKind> {
    points(state).path().unwrap().0.parts[0].contours[0]
        .kinds
        .clone()
}

/// What the drawing gives once `path` was written in `frame` and built: whole units, a little
/// off as the frame's own rounding puts them, and no kind but a corner.
fn built(frame: ElementFrame, path: &EditPath) -> Stood {
    let mut path = path.clone();
    let off = |p: &mut (f64, f64)| *p = (p.0.round() + 17.0, p.1.round() - 17.0);
    for contour in path.parts.iter_mut().flat_map(|p| &mut p.contours) {
        off(&mut contour.start);
        for segment in &mut contour.segments {
            match segment {
                Segment::Line { end } => off(end),
                Segment::Curve {
                    control1,
                    control2,
                    end,
                } => {
                    off(control1);
                    off(control2);
                    off(end);
                }
            }
        }
        contour.kinds.fill(NodeKind::Corner);
    }
    stood(frame, path)
}

/// Drags what is at `from` to `to`, and answers the frame and the path asked for.
fn drag(state: &mut EditState, from: (f64, f64), to: (f64, f64)) -> (ElementFrame, EditPath) {
    assert!(state.points_press(from), "nothing of the path at {from:?}");
    let Some(Drag::Points { part, from }) = state.drag.take() else {
        panic!("{:?}", state.drag);
    };
    match state.points_released(part, from, to) {
        Some(Intent::Points { frame, path, .. }) => (frame, path),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_build_that_names_the_element_anew_goes_on_with_its_points_and_its_warp_drag() {
    let mut state = editing(rectangle(frame(0.0)));
    let shown = points(&state).path().unwrap().0.clone();
    state.drag = Some(Drag::Warp {
        key: NodeKey::new("e").unwrap(),
        index: 0,
        from: (40.0, 60.0),
    });
    let renamed = NodeKey::new("plan/e").unwrap();
    state.rename(|k| (k.as_str() == "e").then(|| renamed.clone()));
    assert_eq!(state.selected.as_slice(), slice::from_ref(&renamed));
    assert_eq!(points(&state).key, renamed);
    assert_eq!(points(&state).path().unwrap().0, &shown);
    assert!(matches!(&state.drag, Some(Drag::Warp { key, .. }) if *key == renamed));
}

#[test]
fn the_element_whose_point_or_warp_handle_is_dragged_is_in_hand() {
    let mut state = editing(rectangle(frame(0.0)));
    let key = NodeKey::new("e").unwrap();
    assert!(
        state.in_hand().is_empty(),
        "an element whose points are shown is only selected"
    );
    let from = (40.0, 60.0);
    let point = Drag::Points {
        part: PointPart::Node(node(0)),
        from,
    };
    let warp = Drag::Warp {
        key: key.clone(),
        index: 0,
        from,
    };
    for drag in [point, warp] {
        state.drag = Some(drag);
        assert_eq!(state.in_hand().as_slice(), slice::from_ref(&key));
    }
}

#[test]
fn a_press_takes_the_nearest_vertex_then_the_segment_under_it() {
    let mut state = editing(rectangle(frame(0.0)));
    let part = |s: &EditState, x: f64, y: f64| points(s).part_at(Point::new(x, y), 2.0);
    // At two screen points a px a vertex is taken 3 px away, on the farther axis.
    assert_eq!(part(&state, 42.9, 57.1), Some(PointPart::Node(node(0))));
    assert_eq!(part(&state, 137.5, 108.0), Some(PointPart::Node(node(2))));
    let Some(PointPart::Segment(segment, t)) = part(&state, 90.0, 57.0) else {
        panic!("the top edge is not taken");
    };
    assert_eq!((segment.segment, t), (0, 0.5));
    assert_eq!(part(&state, 90.0, 85.0), None, "the inside");
    // A curve's handles stand a third of the way along each side of the vertex selected alone.
    let points = state.points.as_mut().unwrap();
    let path = &mut points.shown.as_mut().unwrap().path;
    path.set_kind(node(1), NodeKind::Straight).unwrap();
    let handle = points.selected();
    assert_eq!(handle, None, "no vertex is selected");
    points.node = Some(node(1));
    let after = points.selected().unwrap().after.unwrap();
    let at = points.path().unwrap().1.apply(Point::new(after.0, after.1));
    assert_eq!(
        points.part_at(at, 2.0),
        Some(PointPart::Handle(node(1), HandleSide::After))
    );
}

#[test]
fn a_vertex_goes_as_far_as_the_pointer_whatever_the_elements_turn() {
    for rotation in [0.0, 30.0, 200.0] {
        let mut state = editing(rectangle(frame(rotation)));
        let on = |s: &EditState, i: usize| {
            let (path, to_page) = points(s).path().unwrap();
            let (x, y) = path.nodes()[i].point;
            to_page.apply(Point::new(x, y))
        };
        let (corner, other) = (on(&state, 0), on(&state, 2));
        // Pressed two px beside it, the vertex keeps that distance from the pointer.
        let from = (corner.x + 2.0, corner.y - 1.0);
        let (framed, written) = drag(&mut state, from, (from.0 - 30.0, from.1 - 20.0));
        let after = stood(framed, written);
        for (i, x, y) in [(0, corner.x - 30.0, corner.y - 20.0), (2, other.x, other.y)] {
            let (px, py) = after.path.nodes()[i].point;
            let p = after.to_page.apply(Point::new(px, py));
            assert!(
                (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6,
                "{rotation}: vertex {i} is written at {p:?}, not at ({x}, {y})"
            );
        }
        assert_eq!(
            points(&state).node,
            Some(node(0)),
            "the vertex stays selected"
        );
    }
}

#[test]
fn a_drag_of_a_segment_adds_a_vertex_there_and_moves_it() {
    let mut state = editing(rectangle(frame(0.0)));
    let (framed, written) = drag(&mut state, (90.0, 60.0), (90.0, 40.0));
    assert_eq!((framed.y, framed.height), (40.0, 70.0));
    assert_eq!(written.nodes().len(), 5);
    assert_eq!(points(&state).node, Some(node(1)));
    assert_eq!(
        points(&state).selected().unwrap().point,
        (50.0 * EMU, -20.0 * EMU)
    );
}

#[test]
fn a_corners_handles_stand_a_third_along_its_edges_and_bend_them() {
    let mut state = editing(rectangle(frame(0.0)));
    assert!(state.points_press((40.0, 60.0)));
    state.drag = None;
    let corner = points(&state).selected().unwrap();
    let third = 1.0 / 3.0;
    let near = |a: Option<(f64, f64)>, b: (f64, f64)| {
        let (x, y) = a.expect("a handle");
        assert!(
            (x / EMU - b.0).abs() < 1e-6 && (y / EMU - b.1).abs() < 1e-6,
            "{x} {y}"
        );
    };
    near(corner.after, (100.0 * third, 0.0));
    near(corner.before, (0.0, 50.0 * third));
    let from = (40.0 + 100.0 * third, 60.0);
    let (_, written) = drag(&mut state, from, (from.0, 40.0));
    let contour = &written.parts[0].contours[0];
    assert!(matches!(contour.segments[0], Segment::Curve { .. }));
    let lines = contour.segments[1..].iter();
    assert!(lines.clone().all(|s| matches!(s, Segment::Line { .. })));
}

#[test]
fn a_build_of_an_edit_keeps_the_kinds_and_an_older_one_leaves_the_path_shown() {
    let mut state = editing(rectangle(frame(0.0)));
    let path = &mut state.points.as_mut().unwrap().shown.as_mut().unwrap().path;
    path.set_kind(node(0), NodeKind::Smooth).unwrap();
    let given = kinds(&state);
    let first = drag(&mut state, (40.0, 60.0), (30.0, 50.0));
    let second = drag(&mut state, (30.0, 50.0), (20.0, 45.0));
    let shown = points(&state).path().unwrap().0.clone();
    let follow = |s: &mut EditState, now: Stood| s.points.as_mut().unwrap().follow(now);
    // The first edit's build arrives after the second was asked for.
    follow(&mut state, built(first.0, &first.1));
    assert_eq!(
        points(&state).path().unwrap().0,
        &shown,
        "the second edit is shown"
    );
    let now = built(second.0, &second.1);
    follow(&mut state, now.clone());
    assert_eq!(kinds(&state), given);
    assert_eq!(points(&state).node, Some(node(0)));
    let (path, to_page) = points(&state).path().unwrap();
    assert_eq!(
        (path.nodes()[2].point, to_page),
        (now.path.nodes()[2].point, now.to_page),
        "the path is the drawing's"
    );
    // The element moved with its outline as it was keeps them too.
    let mut moved = now.clone();
    moved.frame.x += 25.0;
    moved.to_page = Affine::translate(25.0, 0.0).then(now.to_page);
    follow(&mut state, moved.clone());
    assert_eq!(kinds(&state), given);
    assert_eq!(points(&state).path().unwrap().1, moved.to_page);
    // Another outline, as an undo gives it, is read as it is drawn.
    follow(&mut state, rectangle(frame(0.0)));
    assert_eq!(kinds(&state), [NodeKind::Corner; 4]);
}

#[test]
fn a_menu_row_edits_what_the_secondary_press_landed_on() {
    let nothing = Boxes(Vec::new());
    let offered = [
        PointEdit::Add,
        PointEdit::Delete,
        PointEdit::Open,
        PointEdit::Close,
        PointEdit::Kind(NodeKind::Smooth),
        PointEdit::DeleteSegment,
        PointEdit::Segment(SegmentKind::Curved),
    ];
    let press = |s: &mut EditState, at: (f64, f64)| {
        assert_eq!(s.context_press(&nothing, None, at), []);
        offered.map(|edit| points(s).offers(edit))
    };
    let made = |s: &mut EditState, edit: PointEdit| match s
        .answer(Asked::Point(edit), &nothing, |_| false)
        .as_slice()
    {
        [Intent::Points { path, .. }] => path.clone(),
        other => panic!("{edit:?}: {other:?}"),
    };

    // A vertex: it is selected, and its rows act on it.
    let mut state = editing(rectangle(frame(0.0)));
    assert_eq!(
        press(&mut state, (140.0, 60.0)),
        [true, true, true, false, true, false, false]
    );
    assert_eq!(points(&state).node, Some(node(1)));
    assert!(points(&state).stands(PointEdit::Kind(NodeKind::Corner)));
    let path = made(&mut state, PointEdit::Kind(NodeKind::Smooth));
    assert_eq!(path.parts[0].contours[0].kinds[1], NodeKind::Smooth);
    assert_eq!(points(&state).node, Some(node(1)), "its handles stay drawn");
    press(&mut state, (140.0, 60.0));
    assert!(points(&state).stands(PointEdit::Kind(NodeKind::Smooth)));
    assert_eq!(made(&mut state, PointEdit::Delete).nodes().len(), 3);
    assert_eq!(points(&state).node, None);

    // A segment: a vertex where it was pressed, selected; or the segment curved, or out.
    let mut state = editing(rectangle(frame(0.0)));
    assert_eq!(
        press(&mut state, (65.0, 60.0)),
        [true, false, true, false, false, true, true]
    );
    assert_eq!(points(&state).node, None);
    let path = made(&mut state, PointEdit::Add);
    assert_eq!(path.nodes()[1].point, (25.0 * EMU, 0.0));
    assert_eq!(points(&state).node, Some(node(1)));
    press(&mut state, (90.0, 110.0));
    assert!(points(&state).stands(PointEdit::Segment(SegmentKind::Straight)));
    made(&mut state, PointEdit::Segment(SegmentKind::Curved));
    let (path, to_page) = points(&state).path().unwrap();
    let bottom = path.parts[0].contours[0].segments[3];
    let start = path.nodes()[3].point;
    let (x, y) = bottom.point_at(start, 0.5);
    let on = to_page.apply(Point::new(x, y));
    press(&mut state, (on.x, on.y));
    assert!(points(&state).stands(PointEdit::Segment(SegmentKind::Curved)));
    let path = made(&mut state, PointEdit::DeleteSegment);
    assert!(!path.parts[0].contours[0].closed);
    // The path is open now: any part of it offers to close it, and none to open it or to take a
    // segment out.
    let offers = press(&mut state, (140.0, 85.0));
    assert_eq!((offers[2], offers[3], offers[5]), (false, true, false));
    assert!(made(&mut state, PointEdit::Close).parts[0].contours[0].closed);

    // Beside the path the points are left, and nothing of the path is edited.
    assert_eq!(
        state.context_press(&nothing, None, (300.0, 300.0)),
        [Intent::Select(Vec::new())]
    );
    assert!(state.points.is_none());
    assert_eq!(
        state.answer(Asked::Point(PointEdit::Close), &nothing, |_| false),
        []
    );
}

#[test]
fn a_vertex_added_at_a_vertex_stands_where_the_press_was() {
    let nothing = Boxes(Vec::new());
    let mut state = editing(rectangle(frame(0.0)));
    state.context_press(&nothing, None, (39.0, 60.0));
    let intents = state.answer(Asked::Point(PointEdit::Add), &nothing, |_| false);
    let [Intent::Points { frame, path, .. }] = intents.as_slice() else {
        panic!("{intents:?}");
    };
    assert_eq!((frame.x, frame.width), (39.0, 101.0));
    let at: Vec<(f64, f64)> = path.nodes()[..3]
        .iter()
        .map(|n| (n.point.0 / EMU, n.point.1 / EMU))
        .collect();
    assert_eq!(at, [(1.0, 0.0), (0.0, 0.0), (101.0, 0.0)]);
    assert_eq!(
        points(&state).node,
        Some(node(0)),
        "the vertex pressed stays selected"
    );
}

#[test]
fn a_refused_edit_shows_the_path_as_it_is_drawn() {
    let drawn = rectangle(frame(0.0));
    let mut state = editing(drawn.clone());
    drag(&mut state, (40.0, 60.0), (30.0, 50.0));
    assert_ne!(points(&state).path().unwrap().0, &drawn.path);
    state.points_refused();
    state.points.as_mut().unwrap().follow(drawn.clone());
    assert_eq!(points(&state).path().unwrap().0, &drawn.path);
}

#[test]
fn escape_and_a_press_beside_the_path_end_the_mode() {
    let mut state = editing(rectangle(frame(0.0)));
    let selected = state.selected.clone();
    let key = |key: Key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let nothing = Boxes(Vec::new());
    assert_eq!(state.event(&key(Key::Enter), &nothing, |_| true), []);
    assert!(state.points.is_some());
    assert!(
        state.points_event(&key(Key::ArrowLeft)),
        "an arrow key moves the element"
    );
    assert!(state.points.is_some());
    assert_eq!(
        state.event(&key(Key::Escape), &nothing, |_| true),
        [Intent::Select(Vec::new())]
    );
    assert_eq!((&state.points, state.selected.len()), (&None, 0));

    let mut state = editing(rectangle(frame(0.0)));
    assert!(
        !state.points_press((300.0, 300.0)),
        "the press is another's"
    );
    assert_eq!((&state.points, &state.drag), (&None, &None));
    assert_eq!(state.selected, selected);
}

#[test]
fn a_press_on_the_path_goes_nowhere_without_a_drag() {
    let mut state = editing(rectangle(frame(0.0)));
    assert!(state.points_press((40.0, 60.0)));
    let Some(Drag::Points { part, from }) = state.drag.clone() else {
        panic!("{:?}", state.drag);
    };
    assert_eq!(state.points_released(part, from, from), None);
    assert_eq!(points(&state).node, Some(node(0)));
    // What a drag would leave is shown and changes nothing kept.
    let shown = points(&state).path().unwrap().0.clone();
    let (path, moved) = points(&state)
        .dragged(part, point(from), point((20.0, 60.0)))
        .unwrap();
    let dragged = Dragged::Points { path, node: moved };
    let screen = |p: Point| egui::pos2(p.x as f32, p.y as f32);
    let marks = crate::point_marks::marks(
        points(&state),
        Some(&dragged),
        egui::vec2(7.0, 7.0),
        &screen,
    )
    .unwrap();
    assert_eq!(marks.nodes[0].1.center(), egui::pos2(20.0, 60.0));
    assert_eq!(marks.lines.len(), 1);
    assert!(marks.lines[0].1);
    // The vertex selected shows a handle a third of the way along each edge beside it.
    let [
        (HandleSide::Before, _, before),
        (HandleSide::After, _, after),
    ] = marks.handles.as_slice()
    else {
        panic!("{:?}", marks.handles);
    };
    let third = |to| egui::pos2(20.0, 60.0).lerp(to, 1.0 / 3.0);
    assert!(before.center().distance(third(egui::pos2(40.0, 110.0))) < 1e-3);
    assert!(after.center().distance(third(egui::pos2(140.0, 60.0))) < 1e-3);
    assert_eq!(points(&state).path().unwrap().0, &shown);
    let bounds = Rect::covering([Point::new(20.0, 60.0), Point::new(140.0, 110.0)]);
    let drawn = Rect::covering(
        marks.lines[0]
            .0
            .iter()
            .map(|p| Point::new(f64::from(p.x), f64::from(p.y))),
    );
    assert_eq!(drawn, bounds);
}
