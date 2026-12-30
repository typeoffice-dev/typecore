//! The text of the axes: names and titles turned, level and broken into lines.

use typecore_model::chart::{ChartAxis, ChartData, ChartType};

use super::{named, shown_axis};
use crate::chart::rig::{Rig, body, chart_data, near, runs, runs_of, typed};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// `chart-text.pptx` slide 3: tick labels turned -90 degrees hang from the axis; an axis stating no turn keeps
/// them level.
#[test]
fn turned_category_labels_hang_from_the_axis() {
    let up = body(r#"<a:txBody><a:bodyPr rot="-5400000"/><a:p><a:endParaRPr/></a:p></a:txBody>"#);
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("S", &[30.0, 42.0, 18.0], "2E75B6")],
    );
    c.category_axis = Some(ChartAxis {
        text_properties: Some(&up),
        ..shown_axis()
    });
    c.value_axis = Some(shown_axis());
    assert!(runs_of(&Rig::default().draw_text(&c, W, H), "A")[0].turned);
    if let Some(axis) = c.category_axis.as_mut() {
        axis.text_properties = None;
    }
    assert!(!runs_of(&Rig::default().draw_text(&c, W, H), "A")[0].turned);
}

/// The turn PowerPoint writes into the axes it makes, -60000000, leaves the turn of their tick labels
/// to it: they stand level. In any other text it is the turn it says, -1000 degrees: PowerPoint
/// 16.114 drew titles and data labels stating it 80 degrees clockwise (`axis-readings`,
/// `stated-turns`).
#[test]
fn an_automatic_turn_is_one_of_tick_labels_alone() {
    let auto = r#"<a:bodyPr rot="-60000000" vert="horz"/><a:lstStyle/>"#;
    let title = |text: &str| {
        format!(
            r#"<c:title><c:tx><c:rich>{auto}<a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
        )
    };
    let text = format!("<c:txPr>{auto}<a:p><a:endParaRPr/></a:p></c:txPr>");
    let points = |values: [&str; 2]| {
        let at = |(i, v): (usize, &str)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#);
        let all: String = values.into_iter().enumerate().map(at).collect();
        format!(r#"<c:ptCount val="2"/>{all}"#)
    };
    let axis = |kind: &str, id: u8, pos: &str, name: &str| {
        format!(
            r#"<c:{kind}><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{}<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{text}<c:crossAx val="{}"/></c:{kind}>"#,
            title(name),
            3 - id
        )
    };
    let space = Rig::chart_space(&format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/><c:cat><c:strRef><c:f>A</c:f><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>B</c:f><c:numCache>{}</c:numCache></c:numRef></c:val></c:ser><c:dLbls>{text}<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls><c:axId val="1"/><c:axId val="2"/></c:barChart>{}{}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        points(["Name", "Other"]),
        points(["31", "47"]),
        axis("catAx", 1, "b", "Under"),
        axis("valAx", 2, "l", "Beside"),
    ));
    let rig = Rig::default();
    let chart = rig.read(&space);
    let drawn = rig.draw_text(&chart, W, H);
    for (text, turn) in [
        ("Name", 0.0),
        ("Under", 80.0),
        ("Beside", 80.0),
        ("31", 80.0),
    ] {
        let runs = runs_of(&drawn, text);
        assert!(
            runs.len() == 1 && near(runs[0].turn, turn, 1e-6),
            "{text}: {runs:?}"
        );
    }
}

/// `chart-text.pptx` slide 2: the title of the axis up the left side, turned level, breaks
/// into lines where the natural turn (up) keeps it whole, and the plot gives the level title
/// its width.
#[test]
fn a_left_axis_title_turned_level_wraps_and_widens_its_band() {
    let title = "Revenue growth across every region and quarter of the year";
    let build = |turn: Option<f64>| {
        let mut c = chart_data(
            ChartType::Bar,
            vec![named("S", &[33.0, 47.0, 19.0], "2E75B6")],
        );
        c.value_axis = Some(ChartAxis {
            title: Some(title.to_owned()),
            title_rich: typed(title),
            title_rotation: turn,
            ..shown_axis()
        });
        c
    };
    assert_eq!(
        runs_of(&Rig::default().draw_text(&build(None), W, H), title).len(),
        1
    );
    assert!(runs_of(&Rig::default().draw_text(&build(Some(0.0)), W, H), title).is_empty());
    let left = |c: &ChartData<'_>| Rig::default().plot_text(c, W, H).x;
    assert!(left(&build(Some(0.0))) > left(&build(None)) + 100.0);
}

/// `axis-readings`, `names` and `turns`: category labels of several words that would run into one
/// another break between their words and stay level, and ones of a word wider than its slot turn.
#[test]
fn crowded_category_labels_break_or_turn_to_stand_apart() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("S", &[33.0, 47.0, 19.0], "2E75B6")],
    );
    c.value_axis = Some(shown_axis());
    c.category_axis = Some(shown_axis());
    assert!(!runs_of(&Rig::default().draw_text(&c, W, H), "A")[0].turned);
    let long = "Quarterly recurring revenue from long term subscription contracts";
    c.categories = vec![
        long.into(),
        "Quarterly recurring revenue from long term service agreements".into(),
        "Quarterly recurring revenue from long term licence agreements".into(),
    ];
    let items = Rig::default().draw_text(&c, W, H);
    assert!(runs_of(&items, long).is_empty());
    let last: Vec<_> = runs(&items)
        .into_iter()
        .filter(|run| run.text.ends_with("contracts") || run.text.ends_with("agreements"))
        .collect();
    assert_eq!(last.len(), 3);
    assert!(last.iter().all(|run| !run.turned));
    let word = "Internationalization";
    c.categories = vec![word.into(); 20];
    let turned = runs_of(&Rig::default().draw_text(&c, W, H), word);
    assert_eq!(turned.len(), 20);
    assert!(turned.iter().all(|run| run.turned));
}
