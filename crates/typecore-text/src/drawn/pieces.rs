//! One run's characters on a line placed as the glyphs the measurer shaped
//! for them, and a bullet's (SlideGlance 1's `text/path_mode/segment.rs`
//! and the bullet half of `run_attrs.rs`).

use std::ops::Range;

use typecore_font::fallback::CharacterGlyphs;
use typecore_font::shaping::tracked_advance_px;
use typecore_font::text_model::{ParagraphProperties, RunProperties};
use typecore_font::{
    FontStyle, TextMeasurer, is_cjk_codepoint, shapes_right_to_left, split_run_by_script,
    visual_chars, visual_order,
};
use typecore_units::Pt;

use super::{DrawnGlyph, DrawnPiece, MATH_REFUSED, PieceKind};
use crate::math_measurer::math_markup;
use crate::paragraph_room::{bullet_as_drawn, bullet_font_size_pt};
use crate::text_block::PX_PER_PT;
use crate::text_wrap::{char_tracking_px, tracked_run_width};

/// The share of its size a run raised or lowered by `@baseline` is set at, in the layout
/// and the drawing alike. PowerPoint 16.113.4 for Mac drew such runs of 12, 24 and 48 pt
/// Calibri and 24 pt Noto Sans CJK KR at 8, 16 and 32 pt, and a line holding nothing else
/// stood where a line of that size stands (`testing/powerpoint-probes/ppt-findings`,
/// `scripts-*`).
pub const SCRIPT_SHARE: f64 = 2.0 / 3.0;

/// The extra advance PowerPoint gives each ASCII space of a run spelling
/// its East Asian characters out with spaces between them (`"평 가 항 목"`),
/// as a share of the size: such a deck means wide character spacing, and
/// PowerPoint draws those spaces about 0.4 em wide where the face's own
/// space is about 0.19 em (Freesentation 7 Bold). Only a run that is the
/// pattern whole takes it, so plain East Asian text is not widened.
pub(super) const LETTER_SPACING_TRICK_PAD_EM: f64 = 0.20;

/// The sizes a body draws its runs at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sizing {
    /// The size, in pt, a run stating none is set in.
    pub default_font_size: f64,
    /// The scale every size is drawn at.
    pub font_scale: f64,
}

impl Sizing {
    /// The size a run of `props` is drawn at, in pt.
    pub(super) fn of(self, props: &RunProperties) -> f64 {
        props.font_size.map_or(self.default_font_size, Pt::raw) * self.font_scale
    }
}

fn style_of(props: &RunProperties) -> FontStyle {
    FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    }
}

/// Whether `text` is East Asian characters spelt out with spaces between
/// them, at least three of them and nothing else.
pub(super) fn is_letter_spacing_trick(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 5 || !is_cjk_codepoint(u32::from(chars[0])) {
        return false;
    }
    let mut ea_count = 1;
    let mut i = 1;
    while i < chars.len() {
        if chars[i] != ' ' {
            return false;
        }
        while i < chars.len() && chars[i] == ' ' {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        if !is_cjk_codepoint(u32::from(chars[i])) {
            return false;
        }
        ea_count += 1;
        i += 1;
    }
    ea_count >= 3
}

/// The extra advance [`LETTER_SPACING_TRICK_PAD_EM`] gives `text` at
/// `size_px`.
fn letter_spacing_trick_extra(text: &str, size_px: f64) -> f64 {
    if !is_letter_spacing_trick(text) {
        return 0.0;
    }
    text.chars().filter(|c| *c == ' ').count() as f64 * size_px * LETTER_SPACING_TRICK_PAD_EM
}

/// How far a run of `props` drawn as `text` advances, in px: what the
/// line's width and the box a gradient is laid over are measured by.
pub(super) fn text_width(
    measurer: &dyn TextMeasurer,
    sizing: Sizing,
    text: &str,
    props: &RunProperties,
) -> f64 {
    let size = sizing.of(props);
    tracked_run_width(measurer, text, size, style_of(props), props, None)
        + letter_spacing_trick_extra(text, size * PX_PER_PT)
}

/// A run's pieces on a line, placed from `x = 0`, and how far they advance.
pub(super) struct Placed {
    pub pieces: Vec<DrawnPiece>,
    pub width: f64,
}

/// `text` of the run `run` with `props`, placed from `x = 0` on the line's
/// `baseline`; in a body standing its East Asian characters `upright`, each
/// such character in its own cell ([`super::upright`]).
///
/// A raised or lowered run is set at [`SCRIPT_SHARE`] of its stated size
/// ([`script_offset_pt`] places it). A run of several scripts is drawn part by part in
/// visual order, each part from the glyphs the run was shaped into whole,
/// so the theme face a Han part takes is the one the run's kana or Hangul
/// chose ([`typecore_font::ScriptFontContext::fallback_for_run`]); a
/// part the shaper laid right to left stands its characters right to left.
pub(super) fn place_piece(
    measurer: &dyn TextMeasurer,
    sizing: Sizing,
    (text, props, run): (&str, &RunProperties, usize),
    (baseline, upright): (f64, bool),
    notes: &mut Vec<&'static str>,
) -> Placed {
    let size = sizing.of(props);
    if math_markup(props).is_some() {
        if let Some(equation) = measurer.atomic_run_box(props, size) {
            return Placed {
                pieces: vec![DrawnPiece {
                    run,
                    kind: PieceKind::Equation,
                    text: String::new(),
                    props: props.clone(),
                    x: 0.0,
                    width: equation.advance,
                    baseline,
                    size_pt: size,
                    glyphs: Vec::new(),
                }],
                width: equation.advance,
            };
        }
        notes.push(MATH_REFUSED);
    }
    let processed = text.replace('\t', "    ");
    let size_px = size * PX_PER_PT;
    let y = baseline + script_offset_pt(props.baseline, size / SCRIPT_SHARE) * PX_PER_PT;
    let shaped = measurer.measure_run_glyphs(&processed, size, style_of(props), props, None);
    let tracking = char_tracking_px(props);
    let advances: Vec<f64> = (0..processed.chars().count())
        .map(|i| tracked_advance_px(shaped.advances.get(i).copied().unwrap_or(0.0), tracking))
        .collect();
    if upright {
        let (pieces, width) = super::upright::place(&super::upright::Upright {
            text: &processed,
            props,
            run,
            y,
            size_pt: size,
            shaped: &shaped,
            advances: &advances,
        });
        return Placed { pieces, width };
    }
    let boost = if is_letter_spacing_trick(&processed) {
        size_px * LETTER_SPACING_TRICK_PAD_EM
    } else {
        0.0
    };
    let parts = split_run_by_script(&processed, props.lang.as_deref());
    let mut ranges = Vec::with_capacity(parts.len());
    let mut at = 0;
    for part in &parts {
        let count = part.text.chars().count();
        ranges.push(at..at + count);
        at += count;
    }
    let texts: Vec<&str> = parts.iter().map(|p| p.text.as_str()).collect();
    let mut pen = 0.0;
    let mut glyphs = Vec::new();
    for index in visual_order(&texts, props.right_to_left.unwrap_or(false)) {
        let (Some(part), Some(range)) = (parts.get(index), ranges.get(index)) else {
            continue;
        };
        // A part of spaces in a spelt-out run takes its boost half before
        // and half after, so a centred line stays optically centred.
        let part_boost =
            if boost > 0.0 && !part.script.is_ea() && part.text.chars().all(|c| c == ' ') {
                boost * part.text.chars().count() as f64
            } else {
                0.0
            };
        pen += part_boost / 2.0;
        let width: f64 = advances.get(range.clone()).unwrap_or_default().iter().sum();
        place_chars(
            &shaped.glyphs,
            &advances,
            range.clone(),
            (pen, y, shapes_right_to_left(&part.text)),
            &mut glyphs,
        );
        pen += width + part_boost / 2.0;
    }
    Placed {
        pieces: vec![DrawnPiece {
            run,
            kind: PieceKind::Text,
            text: processed,
            props: props.clone(),
            x: 0.0,
            width: pen,
            baseline: y,
            size_pt: size,
            glyphs,
        }],
        width: pen,
    }
}

/// How far below the line's baseline a run shifted by `baseline` percent
/// stands, in pt, `stated_pt` being the size it states (before
/// [`SCRIPT_SHARE`]): a raised run stands the shift's share of that size
/// above it, a lowered one that share less a point below it, each in whole
/// points as the line's baseline is.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/ppt-findings`,
/// `scripts-12`, `scripts-24`, `scripts-48`, `scripts-noto-24`): Calibri at 12, 24 and
/// 48 pt raised by 10, 30, 50 and 100 % stood 1, 4, 6 and 12; 2, 7, 12 and 24; 5, 14, 24
/// and 48 pt above the line, and lowered by 10, 25, 40 and 50 % stood 0, 2, 4 and 5;
/// 1, 5, 9 and 11; 4, 11, 18 and 23 pt below it; Noto Sans CJK KR at 24 pt as Calibri.
#[must_use]
pub fn script_offset_pt(baseline: f64, stated_pt: f64) -> f64 {
    let shift = (baseline / 100.0 * stated_pt).abs().round();
    if baseline > 0.0 {
        -shift
    } else if baseline < 0.0 {
        (shift - 1.0).max(0.0)
    } else {
        0.0
    }
}

/// The glyphs of the characters `range` of a shaped run, laid from `left`
/// on the baseline `y`: in text order, or for a part shaped right to left
/// with its first character's cluster at the right.
///
/// A cluster is a character carrying glyphs and the characters after it
/// that carry none of their own (a ligature's later letters, a combining
/// mark); its glyphs stand from its left edge.
pub(super) fn place_chars(
    glyphs: &[Option<CharacterGlyphs>],
    advances: &[f64],
    range: Range<usize>,
    (left, y, rtl): (f64, f64, bool),
    out: &mut Vec<DrawnGlyph>,
) {
    let width: f64 = advances.get(range.clone()).unwrap_or_default().iter().sum();
    let mut logical = 0.0;
    let mut k = range.start;
    while k < range.end {
        let mut end = k + 1;
        while end < range.end
            && matches!(glyphs.get(end), Some(Some(drawn)) if drawn.glyphs.is_empty())
        {
            end += 1;
        }
        let cluster: f64 = advances.get(k..end).unwrap_or_default().iter().sum();
        let cluster_left = if rtl {
            left + width - logical - cluster
        } else {
            left + logical
        };
        if let Some(Some(drawn)) = glyphs.get(k) {
            out.extend(drawn.glyphs.iter().map(|g| DrawnGlyph {
                face: drawn.face.clone(),
                id: g.id,
                cluster: k,
                x: cluster_left + g.x,
                y: y + g.y,
                advance: g.advance,
                rotate: 0.0,
            }));
        }
        logical += cluster;
        k = end;
    }
}

/// `placed`'s pieces moved `dx` along their line.
pub(super) fn shifted_all(placed: Placed, dx: f64) -> Vec<DrawnPiece> {
    placed.pieces.into_iter().map(|p| shifted(p, dx)).collect()
}

/// `piece` moved `dx` along its line.
pub(super) fn shifted(mut piece: DrawnPiece, dx: f64) -> DrawnPiece {
    piece.x += dx;
    for glyph in &mut piece.glyphs {
        glyph.x += dx;
    }
    piece
}

/// A bullet's glyphs drawn from `x` on `baseline` beside text of
/// `text_size_pt`, and its size: in the face its `buFont` names, else the
/// first run's families and weight, which is the face its width was
/// measured in ([`crate::paragraph_room::bullet_width_px`]); unkerned and
/// untracked. A number written in a right-to-left script reads in its
/// paragraph's direction ([`visual_chars`]).
pub(super) fn bullet_glyphs(
    measurer: &dyn TextMeasurer,
    text: &str,
    para: &ParagraphProperties,
    first_run: Option<&RunProperties>,
    text_size_pt: f64,
    (x, baseline): (f64, f64),
) -> (Vec<DrawnGlyph>, f64) {
    let size = bullet_font_size_pt(para, text_size_pt);
    let bold = first_run.is_some_and(|run| run.bold.unwrap_or(false));
    let style = FontStyle {
        bold,
        italic: false,
    };
    let shaped_in = |text: &str, family: Option<String>, family_ea: Option<String>| {
        let props = RunProperties {
            font_family: family,
            font_family_ea: family_ea,
            bold: Some(bold),
            italic: Some(false),
            ..RunProperties::default()
        };
        measurer.measure_run_glyphs(text, size, style, &props, None)
    };
    let run_family = || first_run.and_then(|run| run.font_family.clone());
    let run_family_ea = || first_run.and_then(|run| run.font_family_ea.clone());
    // A symbol face no face answers for draws the characters its letters
    // stand for, in the run's faces.
    let (text, face) = bullet_as_drawn(text, para, first_run, size, measurer);
    let text = text.as_ref();
    // A `buFont` names the bullet's face in both slots: PowerPoint 16.114
    // drew `§` and `■` bullets in their `buFont` (Wingdings, Arial) though a
    // run draws both in its East Asian face (`vertical-text`, `bullets`).
    let mut shaped = match face {
        Some(font) => shaped_in(text, Some(font.to_owned()), Some(font.to_owned())),
        None => shaped_in(text, run_family(), run_family_ea()),
    };
    // A `buFont` no face answers for (pptxgenjs writes `+mj-lt` beside
    // every number) draws in the run's own face, as the run's text does.
    if face.is_some() && shaped.glyphs.iter().all(Option::is_none) {
        shaped = shaped_in(text, run_family(), run_family_ea());
    }
    let mut glyphs = Vec::new();
    if shapes_right_to_left(text) {
        let mut along = x;
        for k in visual_chars(text, para.rtl) {
            if let Some(Some(drawn)) = shaped.glyphs.get(k) {
                glyphs.extend(drawn.glyphs.iter().map(|g| DrawnGlyph {
                    face: drawn.face.clone(),
                    id: g.id,
                    cluster: k,
                    x: along + g.x,
                    y: baseline + g.y,
                    advance: g.advance,
                    rotate: 0.0,
                }));
            }
            along += shaped.advances.get(k).copied().unwrap_or(0.0);
        }
    } else {
        place_chars(
            &shaped.glyphs,
            &shaped.advances,
            0..text.chars().count(),
            (x, baseline, false),
            &mut glyphs,
        );
    }
    (glyphs, size)
}
