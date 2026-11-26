use super::tests::make_paragraph_with_props;
use super::*;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_units::Pt;

pub(super) fn lines(text: &str, width: f64) -> Vec<String> {
    let props = RunProperties {
        font_size: Some(Pt(12.0)),
        lang: super::tests::cjk_language_of(text),
        ..RunProperties::default()
    };
    wrap_paragraph(
        &make_paragraph_with_props(&[text], &props),
        width,
        12.0,
        1.0,
        &HeuristicTextMeasurer,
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

/// `text` wrapped at `width` with `eaLnBrk` stated as `ea_line_break`.
fn lines_breaking(text: &str, width: f64, ea_line_break: Option<bool>) -> Vec<String> {
    let props = RunProperties {
        font_size: Some(Pt(12.0)),
        lang: super::tests::cjk_language_of(text),
        ..RunProperties::default()
    };
    let mut paragraph = make_paragraph_with_props(&[text], &props);
    paragraph.properties.east_asian_line_break = ea_line_break;
    wrap_paragraph(&paragraph, width, 12.0, 1.0, &HeuristicTextMeasurer)
        .iter()
        .map(|line| line.segments.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// `eaLnBrk="0"` keeps an unspaced East Asian word whole and breaks at
/// the space before it, in Chinese, Japanese and Korean text alike
/// (CJK equality); stated `1` or left out, Han and kana break between
/// characters as before.
#[test]
fn ea_line_break_off_keeps_every_scripts_words_whole() {
    let cases = [
        ("简化字是 中华人民共和国", "中华人民共和国"),
        ("正體字是 未經簡化的漢字", "未經簡化的漢字"),
        ("仮名は 日本語を表記する", "日本語を表記する"),
        ("한글은 조선의제4대임금", "조선의제4대임금"),
    ];
    for (text, word) in cases {
        let whole = lines_breaking(text, 140.0, Some(false));
        assert!(whole.len() > 1, "the case does not wrap: {whole:?}");
        assert_eq!(
            whole.iter().filter(|l| l.contains(word)).count(),
            1,
            "「{word}」 is broken under eaLnBrk=0: {whole:?}"
        );
    }
    for (text, word) in &cases[..3] {
        for stated in [None, Some(true)] {
            let broken = lines_breaking(text, 140.0, stated);
            assert!(
                !broken.iter().any(|l| l.contains(word)),
                "「{word}」 stays whole under eaLnBrk={stated:?}: {broken:?}"
            );
        }
    }
}

#[test]
fn a_hangul_eojeol_is_not_split_across_lines() {
    // Korean writes spaces between 어절 and breaks at them. Splitting
    // 「플랫폼을」 into 「플랫」/「폼을」 is what every Korean word
    // processor turns off.
    let out = lines("인메모리 플랫폼을 24개월 안에 개발한다", 120.0);
    assert!(
        out.len() > 1,
        "줄이 나뉘지 않아 시험이 성립하지 않는다: {out:?}"
    );
    for word in ["인메모리", "플랫폼을", "24개월", "안에", "개발한다"] {
        let whole = out.iter().filter(|l| l.contains(word)).count();
        assert_eq!(whole, 1, "「{word}」가 한 줄에 온전히 있지 않다: {out:?}");
    }
}

#[test]
fn han_and_kana_still_break_between_characters() {
    // Chinese and Japanese carry no word delimiter, so the per-character
    // break has to survive the Hangul change.
    let out = lines("電力系統安定度監視制御装置", 60.0);
    assert!(out.len() > 1, "한자가 한 줄에 다 들어갔다: {out:?}");
}

#[test]
fn an_eojeol_wider_than_the_column_still_splits() {
    // keep-all is a preference, not a guarantee - a 어절 that cannot fit
    // falls back to per-character splitting rather than overflowing.
    let out = lines("전력계통안정도통합감시시스템개발사업", 60.0);
    assert!(out.len() > 1, "칸보다 긴 어절이 쪼개지지 않았다: {out:?}");
}

#[test]
fn an_eojeol_wider_than_the_column_splits_after_other_words() {
    // The same 어절 carried down after words that started the line was
    // carried whole and overhung the column: only a line's first token
    // was split. Three lines of it at least, so the split is not only
    // the first break.
    for text in [
        "표지 전력계통안정도통합감시시스템개발사업전력계통안정도통합감시시스템개발사업",
        "표지 제외한다.가나다라마바사아자차카타파하가나다라마바사아자차카타파하",
    ] {
        let out = lines(text, 120.0);
        assert!(out.len() > 3, "칸보다 긴 어절이 쪼개지지 않았다: {out:?}");
        assert_eq!(out[0], "표지", "{out:?}");
        assert_eq!(out.concat().replace(' ', ""), text.replace(' ', ""));
    }
}
