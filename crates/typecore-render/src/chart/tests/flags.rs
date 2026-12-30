//! Chart flags PowerPoint draws by: labels past the axis maximum, the automatic title, a date
//! axis's minor unit and patterned lines, as PowerPoint 16.114 for Mac drew them
//! (`testing/powerpoint-probes/chart-3d`, `flags`, `dates` and `patterns`).

use std::time::{Duration, Instant};

use typecore_draw::{Item, Paint};
use typecore_model::chart::{AxisKind, ChartAxis, ChartType, TimeUnit};

use crate::chart::cartesian::EmptySlots;
use crate::chart::dates::DatedChart;
use crate::chart::rig::{Rig, chart_data, near, numbered, paths, runs, runs_of, series, stroked};
use crate::test_support::xml;
use crate::ui_language::UiLanguage;

/// The probe frame, px: 648 x 333 pt.
const W: f64 = 864.0;
const H: f64 = 444.0;

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

const CAT_AX: &str = r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#;

fn val_ax(max: u32) -> String {
    format!(
        r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="{max}"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>"#
    )
}

fn values(values: &[u32]) -> String {
    let pts: String = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numLit></c:val>"#,
        values.len()
    )
}

/// A bar series named `name` (none where empty) of `vals` in `rgb`.
fn bar_series(i: usize, name: &str, vals: &[u32], rgb: &str) -> String {
    let tx = if name.is_empty() {
        String::new()
    } else {
        format!("<c:tx><c:v>{name}</c:v></c:tx>")
    };
    format!(
        r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{tx}<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/>{}</c:ser>"#,
        values(vals)
    )
}

fn space(head: &str, plot: &str, tail: &str) -> String {
    format!(
        r#"<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart>{head}<c:plotArea><c:layout/>{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/>{tail}</c:chart></c:chartSpace>"#
    )
}

fn columns(grouping: &str, series: &str, labels: &str) -> String {
    let overlap = if grouping == "stacked" {
        r#"<c:overlap val="100"/>"#
    } else {
        ""
    };
    format!(
        r#"<c:barChart><c:barDir val="col"/><c:grouping val="{grouping}"/><c:varyColors val="0"/>{series}{labels}<c:gapWidth val="150"/>{overlap}<c:axId val="1"/><c:axId val="2"/></c:barChart>"#
    )
}

fn labels(position: &str) -> String {
    format!(
        r#"<c:dLbls><c:dLblPos val="{position}"/><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#
    )
}

/// The texts `xml` draws, in drawing order.
fn texts(rig: &Rig, xml: &str) -> Vec<String> {
    let space = Rig::chart_space(xml);
    let data = rig.read(&space);
    runs(&rig.draw_text(&data, W, H))
        .into_iter()
        .map(|r| r.text)
        .collect()
}

fn has(texts: &[String], text: &str) -> bool {
    texts.iter().any(|t| t == text)
}

/// `flags` slides 11 to 13: under a maximum of 20 the labels of the columns of 30, 26 and 22
/// stand above the plot with the flag on or left out, and are left out under `val="0"`.
#[test]
fn labels_past_the_maximum_are_drawn_unless_the_flag_is_off() {
    let rig = Rig::default();
    let series = bar_series(0, "S1", &[18, 30, 12, 26], "E04040")
        + &bar_series(1, "S2", &[8, 14, 22, 6], "4060E0");
    let plot = columns("clustered", &series, &labels("outEnd")) + CAT_AX + &val_ax(20);
    let over = ["30", "26", "22"];
    for flag in ["", r#"<c:showDLblsOverMax val="1"/>"#] {
        let drawn = texts(&rig, &space("", &plot, flag));
        assert!(over.iter().all(|t| has(&drawn, t)), "{flag}: {drawn:?}");
    }
    let drawn = texts(&rig, &space("", &plot, r#"<c:showDLblsOverMax val="0"/>"#));
    assert!(over.iter().all(|t| !has(&drawn, t)), "{drawn:?}");
    assert!(
        ["18", "12", "8", "14", "6"].iter().all(|t| has(&drawn, t)),
        "{drawn:?}"
    );
}

/// `flags` slide 15: stacked columns labelled in their middles under a maximum of 30 lose the
/// one label whose middle stands past 30 (14 over 30) and keep 22 over 12 and 6 over 26,
/// which reach past it from below their middles.
#[test]
fn a_stacked_label_is_judged_where_it_stands() {
    let rig = Rig::default();
    let series = bar_series(0, "S1", &[18, 30, 12, 26], "E04040")
        + &bar_series(1, "S2", &[8, 14, 22, 6], "4060E0");
    let plot = columns("stacked", &series, &labels("ctr")) + CAT_AX + &val_ax(30);
    let drawn = texts(&rig, &space("", &plot, r#"<c:showDLblsOverMax val="0"/>"#));
    assert!(!has(&drawn, "14"), "{drawn:?}");
    assert!(
        ["18", "30", "12", "26", "8", "22", "6"]
            .iter()
            .all(|t| has(&drawn, t)),
        "{drawn:?}"
    );
}

/// The title runs `xml` draws: the runs above the plot's top value label.
fn title_runs(rig: &Rig, xml: &str) -> Vec<(String, f64)> {
    let space = Rig::chart_space(xml);
    let data = rig.read(&space);
    let drawn = rig.draw_text(&data, W, H);
    let top = runs_of(&drawn, "40").first().map_or(f64::NAN, |r| r.y);
    runs(&drawn)
        .into_iter()
        .filter(|r| r.y < top - 5.0)
        .map(|r| (r.text, r.size))
        .collect()
}

/// `flags` slides 1 to 10: the automatic title.
#[test]
fn a_title_stating_no_text_draws_the_series_name_or_chart_title() {
    let rig = Rig::default();
    let one = columns(
        "clustered",
        &bar_series(0, "S1", &[18, 30, 12, 26], "E04040"),
        "",
    ) + CAT_AX
        + &val_ax(40);
    let two = columns(
        "clustered",
        &(bar_series(0, "S1", &[18, 30, 12, 26], "E04040")
            + &bar_series(1, "S2", &[8, 14, 22, 6], "4060E0")),
        "",
    ) + CAT_AX
        + &val_ax(40);
    let nameless = columns(
        "clustered",
        &bar_series(0, "", &[18, 30, 12, 26], "E04040"),
        "",
    ) + CAT_AX
        + &val_ax(40);
    let shown = r#"<c:autoTitleDeleted val="0"/>"#;
    let deleted = r#"<c:autoTitleDeleted val="1"/>"#;
    let empty = r#"<c:title><c:overlay val="0"/></c:title>"#;
    // A bold run in the rig's regular DejaVu Sans is drawn twice, under its fill a stroked
    // copy that widens it, so a run repeating the one before it is the same text.
    let title = |rig: &Rig, head: &str, plot: &str| -> String {
        let mut texts: Vec<String> = title_runs(rig, &space(head, plot, ""))
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        texts.dedup();
        texts.concat().replace(' ', "")
    };
    assert_eq!(title(&rig, shown, &one), "S1");
    assert_eq!(title(&rig, deleted, &one), "");
    assert_eq!(title(&rig, "", &one), "");
    assert_eq!(title(&rig, shown, &two), "");
    assert_eq!(title(&rig, shown, &nameless), "");
    assert_eq!(title(&rig, &format!("{empty}{shown}"), &one), "S1");
    assert_eq!(title(&rig, &format!("{empty}{shown}"), &two), "ChartTitle");
    assert_eq!(
        title(&rig, &format!("{empty}{deleted}"), &one),
        "ChartTitle"
    );
    // The text is the chart's own language, whatever the interface's: Korean-interface
    // PowerPoint wrote 「차트 제목」 under every c:lang (`title-lang`), which would draw one
    // document differently on every machine.
    let korean_ui = Rig::default().in_language(UiLanguage::Korean);
    assert_eq!(
        title(&korean_ui, &format!("{empty}{deleted}"), &one),
        "ChartTitle"
    );
    let korean_chart = |xml: String| {
        xml.replace(
            "<c:roundedCorners",
            r#"<c:lang val="ko-KR"/><c:roundedCorners"#,
        )
    };
    let drawn: Vec<String> = title_runs(
        &rig,
        &korean_chart(space(&format!("{empty}{deleted}"), &one, "")),
    )
    .into_iter()
    .map(|(t, _)| t)
    .collect();
    assert_eq!(
        drawn.first().map(|t| t.replace(' ', "")).as_deref(),
        Some("차트제목")
    );
    // A chart stating no language of its own takes the document's, from its default text style.
    let mut korean_deck = Rig::default();
    korean_deck.document.default_text_style = Some(Box::new(xml(
        r#"<a:lstStyle><a:defPPr><a:defRPr lang="ko-KR"/></a:defPPr></a:lstStyle>"#,
    )));
    assert_eq!(
        title(&korean_deck, &format!("{empty}{deleted}"), &one),
        "차트제목"
    );
    // Bold (the regular face widened by its stroked copy), at the 10 pt a chart space stating
    // no size gives a typed title's paragraph.
    let drawn = title_runs(&rig, &space(shown, &one, ""));
    assert_eq!(drawn.len(), 2, "{drawn:?}");
    for (_, size) in drawn {
        assert!(near(size, 10.0 * 4.0 / 3.0, 1e-6), "{size}");
    }
}

/// `dates` slides 1 to 7: the plot is 36 slots wide; a chart of four dates `day` apart under
/// `base` with the major and minor units given.
fn dated(base: &str, major: &str, minor: &str, dates: [u32; 4]) -> String {
    let pts: String = dates
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    let cat = format!(
        r#"<c:cat><c:numLit><c:formatCode>m/d/yyyy</c:formatCode><c:ptCount val="4"/>{pts}</c:numLit></c:cat>"#
    );
    let line = |rgb: &str| {
        format!(
            r#"<c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>"#
        )
    };
    let plot = format!(
        concat!(
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{line}<c:marker><c:symbol val="none"/></c:marker>{cat}{values}<c:smooth val="0"/></c:ser><c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart>"#,
            r#"<c:dateAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorGridlines>{major_grid}</c:majorGridlines><c:minorGridlines>{minor_grid}</c:minorGridlines><c:numFmt formatCode="m/d/yyyy" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="out"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblOffset val="100"/><c:baseTimeUnit val="{base}"/>{major}{minor}</c:dateAx>"#,
        ),
        line = line("4060E0"),
        cat = cat,
        values = values(&[18, 30, 12, 26]),
        major_grid = line("808080"),
        minor_grid = line("FF8080"),
        base = base,
        major = major,
        minor = minor,
    );
    space(
        r#"<c:autoTitleDeleted val="1"/>"#,
        &(plot + &val_ax(40)),
        "",
    )
}

/// The x of each vertical gridline `xml` draws in `rgb`, as slot boundaries counted from the
/// plot's left over `slots` slots, the plot read off the category axis line along its bottom.
fn gridline_slots(xml: &str, rgb: &str, slots: f64) -> Vec<f64> {
    let rig = Rig::default();
    let space = Rig::chart_space(xml);
    let data = rig.read(&space);
    let drawn = rig.draw(&data, W, H);
    let strokes = paths(&drawn);
    let Some(axis) = strokes
        .iter()
        .filter(|d| d.stroke.is_some() && d.bounds.height < 0.01)
        .max_by(|a, b| a.bounds.width.total_cmp(&b.bounds.width))
    else {
        return Vec::new();
    };
    let (left, slot) = (axis.bounds.x, axis.bounds.width / slots);
    let mut out: Vec<f64> = stroked(&drawn, rgb)
        .iter()
        .filter(|d| d.bounds.width < 0.01 && d.bounds.height > 50.0)
        .map(|d| ((d.bounds.x - left) / slot).round())
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

#[test]
fn a_date_axis_draws_its_minor_marks_by_its_minor_unit() {
    let days = [45000, 45010, 45031, 45045];
    let major = r#"<c:majorUnit val="7"/><c:majorTimeUnit val="days"/>"#;
    // Slide 2: minor every 2 days over 46 day slots, none where a major stands.
    let xml = dated(
        "days",
        major,
        r#"<c:minorUnit val="2"/><c:minorTimeUnit val="days"/>"#,
        days,
    );
    let minor = gridline_slots(&xml, "FF8080", 46.0);
    let expected: Vec<f64> = (1..=23)
        .map(|k| f64::from(2 * k))
        .filter(|d| d % 7.0 != 0.0)
        .collect();
    assert_eq!(minor, expected);
    // The gridline on the plot's edge is under the value axis's line and left out.
    assert_eq!(
        gridline_slots(&xml, "808080", 46.0),
        [7.0, 14.0, 21.0, 28.0, 35.0, 42.0]
    );
    // Slide 3: a month major over 7-day minors: the majors 31 days apart.
    let xml = dated(
        "days",
        r#"<c:majorUnit val="1"/><c:majorTimeUnit val="months"/>"#,
        r#"<c:minorUnit val="7"/><c:minorTimeUnit val="days"/>"#,
        days,
    );
    assert_eq!(gridline_slots(&xml, "808080", 46.0), [31.0]);
    assert_eq!(
        gridline_slots(&xml, "FF8080", 46.0),
        [7.0, 14.0, 21.0, 28.0, 35.0, 42.0]
    );
    // Slide 5: no minor unit: halfway between two majors of 14 days.
    let xml = dated(
        "days",
        r#"<c:majorUnit val="14"/><c:majorTimeUnit val="days"/>"#,
        "",
        days,
    );
    assert_eq!(gridline_slots(&xml, "FF8080", 46.0), [7.0, 21.0, 35.0]);
    // Slide 6: three years of months, a year major over 3-month minors.
    let xml = dated(
        "months",
        r#"<c:majorUnit val="1"/><c:majorTimeUnit val="years"/>"#,
        r#"<c:minorUnit val="3"/><c:minorTimeUnit val="months"/>"#,
        [44927, 45292, 45658, 46023],
    );
    let minor = gridline_slots(&xml, "FF8080", 37.0);
    let expected: Vec<f64> = (1..12)
        .map(|k| f64::from(3 * k))
        .filter(|m| m % 12.0 != 0.0)
        .collect();
    assert_eq!(minor, expected);
}

/// Whether any stroke of `items` is painted with a pattern.
fn pattern_stroked(items: &[Item]) -> bool {
    items.iter().any(|item| match item {
        Item::Path(p) => p
            .stroke
            .as_ref()
            .is_some_and(|s| matches!(s.paint, Paint::Pattern(_))),
        Item::Group(g) => pattern_stroked(&g.items),
        Item::Picture(_) | Item::Glyphs(_) | Item::Warp(_) => false,
    })
}

/// `patterns` slides 2 to 9: a patterned series line, gridline, axis line and column
/// outline are each drawn as a stroke tiled with its pattern.
#[test]
fn a_patterned_chart_line_is_drawn_with_its_pattern() {
    let patt = r#"<a:pattFill prst="dkDnDiag"><a:fgClr><a:srgbClr val="000000"/></a:fgClr><a:bgClr><a:srgbClr val="FF0000"/></a:bgClr></a:pattFill>"#;
    let series = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:spPr><a:solidFill><a:srgbClr val="A0C0FF"/></a:solidFill><a:ln w="76200">{patt}</a:ln></c:spPr><c:invertIfNegative val="0"/>{}</c:ser>"#,
        values(&[18, 30, 12, 26])
    );
    let rig = Rig::default();
    let xml = space(
        "",
        &(columns("clustered", &series, "") + CAT_AX + &val_ax(40)),
        "",
    );
    let chart = Rig::chart_space(&xml);
    let drawn = rig.draw(&rig.read(&chart), W, H);
    assert!(pattern_stroked(&drawn));
    let plain = xml.replace(
        patt,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
    );
    let chart = Rig::chart_space(&plain);
    assert!(!pattern_stroked(&rig.draw(&rig.read(&chart), W, H)));
}

/// A date axis at the slot cap with a major and a minor mark at every slot marks each slot
/// once and takes one step per slot: a minor mark looked up in the list of major ones took
/// time growing with the square of the slots.
#[test]
fn a_date_axis_at_the_slot_cap_marks_in_linear_time() {
    let slots = 99_999_u32;
    let mut c = chart_data(ChartType::Line, vec![series(&[1.0, 2.0], "4060E0")]);
    c.category_numbers = Some(numbered("d", &[45_000.0, f64::from(45_000 + slots - 1)]));
    c.category_axis = Some(ChartAxis {
        kind: AxisKind::Date,
        base_time_unit: Some(TimeUnit::Days),
        major_unit: Some(1.0),
        major_time_unit: Some(TimeUnit::Days),
        minor_unit: Some(1.0),
        minor_time_unit: Some(TimeUnit::Days),
        ..ChartAxis::default()
    });
    let started = Instant::now();
    let dated = DatedChart::of(&c).expect("a date axis");
    let dates = dated.dates()[0].expect("a date axis");
    let ticks = dates.ticks(None, EmptySlots::default());
    let took = started.elapsed();
    assert_eq!(ticks.major.len(), slots as usize + 1);
    assert_eq!(ticks.minor.as_deref().map(<[usize]>::len), Some(0));
    assert!(took < Duration::from_secs(5), "{took:?}");
}

/// `flags` slide 13: columns of 30 and 26 under a maximum of 20 end at the plot's top, level
/// with each other, where PowerPoint cut them.
#[test]
fn a_column_past_the_maximum_stops_at_the_plot_top() {
    let rig = Rig::default();
    let series = bar_series(0, "S1", &[18, 30, 12, 26], "E04040");
    let plot = columns("clustered", &series, "") + CAT_AX + &val_ax(20);
    let space = Rig::chart_space(&space("", &plot, ""));
    let data = rig.read(&space);
    let drawn = rig.draw(&data, 864.0, 444.0);
    let mut tops: Vec<f64> = paths(&drawn)
        .iter()
        .filter(|d| d.fill.is_some_and(|f| f.rgb.r == 0xE0 && f.rgb.g == 0x40))
        .map(|d| d.shown().y)
        .collect();
    tops.sort_by(f64::total_cmp);
    assert_eq!(tops.len(), 4, "{tops:?}");
    // The two cut columns stand level; the 18 below them.
    assert!(near(tops[0], tops[1], 1e-6), "{tops:?}");
    assert!(tops[2] > tops[1] + 1.0, "{tops:?}");
}
