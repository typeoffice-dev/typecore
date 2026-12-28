//! A paragraph's bullet as the font crate draws it: a character, a number, or a
//! picture read through the part that states it.

use typecore_font::text_model::{AutoNumScheme, BulletType};
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::resolve::Applied;
use typecore_model::schema::a;

use super::{TextError, TextSources};

/// The greatest number a list starts at (`ST_TextBulletStartAtNum`). A Roman numeral has a letter
/// for every thousand of its number.
const MOST_START: u32 = 32_767;

/// The most characters of a bullet that are read: one stated in a list style is laid out again
/// for every paragraph that inherits it. PowerPoint 16.114 draws a bullet of forty characters
/// whole (measured), and the text after it.
const MOST_CHARACTERS: usize = 256;

/// The bullet PowerPoint 16.114 draws where the file states one of no character (measured).
const NO_CHARACTER: &str = "\u{2981}";

pub(super) fn bullet<'a>(
    sources: &dyn TextSources<'a>,
    b: &Applied<'a, &'a a::TextParagraphPropertiesChoice4Choice>,
) -> Result<BulletType, TextError> {
    Ok(match b.value {
        a::TextParagraphPropertiesChoice4Choice::BuNone(_) => BulletType::None,
        a::TextParagraphPropertiesChoice4Choice::BuChar(c) => BulletType::Char {
            char: characters(c.char.as_deref()),
        },
        a::TextParagraphPropertiesChoice4Choice::BuAutoNum(n) => BulletType::AutoNum {
            scheme: n
                .type_
                .as_ref()
                .map_or(AutoNumScheme::ArabicPeriod, auto_num),
            start_at: n
                .start_at
                .and_then(|s| u32::try_from(s).ok())
                .map_or(1, |s| s.min(MOST_START)),
        },
        a::TextParagraphPropertiesChoice4Choice::BuBlip(blip) => {
            let id = blip
                .blip
                .as_deref()
                .and_then(|b| b.r_embed.as_deref())
                .unwrap_or_default();
            let path = asset_path(sources.rels(b.source), id)?;
            // Read again from the document's source where its bytes were released: a document
            // opened from a folder or a package holds its files released until something loads them.
            let bytes = sources.file(path).ok_or_else(|| TextError::MissingAsset {
                path: path.to_owned(),
            })?;
            BulletType::Picture {
                bytes,
                mime: image_mime(path).to_owned(),
            }
        }
    })
}

/// The characters a bullet stated as `char` draws.
fn characters(char: Option<&str>) -> String {
    match char {
        None => "\u{2022}".to_owned(),
        Some("") => NO_CHARACTER.to_owned(),
        Some(text) => text.chars().take(MOST_CHARACTERS).collect(),
    }
}

fn asset_path<'a>(rels: &'a [Relationship], id: &str) -> Result<&'a str, TextError> {
    match rels.iter().find(|r| r.id == id).map(|r| &r.target) {
        Some(RelTarget::Asset(path)) => Ok(path),
        _ => Err(TextError::MissingRelationship { id: id.to_owned() }),
    }
}

fn image_mime(path: &str) -> &'static str {
    let ext = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "svg" => "image/svg+xml",
        "emf" => "image/x-emf",
        "wmf" => "image/x-wmf",
        _ => "application/octet-stream",
    }
}

/// The scheme a `a:buAutoNum @type` numbers by; a token the schema does not list numbers
/// as `1.`.
fn auto_num(s: &a::TextAutonumberScheme) -> AutoNumScheme {
    use a::TextAutonumberScheme as S;
    match s {
        S::ArabicPeriod | S::Unknown(_) => AutoNumScheme::ArabicPeriod,
        S::ArabicParenR => AutoNumScheme::ArabicParenR,
        S::RomanUcPeriod => AutoNumScheme::RomanUcPeriod,
        S::RomanLcPeriod => AutoNumScheme::RomanLcPeriod,
        S::AlphaUcPeriod => AutoNumScheme::AlphaUcPeriod,
        S::AlphaLcPeriod => AutoNumScheme::AlphaLcPeriod,
        S::AlphaLcParenR => AutoNumScheme::AlphaLcParenR,
        S::AlphaUcParenR => AutoNumScheme::AlphaUcParenR,
        S::ArabicPlain => AutoNumScheme::ArabicPlain,
        S::ArabicParenBoth => AutoNumScheme::ArabicParenBoth,
        S::AlphaLcParenBoth => AutoNumScheme::AlphaLcParenBoth,
        S::AlphaUcParenBoth => AutoNumScheme::AlphaUcParenBoth,
        S::RomanLcParenR => AutoNumScheme::RomanLcParenR,
        S::RomanUcParenR => AutoNumScheme::RomanUcParenR,
        S::RomanLcParenBoth => AutoNumScheme::RomanLcParenBoth,
        S::RomanUcParenBoth => AutoNumScheme::RomanUcParenBoth,
        S::CircleNumDbPlain => AutoNumScheme::CircleNumDbPlain,
        S::CircleNumWdBlackPlain => AutoNumScheme::CircleNumWdBlackPlain,
        S::CircleNumWdWhitePlain => AutoNumScheme::CircleNumWdWhitePlain,
        S::ArabicDbPeriod => AutoNumScheme::ArabicDbPeriod,
        S::ArabicDbPlain => AutoNumScheme::ArabicDbPlain,
        S::Ea1ChsPeriod => AutoNumScheme::Ea1ChsPeriod,
        S::Ea1ChsPlain => AutoNumScheme::Ea1ChsPlain,
        S::Ea1ChtPeriod => AutoNumScheme::Ea1ChtPeriod,
        S::Ea1ChtPlain => AutoNumScheme::Ea1ChtPlain,
        S::Ea1JpnChsDbPeriod => AutoNumScheme::Ea1JpnChsDbPeriod,
        S::Ea1JpnKorPlain => AutoNumScheme::Ea1JpnKorPlain,
        S::Ea1JpnKorPeriod => AutoNumScheme::Ea1JpnKorPeriod,
        S::Arabic1Minus => AutoNumScheme::Arabic1Minus,
        S::Arabic2Minus => AutoNumScheme::Arabic2Minus,
        S::Hebrew2Minus => AutoNumScheme::Hebrew2Minus,
        S::ThaiAlphaPeriod => AutoNumScheme::ThaiAlphaPeriod,
        S::ThaiAlphaParenR => AutoNumScheme::ThaiAlphaParenR,
        S::ThaiAlphaParenBoth => AutoNumScheme::ThaiAlphaParenBoth,
        S::ThaiNumPeriod => AutoNumScheme::ThaiNumPeriod,
        S::ThaiNumParenR => AutoNumScheme::ThaiNumParenR,
        S::ThaiNumParenBoth => AutoNumScheme::ThaiNumParenBoth,
        S::HindiAlphaPeriod => AutoNumScheme::HindiAlphaPeriod,
        S::HindiNumPeriod => AutoNumScheme::HindiNumPeriod,
        S::HindiNumParenR => AutoNumScheme::HindiNumParenR,
        S::HindiAlpha1Period => AutoNumScheme::HindiAlpha1Period,
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_CHARACTERS, characters};

    #[test]
    fn a_bullet_draws_every_character_it_states_up_to_the_most() {
        assert_eq!(characters(Some("가나")), "가나");
        assert_eq!(characters(Some(&"Ab".repeat(20))), "Ab".repeat(20));
        let long = "가".repeat(1 << 20);
        assert_eq!(characters(Some(&long)), "가".repeat(MOST_CHARACTERS));
        assert_eq!(characters(Some("")), "\u{2981}");
        assert_eq!(characters(None), "\u{2022}");
    }
}
