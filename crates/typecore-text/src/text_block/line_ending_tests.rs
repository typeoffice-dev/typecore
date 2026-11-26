use super::{BlockAnchor, BlockBox, LineEnding, place_paragraphs};
use slideglance_font::kinsoku::Kinsoku;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};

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

fn endings(paragraphs: &[Paragraph], width: f64) -> Vec<LineEnding> {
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
