//! The legends of `testing/powerpoint-probes/side-legend`, laid out and drawn again from what each
//! slide states, against what PowerPoint 16.114 for Mac drew of it: the box, the plot beside it, the
//! keys and every line of the names, and the lines and the shapes of the plots of one series.

use serde_json::Value;
use typecore_color::ResolvedColor;
use typecore_draw::LineCap;

use super::*;
use crate::chart::common::blanks::settle;
use crate::chart::frame::chart_items;
use crate::chart::layout::chart_layout;
use crate::chart::rig::parts::{numbers, text};
use crate::chart::rig::{Drawn, Letters, Rig, paths, runs};
use crate::chart::scale::Rect;

mod deck;
mod one_series;

use deck::chart_part;

const READINGS: &str =
    include_str!("../../../../../../testing/powerpoint-probes/side-legend/readings.json");
const ADVANCES: &str =
    include_str!("../../../../../../testing/powerpoint-probes/side-legend/advances.json");

/// The PDF states a filled rectangle to a hundredth of a point and an origin of text, or a marker, on
/// a grid of 0.24 pt; the lines of a row are up to 0.003 pt higher or lower than their share of the
/// face's. A line is as exact as a rectangle but for its points between the ends of an axis, which stand
/// up to half of that grid from where ours do, the sides of a bar stand on the grid, which a side
/// halfway between two of its places may take either of, and a marker is as large as whole cells of it.
const BOX_WITHIN: f64 = 0.05;
const PLACE_WITHIN: f64 = 0.33;
/// How far the circle of slices that leaves their labels room may stand from PowerPoint's, pt.
const LABELLED_SLICES_WITHIN: f64 = 0.09;
const KEY_WITHIN: f64 = 0.1;
const LINE_WITHIN: f64 = 0.15;
const BAR_WITHIN: f64 = 0.25;
const MARKER_WITHIN: f64 = 0.45;

/// The first slide of the second run of the program the deck was drawn in, and how much lower than the
/// first run it stood names of the slides' 18 pt in their rows, pt.
const SECOND_RUN: usize = 534;
const SECOND_RUN_LOWER: f64 = 0.62;

/// The width of the first line style of the deck's theme, EMU.
const THEME_LINE: i64 = 6_350;

/// The height of the deck's slides, pt, below which the PDF holds nothing, and that of a filled
/// rectangle of no height in it.
const SLIDE_HEIGHT: f64 = 405.0;
const LEAST_HEIGHT: f64 = 0.24;

/// The longest a key is, pt: a shape of the plot in a series' colour that is longer is its line, its
/// area or one of its bars.
const LONGEST_KEY: f64 = 42.0;

/// The colours of the series of the deck and of their points.
const COLOURS: [&str; 6] = ["4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47"];

/// The corners of `rect`, pt.
fn corners(rect: Rect) -> [f64; 4] {
    [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h].map(|px| px / pt_px(1.0))
}

/// The corners of the area a chart fills in its plot `plot`, pt.
fn filled(plot: Rect) -> [f64; 4] {
    let [x0, y0, x1, y1] = corners(plot);
    [x0, y0, x1, y1.max(y0 + LEAST_HEIGHT)]
}

/// Whether what `slide` draws at `y`, pt from the top of its chart, stands on the slide.
fn on_the_slide(slide: &Value, y: f64) -> bool {
    let [_, top, _, _]: [f64; 4] = numbers(&slide["frame"]);
    top + y < SLIDE_HEIGHT
}

/// Whether `a` and `b` are the same words: the PDF holds no blank between East Asian words.
fn same_words(a: &str, b: &str) -> bool {
    let letters = |of: &str| of.split_whitespace().collect::<String>();
    letters(a) == letters(b)
}

/// How far along a line `length` long the last of its dashes ends, the dashes and the gaps between
/// them `pattern`.
fn dashed_end(pattern: &[f64], length: f64) -> f64 {
    let (mut at, mut end) = (0.0, 0.0);
    for (i, part) in pattern.iter().cycle().enumerate() {
        if at > length {
            break;
        }
        if i % 2 == 0 {
            end = length.min(at + part);
        }
        at += part;
    }
    end
}

/// What a legend drew against its reading.
#[derive(Default)]
struct Check {
    /// How much lower than ours the names of the reading stand, pt.
    lower: f64,
    misses: Vec<String>,
}

impl Check {
    /// Notes `got` unless every number of it is within `within` of `want`.
    fn near<const N: usize>(&mut self, what: &str, got: [f64; N], want: [f64; N], within: f64) {
        let far = got
            .iter()
            .zip(want)
            .any(|(got, want)| (got - want).abs() > within);
        if far {
            self.misses
                .push(format!("{what}: {got:.2?}, PowerPoint {want:.2?}"));
        }
    }

    /// The lines of the names: each where PowerPoint drew the same words.
    fn words(&mut self, chart: &Chart<'_, '_>, legend: &LegendLayout, slide: &Value) {
        let mut read: Vec<&Value> = slide["words"].as_array().expect("words").iter().collect();
        for seat in &legend.seats {
            let x = legend.placed.x + seat.x + legend.text.key - pt_px(NAME_BACK_PT);
            let middle = legend.placed.y + seat.middle;
            let baselines = baselines(chart, &legend.text, &seat.lines);
            for (line, baseline) in seat.lines.iter().zip(baselines) {
                let at = [x, middle + baseline].map(|px| px / pt_px(1.0));
                let shown = !line.text.trim().is_empty();
                if !shown || !on_the_slide(slide, at[1] - legend.text.line.ascent() / pt_px(1.0)) {
                    continue;
                }
                let place = |word: &Value| {
                    let [x, y] =
                        [&word["x"], &word["baseline"]].map(|v| v.as_f64().expect("a place"));
                    [x, y - self.lower]
                };
                let far = |word: &Value| {
                    let [x, y] = place(word);
                    (x - at[0]).abs() + (y - at[1]).abs()
                };
                let same = read
                    .iter()
                    .enumerate()
                    .filter(|(_, word)| same_words(text(&word["text"]), &line.text))
                    .min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
                let Some((nth, word)) = same else {
                    self.misses
                        .push(format!("{:?} at {at:.2?} is not PowerPoint's", line.text));
                    continue;
                };
                self.near(&format!("{:?}", line.text), at, place(word), PLACE_WITHIN);
                read.remove(nth);
            }
        }
        for word in read {
            self.misses.push(format!("not drawn: {word}"));
        }
    }

    /// The keys: every one drawn is one PowerPoint drew, and every one it drew is drawn.
    fn keys(&mut self, chart: &Chart<'_, '_>, legend: &LegendLayout, slide: &Value) {
        let entries = legend_entries(chart).expect("entries");
        let mut drawn: Vec<Shape> = Vec::new();
        for seat in &legend.seats {
            let entry = &entries[seat.entry].key;
            let text = &legend.text;
            let column = (text.key, text.lines);
            let key = entry.drawn(chart, text.line, column).expect("a key");
            let mut group = Group::new(key);
            group.transform = Affine::translate(
                legend.placed.x + seat.x + legend.text.key / 2.0,
                legend.placed.y + seat.middle,
            );
            let (marked, own_dash) = match entry {
                Key::Fill { .. } => (false, false),
                Key::Line(line, _) => {
                    let own = line.as_ref().is_some_and(|line| line.custom_dash.is_some());
                    (true, own)
                }
            };
            for path in paths(&[Item::Group(group)]) {
                // A line has two points and its marker more.
                let marker = marked && path.points.len() > 2;
                let within = if marker { MARKER_WITHIN } else { KEY_WITHIN };
                drawn.extend(Shape::of(&path, within, own_dash));
            }
        }
        drawn.retain(|key| on_the_slide(slide, key.edges[1]));
        let read = slide["keys"].as_array().expect("keys");
        for key in &drawn {
            if !read.iter().any(|of| key.is(of)) {
                self.misses.push(format!("{key:.2?} is not PowerPoint's"));
            }
        }
        for of in read {
            if !drawn.iter().any(|key| key.is(of)) {
                self.misses.push(format!("not drawn: a key {of}"));
            }
        }
    }

    /// The words `items` draws beside the legend, those of an axis and the data labels: each one PowerPoint
    /// drew where it did, those of slices wherever they stand.
    fn labels(&mut self, items: &[Item], slide: &Value) {
        let Some(read) = slide["labels"].as_array() else {
            return;
        };
        let [left, ..]: [f64; 4] = numbers(&slide["legend"]);
        let place =
            |word: &Value| [&word["x"], &word["baseline"]].map(|v| v.as_f64().expect("a place"));
        let anywhere = one_series::sliced(slide);
        let mut read: Vec<&Value> = read.iter().collect();
        for run in runs(items) {
            let at = [run.x, run.y].map(|px| px / pt_px(1.0));
            if at[0] > left {
                continue;
            }
            let is = |word: &&Value| {
                let near = place(word)
                    .iter()
                    .zip(at)
                    .all(|(read, own)| (read - own).abs() < PLACE_WITHIN);
                text(&word["text"]) == run.text.trim_end() && (near || anywhere)
            };
            match read.iter().position(is) {
                Some(nth) => drop(read.remove(nth)),
                None => self.misses.push(format!(
                    "the label {:?} at {at:.2?} is not PowerPoint's",
                    run.text
                )),
            }
        }
        self.misses.extend(
            read.iter()
                .map(|word| format!("not drawn: the label {word}")),
        );
    }

    /// The lines, the areas and the bars `items` draws of a chart of one series, each one PowerPoint
    /// drew, and its lines in the order it drew them in.
    fn plot(&mut self, items: &[Item], slide: &Value) {
        let Some(read) = slide["drawn"].as_array() else {
            return;
        };
        let kind = text(&slide["kind"]);
        // A slice pulled out of a ring is drawn in its place.
        let pulled = slide["states"]
            .as_array()
            .is_some_and(|states| states.iter().any(|state| text(state) == "exploded point"));
        if pulled {
            return;
        }
        let lined = kind.ends_with("radar")
            || ["one line", "one scatter", "one pair of lines"].contains(&kind);
        let shapes = |path: &Drawn| {
            let bar = path.fill.is_some() || kind == "one column";
            Shape::of(path, if bar { BAR_WITHIN } else { LINE_WITHIN }, false)
        };
        let mut drawn: Vec<Shape> = paths(items).iter().flat_map(shapes).collect();
        // What stands outside its chart is drawn on no slide.
        let [_, _, width, height]: [f64; 4] = numbers(&slide["frame"]);
        drawn.retain(|shape| {
            let [x0, y0, x1, y1] = shape.edges;
            let shown = x0 < width && y0 < height && x1 > 0.0 && y1 > 0.0;
            let long = (x1 - x0).max(y1 - y0) > LONGEST_KEY;
            shown && long && COLOURS.contains(&shape.colour.as_str())
        });
        let all = if lined {
            drawn.iter().zip(read).all(|(shape, of)| shape.is(of))
        } else {
            drawn.iter().all(|shape| read.iter().any(|of| shape.is(of)))
                && read.iter().all(|of| drawn.iter().any(|shape| shape.is(of)))
        };
        if drawn.len() != read.len() || !all {
            let read: String = read.iter().map(|of| format!("\n    {of}")).collect();
            self.misses
                .push(format!("the plot: {drawn:.2?}, PowerPoint{read}"));
        }
    }
}

/// A shape as the PDF states it, pt: a square, a bar, an area or a marker by its edges, a line or an
/// outline by the edges of its path, its width and its dash, and a line of round dashes of a named kind
/// by the box of them with their caps, which the PDF holds as shapes of their own.
#[derive(Debug)]
struct Shape {
    colour: String,
    edges: [f64; 4],
    line: f64,
    dash: Vec<f64>,
    within: f64,
}

impl Shape {
    /// What the PDF holds of `drawn`: its fill and its line, each a shape of its own whose edges stand
    /// `within` ours, and its dash stated by itself where it is an `own_dash` of the line.
    fn of(drawn: &Drawn, within: f64, own_dash: bool) -> Vec<Self> {
        let bounds = drawn.bounds;
        let edges = corners(Rect::new(bounds.x, bounds.y, bounds.width, bounds.height));
        let shape = |colour: ResolvedColor, edges, line, within| Self {
            colour: format!(
                "{:02X}{:02X}{:02X}",
                colour.rgb.r, colour.rgb.g, colour.rgb.b
            ),
            edges,
            line,
            dash: Vec::new(),
            within,
        };
        let shown = drawn.fill.filter(|colour| colour.alpha > 0.0);
        let fill = shown.map(|colour| shape(colour, edges, 0.0, within));
        let line = drawn.stroke.map(|(colour, px)| {
            let width = px / pt_px(1.0);
            if own_dash || drawn.dash.is_empty() || drawn.cap != Some(LineCap::Round) {
                return Self {
                    dash: drawn.dash.iter().map(|px| px / pt_px(1.0)).collect(),
                    ..shape(colour, edges, width, within)
                };
            }
            let [x0, y0, x1, y1] = edges;
            // Where a line that is not level ends in a gap, its last dash ends before it.
            let (end, within) = if y1 - y0 < within {
                let end = dashed_end(&drawn.dash, bounds.width);
                (x0 + end / pt_px(1.0), within)
            } else {
                let longest = drawn.dash.iter().copied().fold(0.0, f64::max);
                (x1, longest / pt_px(1.0) + width)
            };
            let half = width / 2.0;
            let edges = [x0 - half, y0 - half, end + half, y1 + half];
            shape(colour, edges, 0.0, within)
        });
        fill.into_iter().chain(line).collect()
    }

    /// Whether `read` is drawn as this shape is: in its colour and with a line as wide, in its dashes.
    fn is_drawn_as(&self, read: &Value) -> bool {
        let line = read["line"].as_f64().expect("a width");
        let none = Vec::new();
        let dash = read["dash"].as_array().unwrap_or(&none);
        let same =
            |(read, own): (&Value, &f64)| (read.as_f64().expect("a length") - own).abs() < 0.05;
        text(&read["colour"]) == self.colour
            && (line - self.line).abs() < 0.05
            && dash.len() == self.dash.len()
            && dash.iter().zip(&self.dash).all(same)
    }

    /// Whether `read` is this shape.
    fn is(&self, read: &Value) -> bool {
        let edges: [f64; 4] = numbers(&read["box"]);
        let mut sides = edges.iter().zip(self.edges);
        sides.all(|(read, edge)| (read - edge).abs() < self.within) && self.is_drawn_as(read)
    }
}

#[test]
fn every_legend_stands_where_powerpoint_drew_it() {
    let faces = Letters::of(ADVANCES);
    let slides: Vec<Value> = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    for (i, slide) in slides.iter().enumerate() {
        let rig = Rig::default();
        let space = Rig::chart_space(&chart_part(slide));
        let mut data = rig.read(&space);
        settle(&mut data);
        data.theme_line_width = Some(THEME_LINE);
        let [_, _, w, h] = numbers(&slide["frame"]).map(pt_px);
        let second = i + 1 >= SECOND_RUN;
        let mut check = Check {
            lower: if second { SECOND_RUN_LOWER } else { 0.0 },
            ..Check::default()
        };
        rig.with_letters(&data, &faces, |chart| {
            let items = chart_items(chart, w, h).expect("a chart");
            check.labels(&items, slide);
            check.plot(&items, slide);
        });
        rig.with_text(&data, &faces, None, |chart| {
            let layout = chart.along_dates(|chart| chart_layout(chart, w, h).expect("a layout"));
            let legend = layout.legend.expect("a legend");
            if !slide["legend"].is_null() {
                let read = numbers(&slide["legend"]);
                check.near("the box", corners(legend.placed), read, BOX_WITHIN);
            }
            let labelled = one_series::sliced(slide) && slide["labels"].is_array();
            let within = if labelled {
                LABELLED_SLICES_WITHIN
            } else {
                BOX_WITHIN
            };
            let read = numbers(&slide["plot"]);
            check.near("the plot", filled(layout.plot), read, within);
            check.words(chart, &legend, slide);
            check.keys(chart, &legend, slide);
        });
        if !check.misses.is_empty() {
            misses.push(format!("slide {}\n  {}", i + 1, check.misses.join("\n  ")));
        }
    }
    let slides = misses.len();
    assert!(misses.is_empty(), "{slides} slides\n{}", misses.join("\n"));
}
