use egui::{Event, Key, Modifiers};
use typecore_model::geometry::Segment;

use super::*;

/// EMU a px.
const EMU: f64 = 9525.0;

fn armed(tool: PathTool) -> EditState {
    let mut state = EditState {
        scale: 1.0,
        ..EditState::default()
    };
    state.start_path(tool);
    state.path_on(Screen {
        scale: 1.0,
        density: 2.0,
    });
    state
}

/// A click at `at`, no part of a double click; what it ended.
fn click(state: &mut EditState, at: (f64, f64)) -> Vec<Intent> {
    let mut out = state.path_press(at, false);
    out.extend(state.path_release(at));
    out
}

/// The button dragged through `samples`; what the release ended.
fn drag(state: &mut EditState, samples: &[(f64, f64)]) -> Option<Intent> {
    assert_eq!(state.path_press(samples[0], false), []);
    for at in &samples[1..] {
        state.path_drag(*at);
    }
    state.path_release(samples[samples.len() - 1])
}

fn key(state: &mut EditState, key: Key) -> Option<Intent> {
    state.path_event(&Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    })
}

/// The one contour of the path asked for: its frame, whether it closes and its segments.
fn drawn(intent: Option<Intent>) -> (ElementFrame, bool, Vec<Segment>) {
    let Some(Intent::DrawPath { frame, path }) = intent else {
        panic!("{intent:?}");
    };
    let [part] = path.parts.as_slice() else {
        panic!("{path:?}");
    };
    let [contour] = part.contours.as_slice() else {
        panic!("{path:?}");
    };
    (frame, contour.closed, contour.segments.clone())
}

#[test]
fn a_freeform_joins_the_points_clicked_and_ends_at_a_double_click() {
    let mut state = armed(PathTool::Freeform);
    for at in [(10.0, 20.0), (110.0, 20.0), (110.0, 70.0)] {
        assert_eq!(click(&mut state, at), []);
    }
    let mut out = state.path_press((110.0, 70.0), true);
    let (frame, closed, segments) = drawn(out.pop());
    assert_eq!(
        (frame.x, frame.y, frame.width, frame.height),
        (10.0, 20.0, 100.0, 50.0)
    );
    assert!(!closed);
    let ends: Vec<Segment> = [(100.0, 0.0), (100.0, 50.0)]
        .map(|(x, y)| Segment::Line {
            end: (x * EMU, y * EMU),
        })
        .to_vec();
    assert_eq!(segments, ends);
    assert!(!state.armed && state.drawing.is_none());
}

#[test]
fn a_press_on_the_first_point_closes_the_path_once_it_has_an_inside() {
    let mut state = armed(PathTool::Freeform);
    let first = (10.0, 20.0);
    assert_eq!(click(&mut state, first), []);
    assert_eq!(click(&mut state, (110.0, 20.0)), []);
    assert_eq!(click(&mut state, (110.0, 70.0)), []);
    let (_, closed, segments) = drawn(click(&mut state, (12.0, 18.0)).pop());
    assert!(closed);
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[2].end(), (0.0, 0.0));

    // Two points hold no inside: a press beside the first is a third point.
    let mut state = armed(PathTool::Freeform);
    click(&mut state, first);
    click(&mut state, (110.0, 20.0));
    assert_eq!(click(&mut state, (12.0, 18.0)), []);
    let (_, closed, segments) = drawn(key(&mut state, Key::Enter));
    assert_eq!((closed, segments.len()), (false, 2));
}

#[test]
fn a_curve_passes_its_points_along_the_line_between_their_neighbours() {
    let mut state = armed(PathTool::Curve);
    for at in [(0.0, 60.0), (60.0, 0.0), (120.0, 60.0)] {
        assert_eq!(click(&mut state, at), []);
    }
    let (_, closed, segments) = drawn(key(&mut state, Key::Escape));
    assert!(!closed);
    let Segment::Curve {
        control2, end: top, ..
    } = segments[0]
    else {
        panic!("{segments:?}");
    };
    let Segment::Curve { control1, .. } = segments[1] else {
        panic!("{segments:?}");
    };
    // The top is the middle point: both controls level with it, a sixth of 120 px away.
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6 * EMU;
    assert!(near(control2.1, top.1) && near(control1.1, top.1));
    assert!(near(top.0 - control2.0, 20.0 * EMU) && near(control1.0 - top.0, 20.0 * EMU));
}

#[test]
fn a_freeform_takes_the_way_of_a_drag_between_its_clicks() {
    let mut state = armed(PathTool::Freeform);
    click(&mut state, (0.0, 0.0));
    let along: Vec<(f64, f64)> = (0..=20).map(|i| (50.0 + 5.0 * f64::from(i), 0.0)).collect();
    assert_eq!(drag(&mut state, &along), None);
    click(&mut state, (150.0, 50.0));
    let (frame, _, segments) = drawn(key(&mut state, Key::Enter));
    assert_eq!((frame.width, frame.height), (150.0, 50.0));
    let ends: Vec<(f64, f64)> = segments.iter().map(Segment::end).collect();
    assert_eq!(
        ends,
        [(50.0, 0.0), (150.0, 0.0), (150.0, 50.0)].map(|(x, y)| (x * EMU, y * EMU))
    );
}

#[test]
fn a_scribble_ends_where_it_is_let_go_closed_on_its_first_point() {
    let mut state = armed(PathTool::Scribble);
    let (_, closed, _) = drawn(drag(
        &mut state,
        &[(0.0, 0.0), (50.0, 0.0), (50.0, 50.0), (0.0, 50.0)],
    ));
    assert!(!closed);
    let mut state = armed(PathTool::Scribble);
    let (_, closed, _) = drawn(drag(
        &mut state,
        &[
            (0.0, 0.0),
            (50.0, 0.0),
            (50.0, 50.0),
            (0.0, 50.0),
            (0.0, 3.0),
        ],
    ));
    assert!(closed);
    // A press let go where it was draws nothing and disarms the tool.
    let mut state = armed(PathTool::Scribble);
    assert_eq!(click(&mut state, (5.0, 5.0)), []);
    assert!(!state.armed && state.drawing.is_none());
}

#[test]
fn backspace_takes_the_last_point_back() {
    let mut state = armed(PathTool::Freeform);
    for at in [(0.0, 0.0), (50.0, 0.0), (50.0, 90.0)] {
        click(&mut state, at);
    }
    assert_eq!(key(&mut state, Key::Backspace), None);
    let outline = state.drawing.as_ref().unwrap().outline(Some((9.0, 9.0)));
    let points: Vec<(f64, f64)> = outline[0].0.iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(points, [(0.0, 0.0), (50.0, 0.0), (9.0, 9.0)]);
    let (frame, _, segments) = drawn(key(&mut state, Key::Enter));
    assert_eq!((frame.width, frame.height, segments.len()), (50.0, 0.0, 1));
}
