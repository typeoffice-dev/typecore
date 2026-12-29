//! The line a chart's small text stands on: its tick labels and the names of its legend.

use typecore_font::text_measurer::{FaceExtents, FaceLine};
use typecore_text::chart::TextLook;
use typecore_text::text_block::line_face_line;

use super::breaks::NameLine;
use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::text::holds_east_asian;

/// How much taller than the face's single line the box a flat chart draws a line of tick labels in
/// is, above and below the line alike: this much of the size for every em of the line, less
/// [`LINE_BOX_LESS`] of the size.
///
/// PowerPoint 16.114 for Mac stood value labels of 8 to 32 pt 2.6 to 7.9 pt under their ticks in
/// Calibri, 2.9 to 7.5 in Arial from 10 to 24 pt, 6.4 at 18 pt in Malgun Gothic and 5.4 in Times New
/// Roman, and names along the top 10.2, 19.3 and 25.4 pt over the axis line at 10, 18 and 24 pt in
/// Calibri and 16.6 at 18 pt in Arial (`testing/powerpoint-probes/axis-readings`, `seats`): the
/// ascent, a whole number of points, below the top of a box this much taller than the line, the box
/// centred on the tick or standing on its place over the axis. The names of a legend stand by the
/// middle of their row the same way (`testing/powerpoint-probes/side-legend`).
const LINE_BOX_SHARE: f64 = 0.1823;
const LINE_BOX_LESS: f64 = 0.148;

/// A line of a chart's text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextLine {
    /// The size of the text, px.
    pub size: f64,
    /// The vertical metrics of the face it is measured in.
    pub metrics: FaceExtents,
}

impl TextLine {
    /// The height of the line, px: the face's single-line extent at the size.
    pub(crate) fn height(self) -> f64 {
        self.size * (self.metrics.ascent + self.metrics.descent)
    }

    /// The ascent of the line, px: the face's at the size, a whole number of points.
    pub(crate) fn ascent(self) -> f64 {
        pt_px((self.size * self.metrics.ascent / pt_px(1.0)).round())
    }

    /// How much taller than the line the box it is drawn in is, px ([`LINE_BOX_SHARE`]).
    pub(crate) fn over(self) -> f64 {
        2.0 * (LINE_BOX_SHARE * self.height() - LINE_BOX_LESS * self.size).max(0.0)
    }

    /// The baseline of the line where the middle of its box stands at `y`.
    pub(crate) fn around(self, y: f64) -> f64 {
        y + self.ascent() - (self.height() + self.over()) / 2.0
    }

    /// The baselines of a name with East Asian words, px under the top of its box, its lines as high as
    /// the lines of their faces, `faces`: each a whole number of points under the top.
    ///
    /// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`: names of one to four
    /// lines in Malgun Gothic at 10 to 32 pt, some with lines of Latin words alone, and in Yu Gothic
    /// and SimSun at 18 pt, in legends of Calibri and of Malgun Gothic, within the 0.24 pt its PDF
    /// states places on; and names round radar charts (`testing/powerpoint-probes/chart-drawing`,
    /// `radars`).
    pub(crate) fn on_whole_points(self, faces: &[FaceLine]) -> Vec<f64> {
        let size_pt = self.size / pt_px(1.0);
        let mut foot = 0.0;
        let baseline = |face: &FaceLine| {
            foot += face.line;
            pt_px(((foot - face.descent) * size_pt).round())
        };
        faces.iter().map(baseline).collect()
    }
}

/// The lines of the faces each of `lines` is drawn in, the lines of one name in `look`, `metrics` those
/// of its Latin face; `None` for a name without East Asian words, whose lines are all as high as those of
/// the Latin face.
pub(crate) fn face_lines(
    chart: &Chart<'_, '_>,
    (look, metrics): (&TextLook, FaceExtents),
    lines: &[NameLine],
) -> Option<Vec<FaceLine>> {
    if !lines.iter().any(|line| holds_east_asian(&line.text)) {
        return None;
    }
    let props = look.props();
    let face = |line: &NameLine| {
        let pieces = [(line.text.as_str(), &props)];
        line_face_line(pieces, None, true, chart.measurer()).unwrap_or_else(|| metrics.face_line())
    };
    Some(lines.iter().map(face).collect())
}
