//! Where a category axis's labels stand: `c:lblOffset` moves the axis line away from labels
//! that keep their place at the foot of the frame, and `c:lblAlgn` sets each label in its
//! slot, as PowerPoint 16.114 for Mac drew them (`testing/powerpoint-probes/not-drawn`,
//! `lbloffset` and `catax`).

use crate::chart::rig::{Rig, runs_of};

const W: f64 = 864.0;
const H: f64 = 444.0;

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// A column (or, with `bar`, a horizontal bar) chart of five categories, its category axis
/// stating `extra` and labels of `size` pt.
fn chart(extra: &str, size: u32, bar: bool) -> String {
    let cats: String = ["Q1", "Q2", "Q3", "Q4", "Q5"]
        .iter()
        .enumerate()
        .map(|(i, q)| format!(r#"<c:pt idx="{i}"><c:v>{q}</c:v></c:pt>"#))
        .collect();
    let vals: String = [18, 30, 12, 26, 20]
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    let (dir, cat_pos, val_pos) = if bar {
        ("bar", "l", "b")
    } else {
        ("col", "b", "l")
    };
    format!(
        concat!(
            r#"<c:chartSpace {ns}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>"#,
            r#"<c:barChart><c:barDir val="{dir}"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:invertIfNegative val="0"/><c:cat><c:strLit><c:ptCount val="5"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="5"/>{vals}</c:numLit></c:val></c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>"#,
            r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="{cat_pos}"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{sz}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/>{extra}<c:noMultiLvlLbl val="0"/></c:catAx>"#,
            r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="1"/><c:axPos val="{val_pos}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>"#,
            r#"</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#,
        ),
        ns = NS,
        dir = dir,
        cats = cats,
        vals = vals,
        cat_pos = cat_pos,
        val_pos = val_pos,
        sz = size * 100,
        extra = extra,
    )
}

/// The plot's foot (where the axis line runs) and the baseline of the first label.
fn foot_and_label(extra: &str, size: u32) -> (f64, f64) {
    let rig = Rig::default();
    let space = Rig::chart_space(&chart(extra, size, false));
    let data = rig.read(&space);
    let plot = rig.plot_text(&data, W, H);
    let drawn = rig.draw_text(&data, W, H);
    (plot.y + plot.h, runs_of(&drawn, "Q1")[0].y)
}

/// The ascent and the descent of DejaVu Sans, which stands for Calibri in these charts, at a size, in
/// the 200ths of a point a chart measures them in, pt.
const LINES: [(u32, f64, f64); 2] = [(10, 9.28, 2.355), (24, 22.275, 5.66)];

#[test]
fn a_label_offset_moves_the_axis_line_and_leaves_the_labels() {
    for (size, ascent, descent) in LINES {
        let quarter_line = (ascent + descent) / 4.0 * 4.0 / 3.0;
        let (foot, label) = foot_and_label(r#"<c:lblOffset val="100"/>"#, size);
        for offset in [0, 500, 1000] {
            let (moved_foot, moved_label) =
                foot_and_label(&format!(r#"<c:lblOffset val="{offset}"/>"#), size);
            let expected = quarter_line * (f64::from(offset) - 100.0) / 100.0;
            assert!(
                (foot - moved_foot - expected).abs() < 0.01,
                "{size} pt at {offset}: foot {foot} against {moved_foot}"
            );
            assert!((label - moved_label).abs() < 0.01, "{size} pt at {offset}");
        }
    }
}

#[test]
fn a_label_alignment_sets_each_label_at_its_slots_start_or_end() {
    let rig = Rig::default();
    let x_of = |algn: &str| {
        let space = Rig::chart_space(&chart(
            &format!(r#"<c:lblAlgn val="{algn}"/><c:lblOffset val="100"/>"#),
            14,
            false,
        ));
        let data = rig.read(&space);
        let drawn = rig.draw_text(&data, W, H);
        let plot = rig.plot_text(&data, W, H);
        (runs_of(&drawn, "Q1")[0].x, plot)
    };
    let (centred, plot) = x_of("ctr");
    let (left, _) = x_of("l");
    let (right, _) = x_of("r");
    let slot = plot.w / 5.0;
    assert!(
        (left - plot.x).abs() < 0.01,
        "{left} against the slot at {}",
        plot.x
    );
    assert!(left < centred && centred < right);
    // The run ends at the slot's end: its start stands as far left of the end as the
    // centred run's start stands left of the middle, twice.
    let half_width = plot.x + slot / 2.0 - centred;
    assert!((right - (plot.x + slot - 2.0 * half_width)).abs() < 0.01);
}

#[test]
fn a_bar_charts_label_alignment_moves_its_labels_along_the_axis() {
    let rig = Rig::default();
    let y_of = |algn: &str| {
        let space = Rig::chart_space(&chart(&format!(r#"<c:lblAlgn val="{algn}"/>"#), 14, true));
        let data = rig.read(&space);
        runs_of(&rig.draw_text(&data, W, H), "Q1")[0].y
    };
    let (centred, left, right) = (y_of("ctr"), y_of("l"), y_of("r"));
    assert!(left > centred, "l stands lower: {left} against {centred}");
    assert!(
        right < centred,
        "r stands higher: {right} against {centred}"
    );
    assert!(((left - centred) - (centred - right)).abs() < 0.01);
}

/// A label following its source's format takes the point's own cached `@formatCode`
/// (`testing/powerpoint-probes/not-drawn`, `same-chart-point-format`: `3000.00%`).
#[test]
fn a_points_own_format_code_formats_its_label() {
    let rig = Rig::default();
    let xml = chart("", 14, false)
        .replace(
            r#"<c:pt idx="1"><c:v>30</c:v></c:pt>"#,
            r#"<c:pt idx="1" formatCode="0.00%"><c:v>30</c:v></c:pt>"#,
        )
        .replace(
            r#"<c:invertIfNegative val="0"/>"#,
            r#"<c:invertIfNegative val="0"/><c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#,
        );
    let space = Rig::chart_space(&xml);
    let data = rig.read(&space);
    let drawn = rig.draw_text(&data, W, H);
    assert_eq!(runs_of(&drawn, "3000.00%").len(), 1);
    assert_eq!(runs_of(&drawn, "18").len(), 1);
}

/// A value cache counting more points than the categories hold widens the axis by empty
/// categories (`testing/powerpoint-probes/not-drawn`, `same-chart-point-count`: seven slots
/// for five categories under `c:ptCount val="7"`).
#[test]
fn a_value_caches_point_count_widens_the_axis() {
    let rig = Rig::default();
    let slot_of = |xml: String| {
        let space = Rig::chart_space(&xml);
        let data = rig.read(&space);
        assert_eq!(
            data.categories.len(),
            if xml.contains(r#"ptCount val="7""#) {
                7
            } else {
                5
            }
        );
        let drawn = rig.draw_text(&data, W, H);
        runs_of(&drawn, "Q2")[0].x - runs_of(&drawn, "Q1")[0].x
    };
    let five = chart("", 14, false);
    let seven = five.replacen(
        r#"<c:formatCode>General</c:formatCode><c:ptCount val="5"/>"#,
        r#"<c:formatCode>General</c:formatCode><c:ptCount val="7"/>"#,
        1,
    );
    let (wide, narrow) = (slot_of(five), slot_of(seven));
    assert!((wide * 5.0 / 7.0 - narrow).abs() < 0.01, "{wide} {narrow}");
}
