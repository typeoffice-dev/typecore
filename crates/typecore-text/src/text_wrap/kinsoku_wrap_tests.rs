//! Kinsoku: the CJK line-breaking restrictions a wrapped line honours.

use super::hangul_wrap_tests::lines;
use super::tests::make_paragraph_with_props;
use super::*;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_units::Pt;

use slideglance_font::kinsoku::forbids_break_for;

/// Every adjacent line pair whose break a kinsoku rule forbids.
fn kinsoku_violations(out: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for pair in out.windows(2) {
        let (Some(before), Some(after)) = (pair[0].chars().last(), pair[1].chars().next()) else {
            continue;
        };
        if forbids_break_for(before, after, &Kinsoku::level(KinsokuLevel::Strict), None) {
            found.push(format!("{} / {}", pair[0], pair[1]));
        }
    }
    found
}

/// Wraps `text` at every column width in the sweep and returns the
/// forbidden breaks, each tagged with the width that produced it. A
/// single width proves nothing: the break lands on a different
/// character at every column.
fn violations_across_widths(text: &str, widths: std::ops::Range<u32>) -> Vec<String> {
    let mut found = Vec::new();
    for width in widths.step_by(7) {
        let out = lines(text, f64::from(width));
        for hit in kinsoku_violations(&out) {
            found.push(format!("{width}px: {hit}"));
        }
    }
    found
}

#[test]
fn a_closing_bracket_never_opens_a_line() {
    // Korean, Japanese, Simplified Chinese, Traditional Chinese - the
    // project's CJK-equality rule admits no per-script exception.
    for text in [
        "화면 오른쪽 위의 「선택 창」을 선택합니다",
        "画面右上の 「選択ウィンドウ」 を選択します",
        "选择屏幕右上角的 （选择窗格） 按钮",
        "選擇畫面右上角的 《選取範圍窗格》 按鈕",
    ] {
        let found = violations_across_widths(text, 120..400);
        assert!(found.is_empty(), "닫는 괄호가 줄 앞에 왔다: {found:?}");
    }
}

#[test]
fn an_opening_bracket_never_ends_a_line() {
    for text in [
        "설정 화면에서 「자동 저장」 항목을 확인해 주세요",
        "設定画面で 「自動保存」 の項目を確認してください",
        "在设置页面确认 「自动保存」 这一项",
        "在設定畫面確認 「自動儲存」 這一項",
    ] {
        let found = violations_across_widths(text, 120..400);
        assert!(found.is_empty(), "여는 괄호가 줄 끝에 남았다: {found:?}");
    }
}

/// The middle dot is not among the marks here: Korean, Japanese and
/// Traditional Chinese runs let it open or end a line, measured, and
/// `a_middle_dot_ends_a_line_where_the_language_lets_it` covers it. Nor is the
/// ellipsis in the Korean sentence: a Korean line opens on it
/// (`a_korean_line_opens_on_what_its_lists_leave_out`).
#[test]
fn sentence_punctuation_never_opens_a_line() {
    for text in [
        "첫째 항목을 저장한다, 둘째 항목을 반출한다. 끝으로 승인한다",
        "会議の記録を保存する。承認を待つ、そして公開する。",
        "保存会议记录。等待批准，然后发布。",
        "儲存會議記錄。等待核准，然後發佈。",
    ] {
        let found = violations_across_widths(text, 120..400);
        assert!(found.is_empty(), "문장 부호가 줄 앞에 왔다: {found:?}");
    }
}

#[test]
fn a_unit_stays_with_its_number() {
    // SI spacing puts a space before the unit, which is the only way
    // the sign can open a token at all.
    let found = violations_across_widths("측정 결과 온도는 25 ℃ 이고 습도는 60 % 이다", 120..400);
    assert!(found.is_empty(), "단위 기호가 줄 앞에 왔다: {found:?}");
}

#[test]
fn a_currency_sign_stays_with_its_number() {
    // A Korean run holds the rules across the space between words; the
    // Korean set names the fullwidth won sign.
    let found = violations_across_widths("이번 분기 매출은 ￦ 1200 억원 규모다", 120..400);
    assert!(found.is_empty(), "통화 기호가 줄 끝에 남았다: {found:?}");
}

/// `text` wrapped at `width` in a run whose language is `lang`.
fn lines_in(text: &str, width: f64, lang: Option<&str>) -> Vec<String> {
    let props = RunProperties {
        font_size: Some(Pt(12.0)),
        lang: lang.map(str::to_owned),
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

/// Whether some line of `out` ends between two Hangul syllables that
/// touch in `text`: a word split where no column forced it.
fn splits_a_word(out: &[String], text: &str) -> bool {
    let hangul = |c: char| ('\u{AC00}'..='\u{D7AF}').contains(&c);
    out.windows(2).any(|pair| {
        let (Some(last), Some(first)) = (pair[0].chars().last(), pair[1].chars().next()) else {
            return false;
        };
        hangul(last) && hangul(first) && text.contains(&format!("{last}{first}"))
    })
}

#[test]
fn hangul_outside_a_korean_run_breaks_between_syllables() {
    // Measured in PowerPoint 16.113 for Mac: Malgun Gothic with no
    // `lang`, `en-US`, `ja-JP`, `zh-CN` or `zh-TW` set `기술은필` /
    // `요치`, and `ko-KR` kept every word whole. CJK equality: the
    // three other languages' runs break Hangul as they break their
    // own scripts.
    let text = "키스의 고유조건은 입술끼리 만나야 하고 특별한 기술은 필요치 않다";
    for lang in [
        None,
        Some("en-US"),
        Some("ja-JP"),
        Some("zh-CN"),
        Some("zh-TW"),
    ] {
        let split = (100..300)
            .step_by(7)
            .any(|w| splits_a_word(&lines_in(text, f64::from(w), lang), text));
        assert!(split, "{lang:?} never broke inside a word");
    }
    // From a column every word fits in.
    for w in (100..300).step_by(7) {
        let out = lines_in(text, f64::from(w), Some("ko-KR"));
        assert!(!splits_a_word(&out, text), "ko-KR at {w}: {out:?}");
    }
}

#[test]
fn a_degree_sign_after_a_space_opens_a_line_in_a_chinese_run_only() {
    // Measured in PowerPoint 16.113 for Mac: `zh-CN` and `zh-TW` runs broke
    // `25 ℃` at the space, and a `ko-KR` run kept it whole. In 16.114 a
    // `ja-JP` run kept it whole too, as it keeps `60 %` and the other signs
    // of its list with the word before them. CJK equality: one sweep per
    // language.
    let opens = |text: &str, lang: &str| {
        (40..300).step_by(3).any(|w| {
            lines_in(text, f64::from(w), Some(lang))
                .iter()
                .any(|l| l.starts_with('℃'))
        })
    };
    for (lang, text) in [("zh-CN", "气温为 25 ℃ 左右"), ("zh-TW", "氣溫為 25 ℃ 左右")]
    {
        assert!(opens(text, lang), "{lang}");
    }
    assert!(!opens("気温は 25 ℃ でした", "ja-JP"));
    assert!(!opens("기온은 25 ℃ 이었다", "ko-KR"));
}

/// Measured in PowerPoint 16.114 for Mac (`east-asian-slot` probe, `hangul`, `spaced` and
/// `korean` decks): a Korean line opens on the vertical and small forms and on `¢ ′ ″ … ー`
/// where `zh-TW` keeps the small forms off its starts, and it keeps `° ℃ % ％` and `>` off its
/// starts with the word before them, as `ja-JP` keeps them and `zh-CN` does not.
#[test]
fn a_korean_line_opens_on_what_its_lists_leave_out() {
    let opens = |mark: char, lang: &str| {
        let text = format!("가나다 라마바 {mark} 사아 자차 카타");
        // Every word and the word before the mark with it fit the column, so a Korean run
        // breaks only at the spaces and a held mark has a legal break to move to.
        (70..300).step_by(3).any(|w| {
            lines_in(&text, f64::from(w), Some(lang))
                .iter()
                .any(|l| l.starts_with(mark))
        })
    };
    for mark in ['﹐', '︶', '¢', '′', '″', '…', 'ー', '‰'] {
        assert!(opens(mark, "ko-KR"), "ko-KR opens on {mark}");
    }
    for mark in ['℃', '°', '%', '％', '>', '￠'] {
        assert!(!opens(mark, "ko-KR"), "ko-KR keeps {mark} off a start");
    }
    for mark in ['℃', '°', '%', '％'] {
        assert!(!opens(mark, "ja-JP"), "ja-JP keeps {mark} off a start");
    }
    assert!(!opens('﹐', "zh-TW"));
    assert!(opens('℃', "zh-CN"));
}

#[test]
fn a_mark_after_a_latin_word_hangs_in_a_japanese_run() {
    // Measured in PowerPoint 16.113 for Mac: a `ja-JP` run hung the `、`
    // of `または25 ℃、` past a column the `℃` just filled.
    let m = HeuristicTextMeasurer;
    let fits = m.measure_text_width("または25 ℃", 12.0, FontStyle::default(), None, None);
    let out = lines_in("または25 ℃、湿度", fits + 0.5, Some("ja-JP"));
    assert!(out[0].ends_with("℃、"), "{out:?}");
}

/// The per-character split of a word wider than its column keeps the
/// same fallback: where every position on the line is forbidden, the
/// break stays where the width put it rather than where the search
/// ran out, so the line keeps what fits.
#[test]
fn a_split_word_with_no_legal_break_keeps_what_fits() {
    for (plain, bound) in [
        ("가나다라마바사아자차", "「「가나다라마바사아"),
        ("かきくけこさしすせそ", "「「かきくけこさしす"),
        ("甲乙丙丁戊己庚辛壬癸", "「「甲乙丙丁戊己庚辛"),
        ("甲乙丙丁戊己庚辛壬癸", "《《甲乙丙丁戊己庚辛"),
    ] {
        let width = (10..200)
            .map(f64::from)
            .find(|w| {
                lines(plain, *w)
                    .first()
                    .is_some_and(|l| l.chars().count() == 2)
            })
            .expect("a width that fits two characters");
        let out = lines(bound, width);
        assert_eq!(
            out.first().map(|l| l.chars().count()),
            Some(2),
            "{bound:?} at {width}px: {out:?}"
        );
    }
}

/// A spaced middle dot is both no-start and no-end, so a short line
/// holding one has no break the rules allow near it. The break the
/// width chose then stands: the dot ends its line, which only the
/// Simplified Chinese set forbids, rather than being pushed down to
/// open the next one, which every documented set forbids. Moving it
/// also costs a line: in a narrow label 「가안 · 전수 검수」 takes three,
/// 「가안」/「· 전수」/「검수」, where two, 「가안 ·」/「전수 검수」, fit.
#[test]
fn a_middle_dot_with_no_legal_break_stays_at_the_end_of_its_line() {
    for text in [
        "가안 · 전수 검수",
        "甲案 · 全数 検査",
        "甲案 · 全数 检查",
        "甲案 · 全數 檢查",
    ] {
        // Only a column the words before the dot fit in with it has a
        // break to keep; a narrower one leaves the dot a line of its
        // own whatever the rule.
        let head = text.split(" · ").next().unwrap_or(text).to_owned() + " ·";
        let mut opened = Vec::new();
        let mut tried = 0;
        for width in 20..200 {
            if lines(&head, f64::from(width)).len() != 1 {
                continue;
            }
            tried += 1;
            let out = lines(text, f64::from(width));
            if out.iter().skip(1).any(|line| line.starts_with('·')) {
                opened.push(format!("{width}px: {out:?}"));
            }
        }
        assert!(tried > 0, "no width in the sweep fits {head:?} on one line");
        assert!(
            opened.is_empty(),
            "a middle dot opened a line in {text:?}:\n{}",
            opened.join("\n")
        );
    }
}

/// Where a space without a dot is on the line, a Korean, Japanese or
/// Traditional Chinese run still ends the line on the dot when the dot
/// fits and nothing after it does, because none of them holds U+00B7
/// at a line's end (measured in PowerPoint, see
/// `EastAsianBreaking::ends_line_on`). A rule holding it moved the
/// break back to that space and set `연계 API` / `개발 · 엔지니어링`
/// where PowerPoint sets `연계 API 개발 ·` / `엔지니어링`. A Simplified
/// Chinese run, whose set lists the dot at both ends, still moves the
/// break back. CJK equality: one text per script, and three words so
/// the dot-free space is not at an end.
#[test]
fn a_middle_dot_ends_a_line_where_the_language_lets_it() {
    for (text, held) in [
        ("가나 다라 · 마바사 아자", false),
        ("あい うえ · かきく けこ", false),
        // Traditional forms the case helper reads as `zh-TW`.
        ("會議 審發 · 數檢體 傷過", false),
        ("汉字 中文 · 文字汉 字中", true),
    ] {
        let (before, after) = text.split_once(" · ").unwrap_or((text, ""));
        let head = format!("{before} ·");
        let next = after.chars().next().unwrap_or(' ');
        let mut asked = 0;
        for width in 20..300 {
            let w = f64::from(width);
            // Only a column that fits the words through the dot and not
            // the character after it asks the question.
            if lines(&head, w).len() != 1 || lines(&format!("{head} {next}"), w).len() == 1 {
                continue;
            }
            asked += 1;
            let out = lines(text, w);
            let first = out.first().map(|l| l.trim_end().to_owned());
            assert_eq!(
                first.as_deref() == Some(head.as_str()),
                !held,
                "{text:?} at {width}px: {out:?}"
            );
        }
        assert!(asked > 0, "no column in the sweep asks about {text:?}");
    }
}

/// Concatenated text of one wrapped line.
fn line_text(line: &WrappedLine) -> String {
    line.segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<String>()
}

#[test]
fn a_bracket_in_its_own_run_moves_down_too() {
    // PowerPoint often gives the bracket its own run. The break has
    // to move even though the offending character and the word it
    // binds to carry different properties.
    let plain = RunProperties {
        font_size: Some(Pt(12.0)),
        lang: Some("ko-KR".to_string()),
        ..RunProperties::default()
    };
    let bold = RunProperties {
        bold: Some(true),
        ..plain.clone()
    };
    let mut paragraph = make_paragraph_with_props(
        &["화면 오른쪽 위의 「선택 창", "」", "을 선택합니다"],
        &plain,
    );
    paragraph.runs[1].properties = bold;
    let out: Vec<String> = wrap_paragraph(&paragraph, 190.0, 12.0, 1.0, &HeuristicTextMeasurer)
        .iter()
        .map(line_text)
        .collect();
    assert!(
        out.len() > 1,
        "줄이 나뉘지 않아 시험이 성립하지 않는다: {out:?}"
    );
    assert!(
        kinsoku_violations(&out).is_empty(),
        "런이 나뉘면 금칙이 풀렸다: {out:?}"
    );
}

#[test]
fn the_bracket_moves_down_with_the_word_before_it() {
    // The repro: the column fits 「선택 창 but not the closing bracket,
    // so 창」 goes down together instead of 」 opening the line.
    let out = lines("화면 오른쪽 위의 「선택 창」을 선택합니다", 190.0);
    assert!(
        out.len() > 1,
        "줄이 나뉘지 않아 시험이 성립하지 않는다: {out:?}"
    );
    for line in &out {
        assert!(
            !line.starts_with('」'),
            "닫는 괄호로 줄이 시작했다: {out:?}"
        );
    }
    assert!(
        out.iter().any(|l| l.contains("창」")),
        "닫는 괄호가 앞 낱말과 붙어 있지 않다: {out:?}"
    );
}

#[test]
fn a_break_is_allowed_when_the_rule_cannot_be_honoured() {
    // One 어절 fills the column, so moving the bracket down would
    // leave the line empty. The rule yields and the wrap terminates
    // with every character still present.
    let out = lines("계통감시장치」를", 40.0);
    assert!(out.len() > 1, "칸보다 긴 글이 나뉘지 않았다: {out:?}");
    assert_eq!(
        out.concat().replace(' ', ""),
        "계통감시장치」를",
        "글자가 사라지거나 늘었다: {out:?}"
    );
}

#[test]
fn wrapping_keeps_every_character() {
    let text = "화면 오른쪽 위의 「선택 창」을 선택합니다";
    for width in (120..400).step_by(7) {
        let out = lines(text, f64::from(width));
        assert_eq!(
            out.concat().replace(' ', ""),
            text.replace(' ', ""),
            "{width}px에서 글자가 달라졌다: {out:?}"
        );
    }
}

#[test]
fn latin_word_boundaries_are_unchanged() {
    let out = lines("The quick brown fox jumps over the lazy dog", 160.0);
    assert!(out.len() > 1, "줄이 나뉘지 않았다: {out:?}");
    for line in &out {
        assert!(
            !line.trim().contains("  "),
            "라틴 문자 줄바꿈이 달라졌다: {out:?}"
        );
    }
    assert_eq!(
        out.iter()
            .map(|l| l.trim().to_string())
            .collect::<Vec<_>>()
            .join(" "),
        "The quick brown fox jumps over the lazy dog"
    );
}
