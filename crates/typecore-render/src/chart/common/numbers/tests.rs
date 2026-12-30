//! What a chart writes a number as, by its code and by where it stands.

use super::*;

fn numbers() -> Numbers {
    Numbers {
        dates: DateSystem::From1900,
        ..Numbers::default()
    }
}

/// `General` is never abbreviated, and a label has eleven characters for it beside the sign.
#[test]
fn a_label_without_a_code_writes_the_number_in_the_room_it_has() {
    let numbers = numbers();
    for (value, text) in [
        (1_500.0, "1500"),
        (16_000.0, "16000"),
        (1_600_000.0, "1600000"),
        (2_000_000_000.0, "2000000000"),
        (-2.5, "-2.5"),
        (0.1 + 0.2, "0.3"),
        (150_000_000_000.0, "1.5E+11"),
        (0.0, "0"),
    ] {
        for code in [None, Some("General"), Some("general")] {
            assert_eq!(numbers.text(value, code), text, "{value} {code:?}");
        }
    }
}

/// The room of a number without a code is one of the place it stands in: 9 characters with the sign beside an axis, 11 with
/// it in the data table, 11 and the sign in a label, 6 and the sign in an equation.
#[test]
fn the_room_of_a_number_is_that_of_its_place() {
    let numbers = numbers();
    let value = -1_234.567_891_23;
    assert_eq!(numbers.on_axis(value, None).text, "-1234.568");
    assert_eq!(numbers.in_table(value, None), "-1234.56789");
    assert_eq!(numbers.text(value, None), "-1234.567891");
    assert_eq!(numbers.in_equation(value, None), "-1234.6");
}

/// A code that is none writes its number by `General`, in the room of its place.
#[test]
fn a_code_that_is_none_writes_by_general() {
    let numbers = numbers();
    for code in ["\"abc", "0 units", "0;0;0;0", "[Rot]0"] {
        assert_eq!(numbers.text(1234.567, Some(code)), "1234.567", "{code}");
        assert_eq!(
            numbers.on_axis(-1_234.567_89, Some(code)).text,
            "-1234.568",
            "{code}"
        );
        assert!(numbers.is_general(Some(code)), "{code}");
    }
    assert!(!numbers.is_general(Some("0.0")));
}

/// An empty code writes nothing but the sign of a negative number.
#[test]
fn an_empty_code_writes_nothing() {
    let numbers = numbers();
    assert_eq!(numbers.text(1234.567, Some("")), "");
    assert_eq!(numbers.text(-5.0, Some("")), "-");
}

/// The colour of the section a number is written by goes with its words.
#[test]
fn a_number_is_in_the_colour_of_its_section() {
    let numbers = numbers();
    let code = Some("[Blue]0.0;[Red]-0.0;0");
    let red = ResolvedColor::opaque(Rgb::new(0xFF, 0, 0));
    let blue = ResolvedColor::opaque(Rgb::new(0, 0, 0xFF));
    for (value, text, color) in [
        (2.5, "2.5", Some(blue)),
        (-2.5, "-2.5", Some(red)),
        (0.0, "0", None),
    ] {
        let written = Written {
            text: text.to_owned(),
            color,
        };
        assert_eq!(numbers.in_label(value, code), written, "{value}");
        assert_eq!(numbers.on_axis(value, code), written, "{value}");
    }
}

/// A share without a code of its own is written in whole percents.
#[test]
fn a_share_is_written_in_whole_percents_where_no_code_says_otherwise() {
    let numbers = numbers();
    for (code, text) in [
        (None, "14%"),
        (Some("General"), "14%"),
        (Some("0 units"), "14%"),
        (Some("0.0%"), "14.3%"),
        (Some("0.00"), "0.14"),
        (Some("0.0\"x\""), "0.1x"),
        (Some(""), ""),
    ] {
        assert_eq!(numbers.share(1.0 / 7.0, code), text, "{code:?}");
    }
}

/// A cell holding `#N/A` is written as such by any code, and a number that is none as nothing.
#[test]
fn a_value_that_is_no_number_is_named_or_left_out() {
    let numbers = numbers();
    for code in [None, Some("0.0"), Some("m/d/yyyy")] {
        assert_eq!(numbers.text(f64::NAN, code), "#N/A", "{code:?}");
        assert_eq!(numbers.text(f64::INFINITY, code), "", "{code:?}");
    }
}

/// The codes PowerPoint 16.114 took the cells of for days, and those it took for numbers, words and times.
#[test]
fn a_code_writes_a_date_where_a_section_holds_one() {
    let numbers = numbers();
    for code in [
        "d",
        "mmm",
        "yyyy",
        "dddd",
        "aaaa",
        "m/d/yyyy h:mm",
        r"[$-409]d\-mmm;@",
        r"d\ mmm\ yyyy",
        "General;d",
        "yyyy-mm-dd",
    ] {
        assert!(numbers.writes_date(code), "{code}");
    }
    for code in [
        "", "General", "0.00", "h:mm", "mm:ss", "[h]:mm", "[mm]:ss", r#"0 "d""#, r"0\d", "[Red]0",
        "0;0;0;@",
    ] {
        assert!(!numbers.writes_date(code), "{code}");
    }
}

/// The days of a chart counting from 1904 are those of that system, and an extended chart counts from the day before the
/// last of 1899.
#[test]
fn a_day_is_that_of_the_system_of_the_chart() {
    let of = |date_1904| {
        let chart = ChartData {
            date_1904,
            ..ChartData::default()
        };
        Numbers::of(&chart, None).text(45_292.0, Some("yyyy-mm-dd"))
    };
    assert_eq!(of(Some(false)), "2024-01-01");
    assert_eq!(of(Some(true)), "2028-01-02");
    assert_eq!(of(None), "2028-01-02");
    let extended = Numbers::extended(None);
    assert_eq!(extended.text(1234.567, Some("m/d/yyyy")), "5/18/1903");
    assert_eq!(extended.text(0.0, Some("m/d/yyyy")), "12/30/1899");
    assert_eq!(extended.text(-5.0, Some("m/d/yyyy")), "");
}

/// The region of a chart's language gives the short date its form, that of the document's text where the chart states none.
#[test]
fn a_short_date_takes_the_form_of_the_region() {
    let written = |stated: Option<&str>, document| {
        let chart = ChartData {
            date_1904: Some(false),
            language: stated.map(str::to_owned),
            ..ChartData::default()
        };
        Numbers::of(&chart, document).text(45_292.0, Some("m/d/yyyy"))
    };
    assert_eq!(written(None, None), "1/1/2024");
    assert_eq!(written(Some("ko-KR"), None), "2024.1.1");
    assert_eq!(written(None, Some("ko-KR")), "2024.1.1");
    assert_eq!(written(Some("en-US"), Some("ko-KR")), "1/1/2024");
}

/// An extended chart refuses the codes with a colour and those with text beside `General`.
#[test]
fn an_extended_chart_reads_fewer_codes() {
    let (chart, extended) = (numbers(), Numbers::extended(None));
    for (code, text) in [("[Red]0", "1235"), ("General\"x\"", "1234.567x")] {
        assert_eq!(chart.text(1234.567, Some(code)), text, "{code}");
        assert_eq!(extended.text(1234.567, Some(code)), "1234.567", "{code}");
    }
}

/// A code is read once, however many numbers it writes.
#[test]
fn a_code_is_read_once() {
    let numbers = numbers();
    for value in 0..1_000 {
        numbers.text(f64::from(value), Some("0.0"));
        numbers.text(f64::from(value), Some("\"none"));
    }
    assert_eq!(numbers.read.borrow().len(), 2);
}
