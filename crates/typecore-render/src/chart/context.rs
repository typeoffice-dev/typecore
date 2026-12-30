//! What one chart is drawn with: its data, the palette and parts its paints are read
//! against, the measurer its text is laid out by, and where its text, pictures and notes
//! go.

use std::cell::{OnceCell, RefCell};
use std::ops::Deref;
use std::rc::Rc;

use typecore_color::ResolvedColor;
use typecore_draw::{Affine, DisplayList, Group, Item, NodeKey};
use typecore_font::TextMeasurer;
use typecore_model::chart::{AxisGroup, ChartData};
use typecore_model::linked::LinkedSource;
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{DrawingDefaults, Palette, Theme};
use typecore_text::EquationFace;
use typecore_text::applied::{ParagraphPaint, RunPaint, TextFill};
use typecore_text::chart::{ChartText, ChartTheme};
use typecore_text::drawn::{label::Anchor, label::place};

use super::cartesian::EmptySlots;
use super::common::axis::Names;
use super::common::numbers::Numbers;
use super::dates::{DateAxis, DateStep, DatedChart};
use super::scale::ScaleRoom;
use super::style::StyleLook;
use crate::element_style::TextAt;
use crate::error::RenderError;
use crate::page_pictures::PagePictures;
use crate::page_work::PageWork;
use crate::renderer::{ChartPart, GraphicPartBox, chart_point_key};
use crate::resources::DrawingFiles;
use crate::spec::Paints;
use crate::text::{Faces, Painter, RunFills, TEXT_PAST_PAGE, of_runs};
use crate::ui_language::UiLanguage;

/// Why a chart's text is not drawn when no fonts were given.
pub(crate) const CHART_TEXT_WITHOUT_FONTS: &str = "chart text (no fonts given to draw it in)";

/// Where a chart's drawing puts what is not an item of its own: the faces and images the
/// list holds, and what it leaves out or draws approximately.
pub(crate) struct Sink<'e> {
    pub list: &'e mut DisplayList,
    pub faces: &'e mut Faces,
    pub notes: Vec<&'static str>,
    /// How many more copies of pictures the chart's bars may repeat
    /// ([`crate::chart::picture::MAX_CHART_COPIES`]).
    pub copies_left: usize,
    /// The planes left for the page's solids, which its bubbles take theirs from.
    pub solids: &'e mut PageWork,
    /// The characters left for the page's text, which the chart's takes theirs from.
    pub words: &'e mut PageWork,
    /// The points left for the page's charts, which the slots of a date axis are taken from.
    pub points: &'e mut PageWork,
    /// The groups drawn apart for a chart build so far ([`Env::marks`]).
    pub parts: Vec<GraphicPartBox>,
}

/// What every part of one chart is drawn against.
pub(crate) struct Env<'e> {
    /// The page's palette.
    pub palette: Palette,
    /// The language the document's text states by default, as the renderer holds it.
    pub default_language: Option<&'e str>,
    /// What a line takes where nothing states it, as the renderer holds it.
    pub drawing_defaults: DrawingDefaults,
    /// The document's files and parts the chart's pictures name.
    pub resources: &'e dyn DrawingFiles,
    /// The files the document's pictures link ([`crate::renderer::Renderer::linked`]).
    pub linked: Option<&'e dyn LinkedSource>,
    /// The picture files the page has read.
    pub pictures: Rc<PagePictures>,
    /// The chart part's relationships, which its pictures are found through.
    pub rels: &'e [Relationship],
    /// The theme the chart's fonts, colours and formats come from: the page's under the chart
    /// part's own override.
    pub schemes: Theme<'e>,
    /// The built-in chart style's looks (`c:style`).
    pub style: StyleLook,
    /// Whether the page is drawn in black and white alone, where the chart's style gives the shapes of the
    /// series nothing beside their fill ([`crate::chart::monochrome`]).
    pub monochrome: bool,
    /// What the theme and style give the chart's text.
    pub theme: ChartTheme,
    /// The measurer the chart's text is laid out and drawn by.
    pub measurer: &'e dyn TextMeasurer,
    /// The face equations are set in; `None` when no fonts were given, and the chart's
    /// text is not drawn.
    pub equations: Option<&'e EquationFace<'e>>,
    /// The language of the text the chart provides itself (a display-unit label stating none).
    pub ui_language: UiLanguage,
    /// The key of the chart's frame when its points are drawn in groups of their own
    /// ([`crate::renderer::Renderer::graphic_parts`]); `None` draws them as one.
    pub marks: Option<String>,
    /// The places in the chart's plot order of the series a combination chart's sub-chart
    /// holds, while that sub-chart is drawn; empty when the series drawn are the chart's own.
    pub places: RefCell<Vec<usize>>,
    /// What the chart's numbers are written with.
    pub numbers: Numbers,
    /// The names of the chart's points ([`Chart::point_name`]), written the first time one is asked for.
    pub names: OnceCell<Vec<String>>,
    pub sink: RefCell<Sink<'e>>,
}

impl<'e> Env<'e> {
    /// What the chart's fills and lines are read against.
    pub(crate) fn paints(&self) -> Paints<'_> {
        Paints {
            palette: &self.palette,
            rels: self.rels,
            resources: self.resources,
            linked: self.linked,
            pictures: &self.pictures,
        }
    }

    /// `items` in a group of their own keyed for point `category` of series `series` (plot
    /// order), `suffix` telling the point's further groups apart, when the chart's points are
    /// drawn apart ([`Env::marks`]); `items` as they are otherwise. `category` is `None` for
    /// what a series draws across its points (a line).
    pub(crate) fn mark(
        &self,
        series: usize,
        category: Option<usize>,
        suffix: &str,
        items: Vec<Item>,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(frame) = self.marks.as_deref() else {
            return Ok(items);
        };
        if items.is_empty() {
            return Ok(items);
        }
        let series = self.places.borrow().get(series).copied().unwrap_or(series);
        let key = match category {
            Some(c) => chart_point_key(frame, series, c, suffix),
            None => format!("{frame}#s{series}{suffix}"),
        };
        let mut group = Group::new(items);
        group.key = Some(NodeKey::new(key.as_str())?);
        self.sink.borrow_mut().parts.push(GraphicPartBox {
            shape: frame.to_owned(),
            part: ChartPart::Point {
                series: Some(series),
                category,
            },
            key,
        });
        Ok(vec![Item::Group(group)])
    }

    /// Records that `what` was left out or drawn approximately.
    pub(crate) fn note(&self, what: &'static str) {
        let mut sink = self.sink.borrow_mut();
        if !sink.notes.contains(&what) {
            sink.notes.push(what);
        }
    }
}

/// How far out of its plot an axis stands, px.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Outset {
    /// Its line, from the edge of the plot it stands on.
    pub line: f64,
    /// The line its labels stand beside where they stand along a side of the plot, from that side.
    pub labels: f64,
}

/// How far out of their plot the axes of one pair stand: past the labels of the other pair's where both stand on
/// one side of it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Outside {
    pub category: Outset,
    pub value: Outset,
}

/// A chart's data with what it is drawn against, read as the data wherever only the data
/// is asked for.
#[derive(Clone, Copy)]
pub(crate) struct Chart<'d, 'e> {
    pub data: &'d ChartData<'e>,
    /// The chart as the document states it, its points in their order there.
    pub stated: &'d ChartData<'e>,
    pub env: &'d Env<'e>,
    /// The pair of axes it is drawn as a chart of ([`Chart::of_pair`]).
    pub pair: AxisGroup,
    /// The date axis its series stand along, those of the first pair of axes until it is drawn as one of the second
    /// ([`Chart::of_pair`]).
    pub dates: Option<&'d DateAxis>,
    /// The date axis the series of the second pair of axes stand along.
    second_dates: Option<&'d DateAxis>,
    /// The names of the category axis as the layout set them; `None` for a chart that draws none.
    pub names: Option<&'d Names>,
    /// Those of the category axis of the second pair, where it is drawn.
    second_names: Option<&'d Names>,
    /// The empty slots of its category axis, for a chart of a combination those of the axis all its charts
    /// share.
    pub empty: EmptySlots,
    /// The lengths its value axes choose their automatic units by, as the layout found them.
    pub scales: ScaleRoom,
    /// The border of its plot area where that stands over the gridlines of the chart, which draws it with
    /// them ([`Self::bordered`]).
    pub plot_border: Option<&'d Item>,
    /// How far out of the plot its axes stand, those of the first pair until it is drawn as a chart of the second.
    pub outside: Outside,
    second_outside: Outside,
}

impl<'d, 'e> Chart<'d, 'e> {
    /// `data` as it is drawn against `env`, before its names are set.
    pub(crate) fn of(data: &'d ChartData<'e>, env: &'d Env<'e>) -> Self {
        Self {
            data,
            stated: data,
            env,
            pair: AxisGroup::Primary,
            dates: None,
            second_dates: None,
            names: None,
            second_names: None,
            empty: EmptySlots::of(data, [None; 2]),
            scales: ScaleRoom::UNBOUNDED,
            plot_border: None,
            outside: Outside::default(),
            second_outside: Outside::default(),
        }
    }

    /// The same environment over other data: a combination draws each of its charts, a data table takes the
    /// category labels off the plot.
    pub(crate) fn with_data<'x>(&self, data: &'x ChartData<'e>) -> Chart<'x, 'e>
    where
        'd: 'x,
    {
        Chart { data, ..*self }
    }

    /// The chart laid out along its date axes as `dated` has it.
    pub(crate) fn with_dates<'x>(&self, dated: &'x DatedChart<'e>) -> Chart<'x, 'e>
    where
        'd: 'x,
    {
        let [dates, second_dates] = dated.dates();
        Chart {
            data: &dated.chart,
            dates,
            second_dates,
            empty: EmptySlots::of(&dated.chart, [dates, second_dates]),
            ..*self
        }
    }

    /// The chart with the series of `pair` to draw, along the category axis they stand along, and the axes of the
    /// pair where they stand.
    pub(crate) fn of_pair(&self, pair: AxisGroup) -> Self {
        if pair == AxisGroup::Primary {
            return *self;
        }
        // The names of the first pair's axis stand for those of a second one that is not drawn where its slots are
        // the same.
        let same = match (self.dates, self.second_dates) {
            (Some(first), Some(second)) => first.has_slots_of(second),
            (first, second) => first.is_none() && second.is_none(),
        };
        Self {
            pair,
            dates: self.second_dates,
            names: self.second_names.or(self.names.filter(|_| same)),
            outside: self.second_outside,
            ..*self
        }
    }

    /// The major step its date axis takes by itself, as the layout chose it.
    pub(crate) fn date_step(&self) -> Option<DateStep> {
        self.names.and_then(|names| names.date_step)
    }

    /// The same chart with the names of its category axis set as `names`.
    pub(crate) fn with_names<'x>(&self, names: Option<&'x Names>) -> Chart<'x, 'e>
    where
        'd: 'x,
    {
        Chart { names, ..*self }
    }

    /// The same chart with automatic scales chosen by `scales`.
    pub(crate) fn with_scales(&self, scales: ScaleRoom) -> Self {
        Self { scales, ..*self }
    }

    /// The same chart with the names of the category axis of its second pair set as `names`, and the axes of its two
    /// pairs as far out of the plot as `outsides` says.
    pub(crate) fn with_pairs<'x>(
        &self,
        names: Option<&'x Names>,
        [outside, second_outside]: [Outside; 2],
    ) -> Chart<'x, 'e>
    where
        'd: 'x,
    {
        Chart {
            second_names: names,
            outside,
            second_outside,
            ..*self
        }
    }

    /// `items`, the part `suffix` of the point `point` of the series numbered `series` ([`Env::mark`]), keyed by the
    /// place the point has in the document.
    pub(crate) fn mark(
        &self,
        series: usize,
        point: Option<usize>,
        suffix: &str,
        items: Vec<Item>,
    ) -> Result<Vec<Item>, RenderError> {
        let point = point.map(|point| self.stated_place(point));
        self.env.mark(series, point, suffix, items)
    }

    /// The same chart with `plot_border` drawn over its gridlines.
    pub(crate) fn with_plot_border<'x>(&self, plot_border: Option<&'x Item>) -> Chart<'x, 'e>
    where
        'd: 'x,
    {
        Chart {
            plot_border,
            ..*self
        }
    }

    /// All `gridlines` of the chart and the border of its plot area over them.
    ///
    /// PowerPoint 16.114 for Mac drew that border after the minor and the major gridlines and before the
    /// columns (`testing/powerpoint-probes/chart-styles`, `left`).
    pub(crate) fn bordered(&self, mut gridlines: Vec<Item>) -> Vec<Item> {
        gridlines.extend(self.plot_border.cloned());
        gridlines
    }

    /// The measurer the chart's text is laid out by.
    pub(crate) fn measurer(&self) -> &'e dyn TextMeasurer {
        self.env.measurer
    }

    /// `text`'s lines placed with the first baseline at `(x, baseline)` ([`Env::text`]).
    pub(crate) fn text(
        &self,
        text: &ChartText,
        at: (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        self.env.text(text, at, anchor, turn)
    }
}

impl Env<'_> {
    /// Whether the page has no characters left for another label (noted once), which is then
    /// neither composed nor measured.
    pub(crate) fn words_spent(&self) -> bool {
        let spent = self.sink.borrow().words.left() == 0;
        if spent {
            self.note(TEXT_PAST_PAGE);
        }
        spent
    }

    /// Takes the characters of `text` from the page's: whether they were left. A text past
    /// them is left out whole (noted once).
    pub(crate) fn takes_words(&self, text: &ChartText) -> bool {
        let runs = text.lines.iter().flatten();
        let units = of_runs(runs.map(|run| run.run.text.as_str()));
        let held = self.sink.borrow_mut().words.take(units);
        if !held {
            self.note(TEXT_PAST_PAGE);
        }
        held
    }

    /// `text`'s lines placed with the first baseline at `(x, baseline)`, each line
    /// anchored at `x`, turned by `turn` degrees about `(cx, cy)` where given; nothing
    /// when no fonts were given or the page has no characters left for it (noted once).
    pub(crate) fn text(
        &self,
        text: &ChartText,
        at: (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        if !self.takes_words(text) {
            return Ok(Vec::new());
        }
        self.taken_text(text, at, anchor, turn)
    }

    /// [`Self::text`] of a text whose characters were taken ([`Self::takes_words`]).
    pub(crate) fn taken_text(
        &self,
        text: &ChartText,
        (x, baseline): (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(equations) = self.equations else {
            self.note(CHART_TEXT_WITHOUT_FONTS);
            return Ok(Vec::new());
        };
        let lines = place(self.measurer, &text.label_lines(), (x, baseline), anchor);
        let paints: Vec<ParagraphPaint<'_>> = text
            .lines
            .iter()
            .map(|line| ParagraphPaint {
                runs: line.iter().map(|r| solid(r.color)).collect(),
                end: RunPaint::default(),
                bullet: None,
            })
            .collect();
        let mut sink = self.sink.borrow_mut();
        let Sink {
            list, faces, notes, ..
        } = &mut *sink;
        let block_top = lines.first().map_or(baseline, |l| {
            l.baseline - l.size_pt * l.ascender_ratio * 96.0 / 72.0
        });
        let mut painter = Painter {
            list,
            faces,
            paints: &paints,
            measurer: self.measurer,
            block_top,
            notes,
            equations,
            equation_font: OnceCell::new(),
            fills: RunFills::NONE,
            links: None,
            recolour: None,
            at: TextAt::default(),
            text_layer: true,
        };
        let mut items = Vec::new();
        for line in &lines {
            items.extend(painter.line(line)?);
        }
        Ok(match turn {
            Some((degrees, cx, cy)) if degrees.abs() > f64::EPSILON && !items.is_empty() => {
                let mut group = Group::new(items);
                group.transform = Affine::rotate(degrees, cx, cy);
                vec![Item::Group(group)]
            }
            _ => items,
        })
    }
}

/// The paint of a run of chart text: one colour.
fn solid(color: ResolvedColor) -> RunPaint<'static> {
    RunPaint {
        fill: Some(TextFill::Solid(color)),
        ..RunPaint::default()
    }
}

impl<'e> Deref for Chart<'_, 'e> {
    type Target = ChartData<'e>;

    fn deref(&self) -> &ChartData<'e> {
        self.data
    }
}
