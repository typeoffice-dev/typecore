//! The axis titles, units labels, tick marks, gridlines and axis lines of an extended chart,
//! each pinned to what PowerPoint 16.114 drew for `testing/powerpoint-probes/chartex-drawing`
//! (a column chart in a frame 888 by 468 pt); the helpers the boxes' tests share.

use slideglance_color::Rgb;
use slideglance_draw::Item;

use super::{Rig, space};
use crate::chart::chartex::look::{PX_PER_PT, ascent, line_height};
use crate::chart::rig::{Drawn, near, runs_of, stroked};
use crate::ui_language::UiLanguage;

/// The probe's frame, px.
pub(super) const FRAME: (f64, f64) = (1184.0, 624.0);
/// Gridlines, axis lines and tick marks stating no line: the line grey.
pub(super) const GREY: &str = "D9D9D9";

/// Categories A to E holding `values`.
pub(super) fn data(values: [f64; 5]) -> String {
    let mut out = String::from(r#"<cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="5">"#);
    for (i, c) in ["A", "B", "C", "D", "E"].iter().enumerate() {
        out.push_str(&format!(r#"<cx:pt idx="{i}">{c}</cx:pt>"#));
    }
    out.push_str(
        r#"</cx:lvl></cx:strDim><cx:numDim type="val"><cx:lvl ptCount="5" formatCode="General">"#,
    );
    for (i, v) in values.iter().enumerate() {
        out.push_str(&format!(r#"<cx:pt idx="{i}">{v}</cx:pt>"#));
    }
    out.push_str("</cx:lvl></cx:numDim></cx:data>");
    out
}

pub(super) const VALUES: [f64; 5] = [10.0, 25.0, 40.0, 15.0, 30.0];

/// The probe's column chart: one aggregated series stating `series` (its attributes, then
/// what it states before its data id), a category axis stating `cat` and a value axis
/// stating `val` after their scalings.
pub(super) fn columns(series: (&str, &str), cat: &str, val: &str) -> String {
    format!(
        concat!(
            r#"<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="clusteredColumn"{}>{}"#,
            r#"<cx:dataId val="0"/><cx:layoutPr><cx:aggregation/></cx:layoutPr></cx:series></cx:plotAreaRegion>"#,
            r#"<cx:axis id="0"><cx:catScaling gapWidth="0.5"/>{}</cx:axis>"#,
            r#"<cx:axis id="1"><cx:valScaling/>{}</cx:axis></cx:plotArea>"#,
        ),
        series.0, series.1, cat, val
    )
}

pub(super) const TICK_LABELS: &str = "<cx:tickLabels/>";
pub(super) const VALUE_AXIS: &str = "<cx:majorGridlines/><cx:tickLabels/>";

pub(super) fn draw(rig: &Rig, chart: &str, after: &str) -> Vec<Item> {
    let space = space(&data(VALUES), chart, after);
    rig.draw(&rig.read(&space), FRAME)
}

pub(super) fn draw_text(rig: &Rig, values: [f64; 5], chart: &str) -> Vec<Item> {
    let space = space(&data(values), chart, "");
    rig.draw_text(&rig.read(&space), FRAME)
}

/// The two ends of each straight segment `d` among `paths`.
fn ends(d: &Drawn) -> Option<((f64, f64), (f64, f64))> {
    match d.points.as_slice() {
        [a, b] => Some((*a, *b)),
        _ => None,
    }
}

/// The vertical segments of `paths` `length` px long, as `(x, top)`.
fn vertical(paths: &[Drawn], length: f64) -> Vec<(f64, f64)> {
    paths
        .iter()
        .filter_map(ends)
        .filter(|(a, b)| near(a.0, b.0, 1e-6) && near((a.1 - b.1).abs(), length, 0.01))
        .map(|(a, b)| (a.0, a.1.min(b.1)))
        .collect()
}

/// The horizontal segments of `paths` `length` px long, as `(left, y)`.
fn horizontal(paths: &[Drawn], length: f64) -> Vec<(f64, f64)> {
    paths
        .iter()
        .filter_map(ends)
        .filter(|(a, b)| near(a.1, b.1, 1e-6) && near((a.0 - b.0).abs(), length, 0.01))
        .map(|(a, b)| (a.0.min(b.0), a.1))
        .collect()
}

/// The value axis line's x and the category axis line's y: the leftmost long vertical
/// grey segment and the lowest full-width horizontal one (the columns stand on zero, at the
/// plot's foot).
pub(super) fn axis_lines(items: &[Item]) -> (f64, f64) {
    let grey = stroked(items, GREY);
    let x = grey
        .iter()
        .filter(|d| d.bounds.height > 100.0 && d.bounds.width < 1e-6)
        .map(|d| d.bounds.x)
        .fold(f64::INFINITY, f64::min);
    let y = grey
        .iter()
        .filter(|d| d.bounds.width > 500.0 && d.bounds.height < 1e-6)
        .map(|d| d.bounds.y)
        .fold(f64::NEG_INFINITY, f64::max);
    (x, y)
}

/// `axes` slides 5 to 7 and 9 to 11: major marks run 2.88 pt and minor ones 1.8 pt on each
/// side they are drawn on, at the band bounds and the bands' middles of the category axis.
#[test]
fn tick_marks_run_as_far_as_powerpoint_draws_them() {
    let rig = Rig::default();
    let marks = |kind: &str, which: &str| {
        let ticks = format!(r#"<cx:{which}TickMarks type="{kind}"/>"#);
        draw(
            &rig,
            &columns(("", ""), &format!("{ticks}{TICK_LABELS}"), VALUE_AXIS),
            "",
        )
    };
    let major = 2.88 * PX_PER_PT;
    let minor = 1.8 * PX_PER_PT;
    let out = marks("out", "major");
    let (_, foot) = axis_lines(&out);
    let down = vertical(&stroked(&out, GREY), major);
    assert_eq!(down.len(), 6, "a mark at each of the five bands' bounds");
    assert!(
        down.iter().all(|(_, top)| near(*top, foot, 0.01)),
        "{down:?}"
    );
    let up = vertical(&stroked(&marks("in", "major"), GREY), major);
    assert!(
        up.iter().all(|(_, top)| near(*top, foot - major, 0.01)),
        "{up:?}"
    );
    assert_eq!(
        vertical(&stroked(&marks("cross", "major"), GREY), 2.0 * major).len(),
        6
    );
    assert!(vertical(&stroked(&marks("none", "major"), GREY), major).is_empty());
    assert_eq!(
        vertical(&stroked(&marks("out", "minor"), GREY), minor).len(),
        11
    );
    assert_eq!(
        vertical(&stroked(&marks("cross", "minor"), GREY), 2.0 * minor).len(),
        11
    );
}

/// `axes` slides 12 and 17: the value axis's marks stand to its left in its own line.
#[test]
fn value_axis_marks_take_the_axis_line() {
    let rig = Rig::default();
    let red = r#"<cx:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></cx:spPr>"#;
    let items = draw(
        &rig,
        &columns(
            ("", ""),
            TICK_LABELS,
            &format!(r#"<cx:majorGridlines/><cx:majorTickMarks type="out"/><cx:tickLabels/>{red}"#),
        ),
        "",
    );
    let marks = horizontal(&stroked(&items, "FF0000"), 2.88 * PX_PER_PT);
    assert_eq!(marks.len(), 10, "one at each labelled value 0 to 45");
    let line: Vec<_> = stroked(&items, "FF0000")
        .into_iter()
        .filter(|d| d.bounds.height > 100.0)
        .collect();
    assert_eq!(line.len(), 1);
    assert!(near(
        line[0].stroke.expect("a stroke").1,
        2.25 * PX_PER_PT,
        1e-6
    ));
    assert!(
        marks
            .iter()
            .all(|(x, _)| near(*x + 2.88 * PX_PER_PT, line[0].bounds.x, 0.01))
    );
}

/// `axes` slides 13 to 15: minor gridlines stating no line draw nothing; stating one, they
/// are drawn at a fifth of the major unit in it; major gridlines take the line they state.
#[test]
fn gridlines_take_the_lines_they_state() {
    let rig = Rig::default();
    let full = |items: &[Item], hex: &str| {
        stroked(items, hex)
            .iter()
            .filter(|d| d.bounds.width > 1000.0 && d.bounds.height < 1e-6)
            .count()
    };
    let plain = draw(&rig, &columns(("", ""), TICK_LABELS, VALUE_AXIS), "");
    let unstated = draw(
        &rig,
        &columns(
            ("", ""),
            TICK_LABELS,
            "<cx:majorGridlines/><cx:minorGridlines/><cx:tickLabels/>",
        ),
        "",
    );
    assert_eq!(full(&plain, GREY), full(&unstated, GREY));
    let green = r#"<cx:minorGridlines><cx:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln></cx:spPr></cx:minorGridlines>"#;
    let red = r#"<cx:majorGridlines><cx:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></cx:spPr></cx:majorGridlines>"#;
    let stated = draw(
        &rig,
        &columns(
            ("", ""),
            TICK_LABELS,
            &format!("{red}{green}<cx:tickLabels/>"),
        ),
        "",
    );
    assert_eq!(full(&stated, "00B050"), 46, "0 to 45 in steps of 1");
    assert_eq!(full(&stated, "FF0000"), 10, "0 to 45 in steps of 5");
}

/// `axes` slides 17 and 18: an axis's `cx:spPr` line takes the place of the grey one, and a
/// line of no fill draws none.
#[test]
fn an_axis_line_is_drawn_as_the_axis_states() {
    let rig = Rig::default();
    let blue = r#"<cx:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln></cx:spPr>"#;
    let none = r#"<cx:spPr><a:ln><a:noFill/></a:ln></cx:spPr>"#;
    let items = draw(
        &rig,
        &columns(
            ("", ""),
            &format!("{TICK_LABELS}{none}"),
            &format!("{VALUE_AXIS}{blue}"),
        ),
        "",
    );
    let lines = stroked(&items, "0000FF");
    assert_eq!(lines.len(), 1);
    assert!(near(
        lines[0].stroke.expect("a stroke").1,
        3.0 * PX_PER_PT,
        1e-6
    ));
    let plain = draw(&rig, &columns(("", ""), TICK_LABELS, VALUE_AXIS), "");
    let long = |items: &[Item]| {
        stroked(items, GREY)
            .iter()
            .filter(|d| d.bounds.width > 1000.0)
            .count()
    };
    assert_eq!(
        long(&items) + 1,
        long(&plain),
        "the category axis line is not drawn"
    );
}

/// The room an axis title of `size_pt` takes off the plot: `1.221 s + 6.44` pt
/// (`titles`: 17.28 pt at 8.88 pt, 21.12 at 12, 35.76 at 24).
fn title_room(size_pt: f64) -> f64 {
    line_height(size_pt * PX_PER_PT) + 6.44 * PX_PER_PT
}

/// `titles` slides 1, 3 and 5: an axis title takes its line and 6.44 pt off the plot's
/// side, the value title reading upwards.
#[test]
fn axis_titles_take_their_room_off_the_plot() {
    let rig = Rig::default();
    let title = |text: &str, size: &str| {
        let props = if size.is_empty() {
            String::new()
        } else {
            format!(
                r#"<cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></cx:txPr>"#
            )
        };
        format!(
            "<cx:title><cx:tx><cx:txData><cx:v>{text}</cx:v></cx:txData></cx:tx>{props}</cx:title>"
        )
    };
    let (x0, y0) = axis_lines(&draw(&rig, &columns(("", ""), TICK_LABELS, VALUE_AXIS), ""));
    for (size, pt) in [("", 8.88), ("1200", 12.0), ("2400", 24.0)] {
        let items = draw(
            &rig,
            &columns(
                ("", ""),
                &format!("{}{TICK_LABELS}", title("Category Title", size)),
                &format!("{}{VALUE_AXIS}", title("Value Title", size)),
            ),
            "",
        );
        let (x, y) = axis_lines(&items);
        assert!(near(x - x0, title_room(pt), 0.01), "{pt} pt: {x0} {x}");
        assert!(near(y0 - y, title_room(pt), 0.01), "{pt} pt: {y0} {y}");
    }
    let items = draw_text(
        &rig,
        VALUES,
        &columns(
            ("", ""),
            &format!("{}{TICK_LABELS}", title("Category Title", "")),
            &format!("{}{VALUE_AXIS}", title("Value Title", "")),
        ),
    );
    let value = runs_of(&items, "Value Title");
    assert!(value.first().is_some_and(|r| r.turned), "{value:?}");
    let category = runs_of(&items, "Category Title");
    let size = 8.88 * PX_PER_PT;
    // The box stands on the inner bottom edge (7.4 px up, the chart's bottom padding).
    let baseline = FRAME.1 - 7.4 - line_height(size) + ascent(size);
    assert!(
        category
            .first()
            .is_some_and(|r| near(r.y, baseline, 0.01) && !r.turned)
    );
}

/// `units` slides 2 to 22 and `titles` slide 7: the value labels are divided by the unit,
/// and a units label reads upwards against them, taking its line off the plot's side, and
/// its line and 6.44 pt more after a value title.
#[test]
fn a_units_label_names_the_unit_the_labels_are_divided_by() {
    let rig = Rig::default();
    let thousands = VALUES.map(|v| v * 1000.0);
    let units = r#"<cx:units unit="thousands"><cx:unitsLabel/></cx:units>"#;
    let items = draw_text(
        &rig,
        thousands,
        &columns(("", ""), TICK_LABELS, &format!("{units}{VALUE_AXIS}")),
    );
    let label = runs_of(&items, "Thousands");
    assert!(label.first().is_some_and(|r| r.turned), "{label:?}");
    assert!(!runs_of(&items, "45").is_empty() && runs_of(&items, "45000").is_empty());
    let room = line_height(8.88 * PX_PER_PT);
    let at = |val: &str| {
        let space = space(&data(thousands), &columns(("", ""), TICK_LABELS, val), "");
        axis_lines(&rig.draw(&rig.read(&space), FRAME)).0
    };
    // Against the same unit with no label, whose value labels are as wide.
    let none = r#"<cx:units unit="thousands"/>"#;
    let plain = at(&format!("{none}{VALUE_AXIS}"));
    assert!(near(
        at(&format!("{units}{VALUE_AXIS}")) - plain,
        room,
        0.01
    ));
    let title = "<cx:title><cx:tx><cx:txData><cx:v>V</cx:v></cx:txData></cx:tx></cx:title>";
    let titled = at(&format!("{title}{none}{VALUE_AXIS}"));
    assert!(near(titled - plain, title_room(8.88), 0.01));
    assert!(near(
        at(&format!("{title}{units}{VALUE_AXIS}")) - titled,
        room + 6.44 * PX_PER_PT,
        0.01
    ));
    let unlabelled = draw_text(
        &rig,
        thousands,
        &columns(("", ""), TICK_LABELS, &format!("{none}{VALUE_AXIS}")),
    );
    assert!(
        runs_of(&unlabelled, "Thousands").is_empty(),
        "no label without cx:unitsLabel"
    );
}

/// `units` slide 22: data labels are divided by the value axis's unit too.
#[test]
fn data_labels_are_divided_by_the_value_axis_unit() {
    let rig = Rig::default();
    let labels = r#"<cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels>"#;
    let items = draw_text(
        &rig,
        VALUES.map(|v| v * 1000.0),
        &columns(
            ("", labels),
            TICK_LABELS,
            &format!(r#"<cx:units unit="thousands"/>{VALUE_AXIS}"#),
        ),
    );
    assert!(!runs_of(&items, "40").is_empty() && runs_of(&items, "40000").is_empty());
}

/// `risky-offset` slide 2: an axis title moved by `cx:offset` stands half an inch (48 px)
/// right and down of its place, the plot staying where it was, and a title moved past the
/// frame stops at its edge.
#[test]
fn a_moved_axis_title_stands_its_offset_inside_the_frame() {
    let rig = Rig::default();
    let title = |text: &str, offset: &str| {
        format!(
            "<cx:title><cx:tx><cx:txData><cx:v>{text}</cx:v></cx:txData></cx:tx>{offset}</cx:title>"
        )
    };
    let at = |offset: &str| {
        let chart = columns(
            ("", ""),
            &format!("{}{TICK_LABELS}", title("Category Title", offset)),
            &format!("{}{VALUE_AXIS}", title("Value Title", offset)),
        );
        let items = draw_text(&rig, VALUES, &chart);
        let run = |text: &str| runs_of(&items, text).into_iter().next().expect("a title");
        (
            run("Category Title"),
            run("Value Title"),
            axis_lines(&items),
        )
    };
    let (cat0, value0, lines0) = at("");
    let (cat1, value1, lines1) = at(r#"<cx:offset top="0.5" left="0.5"/>"#);
    assert!(
        near(lines0.0, lines1.0, 1e-9) && near(lines0.1, lines1.1, 1e-9),
        "the plot stays"
    );
    assert!(near(cat1.x - cat0.x, 48.0, 0.01), "{} {}", cat0.x, cat1.x);
    let size = 8.88 * PX_PER_PT;
    assert!(
        near(cat1.y, FRAME.1 - line_height(size) + ascent(size), 0.01),
        "{}",
        cat1.y
    );
    assert!(near(value1.x - value0.x, 48.0, 0.01) && near(value1.y - value0.y, 48.0, 0.01));
}

/// `titles` slides 3, 8, 10 and 11, `units` slide 19: a typed (`cx:rich`) title draws as its
/// runs state, else 18 pt in `tx1`, whatever its `cx:txPr` says (the runs name Calibri, the
/// face the tests hold); a title or a units
/// label whose `cx:txPr` holds an empty paragraph draws no text and keeps its room.
#[test]
fn rich_and_text_property_titles_draw_as_powerpoint_draws_them() {
    let rig = Rig::default();
    let props = |size: &str| {
        format!(
            r#"<cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></cx:txPr>"#
        )
    };
    let rich = |run: &str| {
        format!(
            r#"<cx:tx><cx:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"{run}><a:latin typeface="Calibri"/></a:rPr><a:t>Category Title</a:t></a:r></a:p></cx:rich></cx:tx>"#
        )
    };
    let category = |title: &str| {
        let items = draw_text(
            &rig,
            VALUES,
            &columns(
                ("", ""),
                &format!("<cx:title>{title}</cx:title>{TICK_LABELS}"),
                VALUE_AXIS,
            ),
        );
        (runs_of(&items, "Category Title"), axis_lines(&items).1)
    };
    let (runs, _) = category(&format!("{}{}", rich(""), props("1200")));
    let run = runs.first().expect("a rich title is drawn");
    assert!(near(run.size, 18.0 * PX_PER_PT, 1e-6), "{run:?}");
    assert_eq!(run.fill.map(|c| c.rgb), Some(Rgb::new(0, 0, 0)));
    let (runs, _) = category(&rich(r#" sz="1200""#));
    assert!(
        runs.first()
            .is_some_and(|r| near(r.size, 12.0 * PX_PER_PT, 1e-6))
    );
    let data = "<cx:tx><cx:txData><cx:v>Category Title</cx:v></cx:txData></cx:tx>";
    let (runs, foot) = category(&format!("{data}{}", props("1200")));
    assert!(
        runs.is_empty(),
        "the empty paragraph of cx:txPr is drawn in place of the cell"
    );
    let (_, plain) = axis_lines(&draw(&rig, &columns(("", ""), TICK_LABELS, VALUE_AXIS), ""));
    assert!(
        near(plain - foot, title_room(12.0), 0.01),
        "its room is kept"
    );
    let units = format!(
        r#"<cx:units unit="thousands"><cx:unitsLabel>{}</cx:unitsLabel></cx:units>{VALUE_AXIS}"#,
        props("1400")
    );
    let items = draw_text(
        &rig,
        VALUES.map(|v| v * 1000.0),
        &columns(("", ""), TICK_LABELS, &units),
    );
    assert!(runs_of(&items, "Thousands").is_empty());
}

/// Each `cx:units @unit` names itself in the language the caller draws in: all nine units
/// in English and Korean (PowerPoint 16.114 in Korean wrote 천, 백만, x 10000), and a label
/// stating its own text is drawn as written.
#[test]
fn a_units_label_is_named_in_the_language_drawn_in() {
    let names = [
        ("hundreds", 1.0e2, "Hundreds", "백"),
        ("thousands", 1.0e3, "Thousands", "천"),
        ("tenThousands", 1.0e4, "10000", "x 10000"),
        ("hundredThousands", 1.0e5, "100000", "x 100000"),
        ("millions", 1.0e6, "Millions", "백만"),
        ("tenMillions", 1.0e7, "10000000", "x 10000000"),
        ("hundredMillions", 1.0e8, "100000000", "x 100000000"),
        ("billions", 1.0e9, "Billions", "10억"),
        ("trillions", 1.0e12, "Trillions", "조"),
    ];
    for (unit, divisor, english, korean) in names {
        let units = format!(r#"<cx:units unit="{unit}"><cx:unitsLabel/></cx:units>{VALUE_AXIS}"#);
        for (language, name, other) in [
            (UiLanguage::English, english, korean),
            (UiLanguage::Korean, korean, english),
        ] {
            let rig = Rig::default().in_language(language);
            let items = draw_text(
                &rig,
                VALUES.map(|v| v * divisor),
                &columns(("", ""), TICK_LABELS, &units),
            );
            let label = runs_of(&items, name);
            assert!(
                label.first().is_some_and(|r| r.turned),
                "{unit} {language:?}"
            );
            assert!(runs_of(&items, other).is_empty(), "{unit} {language:?}");
        }
        let stated = format!(
            r#"<cx:units unit="{unit}"><cx:unitsLabel><cx:tx><cx:txData><cx:v>USD m</cx:v></cx:txData></cx:tx></cx:unitsLabel></cx:units>{VALUE_AXIS}"#
        );
        for language in UiLanguage::ALL {
            let rig = Rig::default().in_language(language);
            let items = draw_text(
                &rig,
                VALUES.map(|v| v * divisor),
                &columns(("", ""), TICK_LABELS, &stated),
            );
            assert!(!runs_of(&items, "USD m").is_empty(), "{unit} {language:?}");
            assert!(runs_of(&items, english).is_empty() && runs_of(&items, korean).is_empty());
        }
    }
}
