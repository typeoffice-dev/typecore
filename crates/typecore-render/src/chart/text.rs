//! The look of a chart's text and where its tick labels stand against their axis
//! (SlideGlance 1's chart `common.rs` text helpers and `script_faces.rs`).

use std::collections::BTreeMap;

use typecore_color::ResolvedColor;
use typecore_draw::Item;
use typecore_font::text_measurer::FaceExtents;
use typecore_font::{AdvanceGrid, ScriptFontContext, split_by_script};
use typecore_model::chart::{ChartAxis, ChartData, ChartDataLabels, ManualLayout, stated_turn};
use typecore_model::resolve::{Palette, Theme};
use typecore_model::schema::a;
use typecore_text::chart::{
    ChartText, ChartTheme, TextLook, TitleKind, UNSTATED_BODY_PT, UNSTATED_TITLE_FACE,
    UNSTATED_TITLE_PT, body_look, stated_bold, stated_color, stated_face, stated_faces,
    stated_size_pt, title_text,
};
use typecore_text::drawn::{
    label::Anchor, label::LabelRun, label::line_faces, label::line_size_px, label::line_width,
    label::width,
};

use super::common::pt_px;
use super::context::Chart;
use super::paint::Outline;
use super::scale::display_unit;
use super::style::{StyleLook, scheme};
use crate::error::RenderError;
use crate::spec::FillSpec;
use crate::ui_language::unit_name;

/// The face body text is measured in where nothing states one and the theme names no
/// minor font.
pub(crate) const UNSTATED_BODY_FACE: &str = "Calibri";

/// The steps PowerPoint 16.114 for Mac measures the text of a chart in: a letter advances the
/// nearest of them to its face's own advance, and the ascent and the descent of a line are the
/// ones under the face's ([`steps_under`]). The plot areas of the decks of
/// `testing/powerpoint-probes/chart-drawing` stand by these within 0.0001 pt, where they stand
/// by the numbers of the faces themselves within 0.02.
pub(crate) const TEXT_GRID: AdvanceGrid = AdvanceGrid::TwoHundredths;

/// How little under a whole step a length still counts as it, in steps: float noise only.
const WHOLE_STEP: f64 = 1e-6;

/// `share` of a line of `size` px as a chart measures it: down to a step of [`TEXT_GRID`], again
/// as a share of the size.
pub(crate) fn steps_under(share: f64, size: f64) -> f64 {
    if size <= 0.0 {
        return share;
    }
    let step = TEXT_GRID.step_px();
    (share * size / step + WHOLE_STEP).floor() * step / size
}

/// `px` at the nearest whole point, a length halfway between two at the longer one, as the first
/// line of a title in 8 pt Arial, 7.5 pt under the top of its text, stood 8 pt under it
/// (`testing/powerpoint-probes/chart-plot-area`).
pub(crate) fn whole_points(px: f64) -> f64 {
    pt_px((px / pt_px(1.0) + 0.5 + WHOLE_STEP).floor())
}

/// The size a unit label stated as rich text draws at when its runs state none: 18 pt, as
/// a chart title does.
const UNSTATED_RICH_UNIT_PT: f64 = 18.0;

/// The most characters of one title or label a chart draws, over twenty times the longest title
/// of the corpus. A long one is broken into lines by measuring what stands on them again with
/// every word.
pub(crate) const LABEL_CHARACTERS: usize = 1 << 10;

/// `text` up to [`LABEL_CHARACTERS`].
pub(crate) fn label_within(mut text: String) -> String {
    let end = text.char_indices().nth(LABEL_CHARACTERS);
    if let Some((end, _)) = end {
        text.truncate(end);
    }
    text
}

/// `text` up to [`LABEL_CHARACTERS`], a line and a run each counted as one.
pub(crate) fn title_within(mut text: ChartText) -> ChartText {
    let mut left = LABEL_CHARACTERS;
    let mut lines = 0;
    for line in &mut text.lines {
        if left == 0 {
            break;
        }
        left -= 1;
        lines += 1;
        let mut runs = 0;
        for run in line.iter_mut() {
            if left == 0 {
                break;
            }
            left -= 1;
            runs += 1;
            let text = &mut run.run.text;
            let end = text.char_indices().nth(left).map(|(end, _)| end);
            match end {
                Some(end) => {
                    text.truncate(end);
                    left = 0;
                }
                None => left -= text.chars().count(),
            }
        }
        line.truncate(runs);
    }
    text.lines.truncate(lines);
    text
}

/// The faces a chart's text falls back to that are the renderer's choice, not the document's:
/// [`UNSTATED_BODY_FACE`] and [`UNSTATED_TITLE_FACE`], each unless the theme's minor font or
/// a text body of the chart states it. The chart's text is measured and drawn with these
/// asked as names the chain added ([`typecore_font::ChosenFaces`]), so a face installed on
/// the machine never answers them.
pub(crate) fn chosen_faces(schemes: &Theme<'_>, chart: &ChartData<'_>) -> Vec<&'static str> {
    let mut stated: Vec<String> = chart_bodies(chart)
        .into_iter()
        .flat_map(|body| stated_faces(schemes, body))
        .collect();
    stated.extend(chart.theme_minor_font.iter().cloned());
    [UNSTATED_BODY_FACE, UNSTATED_TITLE_FACE]
        .into_iter()
        .filter(|face| !stated.iter().any(|s| s.eq_ignore_ascii_case(face)))
        .collect()
}

/// Every text body a chart's text reads: the chart space's, its title's, each axis's (its
/// title, tick labels and display units label), the legend's and its entries', the data
/// labels' of the chart and of each series (each point's too), each trendline label's and
/// the data table's.
fn chart_bodies<'a>(chart: &ChartData<'a>) -> Vec<&'a a::TextBody> {
    let mut bodies: Vec<&a::TextBody> = Vec::new();
    bodies.extend(chart.text_properties);
    bodies.extend(chart.title_rich);
    bodies.extend(chart.title_text_properties);
    let axes = [
        chart.category_axis.as_ref(),
        chart.value_axis.as_ref(),
        chart.secondary_value_axis.as_ref(),
        chart.secondary_category_axis.as_ref(),
        chart.series_axis.as_ref(),
    ];
    for axis in axes.into_iter().flatten() {
        bodies.extend(axis.title_rich);
        bodies.extend(axis.title_text_properties);
        bodies.extend(axis.text_properties);
        if let Some(label) = axis.display_units.as_ref().and_then(|d| d.label.as_ref()) {
            bodies.extend(label.rich);
            bodies.extend(label.text_properties);
        }
    }
    if let Some(legend) = chart.legend.as_ref() {
        bodies.extend(legend.text_properties);
        bodies.extend(legend.entries.iter().filter_map(|e| e.text_properties));
    }
    let mut labels = |l: &ChartDataLabels<'a>| {
        bodies.extend(l.text_properties);
        for point in l.per_point.iter() {
            bodies.extend(point.text);
            bodies.extend(point.labels.text_properties);
        }
    };
    if let Some(l) = chart.data_labels.as_ref() {
        labels(l);
    }
    for series in &chart.series {
        if let Some(l) = series.data_labels.as_ref() {
            labels(l);
        }
    }
    for series in &chart.series {
        for trendline in &series.trendlines {
            if let Some(label) = trendline.label.as_ref() {
                bodies.extend(label.text);
                bodies.extend(label.text_properties);
            }
        }
    }
    if let Some(table) = chart.data_table.as_ref() {
        bodies.extend(table.text_properties);
    }
    bodies
}

impl Chart<'_, '_> {
    /// The look of body text (labels, legend entries, tick labels) stating `body`.
    pub(crate) fn body_look(&self, body: Option<&a::TextBody>) -> Result<TextLook, RenderError> {
        Ok(body_look(
            &self.env.schemes,
            &self.env.palette,
            &self.env.theme,
            body,
            self.text_properties,
        )?)
    }

    /// The size, px, body text stating `body` draws at.
    pub(crate) fn body_size_px(&self, body: Option<&a::TextBody>) -> f64 {
        pt_px(
            stated_size_pt(body)
                .or_else(|| stated_size_pt(self.text_properties))
                .unwrap_or(UNSTATED_BODY_PT),
        )
    }

    /// The face body text stating `body` is measured in: what it states, else the chart
    /// space's, else the theme's minor face, else Calibri.
    pub(crate) fn body_face(&self, body: Option<&a::TextBody>) -> String {
        stated_face(&self.env.schemes, body)
            .or_else(|| stated_face(&self.env.schemes, self.text_properties))
            .or_else(|| self.theme_minor_font.clone().filter(|f| !f.is_empty()))
            .unwrap_or_else(|| UNSTATED_BODY_FACE.to_owned())
    }

    /// How far `text` advances in the look of body text stating `body`, measured in the
    /// face body text is measured in.
    pub(crate) fn body_width(
        &self,
        body: Option<&a::TextBody>,
        text: &str,
    ) -> Result<f64, RenderError> {
        let mut look = self.body_look(body)?;
        look.face = Some(self.body_face(body));
        Ok(self.measure(&look, text))
    }

    /// The height of one line of body text stating `body`, px.
    pub(crate) fn body_line_height(&self, body: Option<&a::TextBody>) -> f64 {
        let metrics = self.body_metrics(body);
        self.body_size_px(body) * (metrics.ascent + metrics.descent)
    }

    /// The vertical metrics of the face body text stating `body` is measured in
    /// ([`Chart::face_metrics`]). A tick label's line is the face's single-line extent:
    /// the plot's top and foot stand by it in every face measured
    /// (`testing/powerpoint-probes/chart-plot-area`, [`crate::chart::layout`]).
    pub(crate) fn body_metrics(&self, body: Option<&a::TextBody>) -> FaceExtents {
        let face = self.body_face(body);
        let ea = self.theme_minor_font_ea.as_deref();
        self.face_metrics((Some(&face), ea), self.body_size_px(body))
    }

    /// The vertical metrics of the face `look` is measured in.
    pub(crate) fn look_metrics(&self, look: &TextLook) -> FaceExtents {
        let look = measured(look);
        let faces = (look.face.as_deref(), look.ea_face.as_deref());
        self.face_metrics(faces, pt_px(look.size_pt))
    }

    /// How far a line of body text stating `body` stands its baseline below its top, px.
    pub(crate) fn body_ascent(&self, body: Option<&a::TextBody>) -> f64 {
        let face = self.body_face(body);
        self.body_size_px(body)
            * self
                .measurer()
                .get_ascender_ratio(Some(&face), self.theme_minor_font_ea.as_deref())
    }

    /// How far `text` drawn in `look` advances, in px.
    pub(crate) fn measure(&self, look: &TextLook, text: &str) -> f64 {
        line_width(
            self.measurer(),
            &[LabelRun {
                text: text.to_owned(),
                props: measured(look).props(),
            }],
        )
    }

    /// One line of `text` in `look`, placed as `anchor` says at `(x, baseline)` and turned
    /// by `turn` about its point where given.
    pub(crate) fn label(
        &self,
        look: &TextLook,
        text: &str,
        at: (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let text = ChartText {
            lines: vec![vec![measured(look).run(text)]],
        };
        self.text(&text, at, anchor, turn)
    }

    /// The East Asian face `text` draws its East Asian characters in, `None` for text with
    /// none or a theme naming no face for them (the theme's `a:ea`, else its entry for the
    /// text's script, `Jpan`, `Hang`, `Hans` and `Hant` alike).
    pub(crate) fn east_asian_face_of(&self, text: &str) -> Option<String> {
        if !holds_east_asian(text) {
            return None;
        }
        if self.theme_minor_font_ea.is_none() && self.theme_minor_script_fonts.is_empty() {
            return None;
        }
        let scripts =
            ScriptFontContext::new(BTreeMap::new(), self.theme_minor_script_fonts.clone());
        self.theme_minor_font_ea
            .as_deref()
            .or_else(|| scripts.fallback_for_run(text, self.env.theme.lang.as_deref(), None))
            .filter(|face| !face.is_empty())
            .map(str::to_owned)
    }
}

/// Whether `text` holds characters of the East Asian scripts.
pub(crate) fn holds_east_asian(text: &str) -> bool {
    split_by_script(text).iter().any(|part| part.script.is_ea())
}

/// The share of a line's size an East Asian title's baseline stands lower than a Latin
/// one's (6.8 px at 18.67 px for Hangul, Simplified and Traditional Chinese, 5.5 for
/// Japanese).
const EAST_ASIAN_BASELINE_SHARE: f64 = 0.36;

impl Chart<'_, '_> {
    /// The text of a title (or an axis title) of `text`: its typed `rich` body when that
    /// still holds `text`, else `text` drawn as `props` (its `c:txPr`) states.
    pub(crate) fn title_text(
        &self,
        kind: TitleKind,
        text: &str,
        rich: Option<&a::TextBody>,
        props: Option<&a::TextBody>,
    ) -> Result<ChartText, RenderError> {
        Ok(title_within(title_text(
            &self.env.schemes,
            &self.env.palette,
            &self.env.theme,
            kind,
            text,
            rich,
            props,
        )?))
    }

    /// The width of the widest line of `text`, px.
    pub(crate) fn text_width(&self, text: &ChartText) -> f64 {
        width(self.measurer(), &text.label_lines())
    }

    /// The vertical metrics a chart lays its text of `size` px out by in the faces `latin` and
    /// `ea`, as shares of the size: the face's own, or where the measurer holds no faces, the
    /// extent and the ascent its ratios give, each down to a step of [`TEXT_GRID`].
    pub(crate) fn face_metrics(
        &self,
        (latin, ea): (Option<&str>, Option<&str>),
        size: f64,
    ) -> FaceExtents {
        let measurer = self.measurer();
        let face = measurer.face_extents(latin, ea).unwrap_or_else(|| {
            let line = measurer.get_line_height_ratio(latin, ea);
            let ascent = measurer.get_ascender_ratio(latin, ea);
            FaceExtents {
                ascent,
                descent: line - ascent,
                hhea_line: line,
                east_asian: false,
            }
        });
        let ascent = steps_under(face.ascent, size);
        let descent = steps_under(face.descent, size);
        let gap = (face.hhea_line - face.ascent - face.descent).max(0.0);
        FaceExtents {
            ascent,
            descent,
            hhea_line: ascent + descent + steps_under(gap, size),
            east_asian: face.east_asian,
        }
    }

    /// The height of a title's lines one under the other, px: each line its size times
    /// the larger of its face's single-line extent and its `hhea` line, gap included, or
    /// in an East Asian face 1.3 times its single-line extent.
    ///
    /// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/chart-plot-area`):
    /// the boxes of chart titles and of axis titles along the bottom and up the left, at 8
    /// to 32 pt in Calibri, Arial, Times New Roman, Corbel, Consolas, Aptos, Verdana and
    /// Cambria, stood that line plus 1.5 pt above and below it within 0.02 px. Arial's
    /// `hhea` line (1.15 em) is the larger of its two, Corbel's single-line extent (1.2207
    /// em against 1.2075). Latin titles at 10, 18 and 32 pt in Malgun Gothic, Batang,
    /// Gulim, Meiryo, MingLiU, MS Gothic, MS PGothic, MS Mincho, SimHei, SimSun, Yu Gothic
    /// and Yu Mincho, whose `OS/2` code pages name a Japanese, Chinese or Korean one, stood
    /// 1.3 times the extent within 0.02 px, whatever their `hhea` line; titles of two and
    /// three paragraphs, of paragraphs of two sizes and of lines broken by `a:br` stood
    /// their lines summed.
    pub(crate) fn title_height(&self, text: &ChartText) -> f64 {
        text.label_lines()
            .iter()
            .map(|line| self.title_line_height(line))
            .sum()
    }

    /// What one line of a title takes of [`Chart::title_height`], px.
    pub(crate) fn title_line_height(&self, line: &[LabelRun]) -> f64 {
        line_size_px(line) * title_line_share(self.title_metrics(line))
    }

    /// How far a title's first baseline stands below the top of its text, px, rounded to
    /// the whole point: the line less the face's descent at the line's size, or in an East
    /// Asian face the ascent and half of what the line adds to the extent. Every title of
    /// the probe [`Chart::title_height`] names stood its baseline that far below the box's
    /// padding, within the 0.24 pt PowerPoint's PDF states positions on.
    pub(crate) fn title_ascent(&self, text: &ChartText) -> f64 {
        text.label_lines().first().map_or(0.0, |line| {
            let face = self.title_metrics(line).face_line();
            whole_points(line_size_px(line) * (face.line - face.descent))
        })
    }

    fn title_metrics(&self, line: &[LabelRun]) -> FaceExtents {
        self.face_metrics(line_faces(line), line_size_px(line))
    }

    /// How far the first baseline of `text` stands lower than a Latin line's, px: a line
    /// holding East Asian characters stands lower in its box. PowerPoint 16.113 for Mac
    /// drew a 14 pt title in Malgun Gothic, Microsoft YaHei and Microsoft JhengHei 6.8 px
    /// under where the same title in Arial stood, and one in Yu Gothic 5.5: a share of the
    /// size for all four scripts alike.
    pub(crate) fn baseline_extra(&self, text: &ChartText) -> f64 {
        let Some(line) = text.lines.first() else {
            return 0.0;
        };
        if line
            .iter()
            .any(|r| self.east_asian_face_of(&r.run.text).is_some())
        {
            first_size(text) * EAST_ASIAN_BASELINE_SHARE
        } else {
            0.0
        }
    }
}

/// The share of its size a title's line takes ([`Chart::title_height`]): the face's own line.
fn title_line_share(metrics: FaceExtents) -> f64 {
    metrics.face_line().line
}

/// The largest size on the first line of `text`, px: the size the title's baseline is
/// seated by.
pub(crate) fn first_size(text: &ChartText) -> f64 {
    text.label_lines()
        .first()
        .map_or(pt_px(UNSTATED_TITLE_PT), |l| line_size_px(l))
}

/// `look` with the face it is measured in where it names none.
pub(crate) fn measured(look: &TextLook) -> TextLook {
    let mut look = look.clone();
    if look.face.is_none() {
        look.face = Some(UNSTATED_BODY_FACE.to_owned());
    }
    look
}

/// The chart's language for its Han text: the first Korean, Japanese or Chinese tag (`@lang`
/// or `@altLang`) a run of its text states, in the chart space's text, then its title,
/// axes, legend and data labels.
pub(crate) fn chart_language(chart: &ChartData<'_>) -> Option<String> {
    let axes = [
        chart.category_axis.as_ref(),
        chart.value_axis.as_ref(),
        chart.secondary_value_axis.as_ref(),
        chart.series_axis.as_ref(),
    ];
    let mut bodies: Vec<&a::TextBody> = Vec::new();
    bodies.extend(chart.text_properties);
    bodies.extend(chart.title_rich);
    bodies.extend(chart.title_text_properties);
    for axis in axes.into_iter().flatten() {
        bodies.extend(
            [
                axis.title_rich,
                axis.title_text_properties,
                axis.text_properties,
            ]
            .into_iter()
            .flatten(),
        );
    }
    if let Some(legend) = chart.legend.as_ref() {
        bodies.extend(legend.text_properties);
    }
    if let Some(labels) = chart.data_labels.as_ref() {
        bodies.extend(labels.text_properties);
    }
    bodies.into_iter().find_map(body_language)
}

/// The first East Asian language a body's runs state.
fn body_language(body: &a::TextBody) -> Option<String> {
    body.p.iter().find_map(|p| {
        let runs = p.choice.iter().filter_map(|c| match c {
            a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref(),
            a::TextParagraphChoiceChoice::Fld(f) => f.r_pr.as_deref(),
            _ => None,
        });
        runs.chain(p.end_para_r_pr.as_deref()).find_map(|props| {
            [props.lang.as_deref(), props.alt_lang.as_deref()]
                .into_iter()
                .flatten()
                .find(|tag| is_east_asian_language(tag))
                .map(str::to_owned)
        })
    })
}

/// Whether a language tag names Korean, Japanese or Chinese.
fn is_east_asian_language(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    ["ko", "ja", "zh"]
        .iter()
        .any(|code| tag == *code || tag.starts_with(&format!("{code}-")))
}

/// The label `c:dispUnitsLbl` draws beside its axis: what it says and the text it says it
/// in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnitLabel {
    pub text: String,
    pub look: TextLook,
    /// Degrees clockwise the text is turned by: -90 reads upward.
    pub turn: f64,
    /// `c:layout/c:manualLayout`: where the label's box is moved to.
    pub layout: Option<ManualLayout>,
    /// What its `c:spPr` states of the box's fill and border.
    pub frame: (Option<FillSpec>, Option<Outline>),
}

impl UnitLabel {
    /// The text size, px.
    pub(crate) fn size(&self) -> f64 {
        pt_px(self.look.size_pt)
    }
}

/// The display-unit label `axis` draws, or `None` when it states no `c:dispUnitsLbl`.
///
/// Measured in PowerPoint 16.113.4 for Mac on `chart-layout.pptx` slide 1: `c:dispUnits`
/// with no `c:dispUnitsLbl` divides the labels and draws no name. An empty
/// `c:dispUnitsLbl` draws the unit's name in the chart's body face at 10 pt bold, turned to
/// read upward beside an axis up the side and level under one along the bottom; a
/// `custUnit` names itself `x 1000`. A label stating `c:tx/c:rich` with runs that state no
/// size or face draws them 18 pt Arial, not bold, as an unstated chart title draws, and in the
/// theme's minor face, bold, where their paragraph states defaults, as a title does. A
/// `c:txPr` whose `a:bodyPr rot="0"` sets it level, its size, weight and colour applying.
/// PowerPoint writes the unit's name in its interface language; the name is drawn in the
/// language the caller passes ([`crate::renderer::Renderer::ui_language`]) and a label stating
/// its own text is drawn as written in every language.
pub(crate) fn unit_label(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    upright: bool,
) -> Result<Option<UnitLabel>, RenderError> {
    let Some(units) = axis.display_units.as_ref() else {
        return Ok(None);
    };
    let Some(label) = units.label.as_ref() else {
        return Ok(None);
    };
    let props = label.text_properties;
    let text = label.text.clone().filter(|t| !t.is_empty()).or_else(|| {
        match units.custom.filter(|v| *v > 0.0) {
            Some(custom) => Some(format!("x {}", super::common::value_text(custom, None))),
            None => display_unit(units)
                .1
                .and_then(|token| unit_name(chart.env.ui_language, token))
                .map(str::to_owned),
        }
    });
    let Some(text) = text else {
        return Ok(None);
    };
    // A `c:txPr` names the turn its `a:bodyPr @rot` gives; one with no `@rot` reads as 0
    // and sets the label level.
    let unstated_turn = if upright { -90.0 } else { 0.0 };
    let turn = props.map_or(unstated_turn, |p| stated_turn(p).unwrap_or(0.0));
    let schemes = &chart.env.schemes;
    let mut look = chart.body_look(props)?;
    if let Some(rich) = label.rich {
        look.size_pt = stated_size_pt(Some(rich))
            .or_else(|| stated_size_pt(props))
            .unwrap_or(UNSTATED_RICH_UNIT_PT);
        let defaults = states_defaults(rich);
        look.face = Some(
            stated_face(schemes, Some(rich))
                .or_else(|| stated_face(schemes, props))
                .unwrap_or_else(|| {
                    if defaults {
                        chart.body_face(props)
                    } else {
                        UNSTATED_TITLE_FACE.to_owned()
                    }
                }),
        );
        look.bold = stated_bold(Some(rich))
            .or_else(|| stated_bold(props))
            .unwrap_or(defaults);
        if let Some(color) = stated_color(&chart.env.palette, Some(rich))? {
            look.color = color;
        }
    } else {
        look.face = Some(chart.body_face(props));
        look.bold = stated_bold(props).unwrap_or(true);
    }
    look.italic = false;
    Ok(Some(UnitLabel {
        text: label_within(text),
        look,
        turn,
        layout: label.layout,
        frame: chart.env.look(&label.look)?,
    }))
}

/// Whether a paragraph of `rich` states what its runs are drawn in by default.
fn states_defaults(rich: &a::TextBody) -> bool {
    let mut stated = rich.p.iter().filter_map(|p| p.p_pr.as_deref());
    stated.any(|p| p.def_r_pr.is_some())
}

/// What the theme and the chart style give `data`'s text: the theme's minor faces, the
/// style's text colour, else the theme's `tx1`, and the chart's East Asian language.
pub(crate) fn chart_theme(
    data: &ChartData<'_>,
    style: &StyleLook,
    palette: &Palette,
) -> Result<ChartTheme, RenderError> {
    let text_color = match style.look.as_ref().and_then(|l| l.text_color) {
        Some(color) => color,
        None => match data.theme_text_color {
            Some(rgb) => ResolvedColor::opaque(rgb),
            None => scheme(palette, "tx1")?,
        },
    };
    Ok(ChartTheme {
        minor_face: data.theme_minor_font.clone(),
        minor_ea_face: data.theme_minor_font_ea.clone(),
        text_color,
        lang: chart_language(data),
        space_size_pt: stated_size_pt(data.text_properties),
    })
}
