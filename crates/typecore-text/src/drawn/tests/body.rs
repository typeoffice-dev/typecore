//! Where a body's runs, bullets and blocks stand (SlideGlance 1's
//! `text/body/mod.rs` placement tests): a run tightened past its widths, an
//! oversized bullet, a right-to-left line with a tab, a centred line of
//! several runs and a centred block on its own point grid.

use slideglance_font::text_model::{
    BulletType, ParagraphAlignment, ParagraphProperties, RunProperties, TabStop, TabStopAlignment,
    TextRun, VerticalAnchor, WrapMode,
};
use slideglance_font::{FontStyle, HeuristicTextMeasurer, TextMeasurer};
use slideglance_units::{Emu, HundredthPt};

use super::{PX_PER_PT, body, draw, estimate, paragraph, pieces, run};

/// `text` in DejaVu Sans at `size` pt, its letters spaced `spc` hundredths
/// of a point apart.
fn spaced(text: &str, size: f64, spc: Option<i64>) -> TextRun {
    let mut r = run(text, size);
    r.properties.char_spacing = spc.map(HundredthPt::new);
    r
}

/// `WiW` at 40 pt with `spc="-4000"`: PowerPoint holds every character's
/// step at zero, so the three stand on one x and the run after them starts
/// there too, on a wrapping line and on one that does not wrap alike.
#[test]
fn a_run_tightened_past_its_widths_places_each_character_on_one_x() {
    for wrap in [WrapMode::Square, WrapMode::None] {
        let mut b = body(vec![paragraph(
            ParagraphProperties::default(),
            vec![spaced("WiW", 40.0, Some(-4000)), spaced("HH", 40.0, None)],
        )]);
        b.body_properties.wrap = wrap;
        let drawn = draw(&b);
        let pieces = pieces(&drawn);
        let tight = pieces.iter().find(|p| p.text == "WiW").expect("WiW");
        let x = tight.glyphs[0].x;
        assert_eq!(tight.glyphs.len(), 3);
        assert!(
            tight.glyphs.iter().all(|g| (g.x - x).abs() < 1e-9),
            "{wrap:?}: {:?}",
            tight.glyphs.iter().map(|g| g.x).collect::<Vec<_>>()
        );
        let after = pieces.iter().find(|p| p.text == "HH").expect("HH");
        assert!((after.x - x).abs() < 1e-9, "{wrap:?}: {} {x}", after.x);
    }
}

/// A run tightened by less than any character's width keeps its letter
/// spacing: each step is the character's advance less the spacing.
#[test]
fn a_run_tightened_within_its_widths_keeps_its_letter_spacing() {
    let steps = |spc: Option<i64>| {
        let drawn = draw(&body(vec![paragraph(
            ParagraphProperties::default(),
            vec![spaced("WiW", 40.0, spc)],
        )]));
        let glyphs = &pieces(&drawn)[0].glyphs;
        glyphs
            .windows(2)
            .map(|p| p[1].x - p[0].x)
            .collect::<Vec<_>>()
    };
    for (plain, tight) in steps(None).iter().zip(steps(Some(-100))) {
        assert!((plain - tight - PX_PER_PT).abs() < 1e-9, "{plain} {tight}");
    }
}

/// A character bullet made wider than its hanging indent by `buSzPct` is
/// followed by the text directly, whatever the tab stops: PowerPoint sets
/// `•` at 300% and 400% of 18 pt Arial with `marL` 12 px and stops at 36, 48
/// and 192 px, `Text` starting at the bullet's end.
#[test]
fn an_oversized_character_bullet_is_followed_by_the_text_whatever_the_stops() {
    for pct in [300_000.0, 400_000.0] {
        let bullet_w = HeuristicTextMeasurer.measure_text_width_with_chain(
            "\u{2022}",
            18.0 * pct / 100_000.0,
            FontStyle::default(),
            Some("Arial"),
            None,
            None,
        );
        assert!(bullet_w > 12.0, "the bullet overruns marL: {bullet_w}");
        for tab in [None, Some(342_900), Some(457_200), Some(1_828_800)] {
            let props = ParagraphProperties {
                bullet: Some(BulletType::Char {
                    char: "\u{2022}".to_owned(),
                }),
                bullet_font: Some("Arial".to_owned()),
                bullet_size_pct: Some(pct),
                margin_left: Some(Emu::new(114_300)),
                indent: Some(Emu::new(-114_300)),
                tab_stops: tab
                    .into_iter()
                    .map(|at| TabStop {
                        position: Emu::new(at),
                        alignment: TabStopAlignment::L,
                    })
                    .collect(),
                ..ParagraphProperties::default()
            };
            let mut text = run("Text", 18.0);
            text.properties.font_family = Some("Arial".to_owned());
            let drawn = estimate(&body(vec![paragraph(props, vec![text])]));
            let x = pieces(&drawn)[0].x;
            assert!((x - bullet_w).abs() < 0.01, "{pct} {tab:?}: {x} {bullet_w}");
        }
    }
}

/// A right-to-left line holding a tab is laid from its right end and each
/// chunk drawn from its own right edge: after a left stop 288 px in,
/// `Role`'s left edge is on the stop, as PowerPoint sets it. Left-aligned,
/// the line's full width ends at the left inset.
#[test]
fn a_right_to_left_line_with_a_tab_draws_each_chunk_from_its_right_edge() {
    let role_w = HeuristicTextMeasurer.measure_run_width(
        "Role",
        18.0,
        FontStyle::default(),
        &run("Role", 18.0).properties,
        None,
    );
    for (alignment, right_end) in [
        (ParagraphAlignment::R, 960.0),
        (ParagraphAlignment::L, 288.0),
    ] {
        let props = ParagraphProperties {
            rtl: true,
            alignment: Some(alignment),
            tab_stops: vec![TabStop {
                position: Emu::new(2_743_200),
                alignment: TabStopAlignment::L,
            }],
            ..ParagraphProperties::default()
        };
        let drawn = estimate(&body(vec![paragraph(props, vec![run("Name\tRole", 18.0)])]));
        let pieces = pieces(&drawn);
        let at = |text: &str| {
            pieces
                .iter()
                .find(|p| p.text == text)
                .unwrap_or_else(|| panic!("{text}"))
        };
        let name = at("Name");
        let role = at("Role");
        assert!(
            (name.x + name.width - right_end).abs() < 0.01,
            "{alignment:?}: Name ends at {}",
            name.x + name.width
        );
        assert!(
            (role.x + role.width - (right_end - 288.0 + role_w)).abs() < 0.01,
            "{alignment:?}: Role ends at {}",
            role.x + role.width
        );
    }
}

/// A centred line of two runs is centred whole, so the first run, and its
/// highlight with it, starts half the line's full width left of the centre,
/// not half the first run's.
#[test]
fn a_centred_multi_run_lines_highlight_starts_at_the_whole_lines_edge() {
    let width = |text: &str, bold: bool| {
        let props = RunProperties {
            bold: Some(bold),
            ..run(text, 18.0).properties
        };
        HeuristicTextMeasurer.measure_run_width(
            text,
            18.0,
            FontStyle {
                bold,
                italic: false,
            },
            &props,
            None,
        )
    };
    let total = width("Hello ", false) + width("World", true);
    let mut first = run("Hello ", 18.0);
    first.properties.bold = Some(false);
    let mut second = run("World", 18.0);
    second.properties.bold = Some(true);
    let props = ParagraphProperties {
        alignment: Some(ParagraphAlignment::Ctr),
        ..ParagraphProperties::default()
    };
    let drawn = estimate(&body(vec![paragraph(props, vec![first, second])]));
    let x = pieces(&drawn)[0].x;
    assert!((x - (480.0 - total / 2.0)).abs() < 0.011, "{x} {total}");
}

/// A centred block's lines lie on the grid of the block's own top, not of
/// the inset: PowerPoint drew two 18 pt lines centred in a box 81.3 pt tall
/// on the grid of a block starting 15.45 pt down. So centring moves every
/// line by exactly the distance the block moves, which is not a whole number
/// of points here.
#[test]
fn a_centred_block_carries_its_point_grid_with_it() {
    let block = |anchor: VerticalAnchor| {
        let mut b = body(vec![
            paragraph(ParagraphProperties::default(), vec![run("one", 18.0)]),
            paragraph(ParagraphProperties::default(), vec![run("two", 18.0)]),
        ]);
        b.body_properties.anchor = anchor;
        let size = 1_274_699.0 / 9525.0;
        super::draw_in(&b, (size, size), &HeuristicTextMeasurer)
    };
    let (top, centred) = (block(VerticalAnchor::T), block(VerticalAnchor::Ctr));
    let shift = centred.block_top - top.block_top;
    assert!(
        ((shift / PX_PER_PT) - (shift / PX_PER_PT).round()).abs() > 0.1,
        "the premise: the block moves by a fraction of a point, {shift}"
    );
    assert_eq!(top.lines.len(), 2);
    for (a, b) in top.lines.iter().zip(&centred.lines) {
        assert!(
            (b.baseline - a.baseline - shift).abs() < 0.02,
            "{} -> {} against {shift}",
            a.baseline,
            b.baseline
        );
    }
}
