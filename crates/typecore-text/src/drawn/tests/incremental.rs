//! A body drawn through a [`LayoutMemo`] after each edit of a series is the body drawn
//! without one: the lines laid out again from the edit up to where the breaks meet the lines
//! before, the rest taken from the memo.

use std::sync::OnceLock;

use typecore_font::text_model::{
    BulletType, ParagraphAlignment, TabStop, TabStopAlignment, TextVerticalType, VerticalAnchor,
};
use typecore_font::{GLYPH_CACHE_BYTES, MemoisingMeasurer, RUN_CACHE_BYTES};

use super::*;
use crate::drawn::DrawnLine;
use crate::text_wrap::incremental::{PIECE_BYTES, WRAP_BYTES};
use crate::{LayoutMemo, LayoutWork, WrapWork};

/// Korean words without a language, which break between any two syllables.
const KOREAN: &str = "입력기 조합 문단 글자 한글 편집 화면 그림 표 차트 도형 ";
/// Latin words, which break at spaces.
const LATIN: &str = "composition measure layout paragraph wrapping editor glyphs ";
/// Korean and Latin words, with punctuation a line may not open with.
const MIXED: &str = "입력기 조합 composition, 글자 measure. 한글 편집(edit) 「화면」 ";

/// `words` repeated to at least `length` characters.
fn long(words: &str, length: usize) -> String {
    let mut text = String::new();
    while text.chars().count() < length {
        text.push_str(words);
    }
    text
}

/// A measurer of DejaVu Sans, made anew each time from one copy of its bytes: two drawings
/// made by two of them draw in the same face, as two drawings of a host draw through one
/// font chain.
fn faces() -> OpentypeTextMeasurer {
    static BYTES: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    font_set_measurer(&[SetFont {
        bytes: Arc::clone(BYTES.get_or_init(dejavu_bytes)),
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures")
}

/// The words of `words` in an order that does not repeat, to at least `length` characters:
/// prose, whose lines end with different room left. The text of a shorter length is the
/// start of the text of a longer one.
fn prose(words: &str, length: usize) -> String {
    let list: Vec<&str> = words.split_whitespace().collect();
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut text = String::new();
    while text.chars().count() < length {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let pick = usize::try_from(state >> 33).unwrap_or(0) % list.len();
        text.push_str(list[pick]);
        text.push(' ');
    }
    text
}

/// `body` drawn in a 640 by 480 px frame by DejaVu Sans, measured fresh.
fn fresh(body: &TextBody) -> DrawnBody {
    draw_in(
        body,
        (640.0, 480.0),
        &MemoisingMeasurer::new(Box::new(faces())),
    )
}

/// `body` drawn in a 640 by 480 px frame by DejaVu Sans through `memo`.
fn kept(body: &TextBody, memo: &LayoutMemo) -> DrawnBody {
    let context = memo.measure().context("dejavu");
    let measurer = MemoisingMeasurer::sharing(Box::new(faces()), memo.measure(), context);
    draw_in(body, (640.0, 480.0), &measurer)
}

/// `body` with `remove` characters at character `at` of paragraph `p`'s words replaced by
/// `insert`, in the run the place falls in (the last run for the end).
fn edited(body: &TextBody, p: usize, at: usize, remove: usize, insert: &str) -> TextBody {
    let mut body = body.clone();
    let runs = &mut body.paragraphs[p].runs;
    let mut start = 0;
    let last = runs.len() - 1;
    for (i, run) in runs.iter_mut().enumerate() {
        let len = run.text.chars().count();
        if at < start + len || i == last {
            let chars: Vec<char> = run.text.chars().collect();
            let from = (at - start).min(len);
            let to = (from + remove).min(len);
            let mut text: String = chars[..from].iter().collect();
            text.push_str(insert);
            text.extend(&chars[to..]);
            run.text = text;
            break;
        }
        start += len;
    }
    body
}

/// The edits of a composition and a deletion at the start, the middle and the end of
/// paragraph `p`: each body of the series is an edit of the one before it.
fn series(body: &TextBody, p: usize) -> Vec<TextBody> {
    let length: usize = body.paragraphs[p]
        .runs
        .iter()
        .map(|r| r.text.chars().count())
        .sum();
    let mut out = vec![body.clone()];
    for at in [0, length / 2 + 1, length] {
        let base = out.last().expect("the series holds a body").clone();
        for (remove, text) in [(0, "ㅎ"), (1, "하"), (1, "한ㄱ"), (2, "한글")] {
            out.push(edited(&base, p, at, remove, text));
        }
        let composed = out.last().expect("the series holds a body").clone();
        // A word typed and a character taken away.
        out.push(edited(&composed, p, at, 0, "word "));
        let typed = out.last().expect("the series holds a body").clone();
        out.push(edited(&typed, p, at, 1, ""));
    }
    out
}

/// Every body of `series` drawn through one memo equals it drawn fresh; the memo's work
/// over the series.
fn holds(series: &[TextBody]) -> LayoutWork {
    let memo = LayoutMemo::default();
    for (i, body) in series.iter().enumerate() {
        let (through, whole) = (kept(body, &memo), fresh(body));
        assert!(
            through == whole,
            "body {i} of the series: {}",
            difference(&through, &whole)
        );
    }
    memo.work()
}

/// Where two drawings of a body first part: the line and what differs on it.
fn difference(a: &DrawnBody, b: &DrawnBody) -> String {
    if a.lines.len() != b.lines.len() {
        return format!("{} lines against {}", a.lines.len(), b.lines.len());
    }
    for (i, (x, y)) in a.lines.iter().zip(&b.lines).enumerate() {
        if x != y {
            let text = |l: &DrawnLine| l.pieces.iter().map(|p| p.text.clone()).collect::<String>();
            for (p, q) in x.pieces.iter().zip(&y.pieces) {
                if p != q {
                    let glyph = p
                        .glyphs
                        .iter()
                        .zip(&q.glyphs)
                        .position(|(g, h)| g != h)
                        .map(|at| format!("{:?} / {:?}", p.glyphs[at], q.glyphs[at]));
                    return format!(
                        "line {i}, piece {:?}: glyph {glyph:?}, props equal {}, size {} {}, baseline {} {}",
                        p.text,
                        p.props == q.props,
                        p.size_pt,
                        q.size_pt,
                        p.baseline,
                        q.baseline
                    );
                }
                if p != q {
                    return format!(
                        "line {i}, piece {:?}: x {} width {} glyphs {} against x {} width {} glyphs {}",
                        p.text,
                        p.x,
                        p.width,
                        p.glyphs.len(),
                        q.x,
                        q.width,
                        q.glyphs.len()
                    );
                }
            }
            return format!(
                "line {i}: {:?} at {} against {:?} at {}",
                text(x),
                x.baseline,
                text(y),
                y.baseline
            );
        }
    }
    if a.blank_lines != b.blank_lines {
        return "the blank lines".to_owned();
    }
    format!(
        "the body: block top {} against {}",
        a.block_top, b.block_top
    )
}

/// A body of `paragraphs`, each one run of DejaVu Sans at 18 pt in paragraph `properties`.
fn body_of(texts: &[&str], properties: &ParagraphProperties) -> TextBody {
    body(
        texts
            .iter()
            .map(|t| paragraph(properties.clone(), vec![run(t, 18.0)]))
            .collect(),
    )
}

#[test]
fn a_korean_paragraph_edited_at_its_start_middle_and_end_lays_out_as_drawn_whole() {
    let text = long(KOREAN, 500);
    let work = holds(&series(
        &body_of(&[&text], &ParagraphProperties::default()),
        0,
    ));
    assert!(
        work.wrap.lines_reused > 0,
        "lines were taken over: {work:?}"
    );
    assert!(work.wrap.converged > 0, "the breaks met: {work:?}");
}

#[test]
fn a_korean_paragraph_set_word_by_word_lays_out_as_drawn_whole() {
    let text = long(KOREAN, 500);
    let mut b = body_of(&[&text], &ParagraphProperties::default());
    b.paragraphs[0].runs[0].properties.lang = Some("ko-KR".to_owned());
    holds(&series(&b, 0));
}

#[test]
fn a_latin_paragraph_lays_out_as_drawn_whole() {
    let text = long(LATIN, 500);
    let work = holds(&series(
        &body_of(&[&text], &ParagraphProperties::default()),
        0,
    ));
    assert!(work.wrap.converged > 0, "the breaks met: {work:?}");
}

#[test]
fn a_mixed_paragraph_between_two_others_lays_out_as_drawn_whole() {
    let text = long(MIXED, 500);
    let short = long(LATIN, 120);
    holds(&series(
        &body_of(&[&short, &text, &short], &ParagraphProperties::default()),
        1,
    ));
}

#[test]
fn a_paragraph_of_several_runs_lays_out_as_drawn_whole() {
    let text = long(MIXED, 300);
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run(&text, 18.0), run(&text, 24.0), run(&text, 14.0)],
    )]);
    b.paragraphs[0].runs[1].properties.bold = Some(true);
    holds(&series(&b, 0));
}

#[test]
fn a_paragraph_with_tabs_lays_out_as_drawn_whole() {
    let text = long("이름\t값 name\tvalue\t", 600);
    let properties = ParagraphProperties {
        tab_stops: vec![
            TabStop {
                position: Emu::new(914_400),
                alignment: TabStopAlignment::L,
            },
            TabStop {
                position: Emu::new(2_743_200),
                alignment: TabStopAlignment::R,
            },
        ],
        ..ParagraphProperties::default()
    };
    holds(&series(&body_of(&[&text], &properties), 0));
}

#[test]
fn bulleted_paragraphs_lay_out_as_drawn_whole() {
    let text = long(MIXED, 400);
    let properties = ParagraphProperties {
        bullet: Some(BulletType::Char {
            char: "•".to_owned(),
        }),
        margin_left: Some(Emu::new(342_900)),
        indent: Some(Emu::new(-342_900)),
        ..ParagraphProperties::default()
    };
    holds(&series(&body_of(&[&text, &text], &properties), 1));
}

#[test]
fn a_spread_paragraph_lays_out_as_drawn_whole() {
    for alignment in [
        ParagraphAlignment::Just,
        ParagraphAlignment::JustLow,
        ParagraphAlignment::Dist,
        ParagraphAlignment::ThaiDist,
    ] {
        for words in [LATIN, KOREAN, MIXED] {
            let text = long(words, 500);
            let properties = ParagraphProperties {
                alignment: Some(alignment),
                ..ParagraphProperties::default()
            };
            holds(&series(&body_of(&[&text], &properties), 0));
        }
    }
}

#[test]
fn a_body_shrunk_to_fit_and_held_at_its_foot_lays_out_as_drawn_whole() {
    let text = long(MIXED, 500);
    let mut b = body_of(&[&text, &text], &ParagraphProperties::default());
    b.body_properties.font_scale = 0.625;
    b.body_properties.ln_spc_reduction = 0.2;
    b.body_properties.anchor = VerticalAnchor::B;
    holds(&series(&b, 0));
}

#[test]
fn a_centred_body_lays_out_as_drawn_whole() {
    let text = long(KOREAN, 500);
    let mut b = body_of(&[&text], &ParagraphProperties::default());
    b.body_properties.anchor = VerticalAnchor::Ctr;
    b.body_properties.anchor_center = true;
    holds(&series(&b, 0));
}

#[test]
fn a_paragraph_breaking_inside_words_lays_out_as_drawn_whole() {
    let text = long(LATIN, 400);
    let properties = ParagraphProperties {
        latin_line_break: Some(true),
        ..ParagraphProperties::default()
    };
    holds(&series(&body_of(&[&text], &properties), 0));
}

#[test]
fn a_paragraph_with_forced_breaks_and_a_word_wider_than_its_column_lays_out_as_drawn_whole() {
    let wide = "x".repeat(140);
    let text = format!(
        "{}\n{wide} {}\n{}",
        long(LATIN, 300),
        long(KOREAN, 300),
        long(MIXED, 200)
    );
    holds(&series(
        &body_of(&[&text], &ParagraphProperties::default()),
        0,
    ));
}

/// What the paragraphs of [`a_paragraph_of_every_kind_of_break_lays_out_as_drawn_whole`] are
/// put together from and what is typed into them.
const PARTS: [&str; 24] = [
    "a",
    "of",
    "well-known",
    "re\u{ad}mark\u{ad}able",
    "\u{ad}b",
    "1-2",
    "3.5",
    "1,250.75",
    "x\u{2014}y",
    " ",
    " ",
    "  ",
    "\t",
    "\t",
    "\n",
    "\u{a0}",
    "\u{2009}",
    "한글",
    "가나다라마",
    "日本語。",
    "」",
    "(",
    "Donaudampfschifffahrtselektrizitätenhauptbetriebswerk",
    ",",
];

#[test]
fn a_paragraph_of_every_kind_of_break_lays_out_as_drawn_whole() {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut pick = |among: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).unwrap_or(0) % among
    };
    let stops = [
        &[][..],
        &[(60, TabStopAlignment::L), (170, TabStopAlignment::R)][..],
        &[(90, TabStopAlignment::Ctr), (190, TabStopAlignment::Dec)][..],
    ];
    let mut reused = 0;
    for (stops, lang) in stops
        .into_iter()
        .zip([Some("en-US"), Some("ko-KR"), Some("ja-JP")])
    {
        let properties = ParagraphProperties {
            tab_stops: stops
                .iter()
                .map(|(px, alignment)| TabStop {
                    position: Emu::new(px * 9525),
                    alignment: *alignment,
                })
                .collect(),
            ..ParagraphProperties::default()
        };
        let text: String = (0..50).map(|_| PARTS[pick(PARTS.len())]).collect();
        let mut b = body_of(&[&text], &properties);
        b.paragraphs[0].runs[0].properties.lang = lang.map(str::to_owned);
        // A column narrower than the longest word.
        b.body_properties.margin_right = Emu::new(420 * 9525);
        let mut edits = vec![b];
        for _ in 0..40 {
            let before = edits.last().expect("the series holds a body");
            let length = before.paragraphs[0].runs[0].text.chars().count();
            let (at, remove) = (pick(length + 1), pick(4));
            let after = edited(before, 0, at, remove, PARTS[pick(PARTS.len())]);
            edits.push(after);
        }
        reused += holds(&edits).wrap.lines_reused;
    }
    assert!(reused > 0, "no line was taken over");
}

/// The two marks of `日。」` stand at each place of a line in turn, and each is typed over with a
/// letter: whether the full stop hangs past a line's end is decided by the mark behind it, and a
/// line that ends before the three was decided by the first mark, which did not fit.
#[test]
fn a_mark_typed_over_behind_a_line_that_ended_before_it_lays_out_as_drawn_whole() {
    for before in 1..=60 {
        let text = format!("{}。」{}", "日".repeat(before), "日".repeat(70));
        let body = paragraph_in(&text, Some("ja-JP"));
        for mark in [before, before + 1] {
            edit_work(&body, (mark, 1, "日"));
        }
    }
}

#[test]
fn a_vertical_body_lays_out_as_drawn_whole() {
    let text = long(KOREAN, 400);
    let mut b = body_of(&[&text], &ParagraphProperties::default());
    b.body_properties.vert = TextVerticalType::EaVert;
    holds(&series(&b, 0));
}

/// The work of drawing, through a memo that drew `body` before, `body` with `remove`
/// characters at character `at` of its first paragraph replaced by `insert`; the drawing is
/// checked against a fresh one.
fn edit_work(body: &TextBody, (at, remove, insert): Edit<'_>) -> LayoutWork {
    let memo = LayoutMemo::default();
    kept(body, &memo);
    let before = memo.work();
    let edited = edited(body, 0, at, remove, insert);
    let (through, whole) = (kept(&edited, &memo), fresh(&edited));
    assert!(
        through == whole,
        "the edit: {}",
        difference(&through, &whole)
    );
    let after = memo.work();
    LayoutWork {
        asked: after.asked - before.asked,
        measured: after.measured - before.measured,
        wrap: WrapWork {
            wraps: after.wrap.wraps - before.wrap.wraps,
            tokens: after.wrap.tokens - before.wrap.tokens,
            lines_laid: after.wrap.lines_laid - before.wrap.lines_laid,
            lines_reused: after.wrap.lines_reused - before.wrap.lines_reused,
            resumed: after.wrap.resumed - before.wrap.resumed,
            converged: after.wrap.converged - before.wrap.converged,
        },
    }
}

/// An edit of a paragraph: where, how many characters it takes away, and what it writes.
type Edit<'a> = (usize, usize, &'a str);

/// A body of one paragraph of `text`, its run in `lang`.
fn paragraph_in(text: &str, lang: Option<&str>) -> TextBody {
    let mut b = body_of(&[text], &ParagraphProperties::default());
    b.paragraphs[0].runs[0].properties.lang = lang.map(str::to_owned);
    b
}

#[test]
fn one_edit_lays_out_and_measures_as_much_in_a_paragraph_of_2000_characters_as_in_one_of_200() {
    // A word typed into Latin and mixed prose, and a syllable of a composition replaced in
    // Korean set word by word and broken between syllables. In Korean whose syllables are
    // all one width, a line break an insertion moves keeps every break after it moved, and
    // the lines are laid out to the paragraph's end.
    let edits: [(&str, Option<&str>, Edit<'_>); 4] = [
        (LATIN, None, (100, 0, "word ")),
        (MIXED, None, (100, 0, "가a ")),
        (KOREAN, Some("ko-KR"), (100, 1, "흙")),
        (KOREAN, None, (100, 1, "흙")),
    ];
    for (words, lang, (at, remove, insert)) in edits {
        let text = prose(words, 2000);
        // A syllable replaced is one inside a word, not the space after it.
        let at = if remove > 0 {
            (at..)
                .find(|&i| text.chars().nth(i).is_some_and(|c| c != ' '))
                .unwrap_or(at)
        } else {
            at
        };
        let edit = (at, remove, insert);
        let short = edit_work(&paragraph_in(&prose(words, 200), lang), edit);
        let longer = edit_work(&paragraph_in(&text, lang), edit);
        assert!(
            longer.wrap.converged > 0,
            "{edit:?}: the breaks met: {longer:?}"
        );
        assert_eq!(
            (short.wrap.lines_laid, short.measured),
            (longer.wrap.lines_laid, longer.measured),
            "{edit:?}: lines laid and runs measured, 200 against 2000 characters: {short:?} {longer:?}"
        );
        assert!(
            longer.wrap.lines_reused > short.wrap.lines_reused,
            "{edit:?}: the longer paragraph took more lines over: {short:?} {longer:?}"
        );
    }
}

#[test]
fn a_memo_holds_one_entry_per_paragraph_and_column_however_many_edits_it_draws() {
    let memo = LayoutMemo::default();
    let mut b = body_of(
        &[&prose(MIXED, 600), &prose(LATIN, 300)],
        &ParagraphProperties::default(),
    );
    kept(&b, &memo);
    let (entries, bytes) = (memo.wraps().len(), memo.wraps().line_bytes());
    for edit in 0..200 {
        let at = (edit * 37) % 500;
        b = if edit % 2 == 0 {
            edited(&b, 0, at, 0, "가a")
        } else {
            edited(&b, 0, at, 2, "")
        };
        kept(&b, &memo);
        assert_eq!(memo.wraps().len(), entries, "entries after edit {edit}");
        assert!(
            memo.wraps().line_bytes() <= bytes * 2,
            "the lines held after edit {edit}: {} bytes against {bytes}",
            memo.wraps().line_bytes()
        );
    }
    let bound = 3 * RUN_CACHE_BYTES + GLYPH_CACHE_BYTES + WRAP_BYTES + PIECE_BYTES;
    assert!(memo.bytes() <= bound, "{} bytes held", memo.bytes());
    memo.clear();
    assert_eq!(memo.bytes(), 0, "cleared, the memo holds nothing");
}
