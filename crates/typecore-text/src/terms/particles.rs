//! The particles a Korean or Japanese word carries after a term.
//!
//! A term in `"word"` mode matches the word it is the stem of: `매출` in `매출은`, `売上` in
//! `売上は`. What may follow the term is a sequence of these particles and nothing else, so
//! `매출액`, a different word, does not match. The tables are data; the test beside them pins
//! the lists.

/// Korean particles (조사) and the endings of the copula that follow a noun, longest forms
/// included; a remainder made of several of them (`에서는`, `으로서도`) is read as a sequence.
/// `고`, `며`, `면` and `서` are left out: each is also the end of a noun or a verb stem
/// (`매출고`), and the forms with `이` (`이고`, `이며`, `이면`, `이어서`) cover the particle.
pub const HANGUL_PARTICLES: &[&str] = &[
    "이",
    "가",
    "을",
    "를",
    "은",
    "는",
    "의",
    "에",
    "에서",
    "에게",
    "께",
    "한테",
    "로",
    "으로",
    "와",
    "과",
    "이나",
    "나",
    "도",
    "만",
    "까지",
    "부터",
    "조차",
    "마저",
    "뿐",
    "처럼",
    "같이",
    "보다",
    "이라",
    "라",
    "이란",
    "란",
    "이라는",
    "라는",
    "이라고",
    "라고",
    "이며",
    "이고",
    "으로서",
    "로서",
    "으로써",
    "로써",
    "이다",
    "입니다",
    "인",
    "이든",
    "든",
    "이라도",
    "라도",
    "이면",
    "이므로",
    "이지만",
    "이어서",
    "이라서",
    "에는",
    "에도",
    "에만",
];

/// Japanese particles (助詞) in hiragana, with the copula forms that follow a noun.
pub const JAPANESE_PARTICLES: &[&str] = &[
    "は",
    "が",
    "を",
    "に",
    "で",
    "の",
    "と",
    "も",
    "へ",
    "や",
    "か",
    "から",
    "まで",
    "より",
    "など",
    "って",
    "こそ",
    "さえ",
    "しか",
    "だけ",
    "ばかり",
    "ほど",
    "くらい",
    "ぐらい",
    "だ",
    "です",
    "では",
    "には",
    "とは",
    "への",
    "での",
    "にも",
    "でも",
    "とも",
    "なら",
    "ので",
    "のに",
];

/// Whether `rest` is made of one to four particles of `table`, in sequence.
pub fn is_particle_sequence(rest: &[char], table: &[&str]) -> bool {
    fn reads(rest: &[char], table: &[&str], depth: usize) -> bool {
        if rest.is_empty() {
            return true;
        }
        if depth == 0 {
            return false;
        }
        table.iter().any(|p| {
            let len = p.chars().count();
            rest.len() >= len
                && p.chars().zip(rest).all(|(a, b)| a == *b)
                && reads(&rest[len..], table, depth - 1)
        })
    }
    !rest.is_empty() && reads(rest, table, 4)
}
