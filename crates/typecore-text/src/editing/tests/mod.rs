//! The editing operations over bodies of Korean, Simplified and
//! Traditional Chinese and Japanese text, horizontal and vertical, and a
//! right-to-left run.

mod carets;
mod cut;
mod first_last;
mod keys;
mod moves;
mod ranges;
mod spaces;
mod stacked;
mod words;

use std::sync::Arc;

use slideglance_draw::Point;
use slideglance_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
    TextVerticalType,
};
use slideglance_font::{
    HeuristicTextMeasurer, Kinsoku, OpentypeTextMeasurer, SetFont, TextMeasurer, font_set_measurer,
};
use slideglance_units::{Emu, Pt};

use super::{EditBody, TextPos};
use crate::drawn::{DrawRequest, DrawnBody, draw_body};

/// The four scripts the operations are proved over, each with the
/// language its run states.
const SCRIPTS: [(&str, &str, &str); 4] = [
    ("Hang", "ko-KR", "한국어 문장을 편집합니다"),
    ("Hans", "zh-CN", "我们编辑简体幻灯片"),
    ("Hant", "zh-TW", "我們編輯繁體投影片"),
    ("Jpan", "ja-JP", "日本語のスライドを編集"),
];

/// Every way a body's lines run that the operations are proved over.
const VERTS: [TextVerticalType; 7] = [
    TextVerticalType::Horz,
    TextVerticalType::Vert,
    TextVerticalType::EaVert,
    TextVerticalType::Vert270,
    TextVerticalType::MongolianVert,
    TextVerticalType::WordArtVert,
    TextVerticalType::WordArtVertRtl,
];

/// A run of `text` at 18 pt in `lang`.
fn run(text: &str, lang: &str) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_family: Some("DejaVu Sans".to_owned()),
            font_size: Some(Pt::new(18.0)),
            lang: Some(lang.to_owned()),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

fn paragraph(runs: Vec<TextRun>) -> Paragraph {
    Paragraph {
        runs,
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

/// A body of `paragraphs` set `vert`, with no insets.
fn body(paragraphs: Vec<Paragraph>, vert: TextVerticalType) -> TextBody {
    TextBody {
        paragraphs,
        body_properties: BodyProperties {
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            vert,
            ..BodyProperties::default()
        },
    }
}

/// `body` drawn in a frame `w` by `h` px by `measurer`.
fn drawn(body: &TextBody, (w, h): (f64, f64), measurer: &dyn TextMeasurer) -> DrawnBody {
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

/// `body`'s places, laid out by the character-class estimate in a frame
/// `w` by `h` px.
fn edit(body: &TextBody, frame: (f64, f64)) -> EditBody {
    EditBody::new(body, &drawn(body, frame, &HeuristicTextMeasurer))
}

/// A frame for `vert`: wide for a horizontal body, tall for a vertical one.
fn frame(vert: TextVerticalType, along: f64) -> (f64, f64) {
    if vert == TextVerticalType::Horz {
        (along, 400.0)
    } else {
        (400.0, along)
    }
}

/// The repository's DejaVu Sans, which carries Hebrew.
fn dejavu() -> OpentypeTextMeasurer {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    font_set_measurer(&[SetFont {
        bytes: Arc::new(bytes),
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures")
}

/// The middle of a caret.
fn middle(body: &EditBody, pos: TextPos) -> Point {
    let c = body.caret(pos).expect("a caret");
    Point::new((c.from.x + c.to.x) / 2.0, (c.from.y + c.to.y) / 2.0)
}
