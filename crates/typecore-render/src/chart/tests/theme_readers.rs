//! What a chart is drawn against holds the slide's theme, not its inheritance scope: the
//! chart environment and the chart text modules name no scope.

use std::fs;
use std::path::Path;

#[test]
fn the_chart_environment_and_text_name_no_scope() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/chart");
    let naming: Vec<&str> = ["context.rs", "text.rs", "chartex/look.rs"]
        .into_iter()
        .filter(|file| {
            fs::read_to_string(root.join(file))
                .expect("a chart module")
                .contains("Scope")
        })
        .collect();
    assert!(naming.is_empty(), "{naming:?}");
}
