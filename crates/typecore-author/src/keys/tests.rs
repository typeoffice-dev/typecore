use super::*;

#[test]
fn a_key_reads_back_as_it_was_written() {
    for text in [
        "slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]/KpiTile[1]@items[1].text",
        "slides/results.tsx#default/Slide[0]/Title[0]@$text",
        "styles.ts#body@size",
        "styles.ts#gap@",
        "a.tsx#default/S.Title[\"키 \\\"따옴표\\\"\"]@frame[\"x-y\"]",
    ] {
        let key: ProvenanceKey = text.parse().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(key.to_string(), text);
    }
    for bad in [
        "no-hash",
        "#default@x",
        "a.tsx#@x",
        "a.tsx#default/Slide@x",
        "a.tsx#default/Slide[x]@x",
        "a.tsx#default",
        "a.tsx#default@a..b",
    ] {
        assert!(bad.parse::<ProvenanceKey>().is_err(), "{bad}");
    }
}

#[test]
fn jsx_text_is_cleaned_as_the_jsx_transform_reads_it() {
    assert_eq!(clean_jsx_text("  a  b "), "  a  b ");
    assert_eq!(clean_jsx_text("\n   a\n   b  \n  "), "a b");
    assert_eq!(clean_jsx_text("a \n\n  b"), "a b");
    assert_eq!(clean_jsx_text("\n   \n"), "");
}
