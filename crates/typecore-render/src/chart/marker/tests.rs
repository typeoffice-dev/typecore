//! SlideGlance 1's tests of markers.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{
    ChartData, ChartDataPoint, ChartMarker, ChartSeries, MarkerSymbol, ShapeLook,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::{Marker, MarkerLook, auto_marker_pt, point_marker};
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::rig::{Rig, dealt, fills, hex, line, near, paths, unstate};
use crate::test_support::xml;

mod pictures;

fn marker<'a>(symbol: MarkerSymbol, size: Option<u32>) -> ChartMarker<'a> {
    ChartMarker {
        symbol: Some(symbol),
        size,
        ..ChartMarker::default()
    }
}

/// A chart of `count` series under a theme of three accents that are not Office's.
fn chart<'a>(count: usize) -> ChartData<'a> {
    dealt(ChartData {
        series: vec![ChartSeries::default(); count],
        theme_accents: vec![
            Rgb::new(0xAA, 0xAA, 0xAA),
            Rgb::new(0xBB, 0xBB, 0xBB),
            Rgb::new(0xCC, 0xCC, 0xCC),
        ],
        ..ChartData::default()
    })
}

/// What `read` finds of the automatic marker of series `index` of `c`, or of the one `stated`.
fn of_marker<T>(
    rig: &Rig,
    c: &ChartData<'_>,
    index: usize,
    stated: Option<&ChartMarker<'_>>,
    read: impl FnOnce(&Chart<'_, '_>, Marker) -> T,
) -> T {
    rig.with(c, |chart| {
        let look = MarkerLook::of(chart, index, &chart.series[index]);
        read(chart, Marker::of(chart, stated, &look).expect("a marker"))
    })
}

/// The automatic marker of series `index` of `c` at (100, 100), or the one `stated`.
fn drawn(
    rig: &Rig,
    c: &ChartData<'_>,
    index: usize,
    stated: Option<&ChartMarker<'_>>,
) -> Vec<Item> {
    of_marker(rig, c, index, stated, |chart, marker| {
        marker.drawn(chart, (100.0, 100.0)).expect("a marker")
    })
}

/// Where the points of the only series vary, each takes the marker of the series in its place of as many
/// series as there are points, in one size; else every point takes that of its series.
#[test]
fn a_varied_point_takes_the_marker_of_the_series_in_its_place() {
    let mut one = chart(1);
    one.series[0].values = vec![1.0; 11];
    unstate(&mut one.series[0]);
    let looks = |c: &ChartData<'_>| -> Vec<MarkerLook> {
        Rig::default().with(c, |chart| {
            let series = &chart.series[0];
            let look = MarkerLook::of(chart, 0, series);
            (0..11).map(|i| look.at(chart, series, i)).collect()
        })
    };
    let many = chart(11);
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
    let c = chart(11);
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

/// The sizes PowerPoint for Mac drew on lines of each width, 16.113 but the widths of 2.5 and 3.5 pt and of
/// none, which 16.114 drew. Unstated lines three times a 1 pt first style are 3 pt wide, so their markers 9
/// pt; one that states 6 pt has markers of 15 pt, and style 9's 5 pt lines have ones of 13 pt.
#[test]
fn automatic_size_follows_the_series_line_width() {
    for (line_pt, want) in [
        (0.0, 3.0),
        (0.75, 4.0),
        (1.25, 5.0),
        (1.5, 6.0),
        (2.25, 7.0),
        (2.5, 8.0),
        (3.0, 9.0),
        (3.5, 10.0),
        (3.75, 10.0),
        (4.5, 12.0),
        (5.0, 13.0),
        (6.0, 15.0),
        (7.5, 18.0),
        (9.0, 21.0),
        (10.0, 23.0),
    ] {
        assert_eq!(auto_marker_pt(line_pt), want, "{line_pt}");
    }
    let rig = Rig::with_lines(12_700);
    let width = |c: &ChartData<'_>| fills(&drawn(&rig, c, 1, None))[0].bounds.width;
    assert!(near(width(&chart(2)), pt_px(9.0), 0.01));
    let six = line(r#"<a:ln w="76200"/>"#);
    let mut stated = chart(2);
    stated.series[1].look.line = Some(&six);
    assert!(near(width(&stated), pt_px(15.0), 0.01));
    let mut styled = chart(2);
    styled.style = Some(9);
    assert!(near(width(&styled), pt_px(13.0), 0.01));
}

/// Under a first line style that states no width a marker is 5 pt across in every row of the styles.
#[test]
fn a_marker_on_a_line_of_no_stated_width_is_five_points_across() {
    let mut theme = Rig::with_lines(9_525);
    let formats = theme.document.theme.theme_elements.as_deref_mut();
    let formats = formats.and_then(|elements| elements.fmt_scheme.as_deref_mut());
    let lines = formats.and_then(|formats| formats.ln_style_lst.as_deref_mut());
    for line in &mut lines.expect("line styles").ln {
        line.w = None;
    }
    for style in [None, Some(10), Some(26), Some(34), Some(42)] {
        let mut c = chart(2);
        c.style = style;
        let drawn = drawn(&theme, &c, 1, None);
        let width = fills(&drawn)[0].bounds.width;
        assert!(near(width, pt_px(5.0), 0.01), "{style:?}: {width}");
    }
}

/// Every style fills a marker in the colour of its series and rules it in it, 0.75 pt wide under the lines
/// of the Office theme.
#[test]
fn every_style_fills_and_rules_a_marker_in_its_colour() {
    for style in [
        None,
        Some(1),
        Some(8),
        Some(9),
        Some(17),
        Some(24),
        Some(25),
    ]
    .into_iter()
    .chain([Some(32), Some(33), Some(40), Some(41), Some(48)])
    {
        let mut c = chart(2);
        c.style = style;
        let c = dealt(c);
        let color = c.series[1].automatic;
        let items = drawn(&Rig::default(), &c, 1, None);
        let square = &fills(&items)[0];
        assert_eq!(
            square.fill.map(|fill| fill.rgb),
            Some(color.rgb),
            "{style:?}"
        );
        assert_eq!(square.stroke, Some((color, 1.0)), "{style:?}");
    }
}

/// The second of three series: accent 2, outlined in it as wide as the chart's unstated
/// lines (1.33 px under a 1 pt style); a stated symbol and size stating no fill keep that
/// colour too.
#[test]
fn an_unstated_marker_takes_the_automatic_colour_and_outline() {
    let rig = Rig::with_lines(12_700);
    let items = drawn(&rig, &chart(3), 1, None);
    let square = &fills(&items)[0];
    assert_eq!(hex(square), "BBBBBB");
    let (stroke, width) = square.stroke.expect("an outline");
    assert_eq!(stroke.rgb, Rgb::new(0xBB, 0xBB, 0xBB));
    assert!(near(width, 1.33, 0.01));
    let circle = marker(MarkerSymbol::Circle, Some(9));
    let items = drawn(&rig, &chart(3), 2, Some(&circle));
    let disc = &fills(&items)[0];
    assert!(disc.curved && hex(disc) == "CCCCCC");
    assert!(near(disc.bounds.width, 12.0, 0.01));
}

/// 7 pt is 9.33 px: half 4.67. The star is an x and an upright; the dot a bar a fifth as
/// tall as it is wide from the point to half the width on its right; the dash the same bar
/// the full width.
#[test]
fn the_star_dot_and_dash_take_powerpoints_shapes() {
    let c = chart(9);
    let star = paths(&drawn(&Rig::default(), &c, 4, None));
    // One path of three strokes, each a move and a line.
    let points: Vec<(f64, f64)> = star.iter().flat_map(|d| d.points.clone()).collect();
    assert_eq!(points.len(), 6, "{points:?}");
    let strokes: Vec<_> = points.chunks(2).collect();
    assert!(
        strokes.iter().any(|s| near(s[0].0, 100.0, 0.01)
            && near(s[0].1, 95.33, 0.01)
            && near(s[1].1, 104.67, 0.01)),
        "{points:?}"
    );
    let dot = fills(&drawn(&Rig::default(), &c, 7, None))[0].bounds;
    assert!(
        near(dot.x, 100.0, 0.01)
            && near(dot.y, 99.07, 0.01)
            && near(dot.width, 4.67, 0.01)
            && near(dot.height, 1.87, 0.01),
        "{dot:?}"
    );
    let dash = fills(&drawn(&Rig::default(), &c, 8, None))[0].bounds;
    assert!(
        near(dash.x, 95.33, 0.01) && near(dash.width, 9.33, 0.01) && near(dash.height, 1.87, 0.01),
        "{dash:?}"
    );
}

/// PowerPoint 16.113 for Mac: idx 2, 0, 1 drew a triangle in accent 3, a diamond in accent 1
/// and a square in accent 2; idx 5, 7 and 9 a circle, a dot and a diamond. With no index
/// stated the place in the list decides.
#[test]
fn a_stated_series_index_picks_the_symbol_and_colour() {
    let mut c = chart(3);
    for (s, idx) in c.series.iter_mut().zip([2, 0, 1]) {
        s.index = Some(idx);
    }
    let mut c = dealt(c);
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
    assert_eq!(looks(&chart(3))[2].0, MarkerSymbol::Triangle);
}

#[test]
fn a_legend_key_caps_the_marker() {
    let c = chart(2);
    let width = |most: f64| {
        let items = of_marker(&Rig::with_lines(12_700), &c, 1, None, |chart, marker| {
            marker
                .within(most)
                .drawn(chart, (0.0, 0.0))
                .expect("a marker")
        });
        fills(&items)[0].bounds.width
    };
    assert!(near(width(8.0), 8.0, 0.01));
    assert!(near(width(100.0), pt_px(auto_marker_pt(3.0)), 0.01));
}

/// A marker with `a:noFill` shows its outline alone, and its series' line within it: PowerPoint 16.114 for
/// Mac under no style and under styles 18 and 34 (`testing/powerpoint-probes/chart-styles`, `unfilled`).
#[test]
fn a_marker_without_a_fill_keeps_its_outline() {
    let stated = ChartMarker {
        look: Some(ShapeLook {
            fill: Some(Fill::None),
            ..ShapeLook::default()
        }),
        ..marker(MarkerSymbol::Square, Some(24))
    };
    let items = drawn(&Rig::default(), &chart(1), 0, Some(&stated));
    assert!(fills(&items).is_empty());
    let outlines: Vec<_> = paths(&items)
        .iter()
        .filter_map(|path| path.stroke)
        .collect();
    let [(color, width)] = outlines[..] else {
        panic!("one outline: {outlines:?}");
    };
    assert_eq!((color.rgb, width), (Rgb::new(0xAA, 0xAA, 0xAA), 1.0));
}
