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

use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item, LineCap, LineJoin, PathItem};

use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::paint::rect_path;
use crate::chart::scale::Rect;
use crate::error::RenderError;
use crate::fill::tight_bounds;

/// A plot or another box at `(x, y, w, h)`, px.
type Plot = (f64, f64, f64, f64);

/// How far past an edge something still lies on it, px.
const ON_THE_EDGE: f64 = 1e-6;

/// How far past its right and its foot a plot shows what its series draw, pt.
const PAST_PT: f64 = 0.75;

/// How far before an edge the cut at it stands, px.
const BEFORE_THE_EDGE: f64 = 0.5;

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
        if lies_in(&item, whole) {
            out.extend(cut(std::mem::take(&mut past), held)?);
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
    /// `items`, the part `suffix` of the point `category` of the series numbered `series`, cut at the edges of
    /// `held` and marked as that part of a chart that is built by parts. The parts of a chart that is not are
    /// cut together, by a [`within`] over all of them.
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

/// Whether nothing `item` draws reaches past the edges of `plot`.
fn lies_in(item: &Item, plot: Plot) -> bool {
    match item {
        Item::Path(path) => holds(plot, path_box(path)),
        Item::Group(group) if group.filter.is_none() && group.transform == Affine::IDENTITY => {
            let cut = group.clip.as_ref();
            cut.is_some_and(|clip| holds(plot, edges(&clip.path, 0.0)))
                || group.items.iter().all(|item| lies_in(item, plot))
        }
        Item::Glyphs(_) | Item::Picture(_) | Item::Group(_) | Item::Warp(_) => false,
    }
}

/// The left, the top, the right and the bottom of what a path paints, px. The corners of a line may
/// reach further out than half its width, as far as its miter limit lets them.
fn path_box(item: &PathItem) -> [f64; 4] {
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
    edges(&item.path, reach)
}

/// The box of `path` grown by `reach`, px.
fn edges(path: &typecore_draw::Path, reach: f64) -> [f64; 4] {
    let tight = tight_bounds(path);
    [
        tight.x - reach,
        tight.y - reach,
        tight.right() + reach,
        tight.bottom() + reach,
    ]
}

/// Whether the box from `left` and `top` to `right` and `bottom` lies in the plot at `(x, y, w, h)`.
fn holds((x, y, w, h): Plot, [left, top, right, bottom]: [f64; 4]) -> bool {
    left >= x - ON_THE_EDGE
        && top >= y - ON_THE_EDGE
        && right <= x + w + ON_THE_EDGE
        && bottom <= y + h + ON_THE_EDGE
}

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{EdgeMode, Item, LineJoin, Paint, PathItem, Stroke};

    use super::{Plot, error_box, series_box, shows, within};
    use crate::chart::common::pt_px;
    use crate::chart::paint::rect_path;
    use crate::chart::scale::Rect;
    use crate::fill::tight_bounds;

    const PLOT: (f64, f64, f64, f64) = (10.0, 20.0, 100.0, 50.0);

    /// The outline of the box at `(x, y, w, h)`, its line `width` px wide.
    fn outline([x, y, w, h]: [f64; 4], width: f64) -> Item {
        let path = rect_path(Rect::new(x, y, w, h)).expect("path");
        let black = Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)));
        let mut line = Stroke::new(black, width).expect("a line");
        line.join = LineJoin::Round;
        Item::Path(PathItem::stroked(path, line))
    }

    /// The outlines of the boxes at `rects`, their line `width` px wide, as the plot shows what its series draw:
    /// 0 for each that is left as it is, and how many each group cut at an edge holds.
    fn shown(rects: &[[f64; 4]], width: f64) -> Vec<usize> {
        let items = rects.iter().map(|rect| outline(*rect, width)).collect();
        within(items, series_box(PLOT))
            .expect("within")
            .iter()
            .map(|item| match item {
                Item::Group(group) => {
                    assert!(group.clip.is_some());
                    group.items.len()
                }
                _ => 0,
            })
            .collect()
    }

    #[test]
    fn what_reaches_past_the_plot_is_cut_at_its_edges_and_the_rest_left_alone() {
        let inside = [11.0, 40.0, 20.0, 29.0];
        let past = [40.0, 10.0, 20.0, 59.0];
        assert_eq!(shown(&[inside], 2.0), [0]);
        // Neighbours are cut together.
        assert_eq!(shown(&[inside, past, past, inside], 2.0), [0, 2, 0]);
        // The pixel a line on the plot's foot, or on its top, ends in may lie past the cut.
        for top in [40.0, 20.0] {
            assert_eq!(shown(&[[40.0, top, 20.0, 30.0]], 0.2), [1]);
        }
        assert!(shown(&[], 2.0).is_empty());
    }

    /// The box `cut` puts round a plot with its sides at `plot`, pt of the page, in whole units of what is drawn
    /// on, `units` of them to a point: each side moved to the last one before it.
    fn held(plot: [f64; 4], cut: impl Fn(Plot) -> Plot, units: f64) -> [f64; 4] {
        let [left, top, right, foot] = plot.map(pt_px);
        let (x, y, w, h) = cut((left, top, right - left, foot - top));
        [x, y, x + w, y + h].map(|px| (px / pt_px(1.0) * units + 1e-6).floor())
    }

    /// The boxes the pages PowerPoint 16.114 saved were cut at, which stand on whole points.
    #[test]
    fn a_page_shows_what_the_series_draw_as_far_as_powerpoint_did() {
        for (plot, series) in [
            ([242.55, 52.65, 542.25, 352.35], [242.0, 52.0, 543.0, 353.0]),
            (
                [276.75, 64.4267, 443.25, 230.9267],
                [276.0, 64.0, 444.0, 231.0],
            ),
            (
                [20.8458, 11.1025, 86.965, 45.2483],
                [20.0, 11.0, 87.0, 45.0],
            ),
            (
                [46.6641, 22.0875, 273.705, 105.2517],
                [46.0, 22.0, 274.0, 106.0],
            ),
            (
                [342.8917, 152.9917, 441.9083, 252.0083],
                [342.0, 152.0, 442.0, 252.0],
            ),
            ([47.0, 47.0, 673.0, 358.0], [47.0, 47.0, 673.0, 358.0]),
            ([47.2, 47.2, 673.65, 358.65], [47.0, 47.0, 674.0, 359.0]),
        ] {
            assert_eq!(held(plot, series_box, 1.0), series, "{plot:?}");
        }
        for (plot, across, errors) in [
            (
                [47.2, 47.2, 673.65, 358.65],
                false,
                [47.0, 47.0, 674.0, 358.0],
            ),
            (
                [58.88, 47.0, 663.875, 329.112],
                true,
                [58.0, 47.0, 663.0, 329.0],
            ),
            (
                [54.318, 51.983, 668.438, 329.112],
                true,
                [54.0, 51.0, 668.0, 329.0],
            ),
            (
                [54.318, 51.983, 668.438, 329.112],
                false,
                [54.0, 51.0, 669.0, 329.0],
            ),
        ] {
            let cut = |plot| error_box(plot, across);
            assert_eq!(held(plot, cut, 1.0), errors, "{plot:?}");
        }
    }

    /// The pictures PowerPoint 16.114 saved of charts with a plot 626 pt wide and 311 high that stood `past` a
    /// whole point beside 11 were drawn at 330 pixels to the inch: the edges at which they cut the series, the
    /// foot of the error bars that run up and the right of the trendlines.
    #[test]
    fn a_picture_shows_what_the_series_draw_as_far_as_powerpoint_did() {
        for (past, series, foot, right) in [
            (0.0, [50.0, 50.0, 2923.0, 1479.0], 1475.0, 2919.0),
            (0.15, [51.0, 51.0, 2923.0, 1479.0], 1476.0, 2920.0),
            (0.25, [51.0, 51.0, 2924.0, 1480.0], 1476.0, 2920.0),
            (0.6, [53.0, 53.0, 2925.0, 1482.0], 1478.0, 2922.0),
        ] {
            let plot = [11.0, 11.0, 637.0, 322.0].map(|at| at + past);
            let cut = |edges: fn(Plot) -> Plot| held(plot, edges, 330.0 / 72.0);
            assert_eq!(cut(series_box), series, "{past}");
            assert_eq!(cut(|plot| error_box(plot, false))[3], foot, "{past}");
            assert_eq!(cut(|plot| plot)[2], right, "{past}");
        }
    }

    /// On a page of 96 pixels to the inch a cut drawn on the nearest whole pixel stands at the last one before
    /// the edge it is for.
    #[test]
    fn a_cut_stands_on_the_pixels_powerpoint_cuts_at() {
        for past in [0.0, 0.2, 0.4, 0.6, 0.8] {
            let plot = (10.0 + past, 20.0 + past, 100.0, 50.0);
            let wide = outline([0.0, 0.0, 200.0, 100.0], 1.0);
            let items = within(vec![wide], series_box(plot)).expect("within");
            let [Item::Group(group)] = &items[..] else {
                panic!("{items:?}");
            };
            let clip = group.clip.as_ref().expect("a cut");
            assert_eq!(clip.edges, EdgeMode::Crisp);
            let at = tight_bounds(&clip.path);
            let pixels = [at.x, at.y, at.right(), at.bottom()].map(|px| (px + 0.5).floor());
            assert_eq!(pixels, [10.0, 20.0, 111.0, 71.0], "{past}");
        }
    }

    #[test]
    fn the_marker_of_a_point_on_an_edge_is_shown_and_of_one_past_it_not() {
        assert!(shows(PLOT, (10.0, 70.0)) && shows(PLOT, (110.0, 20.0)));
        assert!(!shows(PLOT, (9.9, 40.0)) && !shows(PLOT, (50.0, 70.1)));
        assert!(!shows(PLOT, (f64::NAN, 40.0)));
    }
}
