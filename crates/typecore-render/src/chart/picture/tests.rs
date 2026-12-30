//! The copies of a picture a bar stacks.

use typecore_draw::Item;
use typecore_model::chart::{ChartData, ChartPictureOptions, ChartSeries, PictureFormat};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::{MAX_CHART_COPIES, PictureBar};
use crate::chart::context::Chart;
use crate::chart::rig::{Rig, groups, near, paths};
use crate::chart::scale::Rect;
use crate::spec::FillSpec;
use crate::test_support::{png, xml};

/// The blip fill of the rig's picture, stretched.
fn blip() -> a::BlipFillProperties {
    xml(r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#)
}

fn rig() -> Rig {
    Rig::with_picture(png(32, 32, 8, 2, None))
}

fn series<'a>(
    fill: &'a a::BlipFillProperties,
    format: Option<PictureFormat>,
    unit: Option<f64>,
) -> ChartSeries<'a> {
    let mut s = ChartSeries {
        picture_options: Some(ChartPictureOptions {
            format,
            stack_unit: unit,
            apply_to_front: None,
            apply_to_sides: None,
            apply_to_end: None,
        }),
        ..ChartSeries::default()
    };
    s.look.fill = Some(Fill::Picture(fill));
    s
}

fn column(h: f64) -> PictureBar {
    PictureBar {
        rect: Rect::new(10.0, 300.0 - h, 40.0, h),
        horizontal: false,
        grows_forward: false,
        px_per_unit: 20.0,
    }
}

/// The copies of its picture `s` stacks over `bar`, `None` where it stacks none.
fn drawn(rig: &Rig, s: &ChartSeries<'_>, bar: &PictureBar) -> Option<Vec<Item>> {
    rig.with(&ChartData::default(), |chart| stacked(chart, s, bar))
}

/// [`drawn`] in `chart`.
fn stacked(chart: &Chart<'_, '_>, s: &ChartSeries<'_>, bar: &PictureBar) -> Option<Vec<Item>> {
    let fill = chart.env.fill(s.look.fill).expect("a fill");
    let Some(FillSpec::Picture(picture)) = fill else {
        panic!("no picture: {fill:?}");
    };
    let copies = chart.stacked_picture(s, 0, &picture, bar);
    copies.expect("the copies of a picture")
}

fn copies(items: &[Item]) -> Vec<Rect> {
    paths(items)
        .iter()
        .filter(|d| d.pattern)
        .map(|d| Rect::new(d.bounds.x, d.bounds.y, d.bounds.width, d.bounds.height))
        .collect()
}

/// A bar whose options stretch the picture, state no unit to stack it by or state no format leaves the
/// picture to its fill.
#[test]
fn a_bar_that_stacks_no_picture_leaves_it_to_its_fill() {
    let fill = blip();
    for format in [
        Some(PictureFormat::Stretch),
        Some(PictureFormat::StackScale),
        None,
    ] {
        let s = series(&fill, format, None);
        assert_eq!(drawn(&rig(), &s, &column(100.0)), None, "{format:?}");
    }
}

/// Each copy is the whole picture, whatever tile and whatever part of it the fill states.
#[test]
fn a_stacked_copy_is_the_whole_picture() {
    let whole = blip();
    let tiled: a::BlipFillProperties = xml(
        r#"<a:blipFill><a:blip r:embed="rId1"/><a:tile tx="0" ty="0" sx="25000" sy="25000" flip="xy" algn="ctr"/></a:blipFill>"#,
    );
    let inset: a::BlipFillProperties = xml(
        r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect l="20000" r="20000"/></a:stretch></a:blipFill>"#,
    );
    let copies = |fill| {
        let s = series(fill, Some(PictureFormat::Stack), None);
        drawn(&rig(), &s, &column(100.0)).expect("copies")
    };
    assert_eq!(copies(&tiled), copies(&whole));
    assert_eq!(copies(&inset), copies(&whole));
}

/// A 32 by 32 picture on a 40 px column: 40 px copies from the bottom of a 100 px bar, the
/// third cut off at the top by the bar's clip.
#[test]
fn stack_repeats_square_copies_from_the_base() {
    let fill = blip();
    let items = drawn(
        &rig(),
        &series(&fill, Some(PictureFormat::Stack), None),
        &column(100.0),
    )
    .expect("a picture");
    let tops: Vec<f64> = copies(&items).iter().map(|r| r.y).collect();
    assert_eq!(tops, [260.0, 220.0, 180.0]);
    assert_eq!(groups(&items).clipped, 1);
}

/// 0.5 units at 20 px a unit: 10 px copies, ten of them in 100 px.
#[test]
fn stack_scale_gives_each_copy_its_units() {
    let fill = blip();
    let items = drawn(
        &rig(),
        &series(&fill, Some(PictureFormat::StackScale), Some(0.5)),
        &column(100.0),
    )
    .expect("a picture");
    let all = copies(&items);
    assert_eq!(all.len(), 10);
    assert!(
        all.iter()
            .all(|r| near(r.h, 10.0, 1e-9) && near(r.w, 40.0, 1e-9))
    );
}

/// A unit too small to stack, a zero, a negative, a NaN stack no copy, and neither does a bar 1e300 px
/// long whose copies are square; one of 1000 units stacks as many. A bar of no area stacks none.
#[test]
fn hostile_units_and_lengths_stay_bounded() {
    let fill = blip();
    let rig = rig();
    for unit in [1e-300, 0.0, -1.0, f64::NAN, f64::INFINITY] {
        let s = series(&fill, Some(PictureFormat::StackScale), Some(unit));
        assert_eq!(drawn(&rig, &s, &column(100.0)), None, "{unit}");
    }
    let long = PictureBar {
        rect: Rect::new(0.0, 0.0, 40.0, 1e300),
        horizontal: false,
        grows_forward: false,
        px_per_unit: 1e297,
    };
    let stacked = drawn(
        &rig,
        &series(&fill, Some(PictureFormat::StackScale), Some(1.0)),
        &long,
    )
    .expect("a picture");
    assert_eq!(copies(&stacked).len(), 1000);
    let square = series(&fill, Some(PictureFormat::Stack), None);
    assert_eq!(drawn(&rig, &square, &long), None);
    let nan = PictureBar {
        rect: Rect::new(0.0, 0.0, f64::NAN, 10.0),
        ..column(10.0)
    };
    assert_eq!(drawn(&rig, &square, &nan), None);
}

/// A chart's bars share one budget of copies: of twenty bars that would each repeat 2,000 copies the
/// first draw the budget's worth and the others stack none, and the budget goes with the chart.
#[test]
fn a_chart_shares_one_budget_of_copies_among_its_bars() {
    let fill = blip();
    let s = series(&fill, Some(PictureFormat::StackScale), Some(1.0));
    let long = PictureBar {
        rect: Rect::new(0.0, 0.0, 40.0, 2_000.0),
        horizontal: false,
        grows_forward: false,
        px_per_unit: 1.0,
    };
    let rig = rig();
    let repeated =
        |chart: &Chart<'_, '_>| stacked(chart, &s, &long).map(|items| copies(&items).len());
    let bars: Vec<Option<usize>> = rig.with(&ChartData::default(), |chart| {
        (0..20).map(|_| repeated(chart)).collect()
    });
    assert_eq!(bars[..10], [Some(MAX_CHART_COPIES / 10); 10]);
    assert_eq!(bars[10..], [None; 10]);
    let again = rig.with(&ChartData::default(), repeated);
    assert_eq!(again, Some(2_000));
}
