//! What a scatter series draws whatever `c:scatterStyle` says, read from the PDF paths of
//! `testing/powerpoint-probes/chart-plot-area`'s `scatter-labels` document: PowerPoint 16.114 for
//! Mac drew the same line, markers and data labels under all five styles, each as the series
//! states them (a marker stating `none` draws no point but keeps its labels; a series
//! stating no marker draws the automatic one; a series stating no line draws the
//! automatic line).

use serde_json::Value;

use super::order::{H, READINGS, W, line_labels_chart};
use crate::chart::rig::{Rig, paths};

/// The label fills of the probe's two series, `RRGGBB`.
const LABEL_FILLS: [[u8; 3]; 2] = [[0xFF, 0xFF, 0x00], [0xFF, 0xC0, 0x00]];

/// The largest side, px, of a path taken for a marker.
const MARKER_MAX: f64 = 30.0;

/// The narrowest, px, a path taken for a series' line is wide.
const LINE_MIN_WIDTH: f64 = 400.0;

/// How far, px, a label box may stand from the one PowerPoint drew.
const TOLERANCE: f64 = 0.5;

/// One path of a page, reduced to what the comparison reads.
struct Mark {
    rect: [f64; 4],
    fill: Option<[u8; 3]>,
    stroke: Option<[u8; 3]>,
}

fn rgb_of(channels: &Value) -> Option<[u8; 3]> {
    let c = channels.as_array()?;
    Some([0, 1, 2].map(|i| (c[i].as_f64().expect("a channel") * 255.0).round() as u8))
}

/// The paths of one reading.
fn read_marks(slide: &Value) -> Vec<Mark> {
    slide["raw"]["paths"]
        .as_array()
        .expect("paths")
        .iter()
        .map(|p| {
            let r = p["rect"].as_array().expect("a rect");
            Mark {
                rect: [0, 1, 2, 3].map(|i| r[i].as_f64().expect("an edge")),
                fill: rgb_of(&p["fill"]),
                stroke: rgb_of(&p["stroke"]),
            }
        })
        .collect()
}

/// The paths the renderer draws for `xml`.
fn drawn_marks(xml: &str) -> Vec<Mark> {
    let space = Rig::chart_space(xml);
    let rig = Rig::default();
    let data = rig.read(&space);
    paths(&rig.draw(&data, W, H))
        .iter()
        .map(|d| Mark {
            rect: [
                d.bounds.x,
                d.bounds.y,
                d.bounds.x + d.bounds.width,
                d.bounds.y + d.bounds.height,
            ],
            fill: d.fill.map(|c| [c.rgb.r, c.rgb.g, c.rgb.b]),
            stroke: d.stroke.map(|(c, _)| [c.rgb.r, c.rgb.g, c.rgb.b]),
        })
        .collect()
}

fn width(m: &Mark) -> f64 {
    m.rect[2] - m.rect[0]
}

fn height(m: &Mark) -> f64 {
    m.rect[3] - m.rect[1]
}

/// The label boxes, in drawing order.
fn labels(marks: &[Mark]) -> Vec<&Mark> {
    marks
        .iter()
        .filter(|m| m.fill.is_some_and(|f| LABEL_FILLS.contains(&f)))
        .collect()
}

/// The markers: small filled paths that are not label boxes.
fn markers(marks: &[Mark]) -> usize {
    marks
        .iter()
        .filter(|m| {
            m.fill.is_some_and(|f| !LABEL_FILLS.contains(&f))
                && width(m) < MARKER_MAX
                && height(m) < MARKER_MAX
        })
        .count()
}

/// The series' lines: wide unfilled strokes that are neither the axes nor the gridlines.
fn lines(marks: &[Mark]) -> usize {
    marks
        .iter()
        .filter(|m| {
            m.fill.is_none()
                && width(m) > LINE_MIN_WIDTH
                && m.stroke
                    .is_some_and(|s| s != [0xFF, 0x00, 0x00] && s != [0x00, 0x00, 0xFF])
                && height(m) > 1.0
        })
        .count()
}

fn readings() -> Vec<Value> {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    readings["scatter-labels"]
        .as_array()
        .expect("the deck's slides")
        .clone()
}

/// A scatter series draws its data labels whether or not it draws markers, under every
/// scatter style, and a label stands where PowerPoint put it.
#[test]
fn a_scatter_series_without_markers_draws_its_data_labels() {
    let mut misses = Vec::new();
    let slides = readings();
    for (i, slide) in slides.iter().enumerate() {
        let want = read_marks(slide);
        let got = drawn_marks(&line_labels_chart(&slide["spec"]));
        let (want, got) = (labels(&want), labels(&got));
        if want.len() != got.len() {
            misses.push(format!(
                "slide {}: {} label boxes, PowerPoint {}",
                i + 1,
                got.len(),
                want.len()
            ));
            continue;
        }
        for (k, (g, w)) in got.iter().zip(&want).enumerate() {
            let off = (0..4)
                .map(|e| (g.rect[e] - w.rect[e]).abs())
                .fold(0.0, f64::max);
            if off > TOLERANCE {
                misses.push(format!(
                    "slide {} label {k}: {:?}, PowerPoint {:?}",
                    i + 1,
                    g.rect,
                    w.rect
                ));
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
    assert_eq!(slides.len(), 48);
}

/// The style decides neither the line nor the markers: both follow the series.
#[test]
fn the_scatter_style_leaves_the_series_line_and_markers_as_the_series_state_them() {
    let mut misses = Vec::new();
    for (i, slide) in readings().iter().enumerate() {
        let want = read_marks(slide);
        let got = drawn_marks(&line_labels_chart(&slide["spec"]));
        for (what, g, w) in [
            ("markers", markers(&got), markers(&want)),
            ("lines", lines(&got), lines(&want)),
        ] {
            if g != w {
                misses.push(format!("slide {}: {g} {what}, PowerPoint {w}", i + 1));
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
