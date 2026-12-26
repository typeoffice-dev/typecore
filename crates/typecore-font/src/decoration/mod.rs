//! Where a run's underline and strikethrough lines lie.
//!
//! Every drawer asks here, so text mode, path mode and the PDF put the
//! lines of a run in one place. The geometry is PowerPoint's, measured in
//! PowerPoint 16.113 for Mac on `HH` at 12, 24, 48 and 96 pt in Calibri,
//! Arial, Times New Roman, Meiryo, Malgun Gothic and Gautami, and on
//! Latin and East Asian text at 48 and 96 pt in Yu Gothic, MS Gothic,
//! Meiryo, SimSun, Microsoft YaHei, Microsoft JhengHei, Batang, Malgun
//! Gothic and Gulim, each saved as PDF, where PowerPoint snaps every line
//! edge to a whole point.

use crate::text_model::{StrikeType, UnderlineType};
use ttf_parser::Tag;

use crate::font_set::BOLD_WEIGHT_CUTOFF;
use crate::line_metrics::SINGLE_LINE_PITCH_EM;
use crate::line_metrics::baseline_on_whole_point_pt;
use crate::opentype::FontFace;
use crate::text_measurer::{LineHeightSource, face_ascender_ratio, single_line_extent};

mod lines;
mod rules;
mod stand_ins;

pub use lines::*;
pub use rules::*;

/// Which edge of the single underline a face fixes, as a share of the em
/// measured down from the baseline. The other edge follows from the
/// thickness once it is rounded to the whole point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnderlineEdge {
    /// The line's top edge.
    Top(f64),
    /// The line's bottom edge.
    Bottom(f64),
}

/// A face's own figures for its underline and strikethrough, as shares
/// of the em.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecorationMetrics {
    /// Where the single underline lies ([`UnderlineRule`] says which
    /// figure PowerPoint takes for the face).
    pub underline_edge: UnderlineEdge,
    /// The single underline's thickness.
    pub underline_thickness: f64,
    /// How far above the baseline the top of the strikethrough lies:
    /// `OS/2.yStrikeoutPosition`.
    pub strike_top: f64,
    /// `OS/2.yStrikeoutSize`.
    pub strike_thickness: f64,
    /// Whether the face is set for a Chinese, Japanese or Korean code
    /// page, which decides where the two lines of a double underline go
    /// ([`underline_lines`]).
    pub east_asian: bool,
    /// How far a highlight reaches above the baseline
    /// ([`highlight_band_pt`]): the face's single-line extent less
    /// [`Self::highlight_below`].
    pub highlight_above: f64,
    /// How far a highlight reaches below the baseline: the part of the
    /// [`SINGLE_LINE_PITCH_EM`] line below it, 1.2 less the face's
    /// ascender share.
    pub highlight_below: f64,
}

#[cfg(test)]
mod tests;
