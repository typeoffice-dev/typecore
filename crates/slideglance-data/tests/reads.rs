//! Workbooks, CSV files and JSON read as a deck reads them: the cells, names and dates a
//! workbook holds, and what `cell()`, `table()`, `rows()` and a row's reads answer and find.

mod common;

use common::workbook::{BookSpec, C, s, sheet, xlsx};
use slideglance_data::{
    Area, Cell, CellOptions, Data, DataError, DataLimits, Header, Limit, Problem, RowRead, Value,
    read,
};

fn sales() -> Data {
    let book = BookSpec {
        sheets: vec![
            sheet(
                "실적",
                vec![
                    vec![s("지역"), s("1분기"), s("2분기")],
                    vec![s("서울"), C::N(1200000000.0), C::N(1350000000.0)],
                    vec![
                        C::Rich("부".into(), "산".into()),
                        C::N(800000000.0),
                        C::E("#DIV/0!".into()),
                    ],
                    vec![
                        C::Inline("대구".into()),
                        C::F("B2*2".into(), None),
                        C::N(0.0),
                    ],
                ],
            ),
            sheet(
                "분기 실적",
                vec![vec![C::Date(45366.0), C::B(true), C::CustomDate(45366.0)]],
            ),
        ],
        names: vec![
            ("매출_서울".into(), None, "실적!$B$2".into()),
            ("표".into(), None, "'분기 실적'!$A$1:$C$1".into()),
            ("깨진".into(), None, "#REF!".into()),
        ],
        date1904: false,
    };
    read("data/매출.xlsx", &xlsx(&book), None, &DataLimits::default()).unwrap()
}

fn text(t: &str) -> Value {
    Value::Text(t.to_string())
}

#[test]
fn a_workbook_reads_its_cells_rich_strings_dates_errors_and_formulas() {
    let Data::Workbook(book) = sales() else {
        panic!("a workbook")
    };
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "실적");
    // A rich string's runs are joined and its phonetic run is left out.
    assert_eq!(sheet.get((2, 0)), Some(&Cell::Text("부산".into())));
    assert_eq!(sheet.get((3, 0)), Some(&Cell::Text("대구".into())));
    assert_eq!(sheet.get((2, 2)), Some(&Cell::Error("#DIV/0!".into())));
    assert_eq!(sheet.get((3, 1)), Some(&Cell::NoValue));
    let dates = &book.sheets[1];
    assert_eq!(dates.get((0, 0)), Some(&Cell::Date(45366.0)));
    assert_eq!(dates.get((0, 1)), Some(&Cell::Bool(true)));
    assert_eq!(dates.get((0, 2)), Some(&Cell::Date(45366.0)));
    assert_eq!(book.names.len(), 3);
}

#[test]
fn cell_reads_a_value_formatted_divided_or_as_it_is() {
    let data = sales();
    let read = data.cell(
        "실적!B2",
        CellOptions {
            format: Some("#,##0억"),
            divide: Some(100000000.0),
        },
    );
    assert_eq!(read.value, text("12억"));
    assert!(read.problems.is_empty());
    assert_eq!(read.at.unwrap().text(), "실적!B2");
    assert_eq!(
        data.cell("B2", CellOptions::default()).value,
        Value::Number(1200000000.0)
    );
    assert_eq!(
        data.cell("매출_서울", CellOptions::default()).value,
        Value::Number(1200000000.0)
    );
    // A date reads as YYYY-MM-DD without a format, and by its format with one.
    assert_eq!(
        data.cell("'분기 실적'!A1", CellOptions::default()).value,
        text("2024-03-15")
    );
    assert_eq!(
        data.cell(
            "'분기 실적'!A1",
            CellOptions {
                format: Some("yyyy.m.d"),
                divide: None
            }
        )
        .value,
        text("2024.3.15")
    );
    assert_eq!(
        data.cell("'분기 실적'!B1", CellOptions::default()).value,
        Value::Bool(true)
    );
}

#[test]
fn a_reference_that_names_nothing_reads_ref_and_says_what_it_could_mean() {
    let data = sales();
    let read = data.cell("실젹!B2", CellOptions::default());
    assert_eq!(read.value, text("#REF!"));
    match &read.problems[..] {
        [Problem::Reference { candidates, .. }] => {
            assert_eq!(candidates, &["실적".to_string(), "분기 실적".to_string()]);
        }
        other => panic!("{other:?}"),
    }
    let read = data.cell("매출_부산", CellOptions::default());
    assert!(
        matches!(&read.problems[..], [Problem::Reference { candidates, .. }] if candidates.contains(&"매출_서울".to_string()))
    );
    assert!(matches!(
        &data.cell("깨진", CellOptions::default()).problems[..],
        [Problem::Reference { .. }]
    ));
    assert!(matches!(
        &data.cell("A1:B2", CellOptions::default()).problems[..],
        [Problem::Reference { .. }]
    ));
    assert!(matches!(
        &data.cell("A1:", CellOptions::default()).problems[..],
        [Problem::Reference { .. }]
    ));
}

#[test]
fn empty_formula_and_error_cells_are_reported() {
    let data = sales();
    let read = data.cell("C3", CellOptions::default());
    assert_eq!(read.value, text("#DIV/0!"));
    assert_eq!(
        read.problems,
        vec![Problem::Error {
            cell: "C3".into(),
            error: "#DIV/0!".into()
        }]
    );
    assert_eq!(
        data.cell("B4", CellOptions::default()).problems,
        vec![Problem::Missing { cell: "B4".into() }]
    );
    assert_eq!(
        data.cell("Z9", CellOptions::default()).problems,
        vec![Problem::Missing { cell: "Z9".into() }]
    );
}

#[test]
fn table_gives_categories_and_series_and_reports_what_is_not_a_number() {
    let data = sales();
    let read = data.table("실적!A1:C4", Header::Row);
    let table = read.value;
    assert_eq!(
        table.categories,
        vec![text("서울"), text("부산"), text("대구")]
    );
    assert_eq!(table.series.len(), 2);
    assert_eq!(table.series[0].0, text("1분기"));
    assert_eq!(
        table.series[0].1,
        vec![
            Value::Number(1200000000.0),
            Value::Number(800000000.0),
            Value::Null
        ]
    );
    assert_eq!(
        read.problems,
        vec![
            Problem::Missing { cell: "B4".into() },
            Problem::Error {
                cell: "C3".into(),
                error: "#DIV/0!".into()
            },
        ]
    );
    let by_column = data.table("실적!A1:C2", Header::Column).value;
    assert_eq!(by_column.categories, vec![text("1분기"), text("2분기")]);
    assert_eq!(by_column.series[0].0, text("서울"));
    let none = data.table("실적!B2:C2", Header::None).value;
    assert_eq!(none.categories, vec![Value::Number(2.0)]);
    assert_eq!(none.series[1].0, text("C"));
    // Text among the values is a type mismatch and an empty point.
    let typed = data.table("실적!A2:B2", Header::None);
    assert!(matches!(&typed.problems[..], [Problem::Type { cell, .. }] if cell == "A2"));
    assert_eq!(typed.value.series[0].1, vec![Value::Null]);
}

#[test]
fn rows_key_their_rows_and_a_row_reads_a_column_by_name() {
    let data = sales();
    let read = data.rows("실적!A1:C4", Some("지역"));
    assert!(read.problems.is_empty());
    let keys: Vec<Value> = read.value.iter().map(|r| r.key.clone()).collect();
    assert_eq!(keys, vec![text("서울"), text("부산"), text("대구")]);
    assert_eq!(
        data.row_cell("실적!A1:C4", 0, "1분기", RowRead::Text(Some("#,##0")))
            .value,
        text("1,200,000,000")
    );
    assert_eq!(
        data.row_cell("실적!A1:C4", 1, "1분기", RowRead::Value)
            .value,
        Value::Number(800000000.0)
    );
    assert_eq!(
        data.row_cell("실적!A1:C4", 2, "2분기", RowRead::Text(None))
            .value,
        text("0")
    );
    let missing = data.row_cell("실적!A1:C4", 0, "3분기", RowRead::Value);
    assert_eq!(missing.value, text("#REF!"));
    assert!(matches!(&missing.problems[..], [Problem::Column { header, .. }] if header.len() == 3));
    let unkeyed = data.rows("실적!A1:C4", Some("국가"));
    assert!(matches!(&unkeyed.problems[..], [Problem::Column { .. }]));
    assert_eq!(unkeyed.value[0].key, Value::Number(2.0));
}

#[test]
fn a_grid_reads_a_sheet_for_picking_cells() {
    let data = sales();
    let grid = data.grid(Some("실적"), Some("A1:B2")).unwrap();
    assert_eq!(grid.area, Some(Area::new((0, 0), (1, 1))));
    assert_eq!(
        grid.rows[1],
        vec![text("서울"), Value::Number(1200000000.0)]
    );
    let whole = data.grid(None, None).unwrap();
    assert_eq!(whole.rows.len(), 4);
    assert!(data.grid(Some("없음"), None).is_err());
}

#[test]
fn the_1904_date_system_is_read() {
    let book = BookSpec {
        sheets: vec![sheet(
            "a",
            vec![vec![C::Date(0.0), C::Iso("2024-03-15".into())]],
        )],
        date1904: true,
        ..BookSpec::default()
    };
    let data = read("a.xlsx", &xlsx(&book), None, &DataLimits::default()).unwrap();
    assert_eq!(
        data.cell("A1", CellOptions::default()).value,
        text("1904-01-01")
    );
    assert_eq!(
        data.cell("B1", CellOptions::default()).value,
        text("2024-03-15")
    );
}

#[test]
fn formats_a_deck_does_not_read_are_refused_with_what_to_do() {
    let err = read("data/old.xls", b"x", None, &DataLimits::default()).unwrap_err();
    assert!(matches!(&err, DataError::Format { expected, .. } if expected == &["save as .xlsx"]));
    assert!(matches!(
        read("data/x.xlsx", b"not a zip", None, &DataLimits::default()),
        Err(DataError::Format { .. })
    ));
    assert!(matches!(
        read("data/x.json", b"{", None, &DataLimits::default()),
        Err(DataError::Format { .. })
    ));
}

#[test]
fn a_workbook_is_read_within_its_bounds() {
    let book = BookSpec {
        sheets: vec![sheet("a", vec![vec![C::N(1.0), C::N(2.0), C::N(3.0)]])],
        ..BookSpec::default()
    };
    let bytes = xlsx(&book);
    let bound = |limits: DataLimits| match read("a.xlsx", &bytes, None, &limits) {
        Err(DataError::Limit(e)) => e.limit,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        bound(DataLimits {
            cells: 2,
            ..DataLimits::default()
        }),
        Limit::Cells
    );
    assert_eq!(
        bound(DataLimits {
            input_bytes: 10,
            ..DataLimits::default()
        }),
        Limit::InputBytes
    );
    assert_eq!(
        bound(DataLimits {
            part_bytes: 100,
            ..DataLimits::default()
        }),
        Limit::PartBytes
    );
    assert_eq!(
        bound(DataLimits {
            entries: 3,
            ..DataLimits::default()
        }),
        Limit::Entries
    );
    assert_eq!(
        bound(DataLimits {
            total_bytes: 1000,
            ..DataLimits::default()
        }),
        Limit::TotalBytes
    );
}

#[test]
fn json_is_read_by_path() {
    let data = read(
        "data/지표.json",
        br#"{"revenue":{"q3":1234.5},"empty":null,"list":[1,2]}"#,
        None,
        &DataLimits::default(),
    )
    .unwrap();
    assert_eq!(
        data.cell(
            "revenue.q3",
            CellOptions {
                format: Some("#,##0"),
                divide: None
            }
        )
        .value,
        text("1,235")
    );
    assert!(
        matches!(&data.cell("revenue.q4", CellOptions::default()).problems[..], [Problem::Reference { candidates, .. }] if candidates == &["q3".to_string()])
    );
    assert!(matches!(
        &data.cell("empty", CellOptions::default()).problems[..],
        [Problem::Missing { .. }]
    ));
    assert!(matches!(
        &data.cell("list", CellOptions::default()).problems[..],
        [Problem::Type { .. }]
    ));
    assert!(matches!(
        &data.table("A1:B2", Header::Row).problems[..],
        [Problem::Reference { .. }]
    ));
}

#[test]
fn cells_naming_one_large_shared_string_count_its_text_each_time_against_the_bound() {
    // 2,000 cells naming one 1,000-byte shared string: 2 MB of text from a small package.
    let big = "가".repeat(334);
    let rows = (0..200)
        .map(|_| (0..10).map(|_| s(&big)).collect())
        .collect();
    let book = BookSpec {
        sheets: vec![sheet("a", rows)],
        ..BookSpec::default()
    };
    let bytes = xlsx(&book);
    let limits = DataLimits {
        text_bytes: 1_000_000,
        ..DataLimits::default()
    };
    match read("a.xlsx", &bytes, None, &limits) {
        Err(DataError::Limit(e)) => assert_eq!(e.limit, Limit::TextBytes),
        other => panic!("{:?}", other.map(|_| ())),
    }
    // Within the bound the cells hold the string once.
    let Data::Workbook(book) = read("a.xlsx", &bytes, None, &DataLimits::default()).unwrap() else {
        panic!("a workbook")
    };
    let (Some(Cell::Text(a)), Some(Cell::Text(b))) =
        (book.sheets[0].get((0, 0)), book.sheets[0].get((199, 9)))
    else {
        panic!("text cells")
    };
    assert!(std::sync::Arc::ptr_eq(a, b), "one shared string, held once");
    let csv_limits = DataLimits {
        text_bytes: 3,
        ..DataLimits::default()
    };
    assert!(matches!(
        read("a.csv", b"abcd\n", None, &csv_limits),
        Err(DataError::Limit(e)) if e.limit == Limit::TextBytes
    ));
}

#[test]
fn a_read_past_the_area_bound_is_refused_before_it_goes_through_the_cells() {
    let data = sales();
    let start = std::time::Instant::now();
    for range in ["실적!A1:B60000", "A1:XFD1048576"] {
        let table = data.table(range, Header::Row);
        assert!(
            matches!(&table.problems[..], [Problem::Reference { message, .. }] if message.contains("at most")),
            "{range}: {} problems",
            table.problems.len()
        );
        let rows = data.rows(range, None);
        assert!(rows.value.is_empty(), "{range}");
        assert!(
            matches!(&rows.problems[..], [Problem::Reference { .. }]),
            "{range}"
        );
        assert!(data.header(range).is_err(), "{range}");
        let cell = data.row_cell(range, 0, "지역", RowRead::Value);
        assert!(
            matches!(&cell.problems[..], [Problem::Reference { .. }]),
            "{range}"
        );
    }
    let past = data.row_cell("실적!A1:C4", usize::MAX, "지역", RowRead::Value);
    assert!(matches!(&past.problems[..], [Problem::Reference { .. }]));
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}
