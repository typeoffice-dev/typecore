//! A line read from the model, one property at a time as the resolver
//! applies it, with its colours resolved.

use typecore_color::ResolvedColor;
use typecore_model::resolve::AppliedLine;
use typecore_model::resolve::{Fill, LineJoin, SchemaColor};
use typecore_model::schema::a;

use super::Paints;
use super::fill::{GradientSpec, PatternSpec, gradient, pattern};
use crate::error::RenderError;
use crate::units::{fraction, px};

/// The width of a line that states none: 0.75 pt (9,525 EMU), the width
/// PowerPoint 16.114 draws a shape's or a connector's `a:ln` without `w` at
/// (measured from its PDF).
const DEFAULT_WIDTH_EMU: i64 = 9_525;
/// The most dashes of a custom dash that are read. A theme's line is drawn on everything that
/// names it, its dashes with it.
const MOST_DASHES: usize = 64;
/// The limit of a miter whose `a:miter` states no `lim`.
const UNSTATED_MITER_LIMIT: f64 = 8.0;

/// What paints a line.
#[derive(Clone, Debug, PartialEq)]
pub enum LineFill {
    Solid(ResolvedColor),
    Gradient(GradientSpec),
    Pattern(PatternSpec),
}

/// A preset dash (`a:prstDash`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DashStyle {
    #[default]
    Solid,
    Dash,
    Dot,
    DashDot,
    LgDash,
    LgDashDot,
    LgDashDotDot,
    SysDash,
    SysDot,
    SysDashDot,
    SysDashDotDot,
}

/// The shape of a line's open ends (`@cap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

/// The shape of a line's corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

impl Join {
    /// The corner the model's join `join` draws.
    pub const fn of(join: LineJoin) -> Join {
        match join {
            LineJoin::Round => Join::Round,
            LineJoin::Bevel => Join::Bevel,
            LineJoin::Miter => Join::Miter,
        }
    }
}

/// A line split into parallel strokes (`@cmpd`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compound {
    #[default]
    Single,
    Double,
    ThickThin,
    ThinThick,
    Triple,
}

/// An arrowhead's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowType {
    Triangle,
    Stealth,
    Diamond,
    Oval,
    Arrow,
}

/// An arrowhead's width or length, as a multiple of the line's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowSize {
    Sm,
    Med,
    Lg,
}

/// One end of a line that carries an arrowhead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrowEnd {
    pub ty: ArrowType,
    pub width: ArrowSize,
    pub length: ArrowSize,
}

/// A line that draws: its fill is set.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineSpec {
    /// The width, in px.
    pub width: f64,
    pub fill: LineFill,
    pub dash: DashStyle,
    /// `a:custDash`: dash and space lengths in turn, as multiples of the
    /// line's width; `None` where the line states no stops.
    pub custom_dash: Option<Vec<f64>>,
    pub cap: Option<Cap>,
    /// The corners.
    pub join: Option<Join>,
    /// `a:miter @lim` as a ratio of the miter's length to the line's width
    /// (`800000`, 800 %, is 8), which is what SVG's miter limit measures;
    /// `None` where the line states none, drawn at SVG's default of 4 as
    /// SlideGlance 1 drew every miter. Read as the ratio the schema names,
    /// not measured against PowerPoint.
    pub miter_limit: Option<f64>,
    pub compound: Compound,
    /// `@algn="in"`: the stroke lies inside the edge.
    pub inset: bool,
    pub head: Option<ArrowEnd>,
    pub tail: Option<ArrowEnd>,
}

impl OutlineSpec {
    /// How far a line centred on an outline, drawn `scale` times as wide, reaches past it.
    pub fn outside(&self, scale: f64) -> f64 {
        if self.inset {
            0.0
        } else {
            self.width * scale / 2.0
        }
    }
}

impl Paints<'_> {
    /// The line `line` states; `None` where no stage gives it a fill, or the
    /// fill draws nothing (`a:noFill`, or a picture, which a line cannot be painted
    /// with). A pattern paints the stroke, its missing colours black and white as a
    /// shape's are: PowerPoint 16.114 for Mac drew a 24 pt outline in `lgCheck` with
    /// both colours, and black for a missing foreground and white for a missing
    /// background (`testing/powerpoint-probes/not-drawn`, `pattern`). A line of width 0
    /// is not stroked (PowerPoint 16.114, measured from its PDF).
    pub fn outline(&self, line: &AppliedLine<'_>) -> Result<Option<OutlineSpec>, RenderError> {
        let Some(applied) = &line.fill else {
            return Ok(None);
        };
        if line.width.as_ref().is_some_and(|w| w.value == 0) {
            return Ok(None);
        }
        let placeholder = applied.value.placeholder_color.map(SchemaColor::from);
        let fill = match applied.value.value {
            Fill::Solid(s) => LineFill::Solid(self.palette.solid(s, placeholder)?),
            Fill::Gradient(g) => LineFill::Gradient(gradient(self.palette, g, placeholder)?),
            Fill::Pattern(p) => LineFill::Pattern(pattern(self.palette, p, placeholder)?),
            Fill::None | Fill::Group | Fill::Picture(_) => return Ok(None),
        };
        Ok(Some(Self::painted(line, fill)))
    }

    /// The line `line` states, painted with `fill` whatever its own fill.
    pub fn painted(line: &AppliedLine<'_>, fill: LineFill) -> OutlineSpec {
        let width = px(line.width.as_ref().map_or(DEFAULT_WIDTH_EMU, |w| w.value));
        let (dash, custom_dash) = match line.dash.as_ref().map(|d| d.value) {
            Some(a::LinePropertiesChoice2Choice::PrstDash(d)) => (dash_style(d.val.as_ref()), None),
            Some(a::LinePropertiesChoice2Choice::CustDash(list)) if !list.ds.is_empty() => (
                DashStyle::Solid,
                Some(
                    list.ds
                        .iter()
                        .take(MOST_DASHES)
                        .flat_map(|ds| [fraction(ds.d, 1.0), fraction(ds.sp, 1.0)])
                        .collect(),
                ),
            ),
            Some(a::LinePropertiesChoice2Choice::CustDash(_)) | None => (DashStyle::Solid, None),
        };
        let join = line.join.as_ref().map(|j| match j.value {
            a::LinePropertiesChoice3Choice::Round(_) => Join::Round,
            a::LinePropertiesChoice3Choice::Bevel(_) => Join::Bevel,
            a::LinePropertiesChoice3Choice::Miter(_) => Join::Miter,
        });
        // PowerPoint 16.113.4 writes a miter's `lim` to its PDF as the limit
        // `lim / 100000`, at least 1, and a miter stating none at 8
        // (`testing/powerpoint-probes/miter-limit`).
        let miter_limit = line.join.as_ref().and_then(|j| match j.value {
            a::LinePropertiesChoice3Choice::Miter(m) => {
                Some(m.lim.map_or(UNSTATED_MITER_LIMIT, |lim| {
                    (lim.0 as f64 / 100_000.0).max(1.0)
                }))
            }
            a::LinePropertiesChoice3Choice::Round(_) | a::LinePropertiesChoice3Choice::Bevel(_) => {
                None
            }
        });
        OutlineSpec {
            width,
            fill,
            dash,
            custom_dash,
            // An unknown token reads as unstated, as SlideGlance 1's parser
            // read it.
            cap: line.cap.as_ref().and_then(|c| match c.value {
                a::LineCap::Flat => Some(Cap::Butt),
                a::LineCap::Rnd => Some(Cap::Round),
                a::LineCap::Sq => Some(Cap::Square),
                a::LineCap::Unknown(_) => None,
            }),
            join,
            miter_limit,
            compound: match line.compound.as_ref().map(|c| c.value) {
                Some(a::CompoundLine::Dbl) => Compound::Double,
                Some(a::CompoundLine::ThickThin) => Compound::ThickThin,
                Some(a::CompoundLine::ThinThick) => Compound::ThinThick,
                Some(a::CompoundLine::Tri) => Compound::Triple,
                Some(a::CompoundLine::Sng | a::CompoundLine::Unknown(_)) | None => Compound::Single,
            },
            inset: match line.alignment.as_ref().map(|al| al.value) {
                Some(a::PenAlignment::In) => true,
                Some(a::PenAlignment::Ctr | a::PenAlignment::Unknown(_)) | None => false,
            },
            head: line.head_end.as_ref().and_then(|e| arrow_end(e.value)),
            tail: line.tail_end.as_ref().and_then(|e| arrow_end(e.value)),
        }
    }
}

/// A preset dash; an unknown token reads as solid.
fn dash_style(val: Option<&a::PresetLineDashVal>) -> DashStyle {
    match val {
        Some(a::PresetLineDashVal::Dash) => DashStyle::Dash,
        Some(a::PresetLineDashVal::Dot) => DashStyle::Dot,
        Some(a::PresetLineDashVal::DashDot) => DashStyle::DashDot,
        Some(a::PresetLineDashVal::LgDash) => DashStyle::LgDash,
        Some(a::PresetLineDashVal::LgDashDot) => DashStyle::LgDashDot,
        Some(a::PresetLineDashVal::LgDashDotDot) => DashStyle::LgDashDotDot,
        Some(a::PresetLineDashVal::SysDash) => DashStyle::SysDash,
        Some(a::PresetLineDashVal::SysDot) => DashStyle::SysDot,
        Some(a::PresetLineDashVal::SysDashDot) => DashStyle::SysDashDot,
        Some(a::PresetLineDashVal::SysDashDotDot) => DashStyle::SysDashDotDot,
        Some(a::PresetLineDashVal::Solid | a::PresetLineDashVal::Unknown(_)) | None => {
            DashStyle::Solid
        }
    }
}

/// An arrowhead; none for `none` and for an unknown kind, and an unknown
/// size reads as `med`.
fn arrow_end(end: &a::LineEndProperties) -> Option<ArrowEnd> {
    let ty = match end.type_.as_ref()? {
        a::LineEndType::None | a::LineEndType::Unknown(_) => return None,
        a::LineEndType::Triangle => ArrowType::Triangle,
        a::LineEndType::Stealth => ArrowType::Stealth,
        a::LineEndType::Diamond => ArrowType::Diamond,
        a::LineEndType::Oval => ArrowType::Oval,
        a::LineEndType::Arrow => ArrowType::Arrow,
    };
    let size = |s: Option<ArrowSizeToken>| match s {
        Some(ArrowSizeToken::Sm) => ArrowSize::Sm,
        Some(ArrowSizeToken::Lg) => ArrowSize::Lg,
        Some(ArrowSizeToken::Med) | None => ArrowSize::Med,
    };
    Some(ArrowEnd {
        ty,
        width: size(end.w.as_ref().map(ArrowSizeToken::from_width)),
        length: size(end.len.as_ref().map(ArrowSizeToken::from_length)),
    })
}

/// The three sizes `ST_LineEndWidth` and `ST_LineEndLength` share.
#[derive(Clone, Copy)]
enum ArrowSizeToken {
    Sm,
    Med,
    Lg,
}

impl ArrowSizeToken {
    fn from_width(w: &a::LineEndWidth) -> Self {
        match w {
            a::LineEndWidth::Sm => Self::Sm,
            a::LineEndWidth::Med | a::LineEndWidth::Unknown(_) => Self::Med,
            a::LineEndWidth::Lg => Self::Lg,
        }
    }

    fn from_length(l: &a::LineEndLength) -> Self {
        match l {
            a::LineEndLength::Sm => Self::Sm,
            a::LineEndLength::Med | a::LineEndLength::Unknown(_) => Self::Med,
            a::LineEndLength::Lg => Self::Lg,
        }
    }
}
