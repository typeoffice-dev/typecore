//! The boxes, alignments, label positions and format indexes of an extended chart, each
//! pinned to what PowerPoint 16.114 drew for `testing/powerpoint-probes/chartex-drawing`.

use slideglance_color::Rgb;
use slideglance_draw::Item;

use super::Rig;
use super::readings::{
    FRAME, TICK_LABELS, VALUE_AXIS, VALUES, axis_lines, columns, draw, draw_text,
};
use crate::chart::chartex::look::{PX_PER_PT, ascent, line_height};
use crate::chart::rig::{filled, near, runs_of, stroked};

const YELLOW: &str = r#"<cx:spPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill><a:ln w="12700"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln></cx:spPr>"#;

/// `boxes` slide 4: the plot surface's box is the plot outset 1.2 pt across and 0.96 pt up
/// and down.
#[test]
fn the_plot_surface_box_stands_just_outside_the_plot() {
    let rig = Rig::default();
    let chart = columns(("", ""), TICK_LABELS, VALUE_AXIS).replacen(
        "<cx:plotAreaRegion>",
        &format!("<cx:plotAreaRegion><cx:plotSurface>{YELLOW}</cx:plotSurface>"),
        1,
    );
    let items = draw(&rig, &chart, "");
    let (x, y) = axis_lines(&items);
    let surface = filled(&items, "FFFF00");
    assert_eq!(surface.len(), 1);
    let b = surface[0].bounds;
    assert!(near(b.x, x - 1.2 * PX_PER_PT, 0.01), "{b:?} {x}");
    assert!(
        near(b.y + b.height, y + 0.96 * PX_PER_PT, 0.01),
        "{b:?} {y}"
    );
    assert_eq!(stroked(&items, "0000FF").len(), 1);
}

/// `boxes` slides 1 and 9 to 13: a title at `min` starts 5.7 pt in, one at the bottom stands
/// on the inner bottom edge, and its `cx:spPr` box is its line.
#[test]
fn a_title_stands_where_its_alignment_and_side_say() {
    let rig = Rig::default();
    let title = |attrs: &str, inner: &str| {
        let chart = format!(
            "<cx:title {attrs}><cx:tx><cx:txData><cx:v>Chart Title</cx:v></cx:txData></cx:tx>{inner}</cx:title>{}",
            columns(("", ""), TICK_LABELS, VALUE_AXIS)
        );
        draw_text(&rig, VALUES, &chart)
    };
    let run = |items: &[Item]| {
        runs_of(items, "Chart Title")
            .into_iter()
            .next()
            .expect("the title")
    };
    assert!(near(
        run(&title(r#"pos="t" align="min""#, "")).x,
        5.7 * PX_PER_PT,
        0.01
    ));
    let centred = run(&title(r#"pos="t" align="ctr""#, "")).x;
    let right = run(&title(r#"pos="t" align="max""#, "")).x;
    assert!(
        centred < right && right > FRAME.0 / 2.0,
        "{centred} {right}"
    );
    let bottom = run(&title(r#"pos="b""#, ""));
    assert!(bottom.y > FRAME.1 - 40.0, "{bottom:?}");
    let boxed = title(r#"pos="t""#, YELLOW);
    let b = filled(&boxed, "FFFF00");
    assert_eq!(b.len(), 1);
    assert!(near(
        b[0].bounds.height,
        line_height(14.0 * PX_PER_PT),
        0.01
    ));
}

/// `boxes` slides 2 and 14 to 19: a legend at `min` or `max` has its box at the frame's
/// inner edge, and its `cx:spPr` box pads its entries.
#[test]
fn a_legend_stands_where_its_alignment_says() {
    let rig = Rig::default();
    let swatch = |legend: &str| {
        let chart = format!("{}{legend}", columns(("", ""), TICK_LABELS, VALUE_AXIS));
        let items = draw(&rig, &chart, "");
        let swatches: Vec<_> = filled(&items, "4472C4")
            .into_iter()
            .filter(|d| near(d.bounds.width, 9.6, 1e-6) && near(d.bounds.height, 9.6, 1e-6))
            .collect();
        (swatches[0].bounds, items)
    };
    let inner = 5.4 * PX_PER_PT;
    let row = line_height(8.88 * PX_PER_PT);
    let (top, _) = swatch(r#"<cx:legend pos="r" align="min"/>"#);
    assert!(
        near(top.y, inner + 7.2 * PX_PER_PT + row / 2.0 - 4.8, 0.01),
        "{top:?}"
    );
    let (bottom, _) = swatch(r#"<cx:legend pos="r" align="max"/>"#);
    assert!(near(
        bottom.y + bottom.height,
        FRAME.1 - inner - 7.2 * PX_PER_PT - row / 2.0 + 4.8,
        0.01
    ));
    let (left, _) = swatch(r#"<cx:legend pos="b" align="min"/>"#);
    assert!(near(left.x, inner + 8.88 * PX_PER_PT, 0.01), "{left:?}");
    let (_, boxed) = swatch(&format!(
        r#"<cx:legend pos="r" align="ctr">{YELLOW}</cx:legend>"#
    ));
    let b = filled(&boxed, "FFFF00");
    assert_eq!(b.len(), 1);
    assert!(near(b[0].bounds.height, row + 2.0 * 7.2 * PX_PER_PT, 0.01));
}

/// `labels` slides 1 to 11: where each `@pos` puts a column's label, measured against the
/// tallest column (C, 40).
#[test]
fn a_columns_label_stands_where_its_position_says() {
    let rig = Rig::default();
    let size = 7.92 * PX_PER_PT;
    let (h, up) = (line_height(size), ascent(size));
    let at = |pos: &str, inner: &str| {
        let attr = if pos.is_empty() {
            String::new()
        } else {
            format!(r#" pos="{pos}""#)
        };
        let labels = format!(
            r#"<cx:dataLabels{attr}>{inner}<cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels>"#
        );
        let items = draw_text(
            &rig,
            VALUES,
            &columns(("", &labels), TICK_LABELS, VALUE_AXIS),
        );
        let bar = filled(&items, "4472C4")
            .into_iter()
            .filter(|d| d.bounds.height > 9.6)
            .nth(2)
            .expect("column C")
            .bounds;
        let run = runs_of(&items, "40")
            .into_iter()
            .find(|r| r.x > bar.x - 40.0 && r.x < (bar.x + bar.width) + 10.0)
            .expect("C's label");
        (bar, run, items)
    };
    let (bar, run, _) = at("", "");
    assert!(near(run.y, bar.y - h + up, 0.01), "unstated: past the end");
    for pos in ["outEnd", "t"] {
        assert!(near(at(pos, "").1.y, bar.y - h + up, 0.01), "{pos}");
    }
    let (_, run, _) = at("inEnd", "");
    assert!(near(run.y, bar.y + up, 0.01));
    assert_eq!(run.fill.map(|c| c.rgb), Some(Rgb::new(255, 255, 255)));
    let (bar, run, _) = at("ctr", "");
    assert!(near(run.y, bar.y + bar.height / 2.0 - h / 2.0 + up, 0.01));
    let (bar, run, _) = at("inBase", "");
    assert!(near(run.y, (bar.y + bar.height) - h + up, 0.01));
    assert!(near(
        at("b", "").1.y,
        (bar.y + bar.height) - h + up + 1.05 * PX_PER_PT,
        0.01
    ));
    let (bar, run, _) = at("r", "");
    assert!(near(run.x, bar.x + bar.width, 0.01));
    let (bar, run, _) = at("l", "");
    assert!(run.x < bar.x);
    let (bar, run, _) = at("bestFit", "");
    assert!(near(run.y, bar.y - h / 2.0 + up, 0.01));
    let (_, run, items) = at("outEnd", YELLOW);
    let boxes = filled(&items, "FFFF00");
    assert_eq!(boxes.len(), 5, "one box to each label");
    assert!(boxes.iter().any(|b| near(b.bounds.y, run.y - up, 0.01)));
}

/// `labels` slides 14 to 16: a waterfall's labels stand against each bar's start and end,
/// a decrease's end below its start.
#[test]
fn a_waterfalls_label_stands_against_its_bars_start_and_end() {
    let rig = Rig::default();
    let size = 7.92 * PX_PER_PT;
    let (h, up) = (line_height(size), ascent(size));
    let at = |pos: &str| {
        let chart = format!(
            concat!(
                r#"<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="waterfall">"#,
                r#"<cx:dataLabels pos="{}"><cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels>"#,
                r#"<cx:dataId val="0"/></cx:series></cx:plotAreaRegion>"#,
                r#"<cx:axis id="0"><cx:catScaling gapWidth="0.5"/><cx:tickLabels/></cx:axis>"#,
                r#"<cx:axis id="1"><cx:valScaling/><cx:majorGridlines/><cx:tickLabels/></cx:axis></cx:plotArea>"#,
            ),
            pos
        );
        let items = draw_text(&rig, [50.0, 20.0, -15.0, 30.0, -10.0], &chart);
        let decrease = filled(&items, "ED7D31")
            .into_iter()
            .find(|d| d.bounds.height > 9.6)
            .expect("the first decrease")
            .bounds;
        let run = runs_of(&items, "-15")
            .into_iter()
            .next()
            .expect("its label");
        (decrease, run)
    };
    let (bar, run) = at("inEnd");
    assert!(
        near(run.y, (bar.y + bar.height) - h + up, 0.01),
        "inside at its end, the foot"
    );
    let (bar, run) = at("inBase");
    assert!(
        near(run.y, bar.y + up, 0.01),
        "inside at its start, the top"
    );
    let (bar, run) = at("outEnd");
    assert!(
        near(run.y, (bar.y + bar.height) + up, 0.01),
        "past its end, below it"
    );
}

/// `same` slide 3 and `colours` slide 5: a series' automatic colour is the accent its
/// `@formatIdx` names.
#[test]
fn a_series_takes_the_accent_of_its_format_index() {
    let rig = Rig::default();
    let bars = |attrs: &str, hex: &str| {
        let items = draw(&rig, &columns((attrs, ""), TICK_LABELS, VALUE_AXIS), "");
        filled(&items, hex)
            .iter()
            .filter(|d| d.bounds.height > 9.6)
            .count()
    };
    assert_eq!(bars("", "4472C4"), 5);
    assert_eq!(bars(r#" formatIdx="5""#, "70AD47"), 5);
    assert_eq!(bars(r#" formatIdx="1""#, "ED7D31"), 5);
}
