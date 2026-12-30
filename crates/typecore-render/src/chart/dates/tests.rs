use typecore_model::chart::{ChartSeries, ChartType, NumberFormat};

use typecore_data::number_format::{civil_from_days, days_from_civil};

use super::calendar::{day_number, serial_of};
use super::cells::settle_categories;
use super::*;
use crate::chart::common::numbers::Numbers;
use crate::chart::rig::numbered;

fn serial_1900(y: i64, m: u32, d: u32) -> f64 {
    (days_from_civil(y, m, d) - days_from_civil(1899, 12, 30)) as f64
}

/// A chart over a date axis of the base unit `base` whose cells hold `dates` in the format `code`, and one series of
/// the numbers from 1.
fn chart(base: Option<TimeUnit>, code: &str, dates: &[(i64, u32, u32)]) -> ChartData<'static> {
    let numbers: Vec<f64> = dates
        .iter()
        .map(|(y, m, d)| serial_1900(*y, *m, *d))
        .collect();
    ChartData {
        date_1904: Some(false),
        categories: numbers.iter().map(f64::to_string).collect(),
        category_numbers: Some(numbered(code, &numbers)),
        category_axis: Some(ChartAxis {
            kind: AxisKind::Date,
            base_time_unit: base,
            ..Default::default()
        }),
        series: vec![ChartSeries {
            values: (1..=dates.len()).map(|value| value as f64).collect(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// The first date axis of `chart` and the labels it writes one to a slot.
fn labelled(chart: &ChartData<'_>) -> (DateAxis, Vec<String>) {
    let dated = DatedChart::of(chart).expect("a date axis");
    let dates = dated.dates()[0].expect("a date axis").clone();
    let labels = dates.labels(&Numbers::of(chart, None), None, EmptySlots::default());
    (dates, labels)
}

/// [`settle_categories`] in a document whose text is in no language.
fn settle(chart: &mut ChartData<'_>) {
    let numbers = Numbers::of(chart, None);
    settle_categories(chart, &numbers);
}

fn slots(dates: &DateAxis) -> Vec<usize> {
    (0..dates.points()).map(|point| dates.slot(point)).collect()
}

#[test]
fn serials_read_on_both_systems() {
    let (first, second) = (DateSystem::From1900, DateSystem::From1904);
    // 45292 is 2024-01-01 on the 1900 system and 2028-01-02 on 1904.
    for (system, serial, date) in [
        (first, 45_292.0, (2024, 1, 1)),
        (second, 45_292.0, (2028, 1, 2)),
        (first, 1.0, (1900, 1, 1)),
        (first, 59.0, (1900, 2, 28)),
        (first, 61.0, (1900, 3, 1)),
        (second, 0.0, (1904, 1, 1)),
    ] {
        let day = day_number(system, serial).expect("a day");
        assert_eq!(civil_from_days(day), date);
        assert!((serial_of(system, day) - serial).abs() < f64::EPSILON);
    }
}

#[test]
fn a_chart_stating_no_system_reads_1904() {
    let mut c = chart(Some(TimeUnit::Years), "yyyy", &[(2018, 3, 1)]);
    c.date_1904 = None;
    assert_eq!(labelled(&c).1, ["2022"]);
}

#[test]
fn days_lay_out_one_slot_per_day() {
    let c = chart(
        Some(TimeUnit::Days),
        "m-d",
        &[(2024, 1, 1), (2024, 1, 2), (2024, 1, 5), (2024, 1, 20)],
    );
    let (dates, labels) = labelled(&c);
    assert_eq!(labels.len(), 20);
    assert_eq!(slots(&dates), [0, 1, 4, 19]);
    assert_eq!((labels[0].as_str(), labels[19].as_str()), ("1-1", "1-20"));
}

#[test]
fn months_share_a_slot_and_label_every_major_step() {
    let mut c = chart(
        Some(TimeUnit::Months),
        "mmm yy",
        &[(2024, 1, 15), (2024, 2, 10), (2024, 4, 3), (2024, 11, 30)],
    );
    if let Some(axis) = c.category_axis.as_mut() {
        axis.major_unit = Some(2.0);
        axis.major_time_unit = Some(TimeUnit::Months);
    }
    let (dates, labels) = labelled(&c);
    assert_eq!(labels.len(), 11);
    assert_eq!(slots(&dates), [0, 1, 3, 10]);
    assert_eq!(labels[..3], ["Jan 24", "", "Mar 24"]);
    let ticks = dates.ticks(None, EmptySlots::default());
    assert_eq!(ticks.major, [0, 2, 4, 6, 8, 10]);
}

#[test]
fn years_leave_empty_years_as_slots() {
    let c = chart(
        Some(TimeUnit::Years),
        "yyyy",
        &[(2018, 3, 1), (2019, 7, 1), (2021, 1, 1)],
    );
    let (dates, labels) = labelled(&c);
    assert_eq!(labels, ["2018", "2019", "2020", "2021"]);
    assert_eq!(slots(&dates), [0, 1, 3]);
}

/// A place along the axis stands for as many days of the calendar as lie before it, a part of a slot for as much of
/// the days that slot holds.
#[test]
fn the_places_along_a_date_axis_stand_for_the_days_of_the_calendar() {
    let days = |base, dates: &[(i64, u32, u32)]| {
        let dates = labelled(&chart(Some(base), "mmm", dates)).0;
        move |place: f64| dates.days_to(place)
    };
    // From the first of January 2024: December 2023 lies before it, and that February has 29 days.
    let months = days(TimeUnit::Months, &[(2024, 1, 15), (2024, 3, 2)]);
    let places = [
        (1.0, 1.0),
        (1.5, 16.5),
        (2.0, 32.0),
        (3.0, 61.0),
        (0.0, -30.0),
    ];
    for (place, day) in places {
        assert!(
            (months(place) - day).abs() < 1e-9,
            "{place}: {}",
            months(place)
        );
    }
    let years = days(TimeUnit::Years, &[(2024, 1, 1), (2026, 1, 1)]);
    assert_eq!([years(2.0), years(3.0)], [367.0, 732.0]);
    let single = days(TimeUnit::Days, &[(2024, 1, 1), (2024, 1, 5)]);
    assert_eq!([single(1.0), single(2.75), single(-3.0)], [1.0, 2.75, -3.0]);
    assert!(months(1e12).is_finite() && months(-1e12) < months(0.0));
}

/// The points stand in the order of their days, those of one day as they are written, and one without a day is left
/// out with everything it states.
#[test]
fn the_points_of_a_date_axis_stand_in_the_order_of_their_days() {
    let days = [(2024, 1, 9), (2024, 1, 1), (2024, 1, 5), (2024, 1, 1)];
    let mut c = chart(None, "d mmm", &days);
    let cells = c.category_numbers.as_mut().expect("cells");
    cells.names.push(PointName::Text(String::new()));
    c.series[0].values.push(5.0);
    let dated = DatedChart::of(&c).expect("a date axis");
    assert_eq!(dated.chart.series[0].values, [2.0, 4.0, 3.0, 1.0]);
    let dates = dated.dates()[0].expect("a date axis");
    assert_eq!(dates.order.places(), [1, 3, 2, 0]);
    assert_eq!(slots(dates), [0, 0, 4, 8]);
    let numbers = Numbers::of(&c, None);
    let names: Vec<_> = (0..5)
        .map(|point| dates.name(&numbers, &c, point))
        .collect();
    let named = ["1 Jan", "1 Jan", "5 Jan", "9 Jan"].map(|name| Some(name.to_owned()));
    assert_eq!(names[..4], named);
    assert_eq!(names[4], None);
}

/// The empty slots a forecast or error bars take at the ends of the axis are named by their days.
#[test]
fn the_empty_slots_of_a_date_axis_carry_their_days() {
    let c = chart(None, "d mmm", &[(2024, 1, 1), (2024, 1, 3)]);
    let (dates, _) = labelled(&c);
    let empty = EmptySlots {
        before: 1,
        after: 2,
    };
    let numbers = Numbers::of(&c, None);
    let labels = dates.labels(&numbers, None, empty);
    let days = ["31 Dec", "1 Jan", "2 Jan", "3 Jan", "4 Jan", "5 Jan"];
    assert_eq!(labels, days);
    assert_eq!(dates.first_label(&numbers, empty), "31 Dec");
    let ticks = dates.ticks(Some((TimeUnit::Days, 2.0)), empty);
    assert_eq!(ticks.major, [0, 2, 4, 6]);
}

/// Each pair of axes has a category axis of its own, that of the second pair where it is drawn.
#[test]
fn the_second_pair_stands_along_its_own_axis_where_it_is_drawn() {
    let mut c = chart(None, "d mmm", &[(2024, 1, 5), (2024, 1, 1)]);
    let mut second = c.series[0].clone();
    second.axis_group = Some(AxisGroup::Secondary);
    c.series.push(second);
    let values = |c: &ChartData<'_>| -> [Vec<f64>; 2] {
        let dated = DatedChart::of(c).expect("a date axis");
        [0, 1].map(|series| dated.chart.series[series].values.clone())
    };
    let (by_day, by_place) = (vec![2.0, 1.0], vec![1.0, 2.0]);
    assert_eq!(values(&c), [by_day.clone(), by_day.clone()]);
    for (deleted, own) in [(true, &by_day), (false, &by_place)] {
        c.secondary_category_axis = Some(ChartAxis {
            delete: Some(deleted),
            ..ChartAxis::default()
        });
        assert_eq!(values(&c), [by_day.clone(), own.clone()], "{deleted}");
    }
}

#[test]
fn a_category_axis_or_text_categories_lay_out_nothing() {
    let days = &[(2024, 1, 1)];
    let mut c = chart(Some(TimeUnit::Days), "d", days);
    c.category_numbers = None;
    assert!(DatedChart::of(&c).is_none());
    let mut c = chart(Some(TimeUnit::Days), "d", days);
    c.category_axis.as_mut().unwrap().kind = AxisKind::Category;
    assert!(DatedChart::of(&c).is_none());
}

/// Which category axes count days: the cells decide for one that chooses its kind by itself, and one that does not is
/// the kind it is written as, but for words and a radar chart.
#[test]
fn the_cells_of_the_categories_settle_the_kind_of_their_axis() {
    use AxisKind::{Category, Date};
    let settled = |kind, auto, code: &str| {
        let mut c = chart(None, code, &[(2024, 1, 1)]);
        c.category_axis = Some(ChartAxis {
            kind,
            auto,
            ..ChartAxis::default()
        });
        settle(&mut c);
        c.category_axis.map(|axis| axis.kind)
    };
    for (written, auto, code, kind) in [
        (Category, Some(true), "d mmm", Date),
        (Category, None, "d mmm", Date),
        (Category, Some(false), "d mmm", Category),
        (Category, Some(true), "h:mm", Category),
        (Date, None, "General", Category),
        (Date, Some(true), "0.00", Category),
        (Date, Some(false), "General", Date),
        (Date, Some(false), "d mmm", Date),
    ] {
        let what = format!("{written:?} {auto:?} {code}");
        assert_eq!(settled(written, auto, code), Some(kind), "{what}");
    }
    let mut words = chart(None, "d mmm", &[(2024, 1, 1)]);
    words.category_numbers = None;
    let mut radar = chart(None, "d mmm", &[(2024, 1, 1)]);
    radar.chart_type = ChartType::Radar;
    for mut c in [words, radar] {
        settle(&mut c);
        assert_eq!(c.category_axis.map(|axis| axis.kind), Some(Category));
    }
}

/// An axis of categories writes the numbers of its cells in the format it states, or in theirs where it takes it.
#[test]
fn a_category_axis_writes_numbers_in_a_format() {
    let written = |stated: Option<(&str, bool)>, cells_code: &str, number: f64| {
        let mut c = chart(None, cells_code, &[]);
        c.category_numbers = Some(numbered(cells_code, &[number]));
        c.category_axis = Some(ChartAxis {
            auto: Some(false),
            number_format: stated.map(|(code, linked)| NumberFormat {
                format_code: code.to_owned(),
                source_linked: Some(linked),
            }),
            ..ChartAxis::default()
        });
        settle(&mut c);
        c.categories
    };
    assert_eq!(written(None, "0.00", 2.5), ["2.50"]);
    assert_eq!(written(Some(("0.0", true)), "0.00", 2.5), ["2.50"]);
    assert_eq!(written(Some(("0.0", false)), "0.00", 2.5), ["2.5"]);
    assert_eq!(written(None, "h:mm", 45_292.0), ["0:00"]);
    assert_eq!(written(None, r#"0 "d""#, 45_292.0), ["45292 d"]);
    assert_eq!(
        written(Some(("d mmm yyyy", false)), "General", 45_292.0),
        ["1 Jan 2024"]
    );
}

#[test]
fn a_hostile_major_unit_stays_bounded() {
    let mut c = chart(Some(TimeUnit::Days), "d", &[(2024, 1, 1), (2024, 1, 9)]);
    for unit in [TimeUnit::Days, TimeUnit::Months, TimeUnit::Years] {
        if let Some(axis) = c.category_axis.as_mut() {
            axis.major_unit = Some(1e300);
            axis.major_time_unit = Some(unit);
        }
        let (_, labels) = labelled(&c);
        assert_eq!(labels.len(), 9);
        assert_eq!(labels[0], "1");
        assert!(labels[1..].iter().all(String::is_empty));
    }
}

#[test]
fn serials_far_apart_lay_out_nothing() {
    let mut c = chart(Some(TimeUnit::Days), "d", &[(2024, 1, 1)]);
    c.category_numbers = Some(numbered("d", &[1.0, 9_000_000.0]));
    assert!(DatedChart::of(&c).is_none());
    c.category_numbers = Some(numbered("d", &[1e300]));
    assert!(DatedChart::of(&c).is_none());
}

/// A code that is none, one longer than a cell holds among them, writes the numbers of the days by `General`.
#[test]
fn a_code_that_is_none_writes_the_numbers_of_the_days() {
    let days = [(2024, 1, 1), (2024, 1, 9)];
    for code in [&format!("d{}", "-".repeat(100_000)), "\"d", "d;d;d;d"] {
        let c = chart(Some(TimeUnit::Days), code, &days);
        assert_eq!(labelled(&c).1[0], "45292");
    }
}
