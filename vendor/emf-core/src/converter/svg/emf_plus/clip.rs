//! Clipping regions of the EMF+ SVG player (MS-EMFPLUS 2.2.1.8 and the
//! clipping records of 2.3.1).
//!
//! A region is held in device space: GDI+ maps a clip through the world
//! transform current when the clip is set, and a later transform change
//! does not move it. Replace, intersect and union are written as
//! `<clipPath>` definitions (an intersection clips one clip path by the
//! other; a union lists both). Exclude, complement and XOR have no
//! clip-path form, so a region using them is written as a luminance
//! `<mask>` that paints the kept area white and the removed area black,
//! which draws the same pixels.
//!
//! Each clip record with a combine mode other than replace nests the
//! current region one level deeper. A region nested more than
//! [`MAX_DEPTH`] levels is written into the definitions at once and kept
//! as that written clip, so the region a metafile builds stays shallow
//! however many clip records it holds and walking it cannot exhaust the
//! stack.

use super::{
    geometry::{Matrix, Outline, num, path_outline},
    paint::push_definition,
};
use crate::{
    converter::svg::node::Node,
    imports::*,
    parser::emf_plus::{
        CombineMode, RegionNodeDataType,
        objects::{EmfPlusRegion, EmfPlusRegionNode},
    },
};

/// The extent written for an infinite region, in device pixels on each
/// side of the origin; far beyond any picture's frame.
const INFINITE: f64 = 1.0e7;

/// The nesting depth beyond which a region is written out and kept as a
/// written clip.
const MAX_DEPTH: usize = 32;

/// The boolean operation joining two regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    Intersect,
    Union,
    Xor,
    /// The left region minus the right one.
    Exclude,
    /// The right region minus the left one.
    Complement,
}

/// A region in device space.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Region {
    Infinite,
    Empty,
    Outline(Outline),
    Combine(Op, Box<Region>, Box<Region>),
    /// A region already written into the definitions.
    Written(Clip),
}

impl Region {
    /// `self` combined with `next` by a clip record's combine mode. A
    /// result nested deeper than [`MAX_DEPTH`] is written into `defs` and
    /// kept as the written clip.
    pub fn combine(
        self,
        mode: CombineMode,
        next: Region,
        defs: &mut Vec<Node>,
    ) -> Region {
        let op = match mode {
            CombineMode::CombineModeReplace => return next,
            CombineMode::CombineModeIntersect => Op::Intersect,
            CombineMode::CombineModeUnion => Op::Union,
            CombineMode::CombineModeXOR => Op::Xor,
            CombineMode::CombineModeExclude => Op::Exclude,
            CombineMode::CombineModeComplement => Op::Complement,
        };

        let combined = Region::Combine(op, Box::new(self), Box::new(next));
        if combined.depth() > MAX_DEPTH {
            return Region::Written(emit(&combined, defs));
        }

        combined
    }

    /// The bytes the region holds.
    pub fn weight(&self) -> usize {
        let held = match self {
            Region::Outline(outline) => {
                size_of_val(outline.segments.as_slice())
            }
            Region::Combine(_, a, b) => a.weight() + b.weight(),
            Region::Infinite | Region::Empty | Region::Written(_) => 0,
        };

        size_of::<Self>() + held
    }

    /// The nesting depth of the region: 1 for a leaf.
    fn depth(&self) -> usize {
        match self {
            Region::Combine(_, a, b) => 1 + a.depth().max(b.depth()),
            _ => 1,
        }
    }

    /// An EmfPlusRegion object mapped through `device`.
    pub fn from_object(region: &EmfPlusRegion, device: &Matrix) -> Region {
        Self::from_node(&region.region_node, device)
    }

    fn from_node(node: &EmfPlusRegionNode, device: &Matrix) -> Region {
        match node {
            EmfPlusRegionNode::Rect(r) => {
                Region::Outline(Outline::rect(r).transform(device))
            }
            EmfPlusRegionNode::Path(p) => {
                Region::Outline(path_outline(p).transform(device))
            }
            EmfPlusRegionNode::Empty => Region::Empty,
            EmfPlusRegionNode::Infinite => Region::Infinite,
            EmfPlusRegionNode::ChildNodes { combine, left, right } => {
                let op = match combine {
                    RegionNodeDataType::RegionNodeDataTypeAnd => Op::Intersect,
                    RegionNodeDataType::RegionNodeDataTypeOr => Op::Union,
                    RegionNodeDataType::RegionNodeDataTypeXor => Op::Xor,
                    RegionNodeDataType::RegionNodeDataTypeExclude => {
                        Op::Exclude
                    }
                    RegionNodeDataType::RegionNodeDataTypeComplement => {
                        Op::Complement
                    }
                    // The parser only builds child nodes for the five
                    // combine types; a leaf type here is malformed.
                    _ => {
                        info!(
                            ?combine,
                            "EMF+ region node type is not a combine operation"
                        );

                        return Region::Empty;
                    }
                };

                Region::Combine(
                    op,
                    Box::new(Self::from_node(left, device)),
                    Box::new(Self::from_node(right, device)),
                )
            }
        }
    }

    /// The region moved by `(dx, dy)` device pixels. A written clip is
    /// moved by a new definition that applies it under a translation.
    pub fn offset(&self, dx: f64, dy: f64, defs: &mut Vec<Node>) -> Region {
        match self {
            Region::Infinite | Region::Empty => self.clone(),
            Region::Outline(o) => {
                Region::Outline(o.transform(&Matrix::translate(dx, dy)))
            }
            Region::Combine(op, a, b) => Region::Combine(
                *op,
                Box::new(a.offset(dx, dy, defs)),
                Box::new(b.offset(dx, dy, defs)),
            ),
            Region::Written(clip) => Region::Written(moved(clip, dx, dy, defs)),
        }
    }
}

/// How a region applies to what is drawn inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Clip {
    /// Everything shows.
    All,
    /// Nothing shows.
    Nothing,
    /// The `<clipPath>` with this id.
    Path(String),
    /// The `<mask>` with this id.
    Mask(String),
}

impl Clip {
    /// `node` wrapped in a group limited to this clip, or `None` when
    /// nothing shows.
    pub fn wrap(&self, node: Node) -> Option<Node> {
        match self {
            Clip::All => Some(node),
            Clip::Nothing => None,
            Clip::Path(id) => Some(
                Node::new("g")
                    .set("clip-path", format!("url(#{id})"))
                    .add(node),
            ),
            Clip::Mask(id) => Some(
                Node::new("g").set("mask", format!("url(#{id})")).add(node),
            ),
        }
    }
}

/// The path data of the infinite region.
pub(super) fn infinite_data() -> String {
    let (lo, hi) = (num(-INFINITE), num(INFINITE));

    format!("M {lo} {lo} L {hi} {lo} L {hi} {hi} L {lo} {hi} Z")
}

/// The infinite region filled with `colour`, limited by `clip`.
fn painted(clip: &Clip, colour: &str) -> Option<Node> {
    clip.wrap(Node::new("path").set("d", infinite_data()).set("fill", colour))
}

/// `clip` moved by `(dx, dy)` device pixels: an element's clip path or
/// mask applies in the element's own user space, so one drawn under a
/// translation is moved by it.
fn moved(clip: &Clip, dx: f64, dy: f64, defs: &mut Vec<Node>) -> Clip {
    let translate = format!("translate({} {})", num(dx), num(dy));
    match clip {
        Clip::All | Clip::Nothing => clip.clone(),
        Clip::Path(id) => {
            let clip_path = Node::new("clipPath")
                .set("clipPathUnits", "userSpaceOnUse")
                .add(
                    Node::new("path")
                        .set("d", infinite_data())
                        .set("transform", translate)
                        .set("clip-path", format!("url(#{id})")),
                );

            Clip::Path(push_definition(defs, clip_path))
        }
        Clip::Mask(_) => {
            let layer = clip.wrap(
                Node::new("path")
                    .set("d", infinite_data())
                    .set("fill", "#FFFFFF"),
            );
            let layer = layer.map(|node| {
                Node::new("g").set("transform", translate).add(node)
            });

            mask(defs, [layer])
        }
    }
}

/// Writes `region` into the definitions and returns how it clips.
pub(super) fn emit(region: &Region, defs: &mut Vec<Node>) -> Clip {
    match region {
        Region::Written(clip) => clip.clone(),
        Region::Infinite => Clip::All,
        Region::Empty => Clip::Nothing,
        Region::Outline(o) => match o.to_data() {
            Some(d) => {
                let clip_path = Node::new("clipPath")
                    .set("clipPathUnits", "userSpaceOnUse")
                    .add(
                        Node::new("path")
                            .set("d", d)
                            .set("clip-rule", "evenodd"),
                    );

                Clip::Path(push_definition(defs, clip_path))
            }
            None => Clip::Nothing,
        },
        Region::Combine(op, a, b) => {
            let a = emit(a, defs);
            let b = emit(b, defs);
            combine(*op, &a, &b, defs)
        }
    }
}

fn combine(op: Op, a: &Clip, b: &Clip, defs: &mut Vec<Node>) -> Clip {
    match op {
        Op::Intersect => match (a, b) {
            (Clip::Nothing, _) | (_, Clip::Nothing) => Clip::Nothing,
            (Clip::All, other) | (other, Clip::All) => other.clone(),
            (Clip::Path(x), Clip::Path(y)) => {
                // A clip path clipped by another is their intersection.
                let clip_path = Node::new("clipPath")
                    .set("clipPathUnits", "userSpaceOnUse")
                    .set("clip-path", format!("url(#{x})"))
                    .add(
                        Node::new("path")
                            .set("d", infinite_data())
                            .set("clip-path", format!("url(#{y})")),
                    );

                Clip::Path(push_definition(defs, clip_path))
            }
            _ => mask(
                defs,
                [a.wrap(painted(b, "#FFFFFF").unwrap_or_else(empty_group))],
            ),
        },
        Op::Union => match (a, b) {
            (Clip::All, _) | (_, Clip::All) => Clip::All,
            (Clip::Nothing, other) | (other, Clip::Nothing) => other.clone(),
            (Clip::Path(x), Clip::Path(y)) => {
                let clip_path = Node::new("clipPath")
                    .set("clipPathUnits", "userSpaceOnUse")
                    .add(
                        Node::new("path")
                            .set("d", infinite_data())
                            .set("clip-path", format!("url(#{x})")),
                    )
                    .add(
                        Node::new("path")
                            .set("d", infinite_data())
                            .set("clip-path", format!("url(#{y})")),
                    );

                Clip::Path(push_definition(defs, clip_path))
            }
            _ => mask(defs, [painted(a, "#FFFFFF"), painted(b, "#FFFFFF")]),
        },
        Op::Exclude => subtract(a, b, defs),
        Op::Complement => subtract(b, a, defs),
        Op::Xor => match (a, b) {
            (Clip::Nothing, other) | (other, Clip::Nothing) => other.clone(),
            _ => {
                let both = combine(Op::Intersect, a, b, defs);
                mask(
                    defs,
                    [
                        painted(a, "#FFFFFF"),
                        painted(b, "#FFFFFF"),
                        painted(&both, "#000000"),
                    ],
                )
            }
        },
    }
}

/// `keep` minus `remove`.
fn subtract(keep: &Clip, remove: &Clip, defs: &mut Vec<Node>) -> Clip {
    match (keep, remove) {
        (Clip::Nothing, _) | (_, Clip::All) => Clip::Nothing,
        (_, Clip::Nothing) => keep.clone(),
        _ => mask(defs, [painted(keep, "#FFFFFF"), painted(remove, "#000000")]),
    }
}

fn empty_group() -> Node {
    Node::new("g")
}

/// A luminance mask over the infinite region drawing `layers` in order.
fn mask<const N: usize>(
    defs: &mut Vec<Node>,
    layers: [Option<Node>; N],
) -> Clip {
    let mut mask = Node::new("mask")
        .set("maskUnits", "userSpaceOnUse")
        .set("x", num(-INFINITE))
        .set("y", num(-INFINITE))
        .set("width", num(2.0 * INFINITE))
        .set("height", num(2.0 * INFINITE));
    for layer in layers.into_iter().flatten() {
        mask = mask.add(layer);
    }

    Clip::Mask(push_definition(defs, mask))
}
