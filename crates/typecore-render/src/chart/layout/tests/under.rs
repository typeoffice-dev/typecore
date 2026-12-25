//! Where names stand under an axis along the plot's foot, against the baselines PowerPoint 16.113.4
//! for Mac drew over `testing/powerpoint-probes/chart-plot-area`.

use serde_json::Value;

use super::probe::{ProbeFaces, READINGS, SEAT_TOLERANCE};
use super::turned::stated;
use crate::chart::common::axis::axis_text;
use crate::chart::rig::{Rig, chart_data};
use typecore_model::chart::{ChartAxis, ChartType};

/// Level names under the plot stand their baseline two thirds of their face's ascent and the
/// ascent in whole points under its foot, in nine faces at 8 to 24 pt.
#[test]
fn names_stand_under_their_axis_by_their_face() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    let mut names = 0;
    for deck in ["labels", "label-faces"] {
        for (i, slide) in readings[deck]
            .as_array()
            .expect("slides")
            .iter()
            .enumerate()
        {
            let (labels, plot) = (&slide["spec"]["labels"], &slide["boxes"]["plot"]);
            let size = labels["size"].as_u64().expect("a size") as u32;
            let foot = plot["y"].as_f64().expect("y") + plot["h"].as_f64().expect("h");
            let text = stated(size, labels["face"].as_str().expect("a face"));
            let mut data = chart_data(ChartType::Bar, Vec::new());
            data.category_axis = Some(ChartAxis {
                text_properties: Some(&text),
                ..ChartAxis::default()
            });
            let below = Rig::default().with_text(&data, &ProbeFaces, None, |chart| {
                axis_text(chart, chart.category_axis.as_ref())
                    .expect("a text")
                    .below(foot)
            });
            for span in slide["spans"].as_array().expect("spans") {
                let name = span["text"].as_str().expect("text");
                if !matches!(name.trim(), "Q1" | "Q2" | "Q3" | "Q4") {
                    continue;
                }
                names += 1;
                let read = span["y"].as_f64().expect("y");
                if (below - read).abs() > SEAT_TOLERANCE {
                    let slide = i + 1;
                    misses.push(format!(
                        "{deck} slide {slide}: {below:.2}, PowerPoint {read:.2}"
                    ));
                }
            }
        }
    }
    assert_eq!(names, 4 * 33);
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
