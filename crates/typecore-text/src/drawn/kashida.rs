//! Where an Arabic word is drawn out: the one joint of it that takes the kashidas (U+0640) of a
//! line aligned `justLow` or `thaiDist`.
//!
//! Read from PowerPoint 16.114 for Mac: 230 words set nine to a paragraph under `l` and under
//! `justLow`, one word a line, whose widened joint tells the joint chosen
//! (`testing/powerpoint-probes/justified-text`, `justified-words`). The joints fall into classes
//! by the letters on their two sides, and a word is drawn out at the last joint of its best class.

use typecore_font::text_measure::{Script, classify_script};
use unicode_normalization::char::is_combining_mark;

/// How good a joint is to draw a word out at, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Joint {
    /// After a kashida the text holds.
    AfterKashida,
    /// After a seen or a sad joined to the letter after it.
    AfterSeen,
    /// Before a teh marbuta, a heh, a dal or a thal nothing is joined to.
    BeforeFinalHeh,
    /// Before a beh, a teh or a theh nothing is joined to.
    BeforeFinalBeh,
    /// Before an alef, a tah, a zah, a lam, a kaf or a gaf nothing is joined to.
    BeforeFinalAlef,
    /// Before a waw, an ain, a ghain, a feh or a qaf nothing is joined to.
    BeforeFinalWaw,
    /// Before a reh, a zain, a jeh or a yeh nothing is joined to.
    BeforeFinalReh,
    /// Before a beh, a teh, a theh, a noon, a peh or a yeh that is joined on.
    BeforeMedialTooth,
    /// Any other.
    Other,
}

/// How a character joins the characters beside it, as `Joining_Type` of the Unicode Character
/// Database sorts the letters of the Arabic blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joining {
    /// Joined on both sides, the kashida among them.
    Dual,
    /// Joined to the letter before it alone.
    Right,
    /// Joined to neither.
    None,
}

/// The letters of the Arabic blocks that are joined to the letter before them alone
/// (`Joining_Type=R`, Unicode 17.0 `ArabicShaping.txt`).
const RIGHT_JOINING: &[(char, char)] = &[
    ('\u{0622}', '\u{0625}'),
    ('\u{0627}', '\u{0627}'),
    ('\u{0629}', '\u{0629}'),
    ('\u{062F}', '\u{0632}'),
    ('\u{0648}', '\u{0648}'),
    ('\u{0671}', '\u{0673}'),
    ('\u{0675}', '\u{0677}'),
    ('\u{0688}', '\u{0699}'),
    ('\u{06C0}', '\u{06C0}'),
    ('\u{06C3}', '\u{06CB}'),
    ('\u{06CD}', '\u{06CD}'),
    ('\u{06CF}', '\u{06CF}'),
    ('\u{06D2}', '\u{06D3}'),
    ('\u{06D5}', '\u{06D5}'),
    ('\u{06EE}', '\u{06EF}'),
    ('\u{0759}', '\u{075B}'),
    ('\u{076B}', '\u{076C}'),
    ('\u{0771}', '\u{0771}'),
    ('\u{0773}', '\u{0774}'),
    ('\u{0778}', '\u{0779}'),
    ('\u{08AA}', '\u{08AC}'),
    ('\u{08AE}', '\u{08AE}'),
    ('\u{08B1}', '\u{08B2}'),
    ('\u{08B9}', '\u{08B9}'),
];

/// The kashida.
pub(super) const KASHIDA: char = '\u{0640}';

/// How `ch` joins its neighbours.
fn joining(ch: char) -> Joining {
    let arabic = matches!(
        ch,
        '\u{0620}'..='\u{064A}'
            | '\u{066E}'..='\u{06D5}'
            | '\u{06EE}'..='\u{06EF}'
            | '\u{06FA}'..='\u{06FF}'
            | '\u{0750}'..='\u{077F}'
            | '\u{08A0}'..='\u{08C9}'
    );
    if !arabic || !(ch.is_alphabetic() || ch == KASHIDA) {
        return Joining::None;
    }
    if matches!(ch, '\u{0621}' | '\u{0674}' | '\u{08AD}') {
        return Joining::None;
    }
    if RIGHT_JOINING
        .iter()
        .any(|&(first, last)| (first..=last).contains(&ch))
    {
        return Joining::Right;
    }
    Joining::Dual
}

/// Whether a line's room is drawn in kashidas among letters such as `ch`: Arabic and Hebrew.
pub(super) fn is_drawn_out(ch: char) -> bool {
    matches!(
        classify_script(u32::from(ch)),
        Script::Arabic | Script::Hebrew
    )
}

/// The alefs a lam draws one shape with.
fn is_lams_alef(ch: char) -> bool {
    matches!(ch, 'ا' | 'أ' | 'إ' | 'آ')
}

/// The joint of `a` and `b`, two letters in a row, `after` being the one after `b`; `None` where
/// they are not joined, or are joined in one shape.
fn joint(a: char, b: char, after: Option<char>) -> Option<Joint> {
    if joining(a) != Joining::Dual || joining(b) == Joining::None {
        return None;
    }
    if a == KASHIDA {
        return Some(Joint::AfterKashida);
    }
    if a == 'ل' && is_lams_alef(b) {
        return None;
    }
    if matches!(a, 'س' | 'ش' | 'ص' | 'ض') {
        return Some(Joint::AfterSeen);
    }
    if b == 'ل' && after.is_some_and(is_lams_alef) {
        return Some(Joint::Other);
    }
    let joined_on =
        joining(b) == Joining::Dual && after.is_some_and(|ch| joining(ch) != Joining::None);
    Some(match b {
        'ب' | 'ت' | 'ث' | 'پ' | 'ن' | 'ي' | 'ی' | 'ئ' | 'ى' | 'ٹ' if joined_on => {
            Joint::BeforeMedialTooth
        }
        _ if joined_on => Joint::Other,
        'ة' | 'ه' | 'د' | 'ذ' | 'ہ' | 'ە' => Joint::BeforeFinalHeh,
        'ب' | 'ت' | 'ث' | 'پ' => Joint::BeforeFinalBeh,
        'ا' | 'أ' | 'إ' | 'آ' | 'ط' | 'ظ' | 'ل' | 'ك' | 'ک' | 'گ' => {
            Joint::BeforeFinalAlef
        }
        'و' | 'ؤ' | 'ع' | 'غ' | 'ف' | 'ق' => Joint::BeforeFinalWaw,
        'ر' | 'ز' | 'ژ' | 'ي' | 'ى' | 'ی' => Joint::BeforeFinalReh,
        _ => Joint::Other,
    })
}

/// For each character of `text`, the joint before it: `None` for one not joined to the letter
/// before it, and for a combining mark, which stands on its letter.
pub(super) fn joints(text: &[char]) -> Vec<Option<Joint>> {
    let mut out = vec![None; text.len()];
    let letters: Vec<usize> = (0..text.len())
        .filter(|&i| !is_combining_mark(text[i]))
        .collect();
    for (n, pair) in letters.windows(2).enumerate() {
        let after = letters.get(n + 2).map(|&i| text[i]);
        out[pair[1]] = joint(text[pair[0]], text[pair[1]], after);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `word` is drawn out: how many letters stand before the last joint of its best class.
    fn drawn_out(word: &str) -> Option<usize> {
        let text: Vec<char> = word.chars().collect();
        joints(&text)
            .into_iter()
            .enumerate()
            .filter_map(|(i, joint)| joint.map(|j| (j, i)))
            .reduce(|best, next| if next.0 <= best.0 { next } else { best })
            .map(|(_, i)| i)
    }

    /// The words of `justified-words`, each with how many of its letters stood before the joint
    /// PowerPoint 16.114 widened.
    #[test]
    fn a_word_is_drawn_out_where_powerpoint_draws_it_out() {
        for (word, before) in [
            ("منهم", 1),
            ("بينهم", 2),
            ("علم", 2),
            ("نحن", 2),
            ("فتح", 1),
            ("يتكلم", 1),
            ("مجتمعين", 5),
            ("يعلمهم", 5),
            ("تعليمهم", 3),
            ("معلمين", 4),
            ("ملتهب", 4),
            ("يكتبن", 3),
            ("مكتب", 3),
            ("حين", 1),
            ("لبن", 1),
            ("تنتج", 2),
            ("كبير", 3),
            ("بني", 2),
            ("يمشي", 3),
            ("يدعو", 1),
            ("طريق", 3),
            ("كتاب", 2),
            ("كتابه", 4),
            ("مدينة", 4),
            ("شبك", 1),
            ("سلام", 1),
            ("شمس", 1),
            ("قصص", 2),
            ("مستشفى", 4),
            ("الطلاب", 3),
            ("العربية", 6),
            ("رئيس", 2),
            ("خوبی", 1),
            ("يتقدم", 3),
            ("يستعملونها", 2),
            ("المهندسين", 7),
            ("تكلمتم", 4),
            ("يفهم", 3),
            ("معظم", 3),
            ("بهيج", 2),
            ("عامر", 1),
            ("حاكم", 1),
            ("كتابي", 2),
            ("جانب", 3),
            ("قانون", 1),
            ("مانع", 1),
            ("عالمين", 1),
            ("خلافي", 4),
            ("كلامي", 4),
            ("اختلافهم", 2),
            ("مقالي", 2),
            ("تأمر", 1),
            ("مداخل", 1),
            ("عندما", 2),
            ("يدخل", 1),
            ("مذكر", 1),
            ("حديثي", 1),
            ("تركتم", 1),
            ("عرفت", 3),
            ("عربي", 3),
            ("قريب", 3),
            ("مرحبين", 1),
            ("يرحم", 1),
            ("كرهتم", 1),
            ("عزمهم", 1),
            ("يترفع", 4),
            ("خبيرهم", 3),
            ("تبريك", 4),
            ("يومين", 1),
            ("قومي", 1),
            ("توفيت", 4),
            ("نوعهم", 1),
            ("كوني", 1),
            ("منور", 2),
            ("مبنی", 3),
            ("کمک", 2),
            ("نیک", 2),
            ("جنگ", 2),
            ("مثلث", 3),
            ("بليغ", 3),
            ("مؤلف", 3),
            ("مئتين", 3),
            ("خذلت", 1),
            ("عدلت", 1),
            ("مدبب", 1),
            ("تهذبت", 2),
        ] {
            assert_eq!(drawn_out(word), Some(before), "{word}");
        }
    }

    /// Letters that are not joined, and a lam with its alef, which draw one shape, are drawn out
    /// nowhere.
    #[test]
    fn a_word_with_no_joint_is_drawn_out_nowhere() {
        for word in ["أن", "دار", "لا", "و", "one", ""] {
            assert_eq!(drawn_out(word), None, "{word}");
        }
    }

    /// A mark on a letter changes nothing of its joints.
    #[test]
    fn marks_stand_on_their_letters() {
        let marked: Vec<char> = "كِتَابٌ".chars().collect();
        let joints = joints(&marked);
        assert_eq!(
            joints
                .iter()
                .enumerate()
                .filter_map(|(i, j)| j.map(|j| (marked[i], j)))
                .collect::<Vec<_>>(),
            [
                ('ت', Joint::BeforeMedialTooth),
                ('ا', Joint::BeforeFinalAlef)
            ]
        );
    }

    /// The kashida a writer typed is where the word goes on being drawn out.
    #[test]
    fn a_typed_kashida_comes_first() {
        assert_eq!(drawn_out("سـلم"), Some(2));
    }
}
