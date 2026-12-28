//! SlideGlance 1's InkML reader tests.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::*;

const HEAD: &str = r##"<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" max="32767" units="cm"/><inkml:channel name="Y" type="integer" max="32767" units="cm"/><inkml:channel name="F" type="integer" max="32767" units="dev"/></inkml:traceFormat><inkml:channelProperties><inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/></inkml:channelProperties></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.5" units="cm"/><inkml:brushProperty name="height" value="0.25" units="cm"/><inkml:brushProperty name="color" value="#FFFF00"/><inkml:brushProperty name="tip" value="rectangle"/><inkml:brushProperty name="rasterOp" value="maskPen"/><inkml:brushProperty name="transparency" value="128"/><inkml:brushProperty name="ignorePressure" value="true"/></inkml:brush></inkml:definitions>"##;

fn doc(traces: &str) -> String {
    format!("{HEAD}{traces}</inkml:ink>")
}

fn parse_inkml_all(xml: &str) -> Vec<InkTrace> {
    read_inkml(xml.as_bytes(), 500_000)
}

/// Runs `work` and fails when it takes longer than `limit`.
fn within<T>(limit: std::time::Duration, work: impl FnOnce() -> T) -> T {
    let started = std::time::Instant::now();
    let out = work();
    assert!(
        started.elapsed() < limit,
        "took {:?}, limit {limit:?}",
        started.elapsed()
    );
    out
}

const SECONDS_10: std::time::Duration = std::time::Duration::from_secs(10);

#[test]
fn nesting_past_the_depth_limit_ends_the_walk_with_what_was_read() {
    let depth = 200_000;
    let xml = format!(
        "{}{}{}",
        r#"<ink xmlns="http://www.w3.org/2003/InkML"><trace>1 1, 2 2</trace>"#,
        "<g>".repeat(depth),
        "<trace>3 3, 4 4</trace>"
    );
    let traces = within(SECONDS_10, || parse_inkml_all(&xml));
    assert_eq!(traces.len(), 1, "the trace beyond the limit is not read");
}

#[test]
fn a_format_of_many_channels_is_cut_and_stays_cheap_per_trace() {
    let channels = r#"<channel name="X"/><channel name="Y"/>"#.to_owned()
        + &r#"<channel name="Z"/>"#.repeat(100_000);
    let traces = "<trace>1 1, 2 2</trace>".repeat(20_000);
    let xml = format!(
        r##"<ink xmlns="http://www.w3.org/2003/InkML"><definitions><context xml:id="c"><inkSource><traceFormat>{channels}</traceFormat></inkSource></context></definitions><context contextRef="#c"/>{traces}</ink>"##
    );
    let read = within(SECONDS_10, || parse_inkml_all(&xml));
    assert_eq!(read.len(), 20_000);
}

#[test]
fn traces_and_definitions_are_counted() {
    let brushes: String = (0..(MAX_DEFINITIONS + 100)).fold(String::new(), |mut out, i| {
        let _ = write!(out, r#"<brush xml:id="b{i}"/>"#);
        out
    });
    let traces = "<trace>1 1</trace>".repeat(MAX_TRACES + 100);
    let xml = format!(
        r#"<ink xmlns="http://www.w3.org/2003/InkML"><definitions>{brushes}</definitions>{traces}</ink>"#
    );
    let read = within(SECONDS_10, || parse_inkml_all(&xml));
    assert_eq!(read.len(), MAX_TRACES);
}

#[test]
fn one_point_of_endless_tokens_reads_no_more_than_its_channels() {
    let point = "1 ".repeat(5_000_000);
    let xml = format!(r#"<ink xmlns="http://www.w3.org/2003/InkML"><trace>{point}</trace></ink>"#);
    let read = within(SECONDS_10, || parse_inkml_all(&xml));
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].points.len(), 1);
}

#[test]
fn a_brush_wider_than_any_slide_is_clamped() {
    let xml = r##"<ink xmlns="http://www.w3.org/2003/InkML"><definitions><brush xml:id="b"><brushProperty name="width" value="1e30" units="m"/><brushProperty name="height" value="9e300" units="cm"/></brush></definitions><trace brushRef="#b">0 0, 1 1</trace></ink>"##;
    let read = parse_inkml_all(xml);
    let brush = &read[0].brush;
    assert!((brush.width - MAX_BRUSH_EMU).abs() < 1e-6);
    assert!(brush.height <= MAX_BRUSH_EMU);
}

#[test]
fn a_file_cut_inside_a_character_or_holding_no_utf8_reads_what_comes_before() {
    let doc = r#"<ink xmlns="http://www.w3.org/2003/InkML"><trace>1 1, 2 2</trace></ink>"#;
    let mut bytes = doc.as_bytes().to_vec();
    bytes.extend_from_slice(&[0xC3]);
    assert_eq!(read_inkml(&bytes, 100).len(), 1);
    assert!(read_inkml(&[0xFF, 0xFE], 100).is_empty());
}

#[test]
fn reads_brush_properties_in_emu() {
    let traces = parse_inkml_all(&doc(
        r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 0, 1000 0 32767</inkml:trace>"##,
    ));
    assert_eq!(traces.len(), 1);
    let brush = &traces[0].brush;
    assert_eq!(brush.color, [255, 255, 0]);
    assert!((brush.width - 180_000.0).abs() < 1e-6);
    assert!((brush.height - 90_000.0).abs() < 1e-6);
    assert_eq!(brush.tip, InkTip::Rectangle);
    assert_eq!(brush.raster_op, InkRasterOp::MaskPen);
    assert_eq!(brush.transparency, 128);
    assert!(brush.ignore_pressure);
    assert!(!brush.fit_to_curve);
}

#[test]
fn reads_fit_to_curve() {
    let doc = r##"<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions>
<inkml:brush xml:id="br0"><inkml:brushProperty name="fitToCurve" value="1"/></inkml:brush>
<inkml:brush xml:id="br1"><inkml:brushProperty name="fitToCurve" value="0"/></inkml:brush>
</inkml:definitions>
<inkml:trace brushRef="#br0">0 0, 10 10</inkml:trace><inkml:trace brushRef="#br1">0 0, 10 10</inkml:trace></inkml:ink>"##;
    let traces = parse_inkml_all(doc);
    assert!(traces[0].brush.fit_to_curve);
    assert!(!traces[1].brush.fit_to_curve);
}

#[test]
fn decodes_explicit_first_and_second_differences() {
    // 1945 318, then a first difference 470 -76, then second
    // differences 106 13 and 88 16 carried on without a qualifier.
    let traces = parse_inkml_all(&doc(
        r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">1945 318 0,'470'-76'0,"106"13"0,88 16 0</inkml:trace>"##,
    ));
    let xs: Vec<f64> = traces[0].points.iter().map(|p| p.x / 360.0).collect();
    let ys: Vec<f64> = traces[0].points.iter().map(|p| p.y / 360.0).collect();
    // x: 1945, 2415 (v 470), 2991 (v 576), 3655 (v 664)
    assert_eq!(
        xs.iter().map(|v| v.round()).collect::<Vec<_>>(),
        [1945.0, 2415.0, 2991.0, 3655.0]
    );
    // y: 318, 242 (v -76), 179 (v -63), 132 (v -47)
    assert_eq!(
        ys.iter().map(|v| v.round()).collect::<Vec<_>>(),
        [318.0, 242.0, 179.0, 132.0]
    );
}

#[test]
fn pressure_is_a_fraction_of_the_channel_range() {
    let traces = parse_inkml_all(&doc(
        r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 0, 10 0 16384, 20 0 32767</inkml:trace>"##,
    ));
    let p: Vec<f64> = traces[0].points.iter().filter_map(|p| p.pressure).collect();
    assert_eq!(p.len(), 3);
    assert!(p[0].abs() < 1e-9 && (p[2] - 1.0).abs() < 1e-9 && (p[1] - 0.5).abs() < 1e-3);
}

#[test]
fn trace_group_supplies_the_brush() {
    let traces = parse_inkml_all(&doc(
        r##"<inkml:traceGroup contextRef="#ctx0" brushRef="#br0"><inkml:trace>0 0 0, 5 5 0</inkml:trace><inkml:trace>1 1 0, 2 2 0</inkml:trace></inkml:traceGroup>"##,
    ));
    assert_eq!(traces.len(), 2);
    assert!(traces.iter().all(|t| t.brush.color == [255, 255, 0]));
}

#[test]
fn hostile_text_neither_panics_nor_runs_away() {
    for text in [
        "",
        ",,,",
        "'",
        "\"",
        "-",
        "--1",
        "1e999 1e999 0",
        "?, *, ? ?",
        "99999999999999999999999999999999999999 0 0",
        "#ZZ #",
        "1 2 3 4 5 6 7, 'x",
    ] {
        let _ = parse_inkml_all(&doc(&format!(
            r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">{text}</inkml:trace>"##
        )));
    }
    let many = "1 1 0,".repeat(1_010);
    let traces = read_inkml(
        doc(&format!(
            r##"<inkml:trace contextRef="#ctx0">{many}</inkml:trace><inkml:trace contextRef="#ctx0">1 1 0, 2 2 0</inkml:trace>"##
        ))
        .as_bytes(),
        1_000,
    );
    let total: usize = traces.iter().map(|t| t.points.len()).sum();
    assert_eq!(total, 1_000, "the points stop at the budget");
}

#[test]
fn units_follow_the_channel_resolution() {
    let xml = r##"<ink xmlns="http://www.w3.org/2003/InkML"><definitions><context xml:id="c"><inkSource><traceFormat><channel name="X" units="in"/><channel name="Y" units="cm"/></traceFormat><channelProperties><channelProperty channel="X" name="resolution" value="1000" units="1/in"/></channelProperties></inkSource></context></definitions><trace contextRef="#c">1000 2</trace></ink>"##;
    let traces = parse_inkml_all(xml);
    let p = traces[0].points[0];
    assert!((p.x - 914_400.0).abs() < 1e-6, "{}", p.x);
    assert!((p.y - 720_000.0).abs() < 1e-6, "{}", p.y);
}

#[test]
fn ink_in_a_length_powerpoint_does_not_read_gives_no_trace() {
    for unit in ["mm", "m", "pt", "pc", "himetric"] {
        let xml = format!(
            r##"<ink xmlns="http://www.w3.org/2003/InkML"><definitions><context xml:id="c"><inkSource><traceFormat><channel name="X" units="{unit}"/><channel name="Y" units="{unit}"/></traceFormat></inkSource></context></definitions><trace contextRef="#c">1 2</trace></ink>"##
        );
        assert!(parse_inkml_all(&xml).is_empty(), "{unit}");
    }
}

fn point(x: f64, y: f64, pressure: Option<f64>) -> InkPoint {
    InkPoint { x, y, pressure }
}

#[test]
fn written_strokes_read_back_the_same() {
    let pen = InkBrush {
        color: [0xD1, 0x34, 0x38],
        width: 19_080.0,
        height: 19_080.0,
        ..InkBrush::default()
    };
    let highlighter = InkBrush {
        color: [0xFF, 0xFF, 0x00],
        width: 36_000.0,
        height: 180_000.0,
        tip: InkTip::Rectangle,
        transparency: 128,
        raster_op: InkRasterOp::MaskPen,
        ignore_pressure: true,
        fit_to_curve: true,
        effect: None,
    };
    let traces = vec![
        InkTrace {
            brush: pen.clone(),
            points: vec![
                point(2_540_160.0, 2_540_160.0, None),
                point(3_600_000.0, 3_000_960.0, None),
            ],
            at: None,
        },
        InkTrace {
            brush: highlighter.clone(),
            points: vec![
                point(360.0, 720.0, None),
                point(-1_080.0, 7_200_000.0, None),
            ],
            at: None,
        },
        InkTrace {
            brush: pen,
            points: vec![point(0.0, 0.0, None)],
            at: None,
        },
    ];
    let xml = write_inkml(&traces);
    assert_eq!(
        xml.matches("<inkml:brush ").count(),
        2,
        "one brush per distinct brush"
    );
    assert_eq!(parse_inkml_all(&xml), traces);
}

#[test]
fn pressure_is_written_when_every_trace_carries_it() {
    let traces = vec![InkTrace {
        brush: InkBrush::default(),
        points: vec![point(0.0, 0.0, Some(0.0)), point(360.0, 360.0, Some(1.0))],
        at: None,
    }];
    let read = parse_inkml_all(&write_inkml(&traces));
    assert_eq!(read[0].points[1].pressure, Some(1.0));
    let mixed = vec![
        traces[0].clone(),
        InkTrace {
            brush: InkBrush::default(),
            points: vec![point(0.0, 0.0, None)],
            at: None,
        },
    ];
    let xml = write_inkml(&mixed);
    assert!(!xml.contains(r#"name="F""#));
    assert!(
        parse_inkml_all(&xml)
            .iter()
            .all(|t| t.points.iter().all(|p| p.pressure.is_none()))
    );
}

#[test]
fn only_properties_powerpoint_opens_are_written() {
    // PowerPoint 16.114 opens files whose brushes hold these properties and whose traces hold
    // these channels (`testing/powerpoint-probes/ink-brushes`); a `W` channel keeps it from
    // opening the file, and a pencil trace without an `F` channel ends it.
    let brushes = [
        InkBrush::default(),
        InkBrush {
            tip: InkTip::Rectangle,
            transparency: 128,
            raster_op: InkRasterOp::MaskPen,
            ignore_pressure: true,
            fit_to_curve: true,
            ..InkBrush::default()
        },
    ];
    let traces: Vec<InkTrace> = brushes
        .iter()
        .map(|brush| InkTrace {
            brush: brush.clone(),
            points: vec![point(0.0, 0.0, Some(0.5)), point(360.0, 0.0, Some(1.0))],
            at: None,
        })
        .collect();
    let xml = write_inkml(&traces);
    let allowed: BTreeSet<String> = [
        "width",
        "height",
        "color",
        "tip",
        "transparency",
        "rasterOp",
        "ignorePressure",
        "fitToCurve",
    ]
    .map(String::from)
    .into();
    assert!(
        named(&xml, "<inkml:brushProperty name=").is_subset(&allowed),
        "{xml}"
    );
    let channels: BTreeSet<String> = ["X", "Y", "F"].map(String::from).into();
    assert_eq!(named(&xml, "<inkml:channel name="), channels, "{xml}");
}

/// The values of the attribute after `tag` in `xml`.
fn named(xml: &str, tag: &str) -> BTreeSet<String> {
    xml.split(tag)
        .skip(1)
        .filter_map(|rest| rest.split('"').nth(1).map(str::to_string))
        .collect()
}

#[test]
fn an_effect_brush_is_written_as_powerpoints_pencil_with_force_on_every_point() {
    // PowerPoint 16.114's Draw tab pencil: `width`, `height` and `inkEffects` only, its trace
    // carrying `F`; no `anchorX`, `anchorY` or `scaleFactor`.
    for effect in InkEffect::ALL {
        let traces = vec![
            InkTrace {
                brush: InkBrush {
                    effect: Some(effect),
                    ..InkBrush::default()
                },
                points: vec![point(0.0, 0.0, None), point(360.0, 0.0, None)],
                at: None,
            },
            InkTrace {
                brush: InkBrush::default(),
                points: vec![point(0.0, 360.0, Some(1.0))],
                at: None,
            },
        ];
        let xml = write_inkml(&traces);
        let props = named(&xml, "<inkml:brushProperty name=");
        assert!(props.contains("inkEffects"), "{xml}");
        assert!(
            ["anchorX", "anchorY", "scaleFactor"]
                .iter()
                .all(|p| !props.contains(*p)),
            "{xml}"
        );
        assert!(named(&xml, "<inkml:channel name=").contains("F"), "{xml}");
        let read = parse_inkml_all(&xml);
        assert_eq!(read[0].brush.effect, Some(effect));
        // A point drawn without pressure is written at the mouse's.
        let mouse = read[0].points[0].pressure.unwrap();
        assert!((mouse - 24_575.0 / 32_767.0).abs() < 1e-4, "{mouse}");
    }
}

/// `doc(traces)` with the context's timestamp added after its ink source.
fn doc_at(timestamp: &str, traces: &str) -> String {
    doc(traces).replacen(
        "</inkml:context>",
        &format!(r#"<inkml:timestamp xml:id="ts0" timeString="{timestamp}"/></inkml:context>"#),
        1,
    )
}

const FIRST: f64 = 1_793_409_431_413.0;

#[test]
fn a_context_timestamp_and_a_trace_offset_give_each_stroke_its_time() {
    // The form PowerPoint 16.114 keeps a slide show's ink in: the first trace states no offset.
    let xml = doc_at(
        "2026-10-31T01:17:11.413",
        r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 1,1 1 1</inkml:trace><inkml:trace contextRef="#ctx0" brushRef="#br0" timeOffset="1834">0 0 1</inkml:trace>"##,
    );
    let read = parse_inkml_all(&xml);
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].at, Some(FIRST));
    assert_eq!(read[1].at, Some(FIRST + 1834.0));
}

#[test]
fn a_timestamp_named_by_a_reference_times_the_context_that_refers_to_it() {
    let xml = doc(r##"<inkml:trace contextRef="#ctx0" brushRef="#br0" timeOffset="5">0 0 1</inkml:trace>"##)
        .replacen(
            "<inkml:context xml:id=\"ctx0\">",
            "<inkml:timestamp xml:id=\"ts9\" timeString=\"2026-10-31T01:17:11.413Z\"/><inkml:context xml:id=\"ctx0\" timestampRef=\"#ts9\">",
            1,
        );
    assert_eq!(parse_inkml_all(&xml)[0].at, Some(FIRST + 5.0));
}

#[test]
fn a_file_stating_no_time_or_a_crafted_one_gives_no_time() {
    let trace = r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 1</inkml:trace>"##;
    assert_eq!(parse_inkml_all(&doc(trace))[0].at, None, "no timestamp");
    for bad in ["garbage", "2026-02-30T00:00:00", "", "0001-01-01T00:00:00"] {
        assert_eq!(parse_inkml_all(&doc_at(bad, trace))[0].at, None, "{bad:?}");
    }
    for offset in ["NaN", "inf", "1e300", "-1e300", "x"] {
        let t = format!(
            r##"<inkml:trace contextRef="#ctx0" brushRef="#br0" timeOffset="{offset}">0 0 1</inkml:trace>"##
        );
        let at = parse_inkml_all(&doc_at("2026-10-31T01:17:11.413", &t))[0].at;
        assert!(
            at.is_none() || at == Some(FIRST),
            "{offset}: an offset that is no finite number in range is left out, not summed: {at:?}"
        );
    }
}

#[test]
fn strokes_are_written_with_the_time_they_were_drawn_at_and_read_back_with_it() {
    let stroke = |at: Option<f64>| InkTrace {
        brush: InkBrush::default(),
        points: vec![point(0.0, 0.0, None), point(360.0, 360.0, None)],
        at,
    };
    let traces = vec![
        stroke(Some(FIRST + 1834.0)),
        stroke(Some(FIRST)),
        stroke(None),
        stroke(Some(FIRST + 1834.0)),
    ];
    let xml = write_inkml(&traces);
    assert!(
        xml.contains(r#"<inkml:timestamp xml:id="ts0" timeString="2026-10-31T01:17:11.413"/>"#),
        "{xml}"
    );
    assert_eq!(xml.matches("timeOffset=\"1834\"").count(), 2, "{xml}");
    // A stroke with no time is written at the context's own, the earliest.
    let mut expected = traces.clone();
    expected[2].at = Some(FIRST);
    assert_eq!(parse_inkml_all(&xml), expected);
    // Strokes with no time write no timestamp at all.
    let untimed = write_inkml(&[stroke(None)]);
    assert!(!untimed.contains("timestamp") && !untimed.contains("timeOffset"));
}

#[test]
fn many_traces_each_under_the_cap_read_no_more_points_than_the_cap_allows() {
    // Twenty thousand traces of a hundred points: two million points, read to five hundred
    // thousand.
    let trace = format!("<trace>{}</trace>", "1 1,".repeat(99) + "2 2");
    let xml = format!(
        r#"<ink xmlns="http://www.w3.org/2003/InkML">{}</ink>"#,
        trace.repeat(20_000)
    );
    let limit = 500_000;
    let read = within(SECONDS_10, || read_inkml(xml.as_bytes(), limit));
    let points: usize = read.iter().map(|t| t.points.len()).sum();
    assert!(points <= limit && points >= limit - 100, "{points}");
}

/// `doc(traces)` with a `T` channel of `units` after the others, `per` values a unit.
fn doc_timed(units: &str, per: &str, traces: &str) -> String {
    doc(traces)
        .replacen(
            "</inkml:traceFormat>",
            &format!(r#"<inkml:channel name="T" type="integer" max="2.14748E9" units="{units}"/></inkml:traceFormat>"#),
            1,
        )
        .replacen(
            "</inkml:channelProperties>",
            &format!(r#"<inkml:channelProperty channel="T" name="resolution" value="{per}" units="1/{units}"/></inkml:channelProperties>"#),
            1,
        )
}

#[test]
fn the_points_of_a_recorded_stroke_carry_their_times_from_its_first_point() {
    // The first points of a stroke PowerPoint 16.114 recorded: T is a value a millisecond.
    let trace = r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">3787 4035 24575 0,'43'10'0'3,"0"1"0"1,-1-1 0 0,1 0 0 0,0 0 0-1</inkml:trace>"##;
    let xml = doc_timed("dev", "1", trace);
    let read = read_timed_inkml(xml.as_bytes(), 100);
    assert_eq!(read.len(), 1);
    let (start, stroke) = &read[0];
    assert!(xml[*start..].starts_with("<inkml:trace "), "{start}");
    assert_eq!(stroke.times, [0, 3, 7, 11, 15, 18]);
    assert_eq!(stroke.trace, read_inkml(xml.as_bytes(), 100)[0]);
    // Two thousand values a second, not counted from 0 and once stepping back.
    let trace = r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 0 500,1 1 0 502,2 2 0 501,3 3 0 520</inkml:trace>"##;
    let read = read_timed_inkml(doc_timed("s", "2000", trace).as_bytes(), 100);
    assert_eq!(read[0].1.times, [0, 1, 1, 10]);
}

#[test]
fn times_are_as_many_as_the_points_read_and_none_without_a_time_channel() {
    let trace = r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 0 0,1 1 0 4,2 2 0 8</inkml:trace>"##;
    let xml = doc_timed("dev", "1", &trace.repeat(2));
    let read = read_timed_inkml(xml.as_bytes(), 5);
    let counts: Vec<(usize, usize)> = read
        .iter()
        .map(|(_, t)| (t.trace.points.len(), t.times.len()))
        .collect();
    assert_eq!(counts, [(3, 3), (2, 2)], "cut at the points asked for");
    assert!(read[0].0 < read[1].0, "each at its own element");
    let untimed =
        doc(r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 0,1 1 0</inkml:trace>"##);
    assert!(
        read_timed_inkml(untimed.as_bytes(), 100)[0]
            .1
            .times
            .is_empty()
    );
    // A value no number of milliseconds holds ends at the most `u32` does.
    let far = r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">0 0 0 0,1 1 0 99999999999999999999</inkml:trace>"##;
    let read = read_timed_inkml(doc_timed("dev", "1", far).as_bytes(), 100);
    assert_eq!(read[0].1.times, [0, u32::MAX]);
}

#[test]
fn written_times_read_back_the_same() {
    let stroke = |times: &[u32]| TimedTrace {
        trace: InkTrace {
            brush: InkBrush::default(),
            points: vec![
                point(0.0, 0.0, None),
                point(360.0, 360.0, None),
                point(720.0, 0.0, None),
            ],
            at: None,
        },
        times: times.to_vec(),
    };
    let traces = [stroke(&[0, 4, 1200]), stroke(&[])];
    let xml = write_timed_inkml(&traces);
    assert!(
        xml.contains(r#"<inkml:channel name="T" type="integer" max="2.14748E9" units="dev"/></inkml:traceFormat>"#),
        "{xml}"
    );
    assert!(xml.contains(">0 0 0,1 1 4,2 0 1200</inkml:trace>"), "{xml}");
    let read: Vec<TimedTrace> = read_timed_inkml(xml.as_bytes(), 100)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert_eq!(read[0], traces[0]);
    // A stroke with no times of its own is drawn whole at its start.
    assert_eq!(read[1].times, [0, 0, 0]);
    // No stroke with times writes what the untimed writer writes.
    assert_eq!(
        write_timed_inkml(&traces[1..]),
        write_inkml(&[traces[1].trace.clone()])
    );
}

#[test]
fn an_id_longer_than_the_bound_names_nothing() {
    let read = |id: &str| {
        let xml = format!(
            r##"<ink xmlns="http://www.w3.org/2003/InkML"><definitions><context xml:id="{id}"><inkSource><traceFormat><channel name="X" units="cm"/><channel name="Y" units="cm"/></traceFormat></inkSource></context></definitions><trace contextRef="#{id}">1 2</trace></ink>"##
        );
        let point = read_inkml(xml.as_bytes(), 10)[0].points[0];
        (point.x, point.y)
    };
    // One of the bound's length less the reference's `#` is found, and its channels count in
    // centimetres.
    assert_eq!(
        read(&"c".repeat(MAX_NAME_BYTES - 1)),
        (360_000.0, 720_000.0)
    );
    // A longer one is as if neither the context nor the trace had stated it: himetric, the
    // default format's.
    assert_eq!(read(&"c".repeat(MAX_NAME_BYTES + 1)), (360.0, 720.0));
}

#[test]
fn a_context_built_on_another_leaves_it_as_it_was() {
    let xml = r##"<ink xmlns="http://www.w3.org/2003/InkML"><definitions><context xml:id="a"><inkSource><traceFormat><channel name="X" units="cm"/><channel name="Y" units="cm"/></traceFormat></inkSource></context><context xml:id="b" contextRef="#a"><channelProperties><channelProperty channel="X" name="resolution" value="10" units="1/cm"/></channelProperties></context></definitions><trace contextRef="#a">1 1</trace><trace contextRef="#b">1 1</trace></ink>"##;
    let traces = read_inkml(xml.as_bytes(), 10);
    let x: Vec<f64> = traces.iter().map(|t| t.points[0].x).collect();
    assert_eq!(x, [360_000.0, 36_000.0]);
}
