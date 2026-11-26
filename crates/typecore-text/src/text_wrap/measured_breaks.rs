//! The line-break rules measured in `PowerPoint`: hanging punctuation,
//! punctuation inside a word, breaking inside a word, and the widths a
//! word split by character wraps to. Every character is 10 px and a space
//! 5 px, so each case states its break by counting.

use slideglance_font::text_model::{
    Paragraph, ParagraphProperties, RunProperties, TabStop, TabStopAlignment, TextRun,
};
use slideglance_units::Emu;

use super::{WrapColumn, WrappedLine, wrap_paragraph_with_first_line};
use slideglance_font::text_measurer::{FontStyle, TextMeasurer};

struct TenPx;

impl TextMeasurer for TenPx {
    fn measure_text_width(
        &self,
        text: &str,
        _font_size_pt: f64,
        _style: FontStyle,
        _font_family: Option<&str>,
        _font_family_ea: Option<&str>,
    ) -> f64 {
        text.chars()
            .map(|c| if c == ' ' { 5.0 } else { 10.0 })
            .sum()
    }

    fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        1.2
    }

    fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        0.8
    }
}

fn paragraph(text: &str, properties: ParagraphProperties) -> Paragraph {
    Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                lang: super::tests::cjk_language_of(text),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties,
        end_para_run_properties: None,
    }
}

fn lines(paragraph: &Paragraph, column: &WrapColumn) -> Vec<String> {
    wrap_paragraph_with_first_line(paragraph, column, 18.0, 1.0, &TenPx, &|_| None)
        .iter()
        .map(|line: &WrappedLine| line.segments.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// A column 110 px wide, with no room beside it: eleven characters.
fn eleven() -> WrapColumn {
    WrapColumn::new(110.0)
}

const ZH: &str = "這些字形大致承襲自楷書，歷經長時間";

/// `PowerPoint` hangs the `，` that is the twelfth character past a
/// column of eleven, both where `hangingPunct` is `1` and where
/// nothing in the chain states it.
#[test]
fn closing_punctuation_hangs_past_the_column() {
    for hang in [None, Some(true)] {
        let p = paragraph(
            ZH,
            ParagraphProperties {
                hanging_punctuation: hang,
                ..ParagraphProperties::default()
            },
        );
        assert_eq!(
            lines(&p, &eleven()),
            ["這些字形大致承襲自楷書，", "歷經長時間"],
            "hangingPunct {hang:?}"
        );
    }
}

/// With `hangingPunct="0"` `PowerPoint` takes `書` down with the `，`
/// that may not open a line.
#[test]
fn without_hanging_the_character_before_goes_down_with_it() {
    let p = paragraph(
        ZH,
        ParagraphProperties {
            hanging_punctuation: Some(false),
            ..ParagraphProperties::default()
        },
    );
    assert_eq!(
        lines(&p, &eleven()),
        ["這些字形大致承襲自楷", "書，歷經長時間"]
    );
}

/// A word wider than two columns is split by characters, and there
/// too a closing mark that falls one past the column hangs where
/// `hangingPunct` allows it. Where it does not, the mark stays off the
/// line it fell past. The mark is inside the word, so the check that a
/// word hangs when all of it but a final mark fits does not decide it.
#[test]
fn a_split_word_hangs_its_closing_mark_only_where_hanging_is_on() {
    let word = format!("{}.後", "x".repeat(22));
    let wrapped = |hang: Option<bool>| {
        let mut p = paragraph(
            &word,
            ParagraphProperties {
                hanging_punctuation: hang,
                ..ParagraphProperties::default()
            },
        );
        p.runs[0].properties.lang = Some("zh-TW".to_owned());
        lines(&p, &eleven())
    };
    assert_eq!(
        wrapped(Some(true)),
        [
            "x".repeat(11),
            format!("{}.", "x".repeat(11)),
            "後".to_owned()
        ]
    );
    let off = wrapped(Some(false));
    assert!(!off[1].ends_with('.'), "hanging is off: {off:?}");
    assert_eq!(off.concat(), word, "no character is lost: {off:?}");
}

/// Where `PowerPoint` puts a mark that falls one past a column of
/// eleven, by the run's language (measured in a 13-em column, the
/// fourteenth character the mark): Chinese hangs `」`, `）` and `！`
/// and takes the character before `．` down; Japanese hangs `、` and
/// `。` and takes the character before `」` down; Korean and a run
/// naming no East Asian language let every mark open the next line.
/// CJK equality: each script is asked the same question and answers
/// from the one table.
#[test]
fn a_mark_past_the_column_breaks_as_the_runs_language_sets_it() {
    const HAN: &str = "字書寫形式臺灣香港香港";
    const KANA: &str = "いろはにほへとちりぬる";
    const HANGUL: &str = "가나다라마바사아자차카";
    let with = |base: &str, mark: char, lang: Option<&str>| {
        let mut p = paragraph(&format!("{base}{mark}與後"), ParagraphProperties::default());
        p.runs[0].properties.lang = lang.map(str::to_owned);
        let out = lines(&p, &eleven());
        if out[0].chars().count() == 12 {
            "hangs"
        } else if out[0].chars().count() == 10 {
            "takes one down"
        } else if out[1].starts_with(mark) {
            "opens the next line"
        } else {
            panic!("{base}{mark} in {lang:?}: {out:?}")
        }
    };
    for (base, mark, lang, expected) in [
        (HAN, '」', Some("zh-TW"), "hangs"),
        (HAN, '」', Some("zh-CN"), "hangs"),
        (HAN, '）', Some("zh-CN"), "hangs"),
        (HAN, '！', Some("zh-TW"), "hangs"),
        (HAN, '．', Some("zh-CN"), "takes one down"),
        (KANA, '。', Some("ja-JP"), "hangs"),
        (KANA, '、', Some("ja-JP"), "hangs"),
        (KANA, '」', Some("ja-JP"), "takes one down"),
        (KANA, '」', Some("ko-KR"), "opens the next line"),
        (HANGUL, '」', Some("ko-KR"), "opens the next line"),
        (HANGUL, '。', Some("ko-KR"), "opens the next line"),
        (HAN, '。', None, "opens the next line"),
        (HAN, '」', Some("en-US"), "opens the next line"),
        (KANA, '」', None, "opens the next line"),
    ] {
        assert_eq!(with(base, mark, lang), expected, "{base}{mark} in {lang:?}");
    }
}

/// Where `PowerPoint` puts a mark that ends a word fitting the column
/// but for the mark, by the run's language. Measured in PowerPoint
/// 16.113 for Mac: `가나다 이다`, the mark, ` 끝` at 12 pt in a column
/// 0.3 pt wider than the text before the mark, one box per slide, and
/// again with native text before the mark (see
/// [`slideglance_font::kinsoku::EastAsianBreaking::hangs`] and
/// [`slideglance_font::kinsoku::EastAsianBreaking::opens_line_on`]). A Korean run
/// sets `이다` whole, so taking one down takes the word. CJK equality:
/// the four scripts are each asked about the marks where they differ.
#[test]
fn a_mark_after_a_fitting_word_breaks_as_the_runs_language_sets_it() {
    // `가나다 이다` is 55 px; the column holds it with 2 px to spare.
    let column = WrapColumn::new(57.0);
    let first_line = |mark: char, lang: &str| {
        let mut p = paragraph(
            &format!("가나다 이다{mark} 끝"),
            ParagraphProperties::default(),
        );
        p.runs[0].properties.lang = Some(lang.to_owned());
        let out = lines(&p, &column);
        match out[0].trim_end() {
            l if l.ends_with(mark) => "hangs",
            "가나다 이다" if out[1].starts_with(mark) => "opens the next line",
            "가나다 이" | "가나다" => "takes one down",
            _ => panic!("{mark} in {lang}: {out:?}"),
        }
    };
    for (mark, lang, expected) in [
        ('.', "ko-KR", "hangs"),
        (')', "ko-KR", "hangs"),
        ('”', "ko-KR", "hangs"),
        ('．', "ko-KR", "hangs"),
        ('%', "ko-KR", "takes one down"),
        ('.', "ja-JP", "hangs"),
        (',', "ja-JP", "hangs"),
        ('、', "ja-JP", "hangs"),
        (')', "ja-JP", "takes one down"),
        ('%', "ja-JP", "takes one down"),
        ('〗', "ja-JP", "opens the next line"),
        ('～', "ja-JP", "opens the next line"),
        ('.', "zh-CN", "hangs"),
        ('！', "zh-CN", "hangs"),
        ('］', "zh-CN", "hangs"),
        ('．', "zh-CN", "takes one down"),
        ('〙', "zh-CN", "opens the next line"),
        ('ー', "zh-CN", "opens the next line"),
        ('っ', "zh-CN", "opens the next line"),
        ('」', "zh-TW", "hangs"),
        ('］', "zh-TW", "opens the next line"),
        ('｝', "zh-TW", "opens the next line"),
        ('々', "zh-TW", "opens the next line"),
        ('.', "en-US", "opens the next line"),
    ] {
        assert_eq!(first_line(mark, lang), expected, "{mark} in {lang}");
    }
}

/// `altLang` names the run's East Asian language as `lang` does:
/// `en-US` beside `zh-CN` hangs as Chinese does.
#[test]
fn the_alternate_language_sets_the_rules_as_the_language_does() {
    let mut p = paragraph(
        "字書寫形式臺灣香港香港」與後",
        ParagraphProperties::default(),
    );
    p.runs[0].properties.lang = Some("en-US".to_owned());
    p.runs[0].properties.alt_lang = Some("zh-CN".to_owned());
    assert_eq!(lines(&p, &eleven())[0].chars().count(), 12);
}

/// `PowerPoint` sets `카타파하「거너더러」머버서` as one word: no break
/// at either bracket, so a line that cannot hold the word breaks it
/// by character and `머` follows `」` on the line the word overran.
#[test]
fn cjk_punctuation_inside_a_hangul_word_opens_no_break() {
    let p = paragraph(
        "가나 카타파하「거너더러」머버서어저처커터",
        ParagraphProperties::default(),
    );
    let out = lines(&p, &WrapColumn::new(115.0));
    assert_eq!(out, ["가나", "카타파하「거너더러」머", "버서어저처커터"]);
}

/// A word split by character wraps its first chunk to the first
/// line's width and every chunk after it to the column's.
#[test]
fn a_word_split_by_character_wraps_later_chunks_to_the_column() {
    let column = WrapColumn {
        first_line_width: 150.0,
        ..WrapColumn::new(100.0)
    };
    let p = paragraph(
        "가나다라마바사아자차카타파하거너더러머버서어저처커터퍼허고노도로",
        ParagraphProperties::default(),
    );
    let out = lines(&p, &column);
    assert_eq!(out[0].chars().count(), 15, "{out:?}");
    assert_eq!(out[1].chars().count(), 10, "{out:?}");
    assert_eq!(out[2].chars().count(), 7, "{out:?}");
}

fn tab_advances(text: &str, stops: &[(i64, TabStopAlignment)], column: &WrapColumn) -> Vec<f64> {
    let props = ParagraphProperties {
        tab_stops: stops
            .iter()
            .map(|(px, alignment)| TabStop {
                position: Emu::new(px * 9525),
                alignment: *alignment,
            })
            .collect(),
        ..ParagraphProperties::default()
    };
    wrap_paragraph_with_first_line(&paragraph(text, props), column, 18.0, 1.0, &TenPx, &|_| {
        None
    })
    .iter()
    .flat_map(|line| line.segments.iter().filter_map(|s| s.tab_advance))
    .collect()
}

/// `PowerPoint` sets `Name\tRole\tScore` on a left stop at 288 px and
/// a right one at 624 px, measured from the inset: `Role` starts at
/// the first and `Score` ends at the second. A centred stop centres
/// what follows it on the stop.
#[test]
fn a_tab_moves_the_pen_to_its_stop_by_its_alignment() {
    let column = WrapColumn::new(1000.0);
    let stops = [(288, TabStopAlignment::L), (624, TabStopAlignment::R)];
    // "Alice" is 50 px, "Engineer" 80, "98" 20.
    assert_eq!(
        tab_advances("Alice\tEngineer\t98", &stops, &column),
        [238.0, 624.0 - 368.0 - 20.0]
    );
    let centred = [(300, TabStopAlignment::Ctr)];
    assert_eq!(
        tab_advances("ab\tcdef", &centred, &column),
        [300.0 - 20.0 - 20.0]
    );
}

/// A right-to-left paragraph measures its stops from the right and
/// keeps their physical sides, as `PowerPoint` sets `AB<tab>CD` in an
/// `rtl="1"` paragraph: after a left stop `CD`'s left edge is on the
/// stop, after a right stop its right edge, after a centred one its
/// middle, after a default stop its right edge, and after a decimal
/// stop the left edge of the dot of `1.5`. Each advance runs from the
/// right: "ab" is 20 px, "cd" 20 and the stop 100 px in.
#[test]
fn a_right_to_left_tab_keeps_its_stops_physical_side() {
    let column = WrapColumn::new(1000.0);
    let rtl_advances = |text: &str, stops: &[(i64, TabStopAlignment)]| {
        let props = ParagraphProperties {
            rtl: true,
            tab_stops: stops
                .iter()
                .map(|(px, alignment)| TabStop {
                    position: Emu::new(px * 9525),
                    alignment: *alignment,
                })
                .collect(),
            ..ParagraphProperties::default()
        };
        wrap_paragraph_with_first_line(&paragraph(text, props), &column, 18.0, 1.0, &TenPx, &|_| {
            None
        })
        .iter()
        .flat_map(|line| line.segments.iter().filter_map(|s| s.tab_advance))
        .collect::<Vec<f64>>()
    };
    assert_eq!(
        rtl_advances("ab\tcd", &[(100, TabStopAlignment::L)]),
        [60.0]
    );
    assert_eq!(
        rtl_advances("ab\tcd", &[(100, TabStopAlignment::R)]),
        [80.0]
    );
    assert_eq!(
        rtl_advances("ab\tcd", &[(100, TabStopAlignment::Ctr)]),
        [70.0]
    );
    assert_eq!(rtl_advances("ab\tcd", &[]), [76.0]);
    // "1.5" is 30 px, "1" 10: the dot's left edge is 20 px from the
    // text's right edge, so the text starts 80 px in.
    assert_eq!(
        rtl_advances("ab\t1.5", &[(100, TabStopAlignment::Dec)]),
        [60.0]
    );
    assert_eq!(
        rtl_advances(
            "ab\tcd\tef",
            &[(100, TabStopAlignment::L), (200, TabStopAlignment::L)]
        ),
        [60.0, 80.0]
    );
}

/// A decimal stop puts the left edge of the first decimal separator
/// on the stop, the separator judged in its own run's language, and
/// ends text holding none there, as `PowerPoint` sets `12.345` and
/// `1,234.5` in `en-US`, `1,5` in `de-DE` (on the comma) and `1,5`
/// in `en-US` and `1.5` in `de-DE` (ending at the stop).
#[test]
fn a_decimal_stop_aligns_the_separator_of_the_texts_language() {
    let column = WrapColumn::new(1000.0);
    let advance = |runs: &[(&str, Option<&str>)]| -> Vec<f64> {
        let props = ParagraphProperties {
            tab_stops: vec![TabStop {
                position: Emu::new(300 * 9525),
                alignment: TabStopAlignment::Dec,
            }],
            ..ParagraphProperties::default()
        };
        let mut para = paragraph(runs[0].0, props);
        para.runs = runs
            .iter()
            .map(|(text, lang)| {
                let mut run = para.runs[0].clone();
                run.text = (*text).to_owned();
                run.properties.lang = lang.map(str::to_owned);
                run
            })
            .collect();
        wrap_paragraph_with_first_line(&para, &column, 18.0, 1.0, &TenPx, &|_| None)
            .iter()
            .flat_map(|line| line.segments.iter().filter_map(|s| s.tab_advance))
            .collect()
    };
    // "a" is 10 px; the stop is 300 px in.
    assert_eq!(advance(&[("a\t12.345", Some("en-US"))]), [270.0]);
    assert_eq!(advance(&[("a\t1,234.5", Some("en-US"))]), [240.0]);
    assert_eq!(advance(&[("a\t1,5", Some("de-DE"))]), [280.0]);
    assert_eq!(advance(&[("a\t1,5", Some("en-US"))]), [260.0]);
    assert_eq!(advance(&[("a\t1.5", Some("de-DE"))]), [260.0]);
    assert_eq!(advance(&[("a\t1,5", None)]), [260.0]);
    assert_eq!(
        advance(&[("a\t1", Some("en-US")), (",5", Some("de-DE"))]),
        [280.0]
    );
}

/// Past the stated stops, and with none, a tab goes to the next
/// default stop, an inch apart where `defTabSz` names none; the stops
/// count from the inset, so a line starting 30 px in is 30 px nearer.
#[test]
fn a_tab_past_the_stated_stops_goes_to_the_next_default_one() {
    let column = WrapColumn::new(1000.0);
    assert_eq!(tab_advances("ab\tc", &[], &column), [76.0]);
    assert_eq!(
        tab_advances("ab\tc\td", &[(40, TabStopAlignment::L)], &column),
        [20.0, 96.0 - 50.0]
    );
    let indented = WrapColumn {
        line_start: 30.0,
        first_line_start: 30.0,
        ..column
    };
    assert_eq!(tab_advances("ab\tc", &[], &indented), [46.0]);
}

/// `latinLnBrk` on: `PowerPoint` breaks `brow|n` and `반|포한` at the
/// character that fills the line. Off, both words stay whole.
#[test]
fn breaking_inside_words_fills_the_line_to_the_character() {
    let on = ParagraphProperties {
        latin_line_break: Some(true),
        ..ParagraphProperties::default()
    };
    let column = WrapColumn::new(135.0);
    assert_eq!(
        lines(&paragraph("The quick brown fox", on.clone()), &column),
        ["The quick brow", "n fox"]
    );
    assert_eq!(
        lines(
            &paragraph("세종이 창제하여 반포한", on),
            &WrapColumn::new(95.0)
        ),
        ["세종이 창제하여 반", "포한"]
    );
    assert_eq!(
        lines(
            &paragraph("The quick brown fox", ParagraphProperties::default()),
            &column
        ),
        ["The quick", "brown fox"]
    );
}

/// `latinLnBrk` on in a run of an East Asian language keeps its Latin words whole:
/// PowerPoint 16.113.4 for Mac set `extraordinarily` whole in a Korean paragraph and broke
/// `doc|umentation` in an English one (`testing/powerpoint-probes/ppt-findings`,
/// `latin-breaks`). CJK equality: every East Asian language alike.
#[test]
fn an_east_asian_run_keeps_its_latin_words_whole() {
    let on = ParagraphProperties {
        latin_line_break: Some(true),
        ..ParagraphProperties::default()
    };
    let column = WrapColumn::new(135.0);
    for lang in ["ko-KR", "ja-JP", "zh-CN", "zh-TW"] {
        let mut p = paragraph("The quick brown fox", on.clone());
        p.runs[0].properties.lang = Some(lang.to_owned());
        assert_eq!(lines(&p, &column), ["The quick", "brown fox"], "{lang}");
    }
    let mut english = paragraph("The quick brown fox", on);
    english.runs[0].properties.lang = Some("en-US".to_owned());
    assert_eq!(lines(&english, &column), ["The quick brow", "n fox"]);
}
