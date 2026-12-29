//! The titles of a chart and of its axes: what they say, the lines their text breaks into and the box it
//! takes.

use typecore_model::chart::ChartAxis;
use typecore_text::chart::{ChartText, TitleKind, automatic_title_text};

use crate::chart::context::Chart;
use crate::chart::layout_metrics::{AXIS_TITLE_SHARE, TITLE_PAD_X, TITLE_PAD_Y};
use crate::chart::scale::Rect;
use crate::chart::text::title_within;
use crate::error::RenderError;
use crate::ui_language::{self, UiLanguage};

/// The share of the frame's side an axis title turned across its axis may take, less
/// [`TITLE_WRAP_MARGIN`] px.
const TITLE_WRAP_SHARE: f64 = 0.2;
const TITLE_WRAP_MARGIN: f64 = 5.0;
/// The share of the frame's width a chart title's box may take before its text breaks
/// ([`Chart::chart_title_text`]).
pub(crate) const CHART_TITLE_WRAP_SHARE: f64 = 0.8;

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
            Title::Automatic(text) => title_within(automatic_title_text(
                &self.env.schemes,
                &self.env.palette,
                &self.env.theme,
                text,
                self.title_text_properties,
            )?),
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
        let mut height = 0.0;
        let kept = typed
            .label_lines()
            .iter()
            .take_while(|line| {
                height += self.title_line_height(line);
                height + 2.0 * TITLE_PAD_Y <= limit
            })
            .count()
            .max(1);
        let mut lines = typed.lines;
        let dropped = kept < lines.len();
        lines.truncate(kept);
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
