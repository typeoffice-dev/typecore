//! What a chart's text and points may take of a page: a name stands in the label of every point
//! of its series, a title is measured again with every word, and a date axis lays out a slot for
//! every day between its first point and its last.

use std::sync::Arc;

use typecore_model::chart::{
    AxisKind, ChartAxis, ChartData, ChartDataLabel, ChartDataLabels, ChartType, LabelField,
    TimeUnit,
};
use typecore_text::chart::TitleKind;

use super::named;
use crate::chart::common::labels::{PointFacts, PointLabel, resolve_point_label};
use crate::chart::common::numbers::Numbers;
use crate::chart::dates::{DATES_PAST_PAGE, DateAxis};
use crate::chart::frame::chart_items;
use crate::chart::rig::{Rig, body, chart_data, numbered, runs};
use crate::chart::text::LABEL_CHARACTERS;
use crate::text::{PAGE_CHARACTERS, TEXT_PAST_PAGE};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// Columns of `points` values, each labelled with the name of the series, `name`.
fn labelled<'a>(name: &str, points: usize) -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named(name, &vec![1.0; points], "FF0000")],
    );
    c.categories = vec![String::new(); points];
    c.data_labels = Some(ChartDataLabels {
        show_series_name: Some(true),
        ..ChartDataLabels::default()
    });
    c
}

#[test]
fn the_labels_of_a_chart_take_the_characters_the_page_has_left() {
    let name = "n".repeat(LABEL_CHARACTERS);
    let c = labelled(&name, 1_000);
    let left = |words: Option<u64>| {
        let rig = Rig {
            words,
            ..Rig::default()
        };
        rig.with_fonts(&c, |chart| {
            let items = chart_items(chart, W, H).expect("a chart");
            let drawn: usize = runs(&items).iter().map(|r| r.text.chars().count()).sum();
            (drawn as u64, chart.env.sink.borrow().notes.clone())
        })
    };
    let (drawn, notes) = left(None);
    assert!(drawn <= PAGE_CHARACTERS, "{drawn}");
    assert!(drawn > PAGE_CHARACTERS / 2, "{drawn}");
    assert_eq!(notes, [TEXT_PAST_PAGE]);
    // On a page whose characters are used up nothing is composed or measured for a label.
    assert_eq!(left(Some(0)), (0, vec![TEXT_PAST_PAGE]));
}

#[test]
fn a_label_filled_from_its_fields_is_cut() {
    let field = r#"<a:fld id="{1}" type="SERIESNAME"><a:t/></a:fld>"#;
    let text = body(&format!(
        "<a:txBody><a:bodyPr/><a:p>{}</a:p></a:txBody>",
        field.repeat(5_000)
    ));
    let label = PointLabel {
        labels: ChartDataLabels::default(),
        body: Some(&text),
        fields: [Arc::default(), Arc::default()],
        range: None,
        cell: None,
        series_name: Some("n".repeat(100)),
        layout: None,
    };
    let drawn = label.text(&PointFacts::default(), &Numbers::default());
    let drawn = drawn.expect("a text");
    // Each field takes one beside its characters.
    let whole = LABEL_CHARACTERS / 101;
    assert_eq!(drawn.text.len(), LABEL_CHARACTERS - whole - 1);
}

/// The settings of a series are shared by its points, and each point finds its own among them.
#[test]
fn a_point_finds_its_own_label_and_shares_the_rest() {
    let fields: Arc<[LabelField]> = Arc::from([LabelField {
        id: "{1}".to_owned(),
        text: "cell".to_owned(),
    }]);
    let labels = ChartDataLabels {
        fields: Arc::clone(&fields),
        per_point: (0..10_000)
            .map(|idx| ChartDataLabel {
                idx: idx * 2,
                labels: ChartDataLabels {
                    show_value: Some(true),
                    ..ChartDataLabels::default()
                },
                ..ChartDataLabel::default()
            })
            .collect(),
        ..ChartDataLabels::default()
    };
    let series = named("One", &[1.0], "FF0000");
    for idx in [0, 1, 9_998, 9_999, 19_998, 19_999, 20_000] {
        let point = resolve_point_label(Some(&labels), &series, idx).expect("a label");
        let own = idx % 2 == 0 && idx < 20_000;
        assert_eq!(point.labels.show_value, own.then_some(true), "{idx}");
        assert!(point.labels.per_point.is_empty());
        assert!(Arc::ptr_eq(&point.fields[1], &fields));
    }
}

#[test]
fn a_title_of_very_many_lines_is_cut_before_it_is_measured() {
    let line = "<a:p><a:r><a:t>ab</a:t></a:r></a:p>";
    let rich = body(&format!(
        "<a:txBody><a:bodyPr/>{}</a:txBody>",
        line.repeat(5_000)
    ));
    let text = "ab".repeat(5_000);
    let c = chart_data(ChartType::Bar, vec![named("One", &[1.0], "FF0000")]);
    Rig::default().with(&c, |chart| {
        let title = chart
            .title_text(TitleKind::Axis, &text, Some(&rich), None)
            .expect("a title");
        // A line and its run take one each beside their characters.
        assert_eq!(title.lines.len(), LABEL_CHARACTERS / 4);
        // Three whole lines stand within their height, the last ending in an ellipsis.
        let three = 3.0 * chart.title_height(&title) / title.lines.len() as f64;
        let padding = chart.title_box(&title).1 - chart.title_height(&title);
        let kept = chart.title_lines_within(title.clone(), three + padding + 1e-6);
        assert_eq!(kept.lines.len(), 3);
        assert_eq!(kept.lines[2][0].run.text, "ab\u{2026}");
        assert_eq!(chart.title_lines_within(title, 0.0).lines.len(), 1);
    });
}

/// The slots of a date axis are the page's: past them the axis is drawn as a category axis.
#[test]
fn the_slots_of_a_date_axis_are_taken_from_the_page() {
    let mut c = chart_data(ChartType::Line, vec![named("One", &[1.0, 2.0], "FF0000")]);
    c.category_numbers = Some(numbered("d", &[1.0, 90_000.0]));
    c.category_axis = Some(ChartAxis {
        kind: AxisKind::Date,
        base_time_unit: Some(TimeUnit::Days),
        ..ChartAxis::default()
    });
    let slots = |points: Option<u64>| {
        let rig = Rig {
            points,
            ..Rig::default()
        };
        rig.with(&c, |chart| {
            let dated = chart.dated();
            let slots = dated.map(|dated| dated.dates()[0].map(DateAxis::count));
            (slots, chart.env.sink.borrow().notes.clone())
        })
    };
    assert_eq!(slots(None), (Some(Some(90_000)), Vec::new()));
    assert_eq!(slots(Some(1_000)), (None, vec![DATES_PAST_PAGE]));
    assert_eq!(slots(Some(0)), (None, vec![DATES_PAST_PAGE]));
}
