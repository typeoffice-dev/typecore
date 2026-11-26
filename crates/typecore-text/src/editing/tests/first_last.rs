//! A body held at the middle or the foot is held by the same height whether its
//! lines are drawn or the frame cuts them off: a caret in a paragraph the frame
//! cut stands where the uncut body draws its line, with `@spcFirstLastPara` set
//! or not.

use slideglance_font::text_model::{
    Paragraph, ParagraphProperties, SpacingValue, TextBody, TextVerticalType, VerticalAnchor,
    VerticalOverflow,
};
use slideglance_units::HundredthPt;

use super::{TextPos, body, edit, middle, paragraph, run};

/// Three paragraphs with a space before and after each, held `anchor`.
fn spaced(anchor: VerticalAnchor, first_last: bool, overflow: VerticalOverflow) -> TextBody {
    let pts = |value: i64| {
        Some(SpacingValue::Pts {
            value: HundredthPt::new(value),
        })
    };
    let props = ParagraphProperties {
        space_before: pts(1800),
        space_after: pts(900),
        ..ParagraphProperties::default()
    };
    let mut body = body(
        ["first", "second", "last"]
            .iter()
            .map(|text| paragraph_with(&props, text))
            .collect(),
        TextVerticalType::Horz,
    );
    let bp = &mut body.body_properties;
    bp.anchor = anchor;
    bp.spc_first_last_para = first_last;
    bp.vertical_overflow = overflow;
    body
}

fn paragraph_with(props: &ParagraphProperties, text: &str) -> Paragraph {
    let mut para = paragraph(vec![run(text, "en-US")]);
    para.properties = props.clone();
    para
}

#[test]
fn a_caret_in_a_cut_paragraph_stands_where_the_uncut_body_draws_it() {
    // A frame too short for the first line, so the cut takes every paragraph.
    let frame = (400.0, 20.0);
    let mut failures = Vec::new();
    for anchor in [VerticalAnchor::Ctr, VerticalAnchor::B] {
        for first_last in [false, true] {
            let uncut = spaced(anchor, first_last, VerticalOverflow::Overflow);
            let cut = spaced(anchor, first_last, VerticalOverflow::Clip);
            let (uncut, cut) = (edit(&uncut, frame), edit(&cut, frame));
            for paragraph in 0..3 {
                let pos = TextPos::new(paragraph, 0);
                let (want, got) = (middle(&uncut, pos).y, middle(&cut, pos).y);
                if (want - got).abs() >= 0.5 {
                    failures.push(format!(
                        "{anchor:?} fl={first_last} paragraph {paragraph}: uncut {want}, cut {got}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
