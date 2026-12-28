//! A deck's `<a:bodyPr>`, frame and run values reach the turn, the cut and
//! the column flow unchecked, so hostile values degrade the drawing and
//! never panic: a zero-size or non-finite frame, an inset wider than the
//! frame, a non-finite or huge turn, a scale of zero or past one, absurd
//! column counts and gaps, and a cut among multi-byte characters, an
//! equation or a capitalised run (SlideGlance 1's
//! `text/body/hostile_values_tests.rs`).

use std::sync::atomic::{AtomicU64, Ordering};

use typecore_draw::Affine;
use typecore_font::text_measurer::FontStyle;
use typecore_font::text_model::{
    AutoFit, BodyProperties, HorizontalOverflow, ParagraphProperties, RunProperties, TextBody,
    TextCaps, TextRun, TextVerticalType, VerticalOverflow, WrapMode,
};
use typecore_font::{HeuristicTextMeasurer, TextMeasurer};
use typecore_units::{Emu, Pt};

use super::{dejavu, draw_in, paragraph};
use crate::drawn::DrawnBody;
use crate::drawn::frame::{BodyFrame, ShapeBox};

const WORDS: &str = "가나다라 마바사 아자차카 タチツテト 汉字书写 漢字書寫 \u{1F600}\u{1F600} \
                     e\u{301}e\u{301} long enough to overflow a small frame several times";

/// One hostile change to a body's properties.
type Edit = Box<dyn Fn(&mut BodyProperties)>;

fn run(text: &str, field: Option<&str>) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_size: Some(Pt::new(18.0)),
            ..RunProperties::default()
        },
        field_type: field.map(str::to_owned),
    }
}

/// Two paragraphs of fields, small capitals, an equation and words in every
/// script, under `bodyPr` changed by `edit`.
fn body(edit: &dyn Fn(&mut BodyProperties)) -> TextBody {
    let mut bp = BodyProperties {
        wrap: WrapMode::Square,
        ..BodyProperties::default()
    };
    edit(&mut bp);
    let mut small = run("Small Caps ß straße ǅ", None);
    small.properties.caps = Some(TextCaps::Small);
    let mut equation = run("a long fallback for an equation", None);
    equation.properties.math = Some("<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>".to_owned());
    TextBody {
        body_properties: bp,
        paragraphs: vec![
            paragraph(
                ParagraphProperties::default(),
                vec![run("‹#›‹#›‹#›", Some("slidenum")), run(WORDS, None)],
            ),
            paragraph(
                ParagraphProperties::default(),
                vec![
                    small,
                    equation,
                    run(WORDS, None),
                    run("x", Some("datetime")),
                ],
            ),
        ],
    }
}

/// `body` drawn in a `w` by `h` px shape turned `rotation` degrees, through
/// the frame its `bodyPr` turns, by `measurer`.
fn exercise(
    body: &TextBody,
    (w, h, rotation): (f64, f64, f64),
    measurer: &dyn TextMeasurer,
) -> (BodyFrame, DrawnBody) {
    let frame = BodyFrame::of(
        &body.body_properties,
        ShapeBox {
            width: w,
            height: h,
            rotation,
            flip_v: false,
        },
        (1.0, 1.0),
        1.0,
    );
    let drawn = draw_in(body, (frame.width, frame.height), measurer);
    (frame, drawn)
}

fn finite(a: Affine) -> bool {
    a.is_finite()
}

const EMU_PX: f64 = 1.0 / 9525.0;

#[test]
fn hostile_frames_turns_insets_scales_and_columns_draw_without_panicking() {
    let frames = [
        (0.0, 0.0, 0.0),
        (EMU_PX, EMU_PX, 0.0),
        (-5_000_000.0 * EMU_PX, 2_000_000.0 * EMU_PX, 0.0),
        (i64::MAX as f64 * EMU_PX, i64::MAX as f64 * EMU_PX, 0.0),
        (525.0, 63.0, f64::NAN),
        (525.0, 63.0, f64::INFINITY),
        (525.0, 63.0, 1e300),
        (525.0, 63.0, -90.0),
    ];
    let edits: Vec<Edit> = vec![
        Box::new(|_| {}),
        Box::new(|bp| {
            bp.margin_left = Emu::new(i64::MAX / 2);
            bp.margin_bottom = Emu::new(i64::MAX / 2);
        }),
        Box::new(|bp| bp.rotation = f64::NAN),
        Box::new(|bp| bp.rotation = 1e308),
        Box::new(|bp| {
            bp.upright = true;
            bp.rotation = f64::NEG_INFINITY;
        }),
        Box::new(|bp| {
            bp.auto_fit = AutoFit::NormAutofit;
            bp.font_scale = f64::INFINITY;
            bp.ln_spc_reduction = f64::NAN;
        }),
        Box::new(|bp| {
            bp.auto_fit = AutoFit::NormAutofit;
            bp.font_scale = 1e-300;
        }),
        Box::new(|bp| {
            bp.num_col = u32::MAX;
            bp.column_spacing = Emu::new(i64::MAX);
        }),
        Box::new(|bp| {
            bp.num_col = 7;
            bp.rtl_columns = true;
            bp.vertical_overflow = VerticalOverflow::Ellipsis;
        }),
        Box::new(|bp| {
            bp.vertical_overflow = VerticalOverflow::Clip;
            bp.horizontal_overflow = HorizontalOverflow::Clip;
        }),
        Box::new(|bp| {
            bp.vert = TextVerticalType::MongolianVert;
            bp.vertical_overflow = VerticalOverflow::Ellipsis;
        }),
        Box::new(|bp| {
            bp.vert = TextVerticalType::Vert;
            bp.vertical_overflow = VerticalOverflow::Clip;
            bp.num_col = 3;
        }),
    ];
    let shaping = dejavu();
    for frame in frames {
        for edit in &edits {
            let body = body(edit.as_ref());
            exercise(&body, frame, &HeuristicTextMeasurer);
            exercise(&body, frame, &shaping);
        }
    }
}

/// The cut is found among drawn characters, where an equation stands as one
/// piece and a capitalised run may draw more letters than it stores: a cut
/// after such a run still lands on a stored character.
#[test]
fn a_cut_after_an_equation_or_capitalised_run_lands_inside_the_text() {
    let mut b = body(&|bp| bp.vertical_overflow = VerticalOverflow::Ellipsis);
    b.paragraphs.reverse();
    let shaping = dejavu();
    for w in [400_000.0, 900_000.0, 1_500_000.0, 3_000_000.0] {
        for h in [150_000.0, 300_000.0, 600_000.0] {
            let (_, drawn) = exercise(&b, (w * EMU_PX, h * EMU_PX, 0.0), &shaping);
            for piece in drawn.lines.iter().flat_map(|l| &l.pieces) {
                assert!(piece.x.is_finite() && piece.width.is_finite());
            }
        }
    }
}

/// A turn stated as no number draws the body unturned: no `NaN` reaches the
/// map from the layout to the shape, the body's turn or a glyph.
#[test]
fn a_non_finite_turn_writes_no_nan() {
    let shaping = dejavu();
    for rotation in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let b = body(&|bp| {
            bp.rotation = rotation;
            bp.upright = true;
        });
        let (frame, drawn) = exercise(&b, (525.0, 315.0, rotation), &shaping);
        assert!(finite(frame.to_shape), "{rotation}: {:?}", frame.to_shape);
        assert!(finite(drawn.turn), "{rotation}");
        assert!(!drawn.lines.is_empty(), "{rotation}: the body still draws");
        for line in &drawn.lines {
            assert!(line.baseline.is_finite(), "{rotation}");
            for glyph in line.pieces.iter().flat_map(|p| &p.glyphs) {
                assert!(glyph.x.is_finite() && glyph.y.is_finite(), "{rotation}");
            }
        }
    }
}

/// A body of one run of `text` at `size_pt`, laid out as `vert`.
fn one_run(text: &str, size_pt: f64, vert: TextVerticalType, kumimoji: bool) -> TextBody {
    let mut single = run(text, None);
    single.properties.font_size = Some(Pt::new(size_pt));
    single.properties.kumimoji = kumimoji.then_some(true);
    TextBody {
        body_properties: BodyProperties {
            wrap: WrapMode::Square,
            vert,
            ..BodyProperties::default()
        },
        paragraphs: vec![paragraph(ParagraphProperties::default(), vec![single])],
    }
}

/// A stacked paragraph puts every character on a line of its own, each
/// drawn from its own run: every character of a long stacked paragraph is
/// drawn.
#[test]
fn a_long_stacked_paragraph_boxes_every_character() {
    let text: String = "字1あ한".chars().cycle().take(4_000).collect();
    let body = one_run(&text, 18.0, TextVerticalType::WordArtVert, false);
    let drawn = draw_in(&body, (960.0, 720.0), &HeuristicTextMeasurer);
    let pieces: Vec<_> = drawn.lines.iter().flat_map(|l| &l.pieces).collect();
    let drawn_chars: usize = pieces.iter().map(|p| p.text.chars().count()).sum();
    assert_eq!(drawn_chars, 4_000);
    assert!(pieces.iter().all(|p| p.run == 0 && p.baseline.is_finite()));
}

/// A zero-size frame, a zero or non-finite size and a long kumimoji run in
/// each vertical mode draw without panicking.
#[test]
fn hostile_vertical_runs_draw_and_box_without_panicking() {
    let shaping = dejavu();
    for vert in [TextVerticalType::WordArtVert, TextVerticalType::EaVert] {
        for size in [18.0, 0.0, f64::NAN, f64::INFINITY] {
            for (w, h) in [(0.0, 0.0), (960.0, 0.0), (0.0, 720.0), (96.0, 96.0)] {
                let body = one_run("縦書き12345", size, vert, true);
                exercise(&body, (w, h, 0.0), &HeuristicTextMeasurer);
                exercise(&body, (w, h, 0.0), &shaping);
            }
        }
    }
    let digits = "7".repeat(20_000);
    let long = one_run(
        &format!("年{digits}年"),
        18.0,
        TextVerticalType::EaVert,
        true,
    );
    exercise(&long, (96.0, 720.0, 0.0), &shaping);
}

/// Every character 10 px, what was asked counted.
#[derive(Default)]
struct Counted(AtomicU64);

impl TextMeasurer for Counted {
    fn measure_text_width(
        &self,
        text: &str,
        _: f64,
        _: FontStyle,
        _: Option<&str>,
        _: Option<&str>,
    ) -> f64 {
        self.0.fetch_add(text.len() as u64, Ordering::Relaxed);
        10.0 * text.chars().count() as f64
    }

    fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        self.0.fetch_add(1, Ordering::Relaxed);
        1.2
    }

    fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        self.0.fetch_add(1, Ordering::Relaxed);
        0.9
    }
}

/// What a paragraph asks of its faces grows with its runs and lines, never with one times the
/// other.
#[test]
fn what_a_paragraph_measures_grows_with_its_text() {
    type Edit = fn(&mut BodyProperties);
    let asked = |edit: Edit, runs: Vec<TextRun>| {
        let mut body = super::body(vec![paragraph(ParagraphProperties::default(), runs)]);
        edit(&mut body.body_properties);
        let counted = Counted::default();
        draw_in(&body, (400.0, 300.0), &counted);
        counted.0.load(Ordering::Relaxed)
    };
    let pieces: [&[&str]; 5] = [
        &["\n"],
        &["word", "\n"],
        &["word", "\n", "\n"],
        &["a "],
        &["a\tb "],
    ];
    let plain = |_: &mut BodyProperties| {};
    let stacked = |bp: &mut BodyProperties| bp.vert = TextVerticalType::WordArtVert;
    let shrunk = |bp: &mut BodyProperties| bp.auto_fit = AutoFit::NormAutofit;
    let bodies: [(&str, Edit); 3] = [("plain", plain), ("stacked", stacked), ("shrunk", shrunk)];
    for (name, edit) in bodies {
        for piece in pieces {
            let times = |n: usize| {
                let runs = (0..n).flat_map(|_| piece.iter().map(|text| run(text, None)));
                asked(edit, runs.collect())
            };
            let (few, many) = (times(100), times(400));
            assert!(many <= 5 * few, "{name} {piece:?}: {many} against {few}");
        }
    }
}
