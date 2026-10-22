//! Warps: the source drawn once and laid down cell by cell, kept across calls.

use slideglance_draw::{Group, Point, Warp, WarpCell};

use super::*;

/// A list whose one item warps a source of a `hex` square over the left half onto the right
/// half, mirrored, the square's top cell darkened by `shade`.
fn warped(hex: &str, shade: f64) -> DisplayList {
    let p = Point::new;
    let source = Group::new(vec![filled(rect(0.0, 0.0, 20.0, 20.0), hex)]);
    let cells = vec![
        WarpCell {
            from: [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0)],
            to: [p(40.0, 0.0), p(20.0, 0.0), p(20.0, 20.0)],
            shade,
        },
        WarpCell {
            from: [p(0.0, 0.0), p(20.0, 20.0), p(0.0, 20.0)],
            to: [p(40.0, 0.0), p(20.0, 20.0), p(40.0, 20.0)],
            shade: 0.0,
        },
    ];
    let warp = Warp::new(source, Rect::new(0.0, 0.0, 20.0, 20.0), cells).expect("a warp");
    list(vec![Item::Warp(warp)])
}

#[test]
fn a_warp_lays_its_source_on_its_cells_and_shades_them() {
    let raster = drawn(&warped("1E90FF", 0.5));
    // Nothing on the left half, the square on the right, the darkened cell at half.
    assert_eq!(px(&raster, 5, 10), [0, 0, 0, 0]);
    assert_eq!(px(&raster, 30, 17), [30, 144, 255, 255]);
    let dark = px(&raster, 30, 3);
    assert!(dark[0] == 15 && dark[2] < 130 && dark[3] == 255, "{dark:?}");
}

#[test]
fn a_warp_source_is_drawn_once_across_calls_and_again_once_edited() {
    // A colour no other test draws, so the shared cache holds nothing of it yet.
    let first = warped("13579B", 0.0);
    assert_eq!(drawn(&first).warped(), (1, 0));
    for _ in 0..3 {
        assert_eq!(drawn(&first).warped(), (0, 1), "a later frame reuses it");
    }
    let edited = warped("13579C", 0.0);
    assert_eq!(
        drawn(&edited).warped(),
        (1, 0),
        "an edit draws the new source"
    );
    assert!(warp_source_bytes() <= WARP_CACHE_BYTES);
    release_warp_sources();
    assert_eq!(warp_source_bytes(), 0);
    assert_eq!(drawn(&first).warped(), (1, 0));
}
