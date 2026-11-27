//! A series' label range (`c15:datalabelsRange`, shown under `c15:showDataLabelsRange`) and
//! the fields of a point's own rich label, filled from the chart: the column charts of
//! `testing/powerpoint-probes/undrawn-parts`'s `labels-range` document written again as
//! `make_decks.py` wrote them, and the words of their labels compared with the words of
//! PowerPoint 16.114's PDF.

use serde_json::Value;

use crate::chart::rig::{Rig, runs};

const READINGS: &str =
    include_str!("../../../../../testing/powerpoint-probes/undrawn-parts/readings.json");

const W: f64 = 864.0;
const H: f64 = 444.0;

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart""#;
const LABELS_URI: &str = "{CE6537A1-D6FC-4f65-9D91-7224C49458BB}";
const SERIES_URI: &str = "{02D57815-91ED-43cb-92C2-25804820EDAC}";
const CATEGORIES: [&str; 5] = ["Q1", "Q2", "Q3", "Q4", "Q5"];
const VALUES: [u32; 5] = [18, 30, 12, 26, 20];
const RANGE: [&str; 5] = ["Ra", "Rb", "Rc", "Rd", "Re"];
/// The words the reading leaves out: the axes' labels.
const AXIS_WORDS: [&str; 10] = ["Q1", "Q2", "Q3", "Q4", "Q5", "0", "10", "20", "30", "40"];

fn str_cache(tag: &str, values: &[&str]) -> String {
    let pts: String = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    format!(r#"<{tag}><c:ptCount val="{}"/>{pts}</{tag}>"#, values.len())
}

fn flags(val: u8, cat: u8, ser: u8, sep: Option<&str>) -> String {
    let sep = sep.map_or(String::new(), |s| format!("<c:separator>{s}</c:separator>"));
    format!(
        r#"<c:showLegendKey val="0"/><c:showVal val="{val}"/><c:showCatName val="{cat}"/><c:showSerName val="{ser}"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>{sep}"#
    )
}

fn labels_ext(show_range: Option<u8>, table: &str) -> String {
    let flag = show_range.map_or(String::new(), |v| {
        format!(r#"<c15:showDataLabelsRange val="{v}"/>"#)
    });
    if table.is_empty() && flag.is_empty() {
        return String::new();
    }
    format!(r#"<c:extLst><c:ext uri="{LABELS_URI}">{table}{flag}</c:ext></c:extLst>"#)
}

fn dlbls(flags: &str, show_range: Option<u8>, per_point: &str) -> String {
    format!(
        r#"<c:dLbls>{per_point}<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:dLblPos val="outEnd"/>{flags}<c:showLeaderLines val="0"/>{}</c:dLbls>"#,
        labels_ext(show_range, "")
    )
}

fn range_ext(values: &[&str]) -> String {
    format!(
        r#"<c:extLst><c:ext uri="{SERIES_URI}"><c15:datalabelsRange><c15:f>Sheet1!$C$2:$C$6</c15:f>{}</c15:datalabelsRange></c:ext></c:extLst>"#,
        str_cache("c15:dlblRangeCache", values)
    )
}

fn rich_label(idx: u32, runs: &str, flags: &str, table: &str, show_range: Option<u8>) -> String {
    format!(
        r#"<c:dLbl><c:idx val="{idx}"/><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p>{runs}</a:p></c:rich></c:tx><c:dLblPos val="outEnd"/>{flags}{}</c:dLbl>"#,
        labels_ext(show_range, table)
    )
}

fn fld(kind: &str, text: &str, guid: &str) -> String {
    format!(r#"<a:fld id="{guid}" type="{kind}"><a:rPr lang="en-US"/><a:t>{text}</a:t></a:fld>"#)
}

fn run(text: &str) -> String {
    format!(r#"<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r>"#)
}

fn chart(dlbls: &str, ser_ext: &str) -> String {
    let nums: String = VALUES
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    let ser = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f>{}</c:strRef></c:tx><c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/>{dlbls}<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$6</c:f>{}</c:strRef></c:cat><c:val><c:numRef><c:f>Sheet1!$B$2:$B$6</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="5"/>{nums}</c:numCache></c:numRef></c:val>{ser_ext}</c:ser>"#,
        str_cache("c:strCache", &["Sales"]),
        str_cache("c:strCache", &CATEGORIES)
    );
    let axes = r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>"#;
    format!(
        r#"<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{axes}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#
    )
}

/// The probe's charts, page by page.
fn charts() -> Vec<String> {
    let g = |i: u32| format!("{{0F0E0D0C-0000-4000-8000-00000000000{i}}}");
    let table = format!(
        r#"<c15:dlblFieldTable><c15:dlblFTEntry><c15:txfldGUID>{}</c15:txfldGUID><c15:f>Sheet1!$D$2</c15:f>{}</c15:dlblFTEntry></c15:dlblFieldTable>"#,
        g(2),
        str_cache("c15:dlblFieldTableCache", &["Cached"])
    );
    let rich = rich_label(
        1,
        &fld("CELLRANGE", "[Stored]", &g(1)),
        &flags(1, 0, 0, None),
        "<c15:dlblFieldTable/>",
        Some(1),
    ) + &rich_label(
        2,
        &(run("At ") + &fld("CELLREF", "Oldref", &g(2))),
        &flags(1, 0, 0, None),
        &table,
        Some(0),
    ) + &rich_label(
        3,
        &(fld("VALUE", "999", &g(3)) + &run(" / ") + &fld("SERIESNAME", "Oldname", &g(4))),
        &flags(1, 0, 1, None),
        "",
        None,
    );
    vec![
        chart(&dlbls(&flags(1, 0, 0, None), None, ""), ""),
        chart(
            &dlbls(&flags(1, 0, 0, None), Some(1), ""),
            &range_ext(&RANGE),
        ),
        chart(
            &dlbls(&flags(0, 0, 0, None), Some(1), ""),
            &range_ext(&RANGE[..3]),
        ),
        chart(&dlbls(&flags(1, 0, 0, None), None, ""), &range_ext(&RANGE)),
        chart(
            &dlbls(&flags(1, 1, 1, Some("; ")), Some(1), ""),
            &range_ext(&RANGE),
        ),
        chart(
            &dlbls(&flags(1, 0, 0, None), Some(1), &rich),
            &range_ext(&RANGE),
        ),
    ]
}

/// `words` without the axes' labels, sorted.
fn label_words<'w>(words: impl IntoIterator<Item = &'w str>) -> Vec<String> {
    let mut out: Vec<String> = words
        .into_iter()
        .filter(|w| !AXIS_WORDS.contains(w))
        .map(str::to_owned)
        .collect();
    out.sort();
    out
}

#[test]
fn label_ranges_and_rich_label_fields_draw_the_words_powerpoint_drew() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings parse");
    let slides = readings["labels-range"]["words"]
        .as_array()
        .expect("the labels-range words");
    let rig = Rig::default();
    for (i, xml) in charts().iter().enumerate() {
        let space = Rig::chart_space(xml);
        let data = rig.read(&space);
        let drawn = runs(&rig.draw_text(&data, W, H));
        let ours = label_words(drawn.iter().flat_map(|r| r.text.split_whitespace()));
        let theirs = label_words(
            slides[i]
                .as_array()
                .expect("a slide's words")
                .iter()
                .map(|w| w[0].as_str().expect("a word")),
        );
        assert_eq!(ours, theirs, "slide {}", i + 1);
    }
}

fn num_cache(col: &str, values: &[f64]) -> String {
    let pts: String = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:numRef><c:f>Sheet1!${col}$2:${col}${}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numCache></c:numRef>"#,
        values.len() + 1,
        values.len()
    )
}

fn space(plot: &str) -> String {
    format!(
        r#"<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#
    )
}

fn hidden_axes(cat: bool) -> String {
    let val = |id: u32, pos: &str, cross: u32| {
        format!(
            r#"<c:valAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="{pos}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="{cross}"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>"#
        )
    };
    if cat {
        r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="1"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>"#.to_owned()
    } else {
        val(1, "b", 2) + &val(2, "l", 1)
    }
}

fn field_labels(points: &[(u32, String)], pos: &str) -> String {
    points
        .iter()
        .map(|(i, r)| {
            rich_label(*i, r, &flags(1, 0, 0, None), "", None).replace(
                r#"<c:dLblPos val="outEnd"/>"#,
                &format!(r#"<c:dLblPos val="{pos}"/>"#),
            )
        })
        .collect()
}

fn dlbls_at(flags: &str, show_range: Option<u8>, per_point: &str, pos: &str) -> String {
    dlbls(flags, show_range, per_point).replace(
        r#"<c:dLblPos val="outEnd"/>"#,
        &format!(r#"<c:dLblPos val="{pos}"/>"#),
    )
}

/// The `fields-*` documents' charts, document by document.
fn field_charts() -> Vec<(&'static str, String)> {
    let g = |i: u32| format!("{{0F0E0D0C-0000-4000-8000-0000000001{i:02}}}");
    let tx = format!(
        r#"<c:tx><c:strRef><c:f>Sheet1!$B$1</c:f>{}</c:strRef></c:tx>"#,
        str_cache("c:strCache", &["Sales"])
    );
    let cats = |values: &[&str]| {
        format!(
            r#"<c:strRef><c:f>Sheet1!$A$2:$A${}</c:f>{}</c:strRef>"#,
            values.len() + 1,
            str_cache("c:strCache", values)
        )
    };
    let values: Vec<f64> = VALUES.iter().map(|&v| f64::from(v)).collect();
    let bar = |labels: String, ext: String| {
        space(&format!(
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{tx}<c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/>{labels}<c:cat>{}</c:cat><c:val>{}</c:val>{ext}</c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{}"#,
            cats(&CATEGORIES),
            num_cache("B", &values),
            hidden_axes(true)
        ))
    };
    let bar_fields = field_labels(
        &[
            (0, fld("CATEGORYNAME", "OldCat", &g(1))),
            (1, fld("CELLRANGE", "[InCache]", &g(2))),
            (3, fld("CELLRANGE", "[OutOfCache]", &g(3))),
            (
                4,
                fld("PERCENTAGE", "OldPct", &g(4))
                    + &run(" | ")
                    + &fld("BUBBLESIZE", "OldB", &g(5)),
            ),
        ],
        "outEnd",
    );
    let pie_fields = field_labels(
        &[
            (0, fld("PERCENTAGE", "OldPct", &g(7))),
            (
                1,
                fld("CATEGORYNAME", "OldCat", &g(8))
                    + &run(" ")
                    + &fld("PERCENTAGE", "OldPct", &g(9)),
            ),
            (2, fld("VALUE", "999", &g(10))),
        ],
        "outEnd",
    );
    let scatter_fields = field_labels(
        &[
            (0, fld("XVALUE", "OldX", &g(11))),
            (1, fld("YVALUE", "OldY", &g(12))),
            (
                2,
                fld("XVALUE", "OldX", &g(13))
                    + &run(" ; ")
                    + &fld("YVALUE", "OldY", &g(14))
                    + &run(" ; ")
                    + &fld("CATEGORYNAME", "OldCat", &g(15)),
            ),
        ],
        "r",
    );
    let bubble_fields = field_labels(
        &[
            (0, fld("BUBBLESIZE", "OldB", &g(16))),
            (
                1,
                fld("XVALUE", "OldX", &g(17)) + &run(" ; ") + &fld("YVALUE", "OldY", &g(18)),
            ),
            (
                2,
                fld("BUBBLESIZE", "OldB", &g(19))
                    + &run(" ; ")
                    + &fld("PERCENTAGE", "OldPct", &g(20)),
            ),
        ],
        "r",
    );
    vec![
        (
            "fields-bar",
            bar(
                dlbls(&flags(1, 0, 0, None), Some(1), &bar_fields),
                range_ext(&RANGE[..3]),
            ),
        ),
        (
            "fields-bar-no-range",
            bar(
                dlbls(
                    &flags(1, 0, 0, None),
                    None,
                    &field_labels(&[(1, fld("CELLRANGE", "[NoRange]", &g(6)))], "outEnd"),
                ),
                String::new(),
            ),
        ),
        (
            "fields-pie",
            space(&format!(
                r#"<c:pieChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/>{tx}{}<c:cat>{}</c:cat><c:val>{}</c:val></c:ser><c:firstSliceAng val="0"/></c:pieChart>"#,
                dlbls(&flags(1, 0, 0, None), None, &pie_fields),
                cats(&["Ka", "Kb", "Kc"]),
                num_cache("B", &[15.0, 25.0, 60.0])
            )),
        ),
        (
            "fields-scatter",
            space(&format!(
                r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{tx}<c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="circle"/><c:size val="7"/></c:marker>{}<c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:smooth val="0"/></c:ser><c:axId val="1"/><c:axId val="2"/></c:scatterChart>{}"#,
                dlbls_at(&flags(1, 0, 0, None), None, &scatter_fields, "r"),
                num_cache("A", &[1.5, 2.5, 3.5]),
                num_cache("B", &[11.0, 22.0, 33.0]),
                hidden_axes(false)
            )),
        ),
        (
            "fields-bubble",
            space(&format!(
                r#"<c:bubbleChart><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{tx}<c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/>{}<c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:bubbleSize>{}</c:bubbleSize><c:bubble3D val="0"/></c:ser><c:bubbleScale val="100"/><c:showNegBubbles val="0"/><c:axId val="1"/><c:axId val="2"/></c:bubbleChart>{}"#,
                dlbls_at(&flags(1, 0, 0, None), None, &bubble_fields, "r"),
                num_cache("A", &[1.0, 2.0, 3.0]),
                num_cache("B", &[14.0, 24.0, 34.0]),
                num_cache("C", &[5.0, 7.0, 9.0]),
                hidden_axes(false)
            )),
        ),
    ]
}

#[test]
fn every_label_field_type_draws_the_words_powerpoint_drew() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings parse");
    let rig = Rig::default();
    for (deck, xml) in field_charts() {
        let space = Rig::chart_space(&xml);
        let data = rig.read(&space);
        let drawn = runs(&rig.draw_text(&data, W, H));
        let mut ours: Vec<String> = drawn
            .iter()
            .flat_map(|r| r.text.split_whitespace())
            .map(str::to_owned)
            .collect();
        ours.sort();
        let mut theirs: Vec<String> = readings[deck]["words"][0]
            .as_array()
            .expect("the deck's words")
            .iter()
            .map(|w| w[0].as_str().expect("a word").to_owned())
            .collect();
        theirs.sort();
        assert_eq!(ours, theirs, "{deck}");
    }
}
