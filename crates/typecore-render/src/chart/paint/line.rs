//! A line a chart element states, and that line over the one the chart's style gives the element.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::resolve::{Applied, AppliedLine, Fill, Source, Themed};
use typecore_model::schema::a;

use crate::chart::common::pt_px;
use crate::error::RenderError;
use crate::spec::line::{ArrowEnd, Cap, Compound, DashStyle, Join, LineFill};
use crate::spec::{OutlineSpec, Paints};

/// The width of a line that states none and has none from the chart's style, pt: as wide as one whose
/// style in the theme states none either.
pub(crate) const UNSTATED_LINE_PT: f64 = 0.75;

/// A line a chart element states, kept in its place where it states `a:noFill` or no
/// fill at all, its fill then `None`: the first draws nothing, the second takes the fill the chart's
/// style gives the element ([`line_or`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outline {
    /// The width in px: as stated, else 0.75 pt.
    pub width: f64,
    /// Whether `a:ln @w` is stated.
    pub width_stated: bool,
    pub fill: Option<LineFill>,
    /// `a:ln` holds `a:noFill`.
    pub no_fill: bool,
    pub dash: DashStyle,
    /// Whether `a:prstDash` is stated.
    pub dash_stated: bool,
    pub custom_dash: Option<Vec<f64>>,
    pub cap: Option<Cap>,
    pub join: Option<Join>,
    pub miter_limit: Option<f64>,
    pub compound: Compound,
    pub inset: bool,
    pub head: Option<ArrowEnd>,
    pub tail: Option<ArrowEnd>,
}

impl Outline {
    /// This line with what it leaves out as `style` has it, `None` where it draws nothing: it states
    /// `a:noFill`, or no fill where the style gives none either.
    ///
    /// PowerPoint 16.114 for Mac took each part by itself, on bars, slices and areas
    /// (`testing/powerpoint-probes/chart-styles`, `parts-1`, `parts-2` and `lined`) and on axis lines,
    /// gridlines, high-low lines, up-down bars, error bars, trendlines and the outlines of markers
    /// (`testing/powerpoint-probes/side-legend`): one that stated a width, a colour or a dash and nothing
    /// else was the style's line in that width, colour or dash. Where the style gives no line, one with a
    /// fill and no width was 0.75 pt wide. Axis lines, tick marks, gridlines, borders, series lines and the
    /// outlines of markers of a stated width of 0 keep it: a page in PDF shows none of them (`bare-widths`),
    /// a picture shows them a pixel wide (`testing/powerpoint-probes/text-outline-width`, `other-outlines`).
    pub(crate) fn over(&self, style: Option<&OutlineSpec>) -> Option<OutlineSpec> {
        if self.no_fill {
            return None;
        }
        let mut line = match (&self.fill, style) {
            (None, None) => return None,
            (None, Some(style)) => style.clone(),
            (Some(fill), style) => OutlineSpec {
                fill: fill.clone(),
                ..style.cloned().unwrap_or_else(unstated_line)
            },
        };
        if self.width_stated {
            line.width = self.width;
        }
        if self.dash_stated || self.custom_dash.is_some() {
            line.dash = self.dash;
            line.custom_dash.clone_from(&self.custom_dash);
        }
        line.cap = self.cap.or(line.cap);
        if self.join.is_some() {
            line.join = self.join;
            line.miter_limit = self.miter_limit;
        }
        if self.compound != Compound::Single {
            line.compound = self.compound;
        }
        line.inset |= self.inset;
        line.head = self.head.or(line.head);
        line.tail = self.tail.or(line.tail);
        Some(line)
    }
}

/// A solid line `width` px wide in `color`, with no dash, cap or join stated.
pub(crate) fn plain_line(color: ResolvedColor, width: f64) -> OutlineSpec {
    OutlineSpec {
        width,
        fill: LineFill::Solid(color),
        dash: DashStyle::Solid,
        custom_dash: None,
        cap: None,
        join: None,
        miter_limit: None,
        compound: Compound::Single,
        inset: false,
        head: None,
        tail: None,
    }
}

/// The line of a style that states nothing of it.
fn unstated_line() -> OutlineSpec {
    let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
    plain_line(black, pt_px(UNSTATED_LINE_PT))
}

/// A solid black fill.
fn black() -> a::SolidColorFillProperties {
    a::SolidColorFillProperties {
        choice: Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(Box::new(
            a::SRgbColor {
                val: Some("000000".to_owned()),
                ..a::SRgbColor::default()
            },
        ))),
        ..a::SolidColorFillProperties::default()
    }
}

/// `ln` as an applied line of its own, every property stated where it stands, with `placeholder` in the
/// place of `phClr`.
fn applied<'a>(
    ln: &'a a::LineProperties,
    placeholder: Option<&'a a::StyleMatrixReferenceChoiceChoice>,
) -> AppliedLine<'a> {
    AppliedLine {
        width: ln.w.map(|w| Applied::new(w.0, Source::Own)),
        fill: ln.choice.as_ref().map(|c| {
            Applied::new(
                Themed {
                    value: Fill::from(c),
                    placeholder_color: placeholder,
                },
                Source::Own,
            )
        }),
        dash: ln.choice_2.as_ref().map(|v| Applied::new(v, Source::Own)),
        join: ln.choice_3.as_ref().map(|v| Applied::new(v, Source::Own)),
        cap: ln.cap.as_ref().map(|v| Applied::new(v, Source::Own)),
        compound: ln.cmpd.as_ref().map(|v| Applied::new(v, Source::Own)),
        alignment: ln.algn.as_ref().map(|v| Applied::new(v, Source::Own)),
        head_end: ln.head_end.as_deref().map(|v| Applied::new(v, Source::Own)),
        tail_end: ln.tail_end.as_deref().map(|v| Applied::new(v, Source::Own)),
    }
}

/// The line `ln` states, read against `paints`; a line of no fill keeps its width, dash,
/// ends and corners with no fill.
pub(crate) fn outline_of(
    paints: &Paints<'_>,
    ln: &a::LineProperties,
) -> Result<Outline, RenderError> {
    outline_in(paints, ln, None)
}

/// [`outline_of`] for a line of the theme, with `placeholder` in the place of `phClr`.
pub(crate) fn outline_in(
    paints: &Paints<'_>,
    ln: &a::LineProperties,
    placeholder: Option<&a::StyleMatrixReferenceChoiceChoice>,
) -> Result<Outline, RenderError> {
    let no_fill = matches!(ln.choice, Some(a::LinePropertiesChoiceChoice::NoFill(_)));
    let drawn = paints.outline(&applied(ln, placeholder))?;
    let fill = drawn.as_ref().map(|s| s.fill.clone());
    // A line drawing nothing still states its width, dash, ends and corners, read as a
    // drawn line's.
    let geometry = match drawn {
        Some(spec) => spec,
        None => {
            let mut probe = ln.clone();
            probe.choice = Some(a::LinePropertiesChoiceChoice::SolidFill(Box::new(black())));
            paints
                .outline(&applied(&probe, None))?
                .unwrap_or_else(|| plain_line(ResolvedColor::opaque(Rgb::new(0, 0, 0)), 0.0))
        }
    };
    Ok(Outline {
        width: geometry.width,
        width_stated: ln.w.is_some(),
        fill,
        no_fill,
        dash: geometry.dash,
        dash_stated: matches!(
            ln.choice_2,
            Some(a::LinePropertiesChoice2Choice::PrstDash(_))
        ),
        custom_dash: geometry.custom_dash,
        cap: geometry.cap,
        join: geometry.join,
        miter_limit: geometry.miter_limit,
        compound: geometry.compound,
        inset: geometry.inset,
        head: geometry.head,
        tail: geometry.tail,
    })
}

/// The line `outline` states with what it leaves out as `style` has it, `style` itself where it states none
/// ([`Outline::over`]).
pub(crate) fn line_or(
    outline: Option<&Outline>,
    style: Option<&OutlineSpec>,
) -> Option<OutlineSpec> {
    match outline {
        Some(outline) => outline.over(style),
        None => style.cloned(),
    }
}
