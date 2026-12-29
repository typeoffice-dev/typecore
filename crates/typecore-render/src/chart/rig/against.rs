//! What is drawn of a chart against what PowerPoint 16.114 for Mac drew of it, as the readings of the
//! chart probes hold it: the plot area, every word and, of a slide that is there for them, its lines
//! and shapes in the order they stand in.

use serde_json::Value;
use typecore_draw::Item;

use super::parts::{numbers, states, text};
use super::{Leaf, Letters, Rig, Run, leaves, runs};
use crate::chart::common::pt_px;
use crate::chart::frame::chart_items;
use crate::chart::layout::chart_layout;
use crate::chart::scale::Rect;
use crate::ui_language::UiLanguage;

/// The PDF states a filled rectangle to a hundredth of a point, a point of a line to half of a grid of
/// 0.24 pt, and an origin of text or the edge of a marker on that grid.
const BOX_WITHIN: f64 = 0.07;
const LINE_WITHIN: f64 = 0.15;
const PLACE_WITHIN: f64 = 0.35;
const MARKER_WITHIN: f64 = 0.45;

/// The longest side of a plot area without any room, which stands on the grid, pt.
const DOT: f64 = 0.3;

/// How far a letter in the middle of a run may stand from its place, of a run the page cuts.
const CUT_WITHIN: f64 = 0.55;

/// The state of a slide with words whose letters stand closer than their advances, beside which the plot
/// area stands.
const CLOSER: &str = "unit typed";

/// How far up or down a word may stand, in shares of its size. PowerPoint sets a line of the first faces
/// over the middle of its room by a share of the size, which it takes some hundredths larger over a web
/// than beside one, and drew these decks with the lines of every other face over it by as much at every
/// size as the share is at 10 pt.
const RISING: [&str; 2] = ["Calibri", "Malgun Gothic"];
const RISING_WITHIN: f64 = 0.015;
const RISEN_WITHIN: f64 = 0.11;

/// The longest side of a shape read as a marker, pt.
const MARKER: f64 = 15.0;

/// The width of the first line style of the decks' theme, EMU.
const THEME_LINE: i64 = 6_350;

fn pt(px: f64) -> f64 {
    px / pt_px(1.0)
}

/// Draws the chart of every slide of `readings` again from the part `part` makes of what the slide
/// states, its letters as wide as `advances` says and what it says itself in the language of the
/// PowerPoint that drew them, and fails where one is not as PowerPoint drew it.
pub(crate) fn every_slide(readings: &str, advances: &str, part: impl Fn(&Value) -> String) {
    let letters = Letters::of(advances);
    let slides: Vec<Value> = serde_json::from_str(readings).expect("the readings");
    let mut misses = Vec::new();
    for (i, slide) in slides.iter().enumerate() {
        let rig = Rig::default().in_language(UiLanguage::Korean);
        let space = Rig::chart_space(&part(slide));
        let mut data = rig.read(&space);
        data.theme_line_width = Some(THEME_LINE);
        let [_, _, w, h] = numbers(&slide["frame"]).map(pt_px);
        let [left, _, right, _] = numbers(&slide["plot"]);
        let near =
            right - left < DOT || states(slide).iter().any(|state| state.starts_with(CLOSER));
        let within = if near { LINE_WITHIN } else { BOX_WITHIN };
        let missed: Vec<String> = rig.with_letters(&data, &letters, |chart| {
            let layout = chart_layout(chart, w, h).expect("a layout");
            let items = chart_items(chart, w, h).expect("a chart");
            let plot = plot(layout.plot, &slide["plot"], within);
            let shapes = shapes(&items, &slide["shapes"]).filter(|_| !near);
            plot.into_iter()
                .chain(words(&items, slide, &letters))
                .chain(shapes)
                .collect()
        });
        if !missed.is_empty() {
            let name = format!("slide {} {} {:?}", i + 1, slide["names"], states(slide));
            misses.push(format!("{name}\n  {}", missed.join("\n  ")));
        }
    }
    let count = misses.len();
    assert!(misses.is_empty(), "{count} slides\n{}", misses.join("\n"));
}

/// The miss of the plot area `plot`, which PowerPoint filled as `read` says, where it is farther than
/// `within` pt.
fn plot(plot: Rect, read: &Value, within: f64) -> Option<String> {
    let drawn = [plot.x, plot.y, plot.x + plot.w, plot.y + plot.h].map(pt);
    let read: [f64; 4] = numbers(read);
    let far = |(a, b): (&f64, f64)| (a - b).abs() > within;
    let miss = || format!("the plot: {drawn:.2?}, PowerPoint {read:.2?}");
    drawn.iter().zip(read).any(far).then(miss)
}

/// How far up or down a word of `slide` may stand from PowerPoint's, pt.
fn up_within(slide: &Value) -> f64 {
    let rising = slide["face"]
        .as_str()
        .is_none_or(|face| RISING.contains(&face));
    let share = if rising { RISING_WITHIN } else { RISEN_WITHIN };
    PLACE_WITHIN.max(share * slide["size"].as_f64().unwrap_or(0.0))
}

/// Where `word` begins in the words `run` draws and how far from there it may stand, pt: at its start, or,
/// of a turned run that the page cuts, after the letters that stand past the page, each place where the
/// word is part of it.
fn begins(run: &Run, word: &str, length: impl Fn(&str) -> f64) -> Vec<([f64; 2], f64)> {
    let drawn = run.text.trim_end();
    let [x, y] = [run.x, run.y].map(pt);
    if drawn == word {
        return vec![([x, y], PLACE_WITHIN)];
    }
    if !run.turned {
        return Vec::new();
    }
    let (sin, cos) = libm::sincos(run.turn.to_radians());
    let starts = drawn.char_indices().map(|(start, _)| start);
    starts
        .filter(|&start| drawn[start..].starts_with(word))
        .map(|start| length(&drawn[..start]))
        .map(|past| ([x + past * cos, y + past * sin], CUT_WITHIN))
        .collect()
}

/// The misses of the words `items` draws of `slide`, each of which is one PowerPoint drew where it did.
fn words(items: &[Item], slide: &Value, letters: &Letters) -> Vec<String> {
    let up_within = up_within(slide);
    let face = slide["face"].as_str().unwrap_or("Calibri");
    let mut misses = Vec::new();
    let mut read: Vec<&Value> = slide["words"].as_array().expect("words").iter().collect();
    let mut drawn = runs(items);
    // Bold letters of a face that holds none are drawn twice.
    drawn.dedup_by(|a, b| {
        let near = (a.x - b.x).abs() + (a.y - b.y).abs() < PLACE_WITHIN;
        a.text == b.text && !a.turned && near
    });
    for run in drawn {
        let at = [run.x, run.y].map(pt);
        let place = |word: &Value| [1, 2].map(|i| word[i].as_f64().expect("a place"));
        let far = |word: &Value| {
            let [x, y] = place(word);
            begins(&run, text(&word[0]), |part| {
                letters.length(part, pt(run.size), face)
            })
            .iter()
            .map(|(at, within)| {
                let up = (y - at[1]).abs() / within.max(up_within);
                ((x - at[0]).abs() / within).max(up)
            })
            .min_by(f64::total_cmp)
        };
        let nearest = (0..read.len())
            .filter(|&i| (read[i][3].as_f64().unwrap_or(0.0) - run.turn).abs() < 1.0)
            .filter_map(|i| Some((i, far(read[i])?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((nearest, far)) = nearest else {
            misses.push(format!("{:?} at {at:.2?} is not PowerPoint's", run.text));
            continue;
        };
        let word = read.remove(nearest);
        if far > 1.0 {
            misses.push(format!("{:?} at {at:.2?}, PowerPoint {word}", run.text));
        }
    }
    misses.extend(read.iter().map(|word| format!("not drawn: {word}")));
    misses
}

/// The words that stand between two shapes, or a shape as the PDF states it: its colour, the width of its
/// line or 0 for a fill, and its box, pt.
#[derive(Debug)]
enum Shape {
    Words,
    Path {
        colour: String,
        line: f64,
        edges: [f64; 4],
    },
}

impl Shape {
    /// The fills and the lines of `items` with the words between them, in the order they are drawn in.
    fn all(items: &[Item]) -> Vec<Self> {
        let mut out = Vec::new();
        for leaf in leaves(items) {
            let Leaf::Path(path) = leaf else {
                if !matches!(out.last(), Some(Self::Words)) {
                    out.push(Self::Words);
                }
                continue;
            };
            let b = path.bounds;
            let edges = [b.x, b.y, b.x + b.width, b.y + b.height].map(pt);
            let fill = path.fill.filter(|fill| fill.alpha > 0.0);
            let line = path.stroke.map(|(colour, px)| (colour, pt(px)));
            for (colour, line) in fill.map(|fill| (fill, 0.0)).into_iter().chain(line) {
                let rgb = colour.rgb;
                let colour = format!("{:02X}{:02X}{:02X}", rgb.r, rgb.g, rgb.b);
                out.push(Self::Path {
                    colour,
                    line,
                    edges,
                });
            }
        }
        out
    }

    /// Whether `read` is this shape.
    fn is(&self, read: &Value) -> bool {
        let Self::Path {
            colour,
            line,
            edges,
        } = self
        else {
            return read.is_string();
        };
        if read.is_string() {
            return false;
        }
        let edge = |i: usize| read[i + 2].as_f64().expect("an edge");
        let small = edge(2) - edge(0) < MARKER && edge(3) - edge(1) < MARKER;
        let within = if small { MARKER_WITHIN } else { LINE_WITHIN };
        text(&read[0]) == colour
            && (read[1].as_f64().expect("a width") - line).abs() < 0.05
            && (0..4).all(|i| (edge(i) - edges[i]).abs() < within)
    }
}

/// The first miss of the shapes `items` draws, which are those of `read` one by one, where the slide is
/// there for them.
fn shapes(items: &[Item], read: &Value) -> Option<String> {
    let read = read.as_array()?;
    let drawn = Shape::all(items);
    let miss = drawn.iter().zip(read).position(|(shape, of)| !shape.is(of));
    let end = drawn.len().min(read.len());
    let at = miss.or_else(|| (drawn.len() != read.len()).then_some(end))?;
    Some(format!(
        "shape {at} of {} is {:?}, PowerPoint's of {} {:?}",
        drawn.len(),
        drawn.get(at),
        read.len(),
        read.get(at).map(Value::to_string),
    ))
}
