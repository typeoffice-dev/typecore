use super::*;
use crate::chart::dates::calendar::days_from_civil;

/// `code` written for the serial `serial` of the 1900 system.
fn written(code: &str, serial: f64) -> Option<String> {
    in_language(code, serial, None)
}

fn in_language(code: &str, serial: f64, language: Option<&str>) -> Option<String> {
    let day = days_from_civil(1899, 12, 30) + serial.floor() as i64;
    format_moment(code, Moment { serial, day }, language)
}

/// The codes PowerPoint 16.114 took the cells of for days, and those it took for numbers and words.
#[test]
fn a_code_writes_a_date_where_a_section_holds_one() {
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
        "0;0;0;yyyy",
    ] {
        assert!(writes_date(code), "{code}");
    }
    for code in [
        "", "General", "0.00", "h:mm", "mm:ss", "[h]:mm", "[mm]:ss", r#"0 "d""#, r"0\d", "[Red]0",
        "0;0;0;@", "a/p",
    ] {
        assert!(!writes_date(code), "{code}");
    }
}

#[test]
fn a_moment_is_written_by_the_first_section() {
    // 1 January 2024, a Monday, at 6 in the evening past 5 minutes and 9.25 seconds.
    let evening = 45_292.0 + (18.0 * 3600.0 + 5.0 * 60.0 + 9.25) / 86_400.0;
    for (code, serial, text) in [
        (r"d\ mmm\ yyyy", 45_292.0, "1 Jan 2024"),
        ("m/d/yyyy h:mm", 45_292.0, "1/1/2024 0:00"),
        (r"[$-409]d\-mmm;@", 45_292.0, "1-Jan"),
        ("dddd", 45_292.0, "Monday"),
        ("ddd d", 45_292.0, "Mon 1"),
        ("aaaa", 45_292.0, "Monday"),
        ("d;m", 45_323.0, "1"),
        ("h:mm", 45_292.0, "0:00"),
        ("hh:mm", 45_292.0, "00:00"),
        ("h:mm", evening, "18:05"),
        ("h:mm AM/PM", evening, "6:05 PM"),
        ("h a/p", evening, "6 P"),
        ("mm:ss.00", evening, "05:09.25"),
        ("yyyy-mm-dd hh:mm:ss", evening, "2024-01-01 18:05:09"),
        ("[h]:mm", 1.5, "36:00"),
        ("[mm]:ss", 0.5, "720:00"),
        ("yy mm mmmmm", 45_323.0, "24 02 F"),
        ("_-d*-", 45_292.0, " 1"),
        (r#""Sheet "yyyy"#, 45_292.0, "Sheet 2024"),
    ] {
        assert_eq!(written(code, serial).as_deref(), Some(text), "{code}");
    }
    for code in ["", "General", "General;d", "0.00", r#"0 "d""#] {
        assert_eq!(written(code, 45_292.0), None, "{code}");
    }
}

/// The days of the week a language has the format `aaa` for.
#[test]
fn the_days_of_the_week_are_named_in_the_language_of_the_chart() {
    for (language, long, short) in [
        ("ko-KR", "\u{C6D4}\u{C694}\u{C77C}", "\u{C6D4}"),
        ("ja-JP", "\u{6708}\u{66DC}\u{65E5}", "\u{6708}"),
        ("zh-CN", "\u{661F}\u{671F}\u{4E00}", "\u{5468}\u{4E00}"),
        ("de-DE", "Monday", "Mon"),
    ] {
        let named = |code| in_language(code, 45_292.0, Some(language));
        assert_eq!(named("aaaa").as_deref(), Some(long), "{language}");
        assert_eq!(named("aaa").as_deref(), Some(short), "{language}");
    }
}
