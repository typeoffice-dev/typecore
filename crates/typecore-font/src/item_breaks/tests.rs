use super::*;

/// A greedy layout of fixed-width characters: every character one
/// unit wide, breaks at spaces, a column `width` units wide, a forced
/// start wherever asked and after each [`LINE_BREAK`]. Trailing
/// spaces do not count against the column, as in the real wrap.
fn greedy(text: &[char], width: usize) -> impl FnMut(&[usize]) -> Laid + '_ {
    move |forced: &[usize]| {
        let starts = greedy_starts(text, width, forced);
        let mut widths = Vec::new();
        let mut from = 0;
        for s in starts.iter().copied().chain(std::iter::once(text.len())) {
            let line: String = text[from..s].iter().filter(|c| **c != LINE_BREAK).collect();
            #[allow(clippy::cast_precision_loss)]
            widths.push(line.trim_end().chars().count() as f64);
            from = s;
        }
        Laid { starts, widths }
    }
}

fn greedy_starts(text: &[char], width: usize, forced: &[usize]) -> Vec<usize> {
    {
        let mut starts = Vec::new();
        let mut line_start = 0;
        let mut last_space: Option<usize> = None;
        let mut i = 0;
        while i < text.len() {
            if i > line_start && (forced.contains(&i) || text[i - 1] == LINE_BREAK) {
                starts.push(i);
                line_start = i;
                last_space = None;
            }
            let ch = text[i];
            if ch == ' ' {
                last_space = Some(i);
            } else if ch != LINE_BREAK && i + 1 - line_start > width {
                let at = match last_space {
                    Some(s) if s + 1 > line_start => s + 1,
                    _ => i,
                };
                if at > line_start {
                    starts.push(at);
                    line_start = at;
                    last_space = None;
                    i = at;
                    continue;
                }
            }
            i += 1;
        }
        starts
    }
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn render(text: &[char], width: usize) -> Vec<String> {
    let starts = greedy_starts(text, width, &[]);
    let mut out = Vec::new();
    let mut from = 0;
    for s in starts.into_iter().chain(std::iter::once(text.len())) {
        let line: String = text[from..s].iter().filter(|c| **c != LINE_BREAK).collect();
        out.push(line.trim_end().to_owned());
        from = s;
    }
    out
}

/// One row of `tests/item_breaks_cases.txt`.
struct Case {
    width: usize,
    words: String,
    lines: Vec<String>,
    overwide: usize,
}

fn cases() -> Vec<Case> {
    include_str!("../../tests/item_breaks_cases.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let cols: Vec<&str> = l.split(" | ").collect();
            assert_eq!(cols.len(), 4, "a case has four columns: {l}");
            Case {
                width: cols[0].trim().parse().expect("a width"),
                words: cols[1].to_owned(),
                lines: cols[2].split(" / ").map(str::to_owned).collect(),
                overwide: cols[3].trim().parse().expect("a count"),
            }
        })
        .collect()
}

/// Every case of the table: the lines the rule's breaks give, and how
/// many starts it reports under R4. The table holds at least one case
/// of each rule, so a rule that stops acting turns a row red.
#[test]
fn every_case_of_the_table_is_set_as_written() {
    let cases = cases();
    assert!(
        cases.len() >= 10,
        "the table was read: {} cases",
        cases.len()
    );
    let mut wrong = Vec::new();
    for case in &cases {
        let words = chars(&case.words);
        let found = review(&words, &mut greedy(&strip(&words).0, case.width));
        let lines = render(&found.fixed, case.width);
        let want = if case.lines == ["="] {
            render(&words, case.width)
        } else {
            case.lines.clone()
        };
        if lines != want || found.plan.overwide.len() != case.overwide {
            wrong.push(format!(
                "{} at {}: {:?} with {} R4 starts, the table says {:?} with {}",
                case.words,
                case.width,
                lines,
                found.plan.overwide.len(),
                want,
                case.overwide
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The fixed words of the R1 case, as written into the deck: the space
/// after the dot gives way to the break, so the line ends on the dot.
#[test]
fn a_break_after_a_spaced_dot_takes_the_space() {
    let words = chars("가나다 · 결함 수정 · 라");
    let found = review(&words, &mut greedy(&strip(&words).0, 9));
    assert_eq!(found.fixed, chars("가나다 ·\u{b}결함 수정 · 라"));
}

#[test]
fn items_and_groups_are_read_from_the_words() {
    let t = chars("개발 파트(구현 · 결함 수정 · 강의)");
    let a = analyse(&t);
    let items: Vec<String> = a
        .items
        .iter()
        .map(|r| t[r.clone()].iter().collect())
        .collect();
    assert_eq!(items, vec!["구현", "결함 수정", "강의"]);
    assert_eq!(a.groups.len(), 1);
    // A tight dot makes no items.
    assert!(analyse(&chars("하드웨어·소프트웨어 구성")).items.is_empty());
}

/// A forced break the words no longer need is stale and goes; one
/// the rule still needs stays where it is.
#[test]
fn a_stale_forced_break_is_reported_and_taken_out() {
    let t = chars("가나다 ·\u{b}결함 수정 · 라");
    let stripped = strip(&t).0;
    assert_eq!(stripped, chars("가나다 · 결함 수정 · 라"));
    let wide = review(&t, &mut greedy(&stripped, 40));
    assert!(wide.changed());
    assert_eq!(wide.stale().len(), 1);
    assert_eq!(wide.fixed, stripped);
    let narrow = review(&t, &mut greedy(&stripped, 9));
    assert!(!narrow.changed(), "{narrow:?}");
    assert_eq!(narrow.fixed, t);
}

/// An R4 cut inside an item a separator opens is the module's own: in
/// a column wide enough for the item it is stale and gives its space
/// back, and at the width that needs it, it stays.
#[test]
fn an_r4_cut_is_taken_out_when_the_item_fits() {
    let t = chars("가 ·\u{b}가나다\u{b}라마바사 아 · 자");
    let stripped = strip(&t).0;
    assert_eq!(stripped, chars("가 · 가나다 라마바사 아 · 자"));
    let wide = review(&t, &mut greedy(&stripped, 40));
    assert_eq!(wide.stale().len(), 2, "{wide:?}");
    assert_eq!(wide.fixed, stripped);
    let narrow = review(&t, &mut greedy(&stripped, 8));
    assert!(!narrow.changed(), "{narrow:?}");
}

/// An author's own break (not after a separator, not before a
/// parenthesis, not inside an item a separator opens) is never taken
/// out.
#[test]
fn an_author_break_elsewhere_is_kept() {
    let t = chars("첫째 줄\u{b}둘째 · 셋째");
    let r = review(&t, &mut greedy(&strip(&t).0, 40));
    assert_eq!(r.stripped, t);
    assert!(!r.changed());
}
