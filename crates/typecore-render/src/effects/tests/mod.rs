//! Effects drawn over a 300 by 200 px box, read back from the filters and
//! copies they make (SlideGlance 1's `effects.rs` tests, as items).

mod dag;
mod list;
mod parts;
mod words;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    BlendMode, CompositeOp, DisplayList, Fill, FillRule, Group, Input, Item, MorphologyOp, Paint,
    Path, PathItem, Point, Primitive, Rect, Transfer,
};

use super::spec::{
    Blend, Container, DagEffect, EffectList, FillOverlay, OuterShadow, PresetShadow, Reflection,
    TransformEffect,
};
use super::*;
use crate::fill::tests::gradient_of;
use crate::spec::FillSpec;

fn rgb(hex: &str) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), 1.0)
}

fn frame(w: f64, h: f64, rotation: f64) -> Frame {
    Frame {
        w,
        h,
        rotation,
        ..Frame::default()
    }
}

fn body() -> Vec<Item> {
    vec![Item::Path(PathItem::filled(
        Path::rect(Rect::new(0.0, 0.0, 300.0, 200.0)).expect("a box"),
        Fill {
            paint: Paint::Solid(rgb("4472C4")),
            rule: FillRule::NonZero,
        },
    ))]
}

/// What `spec` draws over the box: its items and its notes.
fn drawn_on(spec: &EffectsSpec, f: &Frame) -> (Vec<Item>, Notes) {
    let mut list = DisplayList::new(960.0, 540.0).expect("a list");
    let mut notes = Notes::new();
    let items = apply(spec, body(), f, None, &mut list, &mut notes).expect("drawn");
    (items, notes)
}

fn drawn(spec: &EffectsSpec) -> (Vec<Item>, Notes) {
    drawn_on(spec, &frame(300.0, 200.0, 0.0))
}

/// The primitives of the filter over the body (the last item).
fn body_primitives(items: &[Item]) -> Vec<Primitive> {
    match items.last() {
        Some(Item::Group(g)) => g
            .filter
            .as_ref()
            .map(|f| f.primitives().to_vec())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The copies drawn before the body.
fn copies(items: &[Item]) -> Vec<&Group> {
    items[..items.len() - 1]
        .iter()
        .filter_map(|i| match i {
            Item::Group(g) => Some(g),
            _ => None,
        })
        .collect()
}

fn list(effects: EffectList) -> EffectsSpec {
    EffectsSpec::List(Box::new(effects))
}

fn preset(preset: u8) -> EffectList {
    EffectList {
        preset_shadow: Some(PresetShadow {
            preset,
            distance: 20.0,
            direction: 0.0,
            color: rgb("FF0000"),
        }),
        ..EffectList::default()
    }
}

fn dag(tree: bool, effects: Vec<DagEffect>) -> EffectsSpec {
    EffectsSpec::Dag(Container {
        tree,
        name: None,
        effects,
    })
}

fn offsets(prims: &[Primitive]) -> Vec<(f64, f64)> {
    prims
        .iter()
        .filter_map(|p| match p {
            Primitive::Offset { dx, dy, .. } => Some((*dx, *dy)),
            _ => None,
        })
        .collect()
}

fn floods(prims: &[Primitive]) -> Vec<ResolvedColor> {
    prims
        .iter()
        .filter_map(|p| match p {
            Primitive::Flood { color } => Some(*color),
            _ => None,
        })
        .collect()
}

fn shadow(rotate_with_shape: bool, alignment: &str) -> OuterShadow {
    OuterShadow {
        blur: 0.0,
        distance: 30.0,
        direction: 0.0,
        color: rgb("FF0000"),
        scale: (1.0, 1.0),
        skew: (0.0, 0.0),
        alignment: alignment.to_owned(),
        rotate_with_shape,
    }
}
