//! Tests of what a cache gives a chart.

use super::*;

/// The name of a series is drawn again in the label of every point.
#[test]
fn a_name_is_held_to_whole_characters() {
    let name = "가".repeat(NAME_CHARACTERS);
    assert_eq!(held(Some(&name)).as_ref(), Some(&name));
    assert_eq!(held(Some(&format!("{name}나"))), Some(name));
    assert_eq!(held(None), None);
}

#[test]
fn a_format_no_cell_holds_is_none() {
    let format = "#".repeat(255);
    assert_eq!(cell_format(Some(&format)).as_ref(), Some(&format));
    assert_eq!(cell_format(Some(&format!("{format}0"))), None);
    assert_eq!(cell_format(Some("")), None);
}

fn numeric(points: &[(i64, &str)], counted: Option<i64>) -> c::NumData {
    c::NumData {
        pt_count: counted.map(|n| {
            Box::new(c::UnsignedInt {
                val: Some(n),
                ..c::UnsignedInt::default()
            })
        }),
        pt: points
            .iter()
            .map(|(idx, v)| c::NumVal {
                idx: Some(*idx),
                v: Some((*v).to_owned()),
                ..c::NumVal::default()
            })
            .collect(),
        ..c::NumData::default()
    }
}

/// The values with a blank as `None`, which compare.
fn read(data: &c::NumData) -> Vec<Option<f64>> {
    numbers(Some(data))
        .into_iter()
        .map(|v| (!v.is_nan()).then_some(v))
        .collect()
}

/// A blank cell has no point in the cache and `#N/A` has one: both read as blanks, and
/// only the second is told.
#[test]
fn a_point_stands_where_its_index_puts_it() {
    let mut data = numeric(&[(4, "10"), (1, "20"), (2, "#N/A")], Some(7));
    assert_eq!(
        read(&data),
        [None, Some(20.0), None, None, Some(10.0), None, None]
    );
    assert_eq!(not_available(Some(&data)), [2]);
    data.format_code = Some("0.0".to_owned());
    assert_eq!(cell_formats(Some(&data)).own, []);
    data.pt[0].format_code = Some("0%".to_owned());
    let formats = cell_formats(Some(&data));
    let codes = [1, 4, 6].map(|point| formats.at(point));
    assert_eq!(codes, [Some("0.0"), Some("0%"), Some("0.0")]);
}

/// The points past the count are kept, and a count or an index far past the points held
/// makes no list as long as itself.
#[test]
fn the_list_is_as_long_as_its_points_need() {
    assert_eq!(read(&numeric(&[(0, "1"), (1, "2")], Some(1))).len(), 2);
    assert_eq!(read(&numeric(&[(0, "1"), (1, "2")], None)).len(), 2);
    let counted = numbers(Some(&numeric(&[(0, "1")], Some(4_000_000_000))));
    assert_eq!(counted.len(), 1 + MAX_BLANKS);
    let far = numbers(Some(&numeric(&[(0, "1"), (4_000_000_000, "2")], None)));
    assert_eq!(far, [1.0]);
}

/// The cells of categories that hold numbers are kept beside their texts: the numbers with the code each
/// is shown in, and the text a cell holds in place of one.
#[test]
fn categories_of_numbers_keep_their_cells() {
    let mut data = numeric(&[(0, "45292"), (2, "45352"), (3, "soon")], None);
    data.format_code = Some("d mmm".to_owned());
    data.pt[1].format_code = Some("yyyy".to_owned());
    let choice = c::AxDataSourceChoiceChoice::NumLit(Box::new(data));
    let source = c::AxDataSource {
        choice: Some(choice),
        ..c::AxDataSource::default()
    };
    let mut read = categories([None, Some(&source)]);
    read.hold(5);
    assert_eq!(read.labels, ["45292", "", "45352", "soon", ""]);
    let numbers = read.numbers.expect("cells of numbers");
    assert_eq!(numbers.format.as_deref(), Some("d mmm"));
    let number = |value, format: &str| PointName::Number {
        value,
        format: Some(format.to_owned()),
    };
    let text = |text: &str| PointName::Text(text.to_owned());
    let expected = [
        number(45_292.0, "d mmm"),
        text(""),
        number(45_352.0, "yyyy"),
        text("soon"),
        text(""),
    ];
    assert_eq!(numbers.names, expected);
}

/// The labels left out stand empty at their own category.
#[test]
fn a_label_stands_at_its_own_category() {
    let label = |idx: i64, v: &str| c::StrVal {
        idx: Some(idx),
        v: Some(v.to_owned()),
        ..c::StrVal::default()
    };
    assert_eq!(strings(&[label(3, "D"), label(0, "A")]), ["A", "", "", "D"]);
}
