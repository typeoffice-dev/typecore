//! The plots and the axis titles of 3D charts as PowerPoint 16.114 for Mac placed them on the
//! slides of `testing/powerpoint-probes/chart-3d`, `rooms`: the picture each plot is drawn as, and
//! the glyph boxes of the titles.

use typecore_font::text_measurer::{FaceExtents, FontStyle, TextMeasurer};
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartData, ChartGrouping, ChartType, ChartView3d, CrossBetween,
};
use typecore_model::schema::a;

use super::probe::ProbeFaces;
use crate::chart::layout::chart_layout;
use crate::chart::rig::{Rig, body, chart_data, series};
use crate::chart::scale::Rect;

/// The slides' chart frame, pt.
pub(super) const FRAME: (f64, f64, f64, f64) = (36.0, 36.0, 648.0, 333.0);
pub(super) const PX: f64 = 4.0 / 3.0;

/// The advances of the letters the slides use, in thousandths of the em, in Calibri and Arial.
const ADVANCES: [(char, f64, f64); 34] = [
    (' ', 226.0, 278.0),
    ('0', 507.0, 556.0),
    ('1', 507.0, 556.0),
    ('2', 507.0, 556.0),
    ('3', 507.0, 556.0),
    ('4', 507.0, 556.0),
    ('5', 507.0, 556.0),
    ('6', 507.0, 556.0),
    ('7', 507.0, 556.0),
    ('8', 507.0, 556.0),
    ('9', 507.0, 556.0),
    ('C', 533.0, 722.0),
    ('Q', 673.0, 778.0),
    ('R', 543.0, 722.0),
    ('S', 459.0, 667.0),
    ('T', 487.0, 611.0),
    ('V', 567.0, 667.0),
    ('a', 479.0, 556.0),
    ('c', 423.0, 500.0),
    ('d', 525.0, 556.0),
    ('e', 498.0, 556.0),
    ('f', 305.0, 278.0),
    ('g', 471.0, 556.0),
    ('h', 525.0, 556.0),
    ('i', 229.0, 222.0),
    ('l', 229.0, 222.0),
    ('n', 525.0, 556.0),
    ('o', 527.0, 556.0),
    ('r', 349.0, 333.0),
    ('s', 391.0, 500.0),
    ('t', 335.0, 278.0),
    ('u', 525.0, 556.0),
    ('w', 715.0, 722.0),
    ('y', 453.0, 500.0),
];

/// The probe faces' vertical metrics with the advances of the letters these slides use.
pub(super) struct Faces;

impl TextMeasurer for Faces {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        _: FontStyle,
        font_family: Option<&str>,
        _: Option<&str>,
    ) -> f64 {
        let em: f64 = text
            .chars()
            .map(|c| {
                let (_, calibri, arial) = ADVANCES
                    .iter()
                    .find(|(letter, ..)| *letter == c)
                    .unwrap_or_else(|| panic!("no advance for {c:?}"));
                if font_family == Some("Arial") {
                    *arial
                } else {
                    *calibri
                }
            })
            .sum();
        em / 1000.0 * font_size_pt * PX
    }

    fn get_line_height_ratio(&self, font_family: Option<&str>, ea: Option<&str>) -> f64 {
        ProbeFaces.get_line_height_ratio(font_family, ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, ea: Option<&str>) -> f64 {
        ProbeFaces.get_ascender_ratio(font_family, ea)
    }

    fn face_extents(&self, font_family: Option<&str>, ea: Option<&str>) -> Option<FaceExtents> {
        ProbeFaces.face_extents(font_family, ea)
    }
}

/// What a slide's chart is and states.
#[derive(Clone, Copy)]
pub(super) struct Slide {
    pub number: usize,
    kind: ChartType,
    grouping: ChartGrouping,
    pub series: &'static [&'static str],
    pub categories: &'static [&'static str],
    /// `c:rotX`, `c:rotY` and `c:rAngAx`.
    view: (i32, u32, bool),
    pub text: (u32, &'static str),
    offset: u32,
    pub titled: bool,
    mid_category: bool,
    across: bool,
    /// Contours: `c:surfaceChart`.
    contour: bool,
}

const TWO: &[&str] = &["S1", "S2"];
const QUARTERS: &[&str] = &["Q1", "Q2", "Q3", "Q4"];
pub(super) const LONG: &[&str] = &[
    "Category one",
    "Category two",
    "Category three",
    "Category four",
];
pub(super) const LONG_SERIES: &[&str] = &["The first series", "The second series"];

/// Two columns a category seen from `view` and named in 10 pt Calibri.
pub(super) const fn slide(number: usize, rot_x: i32, rot_y: u32) -> Slide {
    Slide {
        number,
        kind: ChartType::Bar,
        grouping: ChartGrouping::Clustered,
        series: TWO,
        categories: QUARTERS,
        view: (rot_x, rot_y, false),
        text: (10, "Calibri"),
        offset: 100,
        titled: false,
        mid_category: false,
        across: false,
        contour: false,
    }
}

/// [`slide`] with its series in rows.
pub(super) const fn rows(number: usize, rot_x: i32, rot_y: u32) -> Slide {
    Slide {
        grouping: ChartGrouping::Standard,
        ..slide(number, rot_x, rot_y)
    }
}

impl Slide {
    /// Its names in `size` pt `face`.
    pub(super) const fn sized(self, size: u32, face: &'static str) -> Self {
        let text = (size, face);
        Self { text, ..self }
    }

    /// `c:lblOffset` of its category axis.
    const fn offset(self, offset: u32) -> Self {
        Self { offset, ..self }
    }

    pub(super) const fn named(self, categories: &'static [&'static str]) -> Self {
        Self { categories, ..self }
    }

    pub(super) const fn of(self, series: &'static [&'static str]) -> Self {
        Self { series, ..self }
    }

    /// A title on each of its axes.
    pub(super) const fn titled(self) -> Self {
        Self {
            titled: true,
            ..self
        }
    }

    /// Bars, their values along the floor.
    const fn across(self) -> Self {
        Self {
            across: true,
            ..self
        }
    }

    /// Its series drawn as `kind`, on the ticks of the category axis or between them.
    const fn drawn(self, kind: ChartType, mid_category: bool) -> Self {
        Self {
            kind,
            mid_category,
            ..self
        }
    }

    /// Contours of a surface.
    const fn contour(self) -> Self {
        Self {
            kind: ChartType::Surface,
            contour: true,
            ..self
        }
    }

    /// Its axes at right angles.
    const fn squared(self) -> Self {
        let (rot_x, rot_y, _) = self.view;
        Self {
            view: (rot_x, rot_y, true),
            ..self
        }
    }
}

/// The chart of `slide`, its texts stated by `text`.
pub(super) fn chart<'a>(
    slide: &Slide,
    text: &'a a::TextBody,
    title: &'a a::TextBody,
) -> ChartData<'a> {
    let named = |name: &str| {
        let mut one = series(&vec![40.0; slide.categories.len()], "E04040");
        one.name = Some(name.to_owned());
        one
    };
    let axis = |title_text: &str| ChartAxis {
        text_properties: Some(text),
        title: slide.titled.then(|| title_text.to_owned()),
        title_text_properties: Some(title),
        delete: Some(false),
        ..ChartAxis::default()
    };
    let mut data = chart_data(slide.kind, slide.series.iter().map(|n| named(n)).collect());
    data.categories = slide.categories.iter().map(|&c| c.to_owned()).collect();
    data.three_d = !slide.contour;
    data.grouping = Some(slide.grouping);
    data.bar_direction = slide.across.then_some(BarDirection::Bar);
    let (rotation_x, rotation_y, right_angle) = slide.view;
    data.view_3d = Some(ChartView3d {
        rotation_x: Some(rotation_x),
        rotation_y: Some(rotation_y),
        right_angle_axes: Some(right_angle),
        perspective: Some(0),
        ..ChartView3d::default()
    });
    data.category_axis = Some(ChartAxis {
        label_offset: Some(slide.offset),
        ..axis("Category title")
    });
    data.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(40.0),
        major_unit: Some(10.0),
        cross_between: Some(if slide.mid_category {
            CrossBetween::MidCat
        } else {
            CrossBetween::Between
        }),
        ..axis("Value title")
    });
    data.series_axis = Some(axis("Series title"));
    data
}

/// A text body whose paragraphs state `size` and `face`.
pub(super) fn stated(size: u32, face: &str) -> a::TextBody {
    body(&format!(
        r#"<a:txBody><a:bodyPr/><a:p><a:pPr><a:defRPr sz="{}" b="0"><a:latin typeface="{face}"/></a:defRPr></a:pPr><a:endParaRPr/></a:p></a:txBody>"#,
        size * 100
    ))
}

/// The slide's plot and the boxes of the titles of the axes up it, along its foot and into its
/// depth.
fn laid_out(slide: &Slide) -> (Rect, [Option<Rect>; 3]) {
    let (size, face) = slide.text;
    let (text, title) = (stated(size, face), stated(10, "Arial"));
    let data = chart(slide, &text, &title);
    Rig::default().with_text(&data, &Faces, None, |chart| {
        let layout = chart_layout(chart, FRAME.2 * PX, FRAME.3 * PX).expect("a layout");
        (
            layout.plot,
            [
                layout.left_title,
                layout.bottom_title,
                layout.receding_title,
            ],
        )
    })
}

/// The box's left, top, right and bottom on the slide, pt.
fn on_slide(at: Rect) -> [f64; 4] {
    [
        at.x / PX + FRAME.0,
        at.y / PX + FRAME.1,
        (at.x + at.w) / PX + FRAME.0,
        (at.y + at.h) / PX + FRAME.1,
    ]
}

/// PowerPoint states positions on a grid of 0.24 pt, and lays a name out up to 0.4 pt narrower or
/// wider than its letters' advances add up to.
pub(super) const WITHIN: f64 = 0.6;

fn compare(what: &str, got: [f64; 4], want: [f64; 4], misses: &mut Vec<String>) {
    if got.iter().zip(want).any(|(g, w)| (g - w).abs() > WITHIN) {
        misses.push(format!("{what}: {got:.2?}, PowerPoint {want:.2?}"));
    }
}

#[test]
fn a_box_stands_in_the_room_its_turned_axes_leave() {
    let points = |number, kind, mid_category| {
        let five = &["C1", "C2", "C3", "C4", "C5"];
        rows(number, 20, 30)
            .drawn(kind, mid_category)
            .named(five)
            .of(&["S1", "S2", "S3"])
    };
    let slides = [
        // Names under the axis along the floor, and beside it on either side.
        (slide(1, 30, 51), [61.68, 47.04, 673.2, 344.16]),
        (slide(4, 30, 54), [64.8, 47.04, 673.2, 358.08]),
        (slide(92, 30, 90), [46.8, 47.04, 655.2, 358.08]),
        (slide(12, 30, 50).named(LONG), [61.68, 47.04, 673.2, 331.92]),
        (
            slide(16, 30, 60).named(LONG),
            [113.76, 47.04, 673.2, 358.08],
        ),
        (
            slide(17, 30, 300).named(LONG),
            [61.68, 47.04, 606.24, 358.08],
        ),
        // Larger names, another face, and names nearer and farther.
        (
            slide(18, 30, 40).sized(18, "Calibri"),
            [77.28, 51.84, 673.2, 329.28],
        ),
        (
            slide(19, 30, 60).sized(18, "Calibri"),
            [79.2, 51.84, 673.2, 353.04],
        ),
        (
            slide(20, 30, 300).sized(18, "Calibri"),
            [77.28, 51.84, 640.8, 353.04],
        ),
        (
            slide(22, 30, 40).sized(18, "Arial"),
            [78.0, 50.88, 673.2, 331.68],
        ),
        (
            slide(23, 30, 60).sized(18, "Arial"),
            [80.88, 50.88, 673.2, 354.0],
        ),
        (slide(98, 30, 75).offset(0), [61.68, 47.04, 673.2, 358.08]),
        (slide(99, 30, 75).offset(300), [70.8, 47.04, 673.2, 358.08]),
        // The series' names, under the axis into the depth and beside it.
        (
            rows(32, 20, 20).of(LONG_SERIES),
            [61.68, 47.04, 599.52, 344.16],
        ),
        (
            rows(33, 20, 70).of(LONG_SERIES),
            [64.8, 47.04, 673.2, 344.4],
        ),
        (
            rows(34, 20, 200).of(LONG_SERIES),
            [46.8, 47.04, 599.52, 344.16],
        ),
        (
            rows(35, 20, 340).of(LONG_SERIES),
            [120.48, 47.04, 673.2, 344.16],
        ),
        (
            rows(36, 20, 20).sized(18, "Calibri"),
            [77.28, 51.84, 649.2, 329.28],
        ),
        // Titles beyond the names.
        (rows(41, 20, 20).titled(), [82.32, 47.04, 603.12, 323.52]),
        (rows(42, 20, 70).titled(), [135.6, 47.04, 673.2, 323.76]),
        (rows(43, 20, 110).titled(), [46.8, 47.04, 584.4, 323.76]),
        (rows(44, 20, 200).titled(), [46.8, 47.04, 603.12, 323.52]),
        (rows(45, 20, 290).titled(), [82.32, 47.04, 584.4, 323.76]),
        (rows(46, 20, 340).titled(), [116.88, 47.04, 673.2, 323.52]),
        (rows(75, 20, 160).titled(), [116.88, 47.04, 658.56, 323.52]),
        // Names at the axes' ends.
        (
            points(56, ChartType::Line, false),
            [61.68, 47.04, 673.2, 344.16],
        ),
        (
            points(57, ChartType::Line, true),
            [61.68, 47.04, 667.92, 344.16],
        ),
        (
            points(52, ChartType::Surface, true),
            [61.68, 47.04, 667.92, 344.16],
        ),
        // Bars, whose values run along the floor.
        (slide(63, 20, 30).across(), [63.36, 46.8, 668.16, 344.16]),
        (
            slide(48, 20, 200).across().titled(),
            [49.44, 46.8, 658.56, 323.52],
        ),
        // Seen from straight above, the value axis looked at along its length.
        (rows(70, 90, 20), [46.8, 46.8, 661.92, 333.84]),
        (rows(71, 90, 70), [64.8, 47.04, 673.2, 344.4]),
        (rows(72, 90, 200), [46.8, 46.8, 661.92, 333.84]),
        // Contours, seen from there too, their value axis's names on its left (`kinds` slide 11).
        (
            rows(11, 90, 0).of(&["R1", "R2", "R3", "R4"]).contour(),
            [61.68, 47.04, 660.96, 344.16],
        ),
        // Seen from below, whose floor axes draw nothing and keep their rooms.
        (rows(74, -20, 70), [64.8, 47.04, 673.2, 344.4]),
    ];
    let mut misses = Vec::new();
    for (slide, plot) in slides {
        let got = on_slide(laid_out(&slide).0);
        compare(&format!("slide {}", slide.number), got, plot, &mut misses);
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn a_turned_axis_carries_its_title_along() {
    // The glyph boxes of the titles of the axis up the box, along its floor and into its depth.
    let slides = [
        (
            rows(41, 20, 20).titled(),
            [
                Some([79.71, 172.09, 90.88, 216.0]),
                Some([278.14, 341.11, 337.05, 352.28]),
                Some([591.97, 280.63, 638.65, 291.8]),
            ],
        ),
        (
            rows(42, 20, 70).titled(),
            [
                Some([169.88, 115.69, 181.05, 159.6]),
                Some([171.49, 255.91, 230.4, 267.08]),
                Some([442.8, 341.11, 489.48, 352.28]),
            ],
        ),
        (
            rows(43, 20, 110).titled(),
            [
                Some([538.53, 115.69, 549.7, 159.6]),
                Some([489.6, 255.91, 548.51, 267.08]),
                Some([230.52, 341.11, 277.2, 352.28]),
            ],
        ),
        (
            rows(46, 20, 340).titled(),
            [
                Some([88.71, 153.85, 99.88, 197.76]),
                Some([401.98, 341.11, 460.89, 352.28]),
                Some([90.36, 279.43, 137.04, 290.6]),
            ],
        ),
        (
            rows(47, 15, 20).titled().squared(),
            [
                Some([49.86, 192.25, 61.03, 236.16]),
                Some([274.95, 323.59, 333.86, 334.76]),
                Some([620.62, 267.91, 667.3, 279.08]),
            ],
        ),
    ];
    let mut misses = Vec::new();
    for (slide, boxes) in slides {
        let (_, titles) = laid_out(&slide);
        for ((name, title), glyphs) in ["up", "along", "into"].iter().zip(titles).zip(boxes) {
            let what = format!("slide {} {name}", slide.number);
            let (Some(title), Some(glyphs)) = (title, glyphs) else {
                misses.push(format!("{what}: no title"));
                continue;
            };
            let got = on_slide(title);
            let middle = |a: f64, b: f64| f64::midpoint(a, b);
            let off = (
                middle(got[0], got[2]) - middle(glyphs[0], glyphs[2]),
                middle(got[1], got[3]) - middle(glyphs[1], glyphs[3]),
            );
            if off.0.abs() > 1.0 || off.1.abs() > 1.0 {
                misses.push(format!("{what}: off by {off:.2?}"));
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
