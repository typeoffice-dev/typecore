use super::*;
use typecore_model::chart::{ChartAxis, NumberFormat};

fn serial_1900(y: i64, m: u32, d: u32) -> String {
    (days_from_civil(y, m, d) - days_from_civil(1899, 12, 30)).to_string()
}

fn chart(base: Option<TimeUnit>, format: &str, dates: &[(i64, u32, u32)]) -> ChartData<'static> {
    ChartData {
        date_1904: Some(false),
        categories: dates
            .iter()
            .map(|(y, m, d)| serial_1900(*y, *m, *d))
            .collect(),
        category_axis: Some(ChartAxis {
            kind: AxisKind::Date,
            base_time_unit: base,
            number_format: Some(NumberFormat {
                format_code: format.to_owned(),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// A number is written as a date where its format writes one, and not where the format is a number's,
/// writes a time of day or is longer than a spreadsheet accepts.
#[test]
fn a_serial_is_written_by_a_format_of_dates() {
    let chart = chart(None, "General", &[]);
    let text = |code: &str| serial_text(&chart, code, 45_292.0);
    assert_eq!(text(r"yyyy\-mm\-dd").as_deref(), Some("2024-01-01"));
    assert_eq!(
        text("[$-x-sysdate]d mmm yyyy;@").as_deref(),
        Some("1 Jan 2024")
    );
    assert_eq!(text(r#""Sheet "yyyy"#).as_deref(), Some("Sheet 2024"));
    let long = "y".repeat(MAX_FORMAT_CHARS + 1);
    for code in [
        "General",
        "0.00",
        "h:mm",
        "yyyy-mm-dd hh:mm",
        "[h]:mm",
        "[mm]:ss",
        "",
        &long,
    ] {
        assert_eq!(text(code), None, "{code}");
    }
    assert_eq!(serial_text(&chart, "yyyy", f64::NAN), None);
}

#[test]
fn civil_round_trips() {
    for day in [-800_000, -1, 0, 1, 19_723, 60_000] {
        let (y, m, d) = civil_from_days(day);
        assert_eq!(days_from_civil(y, m, d), day);
    }
    assert_eq!(civil_from_days(days_from_civil(2024, 1, 1)), (2024, 1, 1));
}

#[test]
fn serials_read_on_both_systems() {
    // 45292 is 2024-01-01 on the 1900 system and 2028-01-02 on 1904.
    let day = DateSystem { from_1904: false }.day_number(45292.0).unwrap();
    assert_eq!(civil_from_days(day), (2024, 1, 1));
    let day = DateSystem { from_1904: true }.day_number(45292.0).unwrap();
    assert_eq!(civil_from_days(day), (2028, 1, 2));
    let day = DateSystem { from_1904: false }.day_number(1.0).unwrap();
    assert_eq!(civil_from_days(day), (1900, 1, 1));
}

#[test]
fn a_chart_stating_no_system_reads_1904() {
    let mut c = chart(Some(TimeUnit::Years), "yyyy", &[(2018, 3, 1)]);
    c.date_1904 = None;
    let dated = dated_chart(&c, None).unwrap();
    assert_eq!(dated.chart.categories, vec!["2022".to_owned()]);
}

#[test]
fn days_lay_out_one_slot_per_day() {
    let c = chart(
        Some(TimeUnit::Days),
        "m-d",
        &[(2024, 1, 1), (2024, 1, 2), (2024, 1, 5), (2024, 1, 20)],
    );
    let dated = dated_chart(&c, None).unwrap();
    assert_eq!(dated.chart.categories.len(), 20);
    assert_eq!(
        (0..4).map(|i| dated.slot(i)).collect::<Vec<_>>(),
        [0, 1, 4, 19]
    );
    assert_eq!(dated.chart.categories[0], "1-1");
    assert_eq!(dated.chart.categories[19], "1-20");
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
    let dated = dated_chart(&c, None).unwrap();
    assert_eq!(dated.chart.categories.len(), 11);
    assert_eq!(
        (0..4).map(|i| dated.slot(i)).collect::<Vec<_>>(),
        [0, 1, 3, 10]
    );
    assert_eq!(dated.chart.categories[0], "Jan 24");
    assert_eq!(dated.chart.categories[1], "");
    assert_eq!(dated.chart.categories[2], "Mar 24");
    assert_eq!(dated.chart.category_axis.unwrap().tick_mark_skip, Some(2));
}

#[test]
fn years_leave_empty_years_as_slots() {
    let c = chart(
        Some(TimeUnit::Years),
        "yyyy",
        &[(2018, 3, 1), (2019, 7, 1), (2021, 1, 1)],
    );
    let dated = dated_chart(&c, None).unwrap();
    assert_eq!(dated.chart.categories, ["2018", "2019", "2020", "2021"]);
    assert_eq!(dated.slot(2), 3);
}

#[test]
fn a_category_axis_or_text_categories_lay_out_nothing() {
    let mut c = chart(Some(TimeUnit::Days), "d", &[(2024, 1, 1)]);
    c.categories = vec!["Q1".into()];
    assert!(dated_chart(&c, None).is_none());
    let mut c = chart(Some(TimeUnit::Days), "d", &[(2024, 1, 1)]);
    c.category_axis.as_mut().unwrap().kind = AxisKind::Category;
    assert!(dated_chart(&c, None).is_none());
}

#[test]
fn a_hostile_major_unit_stays_bounded() {
    let mut c = chart(Some(TimeUnit::Days), "d", &[(2024, 1, 1), (2024, 1, 9)]);
    for unit in [TimeUnit::Days, TimeUnit::Months, TimeUnit::Years] {
        if let Some(axis) = c.category_axis.as_mut() {
            axis.major_unit = Some(1e300);
            axis.major_time_unit = Some(unit);
        }
        let dated = dated_chart(&c, None).unwrap();
        assert_eq!(dated.chart.categories.len(), 9);
        assert_eq!(dated.chart.categories[0], "1");
        assert!(dated.chart.categories[1..].iter().all(String::is_empty));
    }
}

#[test]
fn serials_far_apart_lay_out_nothing() {
    let mut c = chart(Some(TimeUnit::Days), "d", &[(2024, 1, 1)]);
    c.categories = vec!["1".into(), "9000000".into()];
    assert!(dated_chart(&c, None).is_none());
    c.categories = vec!["1e300".into()];
    assert!(dated_chart(&c, None).is_none());
}

#[test]
fn date_codes_format() {
    let day = days_from_civil(2024, 3, 5);
    assert_eq!(
        format_date("yyyy-mm-dd", day).as_deref(),
        Some("2024-03-05")
    );
    assert_eq!(format_date("d mmmm yy", day).as_deref(), Some("5 March 24"));
    assert_eq!(
        format_date("ddd\\,\" the \"d", day).as_deref(),
        Some("Tue, the 5")
    );
    assert_eq!(format_date("0.00", day), None);
}

/// A format code longer than a spreadsheet accepts is not written into
/// every slot's label; the axis labels with the default code instead.
#[test]
fn an_overlong_format_code_is_not_copied_into_every_label() {
    let long = format!("d{}", "0".repeat(100_000));
    let c = chart(Some(TimeUnit::Days), &long, &[(2024, 1, 1), (2024, 1, 9)]);
    let dated = dated_chart(&c, None).unwrap();
    assert_eq!(dated.chart.categories[0], "1/1/2024");
    let fits = format!("d{}", "0".repeat(MAX_FORMAT_CHARS - 1));
    let c = chart(Some(TimeUnit::Days), &fits, &[(2024, 1, 1), (2024, 1, 9)]);
    let dated = dated_chart(&c, None).unwrap();
    assert_eq!(dated.chart.categories[0].len(), MAX_FORMAT_CHARS);
}
