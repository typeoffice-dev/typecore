//! Bodies drawn: where lines, bullets, pieces and glyphs stand.

mod autofit;
mod body;
mod bullet_alignment;
mod bullets;
mod centre;
mod char_boxes;
mod columns;
mod frame;
mod highlight;
mod hostile;
mod incremental;
mod item_breaks;
mod line_boxes;
mod lines;
mod math;
mod mixed_sizes;
mod pieces;
mod placement;
mod stacked;
mod upright;

use std::sync::Arc;

use slideglance_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
};
use slideglance_font::{
    HeuristicTextMeasurer, Kinsoku, OpentypeTextMeasurer, SetFont, TextMeasurer, font_set_measurer,
};
use slideglance_units::{Emu, Pt};

use super::{DrawRequest, DrawnBody, DrawnPiece, draw_body};

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// The repository's DejaVu Sans.
fn dejavu_bytes() -> Arc<Vec<u8>> {
    Arc::new(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf"),
    )
}

/// A measurer reading DejaVu Sans registered as `DejaVu Sans` and nothing
/// else: it shapes, so the pieces it places carry glyphs.
fn dejavu() -> OpentypeTextMeasurer {
    font_set_measurer(&[SetFont {
        bytes: dejavu_bytes(),
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures")
}

/// A body of `paragraphs` with no insets.
fn body(paragraphs: Vec<Paragraph>) -> TextBody {
    TextBody {
        paragraphs,
        body_properties: BodyProperties {
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            ..BodyProperties::default()
        },
    }
}

fn paragraph(properties: ParagraphProperties, runs: Vec<TextRun>) -> Paragraph {
    Paragraph {
        runs,
        properties,
        end_para_run_properties: None,
    }
}

/// A run of `text` in DejaVu Sans at `size` pt.
fn run(text: &str, size: f64) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_family: Some("DejaVu Sans".to_owned()),
            font_size: Some(Pt::new(size)),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

/// `body` drawn in a frame `w` by `h` px by `measurer`, nothing highlighted.
fn draw_in(body: &TextBody, (w, h): (f64, f64), measurer: &dyn TextMeasurer) -> DrawnBody {
    let none = |_: usize, _: usize| false;
    draw_body(
        &DrawRequest {
            body,
            width: w,
            height: h,
            correction: 1.0,
            is_table_cell: false,
            kinsoku: &Kinsoku::default(),
            equations: None,
            highlighted: &none,
        },
        measurer,
    )
}

/// `body` drawn in a 960 by 540 px frame by DejaVu Sans.
fn draw(body: &TextBody) -> DrawnBody {
    draw_in(body, (960.0, 540.0), &dejavu())
}

/// `body` drawn in a 960 by 540 px frame by the character-class estimate.
fn estimate(body: &TextBody) -> DrawnBody {
    draw_in(body, (960.0, 540.0), &HeuristicTextMeasurer)
}

/// Every piece of `drawn`, in drawing order.
fn pieces(drawn: &DrawnBody) -> Vec<&DrawnPiece> {
    drawn.lines.iter().flat_map(|l| &l.pieces).collect()
}

/// A file of the app font set (`$SLIDEGLANCE_FONTS`, or `target/fonts` at
/// the repository root).
fn app_font(name: &str) -> slideglance_font::FontFace {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS").map_or_else(
        || std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/fonts")),
        std::path::PathBuf::from,
    );
    let bytes = std::fs::read(dir.join(name))
        .unwrap_or_else(|e| panic!("{name}: {e}; run scripts/fetch-fonts.py"));
    slideglance_font::FontFace::from_bytes(bytes, 0).expect("the face parses")
}
