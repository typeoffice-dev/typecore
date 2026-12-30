//! The 3D chart's box, faces and columns against PowerPoint 16.114 for Mac's renders of
//! `testing/powerpoint-probes/chart-3d`.

use typecore_color::Rgb;
use typecore_draw::{Coverage, EdgeMode};
use typecore_model::chart::{
    BarShape, ChartAxis, ChartBandFormat, ChartData, ChartDataLabels, ChartGrouping,
    ChartPictureOptions, ChartSeries, ChartSurface, ChartType, ChartView3d, PictureFormat,
    ShapeLook, TickMark,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::faces::{Facing, MAX_PIECES, box_faces, faces_viewer};
use super::shapes::solid;
use super::space::tests::turned;
use super::space::{DRAWN_ROOM_PT, P3, Space, View};
use crate::chart::common::pt_px;
use crate::chart::rig::{
    Rig, chart_data, fills, line, near, paths, runs_of, segments, series, sized, stroked,
};
use crate::test_support::{encoded_png, xml};

const PLOT: (f64, f64, f64, f64) = (0.0, 0.0, 815.0, 396.0);

fn right_angle(rot_x: i32, rot_y: u32) -> View {
    View {
        rot_x: f64::from(rot_x),
        rot_y: f64::from(rot_y),
        right_angle: true,
        perspective: 30.0,
        depth_percent: 100.0,
        height_percent: None,
    }
}

/// The faces of a box the viewer sees: under the default right-angle view (tilted 15
/// degrees, turned 20) the front, the top and the right side; turned the other way the left
/// side; seen from below the bottom.
#[test]
fn a_box_shows_the_faces_turned_to_the_viewer() {
    let shown = |view: View| -> Vec<Facing> {
        let space = Space::fit(
            &view,
            PLOT,
            (100.0, 100.0, 100.0),
            ([0.0; 3], [100.0, 100.0, 100.0]),
            0.0,
        );
        box_faces([10.0, 10.0, 10.0], [50.0, 60.0, 40.0])
            .into_iter()
            .filter(|(_, corners)| faces_viewer(&space, corners))
            .map(|(f, _)| f)
            .collect()
    };
    assert_eq!(
        shown(right_angle(15, 20)),
        [Facing::Front, Facing::Right, Facing::Top]
    );
    assert_eq!(
        shown(right_angle(15, 340)),
        [Facing::Front, Facing::Left, Facing::Top]
    );
    assert_eq!(
        shown(right_angle(-20, 20)),
        [Facing::Front, Facing::Right, Facing::Bottom]
    );
    assert_eq!(
        shown(turned(15.0, 20.0)),
        [Facing::Front, Facing::Right, Facing::Top]
    );
}

/// `view` slide 1: under right-angle axes the box's front keeps the plot's proportions, its depth
/// runs up and right by its sines, and with the room around it the box fills the plot's height.
#[test]
fn a_right_angle_box_fills_the_plot() {
    // The room the slide's labels leave the plot, pt.
    let (left, top, w, h) = (61.916, 47.102, 611.084, 296.846);
    // Four categories of two columns 150 percent of a column apart, and as much in depth.
    let d = w / 4.0 / 3.5 * 2.5;
    let space = Space::fit(
        &right_angle(15, 20),
        (left, top, w, h),
        (w, h, d),
        ([0.0; 3], [w, h, d]),
        DRAWN_ROOM_PT,
    );
    let foot = space.page([0.0, 0.0, 0.0]);
    let head = space.page([0.0, h, 0.0]);
    let back = space.page([0.0, h, d]);
    let right = space.page([w, 0.0, 0.0]);
    for (at, mark) in [
        (foot, (75.53, 342.08)),
        (head, (75.53, 75.5)),
        (right, (624.31, 342.15)),
    ] {
        let off = libm::hypot(at.x - mark.0, at.y - mark.1);
        assert!(off < 0.15, "{mark:?}: {off:.2} pt off");
    }
    assert!(((right.x - foot.x) / (foot.y - head.y) - w / h).abs() < 1e-9);
    let (dx, dy) = (back.x - head.x, head.y - back.y);
    assert!((dy / dx - libm::sin(15f64.to_radians()) / libm::sin(20f64.to_radians())).abs() < 1e-9);
}

/// `view` slide 1: the columns' faces draw E04040 as PowerPoint did, the front E14040, the top
/// AB3030 and the right side 8F2828, each channel within the 2 levels the fitted shares miss
/// PowerPoint's smaller channels by.
#[test]
fn a_three_d_column_draws_its_faces_lit() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[18.0, 30.0], "E04040")]);
    c.three_d = true;
    c.grouping = Some(ChartGrouping::Clustered);
    c.view_3d = Some(ChartView3d {
        rotation_x: Some(15),
        rotation_y: Some(20),
        right_angle_axes: Some(true),
        ..ChartView3d::default()
    });
    let drawn = Rig::default().draw(&c, 864.0, 444.0);
    let colours: Vec<[u8; 3]> = fills(&drawn)
        .iter()
        .filter_map(|d| d.fill.map(|f| [f.rgb.r, f.rgb.g, f.rgb.b]))
        .collect();
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2);
    for face in [[0xE1, 0x40, 0x40], [0xAB, 0x30, 0x30], [0x8F, 0x28, 0x28]] {
        assert_eq!(
            colours.iter().filter(|c| near(**c, face)).count(),
            2,
            "{face:02X?}: {colours:02X?}"
        );
    }
}

/// `rows` slides 24 to 27 and `rooms` slides 37 to 47: the names beside the upright value axis of a
/// right-angle box have their line's middle on their tick, the baseline 3.9 pt under it at 10 pt
/// Calibri. DejaVu Sans, which stands for it here, has 9 pt of its 9.28 over the baseline in a line
/// of 11.64.
#[test]
fn the_values_of_a_right_angle_box_stand_centred_on_their_ticks() {
    let ten = sized(10);
    let mut c = chart_data(ChartType::Bar, vec![series(&[18.0, 30.0], "E04040")]);
    c.three_d = true;
    c.view_3d = Some(ChartView3d {
        rotation_x: Some(15),
        rotation_y: Some(20),
        right_angle_axes: Some(true),
        ..ChartView3d::default()
    });
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        major_tick_mark: Some(TickMark::Out),
        text_properties: Some(&ten),
        ..ChartAxis::default()
    });
    let drawn = Rig::default().draw_text(&c, 864.0, 444.0);
    let name = runs_of(&drawn, "0")[0].clone();
    let under = pt_px(9.0) - pt_px(10.0) * (1901.0 + 483.0) / 2048.0 / 2.0;
    let marked = segments(&drawn)
        .iter()
        .any(|(x0, y0, x1, y1, _)| y0 == y1 && x1 - x0 < 6.0 && near(name.y - y0, under, 0.02));
    assert!(marked, "{} in {:?}", name.y, segments(&drawn));
}

/// `solid` slides 1 to 3: 3D columns in perspective draw at perspective 0 and 2, and nothing
/// at all at perspective 1.
#[test]
fn a_three_d_chart_in_perspective_one_draws_nothing() {
    let drawn = |perspective: u32| {
        let mut c = chart_data(ChartType::Bar, vec![series(&[18.0, 30.0], "E04040")]);
        c.three_d = true;
        c.grouping = Some(ChartGrouping::Clustered);
        c.view_3d = Some(ChartView3d {
            rotation_x: Some(15),
            rotation_y: Some(20),
            right_angle_axes: Some(false),
            perspective: Some(perspective),
            ..ChartView3d::default()
        });
        Rig::default().draw(&c, 864.0, 444.0).len()
    };
    assert!(drawn(0) > 0);
    assert!(drawn(2) > 0);
    assert_eq!(drawn(1), 0);
}

/// A 3D kind not drawn in 3D yet is drawn flat and reported.
#[test]
fn a_three_d_doughnut_is_drawn_flat_and_reported() {
    let mut c = chart_data(ChartType::Doughnut, vec![series(&[18.0, 30.0], "E04040")]);
    c.three_d = true;
    let notes = Rig::default().notes(&c, 864.0, 444.0);
    assert!(notes.contains(&super::FLAT_3D), "{notes:?}");
}

/// `bars` slides 11, 13 and 17: a cylinder's sides run round its footprint, a cone narrows to
/// a point at the bar's top and a pyramid to a point over the middle of its square.
#[test]
fn a_shaped_bar_narrows_as_its_shape_does() {
    let (lo, hi) = ([0.0, 0.0, 0.0], [10.0, 50.0, 10.0]);
    let tops = |shape| -> Vec<P3> {
        solid(shape, lo, hi, (0.0, 50.0))
            .into_iter()
            .flat_map(|(_, corners)| corners)
            .filter(|p| p[1] == 50.0)
            .collect()
    };
    for shape in [BarShape::Cone, BarShape::Pyramid] {
        let top = tops(shape);
        assert!(!top.is_empty());
        assert!(
            top.iter()
                .all(|p| (p[0] - 5.0).abs() < 1e-9 && (p[2] - 5.0).abs() < 1e-9),
            "{shape:?}: {top:?}"
        );
    }
    let ring = tops(BarShape::Cylinder);
    assert!(
        ring.iter().all(
            |p| ((p[0] - 5.0) * (p[0] - 5.0) + (p[2] - 5.0) * (p[2] - 5.0) - 25.0).abs() < 1e-6
        )
    );
    // A pyramid's foot is the footprint's square.
    let foot: Vec<P3> = solid(BarShape::Pyramid, lo, hi, (0.0, 50.0))
        .into_iter()
        .flat_map(|(_, corners)| corners)
        .filter(|p| p[1] == 0.0)
        .collect();
    let at_edge = |v: f64| v.abs() < 1e-9 || (v - 10.0).abs() < 1e-9;
    assert!(
        foot.iter().all(|p| at_edge(p[0]) && at_edge(p[2])),
        "{foot:?}"
    );
}

/// `bars` slide 22: a stacked cone is one cone, each segment the part of it its values span,
/// so the upper segment starts as wide as the lower one ends.
#[test]
fn a_stacked_cone_is_one_cone() {
    let width = |faces: Vec<(P3, Vec<P3>)>, y: f64| -> f64 {
        let xs: Vec<f64> = faces
            .into_iter()
            .flat_map(|(_, corners)| corners)
            .filter(|p| (p[1] - y).abs() < 1e-9)
            .map(|p| p[0])
            .collect();
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - xs.iter().copied().fold(f64::INFINITY, f64::min)
    };
    let lower = solid(
        BarShape::Cone,
        [0.0, 0.0, 0.0],
        [10.0, 20.0, 10.0],
        (0.0, 50.0),
    );
    let upper = solid(
        BarShape::Cone,
        [0.0, 20.0, 0.0],
        [10.0, 50.0, 10.0],
        (0.0, 50.0),
    );
    let (end, start) = (width(lower, 20.0), width(upper, 20.0));
    assert!(
        (end - start).abs() < 1e-9 && (end - 6.0).abs() < 1e-6,
        "{end} {start}"
    );
}

/// `kinds` slide 4: of a pie's slice filled E04040 PowerPoint drew the top DD3E3E, and a rim
/// darker than the top.
#[test]
fn a_three_d_pie_shows_lit_tops_and_rims() {
    let mut c = chart_data(ChartType::Pie, vec![series(&[18.0, 30.0], "E04040")]);
    c.three_d = true;
    c.view_3d = Some(ChartView3d {
        rotation_x: Some(30),
        right_angle_axes: Some(false),
        perspective: Some(30),
        ..ChartView3d::default()
    });
    let drawn = Rig::default().draw(&c, 864.0, 444.0);
    let reds: Vec<u8> = fills(&drawn)
        .iter()
        .filter_map(|d| d.fill)
        .filter(|f| f.rgb.g == f.rgb.b && f.rgb.r > f.rgb.g)
        .map(|f| f.rgb.r)
        .collect();
    assert!(reds.iter().any(|r| r.abs_diff(0xDD) <= 1), "{reds:?}");
    assert!(reds.iter().any(|r| *r < 180), "{reds:?}");
}

/// `kinds` slide 1: a 3D line is a ribbon filled with the series' colour, edged with its line.
#[test]
fn a_three_d_line_is_an_edged_ribbon() {
    let mut s = series(&[18.0, 30.0, 12.0], "4472C4");
    let edge = line(
        r#"<a:ln xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" w="28575"><a:solidFill><a:srgbClr val="E04040"/></a:solidFill></a:ln>"#,
    );
    s.look.line = Some(&edge);
    let mut c = chart_data(ChartType::Line, vec![s]);
    c.three_d = true;
    let drawn = Rig::default().draw(&c, 864.0, 444.0);
    let edged = paths(&drawn)
        .into_iter()
        .filter(|d| {
            d.fill.is_some()
                && d.stroke
                    .is_some_and(|(c, _)| c.rgb == Rgb::new(0xE0, 0x40, 0x40))
        })
        .count();
    assert_eq!(edged, 2, "two strips between three points");
}

/// Each strip of the only series of a 3D line chart whose points vary is lit in the colour of the point it
/// ends at, whichever way the categories run.
#[test]
fn a_strip_of_a_varying_line_takes_the_colour_of_the_point_it_ends_at() {
    let edge = line(
        r#"<a:ln xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" w="28575"><a:solidFill><a:srgbClr val="E04040"/></a:solidFill></a:ln>"#,
    );
    // The strips from the left to the right.
    let strips = |stated: Option<&str>, turned: bool| -> Vec<Rgb> {
        let mut one = series(&[1.0, 4.0, 2.0], stated.unwrap_or("000000"));
        one.color_stated = stated.is_some();
        one.look.line = Some(&edge);
        let mut c = chart_data(ChartType::Line, vec![one]);
        c.three_d = true;
        c.category_axis = Some(ChartAxis {
            reverse_order: Some(turned),
            ..ChartAxis::default()
        });
        let mut drawn = paths(&Rig::default().draw(&c, 960.0, 540.0));
        drawn.retain(|d| {
            d.stroke
                .is_some_and(|(c, _)| c.rgb == Rgb::new(0xE0, 0x40, 0x40))
        });
        drawn.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
        let lit = drawn.iter().filter_map(|d| d.fill);
        lit.map(|colour| colour.rgb).collect()
    };
    let accents = ["4472C4", "ED7D31", "A5A5A5"];
    for (turned, ends) in [(false, [1, 2]), (true, [2, 1])] {
        let expected: Vec<Rgb> = (0..2)
            .map(|strip| strips(Some(accents[ends[strip]]), turned)[strip])
            .collect();
        assert_eq!(strips(None, turned), expected, "turned: {turned}");
    }
}

/// A surface of two series over two categories, seen from the top as a flat surface chart.
fn surface_of(values: [[f64; 2]; 2]) -> ChartData<'static> {
    let mut c = chart_data(
        ChartType::Surface,
        vec![series(&values[0], "000000"), series(&values[1], "000000")],
    );
    c.categories = vec!["A".into(), "B".into()];
    c
}

/// `kinds` slide 11: a cell is two triangles split along the diagonal joining its two corners
/// of the larger sum: with the front-left and back-right corners high, the diagonal runs
/// between them, and the two halves each fall in one band and light alike only when they
/// face alike.
#[test]
fn a_surface_cell_splits_along_its_higher_diagonal() {
    let filled_faces = |values| {
        fills(&Rig::default().draw(&surface_of(values), 864.0, 444.0))
            .into_iter()
            .filter(|d| d.points.len() >= 3)
            .map(|d| d.points.clone())
            .collect::<Vec<_>>()
    };
    // Front row 1 then 0, back row 0 then 1: the diagonal joins front-left and back-right.
    let faces = filled_faces([[1.0, 0.0], [0.0, 1.0]]);
    assert!(!faces.is_empty());
    // Every piece of a cell split along the front-left to back-right diagonal has corners on
    // one side of that diagonal or on it: none crosses it.
    for corners in &faces {
        let side = |p: &(f64, f64), a: (f64, f64), b: (f64, f64)| {
            (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
        };
        let (xs, ys): (Vec<f64>, Vec<f64>) = faces.iter().flatten().copied().unzip();
        let (x0, x1) = (
            xs.iter().copied().fold(f64::INFINITY, f64::min),
            xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        let (y0, y1) = (
            ys.iter().copied().fold(f64::INFINITY, f64::min),
            ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        // Front-left is the page's bottom left, back-right its top right.
        let (a, b) = ((x0, y1), (x1, y0));
        let signs: Vec<f64> = corners
            .iter()
            .map(|p| side(p, a, b))
            .filter(|s| s.abs() > 1e-6)
            .collect();
        assert!(
            signs.iter().all(|s| *s > 0.0) || signs.iter().all(|s| *s < 0.0),
            "{corners:?}"
        );
    }
}

/// `kinds` slide 12: a band's `c:bandFmt` fill colours it in place of the automatic colour.
#[test]
fn a_band_takes_its_stated_fill() {
    let mut c = surface_of([[0.0, 1.0], [1.0, 0.0]]);
    let red = line(
        r#"<a:ln xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#,
    );
    let fill = match red.choice.as_ref() {
        Some(a::LinePropertiesChoiceChoice::SolidFill(f)) => Fill::Solid(f),
        _ => panic!("a solid fill"),
    };
    c.band_formats = (0..8)
        .map(|idx| ChartBandFormat {
            idx,
            look: ShapeLook {
                fill: Some(fill),
                ..Default::default()
            },
        })
        .collect();
    let drawn = Rig::default().draw(&c, 864.0, 444.0);
    let reds = fills(&drawn)
        .into_iter()
        .filter_map(|d| d.fill)
        .filter(|f| f.rgb.g == 0 && f.rgb.b == 0 && f.rgb.r > 0)
        .count();
    assert!(reds >= 2, "{reds}");
}

/// A 3D column chart of one series filled with a 4 by 8 picture, its left half red and its
/// right half blue, under `options`.
fn picture_columns(
    fill: &a::BlipFillProperties,
    options: Option<ChartPictureOptions>,
) -> (Rig, ChartData<'_>) {
    let mut pixels = Vec::new();
    for _ in 0..8 {
        for x in 0..4 {
            pixels.extend(if x < 2 { [200, 0, 0] } else { [0, 0, 200] });
        }
    }
    let rig = Rig::with_picture(encoded_png(
        4,
        8,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &pixels,
    ));
    let mut s = series(&[18.0, 30.0], "000000");
    s.look.fill = Some(Fill::Picture(fill));
    s.picture_options = options;
    let mut c = chart_data(ChartType::Bar, vec![s]);
    c.three_d = true;
    c.grouping = Some(ChartGrouping::Clustered);
    c.view_3d = Some(ChartView3d {
        rotation_x: Some(15),
        rotation_y: Some(20),
        right_angle_axes: Some(true),
        ..ChartView3d::default()
    });
    (rig, c)
}

fn blip() -> a::BlipFillProperties {
    xml(r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#)
}

fn options(
    front: bool,
    sides: bool,
    end: bool,
    format: Option<PictureFormat>,
) -> ChartPictureOptions {
    ChartPictureOptions {
        format,
        stack_unit: None,
        apply_to_front: Some(front),
        apply_to_sides: Some(sides),
        apply_to_end: Some(end),
    }
}

/// `pictures` slide 1: with no `c:pictureOptions` the picture lies on every face the viewer
/// sees, the front, the right side and the top of both columns.
#[test]
fn a_picture_column_lays_its_picture_on_every_face() {
    let fill = blip();
    let (rig, c) = picture_columns(&fill, None);
    let drawn = rig.draw(&c, 864.0, 444.0);
    let pictures = paths(&drawn).iter().filter(|d| d.pattern).count();
    assert_eq!(pictures, 6);
}

/// `pictures` slides 2 to 4: a face `c:pictureOptions` leaves out draws the picture's mean
/// colour (here 640064), lit as the face is; the faces it names keep the picture.
#[test]
fn a_face_left_out_draws_the_pictures_mean_colour() {
    let fill = blip();
    let (rig, c) = picture_columns(&fill, Some(options(true, false, false, None)));
    let drawn = rig.draw(&c, 864.0, 444.0);
    assert_eq!(paths(&drawn).iter().filter(|d| d.pattern).count(), 2);
    let means = fills(&drawn)
        .iter()
        .filter_map(|d| d.fill)
        .filter(|f| f.rgb.g == 0 && f.rgb.r > 0 && f.rgb.r.abs_diff(f.rgb.b) <= 1)
        .count();
    assert_eq!(means, 4);
}

/// `pictures` slide 6: under `c:pictureFormat` `stack` the copies stand one on another up
/// each side face, each as tall as the face is wide times the picture's proportions; the top
/// keeps one copy.
#[test]
fn a_stacked_picture_repeats_up_the_column() {
    let fill = blip();
    let (rig, c) = picture_columns(
        &fill,
        Some(options(true, true, true, Some(PictureFormat::Stack))),
    );
    let drawn = rig.draw(&c, 864.0, 444.0);
    let pictures = paths(&drawn).iter().filter(|d| d.pattern).count();
    // Stretched, the six faces draw one copy each; stacked, the side faces of a column
    // taller than twice its width draw more.
    assert!(pictures > 6, "{pictures}");
}

/// A surface of 160 series over 160 categories rising across ten bands would cut its 50 562
/// triangles into some 500 000 pieces: it is drawn with fewer bands, within the piece budget,
/// and reported.
#[test]
fn a_surface_past_the_piece_budget_merges_its_bands() {
    let n = 160;
    let rows: Vec<Vec<f64>> = (0..n)
        .map(|r| (0..n).map(|c| ((r * 7 + c * 13) % 100) as f64).collect())
        .collect();
    let mut c = chart_data(
        ChartType::Surface,
        rows.iter().map(|v| series(v, "000000")).collect(),
    );
    c.categories = (0..n).map(|k| k.to_string()).collect();
    let rig = Rig::default();
    let drawn = rig.draw(&c, 864.0, 444.0);
    let faces = fills(&drawn).len();
    assert!(faces <= super::faces::MAX_PIECES + 1_000, "{faces}");
    let notes = rig.notes(&c, 864.0, 444.0);
    assert!(notes.contains(&super::surface::BANDS_MERGED), "{notes:?}");
}

/// 300 series of 300 3D columns are 90 000 boxes, 540 000 faces: the chart stops at the
/// piece budget and is reported drawn in part.
#[test]
fn a_column_chart_past_the_piece_budget_is_drawn_in_part() {
    let values: Vec<f64> = (0..300).map(|k| f64::from(k % 10 + 1)).collect();
    let mut c = chart_data(
        ChartType::Bar,
        (0..300).map(|_| series(&values, "E04040")).collect(),
    );
    c.three_d = true;
    c.grouping = Some(ChartGrouping::Clustered);
    let rig = Rig::default();
    let drawn = rig.draw(&c, 864.0, 444.0);
    let faces = fills(&drawn).len();
    assert!(faces <= super::faces::MAX_PIECES + 1_000, "{faces}");
    let notes = rig.notes(&c, 864.0, 444.0);
    assert!(notes.contains(&super::faces::PIECES_CUT), "{notes:?}");
}

/// A series the piece budget has no room for is left out with its labels.
#[test]
fn a_series_past_the_piece_budget_draws_no_labels() {
    let labelled = |values: &[f64]| ChartSeries {
        data_labels: Some(ChartDataLabels {
            show_value: Some(true),
            ..ChartDataLabels::default()
        }),
        ..series(values, "E04040")
    };
    let labels_after = |strips: usize| {
        let long = series(&vec![1.0; strips + 1], "4472C4");
        let mut c = chart_data(ChartType::Line, vec![long, labelled(&[7.25; 3])]);
        c.three_d = true;
        runs_of(&Rig::default().draw_text(&c, 864.0, 444.0), "7.25").len()
    };
    assert_eq!(labels_after(MAX_PIECES - 2), 3);
    assert_eq!(labels_after(MAX_PIECES - 1), 0);
}

/// A surface whose every band states no fill draws no piece, yet its 2 x 399 x 399 triangles
/// pass the budget: the visit stops at it and the chart is reported drawn in part.
#[test]
fn a_surface_of_colourless_bands_stops_at_the_budget() {
    let n = 400;
    let rows: Vec<Vec<f64>> = (0..n)
        .map(|r| (0..n).map(|c| ((r * 7 + c * 13) % 100) as f64).collect())
        .collect();
    let mut c = chart_data(
        ChartType::Surface,
        rows.iter().map(|v| series(v, "000000")).collect(),
    );
    c.categories = (0..n).map(|k| k.to_string()).collect();
    let fill = Fill::None;
    c.band_formats = (0..20)
        .map(|idx| ChartBandFormat {
            idx,
            look: ShapeLook {
                fill: Some(fill),
                ..Default::default()
            },
        })
        .collect();
    let notes = Rig::default().notes(&c, 864.0, 444.0);
    assert!(notes.contains(&super::faces::PIECES_CUT), "{notes:?}");
}

/// A 3D chart's gridlines, axis lines and wall borders lie in its scene, drawn as wide as they are
/// seen there and with smooth edges, and its tick marks stand on the page, whole pixels wide.
#[test]
fn the_lines_of_a_solid_chart_are_as_wide_as_they_are_seen() {
    let widths = |emu: u32| {
        let stated = |rgb: &str| {
            line(&format!(
                r#"<a:ln w="{emu}"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln>"#
            ))
        };
        let (axis, grid, wall) = (stated("AA0000"), stated("00AA00"), stated("0000AA"));
        let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 3.0, 2.0], "4472C4")]);
        c.three_d = true;
        c.view_3d = Some(ChartView3d {
            rotation_x: Some(15),
            rotation_y: Some(20),
            right_angle_axes: Some(true),
            ..ChartView3d::default()
        });
        c.value_axis = Some(ChartAxis {
            delete: Some(false),
            line: Some(&axis),
            major_gridlines: true,
            major_gridline: Some(&grid),
            major_tick_mark: Some(TickMark::Out),
            ..ChartAxis::default()
        });
        c.back_wall = Some(ChartSurface {
            look: ShapeLook {
                line: Some(&wall),
                ..ShapeLook::default()
            },
            ..ChartSurface::default()
        });
        let items = Rig::default().draw(&c, 960.0, 540.0);
        let lines = |rgb: &str, edges: (EdgeMode, Option<Coverage>)| {
            let drawn = stroked(&items, rgb);
            let mut widths = drawn
                .iter()
                .filter(|d| d.edges == edges)
                .map(|d| d.stroke.expect("a line").1);
            let first = widths.next().expect("a line of the colour");
            assert!(widths.all(|w| (w - first).abs() < 1e-9), "{rgb}");
            (first, drawn.len())
        };
        let scene = (EdgeMode::Smooth, Some(Coverage::Area));
        let (upright, of_axis) = lines("AA0000", scene);
        let (mark, _) = lines("AA0000", (EdgeMode::Whole, Some(Coverage::Eighths)));
        assert!(of_axis > 3, "an axis line and its marks");
        [
            upright,
            lines("00AA00", scene).0,
            lines("0000AA", scene).0,
            mark,
        ]
    };
    let (none, thin, two) = (widths(0), widths(12_700), widths(25_400));
    let scale = thin[0] / (96.0 / 72.0);
    assert!((0.7..0.95).contains(&scale), "{scale}");
    for k in 0..3 {
        assert!((thin[k] - thin[0]).abs() < 1e-9, "{thin:?}");
        assert!((none[k] - thin[k]).abs() < 1e-9, "{none:?}");
        assert!((two[k] - 2.0 * thin[k]).abs() < 1e-9, "{two:?}");
    }
    let marks = [none[3], thin[3], two[3]];
    assert_eq!(marks, [0.0, 96.0 / 72.0, 192.0 / 72.0]);
}
