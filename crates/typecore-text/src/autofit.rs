//! Autofit: shrink text on overflow (`a:normAutofit`) and resize shape to fit text
//! (`a:spAutoFit`), as PowerPoint refits a text frame after its text or its frame changes.
//!
//! One implementation serves every text frame the build fits, a layout leaf and a free
//! shape alike, and the editor's composing overlay calls the same functions, so the frame
//! a typed letter is drawn in is the frame the build writes.
//!
//! **Shrink text on overflow** ([`fit_text`]) is PowerPoint's hill climb: from the settings the file states, while
//! the text overflows it takes a step toward smaller settings until the text fits or a
//! step changes nothing; while the text fits it takes a step toward larger settings until
//! one overflows, and then one step back. A step ([`step`]) alternates a
//! line spacing reduction of 10 % (to at most 20 %) with a font scale step of 7.5 % (to at
//! least 25 %). The text overflows when it is taller than the frame across its lines less
//! the insets, laid out at the whole-point sizes the scale draws.
//!
//! **Resize shape to fit text** ([`fit_shape`]) leaves a frame alone while its extent across the lines holds the text
//! and its insets and is at most 5 % over that; a frame that does not wrap is held to its
//! longest line the same way. A frame out of that band is given the extent ten bisection
//! steps between the need and eleven times it reach for the geometry's text rectangle, so
//! a rectangle comes out at the need times `1 + 5/512`. It grows about its centre when it
//! is rotated, and otherwise from the side its anchor and alignment hold.
//!
//! The step sizes, the 25 % floor and the 10 % line steps are measured
//! (`testing/powerpoint-probes/autofit`, `readings.tsv`).
//!
//! **Cost of one edit:** refitting one frame lays out that frame's text at most once per
//! step it tries (at most the 14 settings between the stated ones and the floor, or 11
//! extents for a shape), through the context's block cache; nothing outside the frame is
//! read.

use std::collections::BTreeMap;

use typecore_font::text_model::{ParagraphAlignment, TextBody, TextVerticalType, WrapMode};
use typecore_model::geometry::Definition;

use crate::body::{FRAME_ROUNDING_PX, MeasureConstraint, MeasureContext, TextRequest};
use crate::drawn::snap_scaled_paragraphs;
use crate::text_block::{BlockAnchor, PlacedLine};

/// EMU in a pixel at 96 pixels to the inch.
pub(crate) const EMU_PER_PX: f64 = 9525.0;

/// `fontScale` and `lnSpcReduction` at full size: 100 % and none, in thousandths of a
/// percent as the file states them.
pub const FULL_SCALE: i32 = 100_000;

/// The steps and limits a shrink takes, in thousandths of a percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutofitRanges {
    /// How much one step takes off the font scale.
    pub font_step: i32,
    /// The least font scale.
    pub font_min: i32,
    /// How much one step adds to the line spacing reduction.
    pub line_step: i32,
    /// The largest line spacing reduction.
    pub line_max: i32,
}

/// The ranges PowerPoint 16.114 shrinks by: font steps of 7.5 % to 25 %, line spacing
/// steps of 10 % to 20 % (`readings.tsv`: 92.5, 85, 77.5, ... 25 with 10 and 20).
pub const POWERPOINT_RANGES: AutofitRanges = AutofitRanges {
    font_step: 7_500,
    font_min: 25_000,
    line_step: 10_000,
    line_max: 20_000,
};

/// The schema's least `fontScale` (`ST_TextFontScalePercentOrPercentString`), 1 %.
const SCHEMA_FONT_MIN: i32 = 1_000;

/// What a shrinking frame states: `fontScale` and `lnSpcReduction`, in thousandths of a
/// percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalFit {
    pub font_scale: i32,
    pub ln_spc_reduction: i32,
}

impl NormalFit {
    /// Full size: no attribute written.
    pub const FULL: Self = Self {
        font_scale: FULL_SCALE,
        ln_spc_reduction: 0,
    };

    /// The settings a request carries, its factors put in thousandths of a percent.
    #[must_use]
    pub fn of_request(request: &TextRequest) -> Self {
        let thousandths = |f: f64| (f * f64::from(FULL_SCALE)).round() as i32;
        Self {
            font_scale: thousandths(request.font_scale),
            ln_spc_reduction: thousandths(request.ln_spc_reduction),
        }
    }

    /// The font scale as a factor.
    #[must_use]
    pub fn scale(self) -> f64 {
        f64::from(self.font_scale) / f64::from(FULL_SCALE)
    }

    /// The line spacing reduction as a fraction.
    #[must_use]
    pub fn reduction(self) -> f64 {
        f64::from(self.ln_spc_reduction) / f64::from(FULL_SCALE)
    }
}

/// `a / b` in whole steps, rounded toward zero; 0 for a step that is not positive.
fn whole_steps(a: i32, b: i32) -> i32 {
    if b > 0 { a / b } else { 0 }
}

/// One step of a shrinking frame's settings, toward smaller ones when `shrink`, toward
/// larger ones otherwise.
///
/// Shrinking takes a line spacing step while the reduction has taken no more steps than
/// the font scale; otherwise it takes a font step, giving back a line step first while the
/// font has taken fewer steps than the line spacing can. Growing undoes those steps in the
/// reverse order. A frame at a limit is left as it is.
#[must_use]
pub fn step(ranges: AutofitRanges, shrink: bool, fit: NormalFit) -> NormalFit {
    let AutofitRanges {
        font_step,
        font_min,
        line_step,
        line_max,
    } = ranges;
    let (mut font, mut line) = (fit.font_scale, fit.ln_spc_reduction);
    let line_steps_max = whole_steps(line_max, line_step);
    let line_steps = whole_steps(line, line_step);
    let font_steps = if font <= FULL_SCALE - SCHEMA_FONT_MIN {
        whole_steps(FULL_SCALE - font, font_step)
    } else {
        0
    };
    if shrink {
        if line < line_max && line_steps <= font_steps {
            line = (line + line_step).min(line_max);
        } else if font > font_min {
            if line_steps >= 1 && line_steps_max > font_steps {
                line = (line - line_step).max(0);
            }
            font = (font - font_step).max(SCHEMA_FONT_MIN).max(font_min);
        }
    } else if font < FULL_SCALE && line_steps < font_steps {
        if line < line_max && font_steps <= line_steps_max {
            line = (line + line_step).min(line_max);
        }
        font = (font + font_step).min(FULL_SCALE);
    } else if line >= 1 && line_steps >= font_steps {
        line = (line - line_step).max(0);
    }
    NormalFit {
        font_scale: font,
        ln_spc_reduction: line,
    }
}

/// A text frame to fit: its body as a request (the insets `a:bodyPr` states), how its
/// lines run, and the geometry whose text rectangle insets its words further.
#[derive(Clone, Debug)]
pub struct FitFrame {
    pub request: TextRequest,
    pub vert: TextVerticalType,
    pub wrap: WrapMode,
    /// A `WordArt` warp (`a:prstTxWarp`): such a frame is never resized to its text.
    pub warped: bool,
    pub geometry: Option<(Definition, BTreeMap<String, f64>)>,
}

impl FitFrame {
    /// The frame of `body` in a shape of `geometry`.
    #[must_use]
    pub fn of_body(body: &TextBody, geometry: Option<(Definition, BTreeMap<String, f64>)>) -> Self {
        let bp = &body.body_properties;
        Self {
            request: TextRequest::of_body(body),
            vert: bp.vert,
            wrap: bp.wrap,
            warped: bp.prst_tx_warp.is_some(),
            geometry,
        }
    }

    /// The geometry's text rectangle at `w` by `h` EMU, as its width and height.
    fn text_rect(&self, w: f64, h: f64) -> (f64, f64) {
        match &self.geometry {
            Some((def, adjust)) => {
                let r = def.text_rect(w, h, adjust);
                (r.right - r.left, r.bottom - r.top)
            }
            None => (w, h),
        }
    }

    /// The request with the geometry's text rectangle added to its insets, the rectangle
    /// taken at the box's size: the size given, or the size the words take where an axis
    /// is open.
    pub fn request_at(
        &self,
        ctx: &mut MeasureContext<'_>,
        width: Option<f64>,
        height: Option<f64>,
    ) -> TextRequest {
        let Some((def, adjust)) = &self.geometry else {
            return self.request.clone();
        };
        let (w, h) = match (width, height) {
            (Some(w), Some(h)) => (w, h),
            _ => {
                let natural = measure_box(ctx, &self.request, width, height);
                (
                    width.unwrap_or(natural.width),
                    height.unwrap_or(natural.height),
                )
            }
        };
        let (l, t, r, b) = def.text_rect(w, h, adjust).insets(w, h);
        let mut request = self.request.clone();
        request.insets.left += l.max(0.0) / EMU_PER_PX;
        request.insets.top += t.max(0.0) / EMU_PER_PX;
        request.insets.right += r.max(0.0) / EMU_PER_PX;
        request.insets.bottom += b.max(0.0) / EMU_PER_PX;
        request
    }
}

/// A text box's measured size in EMU, insets included, and its line count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxSize {
    pub width: f64,
    pub height: f64,
    pub lines: usize,
}

/// Measures `request` in a box `width` by `height` EMU (an open axis being a probe):
/// the words are fitted to the box less the request's insets, and the size answered is
/// the words' with the insets around them.
pub fn measure_box(
    ctx: &mut MeasureContext<'_>,
    request: &TextRequest,
    width: Option<f64>,
    height: Option<f64>,
) -> BoxSize {
    measure_lines(ctx, request, width, height).0
}

/// [`measure_box`] with the lines the words were set in, their baselines in px from the
/// top of the box less its insets.
pub fn measure_lines(
    ctx: &mut MeasureContext<'_>,
    request: &TextRequest,
    width: Option<f64>,
    height: Option<f64>,
) -> (BoxSize, Vec<PlacedLine>) {
    let ins = request.insets;
    let m = ctx.measure_text(
        request,
        MeasureConstraint {
            width: width.map(|w| (w / EMU_PER_PX - ins.left - ins.right).max(0.0)),
            height: height.map(|h| (h / EMU_PER_PX - ins.top - ins.bottom).max(0.0)),
        },
    );
    let size = BoxSize {
        width: (m.width + ins.left + ins.right) * EMU_PER_PX,
        height: (m.height + ins.top + ins.bottom) * EMU_PER_PX,
        lines: m.lines.len(),
    };
    (size, m.lines)
}

/// `request` at the settings `fit` states, its runs sized on the whole points the scale
/// draws them at.
#[must_use]
pub fn request_with(request: &TextRequest, fit: NormalFit) -> TextRequest {
    let mut out = request.clone();
    out.font_scale = fit.scale();
    out.ln_spc_reduction = fit.reduction();
    snap_scaled_paragraphs(&mut out.paragraphs, out.font_scale);
    out
}

/// Whether `frame`'s words at `fit` are taller than a frame `w` by `h` EMU holds across
/// its lines, less the insets.
fn overflows(
    ctx: &mut MeasureContext<'_>,
    frame: &FitFrame,
    w: f64,
    h: f64,
    fit: NormalFit,
) -> bool {
    let request = request_with(&frame.request_at(ctx, Some(w), Some(h)), fit);
    if request.flow.runs_down() {
        measure_box(ctx, &request, None, Some(h)).width > w
    } else {
        measure_box(ctx, &request, Some(w), None).height > h
    }
}

/// The settings a shrinking frame `w` by `h` EMU takes, climbing from `stated` (what
/// the file states) as PowerPoint does after a change. A frame with no words keeps what
/// it states.
pub fn fit_text(
    ctx: &mut MeasureContext<'_>,
    frame: &FitFrame,
    (w, h): (f64, f64),
    stated: NormalFit,
) -> NormalFit {
    let ranges = POWERPOINT_RANGES;
    if frame.request.paragraphs.iter().all(|p| p.runs.is_empty()) {
        return stated;
    }
    // A reduction off the line steps is one PowerPoint never writes; PowerPoint 16.114
    // keeps it when the text overflows at it or the font is at full size, and climbs from
    // it otherwise (`readings-lattice.tsv`: (100, 15) and an overflowing (90, 15) kept, a
    // fitting (90, 15) taken to (97.5, 0)). Measured only.
    if stated.ln_spc_reduction % ranges.line_step != 0
        && (stated.font_scale >= FULL_SCALE || overflows(ctx, frame, w, h, stated))
    {
        return stated;
    }
    let mut fit = NormalFit {
        font_scale: stated.font_scale.max(ranges.font_min).min(FULL_SCALE),
        ln_spc_reduction: stated.ln_spc_reduction.clamp(0, ranges.line_max),
    };
    if overflows(ctx, frame, w, h, fit) {
        loop {
            let next = step(ranges, true, fit);
            if next == fit {
                return fit;
            }
            fit = next;
            if !overflows(ctx, frame, w, h, fit) {
                return fit;
            }
        }
    }
    loop {
        let next = step(ranges, false, fit);
        if next == fit || overflows(ctx, frame, w, h, next) {
            return fit;
        }
        fit = next;
    }
}

/// A shape's frame in EMU and whether it is rotated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeFrame {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
    pub rotated: bool,
}

/// How far an extent that took `delta` EMU moves its start: none, half (rounded toward
/// zero) or all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shift {
    None,
    Half,
    Whole,
}

impl Shift {
    fn of(self, delta: i64) -> i64 {
        match self {
            Shift::None => 0,
            Shift::Half => delta / 2,
            Shift::Whole => delta,
        }
    }
}

/// The ratio past the need up to which a frame resizing to its text is left as it is.
const RESIZE_SLACK: f64 = 1.05;
/// The bisection PowerPoint sizes a frame by: ten steps between the need and eleven
/// times it, from six times it.
const BISECTION_STEPS: usize = 10;
const BISECTION_TOP: f64 = 11.0;

/// The frame a shape that resizes to its text takes, from `frame` as it stands; `frame`
/// itself when it already holds its words within the slack, or when it is a `WordArt`
/// warp.
///
/// Horizontal text that wraps changes only its height; text that does not wrap changes
/// both extents; vertical text changes its width (across its columns) and, when it does
/// not wrap, its height. The start moves per anchor across the lines (top: none, middle:
/// half, bottom: all, mirrored for columns standing from the right edge) and per the first
/// paragraph's alignment along them (mirrored for `vert270`, whose lines run up); a rotated
/// frame grows about its centre (`readings.tsv`, `readings-verts.tsv`, `sp` rows).
pub fn fit_shape(ctx: &mut MeasureContext<'_>, frame: &FitFrame, shape: ShapeFrame) -> ShapeFrame {
    if frame.warped {
        return shape;
    }
    let (cx, cy) = (shape.cx as f64, shape.cy as f64);
    let request = frame.request_at(ctx, Some(cx), Some(cy));
    let laid = &request.insets;
    let body = frame.request.insets;
    let turned = request.flow.runs_down();
    let wraps = frame.wrap == WrapMode::Square;
    // The words' extents in EMU with the body's own insets around them: across the lines
    // as laid out in the frame, along them at the frame's column or, without wrapping,
    // the longest line.
    let m = if turned {
        measure_box(ctx, &request, None, Some(cy))
    } else {
        measure_box(ctx, &request, Some(cx), None)
    };
    let px = |v: f64| v * EMU_PER_PX;
    // A natural length carries the frame rounding over the narrowest column holding the
    // line; PowerPoint's need is the line itself, rounded up to a whole EMU
    // (`readings-nowrap.tsv`: one 18 pt "A", 10.375 pt or 131,762.5 EMU, needs 131,763).
    let whole_line = |length: f64, insets: f64| {
        (length - px(insets) - px(FRAME_ROUNDING_PX)).ceil() + px(insets)
    };
    let natural = if wraps {
        m
    } else {
        let mut n = measure_box(ctx, &request, None, None);
        if turned {
            n.height = whole_line(n.height, laid.top + laid.bottom);
        } else {
            n.width = whole_line(n.width, laid.left + laid.right);
        }
        n
    };
    let (need_w, need_h) = if turned {
        (
            m.width - px(laid.left + laid.right) + px(body.left + body.right),
            natural.height - px(laid.top + laid.bottom) + px(body.top + body.bottom),
        )
    } else {
        (
            natural.width - px(laid.left + laid.right) + px(body.left + body.right),
            m.height - px(laid.top + laid.bottom) + px(body.top + body.bottom),
        )
    };
    let (fit_w, fit_h) = match (turned, wraps) {
        (false, true) => (false, true),
        (true, true) => (true, false),
        (_, false) => (true, true),
    };
    let out_of_band = |have: f64, need: f64| have < need || have > need * RESIZE_SLACK;
    let resize = (fit_w && out_of_band(cx, need_w)) || (fit_h && out_of_band(cy, need_h));
    if !resize {
        return shape;
    }
    // Bisection on each extent that changes: the last extent whose text rectangle held
    // the need is the one written.
    let need = [need_w, need_h];
    let fits = [fit_w, fit_h];
    let mut lo = need;
    let mut hi = need.map(|n| n * BISECTION_TOP);
    let mut cur = [
        if fit_w { need_w * 6.0 } else { cx },
        if fit_h { need_h * 6.0 } else { cy },
    ];
    for _ in 0..BISECTION_STEPS {
        let (iw, ih) = frame.text_rect(cur[0].round(), cur[1].round());
        let inscribed = [iw, ih];
        for axis in 0..2 {
            if !fits[axis] {
                continue;
            }
            if need[axis] <= inscribed[axis] {
                hi[axis] = cur[axis];
                cur[axis] = (cur[axis] + lo[axis]) * 0.5;
            } else {
                lo[axis] = cur[axis];
                cur[axis] = (cur[axis] + hi[axis]) * 0.5;
            }
        }
    }
    let new_w = if fit_w { hi[0] } else { cx };
    let new_h = if fit_h { hi[1] } else { cy };
    let dw = (new_w - cx).round() as i64;
    let dh = (new_h - cy).round() as i64;
    let (shift_x, shift_y) = if shape.rotated {
        (Shift::Half, Shift::Half)
    } else {
        shifts(frame)
    };
    ShapeFrame {
        x: shape.x - shift_x.of(dw),
        y: shape.y - shift_y.of(dh),
        cx: new_w.round() as i64,
        cy: new_h.round() as i64,
        rotated: shape.rotated,
    }
}

/// How an unrotated frame's start moves on each axis as its extents change.
fn shifts(frame: &FitFrame) -> (Shift, Shift) {
    let across = match frame.request.anchor {
        BlockAnchor::Top => Shift::None,
        BlockAnchor::Centre => Shift::Half,
        BlockAnchor::Bottom => Shift::Whole,
    };
    let along = match frame
        .request
        .paragraphs
        .first()
        .and_then(|p| p.properties.alignment)
    {
        Some(ParagraphAlignment::Ctr) => Shift::Half,
        Some(ParagraphAlignment::R) => Shift::Whole,
        Some(
            ParagraphAlignment::L
            | ParagraphAlignment::Just
            | ParagraphAlignment::JustLow
            | ParagraphAlignment::Dist
            | ParagraphAlignment::ThaiDist,
        )
        | None => Shift::None,
    };
    let mirror = |s: Shift| match s {
        Shift::None => Shift::Whole,
        Shift::Half => Shift::Half,
        Shift::Whole => Shift::None,
    };
    match frame.vert {
        TextVerticalType::Horz => (along, across),
        // Columns that stand from the right edge: the top anchor holds the right side.
        TextVerticalType::Vert | TextVerticalType::EaVert | TextVerticalType::WordArtVertRtl => {
            (mirror(across), along)
        }
        // Columns that stand from the left edge: the top anchor holds the left side.
        TextVerticalType::MongolianVert | TextVerticalType::WordArtVert => (across, along),
        // Turned the other way: the left side holds, and a line runs up.
        TextVerticalType::Vert270 => (across, mirror(along)),
    }
}

#[cfg(test)]
mod tests;
