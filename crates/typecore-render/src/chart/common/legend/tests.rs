//! The legends of `testing/powerpoint-probes/side-legend`, laid out and drawn again from what each
//! slide states, against what PowerPoint 16.114 for Mac drew of it: the box, the plot beside it, the
//! keys and every line of the names, and the lines and the shapes of the plots of one series.

use std::collections::BTreeMap;

use serde_json::Value;
use typecore_color::ResolvedColor;
use typecore_draw::LineCap;
use typecore_font::text_measurer::{FaceExtents, FontStyle, TextMeasurer};
use typecore_font::text_model::RunProperties;

use super::*;
use crate::chart::frame::chart_items;
use crate::chart::layout::chart_layout;
use crate::chart::rig::{Drawn, Rig, paths};

mod deck;
mod one_series;

use deck::{chart_part, numbers, text};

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

/// The face PowerPoint draws the East Asian words of a text in that states none for them.
const EAST_ASIAN_FACE: &str = "Malgun Gothic";

/// The win ascent and descent and the `hhea` line of the faces of the deck, in em, and whether they
/// are East Asian.
const FACES: [(&str, f64, f64, f64, bool); 5] = [
    ("Calibri", 0.952_148, 0.268_555, 1.220_703, false),
    ("Arial", 0.905_273, 0.211_914, 1.149_902, false),
    ("Malgun Gothic", 1.088_379, 0.241_699, 1.330_078, true),
    ("Yu Gothic", 0.984_863, 0.302_246, 1.602_051, true),
    ("SimSun", 0.859_375, 0.140_625, 1.140_625, true),
];

/// The faces PowerPoint drew the deck with: their lines and the advances of the letters in it.
struct Letters(BTreeMap<String, BTreeMap<char, f64>>);

impl Letters {
    fn read() -> Self {
        Self(serde_json::from_str(ADVANCES).expect("the advances"))
    }

    fn extents(family: Option<&str>) -> FaceExtents {
        let (_, ascent, descent, hhea_line, east_asian) = FACES
            .into_iter()
            .find(|face| Some(face.0) == family)
            .unwrap_or_else(|| panic!("no lines for {family:?}"));
        FaceExtents {
            ascent,
            descent,
            hhea_line,
            east_asian,
        }
    }

    /// The advance of `letter` in the first of `faces` that holds it, em.
    fn advance(&self, letter: char, faces: [Option<&str>; 2]) -> f64 {
        let held = |face: Option<&str>| self.0.get(face?)?.get(&letter).copied();
        faces
            .into_iter()
            .chain([Some(EAST_ASIAN_FACE)])
            .find_map(held)
            .unwrap_or_else(|| panic!("no advance for {letter:?} in {faces:?}"))
    }
}

impl TextMeasurer for Letters {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        _: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let em: f64 = text
            .chars()
            .map(|letter| self.advance(letter, [font_family, font_family_ea]))
            .sum();
        pt_px(em * font_size_pt)
    }

    fn get_line_height_ratio(&self, font_family: Option<&str>, _: Option<&str>) -> f64 {
        let face = Self::extents(font_family);
        face.ascent + face.descent
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, _: Option<&str>) -> f64 {
        Self::extents(font_family).ascent
    }

    fn face_extents(&self, font_family: Option<&str>, _: Option<&str>) -> Option<FaceExtents> {
        Some(Self::extents(font_family))
    }

    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        let (latin, east_asian) = (
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        );
        let of_letter = |letter: char| {
            let held = Self::extents(latin).east_asian;
            if held || !holds_east_asian(letter.encode_utf8(&mut [0; 4])) {
                latin
            } else {
                east_asian.or(Some(EAST_ASIAN_FACE))
            }
        };
        let mut families: Vec<_> = text.chars().map(of_letter).collect();
        families.dedup();
        families.into_iter().map(Self::extents).collect()
    }
}

/// The corners of `rect`, pt.
fn corners(rect: Rect) -> [f64; 4] {
    [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h].map(|px| px / pt_px(1.0))
}

/// The corners of the area the chart of `slide` fills in the room `plot`, pt: a radar chart the
/// largest square in the middle of it.
fn filled(slide: &Value, plot: Rect) -> [f64; 4] {
    let [x0, y0, x1, y1] = corners(plot);
    if text(&slide["kind"]).ends_with("radar") {
        let (x, y) = (f64::midpoint(x0, x1), f64::midpoint(y0, y1));
        let half = (x1 - x0).min(y1 - y0) / 2.0;
        return [x - half, y - half, x + half, y + half];
    }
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
            let key = legend_key(chart, &legend.text, entry).expect("a key");
            let mut group = Group::new(key);
            group.transform = Affine::translate(
                legend.placed.x + seat.x + legend.text.key / 2.0,
                legend.placed.y + seat.middle,
            );
            let (marked, own_dash) = match entry {
                LegendKey::Fill(..) => (false, false),
                LegendKey::Line(line, _) => {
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

    /// The lines, the areas and the bars `items` draws of a chart of one series, each one PowerPoint
    /// drew, and its lines in the order it drew them in. A radar chart stands elsewhere in its plot
    /// than PowerPoint's, so that only the colours and the widths of its lines are compared.
    fn plot(&mut self, items: &[Item], slide: &Value) {
        let Some(read) = slide["drawn"].as_array() else {
            return;
        };
        let kind = text(&slide["kind"]);
        // How large a bubble is no slide of the deck states, and a slice pulled out of a ring is drawn
        // in its place.
        let pulled = slide["states"]
            .as_array()
            .is_some_and(|states| states.iter().any(|state| text(state) == "exploded point"));
        if kind == "one bubble" || pulled {
            return;
        }
        let elsewhere = kind.ends_with("radar");
        let lined = elsewhere || ["one line", "one scatter", "one pair of lines"].contains(&kind);
        let shapes = |path: &Drawn| {
            let bar = path.fill.is_some();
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
        let same = |(shape, of): (&Shape, &Value)| {
            if elsewhere {
                shape.is_drawn_as(of)
            } else {
                shape.is(of)
            }
        };
        let all = if lined {
            drawn.iter().zip(read).all(same)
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
    let faces = Letters::read();
    let slides: Vec<Value> = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    for (i, slide) in slides.iter().enumerate() {
        let rig = Rig::default();
        let space = Rig::chart_space(&chart_part(slide));
        let mut data = rig.read(&space);
        data.theme_line_width = Some(THEME_LINE);
        let [_, _, w, h] = numbers(&slide["frame"]).map(pt_px);
        let second = i + 1 >= SECOND_RUN;
        let mut check = Check {
            lower: if second { SECOND_RUN_LOWER } else { 0.0 },
            ..Check::default()
        };
        rig.with_text(&data, &faces, None, |chart| {
            let layout = chart_layout(chart, w, h).expect("a layout");
            let legend = layout.legend.expect("a legend");
            if !slide["legend"].is_null() {
                let read = numbers(&slide["legend"]);
                check.near("the box", corners(legend.placed), read, BOX_WITHIN);
            }
            let read = numbers(&slide["plot"]);
            check.near("the plot", filled(slide, layout.plot), read, BOX_WITHIN);
            check.words(chart, &legend, slide);
            check.keys(chart, &legend, slide);
            check.plot(&chart_items(chart, w, h).expect("a chart"), slide);
        });
        if !check.misses.is_empty() {
            misses.push(format!("slide {}\n  {}", i + 1, check.misses.join("\n  ")));
        }
    }
    let slides = misses.len();
    assert!(misses.is_empty(), "{slides} slides\n{}", misses.join("\n"));
}
