//! Every data label of the box and whisker slides of `testing/powerpoint-probes/chartex-drawing`
//! (`labels` slides 22 to 27), compared with the chart the renderer draws from the probe's
//! data in its frame: where PowerPoint put the pen, the box's side or the box's middle by the
//! position, and the baseline. A position across is read from the centre of the label's box, and
//! the text is measured in DejaVu Sans where PowerPoint set it in Calibri, so the plot and its
//! tick labels stand a pixel apart and only the distance from the box counts.

use super::readings_box_labels::{draw, labels_at, probe_chart};
use crate::chart::rig::{last_width, near, runs_of};

/// `(position, text, anchor, baseline)` in pt from the frame's top left, the boxes' centres at
/// [`CENTRES`]: the anchor is the
/// pen for an unstated position and `r`, the label's right end for `l` and its middle for
/// `t`, `b` and `ctr`, whose widths are those of Calibri.
const PROBE: [(&str, &str, f64, f64); 77] = [
    // slide 22
    ("", "8", 267.52, 371.52),
    ("", "24", 267.54, 216.48),
    ("", "41", 236.75, 51.6),
    ("", "11.5", 342.9, 337.68),
    ("", "15", 342.88, 303.6),
    ("", "21.5", 342.9, 240.72),
    ("", "17.88888889", 238.42, 275.76),
    ("", "9", 698.02, 361.92),
    ("", "35", 698.04, 109.92),
    ("", "13", 773.38, 323.04),
    ("", "18", 773.38, 274.56),
    ("", "24.5", 773.41, 211.68),
    ("", "19.11111111", 668.92, 263.76),
    // slide 23
    ("t", "8", 235.22, 366.72),
    ("t", "24", 235.22, 211.68),
    ("t", "41", 235.22, 45.36),
    ("t", "11.5", 235.215, 332.64),
    ("t", "15", 235.22, 298.8),
    ("t", "21.5", 235.215, 235.92),
    ("t", "17.88888889", 235.22, 267.84),
    ("t", "9", 665.72, 356.88),
    ("t", "35", 665.72, 104.88),
    ("t", "13", 665.72, 318.24),
    ("t", "18", 665.72, 269.76),
    ("t", "24.5", 665.715, 206.64),
    ("t", "19.11111111", 665.72, 256.08),
    // slide 24
    ("b", "8", 235.22, 376.32),
    ("b", "24", 235.22, 221.28),
    ("b", "41", 235.22, 58.08),
    ("b", "11.5", 235.215, 342.48),
    ("b", "15", 235.22, 308.4),
    ("b", "21.5", 235.215, 245.52),
    ("b", "17.88888889", 235.22, 283.44),
    ("b", "9", 665.72, 366.72),
    ("b", "35", 665.72, 114.72),
    ("b", "13", 665.72, 327.84),
    ("b", "18", 665.72, 279.36),
    ("b", "24.5", 665.715, 216.48),
    ("b", "19.11111111", 665.72, 271.68),
    // slide 25
    ("l", "8", 202.92, 371.52),
    ("l", "24", 202.9, 216.48),
    ("l", "41", 233.69, 51.6),
    ("l", "11.5", 127.53, 337.68),
    ("l", "15", 127.56, 303.6),
    ("l", "21.5", 127.53, 240.72),
    ("l", "17.88888889", 232.02, 275.76),
    ("l", "9", 633.42, 361.92),
    ("l", "35", 633.4, 109.92),
    ("l", "13", 558.06, 323.04),
    ("l", "18", 558.06, 274.56),
    ("l", "24.5", 558.03, 211.68),
    ("l", "19.11111111", 662.52, 263.76),
    // slide 26
    ("r", "8", 267.52, 371.52),
    ("r", "24", 267.54, 216.48),
    ("r", "41", 236.75, 51.6),
    ("r", "11.5", 342.9, 337.68),
    ("r", "15", 342.88, 303.6),
    ("r", "21.5", 342.9, 240.72),
    ("r", "17.88888889", 238.42, 275.76),
    ("r", "9", 698.02, 361.92),
    ("r", "35", 698.04, 109.92),
    ("r", "13", 773.38, 323.04),
    ("r", "18", 773.38, 274.56),
    ("r", "24.5", 773.41, 211.68),
    ("r", "19.11111111", 668.92, 263.76),
    // slide 27
    ("ctr", "8", 235.22, 371.52),
    ("ctr", "24", 235.22, 216.48),
    ("ctr", "11.5", 235.215, 337.68),
    ("ctr", "15", 235.22, 303.6),
    ("ctr", "21.5", 235.215, 240.72),
    ("ctr", "17.88888889", 235.22, 275.76),
    ("ctr", "9", 665.72, 361.92),
    ("ctr", "35", 665.72, 109.92),
    ("ctr", "13", 665.72, 323.04),
    ("ctr", "18", 665.72, 274.56),
    ("ctr", "24.5", 665.715, 211.68),
    ("ctr", "19.11111111", 665.72, 263.76),
];

/// The centres of the probe's two boxes, pt.
const CENTRES: [f64; 2] = [235.2, 665.76];

/// The most a label may stand from where PowerPoint put it, px: a baseline is snapped to
/// 0.24 pt in the PDF, and the boxes are 0.5 px narrower than PowerPoint's.
const TOLERANCE: f64 = 0.5;

#[test]
fn the_labels_stand_where_powerpoint_drew_them() {
    let scale = 96.0 / 72.0;
    let mut off = Vec::new();
    let mut compared = 0;
    for position in ["", "t", "b", "l", "r", "ctr"] {
        let (items, boxes) = draw(&probe_chart(&labels_at(position)));
        for (_, text, anchor, baseline) in PROBE.iter().filter(|row| row.0 == position) {
            // The value axis and the categories are drawn as well; a data label stands right of them.
            let run = runs_of(&items, text)
                .into_iter()
                .rfind(|r| r.x > 100.0)
                .unwrap_or_else(|| panic!("{position}: no label {text}"));
            let width = last_width(&items, text);
            let x = match position {
                "l" => run.x + width,
                "t" | "b" | "ctr" => run.x + width / 2.0,
                _ => run.x,
            };
            let second = usize::from(*anchor > 450.0);
            let (dx, dy) = (
                (x - boxes[second].centre) - (anchor - CENTRES[second]) * scale,
                run.y - baseline * scale,
            );
            compared += 1;
            if !(near(dx, 0.0, TOLERANCE) && near(dy, 0.0, TOLERANCE)) {
                off.push(format!("{position} {text}: dx {dx:.3} dy {dy:.3}"));
            }
        }
    }
    assert_eq!(compared, PROBE.len());
    assert!(off.is_empty(), "{off:#?}");
}
