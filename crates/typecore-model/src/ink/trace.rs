//! A trace's text decoded under its context: channels, resolutions, and
//! the trace grammar's three value forms.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::{InkPoint, MAX_CHANNELS};

/// EMU in one unit of InkML length, by the unit's name.
pub(super) fn emu_per_unit(units: &str) -> Option<f64> {
    match units {
        "m" => Some(36_000_000.0),
        "cm" => Some(360_000.0),
        "mm" => Some(36_000.0),
        "in" => Some(914_400.0),
        "pt" => Some(12_700.0),
        "pc" => Some(152_400.0),
        "himetric" => Some(360.0),
        _ => None,
    }
}

/// The length units PowerPoint 16.114 reads in an InkML channel: a channel stating any other
/// length unit makes it ask to repair the deck, and the repair removes the ink (measured on
/// `units` of `m`, `mm`, `pt`, `pc` and `himetric` against `cm` and `in`; `dev`, not a length,
/// is read).
pub(super) const POWERPOINT_LENGTHS: [&str; 2] = ["cm", "in"];

/// Whether PowerPoint reads a channel stating `units`: no unit, a unit that is not a length, or
/// one of [`POWERPOINT_LENGTHS`].
pub(super) fn powerpoint_reads(units: Option<&str>) -> bool {
    units.is_none_or(|u| emu_per_unit(u).is_none() || POWERPOINT_LENGTHS.contains(&u))
}

/// One channel of a trace format.
#[derive(Clone, Debug)]
pub(super) struct Channel {
    pub name: String,
    pub units: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// A trace format and the resolutions stated for its channels. The contexts built from one
/// another, and every trace drawn under one, share the lists.
#[derive(Clone, Debug, Default)]
pub(super) struct Context {
    pub channels: Rc<Vec<Channel>>,
    /// Channel name to `(value, units)` of its `resolution` property.
    pub resolution: Rc<BTreeMap<String, (f64, Option<String>)>>,
    pub brush: Option<String>,
    /// The context's timestamp, in milliseconds since the Unix epoch.
    pub start: Option<f64>,
}

impl Context {
    /// The default trace format of InkML §4.1: `X` and `Y`, with no units.
    pub(super) fn default_format() -> Self {
        Self {
            channels: Rc::new(
                ["X", "Y"]
                    .into_iter()
                    .map(|name| Channel {
                        name: name.to_owned(),
                        units: None,
                        min: None,
                        max: None,
                    })
                    .collect(),
            ),
            ..Self::default()
        }
    }

    /// EMU per value of a length channel. A channel stating a resolution
    /// (`1000` per `1/cm`) is that many values per unit; one stating none is
    /// one value per unit; one stating no unit at all is read in himetric,
    /// the unit Windows ink records in.
    fn emu_per_value(&self, index: usize) -> f64 {
        let Some(channel) = self.channels.get(index) else {
            return 360.0;
        };
        let unit = channel
            .units
            .as_deref()
            .and_then(emu_per_unit)
            .unwrap_or(360.0);
        match self.resolution.get(&channel.name) {
            Some((per, units)) if *per > 0.0 && per.is_finite() => {
                // `units="1/cm"` names the length the resolution counts in.
                let counted = units
                    .as_deref()
                    .and_then(|u| u.strip_prefix("1/"))
                    .and_then(emu_per_unit)
                    .unwrap_or(unit);
                counted / per
            }
            _ => unit,
        }
    }

    /// Milliseconds per value of a time channel: a channel in `s` counts seconds, any other
    /// milliseconds (PowerPoint 16.114 writes the `T` of a recorded stroke in `dev`, one value a
    /// millisecond); a resolution is that many values per unit.
    fn ms_per_value(&self, index: usize) -> f64 {
        let Some(channel) = self.channels.get(index) else {
            return 1.0;
        };
        let unit = match channel.units.as_deref() {
            Some("s") => 1000.0,
            _ => 1.0,
        };
        match self.resolution.get(&channel.name) {
            Some((per, _)) if *per > 0.0 && per.is_finite() => unit / per,
            _ => unit,
        }
    }
}

/// The times of a trace's points as they are decoded: the milliseconds from the first point's
/// time, none before the one before it.
struct PointClock<'t> {
    /// The channel the times are read from.
    channel: usize,
    /// Milliseconds per value of the channel.
    scale: f64,
    first: Option<f64>,
    times: &'t mut Vec<u32>,
}

impl PointClock<'_> {
    /// The time of the point whose channels hold `values`.
    fn point(&mut self, values: &[f64]) {
        let Some(at) = values.get(self.channel).map(|v| v * self.scale) else {
            return;
        };
        let first = *self.first.get_or_insert(at);
        let last = self.times.last().copied().unwrap_or(0);
        // Whole milliseconds, held within `u32` by the clamp.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ms = (at - first).round().clamp(0.0, f64::from(u32::MAX)) as u32;
        self.times.push(ms.max(last));
    }
}

/// The value mode of one channel in the trace grammar.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Explicit,
    First,
    Second,
}

/// The first `limit` tokens of a point: each its qualifier, if any, and its
/// value. `None` is a `?` or `*`: a value the trace does not give. The
/// channels are the only tokens a point can use, so reading more of a long
/// point is work for nothing.
fn tokens(point: &str, limit: usize) -> Vec<(Option<Mode>, Option<f64>)> {
    let bytes = point.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() && out.len() < limit {
        let mode = match bytes[i] {
            b'!' => Some(Mode::Explicit),
            b'\'' => Some(Mode::First),
            b'"' => Some(Mode::Second),
            _ => None,
        };
        if mode.is_some() {
            i += 1;
            while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
        }
        let Some(&c) = bytes.get(i) else {
            break;
        };
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'?' || c == b'*' {
            out.push((mode, None));
            i += 1;
            continue;
        }
        if c == b'T' || c == b'F' {
            out.push((mode, Some(if c == b'T' { 1.0 } else { 0.0 })));
            i += 1;
            continue;
        }
        let begin = i;
        if c == b'-' || c == b'+' {
            i += 1;
        }
        if bytes.get(i) == Some(&b'#') {
            i += 1;
            let digits = i;
            while bytes.get(i).is_some_and(u8::is_ascii_hexdigit) {
                i += 1;
            }
            let negative = bytes.get(begin) == Some(&b'-');
            let value = point
                .get(digits..i)
                .and_then(|h| i64::from_str_radix(h, 16).ok())
                .map(|v| {
                    let v = v as f64;
                    if negative { -v } else { v }
                });
            out.push((mode, value));
            continue;
        }
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
        {
            i += 1;
        }
        if i == begin || (i == begin + 1 && (c == b'-' || c == b'+')) {
            // Not a number: skip the character so the walk moves on.
            i = begin + 1;
            continue;
        }
        out.push((
            mode,
            point.get(begin..i).and_then(|s| s.parse::<f64>().ok()),
        ));
    }
    out
}

/// The points of one trace's text under `ctx`, at most `budget` of them, and into `times`, where
/// it is given and the format has a `T` channel, the time of each.
pub(super) fn decode_trace(
    text: &str,
    ctx: &Context,
    budget: usize,
    times: Option<&mut Vec<u32>>,
) -> Vec<InkPoint> {
    let index = |name: &str| ctx.channels.iter().position(|c| c.name == name);
    let (Some(xi), Some(yi)) = (index("X"), index("Y")) else {
        return Vec::new();
    };
    let fi = index("F");
    let count = ctx.channels.len().min(MAX_CHANNELS);
    let x_scale = ctx.emu_per_value(xi);
    let y_scale = ctx.emu_per_value(yi);
    let force = fi.and_then(|i| ctx.channels.get(i)).and_then(|c| {
        let min = c.min.unwrap_or(0.0);
        let max = c.max?;
        (max > min).then_some((min, max))
    });
    let mut clock = index("T")
        .filter(|channel| *channel < count)
        .zip(times)
        .map(|(channel, times)| PointClock {
            channel,
            scale: ctx.ms_per_value(channel),
            first: None,
            times,
        });

    let mut modes = vec![Mode::Explicit; count];
    let mut values = vec![0.0f64; count];
    let mut velocity = vec![0.0f64; count];
    let mut out = Vec::new();
    for (n, point) in text.split(',').enumerate() {
        if out.len() >= budget {
            break;
        }
        let toks = tokens(point, count);
        if toks.is_empty() {
            continue;
        }
        for (channel, (qualifier, value)) in toks.into_iter().take(count).enumerate() {
            if let Some(q) = qualifier {
                modes[channel] = q;
            }
            let Some(v) = value else {
                // An unknown value repeats the channel's last.
                continue;
            };
            let previous = values[channel];
            let next = match modes[channel] {
                Mode::Explicit => v,
                Mode::First => previous + v,
                Mode::Second => previous + velocity[channel] + v,
            };
            if !next.is_finite() {
                return out;
            }
            velocity[channel] = if n == 0 { 0.0 } else { next - previous };
            values[channel] = next;
        }
        let (Some(&vx), Some(&vy)) = (values.get(xi), values.get(yi)) else {
            return out;
        };
        let (x, y) = (vx * x_scale, vy * y_scale);
        if !x.is_finite() || !y.is_finite() {
            return out;
        }
        let pressure = match (fi.and_then(|i| values.get(i)), force) {
            (Some(&f), Some((min, max))) => Some(((f - min) / (max - min)).clamp(0.0, 1.0)),
            _ => None,
        };
        out.push(InkPoint { x, y, pressure });
        if let Some(clock) = &mut clock {
            clock.point(&values);
        }
    }
    out
}
