//! The `percentage` display unit of an extended chart's value axis, pinned to what PowerPoint
//! 16.114 drew for `testing/powerpoint-probes/chartex-drawing`, `units-percentage`: the labels
//! are multiplied by 100 and end in `%`, a number format replaces the `%`, and the empty
//! units label reads `Percent` in every interface language.

use super::Rig;
use super::readings::{TICK_LABELS, VALUE_AXIS, VALUES, columns, draw_text};
use crate::chart::rig::runs_of;
use crate::ui_language::UiLanguage;

const PERCENTAGE: &str = r#"<cx:units unit="percentage"/>"#;
const PERCENTAGE_LABEL: &str = r#"<cx:units unit="percentage"><cx:unitsLabel/></cx:units>"#;
const LABELS: &str = r#"<cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels>"#;

/// `units-percentage` slides 1 and 3: a lone percentage axis is the chart's value axis; its
/// ticks read 0.05 as `5%` and 5 as `500%`.
#[test]
fn a_percentage_axis_multiplies_its_labels_by_100_and_ends_them_in_a_percent_sign() {
    let rig = Rig::default();
    let fractions = VALUES.map(|v| v / 100.0);
    let items = draw_text(
        &rig,
        fractions,
        &columns(("", ""), TICK_LABELS, &format!("{PERCENTAGE}{VALUE_AXIS}")),
    );
    for tick in ["0%", "5%", "10%", "45%"] {
        assert!(!runs_of(&items, tick).is_empty(), "{tick}");
    }
    assert!(runs_of(&items, "0.05").is_empty());
    let items = draw_text(
        &rig,
        VALUES,
        &columns(("", ""), TICK_LABELS, &format!("{PERCENTAGE}{VALUE_AXIS}")),
    );
    for tick in ["0%", "500%", "4500%"] {
        assert!(!runs_of(&items, tick).is_empty(), "{tick}");
    }
}

/// `units-percentage` slide 5: the data labels are multiplied too.
#[test]
fn data_labels_follow_the_percentage_axis() {
    let items = draw_text(
        &Rig::default(),
        VALUES.map(|v| v / 100.0),
        &columns(
            ("", LABELS),
            TICK_LABELS,
            &format!("{PERCENTAGE}{VALUE_AXIS}"),
        ),
    );
    // 0.1 is both a data label and a tick, 0.4 only a data label and a tick: 0.25 and 0.15
    // are data labels alone.
    for label in ["25%", "15%"] {
        assert!(!runs_of(&items, label).is_empty(), "{label}");
    }
}

/// `units-percentage` slide 6: a number format of the axis replaces the `%`.
#[test]
fn a_number_format_replaces_the_percent_sign() {
    let items = draw_text(
        &Rig::default(),
        VALUES.map(|v| v / 100.0),
        &columns(
            ("", ""),
            TICK_LABELS,
            &format!(r#"{PERCENTAGE}<cx:tickLabels/><cx:numFmt formatCode="0.0"/>"#),
        ),
    );
    assert!(!runs_of(&items, "5.0").is_empty());
    assert!(runs_of(&items, "5.0%").is_empty() && runs_of(&items, "5%").is_empty());
}

/// `units-percentage` slides 2 and 4: the empty units label reads `Percent` in English and
/// in Korean, where PowerPoint does not translate it; without `cx:unitsLabel` none is drawn.
#[test]
fn the_percentage_units_label_reads_percent_in_every_language() {
    for language in UiLanguage::ALL {
        let rig = Rig::default().in_language(language);
        let items = draw_text(
            &rig,
            VALUES.map(|v| v / 100.0),
            &columns(
                ("", ""),
                TICK_LABELS,
                &format!("{PERCENTAGE_LABEL}{VALUE_AXIS}"),
            ),
        );
        let label = runs_of(&items, "Percent");
        assert!(label.first().is_some_and(|r| r.turned), "{language:?}");
        let items = draw_text(
            &rig,
            VALUES.map(|v| v / 100.0),
            &columns(("", ""), TICK_LABELS, &format!("{PERCENTAGE}{VALUE_AXIS}")),
        );
        assert!(runs_of(&items, "Percent").is_empty(), "{language:?}");
    }
}
