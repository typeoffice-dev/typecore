//! 3D charts: a chart whose kind is a 3D one (`c:bar3DChart` and its siblings) drawn as a
//! box seen from the view its `c:view3D` states ([`space`]), its series built of flat faces
//! each ([`faces`]) lit by the way it faces ([`light`]), drawn back to front, with the walls, the floor,
//! the gridlines on them and the axes the box carries.
//!
//! PowerPoint 16.114 for Mac draws the plot of a 3D chart into its PDF as one 300 dpi
//! picture (`testing/powerpoint-probes/chart-3d`); this draws the same plot as vector faces.
//! Every 3D kind is drawn so, and the flat surface chart too, a surface seen from the top.

mod axes;
mod bars;
mod crossing;
mod faces;
mod labels;
mod lean;
mod light;
mod lines;
mod picture;
mod pie;
mod plot;
mod series;
mod shapes;
mod sides;
mod space;
mod surface;
#[cfg(test)]
mod tests;
mod walls;

pub(crate) use bars::bar_chart;
pub(crate) use lean::{Lean, Way};
pub(crate) use pie::pie_chart;
pub(crate) use plot::{Leans, leans, scale_room};
pub(crate) use series::{Kind, line_or_area_chart};
pub(crate) use space::unseen;
pub(crate) use surface::surface_chart;

/// What a 3D chart of a kind not yet drawn in 3D approximates: it is drawn as its flat kind.
pub(crate) const FLAT_3D: &str = "a 3D chart, drawn as its flat kind";
