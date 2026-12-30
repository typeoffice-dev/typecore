//! Extended charts (`cx:chartSpace` parts): waterfall, treemap, sunburst, histogram,
//! Pareto, box and whisker and funnel, drawn from the part's own caches the way PowerPoint
//! draws them (SlideGlance 1's `chart/chartex`, ported from SVG strings).
//!
//! The chart is read into the values it draws by `typecore_model::chartex`. Its fills
//! and lines are read with the page's palette, and its text is measured and drawn by the
//! measurer the page's text is drawn with, as a classic chart's is.
//!
//! The measurements cited were read by SlideGlance 1 from PowerPoint 16.113 for Mac's PDF
//! export of its `chartex.pptx` probe (one chart per slide, cited as `chartex#N`) and of the
//! field-corpus deck `usecases/sales-dashboard.pptx` slide 1, six charts with no `cx:spPr`
//! anywhere, so every colour, line and size is the chart's own default.
//! The axis titles, units labels, tick marks, gridlines, boxes, alignments, label positions
//! and format indexes cite `chartex-drawing`: PowerPoint 16.114 for Mac's PDF of
//! `testing/powerpoint-probes/chartex-drawing`.
//!
//! A region map is drawn from the picture of it PowerPoint saves in the frame's
//! `mc:Fallback`, where the document holds one: PowerPoint draws the map from geography its
//! Bing geospatial service returns, which a document carries only as a cache (`cx:geoCache`),
//! and the Bing Maps terms of use forbid storing, redistributing or extracting that content
//! ([`REGION_MAP`]). A frame without that picture is reported, not drawn.

mod axes;
mod box_labels;
mod boxes;
mod columns;
mod hierarchy;
mod histogram;
mod legend;
mod lines;
mod look;
mod squarify;
#[cfg(test)]
mod tests;

use typecore_color::ResolvedColor;
use typecore_draw::{Group, Item, NodeKey};
use typecore_font::{AdvanceGrid, ChosenFaces};
use typecore_model::chartex::{
    ChartExData, ChartExKind, palette as chartex_palette, read, stated_points,
};
use typecore_model::element::ElementView;
use typecore_model::relationship::RelTarget;
use typecore_model::schema::a;
use typecore_text::applied::script_fonts;
use typecore_text::chart::ChartTheme;

use self::look::{Area, Look, PAD_BOTTOM, PAD_LEFT, PAD_RIGHT, PAD_TOP};
use super::common::numbers::Numbers;
use super::context::Env;
use super::style::StyleLook;
use super::{
    CHART_PAST_PAGE, background_runs, chart_env, chart_measurer, chosen_fonts, takes_points,
};
use crate::error::RenderError;
use crate::frame_content::fallback;
use crate::picture;
use crate::renderer::{Part, Place, Renderer};
use crate::transform::Frame;

/// Why an extended chart is not drawn: its frame names a part the document does not hold.
pub(crate) const CHARTEX_PART_MISSING: &str = "an extended chart whose part is not in the document";
/// Why an extended chart is not drawn: it has no series of a layout the schema lists.
const NO_SERIES: &str = "an extended chart with no series of a known layout";
/// Why a region map is not drawn. PowerPoint 16.114 draws a region map from geography its
/// Bing geospatial service returns, and the Bing Maps terms of use
/// forbid storing, redistributing or extracting that content (sections 5(n), 5(k) and 2(c)),
/// so no map data ships and the boundaries a document caches are not redrawn.
pub(crate) const REGION_MAP: &str = "a region map (its geography is Bing Maps content, which the Bing Maps terms forbid storing or redistributing)";
/// What a region map drawn from its frame's fallback picture approximates, for the reason
/// [`REGION_MAP`] gives.
pub(crate) const REGION_MAP_PICTURE: &str = "a region map, drawn from the picture PowerPoint saved of it (its geography is Bing Maps content, which the Bing Maps terms forbid storing or redistributing)";

/// The most bars, columns, bands and box groups one chart draws, one band to a point. A
/// page is some thousand px wide, so bands past this are narrower than a pixel and only
/// grow the drawing.
const MAX_BARS: usize = 2000;
/// The most outlier and inner-point dots one box and whisker chart draws.
const MAX_DOTS: usize = 5000;
/// The most data labels one box and whisker chart draws: each is a text measured and drawn.
const MAX_LABELS: usize = 5000;
/// The most series one box and whisker chart draws side by side: each takes a share of
/// every category's band, so a hundredth is a sliver.
const MAX_SERIES: usize = 64;
/// The most leaves one treemap or sunburst draws, the largest by value. A tile or segment
/// of the thousandth part of a page is under a pixel, and every leaf is a node of the tree
/// that is laid out and walked.
const MAX_LEAVES: usize = 5000;

/// The relationship id of the extended chart part a graphic frame shows, where it shows
/// one.
fn chartex_rel(graphic: Option<&a::GraphicalObject>) -> Option<&str> {
    graphic
        .and_then(|g| g.graphic_data.as_deref())
        .into_iter()
        .flat_map(|d| &d.content)
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::ChartEx(id) => id.r_id.as_deref(),
            _ => None,
        })
}

/// A graphic frame showing an extended chart, drawn: `None` where the frame shows none,
/// which the caller handles; `Some(None)` where it shows one that draws nothing.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    frame: &ElementView<'a>,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    let Some(id) = chartex_rel(frame.graphic) else {
        return Ok(None);
    };
    let Some(xfrm) = part.inheritance().frame(frame)? else {
        return Ok(Some(None));
    };
    let index = part
        .rels
        .iter()
        .find(|rel| rel.id == id)
        .and_then(|rel| match rel.target {
            RelTarget::ExtendedChart(i) => Some(i),
            _ => None,
        });
    let resources = r.resources;
    let Some(extended) = index.and_then(|i| resources.extended_chart(i)) else {
        r.not_drawn(key, CHARTEX_PART_MISSING)?;
        return Ok(Some(None));
    };
    if r.points.left() == 0 || !takes_points(r, stated_points(&extended.chart)) {
        r.not_drawn(key, CHART_PAST_PAGE)?;
        return Ok(Some(None));
    }
    let schemes = part
        .inheritance()
        .theme()
        .overridden(extended.theme_override.as_ref());
    let Some(data) = read(&schemes, &extended.chart)? else {
        r.not_drawn(key, NO_SERIES)?;
        return Ok(Some(None));
    };
    let kind = match data.kind() {
        Some(ChartExKind::RegionMap) => {
            let Some(picture) = fallback(r, frame) else {
                r.not_drawn(key, REGION_MAP)?;
                return Ok(Some(None));
            };
            r.approximated(key, REGION_MAP_PICTURE);
            return picture::draw(r, part, place, &picture, key).map(Some);
        }
        Some(kind) => kind,
        None => {
            r.not_drawn(key, NO_SERIES)?;
            return Ok(Some(None));
        }
    };
    let box_frame = Frame::of(xfrm.value);
    let theme = ChartTheme {
        minor_face: data.theme.minor_font.clone(),
        minor_ea_face: data.theme.minor_font_ea.clone(),
        text_color: ResolvedColor::opaque(data.theme.text),
        lang: None,
        space_size_pt: None,
    };
    let script = script_fonts(&schemes);
    let fonts = r.text.as_ref().map(|t| t.fonts);
    let chosen = fonts.map(|f| ChosenFaces::of(f.resolver, look::chosen_faces(&schemes, &data)));
    let fonts = chosen_fonts(fonts, chosen.as_ref());
    let measurer = chart_measurer(fonts, &script, AdvanceGrid::Eighths);
    let palette = chartex_palette(&schemes, &extended.chart)?;
    let marks = r.graphic_parts.then(|| key.to_owned());
    let numbers = Numbers::extended(r.default_language);
    let mut env = chart_env(
        r,
        palette,
        schemes,
        &extended.rels,
        StyleLook::default(),
        theme,
        measurer.as_ref(),
    );
    env.marks = marks;
    env.numbers = numbers;
    let mut items = chart_items(&env, &data, kind, (box_frame.w, box_frame.h))?;
    let sink = env.sink.into_inner();
    let (notes, mut parts) = (sink.notes, sink.parts);
    r.notes(key, notes)?;
    if r.graphic_parts {
        let mut runs = 0;
        items = background_runs(items, key, &mut runs, &mut parts)?;
        r.part_boxes.extend(parts);
    }
    let mut group = Group::new(items);
    group.transform = box_frame.affine();
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, &frame.non_visual, part);
    Ok(Some(Some(Item::Group(group))))
}

/// Everything `data`, a chart of `kind`, draws in its frame `w` by `h` px, in the frame's
/// own coordinates: the chart space, the title, then the chart's legend and plot.
pub(super) fn chart_items(
    env: &Env<'_>,
    data: &ChartExData<'_>,
    kind: ChartExKind,
    (w, h): (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let look = Look {
        data,
        env,
        frame: (w, h),
    };
    let mut out = Vec::new();
    out.extend(look.space(w, h)?);
    let mut area = Area {
        x: PAD_LEFT,
        y: PAD_TOP,
        w: (w - PAD_LEFT - PAD_RIGHT).max(0.0),
        h: (h - PAD_TOP - PAD_BOTTOM).max(0.0),
    };
    out.extend(look.title(w, &mut area)?);
    out.extend(match kind {
        ChartExKind::Waterfall => look.waterfall(&mut area)?,
        ChartExKind::Histogram | ChartExKind::Pareto => look.histogram(&mut area)?,
        ChartExKind::BoxWhisker => look.box_whisker(&mut area)?,
        ChartExKind::Funnel => look.funnel(&mut area)?,
        ChartExKind::Treemap => look.treemap(&mut area)?,
        ChartExKind::Sunburst => look.sunburst(&mut area)?,
        ChartExKind::RegionMap => Vec::new(),
    });
    Ok(out)
}
