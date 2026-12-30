//! SlideGlance 1's tests of drawing trendlines.

use typecore_color::Rgb;
use typecore_draw::{Item, LineCap};
use typecore_model::chart::{
    ChartData, ChartTrendline, ChartTrendlineLabel, NumberFormat, ShapeLook, TrendlineType,
};

use super::{Fitted, MAX_TRENDLINES, trendline_extent, trendlines};
use crate::chart::rig::{Drawn, Rig, body, line, near, paths, runs};

const FRAME: (f64, f64) = (400.0, 300.0);
/// The frame and a plot that shows whatever the tests draw.
const BOXES: ((f64, f64), (f64, f64, f64, f64)) = (FRAME, (-1e4, -1e4, 2e4, 2e4));

fn linear<'a>() -> ChartTrendline<'a> {
    ChartTrendline {
        trendline_type: TrendlineType::Linear,
        ..ChartTrendline::default()
    }
}

/// A category series' points: category numbers from 1.
fn categories(values: &[f64]) -> Vec<(f64, f64)> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| ((i + 1) as f64, *v))
        .collect()
}

/// `tls` drawn over `points`, ten px a category, the value as y.
fn render(tls: &[ChartTrendline<'_>], points: &[(f64, f64)]) -> Vec<Item> {
    Rig::default().with_fonts(&ChartData::default(), |chart| {
        let fitted = Fitted::along(points);
        trendlines(chart, tls, fitted, BOXES, &mut |x, y| (x * 10.0, y)).expect("trendlines")
    })
}

fn texts(items: &[Item]) -> Vec<String> {
    runs(items).into_iter().map(|r| r.text).collect()
}

#[test]
fn no_trendline_draws_nothing() {
    assert!(render(&[], &categories(&[1.0, 2.0, 3.0])).is_empty());
}

/// An unstated extent spans exactly the data, categories 1 to 4.
#[test]
fn a_linear_trendline_is_one_line_over_the_data() {
    let lines = paths(&render(&[linear()], &categories(&[1.0, 2.0, 3.0, 4.0])));
    assert_eq!(lines.len(), 1);
    let l = &lines[0];
    assert!(
        near(l.points[0].0, 10.0, 1e-9) && near(l.points[1].0, 40.0, 1e-9),
        "{:?}",
        l.points
    );
}

/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`: under a first line style of
/// 0.5 pt the trendlines of a blue series that stated no line, a width of 3 pt, a green colour or a
/// dash and nothing else.
#[test]
fn a_trendline_leaves_what_it_does_not_state_to_the_charts_unstated_lines() {
    let drawn = |stated: Option<&str>| {
        let stated = stated.map(line);
        let tls = [ChartTrendline {
            line: stated.as_ref(),
            ..linear()
        }];
        let chart = ChartData {
            theme_line_width: Some(6_350),
            ..ChartData::default()
        };
        let items = Rig::default().with(&chart, |chart| {
            let points = categories(&[1.0, 2.0, 3.0]);
            let fitted = Fitted::along(&points);
            trendlines(chart, &tls, fitted, BOXES, &mut |x, y| (x * 10.0, y)).expect("trendlines")
        });
        paths(&items)
    };
    let look = |stated: Option<&str>| {
        let [
            Drawn {
                stroke, dash, cap, ..
            },
        ] = drawn(stated).try_into().expect("one line");
        let (colour, px) = stroke.expect("a line");
        assert_eq!(cap, Some(LineCap::Round), "{stated:?}");
        (colour.rgb, (px * 75.0).round() / 100.0, !dash.is_empty())
    };
    let (black, green) = (Rgb::new(0, 0, 0), Rgb::new(0x70, 0xAD, 0x47));
    assert_eq!(look(None), (black, 0.5, false));
    assert_eq!(look(Some(r#"<a:ln w="38100"/>"#)), (black, 3.0, false));
    let coloured = r#"<a:ln><a:solidFill><a:srgbClr val="70AD47"/></a:solidFill></a:ln>"#;
    assert_eq!(look(Some(coloured)), (green, 0.5, false));
    let dashed = r#"<a:ln><a:prstDash val="sysDash"/></a:ln>"#;
    assert_eq!(look(Some(dashed)), (black, 0.5, true));
    assert!(drawn(Some("<a:ln><a:noFill/></a:ln>")).is_empty());
}

#[test]
fn forward_and_backward_extend_the_line() {
    let tls = [ChartTrendline {
        forward: Some(2.0),
        backward: Some(1.0),
        ..linear()
    }];
    let l = &paths(&render(&tls, &categories(&[1.0, 2.0, 3.0, 4.0])))[0];
    assert!(
        near(l.points[0].0, 0.0, 1e-9) && near(l.points[1].0, 60.0, 1e-9),
        "{:?}",
        l.points
    );
}

/// Category 1 is x = 1, so the forced value sits one category before the first point,
/// where the backward extension reaches.
#[test]
fn an_intercept_forces_the_line_through_x_zero() {
    let tls = [ChartTrendline {
        intercept: Some(10.0),
        backward: Some(1.0),
        ..linear()
    }];
    let l = &paths(&render(&tls, &categories(&[1.0, 2.0, 3.0, 4.0])))[0];
    assert!(
        near(l.points[0].0, 0.0, 1e-9) && near(l.points[0].1, 10.0, 1e-9),
        "{:?}",
        l.points
    );
}

/// y = 2·e^(0.5·x) over x = 1..6 is recovered exactly, which a fit over x = 0..5 would print
/// as a = 2·e^0.5; the exponent is raised.
#[test]
fn category_fits_count_categories_from_one() {
    let values: Vec<f64> = (1..=6)
        .map(|x| 2.0 * libm::exp(0.5 * f64::from(x)))
        .collect();
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::Exp,
        display_equation: Some(true),
        ..ChartTrendline::default()
    }];
    let drawn = runs(&render(&tls, &categories(&values)));
    assert!(drawn.iter().any(|r| r.text == "y = 2e"), "{drawn:?}");
    let raised = drawn
        .iter()
        .find(|r| r.text == "0.5x")
        .expect("the exponent");
    let others = drawn.iter().find(|r| r.text == "y = 2e");
    let size = others.expect("the rest of the equation").size;
    assert!(near(raised.size, size * 2.0 / 3.0, 0.01));
}

/// Categories 1 to 4 span 30 px under the test mapping, so the curve carries one vertex per
/// 2 px: 16 vertices.
#[test]
fn a_curve_is_sampled_along_its_pixel_span() {
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::Poly,
        order: Some(2),
        ..ChartTrendline::default()
    }];
    let curve = &paths(&render(&tls, &categories(&[1.0, 4.0, 9.0, 16.0])))[0];
    assert_eq!(curve.points.len(), 16);
}

#[test]
fn the_equation_and_r_squared_are_drawn_when_asked() {
    let tls = [ChartTrendline {
        display_equation: Some(true),
        display_r_squared: Some(true),
        ..linear()
    }];
    let drawn = texts(&render(&tls, &categories(&[2.0, 3.0, 4.0, 5.0])));
    assert!(drawn.iter().any(|t| t.contains("y = 1x + 1")), "{drawn:?}");
    assert!(drawn.iter().any(|t| t.contains("R² = 1")), "{drawn:?}");
}

/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/number-formats`, `places`) ended the box around both lines 6 pt
/// before the end of the curve, its middle at that height; near the bottom of the plot it stood on it.
#[test]
fn an_equation_stands_over_its_r_squared_before_the_end_of_the_curve() {
    let outline =
        line(r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#);
    let tls = [ChartTrendline {
        display_equation: Some(true),
        display_r_squared: Some(true),
        label: Some(ChartTrendlineLabel {
            look: ShapeLook {
                line: Some(&outline),
                ..ShapeLook::default()
            },
            ..ChartTrendlineLabel::default()
        }),
        ..linear()
    }];
    let points = categories(&[100.0, 120.0, 140.0, 160.0]);
    for (plot_bottom, middle) in [(300.0, Some(160.0)), (165.0, None)] {
        let boxes = (FRAME, (0.0, 0.0, 400.0, plot_bottom));
        let items = Rig::default().with_fonts(&ChartData::default(), |chart| {
            let fitted = Fitted::along(&points);
            trendlines(chart, &tls, fitted, boxes, &mut |x, y| (x * 90.0, y)).expect("trendlines")
        });
        let [equation, share] = &runs(&items)[..] else {
            panic!("two lines: {:?}", texts(&items));
        };
        assert!(equation.text.starts_with("y = 20x") && share.text == "R² = 1");
        assert!(equation.y < share.y && equation.x < share.x);
        let around = &paths(&items)[1].points;
        let ends = |of: fn(&(f64, f64)) -> f64| {
            let all = around.iter().map(of);
            let low = all.clone().fold(f64::INFINITY, f64::min);
            (low, all.fold(f64::NEG_INFINITY, f64::max))
        };
        let (_, right) = ends(|point| point.0);
        let (top, bottom) = ends(|point| point.1);
        assert!(near(right, 360.0 - 8.0, 0.01), "{right}");
        match middle {
            Some(middle) => assert!(near((top + bottom) / 2.0, middle, 0.01), "{top} {bottom}"),
            None => assert!(near(bottom, plot_bottom, 0.01), "{bottom}"),
        }
    }
}

#[test]
fn unstated_equation_flags_draw_no_text() {
    assert!(texts(&render(&[linear()], &categories(&[1.0, 2.0, 3.0, 4.0]))).is_empty());
}

/// `chart-3d` `g0` slides 4 to 6: the label's number format writes every number of the
/// equation and the R squared: `y = 0.600x + 20.000` and `R² = 0.009` under `0.000`.
#[test]
fn the_label_number_format_writes_the_equation() {
    let format = |code: &str| ChartTrendline {
        display_equation: Some(true),
        display_r_squared: Some(true),
        label: Some(ChartTrendlineLabel {
            number_format: Some(NumberFormat {
                format_code: code.to_owned(),
                ..NumberFormat::default()
            }),
            ..ChartTrendlineLabel::default()
        }),
        ..linear()
    };
    let points = categories(&[18.0, 30.0, 12.0, 26.0]);
    let joined = |code: &str| texts(&render(&[format(code)], &points)).concat();
    let fixed = joined("0.000");
    assert!(fixed.contains("y = 0.600x + 20.000"), "{fixed}");
    assert!(fixed.contains("R² = 0.009"), "{fixed}");
    let general = joined("General");
    assert!(general.contains("y = 0.6x + 20"), "{general}");
    assert!(general.contains("R² = 0.0092"), "{general}");
}

#[test]
fn a_typed_label_replaces_the_equation() {
    let forecast =
        body(r#"<a:txBody><a:bodyPr/><a:p><a:r><a:t>Forecast</a:t></a:r></a:p></a:txBody>"#);
    let tls = [ChartTrendline {
        display_equation: Some(true),
        label: Some(ChartTrendlineLabel {
            text: Some(&forecast),
            ..ChartTrendlineLabel::default()
        }),
        ..linear()
    }];
    let drawn = texts(&render(&tls, &categories(&[1.0, 2.0, 3.0, 4.0])));
    assert!(drawn.contains(&"Forecast".to_owned()) && !drawn.iter().any(|t| t.contains("y =")));
}

#[test]
fn a_moving_average_is_one_path() {
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::MovingAvg,
        period: Some(2),
        ..ChartTrendline::default()
    }];
    let drawn = paths(&render(&tls, &categories(&[1.0, 3.0, 5.0, 7.0])));
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].points.len(), 3);
}

/// A series states at most `MAX_TRENDLINES` trendlines that are drawn; the rest of a document's
/// thousand are not.
#[test]
fn a_series_draws_no_more_than_the_trendline_cap() {
    let drawn = paths(&render(
        &vec![linear(); 1_000],
        &categories(&[1.0, 2.0, 4.0]),
    ));
    assert_eq!(drawn.len(), MAX_TRENDLINES);
}

/// 10.523 ln(x) - 3.3246 over x = 1 to 8.
#[test]
fn the_extent_reaches_where_the_curve_does() {
    let values = [2.0, 3.0, 4.5, 6.0, 9.5, 13.0, 19.0, 28.0];
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::Log,
        ..ChartTrendline::default()
    }];
    let points = categories(&values);
    let (lo, hi) = trendline_extent(&tls, Fitted::along(&points)).expect("an extent");
    assert!(near(lo, -3.3246, 1e-3), "{lo}");
    assert!(near(hi, 18.558, 1e-2), "{hi}");
    assert!(trendline_extent(&[], Fitted::along(&points)).is_none());
}

/// Places 1 to 3 fitted over 1, 32 and 60, the first days of three months: a straight line in those numbers
/// joins the values 10, 41 and 69 exactly and ends at the number a half of the fourth month comes to, while
/// the equation names the numbers it was fitted over.
#[test]
fn a_fit_is_made_over_the_numbers_the_places_stand_for() {
    let starts = [1.0, 32.0, 60.0, 91.0, 121.0];
    let over = |place: f64| {
        let slot = place.floor() as usize - 1;
        starts[slot] + (place - place.floor()) * (starts[slot + 1] - starts[slot])
    };
    let tls = [ChartTrendline {
        forward: Some(0.5),
        display_equation: Some(true),
        ..linear()
    }];
    let points = [(1.0, 10.0), (2.0, 41.0), (3.0, 69.0)];
    let fitted = Fitted {
        points: &points,
        over: &over,
    };
    let items = Rig::default().with_fonts(&ChartData::default(), |chart| {
        trendlines(chart, &tls, fitted, BOXES, &mut |x, y| (x * 10.0, y)).expect("trendlines")
    });
    let line = &paths(&items)[0];
    let ends = [line.points[0], line.points[1]];
    let expected = [(10.0, 10.0), (35.0, 9.0 + 75.5)];
    for (end, expected) in ends.iter().zip(expected) {
        assert!(near(end.0, expected.0, 1e-9), "{ends:?}");
        assert!(near(end.1, expected.1, 1e-9), "{ends:?}");
    }
    assert!(texts(&items).concat().contains("y = 1x + 9"), "{items:?}");
    let (low, high) = trendline_extent(&tls, fitted).expect("an extent");
    assert!(
        near(low, 10.0, 1e-9) && near(high, 84.5, 1e-9),
        "{low} {high}"
    );
}
