//! What the plot of a chart shows of what its series draw.
//!
//! PowerPoint 16.114 cuts everything its series draw, a glow and a shadow with it, at the left and the top of
//! the plot and 0.75 pt past its right and its foot: the lines, the areas, the bars with their outlines, the
//! error bars, and what stands between the series. What it draws on moves each of these edges to the last whole
//! unit before it, which are the pixels of a picture and the points of a page. An error bar is cut at the edge
//! itself in the direction it runs along, a trendline at all four. A marker is drawn whole where its point
//! stands in the plot, on its edges too, and not at all where the point does not. Labels, axes and gridlines are
//! cut by the chart's frame alone (`testing/powerpoint-probes/chart-drawing`, `layers`, `scatters` and
//! `errors`).
//!
//! A drawing does not know the pixels it is drawn on. Each cut therefore stands half a pixel of a page 96 to
//! the inch before its edge and is drawn on the nearest whole one, which on such a page is the pixel
//! PowerPoint cuts at. On finer ones too it falls nowhere past the edge and less than such a pixel before it.

use std::mem;
use std::slice;

use typecore_draw::{
    Clip, EdgeMode, FillRule, Group, Item, LineCap, LineJoin, PathItem, Rect as Bounds,
};

use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::paint::rect_path;
use crate::chart::scale::Rect;
use crate::effects::items_bbox;
use crate::error::RenderError;
use crate::fill::tight_bounds;

/// A plot or another box at `(x, y, w, h)`, px.
type Plot = (f64, f64, f64, f64);

/// How far past an edge something still lies on it, px.
const ON_THE_EDGE: f64 = 1e-6;

/// How far past its right and its foot a plot shows what its series draw, pt.
const PAST_PT: f64 = 0.75;

/// How far before an edge the cut at it stands, px.
pub(crate) const BEFORE_THE_EDGE: f64 = 0.5;

/// The box at whose edges the plot at `(x, y, w, h)` cuts what its series draw, px.
pub(crate) fn series_box((x, y, w, h): Plot) -> Plot {
    (x, y, w + pt_px(PAST_PT), h + pt_px(PAST_PT))
}

/// The box at whose edges the plot at `(x, y, w, h)` cuts the error bars that run `across` it or up it, px.
pub(crate) fn error_box((x, y, w, h): Plot, across: bool) -> Plot {
    let (_, _, wide, high) = series_box((x, y, w, h));
    if across {
        (x, y, w, high)
    } else {
        (x, y, wide, h)
    }
}

/// Where what is cut at the edges of the box at `(x, y, w, h)` is cut before the pixels are known, px.
pub(crate) fn cut_box((x, y, w, h): Plot) -> Plot {
    (x - BEFORE_THE_EDGE, y - BEFORE_THE_EDGE, w, h)
}

/// What is left of the box at `(x, y, w, h)` where no cut at its edges falls, whatever the pixels are, px.
fn uncut((x, y, w, h): Plot) -> Plot {
    (x, y, w - 2.0 * BEFORE_THE_EDGE, h - 2.0 * BEFORE_THE_EDGE)
}

/// `items`, those a cut at the edges of `held` may reach in a group that is cut there ([`cut_box`]).
pub(crate) fn within(items: Vec<Item>, held: Plot) -> Result<Vec<Item>, RenderError> {
    let (whole, held) = (uncut(held), cut_box(held));
    let mut out = Vec::with_capacity(items.len());
    let mut past = Vec::new();
    for item in items {
        if reach(&item).is_none_or(|reach| holds(whole, reach)) {
            out.extend(cut(mem::take(&mut past), held)?);
            out.push(item);
        } else {
            past.push(item);
        }
    }
    out.extend(cut(past, held)?);
    Ok(out)
}

/// `items` in a group that the edges of the box at `(x, y, w, h)` cut on whole pixels, none for none.
fn cut(items: Vec<Item>, (x, y, w, h): Plot) -> Result<Option<Item>, RenderError> {
    if items.is_empty() {
        return Ok(None);
    }
    let mut group = Group::new(items);
    group.clip = Some(Clip {
        path: rect_path(Rect::new(x, y, w, h))?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Crisp,
    });
    Ok(Some(Item::Group(group)))
}

/// Whether the plot at `(x, y, w, h)` shows the marker of a point at `(px, py)`.
pub(crate) fn shows((x, y, w, h): Plot, (px, py): (f64, f64)) -> bool {
    let inside = |at: f64, from: f64, size: f64| {
        (from - ON_THE_EDGE..=from + size + ON_THE_EDGE).contains(&at)
    };
    inside(px, x, w) && inside(py, y, h)
}

impl Chart<'_, '_> {
    /// `items`, what [`Self::mark_within`] gave of the parts of some series, cut together at the edges of
    /// `held`. Each part of a chart that is built by parts has its own cut, which moves with it.
    pub(crate) fn within(&self, items: Vec<Item>, held: Plot) -> Result<Vec<Item>, RenderError> {
        if self.env.marks.is_some() {
            return Ok(items);
        }
        within(items, held)
    }

    /// `items`, what the chart draws between the fill and the border of its frame `w` by `h` px, cut at the
    /// frame: a shadow, a marker as large as its picture, a turned name. Each part of a chart that is built by
    /// parts has its own cut, which moves with it.
    pub(crate) fn within_frame(
        &self,
        items: Vec<Item>,
        (w, h): (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        let frame = (0.0, 0.0, w, h);
        if self.env.marks.is_none() {
            return within(items, frame);
        }
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match item {
                Item::Group(mut part) if part.key.is_some() => {
                    part.items = within(mem::take(&mut part.items), frame)?;
                    out.push(Item::Group(part));
                }
                item => out.extend(within(vec![item], frame)?),
            }
        }
        Ok(out)
    }

    /// `items`, the part `suffix` of the point `category` of the series numbered `series`, cut at the edges of
    /// `held` and marked as that part of a chart that is built by parts. The parts of a chart that is not are
    /// cut together, by [`Self::within`].
    pub(crate) fn mark_within(
        &self,
        (series, category, suffix): (usize, Option<usize>, &str),
        items: Vec<Item>,
        held: Plot,
    ) -> Result<Vec<Item>, RenderError> {
        if self.env.marks.is_none() {
            return Ok(items);
        }
        self.env
            .mark(series, category, suffix, within(items, held)?)
    }
}

/// The box nothing that `item` draws reaches past, px; `None` where it draws nothing.
fn reach(item: &Item) -> Option<Bounds> {
    let group = match item {
        Item::Path(path) => return Some(path_box(path)),
        Item::Group(group) => group,
        Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => {
            return items_bbox(slice::from_ref(item));
        }
    };
    let drawn = match &group.filter {
        Some(filter) => Some(filter.region()),
        None => group.items.iter().filter_map(reach).reduce(Bounds::union),
    };
    let shown = match (&group.clip, drawn) {
        (Some(clip), Some(drawn)) => shared(drawn, tight_bounds(&clip.path)),
        (_, drawn) => drawn,
    };
    shown.map(|shown| group.transform.covering(shown))
}

/// The box `a` and `b` have in common, `None` for none.
fn shared(a: Bounds, b: Bounds) -> Option<Bounds> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, foot) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (left <= right && top <= foot).then(|| Bounds::new(left, top, right - left, foot - top))
}

/// The box of what a path paints, px. The corners of a line may reach further out than half its width, as far
/// as its miter limit lets them.
fn path_box(item: &PathItem) -> Bounds {
    let reach = item.stroke.as_ref().map_or(0.0, |stroke| {
        let corners = if stroke.join == LineJoin::Miter {
            stroke.miter_limit()
        } else {
            1.0
        };
        let ends = if stroke.cap == LineCap::Square {
            std::f64::consts::SQRT_2
        } else {
            1.0
        };
        stroke.width() / 2.0 * corners.max(ends)
    });
    let path = tight_bounds(&item.path);
    Bounds::new(
        path.x - reach,
        path.y - reach,
        path.width + 2.0 * reach,
        path.height + 2.0 * reach,
    )
}

/// Whether `held` lies in the plot at `(x, y, w, h)`.
fn holds((x, y, w, h): Plot, held: Bounds) -> bool {
    held.x >= x - ON_THE_EDGE
        && held.y >= y - ON_THE_EDGE
        && held.right() <= x + w + ON_THE_EDGE
        && held.bottom() <= y + h + ON_THE_EDGE
}

#[cfg(test)]
mod tests;
