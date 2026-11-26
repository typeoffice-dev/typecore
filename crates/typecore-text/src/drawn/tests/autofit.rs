//! `<a:normAutofit>` drawn at the values the file stores, and a body drawn
//! by asking its measurer only what the drawing needs (SlideGlance 1's
//! `text/body/stored_autofit_tests.rs` and `slide/tests/drawn_once.rs`).

use std::cell::Cell;

use slideglance_font::decoration::DecorationMetrics;
use slideglance_font::fallback::RunGlyphs;
use slideglance_font::text_model::{
    AutoFit, BodyProperties, ParagraphProperties, RunProperties, TextBody, TextRun, VerticalAnchor,
    WrapMode,
};
use slideglance_font::{
    AtomicRunBox, FontStyle, HeuristicTextMeasurer, Kinsoku, StackedCell, TextMeasurer,
};
use slideglance_units::Pt;

use super::{draw_in, paragraph};
use crate::drawn::layout::body_layout;
use crate::drawn::snap_scaled_sizes;

const LONG: &str = "a paragraph long enough to run well past the bottom of a short \
                    frame at full size, carrying on for several more lines so a fit \
                    from 100% would have to shrink it a long way";

/// One paragraph of `text` at 24 pt under a stored `fontScale` and
/// `lnSpcReduction`.
fn body(text: &str, font_scale: f64, ln_spc_reduction: f64) -> TextBody {
    TextBody {
        body_properties: BodyProperties {
            wrap: WrapMode::Square,
            auto_fit: AutoFit::NormAutofit,
            font_scale,
            ln_spc_reduction,
            ..BodyProperties::default()
        },
        paragraphs: vec![paragraph(
            ParagraphProperties::default(),
            vec![TextRun {
                text: text.to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt::new(24.0)),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
        )],
    }
}

/// The scale and the line reduction `body` is drawn at in the probe deck's
/// 600 by 150 px frame.
fn drawn(body: &TextBody) -> (f64, f64) {
    let layout = body_layout(
        body,
        (600.0, 150.0),
        &Kinsoku::default(),
        &HeuristicTextMeasurer,
        1.0,
    );
    (layout.font_scale, layout.ln_spc_reduction)
}

#[test]
fn overflowing_words_without_a_stored_scale_are_drawn_at_full_size() {
    assert_eq!(drawn(&body(LONG, 1.0, 0.0)), (1.0, 0.0));
}

#[test]
fn a_stored_scale_smaller_than_the_fit_needs_is_kept() {
    assert_eq!(drawn(&body(LONG, 0.5, 0.0)), (0.5, 0.0));
}

#[test]
fn a_stored_scale_on_words_that_fit_is_kept() {
    assert_eq!(drawn(&body("three short words", 0.6, 0.0)), (0.6, 0.0));
}

#[test]
fn a_stored_scale_larger_than_the_fit_needs_is_kept() {
    let long = format!("{LONG} {LONG}");
    assert_eq!(drawn(&body(&long, 0.9, 0.0)), (0.9, 0.0));
}

#[test]
fn a_stored_line_reduction_is_kept_with_and_without_a_scale() {
    assert_eq!(drawn(&body("two short lines", 1.0, 0.2)), (1.0, 0.2));
    assert_eq!(drawn(&body(LONG, 0.7, 0.2)), (0.7, 0.2));
}

#[test]
fn a_stored_scale_draws_each_run_on_a_whole_point() {
    for (k, expected) in [(0.6, 14.0), (0.9, 22.0), (0.7, 17.0), (0.5, 12.0)] {
        let snapped = snap_scaled_sizes(body(LONG, k, 0.0));
        let size = snapped.paragraphs[0].runs[0]
            .properties
            .font_size
            .expect("a size")
            .raw();
        assert!((size * k - expected).abs() < 1e-9, "{k}: {size}");
    }
    let unscaled = snap_scaled_sizes(body(LONG, 1.0, 0.0));
    assert_eq!(
        unscaled.paragraphs[0].runs[0].properties.font_size,
        Some(Pt::new(24.0))
    );
}

/// Answers as [`HeuristicTextMeasurer`] does and counts every question the
/// drawing asks it.
#[derive(Default)]
struct Counting {
    calls: Cell<usize>,
}

impl Counting {
    fn ask(&self) -> &HeuristicTextMeasurer {
        self.calls.set(self.calls.get() + 1);
        &HeuristicTextMeasurer
    }
}

impl TextMeasurer for Counting {
    fn measure_text_width(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        family: Option<&str>,
        family_ea: Option<&str>,
    ) -> f64 {
        self.ask()
            .measure_text_width(text, size, style, family, family_ea)
    }

    fn measure_text_width_with_chain(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        family: Option<&str>,
        family_ea: Option<&str>,
        chain: Option<&str>,
    ) -> f64 {
        self.ask()
            .measure_text_width_with_chain(text, size, style, family, family_ea, chain)
    }

    fn measure_run_width(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.ask()
            .measure_run_width(text, size, style, props, chain)
    }

    fn measure_run_advances(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        self.ask()
            .measure_run_advances(text, size, style, props, chain)
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.ask()
            .measure_run_glyphs(text, size, style, props, chain)
    }

    fn measure_upright_advance(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.ask()
            .measure_upright_advance(text, size, style, props, chain)
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        size: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.ask()
            .measure_upright_glyphs(text, size, style, props, chain)
    }

    fn get_line_height_ratio(&self, family: Option<&str>, family_ea: Option<&str>) -> f64 {
        self.ask().get_line_height_ratio(family, family_ea)
    }

    fn get_ascender_ratio(&self, family: Option<&str>, family_ea: Option<&str>) -> f64 {
        self.ask().get_ascender_ratio(family, family_ea)
    }

    fn stacked_cell(&self, text: &str, props: &RunProperties) -> StackedCell {
        self.ask().stacked_cell(text, props)
    }

    fn kumimoji_row(&self, family: Option<&str>, family_ea: Option<&str>) -> f64 {
        self.ask().kumimoji_row(family, family_ea)
    }

    fn upright_centre(&self, family: Option<&str>, family_ea: Option<&str>) -> f64 {
        self.ask().upright_centre(family, family_ea)
    }

    fn upright_glyph_centre(&self, family: Option<&str>, family_ea: Option<&str>) -> f64 {
        self.ask().upright_glyph_centre(family, family_ea)
    }

    fn decoration_metrics(
        &self,
        family: Option<&str>,
        family_ea: Option<&str>,
    ) -> DecorationMetrics {
        self.ask().decoration_metrics(family, family_ea)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<DecorationMetrics> {
        self.ask().drawn_decoration_metrics(text, props)
    }

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        self.ask().drawn_ascender_shares(text, props)
    }

    fn atomic_run_box(&self, props: &RunProperties, size: f64) -> Option<AtomicRunBox> {
        self.ask().atomic_run_box(props, size)
    }

    fn measures_by_ratio(&self) -> bool {
        self.ask().measures_by_ratio()
    }
}

/// Words that wrap in a 120 px frame `height` px tall.
fn words(auto_fit: AutoFit, anchor: VerticalAnchor) -> TextBody {
    TextBody {
        body_properties: BodyProperties {
            wrap: WrapMode::Square,
            auto_fit,
            anchor,
            ..BodyProperties::default()
        },
        paragraphs: vec![paragraph(
            ParagraphProperties::default(),
            vec![TextRun {
                text: "a line of words long enough to wrap inside a narrow frame and grow it"
                    .to_owned(),
                properties: RunProperties::default(),
                field_type: None,
            }],
        )],
    }
}

/// The questions drawing `body` in a 120 by `height` px frame asks.
fn calls(body: &TextBody, height: f64) -> usize {
    let counting = Counting::default();
    draw_in(body, (120.0, height), &counting);
    counting.calls.get()
}

/// A `spAutoFit` frame read from a file is drawn in the box it states
/// (PowerPoint resizes one only when its text is edited), so its drawing
/// asks exactly what the same frame stating no autofit asks.
#[test]
fn a_parsed_autofit_frame_asks_nothing_for_its_height() {
    let grown = words(AutoFit::SpAutofit, VerticalAnchor::T);
    let fixed = words(AutoFit::NoAutofit, VerticalAnchor::T);
    assert_eq!(calls(&grown, 10.0), calls(&fixed, 10.0));
}

#[test]
fn a_top_anchored_body_does_not_measure_its_height() {
    let top = calls(&words(AutoFit::NoAutofit, VerticalAnchor::T), 200.0);
    let centred = calls(&words(AutoFit::NoAutofit, VerticalAnchor::Ctr), 200.0);
    let bottom = calls(&words(AutoFit::NoAutofit, VerticalAnchor::B), 200.0);
    assert!(top < centred, "{top} against {centred}");
    assert_eq!(centred, bottom);
}

/// A frame the layout measured and placed at the height its words take is
/// drawn in that box, asking nothing for its height: the same questions and
/// the same lines as the frame stating nothing to grow by.
#[test]
fn a_frame_the_layout_measured_asks_nothing_for_its_height() {
    let mut laid = words(AutoFit::SpAutofit, VerticalAnchor::T);
    laid.body_properties.laid_out_text_height = Some(96.0);
    let fixed = words(AutoFit::NoAutofit, VerticalAnchor::T);
    assert_eq!(calls(&laid, 103.2), calls(&fixed, 103.2));
    let counting = Counting::default();
    assert_eq!(
        draw_in(&laid, (120.0, 103.2), &counting).lines,
        draw_in(&fixed, (120.0, 103.2), &counting).lines
    );
}
