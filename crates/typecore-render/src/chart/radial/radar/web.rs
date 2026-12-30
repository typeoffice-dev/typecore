//! The web of a radar chart: its rings and spokes, the labels of its value axis and the names of its
//! categories.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `radars`:
//!
//! - a ring is a gridline of the value axis, a closed line through the spokes at every tick but one at
//!   the centre; an axis stating no gridlines draws none;
//! - the spokes are the line of the value axis, drawn where it states one or the category axis states
//!   gridlines, whose own look and that of the category axis' line are drawn nowhere;
//! - neither axis draws tick marks, and `c:tickLblPos` `low` and `high` change nothing;
//! - the first spoke runs straight up and the others follow clockwise, the other way round under a
//!   category axis running `maxMin`.

use std::f64::consts::{PI, TAU};

use typecore_draw::Item;
use typecore_text::drawn::label::Anchor;

use super::value_labels;
use crate::chart::common::axis::{AtSpoke, axis_line, axis_text, major_gridline, minor_gridline};
use crate::chart::context::Chart;
use crate::chart::layout::axes::labels_drawn;
use crate::chart::paint::{closed_line, segment};
use crate::chart::scale::{AxisScale, axis_is_deleted};
use crate::error::RenderError;
use crate::spec::OutlineSpec;

/// How far out on its spoke a category's name stands, in radii of the web.
const NAMES_OUT: f64 = 1.04;

/// What the labels of the value axis keep clear of the first spoke: the width of two digits,
/// whatever the labels are, in Calibri, Arial and Malgun Gothic at 8 to 40 pt.
const LABEL_GAP: &str = "00";

/// The most points a ring is drawn through. A ring through more spokes than that is a circle to a
/// hundredth of a pixel, and a document states as many categories as it likes.
const MAX_RING_POINTS: usize = 720;

/// The spokes of a radar chart about its centre.
#[derive(Debug, Clone, Copy)]
pub(super) struct Web {
    centre: (f64, f64),
    radius: f64,
    spokes: usize,
    anticlockwise: bool,
}

impl Web {
    /// The web of `chart` with `spokes` spokes in the square `plot`.
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        (x, y, w, h): (f64, f64, f64, f64),
        spokes: usize,
    ) -> Self {
        Self {
            centre: (x + w / 2.0, y + h / 2.0),
            radius: w.min(h) / 2.0,
            spokes,
            anticlockwise: chart
                .category_axis
                .as_ref()
                .and_then(|axis| axis.reverse_order)
                == Some(true),
        }
    }

    /// How far the rim stands from the centre, px.
    pub(super) fn radius(&self) -> f64 {
        self.radius
    }

    /// The number of its spokes.
    pub(super) fn count(&self) -> usize {
        self.spokes
    }

    /// The direction of spoke `spoke`, radians clockwise from three o'clock.
    fn angle(&self, spoke: usize) -> f64 {
        let turned = spoke as f64 / self.spokes as f64 * TAU;
        if self.anticlockwise {
            -turned - PI / 2.0
        } else {
            turned - PI / 2.0
        }
    }

    /// The place on spoke `spoke` at `out` radii from the centre, across from the spoke where `out` is
    /// under zero.
    pub(super) fn at(&self, spoke: usize, out: f64) -> (f64, f64) {
        let (angle, out) = (self.angle(spoke), out * self.radius);
        (
            self.centre.0 + out * libm::cos(angle),
            self.centre.1 + out * libm::sin(angle),
        )
    }

    /// The gridlines of the value axis, the minor ones first: a minor one at a major tick is left out
    /// only where the axis draws the major one there.
    pub(super) fn rings(
        &self,
        chart: &Chart<'_, '_>,
        scale: &AxisScale,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(axis) = chart.value_axis.as_ref() else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        if axis.minor_gridlines {
            let line = minor_gridline(chart, Some(axis))?;
            let mut ticks = scale.minor_ticks.clone();
            if !axis.major_gridlines {
                ticks.extend(&scale.ticks);
                ticks.sort_by(f64::total_cmp);
            }
            for tick in ticks {
                out.extend(self.ring(chart, scale.ratio(tick), line.as_ref())?);
            }
        }
        if axis.major_gridlines {
            let line = major_gridline(chart, Some(axis))?;
            for &tick in &scale.ticks {
                out.extend(self.ring(chart, scale.ratio(tick), line.as_ref())?);
            }
        }
        Ok(out)
    }

    /// The ring `out` radii from the centre, none at the centre itself or past the rim.
    fn ring(
        &self,
        chart: &Chart<'_, '_>,
        out: f64,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        if !(0.001..=1.001).contains(&out) {
            return Ok(None);
        }
        let points = self.spokes.min(MAX_RING_POINTS);
        let through: Vec<(f64, f64)> = (0..points)
            .map(|at| self.at(at * self.spokes / points, out))
            .collect();
        let Some(path) = closed_line(&through)? else {
            return Ok(None);
        };
        chart.env.path_item(path, None, line)
    }

    /// The spokes, from the centre to the rim.
    pub(super) fn spokes(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let axis = chart.value_axis.as_ref();
        if axis_is_deleted(axis) {
            return Ok(Vec::new());
        }
        let stated = chart.env.outline(axis.and_then(|axis| axis.line))?;
        let gridded = chart
            .category_axis
            .as_ref()
            .is_some_and(|axis| axis.major_gridlines);
        if stated.is_none() && !gridded {
            return Ok(Vec::new());
        }
        let line = axis_line(chart, stated.as_ref());
        let mut out = Vec::new();
        for spoke in 0..self.spokes {
            let (x, y) = self.at(spoke, 1.0);
            let path = segment(self.centre.0, self.centre.1, x, y)?;
            out.extend(chart.env.path_item(path, None, line.as_ref())?);
        }
        Ok(out)
    }

    /// The labels of the value axis from the centre to the rim, each at the left of the first spoke
    /// with its middle on its tick. A turned one ends at the spoke.
    pub(super) fn value_labels(
        &self,
        chart: &Chart<'_, '_>,
        scale: &AxisScale,
    ) -> Result<Vec<Item>, RenderError> {
        let axis = chart.value_axis.as_ref();
        if !labels_drawn(axis) {
            return Ok(Vec::new());
        }
        let text = axis_text(chart, axis)?;
        let turn = text.turn.filter(|turn| turn.abs() > f64::EPSILON);
        let mut out = Vec::new();
        for (at, label) in value_labels(chart, scale) {
            let (x, y) = self.at(0, at);
            let text = text.in_color(label.color);
            out.extend(if let Some(turn) = turn {
                text.set_beside(chart, (turn, &[label.text.into()]), (x, y), false)?
            } else {
                let place = (x - chart.measure(&text.look, LABEL_GAP), text.centred(y));
                chart.label(&text.look, &label.text, place, Anchor::End, None)?
            });
        }
        Ok(out)
    }

    /// The names of the categories in a frame `frame` px, each at the end of its spoke in the lines the
    /// layout set it in.
    pub(super) fn names(
        &self,
        chart: &Chart<'_, '_>,
        frame: (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        let Some(names) = chart.names else {
            return Ok(Vec::new());
        };
        let text = axis_text(chart, chart.category_axis.as_ref())?;
        let mut out = Vec::new();
        for (spoke, lines) in names.lines.iter().enumerate().take(self.spokes) {
            if lines.iter().any(|line| !line.text.is_empty()) {
                let place = self.at(spoke, NAMES_OUT);
                let side = AtSpoke::of(spoke, self.spokes, self.anticlockwise);
                out.extend(text.set_at_spoke(chart, (names.turn, lines), place, side, frame)?);
            }
        }
        Ok(out)
    }
}
