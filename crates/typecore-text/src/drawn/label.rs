//! A chart's text placed at a point: a title, an axis title, a tick, data or legend label,
//! one line to a paragraph and each line anchored at the point's x (SlideGlance 1's chart
//! `rich.rs`, whose `<text>` elements a viewer laid out, placed here as glyphs).
//!
//! Every run is placed as a body's run is ([`super::pieces`]): the glyphs the measurer
//! shaped when it measured the run, at the advances it measured, so the width a chart lays
//! its labels out by is the width drawn.

use typecore_font::TextMeasurer;
use typecore_font::text_model::RunProperties;
use typecore_units::Pt;

use super::DrawnLine;
use super::pieces::{Sizing, place_piece, shifted_all, text_width};
use crate::text_block::PX_PER_PT;

/// Where a line stands against the point it is placed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The line starts at the point.
    Start,
    /// The line is centred on the point.
    Middle,
    /// The line ends at the point.
    End,
}

/// One run of a label: its text and its properties, its size stated.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelRun {
    pub text: String,
    pub props: RunProperties,
}

/// The size a run stating none is set in; a chart states every run's size.
const SIZING: Sizing = Sizing {
    default_font_size: 10.0,
    font_scale: 1.0,
};

/// A run's size in pt.
pub fn run_size_pt(run: &LabelRun) -> f64 {
    run.props
        .font_size
        .map_or(SIZING.default_font_size, Pt::raw)
}

/// How far `run` advances, in px.
pub fn run_width(measurer: &dyn TextMeasurer, run: &LabelRun) -> f64 {
    text_width(measurer, SIZING, &run.text, &run.props)
}

/// How far a line of `runs` advances, in px.
pub fn line_width(measurer: &dyn TextMeasurer, runs: &[LabelRun]) -> f64 {
    runs.iter().map(|r| run_width(measurer, r)).sum()
}

/// The largest size on a line, in px.
pub fn line_size_px(runs: &[LabelRun]) -> f64 {
    runs.iter().map(run_size_pt).fold(0.0, f64::max) * PX_PER_PT
}

/// The faces of a line's largest run, which its height is measured by.
pub fn line_faces(runs: &[LabelRun]) -> (Option<&str>, Option<&str>) {
    runs.iter()
        .max_by(|a, b| run_size_pt(a).total_cmp(&run_size_pt(b)))
        .map_or((None, None), |r| {
            (
                r.props.font_family.as_deref(),
                r.props.font_family_ea.as_deref(),
            )
        })
}

/// A line's height: its size times its face's line height.
pub fn line_height(measurer: &dyn TextMeasurer, runs: &[LabelRun]) -> f64 {
    let (latin, ea) = line_faces(runs);
    line_size_px(runs) * measurer.get_line_height_ratio(latin, ea)
}

/// How far a line's baseline stands below its top: its size times its face's ascent.
pub fn line_ascent(measurer: &dyn TextMeasurer, runs: &[LabelRun]) -> f64 {
    let (latin, ea) = line_faces(runs);
    line_size_px(runs) * measurer.get_ascender_ratio(latin, ea)
}

/// From one line's baseline to the next's: the first line's descent and the second's
/// ascent.
pub fn pitch(measurer: &dyn TextMeasurer, prev: &[LabelRun], next: &[LabelRun]) -> f64 {
    line_height(measurer, prev) - line_ascent(measurer, prev) + line_ascent(measurer, next)
}

/// The height of `lines` one under the other, in px.
pub fn height(measurer: &dyn TextMeasurer, lines: &[Vec<LabelRun>]) -> f64 {
    lines
        .iter()
        .enumerate()
        .fold(0.0, |total, (i, line)| match i {
            0 => line_height(measurer, line),
            _ => total + pitch(measurer, &lines[i - 1], line),
        })
}

/// The width of the widest of `lines`, in px.
pub fn width(measurer: &dyn TextMeasurer, lines: &[Vec<LabelRun>]) -> f64 {
    lines
        .iter()
        .map(|l| line_width(measurer, l))
        .fold(0.0, f64::max)
}

/// `lines` placed with the first baseline at `baseline` and each line anchored at `x`;
/// line `i` is paragraph `i` and run `j` of it run `j`. A line with no text draws
/// nothing but still takes its place.
pub fn place(
    measurer: &dyn TextMeasurer,
    lines: &[Vec<LabelRun>],
    (x, baseline): (f64, f64),
    anchor: Anchor,
) -> Vec<DrawnLine> {
    let mut out = Vec::with_capacity(lines.len());
    let mut y = baseline;
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            y += pitch(measurer, &lines[i - 1], line);
        }
        let w = line_width(measurer, line);
        let left = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - w / 2.0,
            Anchor::End => x - w,
        };
        let mut notes = Vec::new();
        let mut pen = left;
        let mut pieces = Vec::new();
        for (j, run) in line.iter().enumerate() {
            let placed = place_piece(
                measurer,
                SIZING,
                (&run.text, &run.props, j),
                (y, false),
                &mut notes,
            );
            let advance = placed.width;
            pieces.extend(shifted_all(placed, pen));
            pen += advance;
        }
        let (latin, ea) = line_faces(line);
        out.push(DrawnLine {
            paragraph: i,
            baseline: y,
            words: (left, left + w),
            size_pt: line_size_px(line) / PX_PER_PT,
            ascender_ratio: measurer.get_ascender_ratio(latin, ea),
            highlight_band: None,
            bullet: None,
            pieces,
            trailing: Vec::new(),
            spread: 0.0,
        });
    }
    out
}

/// `text` in pieces of at most `limit` px drawn as `props`, broken at spaces and after
/// hyphens where it can be and between characters where it cannot: "Rot -90" broke as
/// "Rot -" and "90" in PowerPoint 16.113 for Mac (`chart-text.pptx` slide 2).
pub fn break_text(
    measurer: &dyn TextMeasurer,
    text: &str,
    limit: f64,
    props: &RunProperties,
) -> Vec<String> {
    let width = |piece: &str| text_width(measurer, SIZING, piece, props);
    // The pieces a break may fall between, each with whether a space precedes it.
    let mut atoms: Vec<(String, bool)> = Vec::new();
    for (n, word) in text.split(' ').enumerate() {
        let mut first = n > 0;
        let mut atom = String::new();
        for ch in word.chars() {
            atom.push(ch);
            if ch == '-' {
                atoms.push((std::mem::take(&mut atom), first));
                first = false;
            }
        }
        if !atom.is_empty() {
            atoms.push((atom, first));
        }
    }
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    for (atom, spaced) in atoms {
        let candidate = if current.is_empty() {
            atom.clone()
        } else if spaced {
            format!("{current} {atom}")
        } else {
            format!("{current}{atom}")
        };
        if width(&candidate) <= limit {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            pieces.push(std::mem::take(&mut current));
        }
        // An atom wider than the limit breaks between its characters.
        for ch in atom.chars() {
            let mut next = current.clone();
            next.push(ch);
            if !current.is_empty() && width(&next) > limit {
                pieces.push(std::mem::take(&mut current));
                current.push(ch);
            } else {
                current = next;
            }
        }
    }
    if !current.is_empty() || pieces.is_empty() {
        pieces.push(current);
    }
    pieces
}
