//! Shape geometry: preset shapes, text warps and custom geometry evaluated at a size,
//! from ECMA-376 Part 1's own definitions (`presetShapeDefinitions.xml` and
//! `presetTextWarpDefinitions.xml`, generated into `presets` and `warps` by
//! `scripts/gen-geometry.py`).
//!
//! A [`Definition`] is one geometry's adjust values, guides, text rectangle, connection
//! sites and paths; evaluating it at a width and height with a shape's adjust values
//! answers the paths a renderer draws, the rectangle text is laid out in, and the sites
//! a connector attaches to. Guides are evaluated in the units the size is given in,
//! EMU for a shape.

mod adjust_lists;
mod amount;
mod area;
mod connector;
mod eval;
mod formula;
mod freeform;
mod handles;
mod merge;
mod outline;
mod point_edits;
mod points;
mod sketch;
mod written;
#[rustfmt::skip]
mod presets;
#[rustfmt::skip]
mod warps;

use std::collections::BTreeMap;

use typecore_ooxml::Value;

use crate::schema::a;

pub use adjust_lists::{RefusedAdjusts, StatedPreset, refused_adjust_lists, stated_presets};
pub use amount::{of_text, stated_parts};
pub use area::{combined, covered};
pub use connector::{
    ConnectorArea, ConnectorFrame, ConnectorRoute, GluedEnd, connector_leaving, connector_route,
    connector_span, nearest_sites, routed_family,
};
pub use eval::{ConnectionSite, GeometryPath, PathCommand, TextRect};
pub use formula::ArcSegment;
pub use freeform::{
    SCRIBBLE_CORNER, SCRIBBLE_SPACING, SCRIBBLE_STRAIGHT, SCRIBBLE_TOLERANCE, ScribbleRule, Stroke,
    curve, freeform, polygon, scribble,
};
pub use handles::{AdjustHandle, HandleRange};
pub use merge::{MergeError, MergeOp, Merged, merge};
pub use points::{
    Contour, EditError, EditPart, EditPath, HandleSide, NodeKind, NodeRef, NodeView, Segment,
    SegmentKind, SegmentRef,
};
pub use sketch::{
    GREATEST_SKETCHED_SIZE, MOST_PIECES, MOST_SKETCHED_COMMANDS, MOST_STORED_COMMANDS, PICKED_SEED,
    Pt, SKETCH_EXTENSION, ShapeSketch, SketchCommand, SketchInput, SketchRefusal, SketchStyle,
    Sketched, SketchedPath, sketch, sketch_stores_nothing, sketched_geometry,
    sketched_own_geometry, states_fill, store_geometry,
};
pub use written::{AuthoredPath, site_guide};

/// `@fill` of a path: how it is filled, if at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathFill {
    Norm,
    None,
    Lighten,
    LightenLess,
    Darken,
    DarkenLess,
}

/// A path command as the generated tables write it.
#[derive(Debug)]
pub(crate) enum StaticCmd {
    Move(&'static str, &'static str),
    Line(&'static str, &'static str),
    Arc(&'static str, &'static str, &'static str, &'static str),
    Quad(&'static [&'static str]),
    Cubic(&'static [&'static str]),
    Close,
}

#[derive(Debug)]
pub(crate) struct StaticPath {
    w: f64,
    h: f64,
    fill: PathFill,
    stroke: bool,
    extrusion_ok: bool,
    cmds: &'static [StaticCmd],
}

/// An adjust handle as the generated tables write it: `a` is an `ahXY`'s x axis or an
/// `ahPolar`'s radius, `b` its y axis or angle, each `[guide, min, max]` with an empty
/// string for an attribute not written.
#[derive(Debug)]
pub(crate) struct StaticHandle {
    polar: bool,
    a: [&'static str; 3],
    b: [&'static str; 3],
    pos: [&'static str; 2],
}

#[derive(Debug)]
pub(crate) struct StaticDef {
    name: &'static str,
    av: &'static [(&'static str, &'static str)],
    gd: &'static [(&'static str, &'static str)],
    ah: &'static [StaticHandle],
    rect: Option<[&'static str; 4]>,
    cxn: &'static [(&'static str, &'static str, &'static str)],
    paths: &'static [StaticPath],
}

/// A path command, its operands guide names or numbers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cmd {
    Move(String, String),
    Line(String, String),
    Arc(String, String, String, String),
    /// Control and end points, flattened: `x1 y1 x2 y2`.
    Quad(Vec<String>),
    /// Two control points and the end point, flattened.
    Cubic(Vec<String>),
    Close,
}

/// One axis of an adjust handle: the adjust value it drives and the tokens of its least
/// and greatest value, each `None` when not written.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct AxisDef {
    guide: Option<String>,
    min: Option<String>,
    max: Option<String>,
}

/// An adjust handle (`a:ahXY` or `a:ahPolar`): its two axes and its position's tokens.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HandleDef {
    polar: bool,
    /// The x axis of an `ahXY`, the radius of an `ahPolar`.
    a: AxisDef,
    /// The y axis of an `ahXY`, the angle of an `ahPolar`.
    b: AxisDef,
    pos: (String, String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PathDef {
    /// `@w` and `@h`: the size the path's coordinates are written against, `0` when
    /// they are in the shape's own units.
    w: f64,
    h: f64,
    fill: PathFill,
    stroke: bool,
    extrusion_ok: bool,
    cmds: Vec<Cmd>,
}

/// One geometry: a preset's or a text warp's definition, or a shape's custom geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    /// The preset's name; empty for custom geometry.
    pub name: String,
    av: Vec<(String, String)>,
    gd: Vec<(String, String)>,
    ah: Vec<HandleDef>,
    rect: Option<[String; 4]>,
    cxn: Vec<(String, String, String)>,
    paths: Vec<PathDef>,
}

impl Definition {
    /// How many commands the definition's paths hold, every path together.
    #[must_use]
    pub fn command_count(&self) -> usize {
        self.paths.iter().map(|p| p.cmds.len()).sum()
    }

    /// True when PowerPoint draws neither the fill nor the line of a shape of this custom
    /// geometry; a preset's own paths are the standard's and always draw.
    ///
    /// PowerPoint 16.114 for Mac drew nothing for a geometry with a path command that has no
    /// open subpath: a command after a close that is not a move (a second close, a line, a
    /// curve or an arc), or a first command that is not a move. The geometry's other paths
    /// went with it. It drew nothing for a geometry with no path, or only paths without a
    /// command, as well, and drew a valid path beside an empty one
    /// (`testing/powerpoint-probes/path-validity`). The shape's words are drawn as usual.
    pub fn draws_nothing(&self) -> bool {
        if !self.name.is_empty() {
            return false;
        }
        let mut any_command = false;
        for path in &self.paths {
            let mut open = false;
            for cmd in &path.cmds {
                any_command = true;
                match cmd {
                    Cmd::Move(..) => open = true,
                    Cmd::Close if open => open = false,
                    Cmd::Line(..) | Cmd::Arc(..) | Cmd::Quad(_) | Cmd::Cubic(_) if open => {}
                    _ => return true,
                }
            }
        }
        !any_command
    }

    /// Whether a 3-D scene may raise any path of the geometry (`a:path@extrusionOk`).
    #[must_use]
    pub fn extrudes(&self) -> bool {
        self.paths.iter().any(|path| path.extrusion_ok)
    }

    /// The adjust values the geometry takes (`a:avLst`), each with its default formula, in
    /// the order the standard lists them.
    pub fn adjusts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.av.iter().map(|(n, f)| (n.as_str(), f.as_str()))
    }

    /// Whether PowerPoint opens a shape of this geometry whose `a:avLst` states the adjust
    /// values `stated`, by name, in the order written. It opens one stating none, or every
    /// adjust value the geometry takes in the order the standard lists them, whatever their
    /// values; it asks to repair one stating some of them, one more, a name the geometry
    /// does not take, or all of them in another order (PowerPoint 16.113.4,
    /// `testing/powerpoint-probes/adjust-values`).
    pub fn opens_with_adjusts(&self, stated: &[&str]) -> bool {
        opens_with(&self.av, stated)
    }
}

/// [`Definition::opens_with_adjusts`] for a geometry that takes the adjust values `takes`,
/// each a name and its default formula.
fn opens_with<S: AsRef<str>>(takes: &[(S, S)], stated: &[&str]) -> bool {
    stated.is_empty()
        || stated
            .iter()
            .copied()
            .eq(takes.iter().map(|(name, _)| name.as_ref()))
}

/// The adjust values the preset shape `name` takes, each with its default formula, in the
/// order the standard lists them; `None` where the standard defines no such preset.
pub fn preset_adjusts(name: &str) -> Option<&'static [(&'static str, &'static str)]> {
    find(presets::SHAPES, name).map(|def| def.av)
}

fn find(table: &'static [StaticDef], name: &str) -> Option<&'static StaticDef> {
    table
        .binary_search_by(|def| def.name.cmp(name))
        .ok()
        .and_then(|i| table.get(i))
}

impl From<&'static StaticDef> for Definition {
    fn from(def: &'static StaticDef) -> Self {
        let s = |v: &str| v.to_owned();
        let pairs = |list: &[(&str, &str)]| list.iter().map(|(a, b)| (s(a), s(b))).collect();
        let points = |p: &[&str]| p.iter().map(|v| s(v)).collect();
        let stated = |v: &str| (!v.is_empty()).then(|| s(v));
        let axis = |[guide, min, max]: [&str; 3]| AxisDef {
            guide: stated(guide),
            min: stated(min),
            max: stated(max),
        };
        Definition {
            name: s(def.name),
            av: pairs(def.av),
            gd: pairs(def.gd),
            ah: def
                .ah
                .iter()
                .map(|h| HandleDef {
                    polar: h.polar,
                    a: axis(h.a),
                    b: axis(h.b),
                    pos: (s(h.pos[0]), s(h.pos[1])),
                })
                .collect(),
            rect: def.rect.map(|r| r.map(s)),
            cxn: def.cxn.iter().map(|(x, y, a)| (s(x), s(y), s(a))).collect(),
            paths: def
                .paths
                .iter()
                .map(|p| PathDef {
                    w: p.w,
                    h: p.h,
                    fill: p.fill,
                    stroke: p.stroke,
                    extrusion_ok: p.extrusion_ok,
                    cmds: p
                        .cmds
                        .iter()
                        .map(|c| match c {
                            StaticCmd::Move(x, y) => Cmd::Move(s(x), s(y)),
                            StaticCmd::Line(x, y) => Cmd::Line(s(x), s(y)),
                            StaticCmd::Arc(w, h, st, sw) => Cmd::Arc(s(w), s(h), s(st), s(sw)),
                            StaticCmd::Quad(p) => Cmd::Quad(points(p)),
                            StaticCmd::Cubic(p) => Cmd::Cubic(points(p)),
                            StaticCmd::Close => Cmd::Close,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// Every preset shape name the standard defines, in byte order.
pub fn preset_names() -> impl Iterator<Item = &'static str> {
    presets::SHAPES.iter().map(|def| def.name)
}

/// Every text warp name the standard defines, in byte order.
pub fn warp_names() -> impl Iterator<Item = &'static str> {
    warps::WARPS.iter().map(|def| def.name)
}

/// The preset shape `name` (`ST_ShapeType`).
pub fn preset(name: &str) -> Option<Definition> {
    find(presets::SHAPES, name).map(Definition::from)
}

/// The text warp `name` (`ST_TextShapeType`).
pub fn warp(name: &str) -> Option<Definition> {
    find(warps::WARPS, name).map(Definition::from)
}

/// A token of a custom geometry: a guide name or a number, as written.
fn token<V: Value>(v: &Option<V>) -> String {
    v.as_ref().map_or_else(|| "0".to_owned(), Value::format)
}

/// A handle's bound as written; `None` when the attribute is absent.
fn written<V: Value>(v: &Option<V>) -> Option<String> {
    v.as_ref().map(Value::format)
}

fn guide_list(list: Option<&a::GeomGuideList>) -> Vec<(String, String)> {
    list.map(|l| {
        l.gd.iter()
            .map(|g| {
                (
                    g.name.clone().unwrap_or_default(),
                    g.fmla.clone().unwrap_or_default(),
                )
            })
            .collect()
    })
    .unwrap_or_default()
}

fn point(pt: Option<&a::AdjPoint2D>) -> (String, String) {
    pt.map_or_else(
        || ("0".to_owned(), "0".to_owned()),
        |p| (token(&p.x), token(&p.y)),
    )
}

/// The edges `a:rect` states, a guide name or a number each.
fn text_edges(rect: &a::GeomRect) -> [String; 4] {
    [
        token(&rect.l),
        token(&rect.t),
        token(&rect.r),
        token(&rect.b),
    ]
}

/// A shape's custom geometry (`a:custGeom`).
pub fn custom(geometry: &a::CustomGeometry2D) -> Definition {
    let fill = |f: &Option<a::PathFillMode>| match f {
        None | Some(a::PathFillMode::Norm) | Some(a::PathFillMode::Unknown(_)) => PathFill::Norm,
        Some(a::PathFillMode::None) => PathFill::None,
        Some(a::PathFillMode::Lighten) => PathFill::Lighten,
        Some(a::PathFillMode::LightenLess) => PathFill::LightenLess,
        Some(a::PathFillMode::Darken) => PathFill::Darken,
        Some(a::PathFillMode::DarkenLess) => PathFill::DarkenLess,
    };
    // The points `most` a curve has, flattened; one stating another number draws to its last.
    let flat = |pts: &[a::AdjPoint2D], most: usize| {
        let from = if pts.len() == most {
            0
        } else {
            pts.len().saturating_sub(1)
        };
        pts[from..]
            .iter()
            .flat_map(|p| {
                let (x, y) = point(Some(p));
                [x, y]
            })
            .collect()
    };
    let axis = |guide: &Option<String>, min: Option<String>, max: Option<String>| AxisDef {
        guide: guide.clone(),
        min,
        max,
    };
    let ah = geometry.ah_lst.as_deref().map_or_else(Vec::new, |l| {
        l.choice
            .iter()
            .map(|h| match h {
                a::AdjustHandleListChoiceChoice::AhXY(h) => HandleDef {
                    polar: false,
                    a: axis(&h.gd_ref_x, written(&h.min_x), written(&h.max_x)),
                    b: axis(&h.gd_ref_y, written(&h.min_y), written(&h.max_y)),
                    pos: point(h.pos.as_deref()),
                },
                a::AdjustHandleListChoiceChoice::AhPolar(h) => HandleDef {
                    polar: true,
                    a: axis(&h.gd_ref_r, written(&h.min_r), written(&h.max_r)),
                    b: axis(&h.gd_ref_ang, h.min_ang.clone(), h.max_ang.clone()),
                    pos: point(h.pos.as_deref()),
                },
            })
            .collect()
    });
    Definition {
        name: String::new(),
        av: guide_list(geometry.av_lst.as_deref()),
        gd: guide_list(geometry.gd_lst.as_deref()),
        ah,
        rect: geometry.rect.as_deref().map(text_edges),
        cxn: geometry.cxn_lst.as_deref().map_or_else(Vec::new, |l| {
            l.cxn
                .iter()
                .map(|c| {
                    let (x, y) = point(c.pos.as_deref());
                    (x, y, c.ang.clone().unwrap_or_else(|| "0".to_owned()))
                })
                .collect()
        }),
        paths: geometry.path_lst.as_deref().map_or_else(Vec::new, |l| {
            l.path
                .iter()
                .map(|p| PathDef {
                    w: p.w.map_or(0.0, |w| w.0 as f64),
                    h: p.h.map_or(0.0, |h| h.0 as f64),
                    fill: fill(&p.fill),
                    stroke: p.stroke.unwrap_or(true),
                    extrusion_ok: p.extrusion_ok.unwrap_or(true),
                    cmds: p
                        .choice
                        .iter()
                        .map(|c| match c {
                            a::Path2DChoiceChoice::MoveTo(m) => {
                                let (x, y) = point(m.pt.as_deref());
                                Cmd::Move(x, y)
                            }
                            a::Path2DChoiceChoice::LnTo(m) => {
                                let (x, y) = point(m.pt.as_deref());
                                Cmd::Line(x, y)
                            }
                            a::Path2DChoiceChoice::ArcTo(m) => Cmd::Arc(
                                token(&m.w_r),
                                token(&m.h_r),
                                m.st_ang.clone().unwrap_or_else(|| "0".to_owned()),
                                m.sw_ang.clone().unwrap_or_else(|| "0".to_owned()),
                            ),
                            a::Path2DChoiceChoice::QuadBezTo(m) => Cmd::Quad(flat(&m.pt, 2)),
                            a::Path2DChoiceChoice::CubicBezTo(m) => Cmd::Cubic(flat(&m.pt, 3)),
                            a::Path2DChoiceChoice::Close(_) => Cmd::Close,
                        })
                        .collect(),
                })
                .collect()
        }),
    }
}

/// A shape's geometry and the adjust values its `a:avLst` states, from its shape
/// properties: its preset (`a:prstGeom`) or its custom geometry (`a:custGeom`).
/// `None` for properties stating neither, or a preset the standard does not define.
pub fn of_shape(sp_pr: &a::ShapeProperties) -> Option<(Definition, BTreeMap<String, f64>)> {
    of_choice(sp_pr.choice.as_ref()?)
}

/// The geometry a shape-properties geometry choice states, with its adjust values.
pub fn of_choice(
    choice: &a::ShapePropertiesChoiceChoice,
) -> Option<(Definition, BTreeMap<String, f64>)> {
    match choice {
        a::ShapePropertiesChoiceChoice::PrstGeom(g) => {
            let name = g.prst.as_ref().map(Value::format)?;
            let def = preset(&name)?;
            Some((def, adjust_values(g.av_lst.as_deref())))
        }
        a::ShapePropertiesChoiceChoice::CustGeom(g) => Some((custom(g), BTreeMap::new())),
    }
}

/// `a:avLst` as numbers: each `val N` guide by name. A guide written as another formula
/// is evaluated with no size.
pub fn adjust_values(av_lst: Option<&a::GeomGuideList>) -> BTreeMap<String, f64> {
    let vars = formula::builtin_variables(0.0, 0.0);
    guide_list(av_lst)
        .into_iter()
        .map(|(name, fmla)| {
            let v = formula::evaluate_formula(&fmla, &vars);
            (name, v)
        })
        .collect()
}
