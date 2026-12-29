//! Ink: the strokes of an InkML file (W3C InkML) a content part relates to.
//!
//! The deck keeps an InkML file as the bytes it read (`RelKind::Ink` or `InkXml`, the
//! file in `Deck::assets`); [`read_inkml`] reads the strokes from those bytes
//! for whatever draws or measures them. What is read: the contexts, trace
//! formats, channel resolutions and brushes of `<inkml:definitions>` and of
//! the body, `<inkml:traceGroup>` defaults, and each `<inkml:trace>`'s points
//! in the three value forms the trace grammar has (explicit `!`, first
//! difference `'`, second difference `"`). The `X` and `Y` channels become
//! EMU through their resolution and units; the `F` channel becomes a
//! fraction of its range (SlideGlance 1's `inkml.rs` and model `ink.rs`).
//! [`read_timed_inkml`] reads the `T` channel too, the time each point was
//! drawn at, for what draws a stroke along it.
//!
//! [`write_inkml`] writes strokes back as an InkML file in the form PowerPoint keeps a slide
//! show's ink in, with the time each was drawn at when it has one ([`InkTrace::at`]);
//! [`write_timed_inkml`] adds the time of each point.
//!
//! An InkML file is untrusted input: the text read from one file, the
//! traces, the channels a format holds, the definitions kept by id, the
//! element nesting followed and the points read are each bounded, every
//! value is checked to be finite, and anything malformed ends the trace or
//! the file rather than the read. Nothing is kept between calls.

mod read;
mod time;
mod trace;
mod write;

pub use read::{read_inkml, read_timed_inkml, unread_units};
pub use time::{format_time_string, parse_time_string};
pub use write::{EMU_PER_INK_UNIT, write_inkml, write_timed_inkml};

/// The most InkML text one file contributes; the rest is not read. A page
/// of handwriting is under a megabyte of text.
pub const MAX_INKML_BYTES: usize = 32 * 1024 * 1024;

/// The deepest element nesting the read follows; what lies deeper is not
/// read. InkML nests five or six levels (`ink`, `definitions`, `context`,
/// `inkSource`, `traceFormat`, `channel`), so this leaves room for trace
/// groups inside trace groups while a document that nests for its own sake
/// costs a stack of this depth and no more.
pub const MAX_INKML_DEPTH: usize = 64;

/// The most traces one file contributes. A stroke is one trace and a page
/// of handwriting is a few hundred of them.
pub const MAX_TRACES: usize = 50_000;

/// The most channels one trace format holds. InkML names a dozen (`X`, `Y`,
/// `F`, `T`, tilt, twist, ...); every trace is decoded with a table of this
/// size, so the number a file states must not set it.
pub const MAX_CHANNELS: usize = 32;

/// The most contexts, trace formats, ink sources and brushes the read keeps
/// by id. Every trace names one of each by copy, so an unbounded table is a
/// cost per trace as well as a size.
pub const MAX_DEFINITIONS: usize = 4_096;

/// The longest id, channel name or unit the read keeps; a longer one is as if it were not
/// stated. The definitions hold them, and one definition may be built from another.
pub const MAX_NAME_BYTES: usize = 128;

/// The largest brush dimension kept, in EMU: the width of the widest slide
/// PowerPoint makes (56 in). A pen wider than any slide draws the same
/// covered page.
pub const MAX_BRUSH_EMU: f64 = 51_206_400.0;

/// One `<inkml:trace>`: a stroke and the brush it is drawn with.
#[derive(Clone, Debug, PartialEq)]
pub struct InkTrace {
    /// The brush the trace names, or the file's default brush.
    pub brush: InkBrush,
    /// The sampled points, in the InkML file's own space converted to EMU.
    /// Where that space sits in the content part's frame is the renderer's
    /// rule: the file's strokes are mapped as a whole into the frame.
    pub points: Vec<InkPoint>,
    /// When the stroke was drawn, in milliseconds since the Unix epoch (UTC): the context's
    /// `<inkml:timestamp>` plus the trace's `timeOffset`. `None` where the file states no time.
    /// Replaying the ink draws the strokes in this order.
    pub at: Option<f64>,
}

/// One sample of a trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkPoint {
    /// The `X` channel, in EMU.
    pub x: f64,
    /// The `Y` channel, in EMU.
    pub y: f64,
    /// The `F` (force) channel as a fraction of its declared range, `0.0` to
    /// `1.0`; `None` where the trace format carries no `F` with a range.
    pub pressure: Option<f64>,
}

/// A trace and the time each of its points was drawn at.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedTrace {
    pub trace: InkTrace,
    /// The milliseconds from the trace's first point each point was drawn at (the `T` channel),
    /// as many as the points and none before the one before it. Empty where the trace states no
    /// time for its points.
    pub times: Vec<u32>,
}

/// `<inkml:brush>`: how a trace is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct InkBrush {
    /// `color`: `#RRGGBB`, as three bytes.
    pub color: [u8; 3],
    /// `width`: the tip's width, in EMU.
    pub width: f64,
    /// `height`: the tip's height, in EMU.
    pub height: f64,
    pub tip: InkTip,
    /// `transparency`: 0 (opaque) to 255 (clear).
    pub transparency: u8,
    pub raster_op: InkRasterOp,
    /// `ignorePressure`: the `F` channel does not change the width.
    pub ignore_pressure: bool,
    /// `fitToCurve`: the stroke is drawn along a curve fitted to its points, not the polyline
    /// through them.
    pub fit_to_curve: bool,
    /// `inkEffects` (MS-ODRAWXML `ST_InkEffectsType`): the texture the stroke is drawn with.
    pub effect: Option<InkEffect>,
}

impl Default for InkBrush {
    /// The InkML default brush: black, a round tip one millimetre wide (W3C
    /// InkML leaves the size to the application; PowerPoint's own pen is 1
    /// mm).
    fn default() -> Self {
        Self {
            color: [0, 0, 0],
            width: 36_000.0,
            height: 36_000.0,
            tip: InkTip::Ellipse,
            transparency: 0,
            raster_op: InkRasterOp::CopyPen,
            ignore_pressure: false,
            fit_to_curve: false,
            effect: None,
        }
    }
}

/// The `tip` brush property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InkTip {
    /// `ellipse`, the default.
    #[default]
    Ellipse,
    /// `rectangle`.
    Rectangle,
}

/// The `inkEffects` brush property's textures (MS-ODRAWXML `ST_InkEffectsType`, `none` being no
/// effect).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InkEffect {
    Pencil,
    Rainbow,
    Galaxy,
    Gold,
    Silver,
    Lava,
    Ocean,
    RoseGold,
    Bronze,
}

impl InkEffect {
    pub const ALL: [InkEffect; 9] = [
        InkEffect::Pencil,
        InkEffect::Rainbow,
        InkEffect::Galaxy,
        InkEffect::Gold,
        InkEffect::Silver,
        InkEffect::Lava,
        InkEffect::Ocean,
        InkEffect::RoseGold,
        InkEffect::Bronze,
    ];

    /// The value the `inkEffects` property writes.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            InkEffect::Pencil => "pencil",
            InkEffect::Rainbow => "rainbow",
            InkEffect::Galaxy => "galaxy",
            InkEffect::Gold => "gold",
            InkEffect::Silver => "silver",
            InkEffect::Lava => "lava",
            InkEffect::Ocean => "ocean",
            InkEffect::RoseGold => "rosegold",
            InkEffect::Bronze => "bronze",
        }
    }

    /// The effect an `inkEffects` value names; `None` for `none` and a value of no effect.
    #[must_use]
    pub fn of(value: &str) -> Option<InkEffect> {
        InkEffect::ALL
            .into_iter()
            .find(|e| e.name().eq_ignore_ascii_case(value.trim()))
    }
}

/// The `rasterOp` brush property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InkRasterOp {
    /// `copyPen`, the default: the stroke paints over what is beneath.
    #[default]
    CopyPen,
    /// `maskPen`: a highlighter.
    MaskPen,
}

#[cfg(test)]
mod tests;
