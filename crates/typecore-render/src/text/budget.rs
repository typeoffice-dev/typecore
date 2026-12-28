//! How many words one page draws.
//!
//! A letter is a byte of the file and thousands of the drawing, so the words of a page are
//! counted before they are laid out and taken from the ones the page has. A page full of the
//! smallest letters that can be read holds some fifty thousand of them.

use typecore_font::text_model::TextBody;
use typecore_text::paragraph_room::{AutoNumCounters, paragraph_has_text};

use crate::page_work::PageWork;

/// The characters the bodies of one page draw together, a paragraph, a run and an equation
/// counted as the characters that take as long.
pub(crate) const PAGE_CHARACTERS: u64 = 1 << 17;

const PARAGRAPH: u64 = 8;
const RUN: u64 = 4;
/// The bytes of an equation's markup that take as long as a character.
const MARKUP_BYTES: usize = 8;
/// What a character counts as where each is drawn apart, in a group or an outline of its own.
const APART: u64 = 4;

pub(crate) const TEXT_PAST_PAGE: &str =
    "text past the most characters of a page, the words before them drawn";

/// What the runs `texts` of a label take of [`PAGE_CHARACTERS`].
pub(crate) fn of_runs<'t>(texts: impl Iterator<Item = &'t str>) -> u64 {
    texts.map(|text| RUN + text.chars().count() as u64).sum()
}

/// Cuts `body` where the characters `work` has left end, and says whether it did. `apart` is
/// whether each character is drawn apart. A paragraph's bullet is counted with it: one stated in
/// a list style is drawn again for every paragraph that inherits it.
pub(super) fn cut(body: &mut TextBody, apart: bool, work: &mut PageWork) -> bool {
    let each = if apart { APART } else { 1 };
    let mut numbers = AutoNumCounters::new();
    for at in 0..body.paragraphs.len() {
        let paragraph = &mut body.paragraphs[at];
        let bullet = numbers.next_bullet(&paragraph.properties, paragraph_has_text(paragraph));
        let bullet = bullet.map_or(0, |b| b.chars().count() as u64);
        let runs = &mut paragraph.runs;
        if !work.take(PARAGRAPH + bullet) {
            // The body keeps a paragraph, which its caret stands in.
            if at == 0 {
                runs.clear();
            }
            body.paragraphs.truncate(at.max(1));
            return true;
        }
        for i in 0..runs.len() {
            let run = &mut runs[i];
            let markup = run.properties.math.as_ref().map_or(0, String::len) / MARKUP_BYTES;
            let own = RUN + markup as u64;
            let characters = run.text.chars().count() as u64;
            let left = work.left();
            if work.take(own.saturating_add(characters.saturating_mul(each))) {
                continue;
            }
            let room = left.saturating_sub(own) / each;
            let end = run
                .text
                .char_indices()
                .nth(room as usize)
                .map(|(end, _)| end);
            match end {
                Some(end) if room > 0 && markup == 0 => {
                    run.text.truncate(end);
                    runs.truncate(i + 1);
                }
                _ => runs.truncate(i),
            }
            body.paragraphs.truncate(at + 1);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use typecore_font::text_model::{
        AutoNumScheme, BodyProperties, BulletType, Paragraph, ParagraphProperties, RunProperties,
        TextBody, TextRun,
    };

    use super::{PARAGRAPH, RUN, cut};
    use crate::page_work::PageWork;

    fn body(paragraphs: &[&[&str]]) -> TextBody {
        TextBody {
            paragraphs: paragraphs
                .iter()
                .map(|runs| Paragraph {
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
                })
                .collect(),
            body_properties: BodyProperties::default(),
        }
    }

    fn words(body: &TextBody) -> Vec<Vec<&str>> {
        body.paragraphs
            .iter()
            .map(|p| p.runs.iter().map(|r| r.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn the_bodies_of_a_page_share_its_characters() {
        let mut work = PageWork::new(3 * PARAGRAPH + 4 * RUN + 13);
        let mut first = body(&[&["one", "two"], &["three"]]);
        assert!(!cut(&mut first, false, &mut work));
        assert_eq!(words(&first), [vec!["one", "two"], vec!["three"]]);
        // Two characters of the second body are left, whatever bytes they take.
        let mut second = body(&[&["가나다", "four"], &["five"]]);
        assert!(cut(&mut second, false, &mut work));
        assert_eq!(words(&second), [vec!["가나"]]);
        let mut third = body(&[&["six"]]);
        assert!(cut(&mut third, false, &mut work));
        assert_eq!(words(&third), [Vec::<&str>::new()], "a paragraph is kept");
    }

    #[test]
    fn characters_drawn_apart_count_for_more() {
        let left = PARAGRAPH + RUN + 8;
        let cut_at = |apart: bool| {
            let mut body = body(&[&["abcdefghijkl"]]);
            assert!(cut(&mut body, apart, &mut PageWork::new(left)));
            body.paragraphs[0].runs[0].text.len()
        };
        assert_eq!((cut_at(false), cut_at(true)), (8, 2));
    }

    /// The bullet of a list level is drawn again for every paragraph that takes it.
    #[test]
    fn a_bullet_counts_with_each_paragraph_it_stands_before() {
        let kept = |bullet: BulletType, words: &str| {
            let mut body = body(&[&[words][..]; 100]);
            for p in &mut body.paragraphs {
                p.properties.bullet = Some(bullet.clone());
            }
            assert!(cut(&mut body, false, &mut PageWork::new(1_000)));
            body.paragraphs.len()
        };
        let mark = |char: String| BulletType::Char { char };
        let each = PARAGRAPH + RUN + 1;
        assert_eq!(kept(mark("-".into()), "a") as u64, 1_000 / (each + 1));
        assert_eq!(kept(mark("-".repeat(400)), "a"), 2);
        // A Roman numeral has a letter for every thousand of its number.
        let roman = BulletType::AutoNum {
            scheme: AutoNumScheme::RomanUcPeriod,
            start_at: 32_000,
        };
        assert_eq!(kept(roman.clone(), "a") as u64, 1_000 / (each + 36));
        // A paragraph without words draws no bullet.
        assert_eq!(kept(roman, "") as u64, 1_000 / (PARAGRAPH + RUN));
    }

    #[test]
    fn an_equation_past_what_is_left_is_not_drawn_in_part() {
        let mut body = body(&[&["x", "x^2", "y"]]);
        body.paragraphs[0].runs[1].properties.math = Some("<mi>x</mi>".repeat(100));
        assert!(cut(&mut body, false, &mut PageWork::new(100)));
        assert_eq!(words(&body), [["x"]]);
    }
}
