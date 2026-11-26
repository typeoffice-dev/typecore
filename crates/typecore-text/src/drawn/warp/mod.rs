//! A `WordArt` body (`<a:bodyPr><a:prstTxWarp/>`): its glyph outlines bent
//! onto the preset's guide paths (SlideGlance 1's `text/warp_path.rs`). What
//! PowerPoint draws, read from SlideGlance 1's `wordart-warp` probe deck (one
//! slide per preset), comes in two kinds:
//!
//! - **Between paths** (an even path count, every preset but four): the
//!   paths pair up, first with second, third with fourth, each pair bounding
//!   a band. The lines are shared among the bands in order, the earlier
//!   bands taking one more where they do not divide evenly, so one line fills
//!   the first band alone (`textDeflateInflate`, slide 31). The ink box of a
//!   band's lines is stretched onto the band: a point a fraction `u` across
//!   and `v` down the box lands that fraction along the band's two paths and
//!   `v` of the way from the first to the second. The font size and the
//!   paragraph alignment therefore only decide the lines' shapes relative to
//!   each other; one centred, left- or right-aligned line fills the band the
//!   same (slide 1). The lines wrap at the body's inset width as unwarped
//!   text does.
//! - **Along a path** (an odd path count: `textArchUp`, `textArchDown`,
//!   `textCircle`, `textButton`; slides 9 to 12): the text keeps its size and
//!   runs along the path, each path taking a group of lines shared out as the
//!   bands are. The group stands on the path by its line nearest the middle
//!   of the shape, a fifth of an em below it, and the other lines stack away
//!   from that one, each along the path moved to its own baseline, so an
//!   outer line is longer to run along than an inner one. A line is placed
//!   along its path by its paragraph's alignment. These lines do not wrap.
//!   Where the lines stand on more than one path, all of them are drawn at
//!   the size that makes the longest against its path span that path
//!   (`textButton`, slide 12); a group on one path keeps its size however far
//!   it runs past the shape. A body filling its warp (`fromWordArt`) is drawn
//!   at the size that makes its longest line span its path on one path too,
//!   larger as readily as smaller (`testing/powerpoint-probes/text-gaps`,
//!   `wordart-fill`); a warp between paths stretches the lines onto their
//!   bands with or without it.
//!
//! Every glyph is the one the measurer shaped the run into, drawn in the
//! face that shaped it.

mod bend;
mod geometry;
mod laid;
#[cfg(test)]
mod tests;

use slideglance_draw::{DrawError, Path, Rect};
use slideglance_font::text_model::{ParagraphAlignment, TextBody};
use slideglance_font::{OutlineCommand, TextMeasurer};
use slideglance_units::Emu;

use crate::paragraph_room::run_draws_something;
use bend::bend;
use geometry::{WarpGeometry, WarpPolyline};
use laid::{LaidLine, Outline, align_offset, lay_out_lines, outlines_of, outlines_of_line};

/// Line height as a multiple of the font size: single spacing.
const LINE_HEIGHT_EM: f64 = 1.2;

/// How far below its path the baseline of a line along a path lies, as a
/// multiple of the font size. Swept against `wordart-warp` slides 9 to 12
/// (`textArchUp`, `textArchDown`, `textCircle`, `textButton`): 0.2 em leaves
/// the least ink apart, against 0.15 and 0.25 either side.
const BASELINE_BELOW_PATH_EM: f64 = 0.2;

/// A warped body: every glyph bent onto the preset's paths, in the shape's
/// own px.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnWarp {
    pub glyphs: Vec<WarpedGlyph>,
    /// The box of every point the glyphs were bent to, which a gradient run
    /// is laid over: PowerPoint 16.113 for Mac laid a `textWave1` and a
    /// `textArchUp` run's gradient from the leftmost warped glyph's edge to
    /// the rightmost's, one gradient for the whole warped text.
    pub ink: Option<Rect>,
}

/// One glyph bent onto the warp.
#[derive(Clone, Debug, PartialEq)]
pub struct WarpedGlyph {
    pub paragraph: usize,
    /// The run, as the body states it.
    pub run: usize,
    /// The character the glyph draws.
    pub text: String,
    pub outline: Path,
}

/// `body` warped into a `width` by `height` px shape, its characters
/// measured and shaped by `measurer`; `None` where the body states no warp,
/// the preset is not one the standard defines or the shape has no extent to
/// warp into, which PowerPoint draws unwarped.
pub(crate) fn warp(
    body: &TextBody,
    (width, height): (f64, f64),
    measurer: &dyn TextMeasurer,
) -> Result<Option<DrawnWarp>, DrawError> {
    let bp = &body.body_properties;
    let Some(text_warp) = bp.prst_tx_warp.as_ref() else {
        return Ok(None);
    };
    let Some(geometry) = WarpGeometry::evaluate(text_warp, width, height) else {
        return Ok(None);
    };
    let empty = DrawnWarp {
        glyphs: Vec::new(),
        ink: None,
    };
    if !body
        .paragraphs
        .iter()
        .any(|p| p.runs.iter().any(run_draws_something))
    {
        return Ok(Some(empty));
    }
    let along = geometry.is_along_path();
    let wrap_width = (!along).then(|| {
        let px = |emu: Emu| emu.0 as f64 / 9525.0;
        (width - px(bp.margin_left) - px(bp.margin_right)).max(0.0)
    });
    let lines = lay_out_lines(body, measurer, wrap_width);
    if lines.iter().all(|l| l.chars.is_empty()) {
        return Ok(Some(empty));
    }
    let groups = if along {
        geometry.paths.len()
    } else {
        geometry.paths.len() / 2
    };
    let counts = share(lines.len(), groups);
    let fit = if along {
        block_fit(&geometry, &lines, &counts, text_warp.from_word_art)
    } else {
        1.0
    };
    let mut glyphs = Vec::new();
    let mut points = Vec::new();
    let mut start = 0;
    for (group, count) in counts.into_iter().enumerate() {
        let Some(group_lines) = lines.get(start..start + count) else {
            break;
        };
        start += count;
        if group_lines.is_empty() {
            continue;
        }
        if along {
            let Some(path) = geometry.paths.get(group) else {
                continue;
            };
            along_path(path, group_lines, fit, &mut glyphs, &mut points)?;
        } else {
            let (Some(top), Some(bottom)) = (
                geometry.paths.get(group * 2),
                geometry.paths.get(group * 2 + 1),
            ) else {
                continue;
            };
            let outlines = outlines_of(group_lines);
            let Some(ink) = ink_box(&outlines) else {
                continue;
            };
            let map = band_map(top, bottom, ink);
            draw_outlines(outlines, &map, &mut glyphs, &mut points)?;
        }
    }
    Ok(Some(DrawnWarp {
        glyphs,
        ink: points_box(&points),
    }))
}

/// A group of lines laid along `path`, each along its own baseline: the path
/// moved to where the line's baseline stands, whose arc length is the line's
/// own (`wordart-warp` slide 9: the middle of three lines is shorter along
/// the arch than the path is).
fn along_path(
    path: &WarpPolyline,
    lines: &[LaidLine<'_>],
    fit: f64,
    glyphs: &mut Vec<WarpedGlyph>,
    points: &mut Vec<(f64, f64)>,
) -> Result<(), DrawError> {
    let (middle, widest) = along_path_frame(path, lines);
    let middle = middle * fit;
    let alignment = lines.first().map_or(ParagraphAlignment::L, |l| l.alignment);
    let mut baseline = 0.0;
    for line in lines {
        let outlines = outlines_of_line(line, widest);
        let above = middle - baseline;
        let line_path = path.offset(above);
        // A line above the path is measured along its own path. One on or
        // below the path is measured along the base path and set on its own
        // by the share of the way along, unless its own path is the longer:
        // glyphs are never stretched to a longer path (`wordart-warp` slides
        // 9 to 12: the single line keeps the path's extent, the inner lines
        // of three run shorter, and the outer line of a `textArchDown` runs
        // at its natural width).
        let own = line_path.length();
        let reach = if above > 0.0 {
            own
        } else if lines.len() > 1 {
            own.max(path.length())
        } else {
            path.length()
        };
        let begin = align_offset(alignment, reach - widest * fit);
        let scale = if reach > f64::EPSILON {
            own / reach
        } else {
            1.0
        };
        let map = |x: f64, y: f64| {
            let ((px, py), (tx, ty)) = line_path.at_length((begin + x * fit) * scale);
            // The point's height above its line's baseline, to the left of
            // the direction of travel in y-down space.
            let up = -y * fit;
            (px + ty * up, py - tx * up)
        };
        draw_outlines(outlines, &map, glyphs, points)?;
        baseline += line.font_px * LINE_HEIGHT_EM * fit;
    }
    Ok(())
}

/// `outlines` bent through `map` into `glyphs`, every point they land on
/// added to `points`.
fn draw_outlines(
    outlines: Vec<Outline>,
    map: &dyn Fn(f64, f64) -> (f64, f64),
    glyphs: &mut Vec<WarpedGlyph>,
    points: &mut Vec<(f64, f64)>,
) -> Result<(), DrawError> {
    for outline in outlines {
        if let Some(path) = bend(&outline.commands, map, points)? {
            glyphs.push(WarpedGlyph {
                paragraph: outline.paragraph,
                run: outline.run,
                text: outline.text,
                outline: path,
            });
        }
    }
    Ok(())
}

/// `n` items shared among `groups` groups in order, the earlier groups
/// taking one more where they do not divide evenly.
fn share(n: usize, groups: usize) -> Vec<usize> {
    if groups == 0 {
        return Vec::new();
    }
    let (base, extra) = (n / groups, n % groups);
    (0..groups).map(|i| base + usize::from(i < extra)).collect()
}

/// The box of every on-curve point `outlines` name, or `None` for none.
fn ink_box(outlines: &[Outline]) -> Option<Rect> {
    let points: Vec<(f64, f64)> = outlines
        .iter()
        .flat_map(|o| &o.commands)
        .filter_map(|c| match *c {
            OutlineCommand::MoveTo(x, y)
            | OutlineCommand::LineTo(x, y)
            | OutlineCommand::QuadTo(_, _, x, y)
            | OutlineCommand::CubicTo(_, _, _, _, x, y) => Some((x, y)),
            OutlineCommand::Close => None,
        })
        .collect();
    points_box(&points)
}

/// The box of `points`, or `None` for none.
fn points_box(points: &[(f64, f64)]) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in points {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    (x1 >= x0 && y1 >= y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// The map of a band: the ink box stretched between `top` and `bottom`.
fn band_map<'p>(
    top: &'p WarpPolyline,
    bottom: &'p WarpPolyline,
    ink: Rect,
) -> impl Fn(f64, f64) -> (f64, f64) + 'p {
    move |x, y| {
        let u = if ink.width > f64::EPSILON {
            (x - ink.x) / ink.width
        } else {
            0.5
        };
        let v = if ink.height > f64::EPSILON {
            (y - ink.y) / ink.height
        } else {
            0.5
        };
        let u = u.clamp(0.0, 1.0);
        let (tx, ty) = top.at_fraction(u);
        let (bx, by) = bottom.at_fraction(u);
        (tx + (bx - tx) * v, ty + (by - ty) * v)
    }
}

/// The factor every line of a body laid along several paths is scaled by so
/// that the widest line of each path fits its path: `1` where the lines
/// share one path or every line fits (`wordart-warp` slide 12, `textButton`:
/// the three one-line paragraphs of a cell are all drawn at the size that
/// makes the middle line, the longest against its path, span the path;
/// slides 9 to 11 draw a three-line group on one path at full size however
/// far it overruns). A body filling its warp (`fromWordArt`) is scaled so
/// that the widest line against its path spans that path, larger or smaller,
/// on one path or several (`testing/powerpoint-probes/text-gaps`,
/// `wordart-fill`: `textArchUp`, `textArchDown`, `textCircle` and
/// `textButton`, one word and two, each run along the whole path).
fn block_fit(
    geometry: &WarpGeometry,
    lines: &[LaidLine<'_>],
    counts: &[usize],
    from_word_art: bool,
) -> f64 {
    let mut start = 0;
    let mut fit = if from_word_art {
        f64::INFINITY
    } else {
        1.0_f64
    };
    let mut groups = 0;
    for (group, &count) in counts.iter().enumerate() {
        let Some(group_lines) = lines.get(start..start + count) else {
            break;
        };
        start += count;
        if group_lines.is_empty() {
            continue;
        }
        groups += 1;
        let Some(path) = geometry.paths.get(group) else {
            continue;
        };
        let widest = group_lines.iter().map(|l| l.width).fold(0.0, f64::max);
        if widest > f64::EPSILON {
            fit = fit.min(path.length() / widest);
        }
    }
    if fit.is_finite() && (from_word_art || groups > 1) {
        fit
    } else {
        1.0
    }
}

/// Where a group of lines stands along `path`: how far above the path the
/// first line's baseline lies, and the width of the widest line.
///
/// The group stands on the path by the line nearest the middle of the
/// shape, whose baseline lies [`BASELINE_BELOW_PATH_EM`] under it, and the
/// others stack away from it: the last line of a clockwise path
/// (`textArchUp`, `textCircle`), the first of a counter-clockwise one
/// (`textArchDown`). One line is both (`wordart-warp` slides 9 to 12, whose
/// three-paragraph cells fix which).
fn along_path_frame(path: &WarpPolyline, lines: &[LaidLine<'_>]) -> (f64, f64) {
    let widest = lines.iter().map(|l| l.width).fold(0.0, f64::max);
    let span: f64 = lines
        .iter()
        .take(lines.len().saturating_sub(1))
        .map(|line| line.font_px * LINE_HEIGHT_EM)
        .sum();
    let first_px = lines.first().map_or(0.0, |l| l.font_px);
    let anchor = if path.left_faces_inward() { 0.0 } else { span };
    (anchor - first_px * BASELINE_BELOW_PATH_EM, widest)
}
