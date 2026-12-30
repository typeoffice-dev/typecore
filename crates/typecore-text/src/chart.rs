//! A chart's text as it draws: the typed runs of its titles and the look of its labels,
//! each run's properties and colour resolved.
//!
//! A chart's text does not take the slide's text inheritance. SlideGlance 1 measured its
//! rules in PowerPoint 16.113 for Mac (`chart-text.pptx`):
//!
//! * A title whose `c:rich` body states run properties draws each run as its own `a:rPr`
//!   says, over the paragraph's `a:defRPr`, over 18 pt, not bold, black, in Arial. Its
//!   `c:txPr` does not reach it. A paragraph stating an `a:defRPr` draws, where the
//!   properties state none, in the theme's minor face, bold, in the chart's text colour, at a
//!   size the chart space's `c:txPr` gives ([`paragraph_default_pt`]); one stating none in
//!   Arial and black. Every paragraph is a line of its own.
//! * A title with no typed body (its text read from a cell, or the automatic one) draws as
//!   such a paragraph under its `c:txPr`'s first paragraph.
//! * Body text (tick, data and legend labels) draws in what its own text properties state,
//!   then what the chart space's `c:txPr` states, then 10 pt in the theme's minor face and
//!   the chart style's text colour or `tx1`.
//!
//! A run's East Asian slot names the theme's minor East Asian face where the theme names
//! one; an empty slot is left for the font crate to fill per script.

use typecore_color::ResolvedColor;
use typecore_font::text_model::{RunProperties, UnderlineType};
use typecore_model::resolve::{ColorError, Palette, Theme, Typeface};
use typecore_model::schema::a;
use typecore_units::Pt;

use crate::drawn::label::{LabelRun, break_text, line_width};

/// The size a chart title or an axis title draws at where its text states none.
pub const UNSTATED_TITLE_PT: f64 = 18.0;
/// The size body text draws at where neither it nor the chart space states one.
pub const UNSTATED_BODY_PT: f64 = 10.0;
/// The face a title draws in where its text states none.
pub const UNSTATED_TITLE_FACE: &str = "Arial";

/// What a chart's theme and style give its text.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartTheme {
    /// The theme's minor Latin face.
    pub minor_face: Option<String>,
    /// The theme's minor East Asian face, where it names one.
    pub minor_ea_face: Option<String>,
    /// The colour text stating none draws in, but for a typed title stating no paragraph
    /// defaults: the chart style's text colour, else `tx1`.
    pub text_color: ResolvedColor,
    /// The chart's East Asian language, which its Han text is drawn by: the first Korean,
    /// Japanese or Chinese tag its text states.
    pub lang: Option<String>,
    /// The size the chart space's text properties state, pt.
    pub space_size_pt: Option<f64>,
}

/// Which title a text body belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleKind {
    /// The chart's own title.
    Chart,
    /// An axis's title.
    Axis,
}

/// The size a paragraph of a `kind` title that states `a:defRPr` but no size draws at,
/// under a chart space stating `space_pt`: an axis title at the chart space's size, the
/// chart title at 1.2 times it; both at 10 pt where the chart space states none.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/chart-plot-area`,
/// `unstated-*` and `space-sizes`): under chart spaces stating 8, 12, 14, 18 and 24 pt the
/// chart title's box stood the lines of 9.6, 14.4, 16.8, 21.6 and 28.8 pt (its PDF stating
/// the text at the whole point) and the axis titles' boxes those of the stated size, bold,
/// in the theme's minor face; under one stating none both drew at 10 pt, over
/// presentations whose default text style stated 14 or 24 pt or nothing. A title stating
/// no paragraph properties drew at 18 pt in Arial, not bold, under all of them.
pub fn paragraph_default_pt(kind: TitleKind, space_pt: Option<f64>) -> f64 {
    match (kind, space_pt) {
        (_, None) => PARAGRAPH_DEFAULT_PT,
        (TitleKind::Axis, Some(size)) => size,
        (TitleKind::Chart, Some(size)) => CHART_TITLE_SCALE * size,
    }
}

/// [`paragraph_default_pt`] under a chart space stating no size.
const PARAGRAPH_DEFAULT_PT: f64 = 10.0;
/// How much larger than the chart space's text [`paragraph_default_pt`] draws the chart
/// title.
const CHART_TITLE_SCALE: f64 = 1.2;

/// One run of chart text and its colour.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartRun {
    pub run: LabelRun,
    pub color: ResolvedColor,
}

/// Chart text: one line to a paragraph.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartText {
    pub lines: Vec<Vec<ChartRun>>,
}

/// How a run of chart text draws.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLook {
    pub size_pt: f64,
    pub face: Option<String>,
    pub ea_face: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: ResolvedColor,
    /// The language the run is measured and drawn in.
    pub lang: Option<String>,
}

impl TextLook {
    /// What a typed title draws as where its text states nothing: 18 pt, not bold, black,
    /// Arial (black whatever the theme's `dk1`: PowerPoint exported a title of a deck whose
    /// `dk1` was `FF0000` in `000000`).
    pub fn title(theme: &ChartTheme) -> Self {
        Self {
            size_pt: UNSTATED_TITLE_PT,
            face: Some(UNSTATED_TITLE_FACE.to_owned()),
            ea_face: theme.minor_ea_face.clone(),
            bold: false,
            italic: false,
            underline: false,
            color: ResolvedColor::opaque(typecore_color::Rgb::new(0, 0, 0)),
            lang: theme.lang.clone(),
        }
    }

    /// What a title of `kind` draws as where its paragraph states defaults or it has no typed
    /// body: in the theme's minor face, bold, at [`paragraph_default_pt`], in the chart's text
    /// colour.
    ///
    /// PowerPoint 16.114 for Mac drew so the typed titles whose paragraph stated an empty
    /// `a:defRPr`, a series' name as the automatic title and the titles read from a cell, in
    /// the `tx1` of the slide's and of the chart's theme override and in white under the chart
    /// styles of white text (`testing/powerpoint-probes/theme-overrides`, `titles`).
    pub fn title_defaults(theme: &ChartTheme, kind: TitleKind) -> Self {
        let unstated = Self::title(theme);
        let face = theme.minor_face.clone().filter(|f| !f.is_empty());
        Self {
            size_pt: paragraph_default_pt(kind, theme.space_size_pt),
            face: face.or(unstated.face),
            bold: true,
            color: theme.text_color,
            ..unstated
        }
    }

    /// The properties a run drawn in this look is measured with.
    pub fn props(&self) -> RunProperties {
        RunProperties {
            font_size: Some(Pt::new(self.size_pt)),
            font_family: self.face.clone(),
            font_family_ea: self.ea_face.clone(),
            bold: Some(self.bold),
            italic: Some(self.italic),
            underline: self.underline.then_some(UnderlineType::Single),
            lang: self.lang.clone(),
            ..RunProperties::default()
        }
    }

    /// `text` drawn in this look.
    pub fn run(&self, text: impl Into<String>) -> ChartRun {
        ChartRun {
            run: LabelRun {
                text: text.into(),
                props: self.props(),
            },
            color: self.color,
        }
    }

    /// This look with what `props` state laid over it.
    pub fn overlay(
        &mut self,
        schemes: &Theme<'_>,
        palette: &Palette,
        props: &a::TextCharacterProperties,
    ) -> Result<(), ColorError> {
        if let Some(sz) = props.sz {
            self.size_pt = sz.0 as f64 / 100.0;
        }
        if let Some(b) = props.b {
            self.bold = b;
        }
        if let Some(i) = props.i {
            self.italic = i;
        }
        if let Some(u) = &props.u {
            self.underline = !matches!(u, a::TextUnderlineType::None);
        }
        if let Some(color) = solid_color(palette, props)? {
            self.color = color;
        }
        if let Some(face) = latin_face(schemes, props) {
            self.face = Some(face);
        }
        if let Some(face) = east_asian_face(schemes, props) {
            self.ea_face = Some(face);
        }
        Ok(())
    }
}

/// The colour a run's solid fill states.
fn solid_color(
    palette: &Palette,
    props: &a::TextCharacterProperties,
) -> Result<Option<ResolvedColor>, ColorError> {
    match props.choice.as_ref() {
        Some(a::TextCharacterPropertiesChoiceChoice::SolidFill(f)) if f.choice.is_some() => {
            Ok(Some(palette.solid(f, None)?))
        }
        _ => Ok(None),
    }
}

/// The Latin face `props` name, a theme token resolved; an empty name names none.
fn latin_face(schemes: &Theme<'_>, props: &a::TextCharacterProperties) -> Option<String> {
    named_face(schemes, props.latin.as_deref()?, props)
}

/// The East Asian face `props` name, a theme token resolved; an empty name names none.
///
/// PowerPoint 16.114 for Mac drew the Korean, Japanese and Chinese names of legends whose text
/// stated `a:ea` in that face (`testing/powerpoint-probes/side-legend`).
fn east_asian_face(schemes: &Theme<'_>, props: &a::TextCharacterProperties) -> Option<String> {
    named_face(schemes, props.ea.as_deref()?, props)
}

/// The face `font`, stated by `props`, names.
fn named_face(
    schemes: &Theme<'_>,
    font: &a::TextFont,
    props: &a::TextCharacterProperties,
) -> Option<String> {
    match schemes.typeface(font, props.lang.as_deref())? {
        Typeface::Named(name) if !name.is_empty() => Some(name.to_owned()),
        _ => None,
    }
}

/// The run properties of a body's first paragraph: its `a:defRPr`, else its first run's.
fn first_props(body: Option<&a::TextBody>) -> [Option<&a::TextCharacterProperties>; 2] {
    let Some(p) = body.and_then(|b| b.p.first()) else {
        return [None, None];
    };
    let defaults = p.p_pr.as_deref().and_then(|p| p.def_r_pr.as_deref());
    let run = p.choice.iter().find_map(run_props);
    [defaults, run]
}

fn run_props(choice: &a::TextParagraphChoiceChoice) -> Option<&a::TextCharacterProperties> {
    match choice {
        a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref(),
        a::TextParagraphChoiceChoice::Fld(f) => f.r_pr.as_deref(),
        _ => None,
    }
}

/// The size, in pt, a body's first paragraph states: its `a:defRPr`'s, else its first
/// run's.
pub fn stated_size_pt(body: Option<&a::TextBody>) -> Option<f64> {
    stated(body, |p| p.sz.map(|s| s.0 as f64 / 100.0))
}

/// The weight a body's first paragraph states.
pub fn stated_bold(body: Option<&a::TextBody>) -> Option<bool> {
    stated(body, |p| p.b)
}

/// The posture a body's first paragraph states.
pub fn stated_italic(body: Option<&a::TextBody>) -> Option<bool> {
    stated(body, |p| p.i)
}

/// The Latin face a body's first paragraph states, a theme token resolved.
pub fn stated_face(schemes: &Theme<'_>, body: Option<&a::TextBody>) -> Option<String> {
    stated(body, |p| latin_face(schemes, p))
}

/// Every Latin face `body` states anywhere: its list style's levels, each paragraph's
/// defaults, runs, fields and end, theme references resolved through `schemes`. A face the
/// renderer falls back to where a body states none is its own choice only when no body of
/// the part states it.
pub fn stated_faces(schemes: &Theme<'_>, body: &a::TextBody) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |props: Option<&a::TextCharacterProperties>| {
        if let Some(face) = props.and_then(|p| latin_face(schemes, p))
            && !out.contains(&face)
        {
            out.push(face);
        }
    };
    if let Some(list) = body.lst_style.as_deref() {
        for level in [
            &list.def_p_pr,
            &list.lvl1p_pr,
            &list.lvl2p_pr,
            &list.lvl3p_pr,
            &list.lvl4p_pr,
            &list.lvl5p_pr,
            &list.lvl6p_pr,
            &list.lvl7p_pr,
            &list.lvl8p_pr,
            &list.lvl9p_pr,
        ] {
            add(level.as_deref().and_then(|l| l.def_r_pr.as_deref()));
        }
    }
    for p in &body.p {
        add(p.p_pr.as_deref().and_then(|p| p.def_r_pr.as_deref()));
        for choice in &p.choice {
            add(run_props(choice));
        }
        add(p.end_para_r_pr.as_deref());
    }
    out
}

/// The colour a body's first paragraph states.
pub fn stated_color(
    palette: &Palette,
    body: Option<&a::TextBody>,
) -> Result<Option<ResolvedColor>, ColorError> {
    for props in first_props(body).into_iter().flatten() {
        if let Some(color) = solid_color(palette, props)? {
            return Ok(Some(color));
        }
    }
    Ok(None)
}

/// What a body's first paragraph states of one property: its `a:defRPr`'s, else its first
/// run's.
fn stated<T>(
    body: Option<&a::TextBody>,
    pick: impl Fn(&a::TextCharacterProperties) -> Option<T>,
) -> Option<T> {
    first_props(body).into_iter().flatten().find_map(pick)
}

/// The look of body text whose own text properties are `body` under a chart space stating
/// `space`.
pub fn body_look(
    schemes: &Theme<'_>,
    palette: &Palette,
    theme: &ChartTheme,
    body: Option<&a::TextBody>,
    space: Option<&a::TextBody>,
) -> Result<TextLook, ColorError> {
    let size = |p: &a::TextCharacterProperties| p.sz.map(|s| s.0 as f64 / 100.0);
    let size_pt = stated(body, size)
        .or_else(|| stated(space, size))
        .unwrap_or(UNSTATED_BODY_PT);
    let bold = stated(body, |p| p.b).or_else(|| stated(space, |p| p.b));
    let italic = stated(body, |p| p.i).or_else(|| stated(space, |p| p.i));
    let mut color = None;
    for source in [body, space] {
        for props in first_props(source).into_iter().flatten() {
            if color.is_none() {
                color = solid_color(palette, props)?;
            }
        }
    }
    let face = stated(body, |p| latin_face(schemes, p))
        .or_else(|| stated(space, |p| latin_face(schemes, p)))
        .or_else(|| theme.minor_face.clone().filter(|f| !f.is_empty()));
    let ea_face = stated(body, |p| east_asian_face(schemes, p))
        .or_else(|| stated(space, |p| east_asian_face(schemes, p)))
        .or_else(|| theme.minor_ea_face.clone());
    Ok(TextLook {
        size_pt,
        face,
        ea_face,
        bold: bold.unwrap_or(false),
        italic: italic.unwrap_or(false),
        underline: false,
        color: color.unwrap_or(theme.text_color),
        lang: theme.lang.clone(),
    })
}

/// The text of each run and field of a body's paragraph.
fn runs_of(
    p: &a::TextParagraph,
) -> impl Iterator<Item = (&str, Option<&a::TextCharacterProperties>)> {
    p.choice.iter().filter_map(|c| match c {
        a::TextParagraphChoiceChoice::R(r) => {
            Some((r.t.as_deref().unwrap_or(""), r.r_pr.as_deref()))
        }
        a::TextParagraphChoiceChoice::Fld(f) => {
            Some((f.t.as_deref().unwrap_or(""), f.r_pr.as_deref()))
        }
        _ => None,
    })
}

/// The runs' text of a body joined, as the chart reader joins a title's.
fn body_text(body: &a::TextBody) -> String {
    body.p.iter().flat_map(runs_of).map(|(t, _)| t).collect()
}

/// The text of a title or an axis title of `text`: its typed `rich` body when that still
/// holds `text`, else `text` drawn as `props` (its `c:txPr`) states over
/// [`TextLook::title_defaults`].
pub fn title_text(
    schemes: &Theme<'_>,
    palette: &Palette,
    theme: &ChartTheme,
    kind: TitleKind,
    text: &str,
    rich: Option<&a::TextBody>,
    props: Option<&a::TextBody>,
) -> Result<ChartText, ColorError> {
    match rich.filter(|body| body_text(body) == text) {
        Some(body) => typed(schemes, palette, theme, kind, body),
        None => untyped(schemes, palette, theme, kind, text, props),
    }
}

/// The automatic title `text` PowerPoint draws for a chart whose title states no text (its
/// one series' name, or "Chart Title"), with `props` (the title's `c:txPr`) over it: as a
/// typed title's default paragraph draws ([`TextLook::title_defaults`]).
///
/// PowerPoint 16.114 for Mac drew a series' name and 「차트 제목」 so in Calibri Bold and
/// Malgun Gothic Bold at 10 pt over a chart space stating no size
/// (`testing/powerpoint-probes/chart-3d`, `flags`).
pub fn automatic_title_text(
    schemes: &Theme<'_>,
    palette: &Palette,
    theme: &ChartTheme,
    text: &str,
    props: Option<&a::TextBody>,
) -> Result<ChartText, ColorError> {
    untyped(schemes, palette, theme, TitleKind::Chart, text, props)
}

/// The text of a title with no typed body: one line of `text` as `props` state.
fn untyped(
    schemes: &Theme<'_>,
    palette: &Palette,
    theme: &ChartTheme,
    kind: TitleKind,
    text: &str,
    props: Option<&a::TextBody>,
) -> Result<ChartText, ColorError> {
    let mut look = TextLook::title_defaults(theme, kind);
    for p in first_props(props).into_iter().flatten() {
        look.overlay(schemes, palette, p)?;
    }
    Ok(ChartText {
        lines: vec![vec![look.run(text)]],
    })
}

/// The text of a title typed as `body`, a line to a paragraph and to a line break.
fn typed(
    schemes: &Theme<'_>,
    palette: &Palette,
    theme: &ChartTheme,
    kind: TitleKind,
    body: &a::TextBody,
) -> Result<ChartText, ColorError> {
    let mut lines = Vec::new();
    for p in &body.p {
        if runs_of(p).all(|(t, _)| t.is_empty()) {
            continue;
        }
        let base = match p.p_pr.as_deref().and_then(|p| p.def_r_pr.as_deref()) {
            Some(defaults) => {
                let mut look = TextLook::title_defaults(theme, kind);
                look.overlay(schemes, palette, defaults)?;
                look
            }
            None => TextLook::title(theme),
        };
        // An `a:br` starts a line of its own, as a paragraph does.
        let mut line = Vec::new();
        for choice in &p.choice {
            let (text, props) = match choice {
                a::TextParagraphChoiceChoice::R(r) => {
                    (r.t.as_deref().unwrap_or(""), r.r_pr.as_deref())
                }
                a::TextParagraphChoiceChoice::Fld(f) => {
                    (f.t.as_deref().unwrap_or(""), f.r_pr.as_deref())
                }
                a::TextParagraphChoiceChoice::Br(_) => {
                    lines.push(std::mem::take(&mut line));
                    continue;
                }
                _ => continue,
            };
            if text.is_empty() {
                continue;
            }
            let mut look = base.clone();
            if let Some(props) = props {
                look.overlay(schemes, palette, props)?;
            }
            line.push(look.run(text));
        }
        lines.push(line);
    }
    Ok(ChartText { lines })
}

impl ChartText {
    /// The lines as the label placement reads them.
    pub fn label_lines(&self) -> Vec<Vec<LabelRun>> {
        self.lines
            .iter()
            .map(|l| l.iter().map(|r| r.run.clone()).collect())
            .collect()
    }

    /// This text with every line of one run broken where it would pass `limit` px
    /// ([`break_text`]); a line of several runs is left whole. PowerPoint 16.113 for Mac
    /// broke "Horizontal" into "Horizo" and "ntal" for an axis title turned across its axis
    /// (`chart-text.pptx` slide 2).
    pub fn wrapped(self, measurer: &dyn typecore_font::TextMeasurer, limit: f64) -> Self {
        let mut lines = Vec::with_capacity(self.lines.len());
        for line in self.lines {
            match line.as_slice() {
                [only]
                    if limit > 0.0
                        && line_width(measurer, std::slice::from_ref(&only.run)) > limit =>
                {
                    for piece in break_text(measurer, &only.run.text, limit, &only.run.props) {
                        lines.push(vec![ChartRun {
                            run: LabelRun {
                                text: piece,
                                props: only.run.props.clone(),
                            },
                            color: only.color,
                        }]);
                    }
                }
                _ => lines.push(line),
            }
        }
        Self { lines }
    }
}
