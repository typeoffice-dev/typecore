//! Points with a `c:spPr` of their own, which takes the place of their series' whole.

use typecore_color::{OFFICE_ACCENTS, ResolvedColor, Rgb};
use typecore_model::chart::{ChartDataPoint, ChartType, RadarStyle, ShapeLook};

use super::named;
use crate::chart::common::colors::point_color;
use crate::chart::rig::{Drawn, Rig, chart_data, line, paths};

/// A point with a `c:spPr` of its own that states no fill is in its automatic colour whatever fill its
/// series states: that of its place where the points vary, else that of its series.
#[test]
fn a_point_that_states_no_fill_in_a_shape_of_its_own_is_automatic() {
    for chart_type in [ChartType::Bar, ChartType::Pie] {
        let colours = |vary: Option<bool>| {
            let mut chart = chart_data(chart_type, vec![named("S", &[1.0, 2.0, 3.0], "090909")]);
            chart.vary_colors = vary;
            let series = &mut chart.series[0];
            series.automatic = ResolvedColor::opaque(Rgb::new(7, 7, 7));
            series.data_points = vec![ChartDataPoint {
                idx: 1,
                look: Some(ShapeLook::default()),
                ..ChartDataPoint::default()
            }];
            [0, 1].map(|idx| point_color(&chart, &chart.series[0], idx).rgb)
        };
        let own = Rgb::new(9, 9, 9);
        assert_eq!(colours(None), [own, OFFICE_ACCENTS[1]], "{chart_type:?}");
        assert_eq!(colours(Some(false)), [own, Rgb::new(7, 7, 7)]);
    }
}

/// The segment of a line into a point with a line of its own is drawn by itself, and the others run on in
/// one line on either side of it: that of a radar through the point its outline begins at.
#[test]
fn the_line_beside_a_segment_of_its_own_runs_on() {
    let own = line(r#"<a:ln><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#);
    for (chart_type, pieces) in [
        (
            ChartType::Line,
            vec![("654321", 2), ("FF0000", 2), ("654321", 2)],
        ),
        (ChartType::Radar, vec![("FF0000", 2), ("654321", 4)]),
    ] {
        let mut c = chart_data(
            chart_type,
            vec![named("S", &[1.0, 3.0, 2.0, 4.0], "654321")],
        );
        c.categories.push("D".to_owned());
        c.vary_colors = Some(false);
        c.radar_style = Some(RadarStyle::Standard);
        c.series[0].data_points = vec![ChartDataPoint {
            idx: 2,
            look: Some(ShapeLook {
                line: Some(&own),
                ..ShapeLook::default()
            }),
            ..ChartDataPoint::default()
        }];
        let drawn = paths(&Rig::default().draw(&c, 960.0, 540.0));
        let piece = |d: &Drawn| {
            let (colour, _) = d.stroke.filter(|_| d.fill.is_none())?;
            let Rgb { r, g, b } = colour.rgb;
            let colour = format!("{r:02X}{g:02X}{b:02X}");
            let of_series = ["654321", "FF0000"].contains(&colour.as_str());
            of_series.then_some((colour, d.points.len()))
        };
        let drawn: Vec<(String, usize)> = drawn.iter().filter_map(piece).collect();
        let expected: Vec<(String, usize)> = pieces
            .into_iter()
            .map(|(colour, points)| (colour.to_owned(), points))
            .collect();
        assert_eq!(drawn, expected, "{chart_type:?}");
    }
}
