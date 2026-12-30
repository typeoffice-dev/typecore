//! What is drawn of a chart against what PowerPoint 16.114 for Mac drew of it, as the readings of the
//! chart probes hold it: the plot area, every word and, of a slide that is there for them, its lines
//! and shapes in the order they stand in.

use serde_json::Value;
use typecore_draw::{Item, Rect as Bounds};

use super::parts::{numbers, states, text};
use super::{Leaf, Letters, Rig, Run, leaves, runs, settled};
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::frame::chart_items;
use crate::chart::layout::chart_layout;
use crate::chart::scale::Rect;
use crate::chart::snap;
use crate::ui_language::UiLanguage;

/// The PDF states a filled rectangle to a hundredth of a point, a point of a line to half of a grid of
/// 0.24 pt, and an origin of text or the edge of a marker on that grid. The end of a bar at the greatest value of
/// its axis stands on the line of that grid beside the plot area's edge, 0.04 pt from it on these pages.
const BOX_WITHIN: f64 = 0.07;
const LINE_WITHIN: f64 = 0.15;
const FILL_WITHIN: f64 = 0.045;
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

/// How far the edges of a box that cuts what a series draws may stand from the plot area's for the plot area
/// itself, pt: two of them stand past its own, and a page moves each to a whole point.
const CUT_AT_THE_PLOT: f64 = 1.3;

/// The width of a fill that shows nothing, pt.
const HAIR: f64 = 0.05;

/// The width of the first line style of the decks' theme, EMU.
const THEME_LINE: u32 = 6_350;

fn pt(px: f64) -> f64 {
    px / pt_px(1.0)
}

/// How far a plot area whose words are as wide and as high as their letters stands from PowerPoint's, pt: a side of
/// what is drawn in it that lies as near to the middle between two lines of the grid may stand on either.
const EITHER_WITHIN: f64 = 0.017;

/// What of a slide is compared with what PowerPoint drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Compared {
    /// Everything read of it.
    Whole,
    /// The numbers its value axis up the side is labelled with.
    Numbers,
    /// What its words say, wherever they stand.
    Texts,
}

/// Draws the chart of every slide of `readings` again from the part `part` makes of what the slide
/// states, its letters as wide as `advances` says and what it says itself in the language of the
/// PowerPoint that drew them, and fails where one is not as PowerPoint drew it.
pub(crate) fn every_slide(readings: &str, advances: &str, part: impl Fn(&Value) -> String) {
    every_slide_by(readings, advances, part, |_| Compared::Whole);
}

/// [`every_slide`], of each slide what `compared` says.
pub(crate) fn every_slide_by(
    readings: &str,
    advances: &str,
    part: impl Fn(&Value) -> String,
    compared: impl Fn(&Value) -> Compared,
) {
    let letters = Letters::of(advances);
    let slides: Vec<Value> = serde_json::from_str(readings).expect("the readings");
    let mut misses = Vec::new();
    for (i, slide) in slides.iter().enumerate() {
        let rig = Rig::with_lines(THEME_LINE).in_language(UiLanguage::Korean);
        let space = Rig::chart_space(&part(slide));
        let mut data = rig.read(&space);
        settled(&mut data);
        let [x, y, w, h] = numbers(&slide["frame"]).map(pt_px);
        let missed_from = |(across, down): (f64, f64)| {
            let _origin = snap::enter(x + pt_px(across), y + pt_px(down));
            rig.with_letters(&data, &letters, |chart| match compared(slide) {
                Compared::Whole => whole(chart, (w, h), slide, &letters),
                Compared::Numbers => numbers_up(chart, (w, h), slide),
                Compared::Texts => texts(chart, (w, h), slide),
            })
        };
        let missed = missed_from((0.0, 0.0));
        // By as much as that and by half of it, since a second side may lie near the middle too.
        let either = [-1.0, -0.5, 0.5, 1.0].map(|share| share * EITHER_WITHIN);
        let either = either.map(|past| [(past, 0.0), (0.0, past)]);
        let mut either = either.into_iter().flatten();
        if !missed.is_empty() && !either.any(|past| missed_from(past).is_empty()) {
            let name = format!("slide {} {} {:?}", i + 1, slide["names"], states(slide));
            misses.push(format!("{name}\n  {}", missed.join("\n  ")));
        }
    }
    let count = misses.len();
    assert!(misses.is_empty(), "{count} slides\n{}", misses.join("\n"));
}

/// The misses of `chart` in a frame `w` by `h` px against everything read of `slide`.
fn whole(
    chart: &Chart<'_, '_>,
    (w, h): (f64, f64),
    slide: &Value,
    letters: &Letters,
) -> Vec<String> {
    let [left, _, right, _]: [f64; 4] = numbers(&slide["plot"]);
    let closer = |state: &str| state.starts_with(CLOSER);
    let near = right - left < DOT || states(slide).into_iter().any(closer);
    let within = if near { LINE_WITHIN } else { BOX_WITHIN };
    let layout = chart.along_dates(|chart| chart_layout(chart, w, h).expect("a layout"));
    let items = chart_items(chart, w, h).expect("a chart");
    let plot = plot(layout.area, &slide["plot"], within);
    let shapes = shapes(&items, layout.plot, &slide["shapes"]).filter(|_| !near);
    plot.into_iter()
        .chain(words(&items, slide, letters))
        .chain(shapes)
        .collect()
}

/// The miss of the numbers `chart` labels its value axis up the side with, against those of `slide`.
fn numbers_up(chart: &Chart<'_, '_>, (w, h): (f64, f64), slide: &Value) -> Vec<String> {
    let layout = chart.along_dates(|chart| chart_layout(chart, w, h).expect("a layout"));
    let items = chart_items(chart, w, h).expect("a chart");
    let size = slide["size"].as_f64().expect("a size");
    let beside = |words: Vec<(String, [f64; 2])>, [left, _, _, foot]: [f64; 4]| {
        let mut up: Vec<(String, f64)> = words
            .into_iter()
            .filter(|(word, [x, y])| word.parse::<f64>().is_ok() && *x < left && *y < foot + size)
            .map(|(word, [_, y])| (word, y))
            .collect();
        up.sort_by(|a, b| b.1.total_cmp(&a.1));
        up.into_iter().map(|(word, _)| word).collect::<Vec<_>>()
    };
    let plot = layout.plot;
    let edges = [plot.x, plot.y, plot.x + plot.w, plot.y + plot.h].map(pt);
    let run = |run: Run| (run.text.trim().to_owned(), [pt(run.x), pt(run.y)]);
    let drawn = beside(runs(&items).into_iter().map(run).collect(), edges);
    let word = |word: &Value| {
        let place = [1, 2].map(|i| word[i].as_f64().expect("a place"));
        (text(&word[0]).to_owned(), place)
    };
    let words = slide["words"].as_array().expect("words");
    let read = beside(words.iter().map(word).collect(), numbers(&slide["plot"]));
    let miss = || format!("the numbers: {drawn:?}, PowerPoint {read:?}");
    (drawn != read).then(miss).into_iter().collect()
}

/// The miss of what the words of `chart` say against those of `slide`.
fn texts(chart: &Chart<'_, '_>, (w, h): (f64, f64), slide: &Value) -> Vec<String> {
    let items = chart_items(chart, w, h).expect("a chart");
    let drawn = runs(&items).into_iter().map(|run| run.text);
    let mut drawn: Vec<String> = drawn.map(|text| text.trim().to_owned()).collect();
    let words = slide["words"].as_array().expect("words").iter();
    let mut read: Vec<String> = words.map(|word| text(&word[0]).to_owned()).collect();
    drawn.sort();
    read.sort();
    let miss = || format!("the words: {drawn:?}, PowerPoint {read:?}");
    (drawn != read).then(miss).into_iter().collect()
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
    for run in runs(items).into_iter().filter(|run| !run.stroked) {
        let at = [run.x, run.y].map(pt);
        let place = |word: &Value| [1, 2].map(|i| word[i].as_f64().expect("a place"));
        let far = |word: &Value| {
            let [x, y] = place(word);
            begins(&run, text(&word[0]), |part| {
                pt(letters.length(part, pt(run.size), face))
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

/// What the plot area `plot` leaves of the box `edges` of a fill, or of a line `width` wide, that is cut at
/// `cut`; `None` where it leaves nothing. Of a line beside the plot area that is wide enough to reach into it
/// the box lies on the side it stands at.
fn left(edges: [f64; 4], width: f64, cut: Option<[f64; 4]>, plot: [f64; 4]) -> Option<[f64; 4]> {
    let at_plot = |cut: &[f64; 4]| {
        let apart = cut.iter().zip(plot).map(|(a, b)| (a - b).abs());
        apart.fold(0.0, f64::max) <= CUT_AT_THE_PLOT
    };
    if cut.as_ref().is_none_or(|cut| !at_plot(cut)) {
        return Some(edges);
    }
    let span = |low: usize| {
        let (start, end) = (plot[low], plot[low + 2]);
        let (from, to) = (edges[low], edges[low + 2]);
        let beside = from > end || to < start;
        let reach = (to + width / 2.0).min(end) - (from - width / 2.0).max(start);
        (!beside || reach >= HAIR).then(|| (from.max(start).min(end), to.max(start).min(end)))
    };
    let ((x0, x1), (y0, y1)) = (span(0)?, span(1)?);
    (x1 - x0 >= HAIR || y1 - y0 >= HAIR).then_some([x0, y0, x1, y1])
}

impl Shape {
    /// The fills and the lines of `items` with the words between them, in the order they are drawn in, each as
    /// the plot area `plot` shows it.
    fn all(items: &[Item], plot: Rect) -> Vec<Self> {
        let plot = [plot.x, plot.y, plot.x + plot.w, plot.y + plot.h].map(pt);
        let mut out = Vec::new();
        for leaf in leaves(items) {
            let Leaf::Path(path) = leaf else {
                if !matches!(out.last(), Some(Self::Words)) {
                    out.push(Self::Words);
                }
                continue;
            };
            let sides = |b: Bounds| [b.x, b.y, b.right(), b.bottom()].map(pt);
            let fill = path.fill.filter(|fill| fill.alpha > 0.0);
            let line = path.stroke.map(|(colour, px)| (colour, pt(px)));
            for (colour, line) in fill.map(|fill| (fill, 0.0)).into_iter().chain(line) {
                let cut = path.clip.map(sides);
                let Some(edges) = left(sides(path.bounds), line, cut, plot) else {
                    continue;
                };
                if line == 0.0 && (edges[2] - edges[0] < HAIR || edges[3] - edges[1] < HAIR) {
                    continue;
                }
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
        let within = match (small, *line == 0.0) {
            (true, _) => MARKER_WITHIN,
            (false, true) => FILL_WITHIN,
            (false, false) => LINE_WITHIN,
        };
        text(&read[0]) == colour
            && (read[1].as_f64().expect("a width") - line).abs() < 0.05
            && (0..4).all(|i| (edge(i) - edges[i]).abs() < within)
    }
}

/// Whether a shape PowerPoint drew paints anything in the plot area `plot`: it fills the line of an error bar
/// and of its end as well, which encloses nothing, and a bar of no length, and the plot cuts a line that only
/// touches it to a point.
fn paints(read: &Value, plot: [f64; 4]) -> bool {
    let number = |i: usize| read[i].as_f64().unwrap_or(0.0);
    let flat = |low: usize| number(low + 2) - number(low) < HAIR;
    if read.is_string() || !(flat(2) || flat(3)) {
        return true;
    }
    let edge = |(i, side): (usize, &f64)| (number(i + 2) - side).abs() < HAIR;
    let touches = flat(2) && flat(3) && plot.iter().enumerate().any(edge);
    number(1) != 0.0 && !touches
}

/// The first miss of the shapes `items` draws in the plot area `plot`, which are those of `read` one by one,
/// where the slide is there for them.
fn shapes(items: &[Item], plot: Rect, read: &Value) -> Option<String> {
    let drawn = Shape::all(items, plot);
    let sides = [plot.x, plot.y, plot.x + plot.w, plot.y + plot.h].map(pt);
    let read = read.as_array()?.iter();
    let read: Vec<&Value> = read.filter(|shape| paints(shape, sides)).collect();
    let miss = drawn
        .iter()
        .zip(&read)
        .position(|(shape, of)| !shape.is(of));
    let end = drawn.len().min(read.len());
    let at = miss.or_else(|| (drawn.len() != read.len()).then_some(end))?;
    Some(format!(
        "shape {at} of {} is {:?}, PowerPoint's of {} {:?}",
        drawn.len(),
        drawn.get(at),
        read.len(),
        read.get(at).map(|read| read.to_string()),
    ))
}
