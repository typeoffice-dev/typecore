//! Snap candidates for a dragged box: edges and centres lined up, and equal gaps.

use slideglance_layout::snap::{Guide, Line as Edge, SnapRect, SnapTargets};

fn rect(x: f64, y: f64, width: f64, height: f64) -> SnapRect {
    SnapRect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_box_near_an_edge_or_a_centre_moves_onto_it() {
    let targets = SnapTargets::new(&[rect(100.0, 100.0, 200.0, 100.0)]);
    // Its left edge 3 from the target's left edge, far below it.
    let snap = targets.snap(rect(103.0, 400.0, 50.0, 50.0), 5.0);
    let x = snap.x.expect("the left edges line up");
    assert_eq!(x.delta, -3.0);
    assert_eq!(
        x.guides,
        vec![Guide::Align {
            at: 100.0,
            moving: Edge::Start,
            target: Edge::Start,
            from: 100.0,
            to: 450.0,
        }]
    );
    // Nothing lines up across within 5.
    assert_eq!(snap.y, None);
    // Its centre 2 off the target's centre (200): the centres line up, not an edge with a
    // centre.
    let centred = targets.snap(rect(173.0, 400.0, 50.0, 50.0), 5.0).x.unwrap();
    assert_eq!(centred.delta, 2.0);
    assert!(matches!(
        centred.guides.as_slice(),
        [Guide::Align {
            moving: Edge::Centre,
            target: Edge::Centre,
            ..
        }]
    ));
    // An edge 3 from the target's centre lines up with nothing: edges go to edges.
    assert_eq!(targets.snap(rect(203.0, 400.0, 50.0, 50.0), 5.0).x, None);
    // Out of tolerance there is no snap.
    assert_eq!(targets.snap(rect(110.0, 400.0, 50.0, 50.0), 5.0).x, None);
}

#[test]
fn the_nearest_candidate_wins_and_every_guide_it_makes_true_is_drawn() {
    let targets = SnapTargets::new(&[rect(100.0, 0.0, 50.0, 50.0), rect(300.0, 300.0, 50.0, 50.0)]);
    // Left edge 4 from 100, right edge 1 from 350: the right edge wins.
    let x = targets
        .snap(rect(104.0, 150.0, 245.0, 50.0), 5.0)
        .x
        .unwrap();
    assert_eq!(x.delta, 1.0);
    // Moved by 1 its left edge is at 105, lined up with nothing; only the right edge guide.
    assert_eq!(x.guides.len(), 1);
    // A box exactly as wide as the span lines up both edges at once.
    let both = targets
        .snap(rect(101.0, 150.0, 250.0, 50.0), 5.0)
        .x
        .unwrap();
    assert_eq!(both.delta, -1.0);
    assert_eq!(both.guides.len(), 2, "{:?}", both.guides);
}

#[test]
fn a_box_between_two_others_snaps_to_equal_gaps() {
    // Two boxes in a row with 300 between them.
    let targets = SnapTargets::new(&[rect(0.0, 0.0, 100.0, 50.0), rect(400.0, 0.0, 100.0, 50.0)]);
    // A 100 wide box with its left edge at 196: centred it would be at 200.
    let x = targets.snap(rect(196.0, 0.0, 100.0, 50.0), 5.0).x.unwrap();
    assert_eq!(x.delta, 4.0);
    assert_eq!(
        x.guides,
        vec![Guide::EqualGap {
            gap: 100.0,
            spans: vec![(100.0, 200.0, 25.0), (300.0, 400.0, 25.0)],
        }]
    );
}

#[test]
fn a_box_beside_a_pair_snaps_to_the_gap_between_them() {
    // a and b 50 apart; the dragged box comes after b.
    let targets = SnapTargets::new(&[rect(0.0, 0.0, 100.0, 50.0), rect(150.0, 0.0, 100.0, 50.0)]);
    let x = targets.snap(rect(303.0, 10.0, 100.0, 50.0), 5.0).x.unwrap();
    assert_eq!(x.delta, -3.0);
    assert_eq!(
        x.guides,
        vec![Guide::EqualGap {
            gap: 50.0,
            spans: vec![(250.0, 300.0, 30.0), (100.0, 150.0, 25.0)],
        }]
    );
    // A box that does not overlap the pair across has no neighbour to keep a gap from.
    assert_eq!(targets.snap(rect(303.0, 200.0, 100.0, 50.0), 5.0).x, None);
}

#[test]
fn a_gap_with_a_box_between_is_no_gap() {
    // c stands between a and b, so a and b have no gap of their own; a-c and c-b do.
    let targets = SnapTargets::new(&[
        rect(0.0, 0.0, 100.0, 50.0),
        rect(400.0, 0.0, 100.0, 50.0),
        rect(150.0, 0.0, 200.0, 50.0),
    ]);
    // After b, 300 would be the a-b distance; nothing near 303 but the 50 gaps.
    assert_eq!(targets.snap(rect(803.0, 0.0, 100.0, 50.0), 5.0).x, None);
    let x = targets.snap(rect(552.0, 0.0, 100.0, 50.0), 5.0).x.unwrap();
    assert_eq!(x.delta, -2.0);
}
