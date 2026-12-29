//! SlideGlance 1's tests of markers and error bars.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{
    ChartData, ChartDataPoint, ChartErrorBars, ChartMarker, ChartSeries, ErrorBarType,
    ErrorValueType, MarkerSymbol, ShapeLook,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::{
    ErrorAmount, MarkerLook, auto_marker_pt, error_amount, error_bar, point_marker, series_marker,
    standard_deviation, standard_error,
};
use crate::chart::common::colors::automatic_color;
use crate::chart::rig::{Rig, colour, fills, hex, line, near, paths, segments};
use crate::test_support::{png, xml};

fn marker<'a>(symbol: MarkerSymbol, size: Option<u32>) -> ChartMarker<'a> {
    ChartMarker {
        symbol: Some(symbol),
        size,
        ..ChartMarker::default()
    }
}

/// A chart of `count` series under a theme whose first line style is `line_emu` wide, with
/// three accents that are not Office's.
fn chart<'a>(count: usize, line_emu: i64) -> ChartData<'a> {
    ChartData {
        series: vec![ChartSeries::default(); count],
        theme_line_width: Some(line_emu),
        theme_accents: vec![
            Rgb::new(0xAA, 0xAA, 0xAA),
            Rgb::new(0xBB, 0xBB, 0xBB),
            Rgb::new(0xCC, 0xCC, 0xCC),
        ],
        ..ChartData::default()
    }
}

/// The automatic marker of series `index` of `c` at (100, 100), or the one `stated`.
fn drawn(
    rig: &Rig,
    c: &ChartData<'_>,
    index: usize,
    stated: Option<&ChartMarker<'_>>,
) -> Vec<Item> {
    rig.with(c, |chart| {
        let look = MarkerLook::of(chart, index, &chart.series[index]);
        series_marker(chart, stated, &look, (100.0, 100.0), None).expect("a marker")
    })
}

/// Where the points of the only series vary, each takes the marker of the series in its place of as many
/// series as there are points, in one size; else every point takes that of its series.
#[test]
fn a_varied_point_takes_the_marker_of_the_series_in_its_place() {
    let mut one = chart(1, 6_350);
    one.series[0].values = vec![1.0; 11];
    one.series[0].color_stated = false;
    let looks = |c: &ChartData<'_>| -> Vec<MarkerLook> {
        Rig::default().with(c, |chart| {
            let series = &chart.series[0];
            let look = MarkerLook::of(chart, 0, series);
            (0..11).map(|i| look.at(chart, series, i)).collect()
        })
    };
    let many = chart(11, 6_350);
    let of_series: Vec<MarkerLook> = Rig::default().with(&many, |chart| {
        let look = |i: usize| MarkerLook::of(chart, i, &chart.series[i]);
        (0..11).map(look).collect()
    });
    let marks = |looks: &[MarkerLook]| -> Vec<_> {
        looks.iter().map(|look| (look.symbol, look.color)).collect()
    };
    assert_eq!(marks(&looks(&one)), marks(&of_series));
    assert!(
        looks(&one)
            .iter()
            .all(|look| look.size_pt == of_series[0].size_pt)
    );
    one.vary_colors = Some(false);
    let whole = Rig::default().with(&one, |chart| MarkerLook::of(chart, 0, &chart.series[0]));
    assert_eq!(looks(&one), vec![whole; 11]);
}

/// A point's marker takes the symbol, the size and the `c:spPr` it does not have from its series'
/// marker, and nothing of that `c:spPr` where it has one.
#[test]
fn a_points_marker_is_completed_from_that_of_its_series() {
    let fill = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="70AD47"/></a:solidFill>"#,
    );
    let outline =
        line(r#"<a:ln w="19050"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#);
    let filled = ShapeLook {
        fill: Some(Fill::Solid(&fill)),
        ..ShapeLook::default()
    };
    let outlined = ShapeLook {
        line: Some(&outline),
        ..ShapeLook::default()
    };
    let mut series = ChartSeries {
        marker: Some(ChartMarker {
            look: Some(filled),
            ..marker(MarkerSymbol::Circle, Some(9))
        }),
        ..ChartSeries::default()
    };
    let own = |size, look| ChartMarker {
        size,
        look,
        ..ChartMarker::default()
    };
    series.data_points = [own(Some(14), None), own(None, Some(outlined))]
        .into_iter()
        .zip(1..)
        .map(|(marker, idx)| ChartDataPoint {
            idx,
            marker: Some(marker),
            ..ChartDataPoint::default()
        })
        .collect();
    let circle = |size, look| ChartMarker {
        look: Some(look),
        ..marker(MarkerSymbol::Circle, Some(size))
    };
    let drawn = [0, 1, 2].map(|i| point_marker(&series, i).expect("a marker"));
    assert_eq!(
        drawn,
        [circle(9, filled), circle(14, filled), circle(9, outlined)]
    );
}

#[test]
fn automatic_symbols_run_in_powerpoints_order_and_wrap() {
    let c = chart(11, 6_350);
    let symbols: Vec<MarkerSymbol> = Rig::default().with(&c, |chart| {
        (0..11)
            .map(|i| MarkerLook::of(chart, i, &chart.series[i]).symbol)
            .collect()
    });
    assert_eq!(
        symbols,
        [
            MarkerSymbol::Diamond,
            MarkerSymbol::Square,
            MarkerSymbol::Triangle,
            MarkerSymbol::X,
            MarkerSymbol::Star,
            MarkerSymbol::Circle,
            MarkerSymbol::Plus,
            MarkerSymbol::Dot,
            MarkerSymbol::Dash,
            MarkerSymbol::Diamond,
            MarkerSymbol::Square,
        ]
    );
}

/// Measured: 3.84, 5.88, 6.84 and 9.12 pt on 0.75, 1.5, 2.25 and 3 pt lines; 7.98 pt halfway
/// between the last two; 23.04 pt on 10 pt lines and no wider past them. Unstated lines
/// three times a 1 pt first style are 3 pt, so a 9.12 pt square, 12.16 px across; a stated
/// 6 pt line gives a 15 pt marker (20 px), style 9's 5 pt line a 12.96 pt one (17.28 px).
#[test]
fn automatic_size_follows_the_series_line_width() {
    for (line_pt, want, tolerance) in [
        (0.5, 3.84, 1e-9),
        (0.75, 3.84, 1e-9),
        (1.5, 5.88, 1e-9),
        (2.25, 6.84, 1e-9),
        (2.625, 7.98, 0.01),
        (3.0, 9.12, 1e-9),
        (3.75, 9.96, 1e-9),
        (6.0, 15.0, 1e-9),
        (12.0, 23.04, 1e-9),
    ] {
        assert!(near(auto_marker_pt(line_pt), want, tolerance), "{line_pt}");
    }
    let width = |c: &ChartData<'_>| fills(&drawn(&Rig::default(), c, 1, None))[0].bounds.width;
    assert!(near(width(&chart(2, 12_700)), 12.16, 0.01));
    let six = line(r#"<a:ln w="76200"/>"#);
    let mut stated = chart(2, 12_700);
    stated.series[1].look.line = Some(&six);
    assert!(near(width(&stated), 20.0, 0.01));
    let mut styled = chart(2, 12_700);
    styled.style = Some(9);
    assert!(near(width(&styled), 17.28, 0.01));
}

/// The flat and outlined styles fill an automatic marker, rows 17 to 24 outline it hollow,
/// and rows 25 to 32 and 41 to 48 hide it; a stated symbol is drawn under every style, and
/// a stated fill fills a marker a hollow style leaves open.
#[test]
fn the_style_row_fills_outlines_or_hides_automatic_markers() {
    let styled = |style: Option<u32>| {
        let mut c = chart(2, 9_525);
        c.style = style;
        c
    };
    let colour_of = |style: Option<u32>| {
        let c = automatic_color(&styled(style), 1, 2);
        format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b)
    };
    for style in [
        None,
        Some(1),
        Some(8),
        Some(9),
        Some(16),
        Some(33),
        Some(40),
    ] {
        let items = drawn(&Rig::default(), &styled(style), 1, None);
        assert!(
            fills(&items).iter().any(|d| hex(d) == colour_of(style)),
            "{style:?}"
        );
    }
    for style in [17, 20, 24] {
        let items = drawn(&Rig::default(), &styled(Some(style)), 1, None);
        let all = paths(&items);
        assert!(all.iter().all(|d| d.fill.is_none()), "{style}");
        let want = colour(&colour_of(Some(style))).rgb;
        assert!(
            all.iter()
                .any(|d| d.stroke.is_some_and(|(c, _)| c.rgb == want)),
            "{style}"
        );
    }
    for style in [25, 26, 32, 41, 48] {
        assert!(
            drawn(&Rig::default(), &styled(Some(style)), 1, None).is_empty(),
            "{style}"
        );
    }
    let circle = marker(MarkerSymbol::Circle, None);
    assert!(
        paths(&drawn(&Rig::default(), &styled(Some(26)), 1, Some(&circle)))
            .iter()
            .any(|d| d.curved)
    );
    let blue = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="123456"/></a:solidFill>"#,
    );
    let mut filled = marker(MarkerSymbol::Circle, None);
    filled.look = Some(ShapeLook {
        fill: Some(Fill::Solid(&blue)),
        ..ShapeLook::default()
    });
    assert!(
        fills(&drawn(&Rig::default(), &styled(Some(17)), 1, Some(&filled)))
            .iter()
            .any(|d| hex(d) == "123456")
    );
}

/// The second of three series: accent 2, outlined in it as wide as the chart's unstated
/// lines (1.33 px under a 1 pt style); a stated symbol and size stating no fill keep that
/// colour too.
#[test]
fn an_unstated_marker_takes_the_automatic_colour_and_outline() {
    let items = drawn(&Rig::default(), &chart(3, 12_700), 1, None);
    let square = &fills(&items)[0];
    assert_eq!(hex(square), "BBBBBB");
    let (stroke, width) = square.stroke.expect("an outline");
    assert_eq!(stroke.rgb, Rgb::new(0xBB, 0xBB, 0xBB));
    assert!(near(width, 1.33, 0.01));
    let circle = marker(MarkerSymbol::Circle, Some(9));
    let items = drawn(&Rig::default(), &chart(3, 12_700), 2, Some(&circle));
    let disc = &fills(&items)[0];
    assert!(disc.curved && hex(disc) == "CCCCCC");
    assert!(near(disc.bounds.width, 12.0, 0.01));
}

/// 6.84 pt is 9.12 px: half 4.56. The star is an x and an upright; the dot a bar a fifth as
/// tall as it is wide from the point to half the width on its right; the dash the same bar
/// the full width.
#[test]
fn the_star_dot_and_dash_take_powerpoints_shapes() {
    let c = chart(9, 9_525);
    let star = paths(&drawn(&Rig::default(), &c, 4, None));
    // One path of three strokes, each a move and a line.
    let points: Vec<(f64, f64)> = star.iter().flat_map(|d| d.points.clone()).collect();
    assert_eq!(points.len(), 6, "{points:?}");
    let strokes: Vec<_> = points.chunks(2).collect();
    assert!(
        strokes.iter().any(|s| near(s[0].0, 100.0, 0.01)
            && near(s[0].1, 95.44, 0.01)
            && near(s[1].1, 104.56, 0.01)),
        "{points:?}"
    );
    let dot = fills(&drawn(&Rig::default(), &c, 7, None))[0].bounds;
    assert!(
        near(dot.x, 100.0, 0.01)
            && near(dot.y, 99.09, 0.01)
            && near(dot.width, 4.56, 0.01)
            && near(dot.height, 1.82, 0.01),
        "{dot:?}"
    );
    let dash = fills(&drawn(&Rig::default(), &c, 8, None))[0].bounds;
    assert!(
        near(dash.x, 95.44, 0.01) && near(dash.width, 9.12, 0.01) && near(dash.height, 1.82, 0.01),
        "{dash:?}"
    );
}

/// PowerPoint 16.113 for Mac: idx 2, 0, 1 drew a triangle in accent 3, a diamond in accent 1
/// and a square in accent 2; idx 5, 7 and 9 a circle, a dot and a diamond. With no index
/// stated the place in the list decides.
#[test]
fn a_stated_series_index_picks_the_symbol_and_colour() {
    let mut c = chart(3, 9_525);
    for (s, idx) in c.series.iter_mut().zip([2, 0, 1]) {
        s.index = Some(idx);
    }
    let looks = |c: &ChartData<'_>| -> Vec<(MarkerSymbol, ResolvedColor)> {
        Rig::default().with(c, |chart| {
            (0..3)
                .map(|i| {
                    let look = MarkerLook::of(chart, i, &chart.series[i]);
                    (look.symbol, look.color)
                })
                .collect()
        })
    };
    let accent = |v: u8| ResolvedColor::opaque(Rgb::new(v, v, v));
    assert_eq!(
        looks(&c),
        [
            (MarkerSymbol::Triangle, accent(0xCC)),
            (MarkerSymbol::Diamond, accent(0xAA)),
            (MarkerSymbol::Square, accent(0xBB))
        ]
    );
    for (s, idx) in c.series.iter_mut().zip([5, 7, 9]) {
        s.index = Some(idx);
    }
    let symbols: Vec<MarkerSymbol> = looks(&c).into_iter().map(|l| l.0).collect();
    assert_eq!(
        symbols,
        [
            MarkerSymbol::Circle,
            MarkerSymbol::Dot,
            MarkerSymbol::Diamond
        ]
    );
    assert_eq!(looks(&chart(3, 9_525))[2].0, MarkerSymbol::Triangle);
}

#[test]
fn a_legend_key_caps_the_marker() {
    let c = chart(2, 12_700);
    let items = Rig::default().with(&c, |chart| {
        let look = MarkerLook::of(chart, 1, &ChartSeries::default());
        series_marker(chart, None, &look, (0.0, 0.0), Some(6.0)).expect("a marker")
    });
    assert!(near(fills(&items)[0].bounds.width, 8.0, 0.01));
}

/// A picture marker draws its picture size pixels across, a hostile size held to the
/// schema's 72.
#[test]
fn a_picture_marker_draws_its_picture_size_pixels_across() {
    let fill = xml::<a::BlipFillProperties>(
        r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
    );
    let rig = Rig::with_picture(png(32, 32, 8, 2, None));
    let mut picture = marker(MarkerSymbol::Picture, Some(20));
    picture.look = Some(ShapeLook {
        fill: Some(Fill::Picture(&fill)),
        ..ShapeLook::default()
    });
    let at = |m: &ChartMarker<'_>| {
        let items = rig.with(&ChartData::default(), |chart| {
            let look = MarkerLook::of(chart, 0, &ChartSeries::default());
            series_marker(chart, Some(m), &look, (100.0, 50.0), None).expect("a marker")
        });
        paths(&items)
            .into_iter()
            .find(|d| d.pattern)
            .map(|d| d.bounds)
            .expect("a picture")
    };
    let b = at(&picture);
    assert!(near(b.x, 90.0, 1e-9) && near(b.y, 40.0, 1e-9) && near(b.width, 20.0, 1e-9));
    picture.size = Some(u32::MAX);
    assert!(near(at(&picture).width, 72.0, 1e-9));
}

#[test]
fn error_amounts_read_their_value_type() {
    let fixed = ChartErrorBars {
        value_type: Some(ErrorValueType::FixedValue),
        value: Some(2.0),
        ..ChartErrorBars::default()
    };
    assert_eq!(
        error_amount(&fixed, &[10.0, 20.0], 0),
        ErrorAmount {
            plus: 2.0,
            minus: 2.0
        }
    );
    let percent = ChartErrorBars {
        value_type: Some(ErrorValueType::Percentage),
        value: Some(10.0),
        ..ChartErrorBars::default()
    };
    assert_eq!(error_amount(&percent, &[50.0], 0).plus, 5.0);
    let custom = ChartErrorBars {
        value_type: Some(ErrorValueType::Custom),
        plus: vec![1.0, 2.0],
        minus: vec![3.0, 4.0],
        ..ChartErrorBars::default()
    };
    assert_eq!(
        error_amount(&custom, &[10.0, 20.0], 1),
        ErrorAmount {
            plus: 2.0,
            minus: 4.0
        }
    );
    let plus_only = ChartErrorBars {
        bar_type: Some(ErrorBarType::Plus),
        value_type: Some(ErrorValueType::FixedValue),
        value: Some(3.0),
        ..ChartErrorBars::default()
    };
    assert_eq!(
        error_amount(&plus_only, &[10.0], 0),
        ErrorAmount {
            plus: 3.0,
            minus: 0.0
        }
    );
}

#[test]
fn standard_deviation_and_error_read_the_series() {
    let values = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
    assert!(near(standard_deviation(&values), 2.0, 1e-9));
    assert!(near(standard_error(&values), 2.0 / 8f64.sqrt(), 1e-9));
}

#[test]
fn an_error_bar_draws_caps_unless_suppressed() {
    let bars = |bars: &ChartErrorBars<'_>| {
        Rig::default().with(&ChartData::default(), |chart| {
            segments(&error_bar(chart, bars, (10.0, 50.0), 40.0, 60.0).expect("a bar")).len()
        })
    };
    assert_eq!(bars(&ChartErrorBars::default()), 4);
    assert_eq!(
        bars(&ChartErrorBars {
            no_end_cap: Some(true),
            ..ChartErrorBars::default()
        }),
        2
    );
}
