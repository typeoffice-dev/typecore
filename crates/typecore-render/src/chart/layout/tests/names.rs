//! The names of a flat chart's category axis against what PowerPoint 16.114 for Mac drew over
//! `testing/powerpoint-probes/axis-readings`, `names`, `turns`, `low`, `region`, `kept` and
//! `stated-turns`: the plot they leave, how far they turn, which are drawn and where they break.

use typecore_model::chart::{
    AxisCrosses, AxisPosition, BarDirection, ChartAxis, ChartType, CrossBetween,
};

use super::letters::{Faces, PX};
use super::turned::WITHIN;
use crate::chart::common::axis::Names;
use crate::chart::common::breaks::NameLine;
use crate::chart::layout::chart_layout;
use crate::chart::rig::{Rig, body, chart_data, series};

mod bars;
mod cut;

impl PartialEq<&str> for NameLine {
    fn eq(&self, text: &&str) -> bool {
        self.text == *text
    }
}

/// The names a slide's categories have, numbered from 1 where the text ends in `#`.
const WORD: &str = "Internationalization";
const THREE: &str = "Category number #";
const SEVEN: &str = "The first long name of category #";
const MONTHS: &str = "M# 2026";

/// A chart of the probe and what PowerPoint drew of it.
struct Slide {
    at: &'static str,
    name: &'static str,
    count: usize,
    size: u32,
    /// The chart's frame, pt.
    frame: (f64, f64),
    /// `a:bodyPr @rot` of the category axis.
    rot: Option<i32>,
    skip: Option<u32>,
    bars: bool,
    /// The category axis stands along the top.
    over: bool,
    on_ticks: bool,
    reversed: bool,
    /// The plot's left, top, right and foot on the slide, pt.
    plot: [f64; 4],
    /// Degrees clockwise.
    turn: f64,
    /// Every how manyth name is drawn.
    step: usize,
    /// The lines of the first name.
    first: &'static [&'static str],
}

/// `count` names of 10 pt under the columns of a chart 648 by 333 pt.
const fn columns(at: &'static str, name: &'static str, count: usize) -> Slide {
    Slide {
        at,
        name,
        count,
        size: 10,
        frame: (648.0, 333.0),
        rot: None,
        skip: None,
        bars: false,
        over: false,
        on_ticks: false,
        reversed: false,
        plot: [0.0; 4],
        turn: 0.0,
        step: 1,
        first: &[],
    }
}

impl Slide {
    const fn sized(self, size: u32) -> Self {
        Self { size, ..self }
    }

    const fn framed(self, w: f64, h: f64) -> Self {
        Self {
            frame: (w, h),
            ..self
        }
    }

    const fn stated(self, rot: i32) -> Self {
        Self {
            rot: Some(rot),
            ..self
        }
    }

    const fn skipping(self, skip: u32) -> Self {
        Self {
            skip: Some(skip),
            ..self
        }
    }

    const fn read(
        self,
        plot: [f64; 4],
        turn: f64,
        step: usize,
        first: &'static [&'static str],
    ) -> Self {
        Self {
            plot,
            turn,
            step,
            first,
            ..self
        }
    }

    fn names(&self) -> Vec<String> {
        (1..=self.count)
            .map(|at| self.name.replace('#', &at.to_string()))
            .collect()
    }

    /// The plot on the slide, pt, and the names as they are set.
    fn laid_out(&self) -> ([f64; 4], Names) {
        let text = |rot: Option<i32>| {
            let rot = rot.map_or(String::new(), |rot| format!(r#" rot="{rot}""#));
            body(&format!(
                r#"<a:txBody><a:bodyPr{rot}/><a:p><a:pPr><a:defRPr sz="{}" b="0"><a:latin typeface="Calibri"/></a:defRPr></a:pPr><a:endParaRPr/></a:p></a:txBody>"#,
                self.size * 100
            ))
        };
        let (names, values) = (text(self.rot), text(None));
        let mut data = chart_data(
            ChartType::Bar,
            vec![series(&vec![20.0; self.count], "E04040")],
        );
        data.categories = self.names();
        data.bar_direction = self.bars.then_some(BarDirection::Bar);
        data.category_axis = Some(ChartAxis {
            text_properties: Some(&names),
            tick_label_skip: self.skip,
            reverse_order: Some(self.reversed),
            position: Some(if self.over {
                AxisPosition::Top
            } else {
                AxisPosition::Bottom
            }),
            crosses: self.over.then_some(AxisCrosses::Max),
            delete: Some(false),
            ..ChartAxis::default()
        });
        data.value_axis = Some(ChartAxis {
            text_properties: Some(&values),
            min: Some(0.0),
            max: Some(40.0),
            major_unit: Some(10.0),
            cross_between: Some(if self.on_ticks {
                CrossBetween::MidCat
            } else {
                CrossBetween::Between
            }),
            delete: Some(false),
            ..ChartAxis::default()
        });
        Rig::default().with_text(&data, &Faces, None, |chart| {
            let (w, h) = self.frame;
            let layout = chart_layout(chart, w * PX, h * PX).expect("a layout");
            let at = |v: f64| v / PX + 36.0;
            let plot = layout.plot;
            (
                [
                    at(plot.x),
                    at(plot.y),
                    at(plot.x + plot.w),
                    at(plot.y + plot.h),
                ],
                layout.names.expect("names"),
            )
        })
    }
}

/// Draws up what of `slides` stands elsewhere than PowerPoint drew it.
fn check(slides: &[Slide]) {
    let mut misses = Vec::new();
    for slide in slides {
        let (plot, names) = slide.laid_out();
        if plot
            .iter()
            .zip(slide.plot)
            .any(|(got, want)| (got - want).abs() > WITHIN)
        {
            misses.push(format!(
                "{}: plot {plot:.2?}, PowerPoint {:.2?}",
                slide.at, slide.plot
            ));
        }
        let drawn: Vec<usize> = names
            .lines
            .iter()
            .enumerate()
            .filter(|(_, lines)| !lines.is_empty())
            .map(|(at, _)| at)
            .collect();
        let want: Vec<usize> = (0..slide.count).step_by(slide.step).collect();
        if (names.turn - slide.turn).abs() > 1e-9 || drawn != want {
            misses.push(format!(
                "{}: turned {} with {drawn:?} drawn, PowerPoint {} with every {}",
                slide.at, names.turn, slide.turn, slide.step
            ));
        }
        if names.lines[0] != slide.first {
            misses.push(format!(
                "{}: {:?}, PowerPoint {:?}",
                slide.at, names.lines[0], slide.first
            ));
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn level_names_break_between_words_where_each_word_fits_its_slot() {
    check(&[
        columns("names 1", THREE, 4).read(
            [61.92, 47.1, 673.0, 343.95],
            0.0,
            1,
            &["Category number 1"],
        ),
        columns("names 3", THREE, 8).read(
            [61.92, 47.1, 673.0, 331.74],
            0.0,
            1,
            &["Category number", "1"],
        ),
        columns("names 6", THREE, 16).read(
            [61.92, 47.1, 673.0, 319.54],
            0.0,
            1,
            &["Category", "number", "1"],
        ),
        columns("names 14", SEVEN, 16).read(
            [61.92, 47.1, 673.0, 295.13],
            0.0,
            1,
            &["The first", "long", "name of", "category", "1"],
        ),
        columns("names 27", SEVEN, 8).sized(18).read(
            [77.44, 51.98, 673.0, 241.25],
            0.0,
            1,
            &["The first", "long", "name of", "category", "1"],
        ),
        columns("turns 28", SEVEN, 10).framed(648.0, 100.0).read(
            [61.92, 47.1, 673.0, 86.54],
            0.0,
            1,
            &["The first long", "name of", "category 1"],
        ),
    ]);
}

#[test]
fn names_that_do_not_fit_lean_or_stand_upright_by_the_room_between_them() {
    check(&[
        columns("names 7", THREE, 20).read(
            [86.37, 47.1, 673.0, 288.61],
            -45.0,
            1,
            &["Category number 1"],
        ),
        columns("names 18", WORD, 8).read([63.76, 47.1, 673.0, 290.88], -45.0, 1, &[WORD]),
        columns("names 19", WORD, 10).read([71.74, 47.1, 673.0, 290.88], -45.0, 1, &[WORD]),
        columns("turns 2", WORD, 34).read([94.26, 47.1, 673.0, 290.88], -45.0, 1, &[WORD]),
        columns("turns 3", WORD, 36).read([61.92, 47.1, 673.0, 276.05], -90.0, 1, &[WORD]),
        columns("turns 6", WORD, 44).read([61.92, 47.1, 673.0, 276.05], -90.0, 1, &[WORD]),
        columns("turns 7", WORD, 60).read([98.32, 47.1, 669.69, 290.88], -45.0, 2, &[WORD]),
        columns("turns 14", WORD, 17).sized(20).read(
            [141.51, 53.2, 673.0, 219.27],
            -45.0,
            1,
            &[WORD],
        ),
        columns("turns 16", WORD, 30).sized(20).read(
            [149.64, 53.2, 666.37, 219.27],
            -45.0,
            2,
            &[WORD],
        ),
    ]);
}

#[test]
fn a_stated_step_is_kept() {
    check(&[
        columns("turns 31", WORD, 20).skipping(1).read(
            [87.69, 47.1, 673.0, 290.88],
            -45.0,
            1,
            &[WORD],
        ),
        columns("turns 32", WORD, 20).skipping(2).read(
            [87.69, 47.1, 673.0, 290.88],
            -45.0,
            2,
            &[WORD],
        ),
        columns("turns 33", WORD, 20).skipping(4).read(
            [71.1, 47.1, 648.9, 343.95],
            0.0,
            4,
            &[WORD],
        ),
        columns("turns 35", SEVEN, 20).skipping(2).read(
            [61.92, 47.1, 662.33, 319.54],
            0.0,
            2,
            &["The first long", "name of", "category 1"],
        ),
        columns("turns 36", "#", 200).skipping(1).read(
            [61.92, 47.1, 673.0, 340.94],
            -90.0,
            1,
            &["1"],
        ),
    ]);
}

#[test]
fn a_stated_turn_leaves_out_what_does_not_stand_apart() {
    check(&[
        columns("turns 37", WORD, 8)
            .stated(0)
            .read([61.92, 47.1, 672.82, 343.95], 0.0, 2, &[WORD]),
        columns("turns 39", WORD, 30).stated(0).read(
            [76.42, 47.1, 643.58, 343.95],
            0.0,
            5,
            &[WORD],
        ),
        columns("low 44", WORD, 30)
            .stated(0)
            .framed(682.0, 333.0)
            .read([75.85, 47.1, 678.15, 343.95], 0.0, 4, &[WORD]),
        columns("turns 40", MONTHS, 12).stated(-5_400_000).read(
            [61.92, 47.1, 673.0, 314.92],
            -90.0,
            1,
            &["M1 2026"],
        ),
        columns("turns 41", MONTHS, 60).stated(-5_400_000).read(
            [61.92, 47.1, 673.0, 314.92],
            -90.0,
            2,
            &["M1 2026"],
        ),
        columns("turns 44", MONTHS, 96).stated(-2_700_000).read(
            [69.25, 47.1, 667.69, 318.37],
            -45.0,
            3,
            &["M1 2026"],
        ),
        columns("turns 46", MONTHS, 60).stated(2_700_000).read(
            [61.92, 47.1, 649.16, 318.37],
            45.0,
            2,
            &["M1 2026"],
        ),
        columns("low 58", WORD, 10)
            .stated(-5_400_000)
            .framed(648.0, 140.0)
            .read(
                [61.92, 47.1, 673.0, 107.97],
                -90.0,
                1,
                &["Internationali", "zation"],
            ),
    ]);
}

#[test]
fn turned_names_end_where_half_of_the_chart_does() {
    check(&[
        columns("turns 25", WORD, 10).framed(648.0, 140.0).read(
            [61.92, 47.1, 673.0, 109.32],
            -45.0,
            1,
            &["Internationaliza…"],
        ),
        columns("low 5", WORD, 10).framed(648.0, 146.0).read(
            [62.67, 47.1, 673.0, 112.95],
            -45.0,
            1,
            &["Internationalizat…"],
        ),
        columns("low 7", WORD, 10).framed(648.0, 160.0).read(
            [71.74, 47.1, 673.0, 117.88],
            -45.0,
            1,
            &[WORD],
        ),
        columns("low 12", WORD, 40).framed(648.0, 120.0).read(
            [61.92, 47.1, 673.0, 102.6],
            -90.0,
            1,
            &["Internatio…"],
        ),
        columns("low 18", WORD, 10)
            .sized(20)
            .framed(648.0, 240.0)
            .read([89.9, 53.2, 673.0, 164.75], -45.0, 1, &["International…"]),
        columns("low 31", SEVEN, 20).framed(648.0, 180.0).read(
            [94.05, 47.1, 673.0, 131.52],
            -45.0,
            1,
            &["The first long name of…"],
        ),
        columns("low 30", SEVEN, 20).framed(648.0, 170.0).read(
            [86.57, 47.1, 673.0, 129.0],
            -45.0,
            1,
            &["The first long name…"],
        ),
    ]);
}

#[test]
fn names_on_the_ticks_over_the_plot_and_from_the_right_take_their_ends() {
    check(&[
        Slide {
            on_ticks: true,
            ..columns("low 59", WORD, 8)
        }
        .read([103.64, 47.1, 664.37, 290.88], -45.0, 1, &[WORD]),
        Slide {
            on_ticks: true,
            ..columns("low 60", THREE, 10)
        }
        .read(
            [66.77, 47.1, 650.69, 331.74],
            0.0,
            1,
            &["Category", "number 1"],
        ),
        Slide {
            over: true,
            ..columns("turns 61", WORD, 10)
        }
        .read([71.74, 114.12, 673.0, 357.9], -45.0, 1, &[WORD]),
        Slide {
            over: true,
            ..columns("turns 62", MONTHS, 48)
        }
        .read([61.92, 90.08, 673.0, 357.9], -90.0, 1, &["M1 2026"]),
        Slide {
            reversed: true,
            ..columns("region 28", WORD, 10)
        }
        .read([135.54, 47.1, 632.47, 290.88], -45.0, 1, &[WORD]),
        Slide {
            reversed: true,
            ..columns("region 29", WORD, 60)
        }
        .read([108.96, 47.1, 658.08, 290.88], -45.0, 2, &[WORD]),
    ]);
}
