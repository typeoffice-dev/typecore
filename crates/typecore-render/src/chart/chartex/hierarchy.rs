//! The extended charts drawn from a category hierarchy: treemap and sunburst.

use std::collections::HashMap;
use std::f64::consts::PI;

use slideglance_draw::Item;
use slideglance_draw::Path;
use slideglance_draw::kurbo::{Arc, BezPath, Point as KPoint, Vec2};
use typecore_model::chartex::{ChartExSeries, ParentLabelLayout, SeriesLayout, SeriesPoints};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;

use super::MAX_LEAVES;
use super::look::{Area, LegendEntry, Look, PX_PER_PT, ascent, centred_baseline, line_height};
use super::squarify::squarify;
use crate::chart::common::value_text;
use crate::error::RenderError;
use crate::spec::FillSpec;

/// A node of the category hierarchy: its name, its total, the colour slot of its top-level
/// ancestor and its children (leaves have none).
#[derive(Debug)]
pub(super) struct Node {
    pub name: String,
    pub value: f64,
    pub slot: usize,
    /// The point index of a leaf, for its own fill and label.
    pub point: Option<usize>,
    pub children: Vec<Node>,
    /// Where each non-leaf child is in `children`, by name, so the walk that builds the tree
    /// finds a branch without searching its siblings.
    child_at: HashMap<String, usize>,
}

/// The hierarchy the series' category levels describe, top level first, children in the
/// order the points first name them. A point's empty parent level is skipped, so a ragged
/// hierarchy hangs its shorter branches from the nearest level they name.
///
/// At most [`MAX_LEAVES`] points are read, the largest by value, and a series reads at most
/// `MAX_LEVELS` category levels, so the tree is at most that deep and that wide however
/// much the document states.
pub(super) fn hierarchy(points: &SeriesPoints) -> Vec<Node> {
    let value_of = |i: usize| points.value(i).unwrap_or(0.0);
    let mut kept: Vec<usize> = (0..points.len()).filter(|&i| value_of(i) > 0.0).collect();
    if kept.len() > MAX_LEAVES {
        kept.sort_by(|&a, &b| value_of(b).total_cmp(&value_of(a)).then(a.cmp(&b)));
        kept.truncate(MAX_LEAVES);
        kept.sort_unstable();
    }
    let mut roots: Vec<Node> = Vec::new();
    let mut root_at: HashMap<String, usize> = HashMap::new();
    for i in kept {
        let value = value_of(i);
        let mut path: Vec<&str> = points
            .levels
            .iter()
            .rev()
            .filter_map(|level| level.get(i).map(String::as_str))
            .filter(|name| !name.is_empty())
            .collect();
        if path.is_empty() {
            path.push("");
        }
        let mut level = &mut roots;
        let mut level_at = &mut root_at;
        let last = path.len() - 1;
        for (depth, name) in path.iter().enumerate() {
            let position = if depth == last {
                None
            } else {
                level_at.get(*name).copied()
            };
            let index = match position {
                Some(index) => index,
                None => {
                    let slot = level.len();
                    if depth != last {
                        level_at.insert((*name).to_owned(), slot);
                    }
                    level.push(Node {
                        name: (*name).to_owned(),
                        value: 0.0,
                        slot,
                        point: (depth == last).then_some(i),
                        children: Vec::new(),
                        child_at: HashMap::new(),
                    });
                    slot
                }
            };
            let Some(node) = level.get_mut(index) else {
                break;
            };
            node.value += value;
            level = &mut node.children;
            level_at = &mut node.child_at;
        }
    }
    for (slot, root) in roots.iter_mut().enumerate() {
        set_slot(root, slot);
    }
    roots
}

fn set_slot(node: &mut Node, slot: usize) {
    node.slot = slot;
    for child in &mut node.children {
        set_slot(child, slot);
    }
}

fn sort_largest_first(nodes: &mut [Node]) {
    nodes.sort_by(|a, b| b.value.total_cmp(&a.value));
    for node in nodes {
        sort_largest_first(&mut node.children);
    }
}

/// The point a node is built with in a chart build: its own, or for a branch the first point
/// under it.
fn first_point(node: &Node) -> Option<usize> {
    node.point
        .or_else(|| node.children.iter().filter_map(first_point).min())
}

fn depth_of(node: &Node) -> usize {
    1 + node.children.iter().map(depth_of).max().unwrap_or(0)
}

/// What a treemap's tiles or a sunburst's segments are drawn with.
struct Leaves<'s, 'a> {
    series: &'s ChartExSeries<'a>,
    look: TextLook,
    size: f64,
}

impl Look<'_, '_, '_> {
    fn legend_entries(&self, roots: &[Node]) -> Vec<LegendEntry> {
        roots
            .iter()
            .map(|n| LegendEntry {
                fill: FillSpec::Solid(self.accent(n.slot)),
                text: n.name.clone(),
            })
            .collect()
    }

    /// What a hierarchy series' leaves are labelled with.
    fn leaves<'s, 'a>(&self, series: &'s ChartExSeries<'a>) -> Result<Leaves<'s, 'a>, RenderError> {
        let body = series
            .data_labels
            .as_ref()
            .and_then(|l| l.format.text_properties);
        let look = self.label_look(body)?;
        let size = look.size_pt * PX_PER_PT;
        Ok(Leaves { series, look, size })
    }

    /// The fill of `node`: a leaf's own, else its top-level category's accent.
    fn node_fill(&self, leaves: &Leaves<'_, '_>, node: &Node) -> Result<FillSpec, RenderError> {
        let look = node
            .point
            .map_or(leaves.series.look, |p| leaves.series.look_of(p));
        self.fill_of(&look, self.accent(node.slot))
    }

    /// A treemap: the hierarchy squarified into the plot, each level's nodes largest
    /// first.
    ///
    /// Measured on `sales-dashboard#1`: tiles are filled by their top-level category's
    /// accent and outlined in `bg1`; a banner parent label takes a 29.4 px strip at the top
    /// of its tile with its name 4.9 px in and its baseline 18.2 px down; a leaf's label
    /// sits 5.1 px in from the tile's left and its baseline 7.8 px above the tile's bottom,
    /// in the label grey.
    pub fn treemap(&self, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        let Some(series) = self.data.series_of(&SeriesLayout::Treemap) else {
            return Ok(out);
        };
        let mut roots = hierarchy(&series.points);
        out.extend(self.legend(area, &self.legend_entries(&roots))?);
        let layout = series
            .layout_properties
            .parent_label_layout
            .clone()
            .unwrap_or(ParentLabelLayout::Overlapping);
        let leaves = self.leaves(series)?;
        sort_largest_first(&mut roots);
        let mut labels = Vec::new();
        self.tiles(&leaves, &layout, &roots, *area, &mut out, &mut labels)?;
        out.extend(labels);
        Ok(out)
    }

    fn tiles(
        &self,
        leaves: &Leaves<'_, '_>,
        layout: &ParentLabelLayout,
        nodes: &[Node],
        rect: Area,
        out: &mut Vec<Item>,
        labels: &mut Vec<Item>,
    ) -> Result<(), RenderError> {
        let values: Vec<f64> = nodes.iter().map(|n| n.value).collect();
        let line = self.outline_of(&leaves.series.look)?;
        for (node, tile) in nodes.iter().zip(squarify(&values, rect)) {
            if node.children.is_empty() {
                let fill = self.node_fill(leaves, node)?;
                let drawn = self.rect((tile.x, tile.y, tile.w, tile.h), &fill, line.as_ref())?;
                out.extend(
                    self.env
                        .mark(0, node.point, "", drawn.into_iter().collect())?,
                );
                if let Some(text) = self.leaf_label(leaves, node) {
                    let label = self.text(
                        &leaves.look,
                        &text,
                        (tile.x + 5.1, tile.bottom() - 7.8),
                        Anchor::Start,
                    )?;
                    labels.extend(self.env.mark(
                        0,
                        node.point,
                        "l",
                        label.into_iter().collect(),
                    )?);
                }
                continue;
            }
            let mut inner = tile;
            let at = (tile.x + 4.9, tile.y + 8.2 + ascent(leaves.size));
            match layout {
                ParentLabelLayout::Banner => {
                    let label = self.text(&leaves.look, &node.name, at, Anchor::Start)?;
                    labels.extend(self.env.mark(
                        0,
                        first_point(node),
                        "p",
                        label.into_iter().collect(),
                    )?);
                    inner.cut_top(line_height(leaves.size) + 16.5);
                }
                ParentLabelLayout::Overlapping => {
                    // Drawn after the tiles, over them.
                    let mut look = leaves.look.clone();
                    look.size_pt *= 1.4;
                    look.color = self.background();
                    let label = self.text(&look, &node.name, at, Anchor::Start)?;
                    labels.extend(self.env.mark(
                        0,
                        first_point(node),
                        "p",
                        label.into_iter().collect(),
                    )?);
                }
                ParentLabelLayout::None | ParentLabelLayout::Unknown(_) => {}
            }
            self.tiles(leaves, layout, &node.children, inner, out, labels)?;
        }
        Ok(())
    }

    /// The label a leaf shows: its category and value as the series' data labels choose,
    /// joined by their separator (", " unless stated); `None` for a series stating no data
    /// labels, or labels showing neither.
    fn leaf_label(&self, leaves: &Leaves<'_, '_>, node: &Node) -> Option<String> {
        let labels = leaves.series.data_labels.as_ref()?;
        let own = node.point.and_then(|p| labels.points.get(&p));
        let visibility = own
            .and_then(|f| f.visibility)
            .or(labels.format.visibility)
            .unwrap_or_default();
        let separator = own
            .and_then(|f| f.separator.clone())
            .or_else(|| labels.format.separator.clone())
            .unwrap_or_else(|| ", ".to_owned());
        let mut parts = Vec::new();
        if visibility.category_name != Some(false) {
            parts.push(node.name.clone());
        }
        if visibility.value == Some(true) {
            // The labels' own `cx:numFmt` first, as a column's and a box's take it
            // (`columns::label_code`); not read on a hierarchy.
            let code = own
                .and_then(|f| f.format_code.as_deref())
                .or(labels.format.format_code.as_deref())
                .or(leaves.series.points.format_code.as_deref());
            parts.push(value_text(node.value, code));
        }
        (!parts.is_empty()).then(|| parts.join(&separator))
    }

    /// A sunburst: the hierarchy as rings around an empty centre, the top level innermost,
    /// each ring and the centre equally thick, segments clockwise from twelve o'clock in
    /// the order the points name them.
    ///
    /// Measured on `sales-dashboard#1`: the chart is a circle as wide as the plot's shorter
    /// side, centred in it; with two levels the inner ring ends at two thirds of the radius
    /// and the centre is a third; segments are filled by their top-level category's accent
    /// and outlined in `bg1`, labels are `bg1`.
    pub fn sunburst(&self, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        let Some(series) = self.data.series_of(&SeriesLayout::Sunburst) else {
            return Ok(out);
        };
        let roots = hierarchy(&series.points);
        out.extend(self.legend(area, &self.legend_entries(&roots))?);
        let total: f64 = roots.iter().map(|n| n.value).sum();
        if total <= 0.0 {
            return Ok(out);
        }
        let depth = roots.iter().map(depth_of).max().unwrap_or(1);
        let radius = area.w.min(area.h) / 2.0;
        let mut leaves = self.leaves(series)?;
        leaves.look.color = self.background();
        let rings = Rings {
            center: (area.x + area.w / 2.0, area.y + area.h / 2.0),
            ring: radius / (depth as f64 + 1.0),
        };
        let mut labels = Vec::new();
        let mut angle = 0.0;
        for node in &roots {
            let sweep = node.value / total * 2.0 * PI;
            self.segment(
                &leaves,
                &rings,
                node,
                0,
                (angle, sweep),
                &mut out,
                &mut labels,
            )?;
            angle += sweep;
        }
        out.extend(labels);
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn segment(
        &self,
        leaves: &Leaves<'_, '_>,
        rings: &Rings,
        node: &Node,
        level: usize,
        (start, sweep): (f64, f64),
        out: &mut Vec<Item>,
        labels: &mut Vec<Item>,
    ) -> Result<(), RenderError> {
        let inner = rings.ring * (level as f64 + 1.0);
        let outer = inner + rings.ring;
        let fill = if node.children.is_empty() {
            self.node_fill(leaves, node)?
        } else {
            FillSpec::Solid(self.accent(node.slot))
        };
        let line = self.outline_of(&leaves.series.look)?;
        let path = annulus(rings.center, inner, outer, start, sweep)?;
        let drawn = self.env.path_item(path, Some(&fill), line.as_ref())?;
        let point = first_point(node);
        let suffix = if node.children.is_empty() { "" } else { "p" };
        out.extend(
            self.env
                .mark(0, point, suffix, drawn.into_iter().collect())?,
        );
        let text = if node.children.is_empty() {
            self.leaf_label(leaves, node)
        } else {
            Some(node.name.clone())
        };
        if let Some(text) = text {
            let (x, y) = polar(
                rings.center,
                f64::midpoint(inner, outer),
                start + sweep / 2.0,
            );
            let label = self.text(
                &leaves.look,
                &text,
                (x, centred_baseline(y, leaves.size)),
                Anchor::Middle,
            )?;
            let suffix = if node.children.is_empty() { "l" } else { "pl" };
            labels.extend(
                self.env
                    .mark(0, point, suffix, label.into_iter().collect())?,
            );
        }
        let total: f64 = node.children.iter().map(|c| c.value).sum();
        if total <= 0.0 {
            return Ok(());
        }
        let mut angle = start;
        for child in &node.children {
            let child_sweep = child.value / total * sweep;
            self.segment(
                leaves,
                rings,
                child,
                level + 1,
                (angle, child_sweep),
                out,
                labels,
            )?;
            angle += child_sweep;
        }
        Ok(())
    }
}

/// Where a sunburst's rings stand: their centre and the thickness of each.
struct Rings {
    center: (f64, f64),
    ring: f64,
}

/// The point at `radius` from `center`, `angle` radians clockwise from twelve o'clock.
fn polar(center: (f64, f64), radius: f64, angle: f64) -> (f64, f64) {
    (
        center.0 + radius * libm::sin(angle),
        center.1 - radius * libm::cos(angle),
    )
}

/// A ring segment from `start` through `sweep` radians clockwise from twelve o'clock,
/// between `inner` and `outer` radii about `center`; a full turn is drawn in two halves.
fn annulus(
    center: (f64, f64),
    inner: f64,
    outer: f64,
    start: f64,
    sweep: f64,
) -> Result<Path, RenderError> {
    let mut path = BezPath::new();
    let halves = if sweep >= 2.0 * PI - 1e-9 {
        vec![(start, PI), (start + PI, PI)]
    } else {
        vec![(start, sweep)]
    };
    let c = KPoint::new(center.0, center.1);
    for (from, turn) in halves {
        // kurbo measures angles from the x axis toward y (down the page), so twelve o'clock
        // clockwise is `angle - PI / 2`.
        let a0 = from - PI / 2.0;
        let (ox, oy) = polar(center, outer, from);
        let (ix, iy) = polar(center, inner, from + turn);
        path.move_to((ox, oy));
        let outer_arc = Arc::new(c, Vec2::new(outer, outer), a0, turn, 0.0);
        outer_arc.to_cubic_beziers(0.1, |p1, p2, p| path.curve_to(p1, p2, p));
        path.line_to((ix, iy));
        let inner_arc = Arc::new(c, Vec2::new(inner, inner), a0 + turn, -turn, 0.0);
        inner_arc.to_cubic_beziers(0.1, |p1, p2, p| path.curve_to(p1, p2, p));
        path.close_path();
    }
    Ok(Path::from_kurbo(&path)?)
}
