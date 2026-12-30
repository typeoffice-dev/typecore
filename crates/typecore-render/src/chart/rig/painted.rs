//! What a chart paints against what PowerPoint 16.114 for Mac painted of it, as the readings of
//! `testing/powerpoint-probes/chart-styles` hold it: every fill, line, gradient, picture and shadow in the
//! order they are painted in, its colours, its place and the shape it fills.

use serde_json::Value;
use typecore_color::Rgb;

use self::shapes::{Painted, What, union};
use super::parts::{numbers, text, whole};
use super::{COLOR_MAP, Letters, Rig, settled};
use crate::chart::common::pt_px;
use crate::chart::frame::chart_items;
use crate::chart::snap;
use crate::test_support::{part, png};

mod shapes;

/// How far the edge of a shape may stand from PowerPoint's, whose page states most of them on a grid of
/// 0.24 pt, and that of a marker, whose middle and whose sides stand on it each by itself.
const EDGE_WITHIN: f64 = 0.3;
const MARKER_WITHIN: f64 = 0.51;

/// The longest side of a shape read as a marker, pt.
const MARKER: f64 = 40.0;

/// How far the ends of a gradient's run may stand from PowerPoint's along the run, and the sides of a picture
/// and of what shows it from PowerPoint's, pt.
const RUN_WITHIN: f64 = 0.5;
const PICTURE_WITHIN: f64 = 0.5;

/// How far a gradient may be turned from PowerPoint's, in radians.
const TURN_WITHIN: f64 = 0.01;

/// How far the ends of two runs may be apart, pt, that are one laid over several shapes.
const SAME_RUN_WITHIN: f64 = 1e-3;

/// How many levels a channel may be apart, those of a gradient's ends being the first and the last of the
/// samples its run is stated in.
const LEVELS: i16 = 2;
const END_LEVELS: i16 = 4;

/// How far two opacities and two widths of lines may be apart, the widths in pt.
const OPACITY_WITHIN: f64 = 0.03;
const WIDTH_WITHIN: f64 = 0.06;

/// The side of the picture of a slide that names no size of its own, px, which states no resolution.
const SIDE: u32 = 64;

/// Draws the chart of every slide of `readings` whose number `held` takes in again, under the theme of the
/// deck and its letters as wide as `advances` says, and fails where what it paints is not what PowerPoint
/// painted.
pub(crate) fn every_slide(readings: &str, advances: &str, held: impl Fn(usize) -> bool) {
    let deck: Value = serde_json::from_str(readings).expect("the readings");
    let texts = deck["texts"].as_array().expect("texts").iter();
    let texts: Vec<&str> = texts.map(text).collect();
    let slides = deck["slides"].as_array().expect("slides").iter();
    let letters = Letters::of(advances);
    let mut misses = Vec::new();
    let mut count = 0;
    for (i, slide) in slides.enumerate().filter(|(i, _)| held(i + 1)) {
        count += 1;
        let drawn = painted(&deck, slide, &texts, &letters);
        if let Some(miss) = missed(drawn, &slide["drawn"]) {
            let (kind, style, own) = (&slide["kind"], &slide["style"], &slide["own"]);
            misses.push(format!("slide {} {kind} {style} {own}\n  {miss}", i + 1));
        }
    }
    let missed = misses.len();
    assert!(count > 0, "no slide of the deck is held");
    let misses = misses.join("\n");
    assert!(misses.is_empty(), "{missed} of {count} slides\n{misses}");
}

/// What the chart of `slide` of `deck` paints, whose part names `texts` and whose text is set in `letters`.
fn painted(deck: &Value, slide: &Value, texts: &[&str], letters: &Letters) -> Vec<Painted> {
    let rig = rig(deck, slide);
    let space = Rig::chart_space(&whole(text(&slide["part"]), texts));
    let mut data = rig.read(&space);
    settled(&mut data);
    // PowerPoint ran in Korean, in which it names a trendline.
    data.language = Some("ko-KR".to_owned());
    let [x, y, w, h] = numbers(&slide["frame"]).map(pt_px);
    let _origin = snap::enter(x, y);
    rig.with_letters(&data, letters, |chart| {
        Painted::all(&chart_items(chart, w, h).expect("a chart"))
    })
}

/// The rig a slide of `deck` is drawn in: the deck's theme and colour map, and the picture the slide's chart
/// part relates.
fn rig(deck: &Value, slide: &Value) -> Rig {
    let own = slide.get("picture").and_then(Value::as_array);
    let stated = |at: usize| own.and_then(|own| own.get(at)).and_then(Value::as_u64);
    let side =
        |at: usize| stated(at).map_or(SIDE, |px| u32::try_from(px).expect("the side of a picture"));
    let per_metre = stated(2).map(|dpi| (dpi as f64 / 0.0254).round() as u32);
    let mut rig = Rig::with_picture(png(side(0), side(1), 8, 2, per_metre));
    rig.document.theme = part(text(&deck["theme"]));
    if deck["dark"] == true {
        let light = r#"bg1="lt1" tx1="dk1""#;
        rig.document.color_map = part(&COLOR_MAP.replace(light, r#"bg1="dk1" tx1="lt1""#));
    }
    rig
}

/// The first of `drawn` that is not what PowerPoint painted there, `read` one by one but for the pictures of
/// effects.
fn missed(drawn: Vec<Painted>, read: &Value) -> Option<String> {
    let read = read.as_array().expect("what PowerPoint painted").iter();
    let read: Vec<&Value> = read.filter(|one| text(&one[0]) != "raster").collect();
    let drawn = joined(drawn, &read);
    let miss = drawn
        .iter()
        .zip(&read)
        .position(|(own, read)| !own.is(read));
    let end = drawn.len().min(read.len());
    let at = miss.or_else(|| (drawn.len() != read.len()).then_some(end))?;
    let theirs = read.get(at).map(|read| read.to_string());
    Some(format!(
        "{at} of {}: {:?}\n  PowerPoint's of {}: {}",
        drawn.len(),
        drawn.get(at),
        read.len(),
        theirs.unwrap_or_default(),
    ))
}

/// The box of what `read` holds, which stands last but for the dashes of a line, two or six numbers.
fn box_of(read: &Value) -> Option<[f64; 4]> {
    let sides = |one: &&Value| one.as_array().is_some_and(|one| one.len() == 4);
    let of = read.as_array()?.iter().rev().find(sides)?;
    Some(numbers(of))
}

/// `drawn` with the shapes one after another that `read` holds as one filled with a preset pattern or with
/// one run of a gradient as one.
fn joined(drawn: Vec<Painted>, read: &[&Value]) -> Vec<Painted> {
    let mut out: Vec<Painted> = Vec::with_capacity(drawn.len());
    for own in drawn {
        let whole = out.len().checked_sub(1).and_then(|last| read.get(last));
        if let (Some(whole), Some(last)) = (whole, out.last_mut()) {
            let same = |run: &[f64], next: &[f64]| {
                let near = |(a, b): (&f64, &f64)| (a - b).abs() < SAME_RUN_WITHIN;
                run.len() == next.len() && run.iter().zip(next).all(near)
            };
            let one = match (&last.what, &own.what, text(&whole[0])) {
                (What::Hatch(_), What::Hatch(_), "hatch") => true,
                (What::Shade { run, .. }, What::Shade { run: next, .. }, "shade") => {
                    same(run, next)
                }
                _ => false,
            };
            let shape = union(last.shape, own.shape);
            let held = |whole: [f64; 4]| apart(union(shape, whole), whole) <= EDGE_WITHIN;
            if one && box_of(whole).is_some_and(held) {
                last.shape = shape;
                continue;
            }
        }
        out.push(own);
    }
    out
}

impl Painted {
    /// Whether PowerPoint painted this as `read`.
    fn is(&self, read: &Value) -> bool {
        let (own, within) = self.shown(text(&read[0]));
        box_of(read).is_some_and(|shape| apart(shape, own) <= within) && self.what.is(read, own)
    }

    /// The box this shows on a page that holds it as a `kind`, and how far that may stand from PowerPoint's: a
    /// picture shows as far as it reaches, whatever shape holds it.
    fn shown(&self, kind: &str) -> ([f64; 4], f64) {
        let [left, top, right, foot] = self.shape;
        match &self.what {
            What::Picture { laid, .. } if kind == "picture" => {
                let [x, y, w, h] = *laid;
                let shown = [left.max(x), top.max(y), right.min(x + w), foot.min(y + h)];
                (shown, PICTURE_WITHIN)
            }
            _ if right - left < MARKER && foot - top < MARKER => (self.shape, MARKER_WITHIN),
            _ => (self.shape, EDGE_WITHIN),
        }
    }
}

impl What {
    /// Whether PowerPoint painted a shape that shows the box `shape` with this, as `read`.
    fn is(&self, read: &Value, shape: [f64; 4]) -> bool {
        let number = |at: usize| read[at].as_f64().unwrap_or(f64::NAN);
        let opaque_as = |alpha: f64| (alpha - number(2)).abs() <= OPACITY_WITHIN;
        match (self, text(&read[0])) {
            (Self::Fill(colour), "fill") | (Self::Shadow(colour), "shadow") => {
                alike(colour.rgb, &read[1], LEVELS) && opaque_as(colour.alpha)
            }
            (Self::Line { colour, width }, "line") => {
                alike(colour.rgb, &read[1], LEVELS)
                    && opaque_as(colour.alpha)
                    && (width - number(3)).abs() <= WIDTH_WITHIN
            }
            (Self::Shade { ends, run }, "shade") => {
                let held = |ends: [&Rgb; 2], run: &[f64]| {
                    let alike = |i: usize| alike(as_stated(*ends[i]), &read[1][i], END_LEVELS);
                    alike(0) && alike(1) && runs_as(run, &read[2])
                };
                // A straight run told from its other end is the same one.
                let [first, last] = ends;
                held([first, last], run)
                    || matches!(run[..], [x0, y0, x1, y1] if held([last, first], &[x1, y1, x0, y0]))
            }
            (Self::Hatch(own), "hatch") => {
                let theirs = read[1].as_array().map(Vec::as_slice).unwrap_or_default();
                let held = |one: &Value| own.iter().any(|own| alike(*own, one, LEVELS));
                theirs.len() == own.len() && theirs.iter().all(held)
            }
            (Self::Picture { laid, .. }, "picture") => {
                let [left, top, right, foot] = numbers(&read[1]);
                apart(*laid, [left, top, right - left, foot - top]) <= PICTURE_WITHIN
            }
            (Self::Picture { laid, cell }, "tile") => {
                repeats_as(*laid, *cell, shape, numbers(&read[1]))
            }
            _ => false,
        }
    }
}

/// How far the farthest two sides of `a` and `b` are apart.
fn apart(a: [f64; 4], b: [f64; 4]) -> f64 {
    let sides = a.iter().zip(b).map(|(a, b)| (a - b).abs());
    sides.fold(0.0, f64::max)
}

/// Whether the channels of `colour` are within `levels` of those `read` states.
fn alike(colour: Rgb, read: &Value, levels: i16) -> bool {
    let read = text(read);
    let channel = |at: usize| i16::from_str_radix(&read[at..at + 2], 16).expect("a channel");
    [(colour.r, 0), (colour.g, 2), (colour.b, 4)]
        .into_iter()
        .all(|(own, at)| (i16::from(own) - channel(at)).abs() <= levels)
}

/// `colour` as PowerPoint's page states it at the end of a gradient: its levels are taken for those of a
/// screen of gamma 2.2 and told in sRGB, where the page states any other colour as it is.
fn as_stated(colour: Rgb) -> Rgb {
    let told = |level: u8| {
        let light = libm::pow(f64::from(level) / 255.0, 2.2);
        let level = if light <= 0.003_130_8 {
            12.92 * light
        } else {
            1.055 * libm::pow(light, 1.0 / 2.4) - 0.055
        };
        (level * 255.0).round() as u8
    };
    Rgb::new(told(colour.r), told(colour.g), told(colour.b))
}

/// Whether a gradient that runs along `run` runs as `read` states: from the same line across it to the same
/// one, or round the same middle as far.
fn runs_as(run: &[f64], read: &Value) -> bool {
    let read = read.as_array().into_iter().flatten();
    let read: Vec<f64> = read.filter_map(Value::as_f64).collect();
    if run.len() != read.len() {
        return false;
    }
    let ([x0, y0, x1, y1], [from_x, from_y, to_x, to_y]) = (&read[..], run) else {
        let apart = run.iter().zip(&read).map(|(a, b)| (a - b).abs());
        return apart.fold(0.0, f64::max) <= RUN_WITHIN;
    };
    let length = libm::hypot(x1 - x0, y1 - y0);
    let (dx, dy) = ((x1 - x0) / length, (y1 - y0) / length);
    let along = |x: &f64, y: &f64| (x - x0) * dx + (y - y0) * dy;
    let turned = libm::atan2(to_y - from_y, to_x - from_x) - libm::atan2(dy, dx);
    turned.abs() < TURN_WITHIN
        && along(from_x, from_y).abs() <= RUN_WITHIN
        && (along(to_x, to_y) - length).abs() <= RUN_WITHIN
}

/// Whether the copies of the picture `laid`, which repeat by the box `cell` within `shape`, stand where those
/// that repeat by `read` do. Copies turned over in turn repeat two by two, each of them as large as the
/// picture. A cell no smaller than the shape shows one of them, whatever its size.
fn repeats_as(laid: [f64; 4], cell: [f64; 4], shape: [f64; 4], read: [f64; 4]) -> bool {
    (0..2).all(|at| {
        let (step, copy) = (read[at + 2], laid[at + 2]);
        let alone = cell[at + 2] + EDGE_WITHIN >= shape[at + 2] - shape[at];
        let stepped = (cell[at + 2] - step).abs() <= EDGE_WITHIN;
        let sized = [1.0, 2.0].map(|copies| (copy * copies - step).abs() <= EDGE_WITHIN);
        // Copies a little larger than PowerPoint's stand the further from them the more there are between.
        let copies = ((laid[at] - read[at]) / copy).round();
        let past = (laid[at] - read[at] - copies * copy).abs();
        let within = PICTURE_WITHIN + copies.abs() * EDGE_WITHIN;
        (stepped || alone) && sized.contains(&true) && past <= within
    })
}
