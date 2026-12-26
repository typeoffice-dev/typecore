//! The faces PowerPoint keeps for signs and math symbols, whatever faces a run names.

use crate::cjk_fallback::GlyphLinkStyle;

/// The face PowerPoint draws a math symbol in when the run's face lacks it.
pub const MATH_FACE: &str = "Cambria Math";

/// Whether `ch`, which the run's own face lacks, is looked for in [`MATH_FACE`]
/// before the run's other faces: a letterlike symbol, an arrow, a mathematical
/// operator, a technical sign, `△`, `▭` or a filled circled digit whatever the run's
/// language, and an enclosed alphanumeric in a run whose language is not East Asian,
/// which takes its East Asian face first. The arrows `↔` to `↙`, which are drawn in the
/// East Asian slot, are not among them.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/ppt-findings`,
/// `glyph-*`): in Arial and Times New Roman runs `①`, `⑳`, `∀` and `℃` were drawn in
/// Cambria Math in English, and `∀` and `℃` in Korean too though Malgun Gothic, the run's
/// East Asian face, holds them; `①` in a Korean run was drawn in Malgun Gothic, `⑳`,
/// which it lacks, in Cambria Math; `⑴` and `※`, which Cambria Math lacks, came from
/// the glyph links. The auto-number `circleNumDbPlain` follows the rule in its first
/// run's face. PowerPoint 16.114 drew `⇐` to `⇕`, `⇦`, `↵`, `⌘`, `⏎`, `△`, `▭` and `❶` in
/// Cambria Math in runs of seven faces, and all of them but `△`, which Malgun Gothic
/// holds, in Korean too (`glyph-signs-*`).
#[must_use]
pub fn math_first(ch: char, east_asian_lang: bool) -> bool {
    match ch {
        '\u{2100}'..='\u{214F}'
        | '\u{2190}'..='\u{2193}'
        | '\u{219A}'..='\u{23FF}'
        | '\u{25AD}'
        | '\u{25B3}'
        | '\u{2776}'..='\u{277F}' => true,
        '\u{2460}'..='\u{24FF}' => !east_asian_lang,
        _ => false,
    }
}

/// The face `ch`, which the run's own face lacks, is looked for in before [`MATH_FACE`] and
/// the run's other faces: Times New Roman after a face with serifs and Arial after any other,
/// for the arrows, the box drawing, the block elements and the geometric shapes those two
/// hold, and `‣`; `None` for every other character.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/ppt-findings`,
/// `glyph-signs-*`): `■ ▬ ▲ ► ▼ ◄ ◘ ◙ ═ ║ ▀ █ ░ ▒ ▓` came from Arial in Calibri and Verdana runs
/// and from Times New Roman in Cambria and Georgia ones, whichever of them the first face
/// lacks; in a Korean Calibri run from Malgun Gothic where it holds them and from Arial where
/// it does not. The double arrows and `◐` to `◗`, which neither of the two holds, came from
/// other faces, though the faces standing in for them hold some.
#[must_use]
pub fn sign_face(ch: char, letterform: GlyphLinkStyle) -> Option<&'static str> {
    let held = matches!(
        ch,
        '\u{2023}' | '\u{2190}'..='\u{21CF}' | '\u{2500}'..='\u{25CF}' | '\u{25D8}'..='\u{25FF}'
    );
    held.then_some(match letterform {
        GlyphLinkStyle::Serif => "Times New Roman",
        GlyphLinkStyle::Sans => "Arial",
    })
}
