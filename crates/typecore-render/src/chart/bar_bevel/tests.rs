//! Cases for the style bar bevel against PowerPoint's pictures.

use super::*;
use crate::fill::tight_bounds;

/// A bevel `w` by `h` points of `preset`.
fn bevel(preset: BevelPresetType, w: i32, h: i32) -> BevelSpec {
    BevelSpec {
        preset,
        width: f64::from(w) * 96.0 / 72.0,
        height: f64::from(h) * 96.0 / 72.0,
    }
}

/// What each step of `profile` makes of a face of 180 per channel.
fn on_grey(profile: &[(f64, u8)]) -> Vec<f64> {
    profile
        .iter()
        .map(|&(a, c)| (180.0 * (1.0 - a) + f64::from(c) * a).min(255.0))
        .collect()
}

/// The four edges' profiles of `b` on a face of 180, left, right,
/// bottom and top, each with its step.
fn edges(b: &BevelSpec) -> [(Vec<f64>, f64); 4] {
    Edge::ALL.map(|edge| {
        let (profile, step) = edge.profile(b);
        (on_grey(&profile), step)
    })
}

/// Asserts each edge of `b` lands within `tolerance` of PowerPoint's
/// reading at every 300 dpi pixel from 1 to 13 in (a face of 180 per
/// channel; the outermost pixel is left out, where the surface is too
/// steep for the lighting to tell apart). Past the profile's end the
/// bar is the face itself. Each case's tolerance is the worst pixel of
/// its document under the one table, which falls on the bottom edge where
/// the table fits the five documents least well.
fn assert_matches(b: &BevelSpec, readings: &[[f64; 14]; 4], tolerance: f64) {
    for ((edge, (drawn, step)), read) in ["left", "right", "bottom", "top"]
        .iter()
        .zip(edges(b))
        .zip(readings.iter())
    {
        assert!((step - PICTURE_PIXEL).abs() < 1e-9, "{edge}: step {step}");
        for (t, reading) in read.iter().enumerate().take(14).skip(1) {
            let ours = drawn.get(t).copied().unwrap_or(180.0);
            assert!(
                (ours - reading).abs() <= tolerance,
                "{edge} pixel {t}: ours {ours:.1}, PowerPoint {reading}; ours {drawn:?}"
            );
        }
    }
}

/// The theme's own bevel, `circle` 5 pt wide and 2 pt high, against
/// the bar pictures of PowerPoint 16.113.2's PDF export of the
/// chart-style probe (styles 25 to 32 and 41 to 48).
#[test]
fn the_themes_bevel_shades_each_edge_as_powerpoints_picture() {
    assert_matches(
        &bevel(BevelPresetType::Circle, 5, 2),
        &[
            [
                115., 132., 141., 149., 156., 163., 168., 170., 172., 174., 175., 177., 178., 179.,
            ],
            [
                62., 121., 128., 137., 146., 154., 161., 163., 165., 167., 169., 172., 174., 175.,
            ],
            [
                102., 112., 128., 141., 155., 163., 164., 164., 165., 165., 165., 166., 167., 169.,
            ],
            [
                180., 196., 213., 227., 239., 248., 250., 248., 244., 240., 235., 230., 224., 217.,
            ],
        ],
        14.0,
    );
}

/// A bevel three times as high rises more steeply at every depth, and
/// shades darker and further in, as the probe with a 5 by 6 pt bevel
/// drew it.
#[test]
fn a_higher_bevel_shades_as_its_steeper_surface() {
    assert_matches(
        &bevel(BevelPresetType::Circle, 5, 6),
        &[
            [
                119., 127., 126., 125., 123., 122., 124., 132., 139., 145., 150., 155., 160., 164.,
            ],
            [
                20., 49., 59., 72., 84., 97., 108., 116., 124., 131., 138., 144., 151., 155.,
            ],
            [
                133., 125., 114., 103., 94., 93., 106., 116., 130., 140., 151., 162., 163., 163.,
            ],
            [
                180., 180., 180., 180., 184., 189., 194., 201., 209., 216., 229., 238., 245., 247.,
            ],
        ],
        12.0,
    );
}

/// A bevel twice as wide reaches twice as far at the same rise, as
/// the probe with a 10 by 2 pt bevel drew it.
#[test]
fn a_wider_bevel_shades_further_in() {
    assert_matches(
        &bevel(BevelPresetType::Circle, 10, 2),
        &[
            [
                120., 141., 153., 163., 167., 169., 171., 172., 174., 175., 175., 176., 177., 177.,
            ],
            [
                68., 129., 143., 155., 158., 161., 164., 166., 167., 169., 170., 171., 172., 173.,
            ],
            [
                118., 146., 164., 165., 166., 165., 165., 166., 165., 165., 165., 166., 166., 167.,
            ],
            [
                180., 211., 235., 247., 248., 248., 247., 244., 242., 239., 234., 231., 227., 224.,
            ],
        ],
        18.0,
    );
}

/// `angle` rises straight, so every edge is one shade across the
/// bevel, as the probe with an `angle` bevel drew it.
#[test]
fn an_angle_bevel_shades_each_edge_evenly() {
    assert_matches(
        &bevel(BevelPresetType::Angle, 5, 2),
        &[
            [
                170., 167., 168., 167., 168., 167., 168., 168., 168., 168., 167., 168., 168., 168.,
            ],
            [
                163., 161., 160., 160., 160., 160., 160., 160., 160., 160., 160., 160., 160., 160.,
            ],
            [
                163., 163., 163., 163., 163., 163., 163., 163., 163., 163., 163., 163., 163., 163.,
            ],
            [
                252., 252., 252., 252., 252., 252., 252., 252., 252., 252., 252., 252., 252., 252.,
            ],
        ],
        6.0,
    );
}

/// `relaxedInset` falls away from its edge from 11 picture pixels in,
/// and there PowerPoint darkened the top edge to about 0.9 of the
/// face and the left one to 0.85 to 0.9, as the bottom and right edges
/// shade a surface rising at that angle (the probe with a
/// `relaxedInset` bevel, 5 by 2 pt; readings on a face of 180).
#[test]
fn a_surface_falling_away_shades_as_the_opposite_edge() {
    let [left, _, _, top] = edges(&bevel(BevelPresetType::RelaxedInset, 5, 2));
    let read_top = [162., 162., 161., 161., 162., 164., 167., 170.];
    for (i, read) in read_top.iter().enumerate() {
        let ours = top.0[11 + i];
        assert!(
            (ours - read).abs() <= 8.0,
            "top pixel {}: ours {ours:.1}, PowerPoint {read}",
            11 + i
        );
    }
    let read_left = [152., 154., 155., 158., 162.];
    for (i, read) in read_left.iter().enumerate() {
        let ours = left.0[11 + i];
        assert!(
            (ours - read).abs() <= 8.0,
            "left pixel {}: ours {ours:.1}, PowerPoint {read}",
            11 + i
        );
    }
}

/// The strips lay each edge's profile over the bar from that edge
/// inward, and a strip never reaches past half the bar.
#[test]
fn the_overlay_lays_each_edges_strip_from_its_edge() {
    let theme = bevel(BevelPresetType::Circle, 5, 2);
    let strips = bevel_overlay(40.0, 5.0, &theme).expect("overlay");
    assert_eq!(strips.len(), 4);
    let depth = |edge: Edge| edge.profile(&theme).0.len() as f64 * PICTURE_PIXEL;
    // Left and right as deep as their profiles; bottom and top stop at
    // half the bar's 5 px.
    let expected = [
        (
            Rect::new(0.0, 0.0, depth(Edge::Left), 5.0),
            ((0.0, 0.0), (depth(Edge::Left), 0.0)),
        ),
        (
            Rect::new(40.0 - depth(Edge::Right), 0.0, depth(Edge::Right), 5.0),
            ((40.0, 0.0), (40.0 - depth(Edge::Right), 0.0)),
        ),
        (Rect::new(0.0, 2.5, 40.0, 2.5), ((0.0, 5.0), (0.0, 2.5))),
        (Rect::new(0.0, 0.0, 40.0, 2.5), ((0.0, 0.0), (0.0, 2.5))),
    ];
    for (i, ((rect, (start, end)), edge)) in expected.iter().zip(Edge::ALL).enumerate() {
        let Item::Path(item) = &strips[i] else {
            panic!("strip {i} is not a path");
        };
        let bounds = tight_bounds(&item.path);
        for (got, want) in [
            (bounds.x, rect.x),
            (bounds.y, rect.y),
            (bounds.width, rect.width),
            (bounds.height, rect.height),
        ] {
            assert!(
                (got - want).abs() < 1e-9,
                "strip {i}: {bounds:?} against {rect:?}"
            );
        }
        let Some(Fill {
            paint: Paint::Linear(gradient),
            ..
        }) = &item.fill
        else {
            panic!("strip {i} is not a linear gradient");
        };
        let close = |p: Point, q: (f64, f64)| (p.x - q.0).abs() < 1e-9 && (p.y - q.1).abs() < 1e-9;
        assert!(
            close(gradient.start, *start) && close(gradient.end, *end),
            "strip {i} runs {:?} to {:?}",
            gradient.start,
            gradient.end
        );
        // Each strip carries its own edge's profile: its first stop as
        // `Edge::profile` gives it.
        let (a, c) = edge.profile(&theme).0[0];
        let first = gradient.stops.as_slice()[0];
        assert_eq!(first.color.rgb, Rgb::new(c, c, c), "strip {i}");
        assert!((first.color.alpha - a).abs() < 1e-9, "strip {i}");
    }
}
