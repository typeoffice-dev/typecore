//! A chart's text faces and looks take a build unit's theme alone: the chart text module
//! names no inheritance scope.

use std::fs;
use std::path::Path;

#[test]
fn the_chart_text_names_no_scope() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/chart.rs");
    let text = fs::read_to_string(&path).expect("the chart text module");
    assert!(text.contains("Theme"));
    assert!(!text.contains("Scope"), "{} names Scope", path.display());
}
