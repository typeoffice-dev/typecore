//! One walk over an InkML file's events, each element's arm beside the
//! others.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::str;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::{attribute_value, reference_text};

use super::time::{MAX_TIME_MS, parse_time_string};
use super::trace::{Channel, Context, decode_trace, emu_per_unit, powerpoint_reads};
use super::{
    InkBrush, InkEffect, InkRasterOp, InkTip, InkTrace, MAX_BRUSH_EMU, MAX_CHANNELS,
    MAX_DEFINITIONS, MAX_INKML_BYTES, MAX_INKML_DEPTH, MAX_NAME_BYTES, MAX_TRACES, TimedTrace,
};

/// The longest prefix of `bytes`, at most [`MAX_INKML_BYTES`] long, that is
/// whole UTF-8.
fn text_of(bytes: &[u8]) -> &str {
    let clipped = &bytes[..bytes.len().min(MAX_INKML_BYTES)];
    match str::from_utf8(clipped) {
        Ok(text) => text,
        // The prefix up to the first byte that is not UTF-8, which a cut in
        // the middle of a character also ends at.
        Err(e) => str::from_utf8(&clipped[..e.valid_up_to()]).unwrap_or_default(),
    }
}

/// Inserts into a table of definitions unless it is full and the key is
/// new.
fn insert_capped<V>(table: &mut BTreeMap<String, V>, key: String, value: V) {
    if table.len() < MAX_DEFINITIONS || table.contains_key(&key) {
        table.insert(key, value);
    }
}

/// A `<inkml:trace>` the walk is inside: the byte it starts at, the context and brush it names,
/// its `timeOffset` and the text read so far.
struct OpenTrace {
    start: usize,
    context: Option<String>,
    brush: Option<String>,
    offset: Option<f64>,
    text: String,
}

/// What the read holds while it walks the file.
#[derive(Default)]
struct State {
    contexts: BTreeMap<String, Context>,
    formats: BTreeMap<String, Rc<Vec<Channel>>>,
    sources: BTreeMap<String, Context>,
    brushes: BTreeMap<String, InkBrush>,
    /// The times of `<inkml:timestamp>` elements that name an id, in milliseconds.
    timestamps: BTreeMap<String, f64>,
    /// The traces read, each with the byte its element starts at.
    traces: Vec<(usize, TimedTrace)>,
    points: usize,
}

/// The id an InkML reference names: `#ctx0` and `ctx0` alike.
fn reference(value: &str) -> &str {
    value.strip_prefix('#').unwrap_or(value)
}

fn attr(e: &BytesStart<'_>, local: &str) -> Option<String> {
    e.attributes().with_checks(false).flatten().find_map(|a| {
        (a.key.local_name().as_ref() == local)
            .then(|| attribute_value(&a).ok().map(|v| v.into_owned()))
            .flatten()
    })
}

/// The attribute `local` of `e` where it states an id, a channel's name or a unit: `None` for one
/// longer than [`MAX_NAME_BYTES`].
fn name(e: &BytesStart<'_>, local: &str) -> Option<String> {
    attr(e, local).filter(|name| name.len() <= MAX_NAME_BYTES)
}

fn number(value: Option<&str>) -> Option<f64> {
    value
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

/// The first channel unit of the InkML `bytes` that PowerPoint does not read: a deck holding
/// such ink makes PowerPoint ask to repair it, and the repair removes the ink.
pub fn unread_units(bytes: &[u8]) -> Option<String> {
    let mut reader = Reader::from_str(text_of(bytes));
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "channel" => {
                let units = attr(&e, "units");
                if !powerpoint_reads(units.as_deref()) {
                    return units;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    None
}

/// Every trace of the InkML file `bytes`, in drawing order, holding at most
/// `max_points` points between them. A file that is not InkML, or holds no
/// trace, yields none; one that passes a limit yields what was read before
/// it. Ink PowerPoint does not read ([`unread_units`]) yields none, as PowerPoint shows none of
/// it.
pub fn read_inkml(bytes: &[u8], max_points: usize) -> Vec<InkTrace> {
    walk(bytes, max_points, false)
        .into_iter()
        .map(|(_, read)| read.trace)
        .collect()
}

/// [`read_inkml`] with the time each point was drawn at, where the trace format has a `T`
/// channel. Each trace comes with the byte of `bytes` its element starts at, by which a reader
/// of a format that wraps the traces in elements of its own tells which of them holds it.
pub fn read_timed_inkml(bytes: &[u8], max_points: usize) -> Vec<(usize, TimedTrace)> {
    walk(bytes, max_points, true)
}

/// The traces of `bytes` as [`read_inkml`] states them, the times of their points read when
/// `timed`.
fn walk(bytes: &[u8], max_points: usize, timed: bool) -> Vec<(usize, TimedTrace)> {
    if unread_units(bytes).is_some() {
        return Vec::new();
    }
    let mut reader = Reader::from_str(text_of(bytes));
    let mut state = State::default();
    // The element stack of what the walk is inside, as local names.
    let mut stack: Vec<String> = Vec::new();
    // `<inkml:traceGroup>` defaults, innermost last.
    let mut groups: Vec<(Option<String>, Option<String>)> = Vec::new();
    // What is being built: a context, a format, a source, a brush, or a
    // trace's text.
    let mut context: Option<(Option<String>, Context)> = None;
    let mut format: Option<(Option<String>, Vec<Channel>)> = None;
    let mut source: Option<(Option<String>, Context)> = None;
    let mut brush: Option<(Option<String>, InkBrush)> = None;
    let mut trace: Option<OpenTrace> = None;
    // The context the body's traces use when they name none.
    let mut current = Context::default_format();
    loop {
        let before = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let Ok(event) = reader.read_event() else {
            break;
        };
        let (start, empty) = match &event {
            Event::Start(e) => (Some(e.clone()), false),
            Event::Empty(e) => (Some(e.clone()), true),
            _ => (None, false),
        };
        if let Some(e) = start {
            let local = e.local_name().as_ref().to_owned();
            match local.as_str() {
                "context" => {
                    let mut ctx = name(&e, "contextRef")
                        .and_then(|r| state.contexts.get(reference(&r)).cloned())
                        .unwrap_or_else(|| current.clone());
                    if let Some(src) = name(&e, "inkSourceRef")
                        .and_then(|r| state.sources.get(reference(&r)).cloned())
                    {
                        ctx.channels = src.channels;
                        ctx.resolution = src.resolution;
                    }
                    if let Some(channels) = name(&e, "traceFormatRef")
                        .and_then(|r| state.formats.get(reference(&r)).cloned())
                    {
                        ctx.channels = channels;
                    }
                    if let Some(b) = name(&e, "brushRef") {
                        ctx.brush = Some(reference(&b).to_owned());
                    }
                    if let Some(at) = name(&e, "timestampRef")
                        .and_then(|r| state.timestamps.get(reference(&r)).copied())
                    {
                        ctx.start = Some(at);
                    }
                    context = Some((name(&e, "id"), ctx));
                    if empty {
                        close_context(&mut context, &mut state, &stack, &mut current);
                    }
                }
                "inkSource" => {
                    source = Some((name(&e, "id"), Context::default()));
                }
                "traceFormat" => {
                    if let Some(channels) =
                        name(&e, "href").and_then(|r| state.formats.get(reference(&r)).cloned())
                    {
                        set_channels(&mut source, &mut context, channels);
                    }
                    format = (!empty).then(|| (name(&e, "id"), Vec::new()));
                }
                "channel" if stack.iter().any(|s| s == "intermittentChannels") => {}
                "channel" => {
                    if let Some((_, channels)) = format
                        .as_mut()
                        .filter(|(_, channels)| channels.len() < MAX_CHANNELS)
                    {
                        channels.push(Channel {
                            name: name(&e, "name").unwrap_or_default(),
                            units: name(&e, "units"),
                            min: number(attr(&e, "min").as_deref()),
                            max: number(attr(&e, "max").as_deref()),
                        });
                    }
                }
                "channelProperty" => {
                    let is_resolution = attr(&e, "name").as_deref() == Some("resolution");
                    let channel = name(&e, "channel");
                    let value = number(attr(&e, "value").as_deref());
                    if let (true, Some(channel), Some(value)) = (is_resolution, channel, value) {
                        let entry = (value, name(&e, "units"));
                        if let Some((_, src)) = source.as_mut() {
                            insert_resolution(Rc::make_mut(&mut src.resolution), channel, entry);
                        } else if let Some((_, ctx)) = context.as_mut() {
                            insert_resolution(Rc::make_mut(&mut ctx.resolution), channel, entry);
                        }
                    }
                }
                "brush" => {
                    let base = name(&e, "brushRef")
                        .and_then(|r| state.brushes.get(reference(&r)).cloned())
                        .unwrap_or_default();
                    brush = Some((name(&e, "id"), base));
                    if empty {
                        close_brush(&mut brush, &mut state, &mut context);
                    }
                }
                "brushProperty" => {
                    if let Some((_, b)) = brush.as_mut() {
                        brush_property(b, &e);
                    }
                }
                "timestamp" => {
                    let at = attr(&e, "timeString").and_then(|t| parse_time_string(&t));
                    if let (Some(at), Some(id)) = (at, name(&e, "id")) {
                        insert_capped(&mut state.timestamps, id, at);
                    }
                    if let (Some(at), Some((_, ctx))) = (at, context.as_mut()) {
                        ctx.start = Some(at);
                    }
                }
                "traceGroup" if !empty => {
                    groups.push((name(&e, "contextRef"), name(&e, "brushRef")));
                }
                "trace" => {
                    trace = (!empty).then(|| OpenTrace {
                        start: before,
                        context: name(&e, "contextRef"),
                        brush: name(&e, "brushRef"),
                        offset: number(attr(&e, "timeOffset").as_deref()),
                        text: String::new(),
                    });
                }
                _ => {}
            }
            if !empty {
                stack.push(local);
                if stack.len() > MAX_INKML_DEPTH {
                    break;
                }
            }
            continue;
        }
        match event {
            Event::Text(t) => {
                if let Some(open) = trace.as_mut() {
                    open.text.push_str(&t);
                }
            }
            Event::GeneralRef(r) => {
                if let Some(open) = trace.as_mut()
                    && let Ok(Some(t)) = reference_text(&r)
                {
                    open.text.push_str(&t);
                }
            }
            Event::End(e) => {
                stack.pop();
                match e.local_name().as_ref() {
                    "context" => close_context(&mut context, &mut state, &stack, &mut current),
                    "inkSource" => {
                        if let Some((id, src)) = source.take() {
                            if let Some(id) = id {
                                insert_capped(&mut state.sources, id, src.clone());
                            }
                            if let Some((_, ctx)) = context.as_mut() {
                                ctx.channels = src.channels;
                                for (channel, entry) in Rc::unwrap_or_clone(src.resolution) {
                                    insert_resolution(
                                        Rc::make_mut(&mut ctx.resolution),
                                        channel,
                                        entry,
                                    );
                                }
                            }
                        }
                    }
                    "traceFormat" => {
                        if let Some((id, channels)) = format.take() {
                            let channels = Rc::new(channels);
                            if let Some(id) = id {
                                insert_capped(&mut state.formats, id, channels.clone());
                            }
                            set_channels(&mut source, &mut context, channels);
                        }
                    }
                    "brush" => close_brush(&mut brush, &mut state, &mut context),
                    "traceGroup" => {
                        groups.pop();
                    }
                    "trace" => {
                        if let Some(OpenTrace {
                            start,
                            context: ctx_ref,
                            brush: brush_ref,
                            offset,
                            text,
                        }) = trace.take()
                        {
                            let group = groups.iter().rev();
                            let ctx_ref =
                                ctx_ref.or_else(|| group.clone().find_map(|(c, _)| c.clone()));
                            let brush_ref =
                                brush_ref.or_else(|| group.clone().find_map(|(_, b)| b.clone()));
                            let ctx = ctx_ref
                                .and_then(|r| state.contexts.get(reference(&r)).cloned())
                                .unwrap_or_else(|| current.clone());
                            let brush = brush_ref
                                .map(|r| reference(&r).to_owned())
                                .or_else(|| ctx.brush.clone())
                                .and_then(|r| state.brushes.get(&r).cloned())
                                .unwrap_or_default();
                            let budget = max_points.saturating_sub(state.points);
                            let mut times = Vec::new();
                            let points =
                                decode_trace(&text, &ctx, budget, timed.then_some(&mut times));
                            state.points += points.len();
                            // A trace states its time as an offset from its context's timestamp.
                            let at = ctx
                                .start
                                .map(|start| start + offset.unwrap_or(0.0))
                                .filter(|at| (0.0..=MAX_TIME_MS).contains(at));
                            if !points.is_empty() {
                                let trace = InkTrace { brush, points, at };
                                state.traces.push((start, TimedTrace { trace, times }));
                            }
                            if state.traces.len() >= MAX_TRACES || state.points >= max_points {
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    state.traces
}

fn set_channels(
    source: &mut Option<(Option<String>, Context)>,
    context: &mut Option<(Option<String>, Context)>,
    channels: Rc<Vec<Channel>>,
) {
    if let Some((_, src)) = source.as_mut() {
        src.channels = channels;
    } else if let Some((_, ctx)) = context.as_mut() {
        ctx.channels = channels;
    }
}

/// A context ends: it is stored under its id, and one written in the body
/// rather than in `<inkml:definitions>` becomes the current context.
fn close_context(
    context: &mut Option<(Option<String>, Context)>,
    state: &mut State,
    stack: &[String],
    current: &mut Context,
) {
    if let Some((id, ctx)) = context.take() {
        if !stack.iter().any(|s| s == "definitions") {
            *current = ctx.clone();
        }
        if let Some(id) = id {
            insert_capped(&mut state.contexts, id, ctx);
        }
    }
}

/// A brush ends: it is stored under its id, and one written inside a
/// context becomes that context's brush.
fn close_brush(
    brush: &mut Option<(Option<String>, InkBrush)>,
    state: &mut State,
    context: &mut Option<(Option<String>, Context)>,
) {
    if let Some((id, b)) = brush.take() {
        let id = id.unwrap_or_else(|| format!("\u{0}anonymous{}", state.brushes.len()));
        if let Some((_, ctx)) = context.as_mut() {
            ctx.brush = Some(id.clone());
        }
        insert_capped(&mut state.brushes, id, b);
    }
}

/// Records a channel's resolution, at most one per channel the format can
/// hold.
fn insert_resolution(
    table: &mut BTreeMap<String, (f64, Option<String>)>,
    channel: String,
    entry: (f64, Option<String>),
) {
    if table.len() < MAX_CHANNELS || table.contains_key(&channel) {
        table.insert(channel, entry);
    }
}

/// One `<inkml:brushProperty>`.
fn brush_property(brush: &mut InkBrush, e: &BytesStart<'_>) {
    let Some(name) = attr(e, "name") else {
        return;
    };
    let value = attr(e, "value").unwrap_or_default();
    let length = || {
        let v = number(Some(&value))?;
        let per = attr(e, "units")
            .as_deref()
            .and_then(emu_per_unit)
            .unwrap_or(360_000.0);
        let emu = (v * per).round();
        (emu >= 0.0 && emu.is_finite()).then_some(emu.min(MAX_BRUSH_EMU))
    };
    match name.as_str() {
        "width" => {
            if let Some(w) = length() {
                brush.width = w;
            }
        }
        "height" => {
            if let Some(h) = length() {
                brush.height = h;
            }
        }
        "color" => {
            if let Some(rgb) = hex_color(&value) {
                brush.color = rgb;
            }
        }
        "transparency" => {
            if let Some(t) = number(Some(&value)) {
                // Clamped to the byte the property is stated in.
                brush.transparency = t.round().clamp(0.0, 255.0) as u8;
            }
        }
        "tip" => {
            brush.tip = if value.eq_ignore_ascii_case("rectangle") {
                InkTip::Rectangle
            } else {
                InkTip::Ellipse
            };
        }
        "rasterOp" => {
            brush.raster_op = if value.eq_ignore_ascii_case("maskPen") {
                InkRasterOp::MaskPen
            } else {
                InkRasterOp::CopyPen
            };
        }
        "ignorePressure" => {
            brush.ignore_pressure = matches!(value.trim(), "true" | "1");
        }
        "fitToCurve" => {
            brush.fit_to_curve = matches!(value.trim(), "true" | "1");
        }
        "inkEffects" => brush.effect = InkEffect::of(&value),
        _ => {}
    }
}

fn hex_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| {
        hex.get(i..i + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
    };
    Some([byte(0)?, byte(2)?, byte(4)?])
}
