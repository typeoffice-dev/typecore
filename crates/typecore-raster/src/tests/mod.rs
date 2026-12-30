//! The backend's pixels per item kind, read back from the target.

mod curves;
mod filter;
mod group;
mod moved;
mod outline;
mod paint;
mod path;
mod picture;
mod retention;
mod solids;
mod target;
mod warp;

use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    DisplayList, Fill, FillRule, GradientStop, Item, Paint, Path, PathItem, Rect, Stops,
};

use super::*;

fn color(hex: &str, alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), alpha)
}

fn solid(hex: &str) -> Fill {
    Fill {
        paint: Paint::Solid(color(hex, 1.0)),
        rule: FillRule::NonZero,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    Path::rect(Rect::new(x, y, w, h)).expect("a rectangle")
}

fn filled(path: Path, hex: &str) -> Item {
    Item::Path(PathItem::filled(path, solid(hex)))
}

/// A 40 by 20 px list of `items`.
fn list(items: Vec<Item>) -> DisplayList {
    let mut list = DisplayList::new(40.0, 20.0).expect("a list");
    list.items = items;
    list
}

/// `list` drawn at scale 1 with no faces.
fn drawn(list: &DisplayList) -> Raster {
    render(list, &[], 1.0).expect("drawn")
}

/// The premultiplied pixel at `x`, `y`.
fn px(raster: &Raster, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * raster.width() + x) * 4) as usize;
    let p = raster.premultiplied();
    [p[i], p[i + 1], p[i + 2], p[i + 3]]
}

fn stops(pairs: &[(f64, &str)]) -> Stops {
    Stops::new(
        pairs
            .iter()
            .map(|&(offset, hex)| GradientStop {
                offset,
                color: color(hex, 1.0),
            })
            .collect(),
    )
    .expect("stops")
}

/// True when every channel of `a` is within `by` levels of `b`.
fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= by)
}

fn faces() -> Vec<Arc<typecore_font::FontFace>> {
    let bytes = include_bytes!("../../../../testing/fixtures/fonts/DejaVuSans.ttf");
    vec![Arc::new(
        typecore_font::FontFace::from_bytes(bytes.to_vec(), 0).expect("DejaVu Sans parses"),
    )]
}
