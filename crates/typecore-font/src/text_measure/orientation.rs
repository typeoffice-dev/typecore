//! Which characters a body standing its East Asian characters upright
//! (`eaVert`, `mongolianVert`) stands upright, and which it turns with the
//! line.

use super::script::{Script, TextPart, classify_script, split_run_by_script};

/// The characters PowerPoint 16.114 for Mac turns with the line in an
/// upright body although it draws them in the East Asian slot: `¨ ° ± ´ × ÷
/// ™`, the arrows `↔` to `↙`, the pointing hands `☜` to `☟`, `➡`, the two-
/// and three-em dashes, the halfwidth katakana and Hangul with their
/// halfwidth marks, and the halfwidth forms `￨` to `￮`.
const TURNED_EAST_ASIAN: &[(u32, u32)] = &[
    (0x00A8, 0x00A8),
    (0x00B0, 0x00B1),
    (0x00B4, 0x00B4),
    (0x00D7, 0x00D7),
    (0x00F7, 0x00F7),
    (0x2122, 0x2122),
    (0x2194, 0x2199),
    (0x261C, 0x261F),
    (0x27A1, 0x27A1),
    (0x2E3A, 0x2E3B),
    (0xFF61, 0xFFDC),
    (0xFFE8, 0xFFEE),
];

/// The quotation marks PowerPoint 16.114 for Mac stands upright in an
/// upright body whichever slot draws them: `‘ ’ “ ”`, from the Latin face
/// under `en-US` as from the East Asian face under an East Asian language.
/// `‚` and `„` turn with the line.
const UPRIGHT_QUOTES: [char; 4] = ['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'];

/// Whether an upright body stands `ch` upright rather than turning it with
/// the line: the characters [`classify_script`] gives the East Asian slot
/// but the halfwidth ones and the symbols of [`TURNED_EAST_ASIAN`], and the
/// quotation marks `‘ ’ “ ”`. The run's language changes nothing.
///
/// Read from the direction of each character's line in PowerPoint's PDF of
/// every mark Arial Unicode MS and Noto Sans CJK JP both carry, each between
/// ideographs in an `eaVert` column, under `en-US`, `ko-KR`, `ja-JP`,
/// `zh-CN` and `zh-TW`, which stood every mark alike, and of every mark
/// Times New Roman and Noto Sans CJK JP both carry under `ja-JP`
/// (`testing/powerpoint-probes/vertical-text`, `sweep`).
#[must_use]
pub fn stands_upright(ch: char) -> bool {
    if UPRIGHT_QUOTES.contains(&ch) {
        return true;
    }
    let code_point = u32::from(ch);
    if TURNED_EAST_ASIAN
        .iter()
        .any(|&(start, end)| (start..=end).contains(&code_point))
    {
        return false;
    }
    classify_script(code_point).is_ea()
}

/// A part of an upright run: characters of one script that all stand
/// upright or all turn with the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrientedPart {
    /// The part's characters and the script of the part of
    /// [`split_run_by_script`] they come from.
    pub part: TextPart,
    /// Whether the characters stand upright ([`stands_upright`]).
    pub upright: bool,
}

/// `text`, a run of `lang` in an upright body, split into the parts of
/// [`split_run_by_script`] and each part into its upright and its turned
/// characters, in text order.
#[must_use]
pub fn split_by_orientation(text: &str, lang: Option<&str>) -> Vec<OrientedPart> {
    let mut out = Vec::new();
    for part in split_run_by_script(text, lang) {
        let mut current = String::new();
        let mut held: Option<bool> = None;
        for ch in part.text.chars() {
            let upright = stands_upright(ch);
            if let Some(previous) = held.filter(|&previous| previous != upright) {
                out.push(oriented(
                    std::mem::take(&mut current),
                    part.script,
                    previous,
                ));
            }
            held = Some(upright);
            current.push(ch);
        }
        if let Some(upright) = held {
            out.push(oriented(current, part.script, upright));
        }
    }
    out
}

fn oriented(text: String, script: Script, upright: bool) -> OrientedPart {
    OrientedPart {
        part: TextPart { text, script },
        upright,
    }
}
