//! The labels of the narrow slices of a pie, drawn together.

use typecore_draw::Rect;
use typecore_model::chart::{
    ChartData, ChartDataLabel, ChartDataLabels, ChartLines, ChartType, ChartView3d, ShapeLook,
};
use typecore_model::schema::a;

use crate::chart::rig::{Rig, chart_data, line, series, stroked};

/// The colours of the labels' borders and of the leader lines.
const BORDER: &str = "FF00FF";
const LEADER: &str = "00AAAA";

/// The lines of a label's border and of its leader line.
fn lines() -> [a::LineProperties; 2] {
    [BORDER, LEADER].map(|hex| {
        line(&format!(
            r#"<a:ln w="3175"><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill></a:ln>"#
        ))
    })
}

/// A pie of 2, 2, 46 and 50 percent, `turned` and in 3D where `tilted`, its labels showing percents and
/// bordered, with leader lines where `led`.
fn pie<'a>(
    [border, leader]: &'a [a::LineProperties; 2],
    turned: u32,
    tilted: Option<i32>,
    led: bool,
) -> ChartData<'a> {
    let mut one = series(&[2.0, 2.0, 46.0, 50.0], "E04040");
    one.data_labels = Some(ChartDataLabels {
        show_percent: Some(true),
        show_leader_lines: Some(led),
        leader_lines: Some(ChartLines { line: Some(leader) }),
        look: ShapeLook {
            line: Some(border),
            ..ShapeLook::default()
        },
        ..ChartDataLabels::default()
    });
    let mut data = chart_data(ChartType::Pie, vec![one]);
    match tilted {
        Some(tilt) => {
            data.three_d = true;
            data.view_3d = Some(ChartView3d {
                rotation_x: Some(tilt),
                rotation_y: Some(turned),
                right_angle_axes: Some(false),
                perspective: Some(0),
                ..ChartView3d::default()
            });
        }
        None => data.first_slice_angle = Some(turned),
    }
    data
}

/// The boxes of the labels and the leader lines `data` draws.
fn drawn(data: &ChartData<'_>) -> (Vec<Rect>, usize) {
    let items = Rig::default().draw(data, 960.0, 540.0);
    let boxes = stroked(&items, BORDER).iter().map(|b| b.bounds).collect();
    (boxes, stroked(&items, LEADER).len())
}

/// How many pairs of `boxes` lie over one another.
fn pairs(boxes: &[Rect]) -> usize {
    let over = |a: &Rect, b: &Rect| {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    };
    (0..boxes.len())
        .map(|k| boxes[..k].iter().filter(|b| over(b, &boxes[k])).count())
        .sum()
}

/// `crowded`: no label of a pie is drawn over another, on a flat pie and on 3D pies seen from the top and
/// tilted; the leader line of a label that was taken from its slice is drawn where the labels state it.
#[test]
fn labels_of_narrow_slices_are_drawn_beside_one_another() {
    let lines = lines();
    let mut taken = 0;
    for tilted in [None, Some(90), Some(30)] {
        for turned in [0, 45, 60, 90, 135, 150, 225, 240, 270, 315] {
            let (boxes, leaders) = drawn(&pie(&lines, turned, tilted, true));
            assert_eq!(boxes.len(), 4, "{tilted:?} {turned}");
            assert_eq!(pairs(&boxes), 0, "{tilted:?} {turned}: {boxes:?}");
            taken += leaders;
            let (_, leaders) = drawn(&pie(&lines, turned, tilted, false));
            assert_eq!(leaders, 0, "{tilted:?} {turned}");
        }
    }
    assert!(taken > 0);
}

/// `outside`: where a slice's label is deleted the others stand where each would alone.
#[test]
fn labels_beside_a_deleted_one_are_not_kept_apart() {
    let lines = lines();
    let turned = [45, 90, 135, 225, 270, 315];
    let over = |deleted: bool| -> usize {
        turned
            .iter()
            .map(|turned| {
                let mut data = pie(&lines, *turned, None, false);
                if let Some(labels) = data.series[0].data_labels.as_mut().filter(|_| deleted) {
                    labels.per_point = vec![ChartDataLabel {
                        idx: 3,
                        labels: ChartDataLabels {
                            delete: Some(true),
                            ..ChartDataLabels::default()
                        },
                        ..ChartDataLabel::default()
                    }]
                    .into();
                }
                pairs(&drawn(&data).0)
            })
            .sum()
    };
    assert_eq!(over(false), 0);
    assert!(over(true) > 0);
}

/// A pie of several thousand slices draws every label, each where it stands alone, and none is compared
/// with the others.
#[test]
fn the_labels_of_thousands_of_slices_stay_at_their_places() {
    let lines = lines();
    let mut data = pie(&lines, 0, None, true);
    data.series[0].values = vec![1.0; 5_000];
    let (boxes, leaders) = drawn(&data);
    assert_eq!((boxes.len(), leaders), (5_000, 0));
}
