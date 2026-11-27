//! The data labels of a box and whisker chart, each pinned to what PowerPoint 16.114 drew
//! for `testing/powerpoint-probes/chartex-drawing` (`labels` slides 22 to 27: two boxes of
//! nine deals each, the first with an outlier, a label at each position).

use slideglance_color::Rgb;
use slideglance_draw::Item;

use super::readings::{FRAME, TICK_LABELS, VALUES, columns, draw_text};
use super::{Rig, data_of, space};
use crate::chart::chartex::MAX_LABELS;
use crate::chart::chartex::boxes::DOT_RADIUS;
use crate::chart::chartex::look::{PX_PER_PT, ascent, line_height};
use crate::chart::rig::{Drawn, Run, filled, last_width, near, paths, runs, runs_of};

const FIRST: [f64; 9] = [8.0, 11.0, 12.0, 14.0, 15.0, 17.0, 19.0, 24.0, 41.0];
const SECOND: [f64; 9] = [9.0, 12.0, 14.0, 16.0, 18.0, 19.0, 22.0, 27.0, 35.0];

/// How far a label stands from the mean's X: 3.2 pt beside its centre and 3.0 pt above or
/// below it (`labels` slides 22 to 27, read from the pen and the box of the mean's label).
const MEAN_REACH: (f64, f64) = (3.2 * PX_PER_PT, 4.0);

const SHOWN: &str = r#"<cx:visibility seriesName="0" categoryName="0" value="1"/>"#;
const PROBE_VISIBILITY: &str = r#"meanLine="0" meanMarker="1" nonoutliers="0" outliers="1""#;
const YELLOW: &str = r#"<cx:spPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill></cx:spPr>"#;

pub(super) fn deals() -> String {
    let categories: Vec<String> = (0..18)
        .map(|i| if i < 9 { "Q1" } else { "Q2" }.to_owned())
        .collect();
    let values: Vec<f64> = FIRST.iter().chain(&SECOND).copied().collect();
    data_of(&[categories], &values)
}

/// The probe's chart: one series of `deals` stating `labels` before its data and
/// `visibility` for its layout, over axes with no tick labels so that the only numbers
/// drawn are the data labels'.
fn chart(labels: &str, visibility: &str) -> String {
    format!(
        concat!(
            r#"<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="boxWhisker">{}"#,
            r#"<cx:dataId val="0"/><cx:layoutPr><cx:visibility {}/>"#,
            r#"<cx:statistics quartileMethod="exclusive"/></cx:layoutPr></cx:series></cx:plotAreaRegion>"#,
            r#"<cx:axis id="0"><cx:catScaling gapWidth="1"/></cx:axis>"#,
            r#"<cx:axis id="1"><cx:valScaling/><cx:majorGridlines/></cx:axis></cx:plotArea>"#,
        ),
        labels, visibility
    )
}

/// [`chart`] over axes with tick labels, as the probe draws it.
pub(super) fn probe_chart(labels: &str) -> String {
    chart(labels, PROBE_VISIBILITY).replace("</cx:axis>", "<cx:tickLabels/></cx:axis>")
}

pub(super) fn labels_at(position: &str) -> String {
    let pos = if position.is_empty() {
        String::new()
    } else {
        format!(r#" pos="{position}""#)
    };
    format!("<cx:dataLabels{pos}>{SHOWN}</cx:dataLabels>")
}

/// A box as drawn: its centre, width, top and height, and the values at its top and foot.
pub(super) struct Boxed {
    pub centre: f64,
    width: f64,
    top: f64,
    height: f64,
    q1: f64,
    q3: f64,
}

impl Boxed {
    /// The y of `value`, by the box's own scale.
    fn y(&self, value: f64) -> f64 {
        self.top + (self.q3 - value) / (self.q3 - self.q1) * self.height
    }
}

/// What a label shows and the mark it stands against, px from the mark's centre to its edge
/// across and up.
struct Spec {
    text: &'static str,
    value: f64,
    reach: (f64, f64),
    outlier: bool,
}

fn spec(text: &'static str, value: f64, reach: (f64, f64)) -> Spec {
    Spec {
        text,
        value,
        reach,
        outlier: false,
    }
}

/// The marks of the two boxes: whisker ends as wide as a cap, quartiles and median as wide as
/// the box, the mean, and the first box's outlier.
fn specs(boxes: &[Boxed; 2]) -> [Vec<Spec>; 2] {
    let cap = |b: &Boxed| (b.width * 0.3 / 2.0, 0.0);
    let flat = |b: &Boxed| (b.width / 2.0, 0.0);
    let [one, two] = boxes;
    [
        vec![
            spec("8", 8.0, cap(one)),
            spec("24", 24.0, cap(one)),
            spec("11.5", 11.5, flat(one)),
            spec("15", 15.0, flat(one)),
            spec("21.5", 21.5, flat(one)),
            spec("17.88888889", 161.0 / 9.0, MEAN_REACH),
            Spec {
                outlier: true,
                ..spec("41", 41.0, (DOT_RADIUS, DOT_RADIUS))
            },
        ],
        vec![
            spec("9", 9.0, cap(two)),
            spec("35", 35.0, cap(two)),
            spec("13", 13.0, flat(two)),
            spec("18", 18.0, flat(two)),
            spec("24.5", 24.5, flat(two)),
            spec("19.11111111", 172.0 / 9.0, MEAN_REACH),
        ],
    ]
}

/// What `chart` draws over `data`, and the two boxes in it.
fn draw_over(data: &str, chart: &str) -> (Vec<Item>, [Boxed; 2]) {
    let rig = Rig::default();
    let space = space(data, chart, "");
    let items = rig.draw_text(&rig.read(&space), FRAME);
    let mut boxes: Vec<_> = filled(&items, "4472C4")
        .into_iter()
        .filter(|d| d.bounds.height > 9.6)
        .collect();
    boxes.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
    let boxed = |b: &Drawn, q1: f64, q3: f64| Boxed {
        centre: b.bounds.x + b.bounds.width / 2.0,
        width: b.bounds.width,
        top: b.bounds.y,
        height: b.bounds.height,
        q1,
        q3,
    };
    assert_eq!(boxes.len(), 2, "two boxes");
    let pair = [boxed(&boxes[0], 11.5, 21.5), boxed(&boxes[1], 13.0, 24.5)];
    (items, pair)
}

/// What `chart` draws over the deals, and the two boxes in it.
pub(super) fn draw(chart: &str) -> (Vec<Item>, [Boxed; 2]) {
    draw_over(&deals(), chart)
}

/// Where the pen starts and the baseline of the label of `mark` at `position` on `boxed`,
/// the text `width` wide.
fn expected(position: &str, boxed: &Boxed, mark: &Spec, width: f64) -> (f64, f64) {
    let size = 7.92 * PX_PER_PT;
    let (height, up) = (line_height(size), ascent(size));
    let (x, y) = (boxed.centre, boxed.y(mark.value));
    let (across, above) = mark.reach;
    match position {
        "l" => (x - across - width, y - height / 2.0 + up),
        "t" => (x - width / 2.0, y - above - height + up),
        "b" => (x - width / 2.0, y + above + up),
        "ctr" => (x - width / 2.0, y - height / 2.0 + up),
        _ => (x + across, y - height / 2.0 + up),
    }
}

/// The runs of `items` that are numbers.
fn numbers(items: &[Item]) -> Vec<Run> {
    runs(items)
        .into_iter()
        .filter(|r| r.text.parse::<f64>().is_ok())
        .collect()
}

/// `labels` slides 22 to 27: a label stands against its mark with its edge on the mark's
/// edge; an unstated position is `r`, and `ctr` draws no label for an outlier.
#[test]
fn a_label_stands_against_the_mark_of_its_statistic() {
    for position in ["", "r", "l", "t", "b", "ctr"] {
        let (items, boxes) = draw(&chart(&labels_at(position), PROBE_VISIBILITY));
        let mut shown = 0;
        for (boxed, marks) in boxes.iter().zip(specs(&boxes)) {
            for mark in marks {
                let found = runs_of(&items, mark.text);
                if mark.outlier && position == "ctr" {
                    assert!(found.is_empty(), "{position}: {}", mark.text);
                    continue;
                }
                assert_eq!(found.len(), 1, "{position}: {}", mark.text);
                let (x, baseline) = expected(position, boxed, &mark, last_width(&items, mark.text));
                assert!(
                    near(found[0].x, x, 0.01) && near(found[0].y, baseline, 0.01),
                    "{position} {}: {:?} against {x} {baseline}",
                    mark.text,
                    (found[0].x, found[0].y)
                );
                shown += 1;
            }
        }
        let numbers = numbers(&items).len();
        assert_eq!(numbers, shown, "{position}: only the labels are numbers");
        assert_eq!(shown, if position == "ctr" { 12 } else { 13 }, "{position}");
    }
}

/// `labels` slides 22 to 27: every label is the label grey, `ctr` and `b` as well.
#[test]
fn a_label_is_the_label_grey_at_every_position() {
    for position in ["", "l", "t", "b", "ctr"] {
        let (items, _) = draw(&chart(&labels_at(position), PROBE_VISIBILITY));
        let all = numbers(&items);
        assert!(!all.is_empty(), "{position}");
        for run in all {
            assert_eq!(
                run.fill.map(|c| c.rgb),
                Some(Rgb::new(0x59, 0x59, 0x59)),
                "{position}: {}",
                run.text
            );
        }
    }
}

/// A mark that is not drawn has no label, and an inner point has one where it is not at a
/// whisker's end: PowerPoint 16.114 for Mac drew 26 labels on the probe's two boxes with
/// their inner points shown (`testing/powerpoint-probes/unprobed-rows`, `chartex` slide 3).
#[test]
fn a_label_follows_the_mark_it_stands_against() {
    let count = |labels: &str, visibility: &str| {
        let (items, _) = draw(&chart(labels, visibility));
        (
            numbers(&items).len(),
            !runs_of(&items, "41").is_empty(),
            !runs_of(&items, "17.88888889").is_empty(),
        )
    };
    let shown = labels_at("");
    assert_eq!(count(&shown, PROBE_VISIBILITY), (13, true, true));
    assert_eq!(
        count(
            &shown,
            r#"meanLine="0" meanMarker="1" nonoutliers="0" outliers="0""#
        ),
        (12, false, true),
        "outliers hidden"
    );
    assert_eq!(
        count(
            &shown,
            r#"meanLine="0" meanMarker="0" nonoutliers="0" outliers="1""#
        ),
        (11, true, false),
        "mean marker hidden"
    );
    assert_eq!(
        count(
            &shown,
            r#"meanLine="0" meanMarker="1" nonoutliers="1" outliers="1""#
        ),
        (26, true, true),
        "inner points are labelled but at the whiskers' ends"
    );
    let off = r#"<cx:dataLabels><cx:visibility seriesName="0" categoryName="0" value="0"/></cx:dataLabels>"#;
    assert_eq!(count(off, PROBE_VISIBILITY).0, 0, "values off");
    assert_eq!(count("", PROBE_VISIBILITY).0, 0, "no data labels");
}

/// A label's own `cx:spPr` draws its box, one to each label.
#[test]
fn a_label_has_the_box_its_series_states() {
    let labels = format!(r#"<cx:dataLabels pos="r">{YELLOW}{SHOWN}</cx:dataLabels>"#);
    let (items, _) = draw(&chart(&labels, PROBE_VISIBILITY));
    let boxes = filled(&items, "FFFF00");
    assert_eq!(boxes.len(), 13);
    let height = line_height(7.92 * PX_PER_PT);
    assert!(boxes.iter().all(|b| near(b.bounds.height, height, 0.01)));
}

/// A chart of more marks than the cap labels the first of them.
#[test]
fn the_labels_of_a_box_and_whisker_are_capped() {
    let n = 3000;
    let categories: Vec<String> = (0..n * 3).map(|i| format!("c{}", i / 3)).collect();
    let values: Vec<f64> = (0..n * 3).map(|i| 1.0 + (i * 7 % 31) as f64).collect();
    let rig = Rig::default();
    let space = space(
        &data_of(&[categories], &values),
        &chart(&labels_at(""), PROBE_VISIBILITY),
        "",
    );
    let items = rig.draw_text(&rig.read(&space), FRAME);
    let labelled = numbers(&items).len();
    assert_eq!(labelled, MAX_LABELS);
}

/// A value axis in thousands divides the labels too, as it does a column's.
#[test]
fn a_label_is_divided_by_the_value_axis_unit() {
    let categories: Vec<String> = (0..18)
        .map(|i| if i < 9 { "Q1" } else { "Q2" }.to_owned())
        .collect();
    let values: Vec<f64> = FIRST.iter().chain(&SECOND).map(|v| v * 1000.0).collect();
    let chart = chart(&labels_at(""), PROBE_VISIBILITY).replace(
        "<cx:valScaling/>",
        r#"<cx:valScaling/><cx:units unit="thousands"/>"#,
    );
    let (items, _) = draw_over(&data_of(&[categories], &values), &chart);
    assert!(!runs_of(&items, "11.5").is_empty() && runs_of(&items, "11500").is_empty());
    assert_eq!(numbers(&items).len(), 13);
}

/// A label's own `cx:numFmt` formats its number, a box and whisker chart's and a column
/// chart's alike: PowerPoint 16.114 for Mac wrote `41.00`, `17.89` and `10.00` under labels
/// stating `0.00` (`testing/powerpoint-probes/unprobed-rows`, `chartex` slides 5 and 6).
#[test]
fn a_labels_own_number_format_applies() {
    let format = r#"<cx:numFmt formatCode="0.00" sourceLinked="0"/>"#;
    let (items, _) = draw(&chart(
        &format!(r#"<cx:dataLabels pos="r">{format}{SHOWN}</cx:dataLabels>"#),
        PROBE_VISIBILITY,
    ));
    assert!(!runs_of(&items, "41.00").is_empty() && runs_of(&items, "41").is_empty());
    assert!(!runs_of(&items, "17.89").is_empty());
    let rig = Rig::default();
    let labels = format!(r#"<cx:dataLabels pos="outEnd">{format}{SHOWN}</cx:dataLabels>"#);
    // No value tick labels, so the only numbers drawn are the labels'.
    let items = draw_text(
        &rig,
        VALUES,
        &columns(("", &labels), TICK_LABELS, "<cx:majorGridlines/>"),
    );
    assert!(!runs_of(&items, "10.00").is_empty() && runs_of(&items, "10").is_empty());
}

/// An outlier's dot is 3 pt (4 px) across: PowerPoint 16.114 for Mac drew it 2.88 or 3.12 pt
/// across on its 0.24 pt grid, in a frame half the size and under a 3 pt series line alike
/// (`testing/powerpoint-probes/unprobed-rows`, `chartex` slides 7 to 9).
#[test]
fn an_outliers_dot_is_four_pixels_across() {
    let (items, _) = draw(&chart("", PROBE_VISIBILITY));
    let dots: Vec<f64> = paths(&items)
        .iter()
        .filter(|d| d.curved && d.fill.is_some())
        .map(|d| d.bounds.width)
        .collect();
    assert!(!dots.is_empty());
    assert!(dots.iter().all(|w| near(*w, 4.0, 1e-6)), "{dots:?}");
}
