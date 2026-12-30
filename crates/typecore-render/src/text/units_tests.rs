//! A piece of a line cut into the words and the letters an animation moves one by one.

use std::sync::Arc;

use typecore_font::FontFace;
use typecore_font::text_model::RunProperties;
use typecore_text::drawn::{DrawnGlyph, DrawnPiece, PieceKind};

use super::{glyph_extent, sub_piece};

/// How far each letter of a piece advances, px.
const ADVANCE: f64 = 8.0;

fn face() -> Arc<FontFace> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    Arc::new(FontFace::from_bytes(bytes, 0).expect("the face parses"))
}

/// A piece of `text` over 10 to 110 px whose letters start at `lefts`, wider apart than they
/// advance as on a line spread over its column.
fn piece(text: &str, lefts: &[f64]) -> DrawnPiece {
    let face = face();
    DrawnPiece {
        run: 0,
        kind: PieceKind::Text,
        text: text.to_owned(),
        props: RunProperties::default(),
        x: 10.0,
        width: 100.0,
        baseline: 0.0,
        size_pt: 12.0,
        glyphs: lefts
            .iter()
            .enumerate()
            .map(|(cluster, &x)| DrawnGlyph {
                face: Arc::clone(&face),
                id: 1,
                cluster,
                x,
                y: 0.0,
                advance: ADVANCE,
                rotate: 0.0,
            })
            .collect(),
    }
}

/// The parts of `piece` its characters are drawn in alone, each as where it starts and ends.
fn parts(piece: &DrawnPiece) -> Vec<(f64, f64)> {
    (0..piece.text.chars().count())
        .map(|i| {
            let part = sub_piece(piece, i..i + 1);
            (part.x, part.x + part.width)
        })
        .collect()
}

/// Each part of a piece reaches as far as the next one starts, so a highlight and an underline
/// drawn part by part run on over the room between the letters; the letter's own box is as wide
/// as it advances.
#[test]
fn the_parts_of_a_spread_piece_meet() {
    let spread = piece("ab cd", &[10.0, 30.0, 50.0, 70.0, 90.0]);
    assert_eq!(
        parts(&spread),
        [
            (10.0, 30.0),
            (30.0, 50.0),
            (50.0, 70.0),
            (70.0, 90.0),
            (90.0, 110.0)
        ]
    );
    let word = sub_piece(&spread, 3..5);
    assert_eq!((word.x, word.x + word.width), (70.0, 110.0));
    assert_eq!(word.text, "cd");
    assert_eq!(glyph_extent(&word.glyphs), Some((70.0, 90.0 + ADVANCE)));
}

/// Read right to left the first letter stands at the right: it reaches to the piece's end, and
/// the last from its start.
#[test]
fn the_parts_of_a_piece_read_right_to_left_meet() {
    let spread = piece("abc", &[80.0, 50.0, 20.0]);
    assert_eq!(parts(&spread), [(80.0, 110.0), (50.0, 80.0), (10.0, 50.0)]);
}
