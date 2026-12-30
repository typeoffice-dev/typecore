use super::{BlockAnchor, BlockBox, LineEnding, PlacedLine, line_glyphs, place_paragraphs};
use typecore_font::kinsoku::Kinsoku;
use typecore_font::text_measurer::{FontStyle, HeuristicTextMeasurer, TextMeasurer};
use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};

fn paragraph(runs: &[&str]) -> Paragraph {
    Paragraph {
        runs: runs
            .iter()
            .map(|text| TextRun {
                text: (*text).to_owned(),
                properties: RunProperties::default(),
                field_type: None,
            })
            .collect(),
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

fn placed(paragraphs: &[Paragraph], width: f64) -> Vec<PlacedLine> {
    place_paragraphs(
        paragraphs,
        BlockBox {
            width,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
            spc_first_last_para: false,
            face_lines: false,
        },
        18.0,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        &HeuristicTextMeasurer,
    )
}

fn endings(paragraphs: &[Paragraph], width: f64) -> Vec<LineEnding> {
    placed(paragraphs, width)
        .iter()
        .map(|placed| placed.ending)
        .collect()
}

/// `<a:br/>` is a `\n` run to the model: the line before it ends at a
/// break even with spaces hanging after its words, a full line wraps,
/// and a paragraph's last line ends the paragraph. CJK equality: the
/// words are Latin, Hangul, kana, Simplified and Traditional Han.
#[test]
fn a_line_ends_at_a_break_a_wrap_or_its_paragraph() {
    for word in ["ab", "한글", "かな", "汉字", "漢字"] {
        let broken = paragraph(&[&format!("{word}  "), "\n", word]);
        let next = paragraph(&[word]);
        assert_eq!(
            endings(&[broken, next], 2000.0),
            vec![
                LineEnding::Break,
                LineEnding::Paragraph,
                LineEnding::Paragraph
            ],
            "{word:?}"
        );
        // Two breaks in a row leave an empty line, which the second ends.
        let twice = paragraph(&[word, "\n", "\n", word]);
        assert_eq!(
            endings(&[twice], 2000.0),
            [LineEnding::Break, LineEnding::Break, LineEnding::Paragraph],
            "{word:?}"
        );
        let long = paragraph(&[&format!("{word} {}", "w".repeat(40))]);
        let wrapped = endings(&[long], 120.0);
        assert!(wrapped.len() > 1, "{word:?}");
        assert!(
            wrapped[..wrapped.len() - 1]
                .iter()
                .all(|ending| *ending == LineEnding::Wrap)
        );
        assert_eq!(wrapped.last(), Some(&LineEnding::Paragraph));
    }
}

/// A soft hyphen has no room but where a line breaks at it, which draws it as
/// a hyphen.
#[test]
fn a_line_that_breaks_at_a_soft_hyphen_takes_the_room_of_its_hyphen() {
    let para = paragraph(&["co\u{ad}op"]);
    let glyphs = |width: f64| -> Vec<Vec<f64>> {
        placed(std::slice::from_ref(&para), width)
            .iter()
            .map(|placed| {
                let line = &placed.line;
                let glyphs = line_glyphs(&para, line, 18.0, 1.0, &HeuristicTextMeasurer);
                let advances: Vec<f64> = glyphs.iter().map(|glyph| glyph.advance).collect();
                assert!((advances.iter().sum::<f64>() - line.width).abs() < 1e-9);
                advances
            })
            .collect()
    };
    let (letter, hyphen) = (
        HeuristicTextMeasurer.measure_text_width("o", 18.0, FontStyle::default(), None, None),
        HeuristicTextMeasurer.measure_text_width("-", 18.0, FontStyle::default(), None, None),
    );
    assert_eq!(glyphs(500.0), [vec![letter, letter, 0.0, letter, letter]]);
    assert_eq!(
        glyphs(2.5 * letter + hyphen),
        [vec![letter, letter, hyphen], vec![letter, letter]]
    );
}
