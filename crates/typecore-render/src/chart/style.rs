//! What a built-in chart style (`c:style` 1 to 48) draws beyond the automatic colours, which
//! `typecore_color::styled_chart_color` gives: the fill, the border, the effects and the relief of the
//! shapes of a chart, the lines nothing states, and the frame, the plot area and the text of a chart that
//! states none.
//!
//! The 48 styles run in six rows of eight; a chart that states no style, or one outside them, is drawn in
//! style 2. Read from the pages PowerPoint 16.114 for Mac saved as PDF of every kind of chart under themes
//! whose three fill, line and effect styles can be told apart, under the Office 2007 theme, and on slides
//! whose colour map makes the text light (`testing/powerpoint-probes/chart-styles`). `tx1` and `bg1` follow
//! that map; `dk1` and `lt1` are the theme's whatever it says.
//!
//! A shape is a bar, a slice, an area, a filled radar, a bubble, a marker, an up or a down bar, a solid or a
//! band of a surface, and so is the key of each:
//!
//! - Its **fill** is the theme's first fill style in its own automatic colour in rows 1, 2 and 5, and the
//!   third in rows 3, 4 and 6 (17 to 32, 41 to 48).
//! - Its **effects** are those of the first effect style in row 2, of the second in row 3 and of the third
//!   in rows 4 and 6, with the scene and the bevel that style states. Rows 1 and 5 give it none.
//! - Its **border** is the theme's first line style, in `lt1` in row 2, and in row 5 in a colour shaded by
//!   half: `dk1` in place 1, the shape's own in place 2, the place's accent in places 3 to 8. The other
//!   rows give it none. A marker is ruled in its own colour in every row. An up and a down bar are ruled in
//!   `tx1` in rows 1 and 2, in `dk1` in places 1 and 2 of row 5 and in the place's accent at a 25% shade in
//!   its others, and not in rows 3, 4 and 6.
//! - The **colour** of an up bar is `dk1` at a 25% tint in place 1 and at a 5% tint in place 2, that of a
//!   down bar `dk1` at an 85% and at a 95% tint, and in places 3 to 8 the place's accent at a 25% tint and at
//!   a 25% shade. Row 5 draws every up bar in `lt1`, and style 42 its up bars in `lt1` and its down bars in
//!   `dk1`.
//!
//! Every **line** is the theme's first line style whole, with its width, its dash, its ends and what it is
//! filled with. A theme whose first line style states no fill, or `a:noFill`, draws none of them; one that
//! states no width draws them 0.75 pt wide. They are drawn in these colours:
//!
//! | lines | rows 1 to 4 | 33, 34 | 35 to 40 | row 6 |
//! | --- | --- | --- | --- | --- |
//! | axes, tick marks, major gridlines | `tx1` | `dk1` | `dk1` | `dk1` |
//! | minor gridlines | `tx1`, 50% tint | `tx1`, 50% tint | `tx1`, 50% tint | `tx1`, 90% tint |
//! | error bars | `tx1` | `dk1` | `dk1` | `lt1` |
//! | drop, high-low, leader and series lines, trendlines | `tx1` | `dk1` | `dk1`, 25% shade | `lt1` |
//! | data tables | `tx1`, 75% tint | `dk1`, 75% tint | `dk1`, 75% tint | `lt1` |
//!
//! The line of a **series** is that line in the series' own colour, with round ends and corners whatever it
//! states of them, which a trendline has too, three times as wide in row 1, five in rows 2, 3, 5 and 6 and
//! seven in row 4, and no wider than the others under a theme that states no width. A marker is `2w + 3` pt
//! across and down, rounded down, in a line of `w` pt, and 5 pt where its series states its symbol alone.
//!
//! Row 5 fills the **frame** with `lt1` and borders it in `dk1` at a 75% tint, and fills the plot of a chart
//! with axes with `dk1` at a 20% tint in places 1 and 2 and with the place's accent in the others; its text
//! is `dk1`. Row 6 fills the frame with `dk1` and the plot with `dk1` at a 95% tint, and its text is `lt1`.
//! Both fills are the theme's first fill style.
//!
//! Whatever the chart or a series states of its own wins; these apply only where nothing is stated,
//! part by part ([`crate::chart::dress`]).

use typecore_color::{
    ColorRef, ColorResolver, ColorTransform, PerMille, ResolvedColor, Rgb, apply_color_transforms,
};
use typecore_model::chart::ChartData;
use typecore_model::resolve::{ColorError, Effects, Fill, Palette, SchemaColor, Theme, srgb_color};
use typecore_model::schema::a;

use self::line::first_line_style;
use super::common::pt_px;
use super::paint::{UNSTATED_LINE_PT, plain_line};
use crate::effects::{read as read_effects, spec::EffectsSpec};
use crate::error::RenderError;
use crate::spec::line::{Cap, Join};
use crate::spec::{FillSpec, OutlineSpec, Paints};
use crate::three_d::spec::{ThreeD, scene_spec, shape_spec};
use crate::units::px;

pub(crate) mod line;

/// The row (1 to 6) and the place in the row (1 to 8) of a built-in style, or `None`
/// outside 1 to 48.
pub(crate) fn row_and_place(style: u32) -> Option<(u32, u32)> {
    (1..=48)
        .contains(&style)
        .then(|| ((style - 1) / 8 + 1, (style - 1) % 8 + 1))
}

/// The row and the place of the style `data` is drawn in.
fn style_of(data: &ChartData<'_>) -> (u32, u32) {
    data.style.and_then(row_and_place).unwrap_or((1, 2))
}

/// `color` with one `tint` or `shade` (hundred-thousandths).
pub(crate) fn moved(color: ResolvedColor, tint: Option<i32>, shade: Option<i32>) -> ResolvedColor {
    let transform = ColorTransform {
        tint: tint.map(PerMille::new),
        shade: shade.map(PerMille::new),
        ..ColorTransform::default()
    };
    apply_color_transforms(color, &transform)
}

/// The colour of scheme slot `name` under `palette`.
pub(crate) fn scheme(palette: &Palette, name: &str) -> Result<ResolvedColor, ColorError> {
    let scheme = palette.scheme.ok_or(ColorError::NoColorScheme)?;
    let map = palette.map.ok_or(ColorError::NoColorMap)?;
    Ok(ColorResolver::new(scheme, map).resolve(&ColorRef::Scheme {
        name: name.to_owned(),
        transform: ColorTransform::default(),
    }))
}

/// The slot of the accent of place `place` of a row, from the third place on.
fn accent(place: u32) -> String {
    format!("accent{}", place - 2)
}

/// What the chart's style draws of the chart itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StyleLook {
    /// The frame's fill, border, the plot's fill and the text colour rows 5 and 6 draw
    /// where the chart states none; `None` in the other rows.
    pub look: Option<ChartLook>,
    pub lines: StyleLines,
}

/// The look rows 5 and 6 give a chart.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChartLook {
    pub space_fill: FillSpec,
    pub space_outline: Option<OutlineSpec>,
    /// The fill of the plot of a chart with axes.
    pub plot_area_fill: FillSpec,
    pub text_color: ResolvedColor,
}

/// The lines of a chart that states none for them, `None` for one the theme's line style leaves out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StyleLines {
    /// The lines of the axes, their tick marks and the major gridlines.
    pub axis: Option<OutlineSpec>,
    pub minor_gridline: Option<OutlineSpec>,
    pub error_bar: Option<OutlineSpec>,
    /// What joins the points and the parts of a plot: drop lines, high-low lines, leader lines, trendlines,
    /// the series lines of stacked bars and those of a pie of a pie.
    pub joining: Option<OutlineSpec>,
    pub table: Option<OutlineSpec>,
}

impl Default for StyleLines {
    /// Black lines as wide as those of a theme that names no line style.
    fn default() -> Self {
        let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
        let line = Some(plain_line(black, pt_px(UNSTATED_LINE_PT)));
        Self {
            axis: line.clone(),
            minor_gridline: line.clone(),
            error_bar: line.clone(),
            joining: line.clone(),
            table: line,
        }
    }
}

/// The first line style of a theme.
enum First<'a> {
    /// The theme names no line styles.
    Unnamed,
    /// It names an empty list of them.
    None,
    Line(&'a a::LineProperties),
}

fn first_of(formats: Option<&a::StyleMatrix>) -> First<'_> {
    match formats.and_then(|formats| formats.ln_style_lst.as_deref()) {
        Some(list) => list.ln.first().map_or(First::None, First::Line),
        None => First::Unnamed,
    }
}

/// The width `line` states, px; `None` where it states none.
fn line_px(line: &a::LineProperties) -> Option<f64> {
    line.w.map(|width| px(width.0.max(0)))
}

/// What a style draws by: its row and its place in the row, and the palette and the formats of the theme.
struct Ruling<'a> {
    row: u32,
    place: u32,
    paints: &'a Paints<'a>,
    formats: Option<&'a a::StyleMatrix>,
}

impl<'a> Ruling<'a> {
    fn of(
        data: &ChartData<'_>,
        paints: &'a Paints<'a>,
        formats: Option<&'a a::StyleMatrix>,
    ) -> Self {
        let (row, place) = style_of(data);
        Self {
            row,
            place,
            paints,
            formats,
        }
    }

    fn scheme(&self, name: &str) -> Result<ResolvedColor, RenderError> {
        Ok(scheme(self.paints.palette, name)?)
    }

    /// The accent of the style's place, `None` in the first two places, which draw in more than one.
    fn accent(&self) -> Result<Option<ResolvedColor>, RenderError> {
        (self.place >= 3)
            .then(|| self.scheme(&accent(self.place)))
            .transpose()
    }

    /// The theme's first line style in `color` moved by `tint` or `shade`; a plain line 0.75 pt wide of a
    /// theme that names no line style.
    fn line(
        &self,
        color: ResolvedColor,
        tint: Option<i32>,
        shade: Option<i32>,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        match first_of(self.formats) {
            First::Unnamed => {
                let color = moved(color, tint, shade);
                Ok(Some(plain_line(color, pt_px(UNSTATED_LINE_PT))))
            }
            First::None => Ok(None),
            First::Line(line) => first_line_style(self.paints, line, color, tint, shade),
        }
    }

    /// [`Self::line`] in the colour of slot `name`.
    fn line_in(
        &self,
        name: &str,
        tint: Option<i32>,
        shade: Option<i32>,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        self.line(self.scheme(name)?, tint, shade)
    }

    /// The theme's fill style `index` with `color` in the place of its placeholder, `color` itself where the
    /// theme names none.
    fn fill(&self, index: usize, color: ResolvedColor) -> Result<FillSpec, RenderError> {
        let styles = self.formats.and_then(|f| f.fill_style_lst.as_deref());
        let own = srgb_color(color.rgb);
        match styles.and_then(|list| list.choice.get(index)) {
            Some(fill) => self
                .paints
                .fill(Fill::from(fill), Some(SchemaColor::Srgb(&own))),
            None => Ok(FillSpec::Solid(color)),
        }
    }

    fn lines(&self) -> Result<StyleLines, RenderError> {
        let light = |name: &str, tint: Option<i32>| self.line_in(name, tint, None);
        let minor = if self.row == 6 { 90_000 } else { 50_000 };
        let minor_gridline = light("tx1", Some(minor))?;
        Ok(match self.row {
            5 => StyleLines {
                axis: light("dk1", None)?,
                minor_gridline,
                error_bar: light("dk1", None)?,
                joining: self.line_in("dk1", None, (self.place >= 3).then_some(25_000))?,
                table: light("dk1", Some(75_000))?,
            },
            6 => StyleLines {
                axis: light("dk1", None)?,
                minor_gridline,
                error_bar: light("lt1", None)?,
                joining: light("lt1", None)?,
                table: light("lt1", None)?,
            },
            _ => StyleLines {
                axis: light("tx1", None)?,
                minor_gridline,
                error_bar: light("tx1", None)?,
                joining: light("tx1", None)?,
                table: light("tx1", Some(75_000))?,
            },
        })
    }

    fn look(&self) -> Result<Option<ChartLook>, RenderError> {
        let (dark, light) = (self.scheme("dk1")?, self.scheme("lt1")?);
        let look = match self.row {
            5 => {
                let plot = self.accent()?;
                let plot = plot.unwrap_or_else(|| moved(dark, Some(20_000), None));
                ChartLook {
                    space_fill: self.fill(0, light)?,
                    space_outline: self.line(moved(dark, Some(75_000), None), None, None)?,
                    plot_area_fill: self.fill(0, plot)?,
                    text_color: dark,
                }
            }
            6 => ChartLook {
                space_fill: self.fill(0, dark)?,
                space_outline: None,
                plot_area_fill: self.fill(0, moved(dark, Some(95_000), None))?,
                text_color: light,
            },
            _ => return Ok(None),
        };
        Ok(Some(look))
    }
}

impl StyleLook {
    /// The looks `data`'s style gives it by the formats of `theme`, whose pictures are found where the
    /// formats are stated.
    pub(crate) fn read(
        data: &ChartData<'_>,
        paints: &Paints<'_>,
        theme: &Theme<'_>,
    ) -> Result<Self, RenderError> {
        let paints = &paints.found_in(theme.format_rels);
        let ruling = Ruling::of(data, paints, theme.formats);
        Ok(Self {
            look: ruling.look()?,
            lines: ruling.lines()?,
        })
    }
}

/// The width of the line of a series of `data` that states none, px, under the theme's `formats`; `None`
/// where their first line style states no width, under which the line is 0.75 pt wide in every row.
///
/// PowerPoint 16.114 for Mac: under a first line style of 2 pt the lines of styles 2, 9, 17 and 33 were 6,
/// 10, 10 and 10 pt wide, and under one that states no width 0.75 pt under every style
/// (`testing/powerpoint-probes/chart-styles`, `graded`).
pub(crate) fn series_line_width(
    data: &ChartData<'_>,
    formats: Option<&a::StyleMatrix>,
) -> Option<f64> {
    let width = match first_of(formats) {
        First::Line(line) => line_px(line)?,
        First::Unnamed | First::None => pt_px(UNSTATED_LINE_PT),
    };
    let times = match style_of(data).0 {
        1 => 3.0,
        4 => 7.0,
        _ => 5.0,
    };
    Some(width * times)
}

/// The line of a series of `data` that states none, `color` its automatic colour; `None` where the theme's
/// first line style draws nothing.
pub(crate) fn series_line(
    data: &ChartData<'_>,
    color: ResolvedColor,
    paints: &Paints<'_>,
    formats: Option<&a::StyleMatrix>,
) -> Result<Option<OutlineSpec>, RenderError> {
    let line = Ruling::of(data, paints, formats).line(color, None, None)?;
    Ok(line.map(|line| OutlineSpec {
        width: series_line_width(data, formats).unwrap_or(pt_px(UNSTATED_LINE_PT)),
        cap: Some(Cap::Round),
        join: Some(Join::Round),
        ..line
    }))
}

/// What a shape of a chart is, by which its style rules it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shaped {
    /// A bar, a slice, an area, a filled radar, a bubble, a solid, a band of a surface.
    Series,
    /// The marker of a point.
    Marker,
    /// The bar between the first and the last series of a category.
    UpDown,
}

/// What the chart's style draws of one shape, in the place of each part the shape's own `c:spPr` leaves
/// out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShapeStyle {
    pub fill: Option<FillSpec>,
    pub border: Option<OutlineSpec>,
    pub effects: Option<EffectsSpec>,
    /// The scene the effect style states and what it raises in it; `None` where it states no scene, under
    /// which nothing is raised.
    pub relief: Option<ThreeD>,
}

/// The relief of a shape that has a scene and no `a:sp3d`: it is turned as the camera is, and where that looks
/// straight at it nothing lights it. An `a:sp3d` lights it, one that states nothing too.
///
/// PowerPoint 16.114 for Mac drew columns under a scene alone in their plain fill
/// (`testing/powerpoint-probes/chart-styles`, `modelled`), and columns, slices and areas with an empty
/// `a:sp3d` in its light (`moulded`).
pub(crate) fn scene_alone(scene: &a::Scene3D) -> Option<ThreeD> {
    let alone = ThreeD {
        scene: scene_spec(scene),
        ..ThreeD::default()
    };
    // A camera that turns a face turns one of any size.
    (!alone.looks_straight(1.0, 1.0)).then_some(alone)
}

/// What the chart's style draws of a shape whose automatic colour is `color`, by the formats of `theme`,
/// whose pictures are found where the formats are stated.
pub(crate) fn shape_style(
    data: &ChartData<'_>,
    shaped: Shaped,
    color: ResolvedColor,
    paints: &Paints<'_>,
    theme: &Theme<'_>,
) -> Result<ShapeStyle, RenderError> {
    let paints = &paints.found_in(theme.format_rels);
    let ruling = Ruling::of(data, paints, theme.formats);
    let (row, place) = (ruling.row, ruling.place);
    let half = Some(50_000);
    let border = match (shaped, row) {
        (Shaped::Marker, _) => ruling.line(color, None, None)?,
        (Shaped::Series, 2) => ruling.line_in("lt1", None, None)?,
        (Shaped::Series, 5) => match place {
            1 => ruling.line_in("dk1", None, half)?,
            2 => ruling.line(color, None, half)?,
            _ => ruling.line_in(&accent(place), None, half)?,
        },
        (Shaped::UpDown, 1 | 2) => ruling.line_in("tx1", None, None)?,
        (Shaped::UpDown, 5) if place < 3 => ruling.line_in("dk1", None, None)?,
        (Shaped::UpDown, 5) => ruling.line_in(&accent(place), None, Some(25_000))?,
        (Shaped::Series | Shaped::UpDown, _) => None,
    };
    let styles = theme
        .formats
        .and_then(|formats| formats.effect_style_lst.as_deref());
    let effect_style = match row {
        2 => Some(0),
        3 => Some(1),
        4 | 6 => Some(2),
        _ => None,
    }
    .and_then(|index| styles?.effect_style.get(index));
    let own = srgb_color(color.rgb);
    let relief = match effect_style.map(|style| (style.scene3d.as_deref(), style.sp3d.as_deref())) {
        Some((Some(scene), Some(solid))) => Some(ThreeD {
            scene: scene_spec(scene),
            shape: shape_spec(paints, solid, Some(SchemaColor::Srgb(&own)))?,
            ..ThreeD::default()
        }),
        Some((Some(scene), None)) => scene_alone(scene),
        Some((None, _)) | None => None,
    };
    let placeholder = a::StyleMatrixReferenceChoiceChoice::SrgbClr(Box::new(own));
    let effects = match effect_style.and_then(|style| style.choice.as_ref()) {
        Some(a::EffectStyleItemChoiceChoice::EffectLst(list)) => {
            read_effects(paints, Effects::List(list), Some(&placeholder))?
        }
        Some(a::EffectStyleItemChoiceChoice::EffectDag(graph)) => {
            read_effects(paints, Effects::Container(graph), Some(&placeholder))?
        }
        None => None,
    };
    Ok(ShapeStyle {
        fill: Some(ruling.fill(if matches!(row, 3 | 4 | 6) { 2 } else { 0 }, color)?),
        border,
        effects,
        relief,
    })
}

/// The automatic colours of the up and of the down bars of `data`.
pub(crate) fn up_down_colors(
    data: &ChartData<'_>,
    palette: &Palette,
) -> Result<(ResolvedColor, ResolvedColor), RenderError> {
    let (row, place) = style_of(data);
    let (dark, light) = (scheme(palette, "dk1")?, scheme(palette, "lt1")?);
    let (up, down) = match place {
        1 => (
            moved(dark, Some(25_000), None),
            moved(dark, Some(85_000), None),
        ),
        2 => (
            moved(dark, Some(5_000), None),
            moved(dark, Some(95_000), None),
        ),
        _ => {
            let accent = scheme(palette, &accent(place))?;
            (
                moved(accent, Some(25_000), None),
                moved(accent, None, Some(25_000)),
            )
        }
    };
    Ok(match (row, place) {
        (5, _) => (light, down),
        (6, 2) => (light, dark),
        _ => (up, down),
    })
}
