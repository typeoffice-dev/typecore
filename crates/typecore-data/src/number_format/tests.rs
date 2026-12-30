//! The codes PowerPoint 16.114 for Mac drew, each value beside the words it had in a chart.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{DateSystem, General, NumberFormat, Region, Rgb, Writing, Written};

/// The words of a table's cell: its blanks and its colour as `table.py` of the probe writes them.
fn words(cell: &str) -> (String, Option<Rgb>) {
    let (text, color) = match cell.split_once("{#") {
        Some((text, color)) => (text, Some(color.trim_end_matches('}'))),
        None => (cell, None),
    };
    let color = color.map(|color| {
        let number = u32::from_str_radix(color, 16).unwrap();
        let [_, red, green, blue] = number.to_be_bytes();
        [red, green, blue]
    });
    (text.replace('␣', " ").replace('␉', "\t"), color)
}

fn table() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/number-formats/readings.tsv");
    fs::read_to_string(path).unwrap()
}

/// What a chart draws `value` as: a code that is none is `General`.
fn drawn(code: &str, value: f64, dates: DateSystem) -> Written {
    let by = Writing {
        dates,
        general: General::LABEL,
    };
    let format = NumberFormat::read(code, Region::Korea)
        .unwrap_or_else(|_| NumberFormat::read("General", Region::Korea).unwrap());
    format.write(value, &by).unwrap_or_default()
}

/// Codes whose words are not PowerPoint's, by what they start with or what they are, and why.
fn is_set_aside(code: &str, value: f64) -> bool {
    // Lunisolar calendars are counted by tables of their own; their days are written in the Gregorian calendar.
    let lunisolar = ["[$-10E", "[$-10F", "[$-111", "[$-112", "[$-113"];
    // On a machine set to Korean PowerPoint names the Hebrew months in Korean; they are written in Hebrew.
    let hebrew_names = code.starts_with("[$-108") && code.contains("mmm");
    // So far from today PowerPoint counts the Hebrew and the Persian calendar some days off their rules.
    let far = ["[$-108", "[$-116"];
    let last_day = value == 2_958_465.0 && far.iter().any(|start| code.starts_with(start));
    // PowerPoint takes the zero of `08` for a place and draws the 8 as a blank.
    let broken_denominator = code == "# ?/08";
    // PowerPoint draws other letters than those of the month.
    let broken_letters = code.starts_with("[$-F419]");
    // PowerPoint reads a longer code than a cell may hold.
    let too_long = code.chars().count() > 255 && code.starts_with("000");
    lunisolar.iter().any(|start| code.starts_with(start))
        || hebrew_names
        || last_day
        || broken_denominator
        || broken_letters
        || too_long
}

/// Whether `ours` is what a page holds as `read`: it draws a blank at the end of a label behind a digit alone.
fn is_read(ours: &str, read: &str) -> bool {
    let shown = ours.trim_end_matches(' ');
    let drawn = shown.ends_with(|c: char| c.is_ascii_digit());
    ours == read || !drawn && shown == read
}

#[test]
fn a_chart_writes_what_powerpoint_drew() {
    let table = table();
    let mut group = "";
    let mut dates = DateSystem::From1900;
    let mut values: Vec<f64> = Vec::new();
    let mut differ: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut read = 0;
    for line in table.lines() {
        let mut cells = line.split('\t');
        let code = cells.next().unwrap();
        if let Some(name) = code.strip_prefix("== ") {
            group = name;
            dates = match cells.next() {
                Some("1904") => DateSystem::From1904,
                _ => DateSystem::From1900,
            };
            values = cells.map(|value| value.parse().unwrap()).collect();
            continue;
        }
        let code = code.replace('␉', "\t");
        for (value, cell) in values.iter().zip(cells) {
            if cell == "~" || is_set_aside(&code, *value) {
                continue;
            }
            read += 1;
            let (text, color) = words(cell);
            let ours = drawn(&code, *value, dates);
            let black = [0, 0, 0];
            if !is_read(&ours.text, &text)
                || !text.is_empty() && ours.color.unwrap_or(black) != color.unwrap_or(black)
            {
                differ.entry(group).or_default().push(format!(
                    "{code:?} {value}: {text:?} {color:?}, ours {:?} {:?}",
                    ours.text, ours.color
                ));
            }
        }
    }
    let count: usize = differ.values().map(Vec::len).sum();
    let mut out = format!("{count} of {read} differ\n");
    for (group, lines) in &differ {
        out += &format!("== {group}: {}\n", lines.len());
        for line in lines {
            out += &format!("  {line}\n");
        }
    }
    assert!(differ.is_empty(), "{out}");
}

/// PowerPoint 16.114 for Mac drew these in extended charts on a machine set to Korean.
#[test]
fn an_extended_chart_writes_a_code_as_it_stands() {
    let by = Writing {
        dates: DateSystem::From1899,
        general: General::LABEL,
    };
    for (code, value, text) in [
        ("m/d/yyyy", 3000.0, "3/18/1908"),
        ("m/d/yyyy", 1234.567, "5/18/1903"),
        ("m/d/yyyy", 0.0, "12/30/1899"),
        ("mmm-yy", 3000.0, "Mar-08"),
        ("mmm-yy", 0.0, "Dec-99"),
        ("[h]:mm", 1234.567, "29629:36"),
        ("h:mm AM/PM", 1234.567, "1:36 PM"),
        ("[$-412]mmmm", 0.0, "12월"),
        ("aaaa", 3000.0, "수요일"),
        ("aaaa", 0.0, "토요일"),
        (
            "[$-F800]dddd, mmmm dd, yyyy",
            0.0,
            "1899년 12월 30일 토요일",
        ),
        ("[$-411]ggge", 3000.0, "明治41"),
        ("@", 1234.567, "1234.567"),
        ("# ?/?", 1234.567, "1234 4/7"),
        ("[>=1000]0.0,\"K\";0", 1234.567, "1.2K"),
        ("_(\"₽\"* #,##0_)", 1234.567, " ₽1,235 "),
    ] {
        let format = NumberFormat::read_extended(code, Region::Korea).unwrap();
        let written = format.write(value, &by).unwrap();
        assert_eq!(written.text, text, "{code} {value}");
        assert_eq!(written.color, None);
    }
    let date = NumberFormat::read_extended("m/d/yyyy", Region::Korea).unwrap();
    assert_eq!(date.write(-1000.0, &by), None);
    for code in [
        "[Red]0",
        "#,##0_);[Red](#,##0)",
        "General\"x\"",
        "General\\%",
        "[DBNum1]General",
        "\"abc",
        "0 units",
        "0;0;0;0",
    ] {
        assert!(
            NumberFormat::read_extended(code, Region::Korea).is_err(),
            "{code}"
        );
    }
}

#[test]
fn general_alone_has_the_room_of_its_place() {
    let is_general = |code| {
        NumberFormat::read(code, Region::Other)
            .unwrap()
            .is_general()
    };
    assert!(is_general("General"));
    for code in [
        "General\"x\"",
        "[Red]General",
        "[>0]General",
        "[DBNum1]General",
        "General;General",
        "General;@",
        "@",
        "0",
    ] {
        assert!(!is_general(code), "{code}");
    }
}

/// The codes whose cells PowerPoint 16.114 for Mac took for days along a category axis, and those it took for names.
#[test]
fn a_code_writes_a_date_where_a_section_holds_a_part_of_one() {
    let writes_date = |code| {
        NumberFormat::read(code, Region::Korea)
            .unwrap()
            .writes_date()
    };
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
        "[$-F800]dddd",
    ] {
        assert!(writes_date(code), "{code}");
    }
    for code in [
        "General",
        "0.00",
        "h:mm",
        "mm:ss",
        "[h]:mm",
        "[mm]:ss",
        r#"0 "d""#,
        r"0\d",
        "[Red]0",
        "0;0;0;@",
        "[$-F400]h",
    ] {
        assert!(!writes_date(code), "{code}");
    }
}
