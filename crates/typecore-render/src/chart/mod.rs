//! Charts (`c:chartSpace` parts) drawn as display list items: SlideGlance 1's chart
//! renderer, ported from SVG strings.
//!
//! A chart is read into the values it draws by `typecore_model::chart`; its fills, lines
//! and effects are read here with the page's palette and the chart part's relationships,
//! and its text is laid out and placed by `typeslides-text` (`applied::chart`,
//! `drawn::label`) with the measurer the page's text is drawn with, so a label measured
//! to fit is the label drawn.

mod bar_bevel;
mod cartesian;
pub mod chartex;
mod combo;
mod common;
mod context;
mod dates;
mod decor;
mod dress;
mod error_bars;
mod frame;

mod label_place;
mod layout;
mod layout_metrics;
mod levels;
mod marker;
mod monochrome;
mod paint;
mod picture;
mod radial;
#[cfg(test)]
pub(crate) mod rig;
mod scale;
mod snap;
mod solid;
mod style;
mod table;
#[cfg(test)]
mod tests;
mod text;
mod trendline;

use std::cell::{OnceCell, RefCell};

use std::mem;
use std::rc::Rc;

use typecore_draw::{Group, Item, NodeKey, Point};
use typecore_font::{AdvanceGrid, ChosenFaces, ScriptFontContext};
use typecore_font::{HeuristicTextMeasurer, MemoisingMeasurer, PairedTextMeasurer, TextMeasurer};
use typecore_model::chart::{palette as chart_palette, read, stated_points};
use typecore_model::element::ElementView;
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::resolve::{Palette, Theme};
use typecore_model::schema::a;
use typecore_text::applied::script_fonts;
use typecore_text::chart::ChartTheme;

use self::common::blanks::settle;
use self::common::numbers::Numbers;
use self::context::{Chart, Env, Sink};
use self::picture::MAX_CHART_COPIES;
use self::style::StyleLook;
use self::text::{TEXT_GRID, chart_theme};
use crate::error::RenderError;
use crate::renderer::{ChartPart, GraphicPartBox, Part, Place, Renderer};
use crate::spec::Paints;
use crate::text::TextFonts;
use crate::transform::Frame;

/// Why a chart is not drawn: its frame names a chart part the document does not hold.
const CHART_PART_MISSING: &str = "a chart whose part is not in the document";

/// The relationship id of the chart part a graphic frame shows, where it shows one.
pub fn chart_rel(graphic: Option<&a::GraphicalObject>) -> Option<&str> {
    graphic
        .and_then(|g| g.graphic_data.as_deref())
        .into_iter()
        .flat_map(|d| &d.content)
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Chart(id) => id.r_id.as_deref(),
            _ => None,
        })
}

/// The points the charts of one page state together ([`takes_points`]), some seventy times what
/// the largest chart of the corpus does.
pub(crate) const PAGE_POINTS: u64 = 1 << 20;
/// What a chart counts as whatever it states: its layout is worked out in several passes, and its
/// axes, its frame and its legend are drawn.
const CHART_POINTS: u64 = 1 << 10;

pub(crate) const CHART_PAST_PAGE: &str = "a chart past the most points of a page, left out";

/// Takes what a chart stating `points` counts as from the page's points: whether they were
/// left. It is asked before the chart is read, since many frames may show one part.
pub(crate) fn takes_points(r: &mut Renderer<'_>, points: u64) -> bool {
    r.points.take(CHART_POINTS.saturating_add(points))
}

/// A graphic frame showing a chart, drawn: `None` where the frame shows no chart, which the
/// caller handles; `Some(None)` where it shows one that draws nothing.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    frame: &ElementView<'a>,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    let Some(id) = chart_rel(frame.graphic) else {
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
            RelTarget::Chart(i) => Some(i),
            _ => None,
        });
    let resources = r.resources;
    let Some(part_chart) = index.and_then(|i| resources.chart(i)) else {
        r.not_drawn(key, CHART_PART_MISSING)?;
        return Ok(Some(None));
    };
    if r.points.left() == 0 || !takes_points(r, stated_points(&part_chart.chart)) {
        r.not_drawn(key, CHART_PAST_PAGE)?;
        return Ok(Some(None));
    }
    let schemes = part
        .inheritance()
        .theme()
        .overridden(part_chart.theme_override.as_ref());
    let Some(mut data) = read(&schemes, &part_chart.chart)? else {
        return Ok(Some(None));
    };
    let numbers = Numbers::of(&data, r.default_language);
    settle(&mut data, &numbers);
    if r.monochrome {
        monochrome::state(&mut data);
    }
    let box_frame = Frame::of(xfrm.value);
    let transform = box_frame.affine();
    // The plot's positions stand on a grid of the page, so the frame's place on it is held
    // while the chart is drawn.
    let origin = place.to_page.then(transform).apply(Point::new(0.0, 0.0));
    let _origin = snap::enter(origin.x, origin.y);

    let palette = chart_palette(&schemes, &part_chart.chart)?;
    let paints = Paints {
        palette: &palette,
        rels: &part_chart.rels,
        resources: r.resources,
        linked: r.linked,
        pictures: &r.pictures,
    };
    let style = StyleLook::read(&data, &paints, schemes.formats)?;
    let theme = chart_theme(&data, &style, &palette)?;
    let script = script_fonts(&schemes);
    let fonts = r.text.as_ref().map(|t| t.fonts);
    let chosen = fonts.map(|f| ChosenFaces::of(f.resolver, text::chosen_faces(&schemes, &data)));
    let measurer = chart_measurer(chosen_fonts(fonts, chosen.as_ref()), &script, TEXT_GRID);
    let marks = r.graphic_parts.then(|| key.to_owned());
    let mut env = chart_env(
        r,
        palette,
        schemes,
        &part_chart.rels,
        style,
        theme,
        measurer.as_ref(),
    );
    env.marks = marks;
    env.numbers = numbers;
    let chart = Chart::of(&data, &env);
    let mut items = frame::chart_items(&chart, box_frame.w, box_frame.h)?;
    let sink = env.sink.into_inner();
    let (notes, mut parts) = (sink.notes, sink.parts);
    r.notes(key, notes)?;
    // The user shapes annotate what the chart drew, so they go over it, in the chart's own
    // space.
    if let Some(content) = r.frame_content
        && let Some(shapes) = content.shapes(
            r,
            part,
            place,
            frame,
            place.to_page.then(transform),
            &format!("{key}/"),
        )?
    {
        items.extend(shapes);
    }
    if items.is_empty() {
        return Ok(Some(None));
    }
    if r.graphic_parts {
        let mut runs = 0;
        items = background_runs(items, key, &mut runs, &mut parts)?;
        r.part_boxes.extend(parts);
    }
    let mut group = Group::new(items);
    group.transform = transform;
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, &frame.non_visual, part);
    Ok(Some(Some(Item::Group(group))))
}

/// Whether `item` is a group a chart point is drawn in ([`Chart::mark`]).
fn is_mark(item: &Item, frame: &str) -> bool {
    matches!(item, Item::Group(g) if g.key.as_ref().is_some_and(|k| {
        k.as_str().strip_prefix(frame).is_some_and(|rest| rest.starts_with("#s"))
    }))
}

/// Whether `item` holds a chart point's group at any depth.
fn holds_mark(item: &Item, frame: &str) -> bool {
    match item {
        Item::Group(g) => is_mark(item, frame) || g.items.iter().any(|i| holds_mark(i, frame)),
        _ => false,
    }
}

/// `items` of the chart in the frame keyed `frame` with each run of what is not a point (the
/// chart's area, axes, gridlines, legend, titles, user shapes) in a group keyed
/// `<frame>#bg<n>`, recorded in `parts`: what a chart build shows as its background
/// (`bldStep="gridLegend"`). A group holding points and other items is split inside, so the
/// layers keep their order.
pub(super) fn background_runs(
    items: Vec<Item>,
    frame: &str,
    runs: &mut usize,
    parts: &mut Vec<GraphicPartBox>,
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::with_capacity(items.len());
    let mut run = Vec::new();
    let flush = |run: &mut Vec<Item>,
                 out: &mut Vec<Item>,
                 runs: &mut usize,
                 parts: &mut Vec<GraphicPartBox>|
     -> Result<(), RenderError> {
        if run.is_empty() {
            return Ok(());
        }
        let key = format!("{frame}#bg{runs}");
        *runs += 1;
        let mut group = Group::new(mem::take(run));
        group.key = Some(NodeKey::new(key.as_str())?);
        parts.push(GraphicPartBox {
            shape: frame.to_owned(),
            part: ChartPart::Background,
            key,
        });
        out.push(Item::Group(group));
        Ok(())
    };
    for item in items {
        if is_mark(&item, frame) {
            flush(&mut run, &mut out, runs, parts)?;
            out.push(item);
        } else if holds_mark(&item, frame) {
            flush(&mut run, &mut out, runs, parts)?;
            let Item::Group(mut group) = item else {
                continue;
            };
            group.items = background_runs(mem::take(&mut group.items), frame, runs, parts)?;
            out.push(Item::Group(group));
        } else {
            run.push(item);
        }
    }
    flush(&mut run, &mut out, runs, parts)?;
    Ok(out)
}

/// `fonts` with its resolver seen through `chosen`, the view in which the faces the
/// renderer picked for the chart's unstated text are asked as names the chain added.
pub(crate) fn chosen_fonts<'m>(
    fonts: Option<TextFonts<'m>>,
    chosen: Option<&'m ChosenFaces<'m>>,
) -> Option<TextFonts<'m>> {
    fonts.zip(chosen).map(|(fonts, chosen)| TextFonts {
        resolver: chosen,
        ..fonts
    })
}

/// The measurer a chart's text is laid out and drawn by: the page's faces with `script`, their
/// advances on `grid`, memoised; a heuristic one when no fonts were given, which lays the
/// chart out and draws no text.
pub(crate) fn chart_measurer<'m>(
    fonts: Option<TextFonts<'m>>,
    script: &'m ScriptFontContext,
    grid: AdvanceGrid,
) -> Box<dyn TextMeasurer + 'm> {
    let Some(fonts) = fonts else {
        return Box::new(HeuristicTextMeasurer);
    };
    let faces = PairedTextMeasurer::new(fonts.resolver, script, fonts.mapping, fonts.platform)
        .with_advance_grid(grid);
    Box::new(MemoisingMeasurer::new(Box::new(faces)))
}

/// What a chart part on the page `r` draws is drawn against: the page's palette, the
/// chart part's `rels`, `style` and `theme`, and `measurer`.
pub(crate) fn chart_env<'e>(
    r: &'e mut Renderer<'_>,
    palette: Palette,
    schemes: Theme<'e>,
    rels: &'e [Relationship],
    style: StyleLook,
    theme: ChartTheme,
    measurer: &'e dyn TextMeasurer,
) -> Env<'e> {
    let Renderer {
        default_language,
        drawing_defaults,
        resources,
        list,
        faces,
        text,
        ui_language,
        linked,
        pictures,
        solids,
        words,
        points,
        monochrome,
        ..
    } = r;
    Env {
        palette,
        default_language: *default_language,
        drawing_defaults: *drawing_defaults,
        resources: *resources,
        linked: *linked,
        pictures: Rc::clone(pictures),
        rels,
        schemes,
        style,
        monochrome: *monochrome,
        theme,
        measurer,
        equations: text.as_ref().map(|state| &state.equations),
        ui_language: *ui_language,
        marks: None,
        places: RefCell::default(),
        numbers: Numbers::default(),
        names: OnceCell::new(),
        sink: RefCell::new(Sink {
            list,
            faces,
            notes: Vec::new(),
            copies_left: MAX_CHART_COPIES,
            solids,
            words,
            points,
            parts: Vec::new(),
        }),
    }
}
