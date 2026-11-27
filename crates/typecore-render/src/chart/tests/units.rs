//! Display units: what they divide the values by, and where and how their label is drawn.

use slideglance_draw::Item;
use typecore_model::chart::{
    BarDirection, BuiltInUnit, ChartAxis, ChartData, ChartType, DisplayUnits, DisplayUnitsLabel,
};

use super::visibility::has_run;
use super::{named, shown_axis};
use crate::chart::rig::{Rig, body, chart_data, near, runs_of};
use crate::ui_language::UiLanguage;

const W: f64 = 960.0;
const H: f64 = 540.0;

/// `chart-layout.pptx` slide 1: `c:dispUnits` with no `c:dispUnitsLbl` divides the labels
/// and names nothing.
fn millions<'a>(label: Option<DisplayUnitsLabel<'a>>) -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[2_000_000.0, 4_000_000.0], "FF0000")],
    );
    c.value_axis = Some(ChartAxis {
        display_units: Some(DisplayUnits {
            built_in: Some(BuiltInUnit::Millions),
            label,
            ..DisplayUnits::default()
        }),
        ..shown_axis()
    });
    c
}

#[test]
fn display_units_without_a_label_divide_and_name_nothing() {
    let plain = chart_data(
        ChartType::Bar,
        vec![named("One", &[2_000_000.0, 4_000_000.0], "FF0000")],
    );
    assert!(has_run(&plain, "4000000"));
    let c = millions(None);
    assert!(has_run(&c, "4") && !has_run(&c, "Millions"));
}

/// An empty `c:dispUnitsLbl` names the unit, turned to read upward, and takes room from the
/// plot.
#[test]
fn an_empty_unit_label_names_the_unit_turned_and_takes_room() {
    let without = Rig::default().draw_text(&millions(None), W, H);
    let with = Rig::default().draw_text(&millions(Some(DisplayUnitsLabel::default())), W, H);
    assert!(runs_of(&with, "Millions")[0].turned);
    let left = |items: &[Item]| runs_of(items, "4").last().map_or(f64::NAN, |r| r.x);
    assert!(
        left(&with) > left(&without) + 25.0,
        "{} then {}",
        left(&without),
        left(&with)
    );
}

/// A label stating `c:tx/c:rich` draws its own text, 18 pt where its runs state no size;
/// one whose `c:txPr` turns it by 0 stands level.
#[test]
fn a_unit_label_draws_its_rich_text_and_its_text_properties() {
    let rich = body(r#"<a:txBody><a:bodyPr/><a:p><a:r><a:t>USD m</a:t></a:r></a:p></a:txBody>"#);
    let c = millions(Some(DisplayUnitsLabel {
        text: Some("USD m".to_owned()),
        rich: Some(&rich),
        ..DisplayUnitsLabel::default()
    }));
    let run = &runs_of(&Rig::default().draw_text(&c, W, H), "USD m")[0];
    assert!(near(run.size, 24.0, 1e-9));
    let level = body(r#"<a:txBody><a:bodyPr rot="0"/><a:p><a:endParaRPr/></a:p></a:txBody>"#);
    let c = millions(Some(DisplayUnitsLabel {
        text_properties: Some(&level),
        ..DisplayUnitsLabel::default()
    }));
    assert!(!runs_of(&Rig::default().draw_text(&c, W, H), "Millions")[0].turned);
}

/// A `custUnit` with a label names itself by its divisor; without a label it divides and
/// names nothing.
#[test]
fn a_custom_unit_names_its_divisor_when_labelled() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[4000.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        display_units: Some(DisplayUnits {
            custom: Some(1000.0),
            label: Some(DisplayUnitsLabel::default()),
            ..DisplayUnits::default()
        }),
        ..shown_axis()
    });
    assert!(has_run(&c, "x 1000"));
    let mut unnamed = chart_data(ChartType::Bar, vec![named("One", &[100.0], "FF0000")]);
    unnamed.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(100.0),
        major_unit: Some(100.0),
        display_units: Some(DisplayUnits {
            custom: Some(25.0),
            ..DisplayUnits::default()
        }),
        ..shown_axis()
    });
    assert!(has_run(&unnamed, "4"));
}

/// A horizontal bar chart's value axis runs along the bottom, and its unit label stands
/// level under its labels.
#[test]
fn a_bottom_unit_label_stands_level_under_the_labels() {
    let mut c = millions(Some(DisplayUnitsLabel::default()));
    c.bar_direction = Some(BarDirection::Bar);
    let items = Rig::default().draw_text(&c, W, H);
    assert!(!runs_of(&items, "Millions")[0].turned);
    assert!(!runs_of(&items, "4").is_empty());
}

/// What PowerPoint writes for each built-in unit, English and Korean (16.114): the unit
/// with its divisor, the English name and the Korean one.
const UNIT_NAMES: [(BuiltInUnit, f64, &str, &str); 9] = [
    (BuiltInUnit::Hundreds, 1.0e2, "Hundreds", "백"),
    (BuiltInUnit::Thousands, 1.0e3, "Thousands", "천"),
    (BuiltInUnit::TenThousands, 1.0e4, "10000", "x 10000"),
    (BuiltInUnit::HundredThousands, 1.0e5, "100000", "x 100000"),
    (BuiltInUnit::Millions, 1.0e6, "Millions", "백만"),
    (BuiltInUnit::TenMillions, 1.0e7, "10000000", "x 10000000"),
    (
        BuiltInUnit::HundredMillions,
        1.0e8,
        "100000000",
        "x 100000000",
    ),
    (BuiltInUnit::Billions, 1.0e9, "Billions", "10억"),
    (BuiltInUnit::Trillions, 1.0e12, "Trillions", "조"),
];

fn unit_chart(unit: BuiltInUnit, divisor: f64, label: DisplayUnitsLabel<'_>) -> ChartData<'_> {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[2.0 * divisor, 4.0 * divisor], "FF0000")],
    );
    c.value_axis = Some(ChartAxis {
        display_units: Some(DisplayUnits {
            built_in: Some(unit),
            label: Some(label),
            ..DisplayUnits::default()
        }),
        ..shown_axis()
    });
    c
}

/// An empty `c:dispUnitsLbl` names its unit in the language the caller passes: every
/// built-in unit in English and in Korean.
#[test]
fn every_unit_is_named_in_the_language_drawn_in() {
    for (unit, divisor, english, korean) in UNIT_NAMES {
        let c = unit_chart(unit, divisor, DisplayUnitsLabel::default());
        for (language, name, other) in [
            (UiLanguage::English, english, korean),
            (UiLanguage::Korean, korean, english),
        ] {
            let items = Rig::default().in_language(language).draw_text(&c, W, H);
            let named = runs_of(&items, name);
            assert!(
                named.first().is_some_and(|r| r.turned),
                "{unit:?} in {language:?}: {name}"
            );
            assert!(
                runs_of(&items, other).is_empty(),
                "{unit:?} in {language:?} also draws {other}"
            );
        }
    }
}

/// A label stating its own text (`c:tx/c:rich`) is drawn as written whatever the language,
/// and the unit's name is not drawn beside it.
#[test]
fn a_stated_unit_label_is_drawn_as_written_in_every_language() {
    let rich = body(r#"<a:txBody><a:bodyPr/><a:p><a:r><a:t>USD m</a:t></a:r></a:p></a:txBody>"#);
    for language in UiLanguage::ALL {
        for (unit, divisor, english, korean) in UNIT_NAMES {
            let c = unit_chart(
                unit,
                divisor,
                DisplayUnitsLabel {
                    text: Some("USD m".to_owned()),
                    rich: Some(&rich),
                    ..DisplayUnitsLabel::default()
                },
            );
            let items = Rig::default().in_language(language).draw_text(&c, W, H);
            assert!(
                !runs_of(&items, "USD m").is_empty(),
                "{unit:?} {language:?}"
            );
            assert!(runs_of(&items, english).is_empty() && runs_of(&items, korean).is_empty());
        }
    }
}

/// A custom divisor names itself `x N` in every language.
#[test]
fn a_custom_unit_names_itself_alike_in_every_language() {
    for language in UiLanguage::ALL {
        let mut c = chart_data(ChartType::Bar, vec![named("One", &[4000.0], "FF0000")]);
        c.value_axis = Some(ChartAxis {
            display_units: Some(DisplayUnits {
                custom: Some(1000.0),
                label: Some(DisplayUnitsLabel::default()),
                ..DisplayUnits::default()
            }),
            ..shown_axis()
        });
        let items = Rig::default().in_language(language).draw_text(&c, W, H);
        assert!(!runs_of(&items, "x 1000").is_empty(), "{language:?}");
    }
}

/// The same language draws the same display list.
#[test]
fn a_language_draws_the_same_pixels_every_time() {
    let c = unit_chart(BuiltInUnit::Millions, 1.0e6, DisplayUnitsLabel::default());
    for language in UiLanguage::ALL {
        let rig = Rig::default().in_language(language);
        assert_eq!(rig.draw_text(&c, W, H), rig.draw_text(&c, W, H));
    }
}
