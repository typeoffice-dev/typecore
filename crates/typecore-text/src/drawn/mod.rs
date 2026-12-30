//! A text body as it is drawn: where every line, bullet and piece of text
//! stands in the frame and which glyphs draw it (SlideGlance 1's path-mode
//! renderer, `text/path_mode` and `text/body`, as placement).
//!
//! The renderer draws exactly what [`draw_body`] answers. Every glyph is
//! the one the measurer shaped when it measured the line
//! ([`TextMeasurer::measure_run_glyphs`]), placed where the measured
//! advances put it, so the line a layout measured is the line drawn and
//! nothing is shaped or looked up a second way. Paint (fills, outlines,
//! highlights, effects) is not placement and is the renderer's.
//!
//! Coordinates are px in the box the words are laid out in
//! ([`frame::BodyFrame`]), before a vertical body's quarter turn
//! ([`DrawnBody::turn`]).

pub mod char_boxes;
mod filled;
pub mod frame;
pub mod item_breaks;
mod kashida;
pub mod label;
pub mod layout;
pub mod line_boxes;
mod lines;
pub mod marks;
pub mod math;
mod overflow;
mod paragraph;
mod pieces;
pub use pieces::SCRIPT_SHARE;
mod prepare;
mod setting;
mod spread;
pub mod stacked;
mod upright;
mod warp;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use typecore_draw::Affine;
use typecore_font::text_model::{RunProperties, TextBody};
use typecore_font::{FontFace, FontStyle, Kinsoku, TextMeasurer};

use crate::math_measurer::EquationFace;
use crate::writing::Writing;
use stacked::StackedColumn;

pub use prepare::{limit_equation_widths, snap_scaled_paragraphs, snap_scaled_sizes};
pub use warp::{DrawnWarp, WarpedGlyph};

/// Why a WordArt body whose glyphs could not be bent onto its warp draws
/// nothing.
pub const WARP_NOT_DRAWN: &str = "a WordArt warp whose glyphs could not be bent";
/// Why a run standing in for an equation that cannot be typeset draws
/// nothing.
pub const MATH_REFUSED: &str = "an equation that could not be typeset";

/// A body to draw.
pub struct DrawRequest<'a> {
    /// The body, its field runs already printed.
    pub body: &'a TextBody,
    /// The box the words are laid out in, in px ([`frame::BodyFrame`]).
    pub width: f64,
    pub height: f64,
    /// The counter-scale the sizes are drawn at: an enclosing group's own
    /// scale, undone, since text keeps its stated size.
    pub correction: f64,
    /// Whether the box is a table's cell, whose stacked columns break
    /// between words and are not moved across it by its anchor.
    pub is_table_cell: bool,
    /// The deck's line-breaking rules.
    pub kinsoku: &'a Kinsoku,
    /// The face equations are set in, which places a centred displayed
    /// equation by its space; `None` sets no equation.
    pub equations: Option<&'a EquationFace<'a>>,
    /// Whether the run at a paragraph and a run index (as the body states
    /// them) is highlighted, which decides whether its line's highlight
    /// band is measured.
    pub highlighted: &'a dyn Fn(usize, usize) -> bool,
}

/// A body as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnBody {
    /// The lines that draw something, in drawing order.
    pub lines: Vec<DrawnLine>,
    /// The map from the layout's box to the frame's: a vertical body's
    /// quarter turn, identity otherwise.
    pub turn: Affine,
    /// `@horzOverflow="clip"`: the words are cut at the frame's left and
    /// right edges, `0` to this width, and run on above and below.
    pub clip_width: Option<f64>,
    /// The top of the text block where its anchor put it, which every
    /// underline and strikethrough lies a whole number of points below.
    pub block_top: f64,
    /// What of the body is not drawn, and why.
    pub not_drawn: Vec<&'static str>,
    /// A `WordArt` body's glyphs bent onto its warp, in the frame's px; its
    /// lines are then empty.
    pub warp: Option<DrawnWarp>,
    /// How the body's words run in its frame.
    pub writing: Writing,
    /// The lines that draw nothing (an empty paragraph, the line a break
    /// ends a paragraph with, the first line of a paragraph a clipped body
    /// cuts off whole, past the frame's edge where the body overflowing
    /// would draw it), in drawing order: where a caret stands on them.
    pub blank_lines: Vec<BlankLine>,
    /// A stacked (`wordArtVert`) body's columns in the order they are
    /// filled, the hidden ones of a table cell among them; empty for every
    /// other body. [`stacked::stacked_extent`] reads what they need.
    pub stacked: Vec<StackedColumn>,
}

/// A line that draws nothing, where a caret stands on it, in px in the
/// layout's box (before a vertical body's quarter turn).
#[derive(Clone, Debug, PartialEq)]
pub struct BlankLine {
    /// The paragraph the line is in.
    pub paragraph: usize,
    /// How many of [`DrawnBody::lines`] are drawn before it.
    pub line: usize,
    /// Where the line's words would start, its alignment and indent
    /// applied to no width.
    pub x: f64,
    /// The baseline's y.
    pub baseline: f64,
    /// The size its strip is a multiple of, in pt at the drawn scale, and
    /// the ascender share above the baseline.
    pub size_pt: f64,
    pub ascender_ratio: f64,
    /// For a cell of a stacked column, how much room an alignment that
    /// spreads the column puts after it, in px.
    pub spread: f64,
    /// How far each of the spaces on the line advances
    /// ([`DrawnLine::trailing`]).
    pub trailing: Vec<f64>,
}

/// One line of a body.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLine {
    /// The paragraph the line is in.
    pub paragraph: usize,
    /// The baseline's y, in px.
    pub baseline: f64,
    /// Where the line's words are drawn, left and right, the spaces they
    /// end in left out and the bullet in: the box a run's gradient is laid
    /// over across.
    pub words: (f64, f64),
    /// The line's largest size, in pt at the drawn scale, and the ascender
    /// share of its first face: the box a gradient is laid over down.
    pub size_pt: f64,
    pub ascender_ratio: f64,
    /// How far a highlight on the line reaches above and below its
    /// baseline, in px; `None` where no run on it is highlighted.
    pub highlight_band: Option<(f64, f64)>,
    pub bullet: Option<DrawnBullet>,
    pub pieces: Vec<DrawnPiece>,
    /// How far each white space character the line ends in advances, in
    /// px along the line, in text order: the tabs behind its words, each to
    /// its stop, and the spaces a wrap or the paragraph's end leaves after
    /// them, which are not drawn and take no part in its alignment but stand
    /// past its words where a caret and a selection reach them (PowerPoint 16.114,
    /// `testing/powerpoint-probes/caret-places`). Empty where the line's
    /// pieces draw them (a line that does not wrap) and in a stacked body.
    pub trailing: Vec<f64>,
    /// How much further the line's characters reach than they advance, in
    /// px: the room an alignment that spreads its lines gave them
    /// (`<a:pPr @algn>` `just`, `justLow`, `dist`, `thaiDist`), in a
    /// stacked column the room after the line's one character.
    pub spread: f64,
}

/// A paragraph's bullet, drawn on its first line.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawnBullet {
    /// A character or a number, drawn as glyphs.
    Text {
        text: String,
        size_pt: f64,
        baseline: f64,
        glyphs: Vec<DrawnGlyph>,
        /// The weight and the slant it is drawn in, whether or not its faces
        /// have them ([`crate::paragraph_room::bullet_style`]).
        style: FontStyle,
        /// The run (as the body states it) whose fill a bullet stating no
        /// colour of its own takes: the paragraph's first run with text.
        follows: Option<usize>,
    },
    /// `<a:buBlip>`: a picture in a square standing on the baseline, its
    /// left edge at `x`.
    Picture {
        x: f64,
        baseline: f64,
        side: f64,
        bytes: Arc<[u8]>,
        mime: String,
    },
}

impl DrawnBullet {
    /// The bullet moved by `dx` across and `dy` down.
    pub(crate) fn shift(&mut self, dx: f64, dy: f64) {
        match self {
            DrawnBullet::Text {
                baseline, glyphs, ..
            } => {
                *baseline += dy;
                for glyph in glyphs {
                    glyph.x += dx;
                    glyph.y += dy;
                }
            }
            DrawnBullet::Picture { x, baseline, .. } => {
                *x += dx;
                *baseline += dy;
            }
        }
    }
}

/// What a piece of a line is.
#[derive(Clone, Debug, PartialEq)]
pub enum PieceKind {
    /// Characters, drawn as [`DrawnPiece::glyphs`].
    Text,
    /// Characters standing upright in a vertical line, each glyph turned
    /// back a quarter in its cell; a slant never applies to them.
    Upright,
    /// A run standing in for an equation, typeset at the piece's size
    /// into its width; its baseline origin is the piece's `x` and
    /// `baseline`.
    Equation,
}

/// One run's characters on one line, or the equation it stands in for.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPiece {
    /// The run's index in its paragraph, as the body states it.
    pub run: usize,
    pub kind: PieceKind,
    /// The characters drawn, a tab drawn as four spaces.
    pub text: String,
    /// The run's properties as placed: its size after `@cap`.
    pub props: RunProperties,
    /// Where the piece starts and how far it advances, in px.
    pub x: f64,
    pub width: f64,
    /// The baseline the piece stands on, moved for a superscript or a
    /// subscript, in px.
    pub baseline: f64,
    /// The size, in pt at the drawn scale.
    pub size_pt: f64,
    /// Every glyph, in the order the shaper gave them.
    pub glyphs: Vec<DrawnGlyph>,
}

impl DrawnPiece {
    /// The size, in pt at the drawn scale, its decorations and its highlight
    /// are measured by: that of its run, however small `@cap` draws its
    /// letters ([`RunProperties::line_size`]).
    ///
    /// Measured in PowerPoint 16.114 for Mac
    /// (`testing/powerpoint-probes/small-capitals`): one line under and one
    /// through the capitals and the small capitals of a run.
    #[must_use]
    pub fn run_size_pt(&self) -> f64 {
        match (self.props.line_size(), self.props.font_size) {
            (Some(line), Some(own)) if own.raw() > 0.0 => self.size_pt * line.raw() / own.raw(),
            _ => self.size_pt,
        }
    }
}

/// One glyph placed.
#[derive(Clone, Debug)]
pub struct DrawnGlyph {
    /// The face that shaped it.
    pub face: Arc<FontFace>,
    /// Its id in that face.
    pub id: u16,
    /// The character of its piece's text the glyph's cluster starts at.
    pub cluster: usize,
    /// Its origin, in px.
    pub x: f64,
    pub y: f64,
    /// Its own advance, in px.
    pub advance: f64,
    /// A turn about its origin, in degrees clockwise.
    pub rotate: f64,
}

impl PartialEq for DrawnGlyph {
    fn eq(&self, other: &Self) -> bool {
        self.face.same_face(&other.face)
            && self.id == other.id
            && self.cluster == other.cluster
            && self.x == other.x
            && self.y == other.y
            && self.advance == other.advance
            && self.rotate == other.rotate
    }
}

/// `request`'s body placed in its box, measured and shaped by `measurer`.
#[must_use]
pub fn draw_body(request: &DrawRequest<'_>, measurer: &dyn TextMeasurer) -> DrawnBody {
    lines::draw(request, measurer)
}
