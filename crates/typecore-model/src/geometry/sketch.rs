//! Sketched outlines: the hand-drawn path PowerPoint draws and writes for a shape whose line
//! carries a sketch style (`ask:lineSketchStyleProps`), generated from the geometry the sketch
//! stores, its seed, its style, the shape's size and whether the shape states a fill.
//!
//! The rule, measured in PowerPoint 16.114 against the paths it writes when it saves a deck
//! (`testing/powerpoint-probes/sketched-outlines`):
//!
//! - The stored geometry's paths are resolved at the shape's size in whole EMU. A path that
//!   holds an arc, a quadratic or a close is first normalised: drawn in a 10,000 by 10,000 space
//!   when it is narrower or lower than 10,000 units, a preset's subpath closed at its end when a
//!   close stands anywhere in it and a preset's arcs that go on from one another taken as one (as
//!   PowerPoint's own definitions of the presets state them; a custom geometry keeps its closes
//!   and arcs as written), its lines, quadratics
//!   and arcs turned into cubic Beziers (an arc cut into equal sweeps of at most a quarter turn,
//!   each piece's start and sweep at whole 60,000ths of a degree),
//!   and a closing line added where a close leaves the pen away from the start; after the path
//!   is scaled to the shape, every cubic whose control points lie on its chord is a line again
//!   (`irregularSeal1`'s steep sides, measured in PowerPoint 16.114). A path written against a size of its own is then scaled to the shape's size,
//!   rounding down.
//! - One Mersenne twister (MT19937) seeded with the seed draws every random number of the shape,
//!   path by path. On a shape stating a fill, a path that strokes is generated twice: its fill
//!   alone first, then its outline alone; the outlines are written first, in order, then the
//!   fills.
//! - A line of 10 units or more is cut into pieces (one for the curved style, one per 700,000
//!   units for freehand, per 600,000 for scribble, each piece's length jittered for the last two)
//!   whose ends lie on the line; each piece is a cubic whose control points are drawn from boxes
//!   along and across the piece that depend on the style. Freehand and scribble mirror a piece's
//!   first control point from the last one of the piece before it, so the pieces join smoothly.
//! - A cubic keeps its end and has each control point moved by a random distance in a random
//!   direction, bounded by the cubic's own size.
//! - Every point is rounded half away from zero to a whole unit as it is made.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use slideglance_ooxml::Unknown;
use slideglance_ooxml::value as units;

use slideglance_ooxml::Value;

use super::eval::{Resolved, ResolvedPath};
use super::{Definition, PathFill};
use crate::schema::{a, ask};

/// A sketch style other than none (`ask:lineSketchCurved`, `ask:lineSketchFreehand`,
/// `ask:lineSketchScribble`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SketchStyle {
    Curved,
    Freehand,
    Scribble,
}

/// The URI of the line extension (`a:ln/a:extLst/a:ext`) that holds a line's sketch
/// (`ask:lineSketchStyleProps`).
pub const SKETCH_EXTENSION: &str = "{C807C97D-BFC1-408E-A445-0C87EB9F89A2}";

/// The seed PowerPoint 16.114 writes when a sketch style is picked in a session that has drawn
/// the style gallery once: every pick measured wrote it. A sketch stating no seed is drawn with
/// it too: PowerPoint draws such a sketch with a seed it takes from the state of its session,
/// and writes that seed when it saves (1,890,954,071 in one session), so no fixed seed is
/// PowerPoint's.
pub const PICKED_SEED: u32 = 1_219_033_472;

/// What a sketched path is generated from.
#[derive(Debug, Clone, Copy)]
pub struct SketchInput<'a> {
    /// The geometry the sketch stores.
    pub geometry: &'a Definition,
    /// The stored geometry's adjust values.
    pub adjust: &'a BTreeMap<String, f64>,
    /// The shape's width and height in EMU, unrotated.
    pub width: i64,
    pub height: i64,
    pub seed: u32,
    pub style: SketchStyle,
    /// Whether the shape's own properties state a fill other than none; a shape stating no
    /// fill element counts as filled.
    pub filled: bool,
}

/// The sketch a shape's own line states (`ask:lineSketchStyleProps` in the `a:ln` of its
/// properties), when its style is not none.
#[derive(Debug, Clone)]
pub struct ShapeSketch {
    pub style: SketchStyle,
    pub seed: u32,
    /// Whether the sketch states its seed (`@sd`); [`PICKED_SEED`] stands in when it does not.
    pub seed_stated: bool,
    /// The geometry the sketch stores and its adjust values; `None` when it stores none.
    pub stored: Option<(Definition, BTreeMap<String, f64>)>,
}

impl ShapeSketch {
    /// The sketch `sp_pr`'s line states; `None` when it states none or `lineSketchNone`.
    #[must_use]
    pub fn of(sp_pr: &a::ShapeProperties) -> Option<Self> {
        let props = style_props(sp_pr)?;
        let style = match props.type_.as_deref().and_then(|t| t.choice.as_ref()) {
            Some(ask::LineSketchTypePropertiesChoiceChoice::LineSketchCurved(_)) => {
                SketchStyle::Curved
            }
            Some(ask::LineSketchTypePropertiesChoiceChoice::LineSketchFreehand(_)) => {
                SketchStyle::Freehand
            }
            Some(ask::LineSketchTypePropertiesChoiceChoice::LineSketchScribble(_)) => {
                SketchStyle::Scribble
            }
            Some(ask::LineSketchTypePropertiesChoiceChoice::LineSketchNone(_)) | None => {
                return None;
            }
        };
        let stored = props.choice.as_ref().and_then(|choice| match choice {
            ask::LineSketchStylePropertiesChoiceChoice::PrstGeom(g) => g
                .prst
                .as_ref()
                .map(Value::format)
                .and_then(|name| super::preset(&name))
                .map(|def| (def, super::adjust_values(g.av_lst.as_deref()))),
            ask::LineSketchStylePropertiesChoiceChoice::CustGeom(g) => {
                Some((super::custom(g), BTreeMap::new()))
            }
        });
        Some(Self {
            style,
            seed: props
                .sd
                .and_then(|sd| u32::try_from(sd).ok())
                .unwrap_or(PICKED_SEED),
            seed_stated: props.sd.is_some_and(|sd| u32::try_from(sd).is_ok()),
            stored,
        })
    }

    /// The sketched path of the stored geometry for a shape `width` by `height` EMU whose own
    /// properties are `sp_pr`.
    ///
    /// # Errors
    ///
    /// [`SketchRefusal::NothingStored`] when the sketch stores no geometry, and the bounds
    /// [`sketch`] keeps to.
    pub fn sketched(
        &self,
        sp_pr: &a::ShapeProperties,
        width: i64,
        height: i64,
    ) -> Result<Sketched, SketchRefusal> {
        let (geometry, adjust) = self.stored.as_ref().ok_or(SketchRefusal::NothingStored)?;
        if !self.seed_stated {
            return Err(SketchRefusal::NoSeed);
        }
        sketch(&SketchInput {
            geometry,
            adjust,
            width,
            height,
            seed: self.seed,
            style: self.style,
            filled: states_fill(sp_pr),
        })
    }
}

/// The custom geometry a shape `width` by `height` EMU whose own properties are `sp_pr` is
/// written with when its line states a sketch: the sketched path of the geometry the sketch
/// stores, as PowerPoint 16.114 writes it in `spPr` when it saves the shape.
///
/// # Errors
///
/// [`SketchRefusal::NoSketch`] when the line states no sketch, and what
/// [`ShapeSketch::sketched`] refuses.
pub fn sketched_geometry(
    sp_pr: &a::ShapeProperties,
    width: i64,
    height: i64,
) -> Result<a::CustomGeometry2D, SketchRefusal> {
    ShapeSketch::of(sp_pr)
        .ok_or(SketchRefusal::NoSketch)?
        .sketched(sp_pr, width, height)
        .map(|s| s.to_custom_geometry())
}

/// The geometry a shape or picture whose line states a sketch holds in its own properties
/// `sp_pr` at `width` by `height` EMU: the sketched path ([`sketched_geometry`]) when it has a
/// width and a height the generator takes ([`SketchRefusal`]), and otherwise the geometry the
/// sketch stores. The second is this
/// crate's own rule, not a measurement: a sketched path's guides divide by the size it is
/// written at, and PowerPoint 16.114 draws an element whose own geometry is a preset as its
/// stored geometry, plain (`sk-draw` 10). `None` when the line states no sketch, or one storing
/// no geometry.
#[must_use]
pub fn sketched_own_geometry(
    sp_pr: &a::ShapeProperties,
    width: i64,
    height: i64,
) -> Option<a::ShapePropertiesChoiceChoice> {
    if width > 0 && height > 0 {
        match sketched_geometry(sp_pr, width, height) {
            Ok(g) => return Some(a::ShapePropertiesChoiceChoice::CustGeom(Box::new(g))),
            Err(SketchRefusal::NoSketch) => return None,
            // A size or a stored geometry the generator refuses keeps the stored geometry.
            Err(_) => {}
        }
    }
    ShapeSketch::of(sp_pr)?;
    match style_props(sp_pr)?.choice.as_ref()? {
        ask::LineSketchStylePropertiesChoiceChoice::PrstGeom(g) => {
            Some(a::ShapePropertiesChoiceChoice::PrstGeom(g.clone()))
        }
        ask::LineSketchStylePropertiesChoiceChoice::CustGeom(g) => {
            Some(a::ShapePropertiesChoiceChoice::CustGeom(g.clone()))
        }
    }
}

/// Whether `sp_pr`'s line states a sketch (of whatever style) storing no geometry: what a
/// placeholder whose geometry comes from its slide layout is written with until the build
/// stores that geometry ([`store_geometry`]).
#[must_use]
pub fn sketch_stores_nothing(sp_pr: &a::ShapeProperties) -> bool {
    style_props(sp_pr).is_some_and(|props| props.choice.is_none())
}

/// `sp_pr` with `geometry` stored in its line's sketch, as the geometry the sketch is generated
/// from; `sp_pr` as it is when its line states no sketch.
#[must_use]
pub fn store_geometry(
    sp_pr: &a::ShapeProperties,
    geometry: &a::ShapePropertiesChoiceChoice,
) -> a::ShapeProperties {
    let mut out = sp_pr.clone();
    if let Some(props) = out
        .ln
        .as_deref_mut()
        .and_then(|ln| ln.ext_lst.as_deref_mut())
        .and_then(|lst| {
            lst.ext
                .iter_mut()
                .find_map(|e| e.line_sketch_style_props.as_deref_mut())
        })
    {
        props.choice = Some(match geometry {
            a::ShapePropertiesChoiceChoice::PrstGeom(g) => {
                ask::LineSketchStylePropertiesChoiceChoice::PrstGeom(g.clone())
            }
            a::ShapePropertiesChoiceChoice::CustGeom(g) => {
                ask::LineSketchStylePropertiesChoiceChoice::CustGeom(g.clone())
            }
        });
    }
    out
}

/// The sketch properties `sp_pr`'s line states (`ask:lineSketchStyleProps`), of whatever
/// style.
fn style_props(sp_pr: &a::ShapeProperties) -> Option<&ask::LineSketchStyleProperties> {
    sp_pr
        .ln
        .as_deref()?
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .find_map(|e| e.line_sketch_style_props.as_deref())
}

/// Whether a shape's own properties count as filled for its sketch: every shape but one whose
/// properties state `a:noFill`; a fill the shape takes from its style is not looked at.
#[must_use]
pub fn states_fill(sp_pr: &a::ShapeProperties) -> bool {
    !matches!(
        sp_pr.choice_2,
        Some(a::ShapePropertiesChoice2Choice::NoFill(_))
    )
}

/// The widest and the tallest shape a sketch is generated for: the greatest extent the model
/// reads in `a:ext` (`a:CT_PositiveSize2D`, an `int`).
pub const GREATEST_SKETCHED_SIZE: i64 = 2_147_483_647;

/// The most commands a stored geometry may hold for a sketch to be generated from it. A preset
/// holds a few dozen and a freeform drawn by hand a few thousand; a deck is outside input, and
/// this keeps the work one sketch asks for bounded.
pub const MOST_STORED_COMMANDS: usize = 16_384;

/// The most pieces one line is planned to be cut into: a line across the largest slide (56 in)
/// is cut into fewer than 90; a longer line is planned as this many, longer, pieces, and drawn
/// in at most twice as many (the walk along a line ends there).
pub const MOST_PIECES: f64 = 4_096.0;

/// The most commands a sketched geometry may hold, every path together: past it the sketch is
/// refused, so the work and the memory one edit of a sketched shape takes stay bounded.
pub const MOST_SKETCHED_COMMANDS: usize = 262_144;

/// Why no sketched path is generated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SketchRefusal {
    /// The line states no sketch, or `lineSketchNone`.
    NoSketch,
    /// The sketch stores no geometry to generate the path from.
    NothingStored,
    /// The shape is wider or taller than [`GREATEST_SKETCHED_SIZE`], or of a negative size.
    Size { width: i64, height: i64 },
    /// The stored geometry holds more than [`MOST_STORED_COMMANDS`] commands.
    StoredCommands(usize),
    /// The sketched path would hold more than [`MOST_SKETCHED_COMMANDS`] commands.
    SketchedCommands,
    /// The sketch states no seed: PowerPoint 16.114 draws it with a seed of its session, which
    /// no file states, and writes a path that seed does not draw (`sk-seed`).
    NoSeed,
}

impl std::fmt::Display for SketchRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSketch => write!(f, "the line states no sketch"),
            Self::NothingStored => write!(f, "the line's sketch stores no geometry"),
            Self::Size { width, height } => write!(
                f,
                "a sketch is generated for a shape at most {GREATEST_SKETCHED_SIZE} EMU each way, not {width} by {height}"
            ),
            Self::StoredCommands(n) => write!(
                f,
                "the sketch's stored geometry holds {n} commands, more than the {MOST_STORED_COMMANDS} a sketch is generated from"
            ),
            Self::SketchedCommands => write!(
                f,
                "the sketched path would hold more than {MOST_SKETCHED_COMMANDS} commands"
            ),
            Self::NoSeed => write!(f, "the line's sketch states no seed"),
        }
    }
}

impl std::error::Error for SketchRefusal {}

/// A point in whole units.
pub type Pt = (i64, i64);

/// One command of a sketched path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SketchCommand {
    Move(Pt),
    Line(Pt),
    Cubic(Pt, Pt, Pt),
    Close,
}

/// One sketched path, written `width` by `height`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SketchedPath {
    pub width: i64,
    pub height: i64,
    pub fill: PathFill,
    pub stroke: bool,
    pub commands: Vec<SketchCommand>,
}

/// A sketched geometry: its paths in the order they are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sketched {
    pub paths: Vec<SketchedPath>,
    /// The path whose ends give the geometry's guides and connection sites: the last path of
    /// the outlines (or of the paths, on a shape whose paths are not split).
    pub sites_from: Option<usize>,
}

/// The sketched path of `input`'s geometry.
///
/// # Errors
///
/// [`SketchRefusal`] when the shape's size, the stored geometry or the sketched path passes the
/// bounds this generator keeps to.
pub fn sketch(input: &SketchInput<'_>) -> Result<Sketched, SketchRefusal> {
    let (w, h) = (input.width, input.height);
    if !(0..=GREATEST_SKETCHED_SIZE).contains(&w) || !(0..=GREATEST_SKETCHED_SIZE).contains(&h) {
        return Err(SketchRefusal::Size {
            width: w,
            height: h,
        });
    }
    let stored = input.geometry.command_count();
    if stored > MOST_STORED_COMMANDS {
        return Err(SketchRefusal::StoredCommands(stored));
    }
    let resolved = input
        .geometry
        .resolved_paths(w as f64, h as f64, input.adjust);
    let mut twister = Twister::new(input.seed);
    let style = Style::of(input.style);
    let mut budget = MOST_SKETCHED_COMMANDS;
    let mut outlines = Vec::new();
    let mut fills = Vec::new();
    for path in &resolved {
        let prepared = prepare(path, w, h, !input.geometry.name.is_empty());
        if input.filled && path.stroke {
            let fill = sketch_path(&prepared, &style, &mut twister, &mut budget)?;
            let outline = sketch_path(&prepared, &style, &mut twister, &mut budget)?;
            fills.push(SketchedPath {
                stroke: false,
                ..fill
            });
            outlines.push(SketchedPath {
                fill: PathFill::None,
                ..outline
            });
        } else {
            outlines.push(sketch_path(&prepared, &style, &mut twister, &mut budget)?);
        }
    }
    outlines.retain(|p| {
        p.commands
            .iter()
            .any(|c| !matches!(c, SketchCommand::Move(_)))
    });
    fills.retain(|p| {
        p.commands
            .iter()
            .any(|c| !matches!(c, SketchCommand::Move(_)))
    });
    let sites_from = outlines.len().checked_sub(1);
    outlines.extend(fills);
    Ok(Sketched {
        paths: outlines,
        sites_from,
    })
}

impl Sketched {
    /// The sketched geometry as the custom geometry PowerPoint writes in the shape's own
    /// properties: a guide pair `csX<i>`, `csY<i>` and a connection site at every point a
    /// command of the last outline path ends on, the text rectangle the whole shape, and the
    /// paths, each `extrusionOk="0"`.
    #[must_use]
    pub fn to_custom_geometry(&self) -> a::CustomGeometry2D {
        let (ends, w, h) = match self.sites_from.and_then(|i| self.paths.get(i)) {
            Some(path) => (
                path.commands
                    .iter()
                    .filter_map(|c| match *c {
                        SketchCommand::Move(p)
                        | SketchCommand::Line(p)
                        | SketchCommand::Cubic(_, _, p) => Some(p),
                        SketchCommand::Close => None,
                    })
                    .collect(),
                path.width,
                path.height,
            ),
            None => (Vec::new(), 0, 0),
        };
        let (gd, cxn) = super::written::site_guides(&ends, w, h);
        let pt = |p: Pt| a::AdjPoint2D {
            x: Some(units::AdjCoordinate::Emu(p.0)),
            y: Some(units::AdjCoordinate::Emu(p.1)),
            unknown: Unknown::default(),
        };
        let path = |p: &SketchedPath| a::Path2D {
            w: Some(units::Emu(p.width)),
            h: Some(units::Emu(p.height)),
            fill: super::written::fill_mode(p.fill),
            stroke: (!p.stroke).then_some(false),
            extrusion_ok: Some(false),
            choice: p
                .commands
                .iter()
                .map(|c| match *c {
                    SketchCommand::Move(e) => {
                        a::Path2DChoiceChoice::MoveTo(Box::new(a::Path2DMoveTo {
                            pt: Some(Box::new(pt(e))),
                            unknown: Unknown::default(),
                        }))
                    }
                    SketchCommand::Line(e) => {
                        a::Path2DChoiceChoice::LnTo(Box::new(a::Path2DLineTo {
                            pt: Some(Box::new(pt(e))),
                            unknown: Unknown::default(),
                        }))
                    }
                    SketchCommand::Cubic(c1, c2, e) => {
                        a::Path2DChoiceChoice::CubicBezTo(Box::new(a::Path2DCubicBezierTo {
                            pt: vec![pt(c1), pt(c2), pt(e)],
                            unknown: Unknown::default(),
                        }))
                    }
                    SketchCommand::Close => a::Path2DChoiceChoice::Close(Box::default()),
                })
                .collect(),
            unknown: Unknown::default(),
        };
        super::written::custom_geometry(gd, cxn, self.paths.iter().map(path).collect())
    }
}

/// The 32-bit Mersenne twister (MT19937) with its standard seeding.
struct Twister {
    state: [u32; 624],
    index: usize,
}

impl Twister {
    fn new(seed: u32) -> Self {
        let mut state = [0u32; 624];
        state[0] = seed;
        for i in 1..624 {
            let prev = state[i - 1];
            state[i] = 1_812_433_253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        Self { state, index: 624 }
    }

    fn twist(&mut self) {
        for i in 0..624 {
            let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % 624] & 0x7fff_ffff);
            let mut next = self.state[(i + 397) % 624] ^ (y >> 1);
            if y & 1 != 0 {
                next ^= 0x9908_b0df;
            }
            self.state[i] = next;
        }
        self.index = 0;
    }

    fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            self.twist();
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    /// The next draw reduced into `[0, range)` as C's `fmod` reduces it.
    fn within(&mut self, range: f64) -> f64 {
        f64::from(self.next_u32()) % range
    }
}

/// A range of offsets as factors of a piece's length.
#[derive(Debug, Clone, Copy)]
struct Span {
    lo: f64,
    hi: f64,
}

/// The constants of one style.
struct Style {
    /// The length one piece of a line covers; `None` for one piece a line.
    piece: Option<f64>,
    along1: Span,
    across1: Span,
    along2: Span,
    across2: Span,
    /// The curved style bounds the offset across a piece to ±170,000 units.
    across_cap: Option<f64>,
    /// A piece's first control point mirrors the last one of the piece before it.
    mirrors: bool,
    /// How far a cubic's control points move: at least `cubic.0` of their reach,
    /// a reach of `cubic.1` of the shorter of the cubic's last two legs.
    cubic: (f64, f64),
}

impl Style {
    fn of(style: SketchStyle) -> Self {
        let span = |lo, hi| Span { lo, hi };
        match style {
            SketchStyle::Curved => Self {
                piece: None,
                along1: span(0.1, 0.5),
                across1: span(-0.09, 0.09),
                along2: span(-0.5, -0.1),
                across2: span(-0.09, 0.09),
                across_cap: Some(170_000.0),
                mirrors: false,
                cubic: (0.06, 0.2),
            },
            SketchStyle::Freehand => Self {
                piece: Some(700_000.0),
                along1: span(0.2, 0.5),
                across1: span(-0.05, 0.05),
                along2: span(-0.5, -0.2),
                across2: span(-0.05, 0.05),
                across_cap: None,
                mirrors: true,
                cubic: (0.09, 0.25),
            },
            SketchStyle::Scribble => Self {
                piece: Some(600_000.0),
                along1: span(0.2, 0.5),
                across1: span(-0.12, 0.0),
                along2: span(-0.5, -0.2),
                across2: span(0.0, 0.12),
                across_cap: None,
                mirrors: true,
                cubic: (0.07, 0.3),
            },
        }
    }

    /// The bounds of an offset across a piece `length` long.
    fn across(&self, span: Span, length: f64) -> (f64, f64) {
        let (lo, hi) = (span.lo * length, span.hi * length);
        match self.across_cap {
            Some(cap) => (lo.max(-cap), hi.min(cap)),
            None => (lo, hi),
        }
    }
}

/// A command of a path in whole units, ready to be sketched.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Prepared {
    Move(Pt),
    Line(Pt),
    Cubic(Pt, Pt, Pt),
    Close,
}

/// A path in whole units with its written size.
struct PreparedPath {
    width: i64,
    height: i64,
    fill: PathFill,
    stroke: bool,
    commands: Vec<Prepared>,
}

/// The least and the greatest coordinate the model reads (`a:ST_Coordinate`).
const LEAST_COORDINATE: f64 = -27_273_042_329_600.0;
const GREATEST_COORDINATE: f64 = 27_273_042_316_900.0;

/// Half away from zero to a whole unit, held to the coordinates the model reads (a value that
/// is not a number counts as 0), so every difference of two points is exact in `i64`.
fn whole(v: f64) -> i64 {
    if v.is_nan() {
        return 0;
    }
    v.clamp(LEAST_COORDINATE, GREATEST_COORDINATE).round() as i64
}

fn whole_pt(x: f64, y: f64) -> Pt {
    (whole(x), whole(y))
}

/// The side below which a normalised path is drawn in a 10,000 by 10,000 space.
const NORMAL_SPACE: i64 = 10_000;

/// `path` in whole units at the shape's `w` by `h`: normalised when it holds an arc, a
/// quadratic or a close, then scaled to the shape when it is written against a size of its
/// own.
fn prepare(path: &ResolvedPath, w: i64, h: i64, preset: bool) -> PreparedPath {
    let own = path.w > 0.0 && path.h > 0.0;
    let (mut pw, mut ph) = if own {
        (whole(path.w), whole(path.h))
    } else {
        (w, h)
    };
    let mut commands: Vec<Resolved> = path
        .commands
        .iter()
        .map(|c| match *c {
            Resolved::Move(x, y) => Resolved::Move(whole(x) as f64, whole(y) as f64),
            Resolved::Line(x, y) => Resolved::Line(whole(x) as f64, whole(y) as f64),
            Resolved::Quad(p) => Resolved::Quad(p.map(|v| whole(v) as f64)),
            Resolved::Cubic(p) => Resolved::Cubic(p.map(|v| whole(v) as f64)),
            Resolved::Arc {
                wr,
                hr,
                start,
                swing,
            } => Resolved::Arc {
                wr: whole(wr) as f64,
                hr: whole(hr) as f64,
                start: whole(start) as f64,
                swing: whole(swing) as f64,
            },
            Resolved::Close => Resolved::Close,
        })
        // An arc's swing is held to one turn either way, as the rest of the geometry holds it,
        // so an arc is cut into at most four cubics. An arc of no radius or no swing stays: its
        // cubic takes the random draws a saved sketch shows for it (`round2DiagRect`'s corners
        // of no radius, measured in PowerPoint 16.114).
        .map(|c| match c {
            Resolved::Arc {
                wr,
                hr,
                start,
                swing,
            } => Resolved::Arc {
                wr,
                hr,
                start: start % FULL_TURN,
                swing: swing.clamp(-FULL_TURN, FULL_TURN),
            },
            other => other,
        })
        .collect();
    let normalises = commands.iter().any(|c| {
        matches!(
            c,
            Resolved::Arc { .. } | Resolved::Quad(_) | Resolved::Close
        )
    });
    let mut prepared = if normalises {
        if (pw < NORMAL_SPACE || ph < NORMAL_SPACE) && pw > 0 && ph > 0 {
            let (sx, sy) = (
                NORMAL_SPACE as f64 / pw as f64,
                NORMAL_SPACE as f64 / ph as f64,
            );
            commands = commands
                .iter()
                .map(|c| rescale(*c, sx, sy, whole))
                .collect();
            pw = NORMAL_SPACE;
            ph = NORMAL_SPACE;
        }
        // A preset's arcs that go on from one another and its closes stand as PowerPoint's own
        // definitions of the presets state them; a custom geometry's stay as written.
        if preset {
            normalise(&merged_arcs(&closed_at_end(&commands)))
        } else {
            normalise(&commands)
        }
    } else {
        commands
            .iter()
            .filter_map(|c| match *c {
                Resolved::Move(x, y) => Some(Prepared::Move(whole_pt(x, y))),
                Resolved::Line(x, y) => Some(Prepared::Line(whole_pt(x, y))),
                Resolved::Cubic([a, b, c, d, e, f]) => Some(Prepared::Cubic(
                    whole_pt(a, b),
                    whole_pt(c, d),
                    whole_pt(e, f),
                )),
                Resolved::Quad(_) | Resolved::Arc { .. } | Resolved::Close => None,
            })
            .collect()
    };
    if own {
        let scale = |p: Pt| -> Pt {
            (
                whole((p.0 as f64 * w as f64 / pw as f64).floor()),
                whole((p.1 as f64 * h as f64 / ph as f64).floor()),
            )
        };
        if pw > 0 && ph > 0 {
            prepared = prepared
                .into_iter()
                .map(|c| match c {
                    Prepared::Move(p) => Prepared::Move(scale(p)),
                    Prepared::Line(p) => Prepared::Line(scale(p)),
                    Prepared::Cubic(a, b, e) => Prepared::Cubic(scale(a), scale(b), scale(e)),
                    Prepared::Close => Prepared::Close,
                })
                .collect();
        }
        pw = w;
        ph = h;
    }
    // A normalised path's cubics are judged straight at the size it is drawn at.
    if normalises {
        prepared = straightened(prepared);
    }
    PreparedPath {
        width: pw,
        height: ph,
        fill: path.fill,
        stroke: path.stroke,
        commands: prepared,
    }
}

fn rescale(c: Resolved, sx: f64, sy: f64, to_whole: impl Fn(f64) -> i64) -> Resolved {
    let at = |x: f64, y: f64| (to_whole(x * sx) as f64, to_whole(y * sy) as f64);
    match c {
        Resolved::Move(x, y) => {
            let (x, y) = at(x, y);
            Resolved::Move(x, y)
        }
        Resolved::Line(x, y) => {
            let (x, y) = at(x, y);
            Resolved::Line(x, y)
        }
        Resolved::Quad([a, b, c, d]) => {
            let (a, b) = at(a, b);
            let (c, d) = at(c, d);
            Resolved::Quad([a, b, c, d])
        }
        Resolved::Cubic([a, b, c, d, e, f]) => {
            let (a, b) = at(a, b);
            let (c, d) = at(c, d);
            let (e, f) = at(e, f);
            Resolved::Cubic([a, b, c, d, e, f])
        }
        Resolved::Arc {
            wr,
            hr,
            start,
            swing,
        } => Resolved::Arc {
            wr: to_whole(wr * sx) as f64,
            hr: to_whole(hr * sy) as f64,
            start,
            swing,
        },
        Resolved::Close => Resolved::Close,
    }
}

/// `commands` with each subpath's closes taken as one close at its end: a subpath a close ends
/// before its last command is closed after it (`accentCallout1`'s line `M x1 t, Z, L x1 b` is
/// drawn down and closed back up, measured in PowerPoint 16.114).
fn closed_at_end(commands: &[Resolved]) -> Vec<Resolved> {
    let mut out = Vec::with_capacity(commands.len());
    let mut closed = false;
    for c in commands {
        match c {
            Resolved::Move(..) => {
                if closed {
                    out.push(Resolved::Close);
                }
                closed = false;
                out.push(*c);
            }
            Resolved::Close => closed = true,
            _ => out.push(*c),
        }
    }
    if closed {
        out.push(Resolved::Close);
    }
    out
}

/// `commands` with every run of arcs that go on from one another (the same radii, each
/// starting at the angle the one before it ends, a whole turn apart or not) taken as one arc: `flowChartMagneticTape`'s
/// three quarter arcs and the part arc after them are cut into four equal sweeps, measured in
/// PowerPoint 16.114.
fn merged_arcs(commands: &[Resolved]) -> Vec<Resolved> {
    let mut out: Vec<Resolved> = Vec::with_capacity(commands.len());
    for c in commands {
        if let Resolved::Arc {
            wr,
            hr,
            start,
            swing,
        } = *c
            && let Some(Resolved::Arc {
                wr: pw,
                hr: ph,
                start: ps,
                swing: psw,
            }) = out.last_mut()
            && *pw == wr
            && *ph == hr
            && (*ps + *psw - start).rem_euclid(FULL_TURN) == 0.0
        {
            // Arcs taken as one swing at most one turn, as one arc does.
            *psw = (*psw + swing).clamp(-FULL_TURN, FULL_TURN);
            continue;
        }
        out.push(*c);
    }
    out
}

/// A whole turn in 60,000ths of a degree.
const FULL_TURN: f64 = 21_600_000.0;

/// A quarter turn in 60,000ths of a degree.
const QUARTER_TURN: f64 = 5_400_000.0;

/// `commands` with every line, quadratic and arc a cubic, a closing line before a close that
/// leaves the pen away from the start, and every cubic whose control points lie on its chord
/// a line again.
fn normalise(commands: &[Resolved]) -> Vec<Prepared> {
    let mut cubics = Vec::new();
    let mut pen: Pt = (0, 0);
    let mut start: Pt = (0, 0);
    let lerp = |a: Pt, b: Pt, t: f64| -> Pt {
        whole_pt(
            a.0 as f64 + (b.0 - a.0) as f64 * t,
            a.1 as f64 + (b.1 - a.1) as f64 * t,
        )
    };
    let line = |from: Pt, to: Pt| {
        Prepared::Cubic(lerp(from, to, 1.0 / 3.0), lerp(from, to, 2.0 / 3.0), to)
    };
    for c in commands {
        match *c {
            Resolved::Move(x, y) => {
                pen = whole_pt(x, y);
                start = pen;
                cubics.push(Prepared::Move(pen));
            }
            Resolved::Line(x, y) => {
                let to = whole_pt(x, y);
                cubics.push(line(pen, to));
                pen = to;
            }
            Resolved::Quad([qx, qy, ex, ey]) => {
                let (q, e) = (whole_pt(qx, qy), whole_pt(ex, ey));
                cubics.push(Prepared::Cubic(
                    lerp(pen, q, 2.0 / 3.0),
                    lerp(e, q, 2.0 / 3.0),
                    e,
                ));
                pen = e;
            }
            Resolved::Cubic([a, b, c2, d, e, f]) => {
                let end = whole_pt(e, f);
                cubics.push(Prepared::Cubic(whole_pt(a, b), whole_pt(c2, d), end));
                pen = end;
            }
            Resolved::Arc {
                wr,
                hr,
                start: st,
                swing,
            } => {
                let pieces = if swing.abs() <= QUARTER_TURN {
                    1
                } else {
                    (swing.abs() / QUARTER_TURN).ceil() as i64
                };
                // Each piece's start and sweep are whole 60,000ths of a degree, rounded half away
                // from zero: the sweep the arc's sweep in degrees over the pieces, the i-th start
                // i sweeps in degrees past the arc's start (measured in PowerPoint 16.114 on
                // `circularArrow` and `flowChartMagneticTape`, whose pieces end a unit apart
                // otherwise). The first piece starts at the arc's own start.
                let degrees = swing / 60_000.0;
                let sweep = (degrees / pieces as f64 * 60_000.0).round();
                for i in 0..pieces {
                    let a1 = if i == 0 {
                        st
                    } else {
                        ((i as f64 * degrees / pieces as f64 + st / 60_000.0) * 60_000.0).round()
                    };
                    let (c1, c2, end) = arc_cubic(pen, wr, hr, a1, sweep);
                    cubics.push(Prepared::Cubic(c1, c2, end));
                    pen = end;
                }
            }
            Resolved::Close => {
                if pen != start {
                    cubics.push(line(pen, start));
                }
                cubics.push(Prepared::Close);
                pen = start;
            }
        }
    }
    cubics
}

/// `commands` with every cubic whose control points lie on its chord ([`on_chord`]) a line.
fn straightened(commands: Vec<Prepared>) -> Vec<Prepared> {
    let mut out = Vec::with_capacity(commands.len());
    let mut pen: Pt = (0, 0);
    for c in commands {
        match c {
            Prepared::Move(p) => {
                pen = p;
                out.push(c);
            }
            Prepared::Cubic(c1, c2, end) => {
                if on_chord(pen, c1, end) && on_chord(pen, c2, end) {
                    out.push(Prepared::Line(end));
                } else {
                    out.push(c);
                }
                pen = end;
            }
            Prepared::Line(end) => {
                out.push(c);
                pen = end;
            }
            // A close ends a subpath with no point of its own: the segment after it is judged
            // from the origin (`sk-cust` 2, measured in PowerPoint 16.114).
            Prepared::Close => {
                out.push(c);
                pen = (0, 0);
            }
        }
    }
    out
}

/// Whether `p` lies on the chord from `s` to `e`: two of the three points are one, or the
/// slopes from `s` to each differ by at most 0.01 in magnitude (a vertical run counting as
/// slope 1).
fn on_chord(s: Pt, p: Pt, e: Pt) -> bool {
    if s == p || p == e || s == e {
        return true;
    }
    let slope = |a: Pt, b: Pt| {
        let dx = (b.0 - a.0) as f64;
        if dx == 0.0 {
            1.0
        } else {
            (b.1 - a.1) as f64 / dx
        }
    };
    (slope(s, p).abs() - slope(s, e).abs()).abs() <= 0.01
}

/// The cubic of the elliptical arc from `pen` with radii `wr`, `hr` from the angle `a1` through
/// `sweep` (60,000ths of a degree): its control points and its end.
fn arc_cubic(pen: Pt, wr: f64, hr: f64, a1: f64, sweep: f64) -> (Pt, Pt, Pt) {
    let radians = |a: f64| a / 60_000.0 * PI / 180.0;
    let param = |a: f64| {
        let mut t = libm::atan2(wr * libm::sin(a), hr * libm::cos(a));
        if t < -1e-9 {
            t += 2.0 * PI;
        }
        t + 2.0 * PI * (a / (2.0 * PI)).floor()
    };
    let (t1, t2) = (param(radians(a1)), param(radians(a1) + radians(sweep)));
    let k = 4.0 / 3.0 * libm::tan((t2 - t1) / 4.0);
    let (p0x, p0y) = (pen.0 as f64, pen.1 as f64);
    let (s1, c1) = (libm::sin(t1), libm::cos(t1));
    let (s2, c2) = (libm::sin(t2), libm::cos(t2));
    let control1 = whole_pt(p0x + k * (-wr * s1), p0y + k * (hr * c1));
    let (cx, cy) = (p0x - wr * c1, p0y - hr * s1);
    let (ex, ey) = (cx + wr * c2, cy + hr * s2);
    let control2 = whole_pt(ex + k * (wr * s2), ey + k * (-hr * c2));
    (control1, control2, whole_pt(ex, ey))
}

/// One path sketched, `budget` the commands the sketch may still hold.
fn sketch_path(
    path: &PreparedPath,
    style: &Style,
    twister: &mut Twister,
    budget: &mut usize,
) -> Result<SketchedPath, SketchRefusal> {
    let mut commands = Vec::new();
    let mut pen: Pt = (0, 0);
    let mut start: Pt = (0, 0);
    for c in &path.commands {
        match *c {
            Prepared::Move(p) => {
                pen = p;
                start = p;
                commands.push(SketchCommand::Move(p));
            }
            Prepared::Line(end) => {
                sketch_line(pen, end, style, twister, &mut commands, *budget)?;
                pen = end;
            }
            Prepared::Cubic(c1, c2, end) => {
                commands.push(sketch_cubic(c1, c2, end, style, twister));
                pen = end;
            }
            Prepared::Close => {
                commands.push(SketchCommand::Close);
                pen = start;
            }
        }
        if commands.len() > *budget {
            return Err(SketchRefusal::SketchedCommands);
        }
    }
    *budget -= commands.len();
    Ok(SketchedPath {
        width: path.width,
        height: path.height,
        fill: path.fill,
        stroke: path.stroke,
        commands,
    })
}

/// The shortest line cut into pieces; a shorter one is kept.
const SHORTEST_CUT: f64 = 10.0;

fn length(a: Pt, b: Pt) -> f64 {
    libm::hypot((a.0 - b.0) as f64, (a.1 - b.1) as f64)
}

/// The line from `from` to `to` as sketched pieces.
fn sketch_line(
    from: Pt,
    to: Pt,
    style: &Style,
    twister: &mut Twister,
    out: &mut Vec<SketchCommand>,
    budget: usize,
) -> Result<(), SketchRefusal> {
    let total = length(from, to);
    if total < SHORTEST_CUT {
        out.push(SketchCommand::Line(to));
        return Ok(());
    }
    let pieces = match style.piece {
        Some(piece) => ((total / piece).trunc() + 1.0).min(MOST_PIECES),
        None => 1.0,
    };
    let step = 1.0 / pieces;
    let limit = 1.0 - 0.85 * step;
    let mut t = 0.0;
    let mut cur = from;
    let mut previous: Option<(f64, f64)> = None;
    // A piece's jitter averages -0.005 of the line, so on a line of more than 200 pieces (over
    // 120,000,000 units, far past any slide) the cut can drift back and never reach the end:
    // such a line ends at its end after twice as many pieces as it is cut into.
    let mut left = 2.0 * pieces;
    while t < 1.0 {
        left -= 1.0;
        let jitter = if style.piece.is_some() {
            (twister.within(6.0) - 3.0) / 100.0
        } else {
            0.0
        };
        t += step + jitter;
        if t > limit || left <= 0.0 {
            t = 1.0;
        }
        let next = whole_pt(
            from.0 as f64 * (1.0 - t) + to.0 as f64 * t,
            from.1 as f64 * (1.0 - t) + to.1 as f64 * t,
        );
        let piece = length(cur, next);
        let offset = |twister: &mut Twister, along: Span, across: Span| {
            let (lo, hi) = (along.lo * piece, along.hi * piece);
            let a = lo + twister.within(hi - lo + 1.0);
            let (lo, hi) = style.across(across, piece);
            let c = lo + twister.within(hi - lo);
            (a, c)
        };
        let first = match previous {
            Some((a, c)) if style.mirrors => (-a, -c),
            _ => offset(twister, style.along1, style.across1),
        };
        let second = offset(twister, style.along2, style.across2);
        previous = Some(second);
        let (ux, uy) = if piece > 0.0 {
            (
                (next.0 - cur.0) as f64 / piece,
                (next.1 - cur.1) as f64 / piece,
            )
        } else {
            (0.0, 0.0)
        };
        let (nx, ny) = (-uy, ux);
        let control1 = whole_pt(
            cur.0 as f64 + first.0 * ux + first.1 * nx,
            cur.1 as f64 + first.0 * uy + first.1 * ny,
        );
        let control2 = whole_pt(
            next.0 as f64 + second.0 * ux + second.1 * nx,
            next.1 as f64 + second.0 * uy + second.1 * ny,
        );
        out.push(SketchCommand::Cubic(control1, control2, next));
        if out.len() > budget {
            return Err(SketchRefusal::SketchedCommands);
        }
        cur = next;
    }
    Ok(())
}

/// A cubic with each control point moved by a random distance in a random direction.
fn sketch_cubic(
    control1: Pt,
    control2: Pt,
    end: Pt,
    style: &Style,
    twister: &mut Twister,
) -> SketchCommand {
    let (least, reach) = style.cubic;
    let span = length(control1, control2).min(length(control2, end)) * reach + 1.0;
    let lo = least * span;
    let mut moved = |p: Pt| {
        let r = lo + twister.within(span - lo);
        let turn = twister.within(2.0 * PI);
        whole_pt(
            p.0 as f64 + r * libm::cos(turn),
            p.1 as f64 + r * libm::sin(turn),
        )
    };
    let c1 = moved(control1);
    let c2 = moved(control2);
    SketchCommand::Cubic(c1, c2, end)
}

#[cfg(test)]
mod tests {
    use super::{PICKED_SEED, Twister};

    /// The twister is the standard MT19937, whose first number from seed 5489 is 3,499,211,612;
    /// PowerPoint's style gallery draws 20 numbers from seed 12 for its scribble entry, and the
    /// 21st is the seed a pick writes.
    #[test]
    fn the_twister_gives_the_seeds_powerpoint_writes() {
        assert_eq!(Twister::new(5489).next_u32(), 3_499_211_612);
        let mut gallery = Twister::new(12);
        for _ in 0..20 {
            gallery.next_u32();
        }
        assert_eq!(gallery.next_u32(), PICKED_SEED);
    }
}
