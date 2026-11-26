use super::tests::make_paragraph_with_props;
use super::*;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_units::Pt;

/// Wraps `text` in a column of `width` at `level` and returns the
/// lines as plain strings.
fn lines(text: &str, width: f64, level: KinsokuLevel) -> Vec<String> {
    let props = RunProperties {
        font_size: Some(Pt(12.0)),
        lang: super::tests::cjk_language_of(text),
        ..RunProperties::default()
    };
    wrap_paragraph_with_first_line(
        &make_paragraph_with_props(&[text], &props),
        &WrapColumn::new(width).with_kinsoku(&Kinsoku::level(level)),
        12.0,
        1.0,
        &HeuristicTextMeasurer,
        &|_| None,
    )
    .into_iter()
    .map(|line| {
        line.segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<String>()
    })
    .collect()
}

/// Whether any line opens with `ch` across a sweep of column widths.
/// One width proves nothing: the break lands on a different
/// character at every column.
///
/// The sweep starts at a column that holds several tokens. A column
/// too narrow for the bracketed group has nowhere to carry the
/// bracket back to, and the wrapper keeps one token on the finished
/// line rather than emit an empty one; that escape is not what these
/// tests are about.
fn ever_opens_a_line(text: &str, ch: char, level: KinsokuLevel) -> bool {
    (60..200).any(|w| {
        lines(text, f64::from(w), level)
            .iter()
            .skip(1)
            .any(|line| line.starts_with(ch))
    })
}

#[test]
fn a_small_kana_opens_a_line_only_at_the_standard_level() {
    // `っ` belongs to the syllable before it, so the strict set holds
    // it back and the standard set lets it through.
    let text = "きょうはいいてんきですからさんぽにいきましょう";
    assert!(
        !ever_opens_a_line(text, 'ょ', KinsokuLevel::Strict),
        "the strict set must never let a small kana open a line"
    );
    assert!(
        ever_opens_a_line(text, 'ょ', KinsokuLevel::Standard),
        "the standard set has no small kana in it"
    );
}

/// In Japanese and both Chinese scripts the bracket never opens a
/// line. A Korean run breaks between words, and `검토（초안）를` is one:
/// where it fits the column the bracket stays inside it, and where it
/// does not it is split by character with no rule held, as
/// `PowerPoint` splits it, so the sweep for it starts at a column the
/// word fits in.
#[test]
fn a_closing_bracket_opens_no_line_at_either_level() {
    for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
        for text in [
            "会議録（検討本）を配布します",
            "会议录（审议本）分发",
            "會議錄（審議本）分發",
        ] {
            assert!(!ever_opens_a_line(text, '）', level), "{text} at {level:?}");
        }
        let korean = "문서 검토（초안）를 배포합니다";
        let fits = (60..400)
            .find(|w| lines("검토（초안）를", f64::from(*w), level).len() == 1)
            .expect("a column the word fits");
        let opened = (fits..fits + 140).any(|w| {
            lines(korean, f64::from(w), level)
                .iter()
                .skip(1)
                .any(|line| line.starts_with('）'))
        });
        assert!(!opened, "{korean} at {level:?}");
    }
}

#[test]
fn the_column_constructors_take_the_schema_default() {
    assert_eq!(
        WrapColumn::new(100.0).kinsoku,
        Kinsoku::level(KinsokuLevel::Strict),
        "a caller that carries no deck answer breaks lines as before"
    );
    assert_eq!(
        WrapColumn::new(100.0).kinsoku,
        Kinsoku::level(KinsokuLevel::Strict)
    );
}
