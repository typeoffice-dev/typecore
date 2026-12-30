//! The numbers of an extended chart as PowerPoint 16.114 for Mac wrote them
//! (`testing/powerpoint-probes/number-formats`).

use typecore_draw::Item;
use typecore_model::schema::cx;

use super::Rig;
use crate::chart::rig::words::every_chart;
use crate::test_support::{part as parsed, xml};
use crate::ui_language::UiLanguage;

/// What the part `part` draws in a frame of `size` px in the language and the region the readings were taken in.
fn draw(part: &str, size: (f64, f64)) -> Vec<Item> {
    let mut rig = Rig::default().in_language(UiLanguage::Korean);
    let style = r#"<a:lstStyle><a:lvl1pPr><a:defRPr lang="ko-KR"/></a:lvl1pPr></a:lstStyle>"#;
    rig.document.default_text_style = Some(Box::new(xml(style)));
    let space: cx::ChartSpace = parsed(part);
    rig.draw_text(&rig.read(&space), size)
}

/// Whether the labels of a chart stand elsewhere than ours: PowerPoint drew the label of a waterfall's column that ends past
/// the axis inside the column, in white, and none of a funnel's.
fn labels_stand_elsewhere(part: &str) -> bool {
    part.contains(r#"layoutId="waterfall""#) || part.contains(r#"layoutId="funnel""#)
}

#[test]
fn an_extended_chart_writes_its_numbers_as_powerpoint_did() {
    let decks = ["extended", "extended-refused", "extended-empty"];
    every_chart(&decks, draw, labels_stand_elsewhere);
}
