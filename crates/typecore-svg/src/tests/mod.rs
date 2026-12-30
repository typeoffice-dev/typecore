//! The writer's output per item kind, read back with an XML parser.

mod document;
mod filter;
mod glyphs;
mod group;
mod paint;
mod warp;

use std::num::NonZeroU32;
use std::sync::Arc;

use roxmltree::{Document, Node};
use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Alpha, BlendMode, Clip, ColorMatrix, Compose, CompositeOp, Coverage, Dash, DisplayList,
    DrawError, EdgeMode, FaceRef, Fill, FillRule, Filter, FilterSpace, Glyph, GlyphRun,
    GradientStop, Group, ImageData, ImageFormat, Input, Item, Jump, LineCap, LineJoin,
    LinearGradient, Link, Mask, MaskKind, MorphologyOp, NodeKey, Opacity, Paint, Path, PathEl,
    PathItem, Pattern, Picture, Point, Primitive, RadialGradient, Rect, Run, Spread, Stops, Stroke,
    Transfer,
};

use super::*;

/// The fragments the tests' moves inside the document are written as: a
/// presentation's slide jumps, as TypeSlides names them.
struct Names;

impl JumpFragments for Names {
    fn fragment(&self, jump: &Jump) -> Option<String> {
        Some(match jump {
            Jump::Part(n) => format!("slide-{n}"),
            Jump::Next => "next-slide".to_owned(),
            Jump::Previous => "previous-slide".to_owned(),
            Jump::First => "first-slide".to_owned(),
            Jump::Last => "last-slide".to_owned(),
            Jump::End => "end-show".to_owned(),
            Jump::LastViewed => "last-viewed-slide".to_owned(),
            Jump::Product {
                id, back: false, ..
            } => format!("custom-show-{id}"),
            Jump::Product { id, back: true, .. } => format!("custom-show-{id}-return"),
        })
    }
}

fn color(hex: &str, alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), alpha)
}

fn solid(hex: &str) -> Fill {
    Fill {
        paint: Paint::Solid(color(hex, 1.0)),
        rule: FillRule::NonZero,
    }
}

fn square(x: f64, y: f64, side: f64) -> Path {
    Path::rect(Rect::new(x, y, side, side)).expect("a square")
}

fn list(items: Vec<Item>) -> DisplayList {
    let mut list = DisplayList::new(100.0, 50.0).expect("a list");
    list.items = items;
    list
}

/// The document `items` give, which must parse.
fn written(items: Vec<Item>) -> String {
    let svg = write_svg(&list(items), &[], &Names).expect("written");
    Document::parse(&svg).expect("well-formed XML");
    svg
}

fn elements<'a>(doc: &'a Document<'a>, name: &str) -> Vec<Node<'a, 'a>> {
    doc.descendants()
        .filter(|n| n.tag_name().name() == name)
        .collect()
}

fn only<'a>(doc: &'a Document<'a>, name: &str) -> Node<'a, 'a> {
    let found = elements(doc, name);
    assert_eq!(found.len(), 1, "one <{name}>");
    found[0]
}

fn stops(pairs: &[(f64, &str, f64)]) -> Stops {
    Stops::new(
        pairs
            .iter()
            .map(|&(offset, hex, alpha)| GradientStop {
                offset,
                color: color(hex, alpha),
            })
            .collect(),
    )
    .expect("stops")
}
