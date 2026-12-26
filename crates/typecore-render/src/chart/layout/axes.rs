//! The room an axis's titles, labels, levels and display-unit label take, measured before
//! the plot is drawn.

use typecore_draw::Item;
use typecore_model::chart::{
    AxisGroup, ChartAxis, ChartSeries, ChartType, LabelPosition, LayoutMode, TickLabelPosition,
};
use typecore_text::chart::{ChartText, TextLook, TitleKind, automatic_title_text};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::points::points_between_categories;
use crate::chart::cartesian::{fitted_range, value_extent};
use crate::chart::common::labels::resolve_series_data_labels;
use crate::chart::common::values::{Stacking, stacking, value_text};
use crate::chart::common::{pt_px, unit_divisor};
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{AXIS_TITLE_SHARE, TITLE_PAD_X, TITLE_PAD_Y};
use crate::chart::scale::{
    Padding, Rect, axis_is_deleted, build_scale, resolve_layout, tick_label_position,
};
use crate::chart::text::{UnitLabel, measured};
use crate::error::RenderError;
use crate::ui_language::{self, UiLanguage};

/// What a horizontal bar chart's level rows take beyond their steps.
pub(crate) const LEVEL_SIDE_GAP: f64 = 2.9;
/// Between the label rows of a multi-level axis beyond a line of text.
const LEVEL_STEP_PADDING: f64 = 9.4595;
/// What a flattened level's line is short of a line of text.
const FLATTENED_LINE_TRIM: f64 = 1.0;
/// What a second category axis's distance holds beyond one level step.
const SECOND_AXIS_ROOM: f64 = 1.0;
/// What the outer levels' rows take from the plot, short of their steps: the plot's foot
/// rose 24.736 px for a second level and 50.471 px for a third, where the rows stood
/// 25.7355 px apart.
pub(crate) const LEVEL_ROOM_TRIM: f64 = 1.0;

/// The share of the frame's side an axis title turned across its axis may take, less
/// [`TITLE_WRAP_MARGIN`] px.
const TITLE_WRAP_SHARE: f64 = 0.2;
const TITLE_WRAP_MARGIN: f64 = 5.0;
/// The share of the frame's width a chart title's box may take before its text breaks
/// ([`Chart::chart_title_text`]).
pub(crate) const CHART_TITLE_WRAP_SHARE: f64 = 0.8;

/// The share of its square a pie or doughnut keeps for its labels' room.
const ROUND_LABEL_SCALE: f64 = 13.0 / 15.0;
/// The share of its width a 3D pie keeps where [`ROUND_LABEL_SCALE`] is the share of its height:
/// 545.28 of 626 pt, and 514.8 of 591 beside a legend (`testing/powerpoint-probes/chart-3d`,
/// `pie-labels`, slides 5 and 18).
pub(super) const SOLID_LABEL_SCALE: f64 = 0.871;

/// Whether a manual layout's mode is `factor`, which is the schema's default.
pub(crate) fn is_factor(mode: Option<LayoutMode>) -> bool {
    mode != Some(LayoutMode::Edge)
}

/// Whether an axis draws tick labels.
pub(crate) fn labels_drawn(axis: Option<&ChartAxis<'_>>) -> bool {
    axis.is_some()
        && !axis_is_deleted(axis)
        && tick_label_position(axis) != Some(TickLabelPosition::None)
}

/// The chart title a chart draws: the text its title states, or the one PowerPoint
/// provides for a title stating none ([`Chart::shown_title`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Title {
    Stated(String),
    Automatic(String),
}

impl Chart<'_, '_> {
    /// The title the chart draws, where it draws one. A title stating no text draws an
    /// automatic one: a `c:title` without `c:tx` reads the chart's one series' name under
    /// `c:autoTitleDeleted val="0"` and "Chart Title" in the chart's language otherwise,
    /// and a chart stating no `c:title` draws the one series' name under
    /// `c:autoTitleDeleted val="0"` and no title otherwise. A series without a name, or
    /// more than one series, gives no name.
    ///
    /// PowerPoint 16.114 for Mac, Korean interface, drew so over one and two named column
    /// series, a nameless one and a 3D column series (`testing/powerpoint-probes/chart-3d`,
    /// `flags`). It wrote 「차트 제목」 under every `c:lang` and text language (`title-lang`):
    /// its interface's language. The text here is the chart's own language instead
    /// ([`Chart::own_language`]), so one document draws the same pixels on every machine.
    pub(crate) fn shown_title(&self) -> Option<Title> {
        if let Some(text) = &self.title {
            return Some(Title::Stated(text.clone()));
        }
        let shown = self.auto_title_deleted == Some(false);
        let name = match self.series.as_slice() {
            [only] if shown => only.name.clone().filter(|n| !n.is_empty()),
            _ => None,
        };
        let text = if self.title_stated {
            name.or_else(|| {
                ui_language::text(self.own_language(), "chart-title").map(str::to_owned)
            })
        } else {
            name
        };
        text.map(Title::Automatic)
    }

    /// The language of the text the chart provides itself: its `c:lang`, else the first
    /// language its own text properties (`c:txPr`, the title's) state, else the document's (its
    /// default text style, its `a:defPPr` then its `a:lvl1pPr`), else
    /// English. A language the renderer holds no text in is English. PowerPoint takes the
    /// interface's language instead; the document's own keeps one document the same on every machine.
    pub(crate) fn own_language(&self) -> UiLanguage {
        let stated = [self.text_properties, self.title_text_properties]
            .into_iter()
            .flatten()
            .flat_map(|body| &body.p)
            .filter_map(|p| p.p_pr.as_deref().and_then(|p| p.def_r_pr.as_deref()))
            .find_map(|props| props.lang.clone());
        let deck = self.env.default_language.map(str::to_owned);
        self.language
            .clone()
            .or(stated)
            .or(deck)
            .and_then(|tag| UiLanguage::from_tag(&tag))
            .unwrap_or_default()
    }

    /// The box a title takes, `(width, height)`.
    pub(crate) fn title_box(&self, text: &ChartText) -> (f64, f64) {
        (
            self.text_width(text) + 2.0 * TITLE_PAD_X,
            self.title_height(text) + 2.0 * TITLE_PAD_Y,
        )
    }

    /// The typed text of the chart title `text` in a frame `w` px wide, broken into lines
    /// of at most four fifths of the frame less the box's padding.
    ///
    /// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/chart-plot-area`,
    /// `multi-line` and `title-wrap`): titles of one-letter words at 10 and 18 pt broke
    /// within a word of 683.2 px of text in an 864 px frame and of 376 px in a 480 px one,
    /// and a 32 pt title of words into three lines in the 864 px frame.
    pub(crate) fn chart_title_text(&self, title: &Title, w: f64) -> Result<ChartText, RenderError> {
        let typed = match title {
            Title::Stated(text) => self.title_text(
                TitleKind::Chart,
                text,
                self.title_rich,
                self.title_text_properties,
            )?,
            Title::Automatic(text) => automatic_title_text(
                &self.env.schemes,
                &self.env.palette,
                &self.env.theme,
                text,
                self.title_text_properties,
            )?,
        };
        Ok(typed.wrapped(
            self.measurer(),
            CHART_TITLE_WRAP_SHARE * w - 2.0 * TITLE_PAD_X,
        ))
    }

    /// The typed text of the title `text` of `axis`.
    pub(crate) fn axis_title_text(
        &self,
        axis: &ChartAxis<'_>,
        text: &str,
    ) -> Result<ChartText, RenderError> {
        self.title_text(
            TitleKind::Axis,
            text,
            axis.title_rich,
            axis.title_text_properties,
        )
    }

    /// How a title of the axis up the left side (`natural` -90 degrees) or along the bottom
    /// (0) is turned and broken: by what its body states, and, where that runs it across
    /// its axis, in lines of at most a fifth of the frame's other side less 5 px; where it
    /// runs along its axis, in no more lines than [`Chart::title_lines_within`] keeps in a
    /// fifth of the frame's side across it.
    pub(crate) fn axis_title_turned(
        &self,
        axis: &ChartAxis<'_>,
        text: &str,
        frame: (f64, f64),
        natural: f64,
    ) -> Result<(f64, ChartText), RenderError> {
        let turn = axis.title_rotation.unwrap_or(natural);
        let typed = self.axis_title_text(axis, text)?;
        let upright = turn.abs() > 45.0;
        if upright == (natural.abs() > 45.0) {
            let across = if upright { frame.0 } else { frame.1 };
            return Ok((
                turn,
                self.title_lines_within(typed, AXIS_TITLE_SHARE * across),
            ));
        }
        let side = if upright { frame.1 } else { frame.0 };
        Ok((
            turn,
            typed.wrapped(self.measurer(), TITLE_WRAP_SHARE * side - TITLE_WRAP_MARGIN),
        ))
    }

    /// `typed` in the whole lines whose box stands within `limit` px across them, at least
    /// one, the last ending in an ellipsis where lines are left out.
    ///
    /// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/chart-plot-area`,
    /// `left-cap` and `left-cap-narrow`): axis titles of 32 pt paragraphs up the left kept
    /// two lines in Malgun Gothic (box 151.5 px) and three in Calibri (160.2 px) of a fifth
    /// of an 864 px wide frame, one of each in a 480 px wide one, and titles of 18 and 32 pt
    /// paragraphs along the bottom two lines (62.6 px) and one (56.1 px) of a fifth of a
    /// 384 px high frame, the last line kept ending in `…`.
    pub(crate) fn title_lines_within(&self, typed: ChartText, limit: f64) -> ChartText {
        let mut lines = typed.lines;
        let mut dropped = false;
        while lines.len() > 1
            && self
                .title_box(&ChartText {
                    lines: lines.clone(),
                })
                .1
                > limit
        {
            lines.pop();
            dropped = true;
        }
        if dropped && let Some(last) = lines.last_mut().and_then(|line| line.last_mut()) {
            last.run.text.push('\u{2026}');
        }
        ChartText { lines }
    }

    /// The extent `(along, across)` of a side title's turned box, px: along its axis and
    /// across it. The box of the title of the axis up the left side is as wide as the
    /// turned text is high.
    pub(crate) fn side_title_extent(
        &self,
        axis: &ChartAxis<'_>,
        text: &str,
        frame: (f64, f64),
        left: bool,
    ) -> Result<(f64, f64), RenderError> {
        let (turn, typed) =
            self.axis_title_turned(axis, text, frame, if left { -90.0 } else { 0.0 })?;
        let (width, height) = self.title_box(&typed);
        let t = turn.to_radians();
        let (c, s) = (libm::cos(t).abs(), libm::sin(t).abs());
        let (turned_w, turned_h) = (width * c + height * s, width * s + height * c);
        Ok(if left {
            (turned_h, turned_w)
        } else {
            (turned_w, turned_h)
        })
    }

    /// The tick labels an axis draws, estimated before its scale is built: the categories
    /// for a category axis, else the data's extremes.
    pub(crate) fn label_texts(&self, axis: &ChartAxis<'_>, is_value: bool) -> Vec<String> {
        self.label_texts_of(axis, is_value, &|_| true)
    }

    /// [`Chart::label_texts`] over the series `feeds` accepts, which for a value axis are
    /// the series plotted against it.
    pub(crate) fn label_texts_of(
        &self,
        axis: &ChartAxis<'_>,
        is_value: bool,
        feeds: &dyn Fn(&ChartSeries<'_>) -> bool,
    ) -> Vec<String> {
        let format = axis.number_format.as_ref().map(|f| f.format_code.as_str());
        if !is_value {
            return self.categories.clone();
        }
        let values = || {
            self.series
                .iter()
                .filter(|s| feeds(s))
                .flat_map(|s| s.values.iter().copied())
        };
        let max = axis.max.unwrap_or_else(|| values().fold(0.0, f64::max));
        let min = axis.min.unwrap_or_else(|| values().fold(0.0, f64::min));
        // The top tick sits above the data: one more digit's room is what a rounded-up
        // maximum usually needs.
        let top = if max > 0.0 {
            let step = libm::pow(10f64, libm::log10(max).floor());
            (max / step).ceil() * step
        } else {
            max
        };
        // `c:dispUnits` divides what the labels say.
        let divisor = unit_divisor(Some(axis));
        vec![
            value_text(top / divisor, format),
            value_text(min / divisor, format),
        ]
    }

    /// [`Chart::label_extent`], reading a bar, line or area chart's primary value axis off
    /// the scale the plot will draw over `length` px rather than estimating it, since a
    /// scale stepping by 0.5 draws labels wider than its rounded top (`chart-layout.pptx`
    /// slide 1: `4.5` beside a top of `5`).
    pub(crate) fn side_label_extent(
        &self,
        axis: &ChartAxis<'_>,
        is_value: bool,
        length: f64,
        horizontal: bool,
    ) -> Result<(f64, f64), RenderError> {
        let texts = if is_value {
            self.value_scale_texts(axis, length, horizontal)?
        } else {
            None
        };
        match texts {
            Some(texts) => self.label_extent_of(axis, &texts),
            None => self.label_extent(axis, is_value),
        }
    }

    /// The labels of `axis`'s scale over `length` px, where `axis` is the primary value axis
    /// of a bar, line or area chart that does not stack.
    pub(crate) fn value_scale_texts(
        &self,
        axis: &ChartAxis<'_>,
        length: f64,
        horizontal: bool,
    ) -> Result<Option<Vec<String>>, RenderError> {
        let Some(primary) = self.value_axis.as_ref() else {
            return Ok(None);
        };
        if !std::ptr::eq(primary, axis)
            || matches!(self.chart_type, ChartType::Scatter | ChartType::Bubble)
            || stacking(self) != Stacking::None
        {
            return Ok(None);
        }
        let (lo, hi) = value_extent(
            self.series
                .iter()
                .filter(|s| s.axis_group != Some(AxisGroup::Secondary)),
        );
        if !lo.is_finite() || !hi.is_finite() || (lo == 0.0 && hi == 0.0) {
            return Ok(None);
        }
        let auto = fitted_range(self, Some(axis), length, horizontal, Padding::Category)?;
        let scale = build_scale(Some(axis), lo, hi, auto);
        if scale.is_degenerate() {
            return Ok(None);
        }
        let format = axis.number_format.as_ref().map(|f| f.format_code.as_str());
        let divisor = unit_divisor(Some(axis));
        Ok(Some(
            scale
                .ticks
                .iter()
                .map(|t| value_text(t / divisor, format))
                .collect(),
        ))
    }

    /// The widest label and the label height of an axis that draws labels.
    pub(crate) fn label_extent(
        &self,
        axis: &ChartAxis<'_>,
        is_value: bool,
    ) -> Result<(f64, f64), RenderError> {
        self.label_extent_of(axis, &self.label_texts(axis, is_value))
    }

    /// The widest of `texts` and the label height, drawn in `axis`'s text.
    pub(crate) fn label_extent_of(
        &self,
        axis: &ChartAxis<'_>,
        texts: &[String],
    ) -> Result<(f64, f64), RenderError> {
        let props = axis.text_properties;
        let mut widest = 0.0_f64;
        for t in texts {
            widest = widest.max(self.body_width(props, t)?);
        }
        Ok((widest, self.body_line_height(props)))
    }

    /// The distance between the label rows of a multi-level category axis: a line of its
    /// label text and 9.46 px (25.7355 px under 10 pt Calibri, `chart-combo.pptx` slides 11
    /// and 12: the rows' lines stood 25.736 and 25.735 px apart, the lowest 6.667 px above
    /// the frame's foot).
    pub(crate) fn level_step(&self, axis: &ChartAxis<'_>) -> f64 {
        self.body_line_height(axis.text_properties) + LEVEL_STEP_PADDING
    }

    /// The distance from a chart's category axis to the second pair's, when that is drawn
    /// too: a level row's step and a pixel more (`chart-combo.pptx` slide 3: 26.736 px).
    pub(crate) fn second_axis_step(&self, axis: &ChartAxis<'_>) -> f64 {
        self.level_step(axis) + SECOND_AXIS_ROOM
    }

    /// The line a flattened multi-level axis (`noMultiLvlLbl`) adds for each level under its
    /// labels: one line of text less 1 px (15.3 px under 10 pt Calibri, `chart-combo.pptx`
    /// slide 13).
    pub(crate) fn flattened_level_line(&self, axis: &ChartAxis<'_>) -> f64 {
        self.body_line_height(axis.text_properties) - FLATTENED_LINE_TRIM
    }

    /// How far the first and the last category labels reach past the plot's left and right
    /// edges, as `(left, right)`: half of each where the categories sit on the ticks
    /// ([`points_between_categories`]), since the end labels are centred on the plot's
    /// edges, and nothing otherwise.
    ///
    /// Measured in PowerPoint 16.113 for Mac on column, line and area charts of four
    /// categories in a 864 pt frame: under `midCat` the plot ended half the last label in
    /// from where it ended under `between` (5.2 pt for `C3`, 29.5 pt for `Last label here`,
    /// 1.15 pt for `i`, 9.6 pt for `C3` at 18 pt), and a first label wider than the value
    /// axis's band moved the plot's left edge to half of it in from the inset (30 pt for
    /// `First label here`). A deleted category axis, and a horizontal bar chart's categories
    /// up the side, moved nothing.
    pub(crate) fn end_label_halves(&self, axis: &ChartAxis<'_>) -> Result<(f64, f64), RenderError> {
        if points_between_categories(self)
            || matches!(self.chart_type, ChartType::Scatter | ChartType::Bubble)
        {
            return Ok((0.0, 0.0));
        }
        let props = axis.text_properties;
        let half = |text: Option<&String>| -> Result<f64, RenderError> {
            Ok(match text {
                Some(t) => self.body_width(props, t)? / 2.0,
                None => 0.0,
            })
        };
        let (first, last) = (
            half(self.categories.first())?,
            half(self.categories.last())?,
        );
        // A category axis running `maxMin` puts its first category on the right.
        Ok(if axis.reverse_order == Some(true) {
            (last, first)
        } else {
            (first, last)
        })
    }

    /// The share of its square a pie or doughnut keeps for its labels' room: 13/15 where
    /// they may stand outside the pie (`outEnd`, which is also where `bestFit`, the position
    /// a label that states none takes, puts them) or sit in a ring's width, 1 where they
    /// stand inside a pie. A pie of 260 px stood in the 300 px square a pie with labels at
    /// `ctr` or `inEnd` took (`chart-text.pptx` slides 10, 12 and 13), a doughnut of 83 px
    /// in 98 under the quarterly-results charts, whose labels were values and categories. A
    /// manual plot layout, and a doughnut with a label dragged by hand, keep their square.
    pub(crate) fn round_label_scale(&self) -> f64 {
        let round = matches!(self.chart_type, ChartType::Pie | ChartType::Doughnut);
        if !round || self.is_combo || self.plot_area_layout.is_some() {
            return 1.0;
        }
        let Some(series) = self.series.first() else {
            return 1.0;
        };
        let Some(labels) = resolve_series_data_labels(self, series) else {
            return 1.0;
        };
        let shown = [
            labels.show_value,
            labels.show_category_name,
            labels.show_series_name,
            labels.show_percent,
        ]
        .into_iter()
        .any(|flag| flag == Some(true));
        let outside = labels
            .position
            .is_none_or(|p| matches!(p, LabelPosition::OutEnd | LabelPosition::BestFit));
        let dragged = labels.per_point.iter().any(|l| l.layout.is_some());
        let doughnut = self.chart_type == ChartType::Doughnut;
        if shown && ((doughnut && !dragged) || (!doughnut && outside)) {
            ROUND_LABEL_SCALE
        } else {
            1.0
        }
    }

    /// A unit label's line box as drawn, `(width, height)`: turned, its line runs up the
    /// page.
    pub(crate) fn unit_label_extent(&self, label: &UnitLabel) -> (f64, f64) {
        let along = self.measure(&label.look, &label.text);
        let across = label.size() * self.line_ratio(&label.look);
        if label.turn == 0.0 {
            (along, across)
        } else {
            (across, along)
        }
    }

    /// The share of its size one line of `look` takes, and of that the share above the
    /// baseline: the measurer's line height and ascender ratios.
    fn line_ratio(&self, look: &TextLook) -> f64 {
        let m = measured(look);
        self.measurer()
            .get_line_height_ratio(m.face.as_deref(), m.ea_face.as_deref())
    }

    /// How far below its top a line of `look` stands its baseline, px.
    pub(crate) fn look_ascent(&self, look: &TextLook) -> f64 {
        let m = measured(look);
        pt_px(look.size_pt)
            * self
                .measurer()
                .get_ascender_ratio(m.face.as_deref(), m.ea_face.as_deref())
    }

    /// The text of a unit label in its line box: its baseline an ascent in from the edge its
    /// glyphs' tops face.
    pub(crate) fn unit_label_items(
        &self,
        label: &UnitLabel,
        line: Rect,
    ) -> Result<Vec<Item>, RenderError> {
        let ascent = self.look_ascent(&label.look);
        let (fill, outline) = &label.frame;
        let mut out: Vec<Item> = self
            .env
            .stated_rect(
                fill.as_ref(),
                outline.as_ref(),
                padded(line, label.turn),
                0.0,
            )?
            .into_iter()
            .collect();
        out.extend(self.unit_label_text(label, line, ascent)?);
        Ok(out)
    }

    fn unit_label_text(
        &self,
        label: &UnitLabel,
        line: Rect,
        ascent: f64,
    ) -> Result<Vec<Item>, RenderError> {
        if label.turn == 0.0 {
            return self.label(
                &label.look,
                &label.text,
                (line.x, line.y + ascent),
                Anchor::Start,
                None,
            );
        }
        // Turned upward the text ends at the box's top; turned downward it starts there,
        // its tops facing right.
        let (x, anchor) = if label.turn < 0.0 {
            (line.x + ascent, Anchor::End)
        } else {
            (line.x + line.w - ascent, Anchor::Start)
        };
        self.label(
            &label.look,
            &label.text,
            (x, line.y),
            anchor,
            Some((label.turn, x, line.y)),
        )
    }
}

/// A text part's box around its line `line`, grown by a title's padding: across the line
/// by [`TITLE_PAD_X`] and along it by [`TITLE_PAD_Y`], swapped for a turned line.
pub(crate) fn padded(line: Rect, turn: f64) -> Rect {
    let (px, py) = if turn == 0.0 {
        (TITLE_PAD_X, TITLE_PAD_Y)
    } else {
        (TITLE_PAD_Y, TITLE_PAD_X)
    };
    Rect::new(
        line.x - px,
        line.y - py,
        line.w + 2.0 * px,
        line.h + 2.0 * py,
    )
}

/// Where a unit label's box stands once its own `c:layout` moves it: an `edge` position is
/// the box's corner, and the text keeps a title's padding inside it (measured on
/// `chart-layout.pptx` slide 1, a label at `x` 0.3, `y` 0.05 whose text began 3 pt right of
/// 0.3 of the frame).
pub(crate) fn unit_label_placed(label: &UnitLabel, w: f64, h: f64, auto: Rect) -> Rect {
    let Some(layout) = label.layout.as_ref() else {
        return auto;
    };
    let mut placed = resolve_layout(Some(layout), w, h, auto);
    if layout.x.is_some() && !is_factor(layout.x_mode) {
        placed.x += TITLE_PAD_X;
    }
    if layout.y.is_some() && !is_factor(layout.y_mode) {
        placed.y += TITLE_PAD_Y;
    }
    placed
}

/// Where a title's text anchor (its middle, on its baseline) sits in its box when drawn
/// turned by `turn` degrees: along the box's middle, one padding and `ascent` in from the
/// edge the text's top faces.
pub(crate) fn title_text_anchor(title_box: Rect, ascent: f64, turn: f64) -> Rect {
    let (x, y) = if turn < -45.0 {
        (
            title_box.x + TITLE_PAD_Y + ascent,
            title_box.y + title_box.h / 2.0,
        )
    } else if turn > 45.0 {
        (
            title_box.x + title_box.w - TITLE_PAD_Y - ascent,
            title_box.y + title_box.h / 2.0,
        )
    } else {
        (
            title_box.x + title_box.w / 2.0,
            title_box.y + TITLE_PAD_Y + ascent,
        )
    };
    Rect::new(x, y, 0.0, 0.0)
}
