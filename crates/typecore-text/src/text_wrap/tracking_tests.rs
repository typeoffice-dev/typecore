use super::*;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_units::{HundredthPt, Pt};

fn tracked(spc: i64) -> RunProperties {
    RunProperties {
        font_size: Some(Pt(40.0)),
        char_spacing: Some(HundredthPt::new(spc)),
        ..RunProperties::default()
    }
}

/// A character's step never goes below zero: `WiW` at 40 pt with
/// `spc="-4000"` takes no width at all, as PowerPoint sets it, and a
/// run tightened within its characters' widths still measures its
/// width plus the tracking after every character.
#[test]
fn a_character_tightened_past_its_width_steps_zero() {
    let measurer = HeuristicTextMeasurer;
    let style = FontStyle::default();
    let stacked = tracked(-4000);
    assert!(tracked_run_width(&measurer, "WiW", 40.0, style, &stacked, None).abs() < 1e-9);
    let advances = clamped_char_advances(&measurer, "WiW", 40.0, style, &stacked, None)
        .expect("every character is held");
    assert_eq!(advances, vec![0.0, 0.0, 0.0]);

    let slight = tracked(-100);
    let plain = measurer.measure_run_width("WiW", 40.0, style, &slight, None);
    let ours = tracked_run_width(&measurer, "WiW", 40.0, style, &slight, None);
    assert!(
        (ours - (plain - 3.0 * 96.0 / 72.0)).abs() < 1e-9,
        "{ours} {plain}"
    );
    assert!(clamped_char_advances(&measurer, "WiW", 40.0, style, &slight, None).is_none());
}
