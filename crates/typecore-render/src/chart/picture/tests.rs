//! SlideGlance 1's tests of picture fills on bars.

use typecore_draw::Item;
use typecore_model::chart::{ChartData, ChartPictureOptions, ChartSeries, PictureFormat};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::{MAX_CHART_COPIES, PictureBar};
use crate::chart::rig::{Rig, groups, near, paths};
use crate::chart::scale::Rect;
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

/// The copies `s` paints over `bar`, `None` where it states no picture.
fn drawn(rig: &Rig, s: &ChartSeries<'_>, bar: &PictureBar) -> Option<Vec<Item>> {
    rig.with(&ChartData::default(), |c| {
        c.picture_bar(s, 0, bar).expect("a picture bar")
    })
}

fn copies(items: &[Item]) -> Vec<Rect> {
    paths(items)
        .iter()
        .filter(|d| d.pattern)
        .map(|d| Rect::new(d.bounds.x, d.bounds.y, d.bounds.width, d.bounds.height))
        .collect()
}

#[test]
fn stretch_draws_one_copy_over_the_bar() {
    let fill = blip();
    let items = drawn(
        &rig(),
        &series(&fill, Some(PictureFormat::Stretch), None),
        &column(100.0),
    )
    .expect("a picture");
    assert_eq!(copies(&items), [Rect::new(10.0, 200.0, 40.0, 100.0)]);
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

/// A unit too small to stack, a zero, a negative, a NaN: one stretched copy each. A bar
/// 1e300 px long stacks at most `MAX_COPIES`, and a stack of square copies one stretched
/// copy; a bar of no area draws nothing.
#[test]
fn hostile_units_and_lengths_stay_bounded() {
    let fill = blip();
    let rig = rig();
    for unit in [1e-300, 0.0, -1.0, f64::NAN, f64::INFINITY] {
        let items = drawn(
            &rig,
            &series(&fill, Some(PictureFormat::StackScale), Some(unit)),
            &column(100.0),
        )
        .expect("a picture");
        assert_eq!(copies(&items).len(), 1, "{unit}");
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
    let square = drawn(
        &rig,
        &series(&fill, Some(PictureFormat::Stack), None),
        &long,
    )
    .expect("a picture");
    assert_eq!(copies(&square).len(), 1);
    let nan = PictureBar {
        rect: Rect::new(0.0, 0.0, f64::NAN, 10.0),
        ..column(10.0)
    };
    assert_eq!(
        drawn(&rig, &series(&fill, None, None), &nan),
        Some(Vec::new())
    );
}

#[test]
fn a_series_without_a_picture_draws_none() {
    assert!(drawn(&rig(), &ChartSeries::default(), &column(100.0)).is_none());
}

/// A chart's bars share one budget of copies: twenty bars that would each repeat 2,000
/// copies draw the budget's worth and then one stretched copy each, and the budget goes
/// with the chart.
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
    let drawn: Vec<usize> = rig.with(&ChartData::default(), |c| {
        (0..20)
            .map(|_| {
                copies(
                    &c.picture_bar(&s, 0, &long)
                        .expect("a bar")
                        .expect("a picture"),
                )
                .len()
            })
            .collect()
    });
    assert_eq!(drawn.iter().sum::<usize>(), MAX_CHART_COPIES + 10);
    assert_eq!(drawn[..10], [2_000; 10]);
    assert_eq!(drawn[10..], [1; 10]);
    let again = rig.with(&ChartData::default(), |c| {
        copies(
            &c.picture_bar(&s, 0, &long)
                .expect("a bar")
                .expect("a picture"),
        )
        .len()
    });
    assert_eq!(again, 2_000);
}
