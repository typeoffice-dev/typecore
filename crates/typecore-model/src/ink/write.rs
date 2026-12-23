//! Writing strokes as an InkML file in the form PowerPoint 16.114 keeps a slide show's ink in
//! (`docs/design/viewer.md` 「잉크 저장」): one context whose `X` and `Y` channels are integers in
//! centimetres at 1000 per centimetre (so one unit is 360 EMU, in the slide's own space), an `F`
//! channel of 0 to 32767 when every trace carries pressure or a brush draws an ink effect, one
//! brush per distinct brush, and each trace's points written as explicit values. When a trace has
//! the time it was drawn at ([`super::InkTrace::at`]) the context states the earliest as its
//! `<inkml:timestamp>` (`ts0`, UTC, the form PowerPoint writes) and each later trace its
//! `timeOffset` in milliseconds from it; a trace without a time takes the earliest.
//!
//! [`write_timed_inkml`] writes the time of each point as PowerPoint 16.114 writes a recorded
//! stroke's: a `T` channel of integers after the others, one value a millisecond from the
//! stroke's first point.
//!
//! A brush with an ink effect is written as PowerPoint 16.114's Draw tab writes its pencil:
//! `width`, `height` and `inkEffects` alone among the effect properties, its traces carrying the
//! `F` channel (`testing/powerpoint-probes/ink-brushes`). PowerPoint ends as it opens a file whose
//! pencil trace has no `F` channel.

use std::fmt::Write as _;

use super::time::format_time_string;
use super::{InkBrush, InkRasterOp, InkTip, InkTrace, TimedTrace};

/// The pressure a point without one is written at when its trace must carry the `F` channel:
/// PowerPoint 16.114's for a mouse, 24575 of 32767.
const MOUSE_FORCE: f64 = 24_575.0 / FORCE_MAX;

/// EMU per InkML unit of the written form: a centimetre (360 000 EMU) over 1000.
pub const EMU_PER_INK_UNIT: f64 = 360.0;

/// The `F` channel's largest value in the written form.
const FORCE_MAX: f64 = 32767.0;

/// The `T` channel's largest value in the written form, which PowerPoint states for it.
const TIME_MAX: u32 = 2_147_480_000;

/// `traces` as an InkML document [`super::read_inkml`] reads back to the same traces, points
/// rounded to the written unit and pressure to the `F` channel's steps.
pub fn write_inkml(traces: &[InkTrace]) -> String {
    let untimed: Vec<Written<'_>> = traces.iter().map(|t| (t, &[][..])).collect();
    written(&untimed)
}

/// [`write_inkml`] with the time of each point, which [`super::read_timed_inkml`] reads back. The
/// points of a trace that states no times are written at its start; no trace stating any writes
/// what [`write_inkml`] writes.
pub fn write_timed_inkml(traces: &[TimedTrace]) -> String {
    let timed: Vec<Written<'_>> = traces
        .iter()
        .map(|t| (&t.trace, t.times.as_slice()))
        .collect();
    written(&timed)
}

/// A trace to write and the time of each of its points.
type Written<'t> = (&'t InkTrace, &'t [u32]);

fn written(traces: &[Written<'_>]) -> String {
    let pressure = !traces.is_empty()
        && (traces.iter().any(|(t, _)| t.brush.effect.is_some())
            || traces
                .iter()
                .all(|(t, _)| t.points.iter().all(|p| p.pressure.is_some())));
    let timed = traces.iter().any(|(_, times)| !times.is_empty());
    let mut brushes: Vec<&InkBrush> = Vec::new();
    for (trace, _) in traces {
        if !brushes.contains(&&trace.brush) {
            brushes.push(&trace.brush);
        }
    }
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" min="-2.14748E9" max="2.14748E9" units="cm"/><inkml:channel name="Y" type="integer" min="-2.14748E9" max="2.14748E9" units="cm"/>"#,
    );
    if pressure {
        out.push_str(r#"<inkml:channel name="F" type="integer" max="32767" units="dev"/>"#);
    }
    if timed {
        out.push_str(r#"<inkml:channel name="T" type="integer" max="2.14748E9" units="dev"/>"#);
    }
    out.push_str(
        r#"</inkml:traceFormat><inkml:channelProperties><inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/>"#,
    );
    if pressure {
        out.push_str(
            r#"<inkml:channelProperty channel="F" name="resolution" value="0" units="1/dev"/>"#,
        );
    }
    if timed {
        out.push_str(
            r#"<inkml:channelProperty channel="T" name="resolution" value="1" units="1/dev"/>"#,
        );
    }
    out.push_str("</inkml:channelProperties></inkml:inkSource>");
    // The earliest time drawn, whole milliseconds: what each `timeOffset` counts from.
    let start = traces
        .iter()
        .filter_map(|(t, _)| t.at)
        .min_by(f64::total_cmp)
        .map(f64::floor)
        .and_then(|at| format_time_string(at).map(|text| (at, text)));
    if let Some((_, text)) = &start {
        let _ = write!(
            out,
            r#"<inkml:timestamp xml:id="ts0" timeString="{text}"/>"#
        );
    }
    out.push_str("</inkml:context>");
    for (i, brush) in brushes.iter().enumerate() {
        write_brush(&mut out, i, brush);
    }
    out.push_str("</inkml:definitions>");
    for (trace, times) in traces {
        let brush = brushes
            .iter()
            .position(|b| *b == &trace.brush)
            .unwrap_or_default();
        let _ = write!(
            out,
            r##"<inkml:trace contextRef="#ctx0" brushRef="#br{brush}""##
        );
        if let (Some((first, _)), Some(at)) = (&start, trace.at) {
            let offset = (at - first).round() as i64;
            if offset > 0 {
                let _ = write!(out, r#" timeOffset="{offset}""#);
            }
        }
        out.push('>');
        for (i, p) in trace.points.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{} {}", unit(p.x), unit(p.y));
            if pressure {
                let f = (p.pressure.unwrap_or(MOUSE_FORCE).clamp(0.0, 1.0) * FORCE_MAX).round();
                let _ = write!(out, " {f}");
            }
            if timed {
                let t = times.get(i).or(times.last()).copied().unwrap_or(0);
                let t = t.min(TIME_MAX);
                let _ = write!(out, " {t}");
            }
        }
        out.push_str("</inkml:trace>");
    }
    out.push_str("</inkml:ink>");
    out
}

/// An EMU length in the written unit, as an integer.
fn unit(emu: f64) -> i64 {
    (emu / EMU_PER_INK_UNIT).round() as i64
}

fn write_brush(out: &mut String, index: usize, brush: &InkBrush) {
    let cm = |emu: f64| emu / 360_000.0;
    let [r, g, b] = brush.color;
    let _ = write!(
        out,
        r##"<inkml:brush xml:id="br{index}"><inkml:brushProperty name="width" value="{:.5}" units="cm"/><inkml:brushProperty name="height" value="{:.5}" units="cm"/><inkml:brushProperty name="color" value="#{r:02X}{g:02X}{b:02X}"/>"##,
        cm(brush.width),
        cm(brush.height),
    );
    if brush.tip == InkTip::Rectangle {
        out.push_str(r#"<inkml:brushProperty name="tip" value="rectangle"/>"#);
    }
    if brush.transparency > 0 {
        let _ = write!(
            out,
            r#"<inkml:brushProperty name="transparency" value="{}"/>"#,
            brush.transparency
        );
    }
    if brush.raster_op == InkRasterOp::MaskPen {
        out.push_str(r#"<inkml:brushProperty name="rasterOp" value="maskPen"/>"#);
    }
    if brush.ignore_pressure {
        out.push_str(r#"<inkml:brushProperty name="ignorePressure" value="1"/>"#);
    }
    if brush.fit_to_curve {
        out.push_str(r#"<inkml:brushProperty name="fitToCurve" value="1"/>"#);
    }
    if let Some(effect) = brush.effect {
        let _ = write!(
            out,
            r#"<inkml:brushProperty name="inkEffects" value="{}"/>"#,
            effect.name()
        );
    }
    out.push_str("</inkml:brush>");
}
