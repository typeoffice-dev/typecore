//! Reading a `name` table record as text, whichever platform wrote it.
//!
//! `ttf_parser::name::Name::to_string` decodes Unicode records only
//! (the Unicode platform, and Windows with a Unicode encoding). Apple's
//! bundled collections name most of their faces through Macintosh
//! records alone, in Mac Roman, and carry Unicode records on a few:
//! `HelveticaNeue.ttc` names twelve of its fourteen faces that way. A
//! reader that stops at `to_string` sees the two Unicode-named faces,
//! both Thin, and hands the bare family name to one of them, so a run
//! asking for `Helvetica Neue` draws hairlines.
//!
//! [`name_record_text`] decodes the Unicode records as before and the
//! Macintosh Roman ones through a Mac OS Roman table. Other Macintosh
//! encodings (Japanese, Chinese, Korean, Arabic, ...) are multi-byte
//! and stay undecoded, as `to_string` leaves them: a face carrying only
//! those still names itself through its Unicode records.

use ttf_parser::PlatformId;
use ttf_parser::name::Name;

/// The Macintosh platform's Roman encoding id.
const MAC_ROMAN_ENCODING: u16 = 0;

/// Mac OS Roman, bytes `0x80..=0xFF`; the lower half is ASCII. The
/// post-Mac OS 8.5 table, where `0xDB` is the euro sign.
const MAC_ROMAN_UPPER: [char; 128] = [
    '\u{00C4}', '\u{00C5}', '\u{00C7}', '\u{00C9}', '\u{00D1}', '\u{00D6}', '\u{00DC}', '\u{00E1}',
    '\u{00E0}', '\u{00E2}', '\u{00E4}', '\u{00E3}', '\u{00E5}', '\u{00E7}', '\u{00E9}', '\u{00E8}',
    '\u{00EA}', '\u{00EB}', '\u{00ED}', '\u{00EC}', '\u{00EE}', '\u{00EF}', '\u{00F1}', '\u{00F3}',
    '\u{00F2}', '\u{00F4}', '\u{00F6}', '\u{00F5}', '\u{00FA}', '\u{00F9}', '\u{00FB}', '\u{00FC}',
    '\u{2020}', '\u{00B0}', '\u{00A2}', '\u{00A3}', '\u{00A7}', '\u{2022}', '\u{00B6}', '\u{00DF}',
    '\u{00AE}', '\u{00A9}', '\u{2122}', '\u{00B4}', '\u{00A8}', '\u{2260}', '\u{00C6}', '\u{00D8}',
    '\u{221E}', '\u{00B1}', '\u{2264}', '\u{2265}', '\u{00A5}', '\u{00B5}', '\u{2202}', '\u{2211}',
    '\u{220F}', '\u{03C0}', '\u{222B}', '\u{00AA}', '\u{00BA}', '\u{03A9}', '\u{00E6}', '\u{00F8}',
    '\u{00BF}', '\u{00A1}', '\u{00AC}', '\u{221A}', '\u{0192}', '\u{2248}', '\u{2206}', '\u{00AB}',
    '\u{00BB}', '\u{2026}', '\u{00A0}', '\u{00C0}', '\u{00C3}', '\u{00D5}', '\u{0152}', '\u{0153}',
    '\u{2013}', '\u{2014}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00F7}', '\u{25CA}',
    '\u{00FF}', '\u{0178}', '\u{2044}', '\u{20AC}', '\u{2039}', '\u{203A}', '\u{FB01}', '\u{FB02}',
    '\u{2021}', '\u{00B7}', '\u{201A}', '\u{201E}', '\u{2030}', '\u{00C2}', '\u{00CA}', '\u{00C1}',
    '\u{00CB}', '\u{00C8}', '\u{00CD}', '\u{00CE}', '\u{00CF}', '\u{00CC}', '\u{00D3}', '\u{00D4}',
    '\u{F8FF}', '\u{00D2}', '\u{00DA}', '\u{00DB}', '\u{00D9}', '\u{0131}', '\u{02C6}', '\u{02DC}',
    '\u{00AF}', '\u{02D8}', '\u{02D9}', '\u{02DA}', '\u{00B8}', '\u{02DD}', '\u{02DB}', '\u{02C7}',
];

/// The record's text: a Unicode record as UTF-16BE, a Macintosh Roman
/// record through the Mac OS Roman table, anything else `None`.
#[must_use]
pub fn name_record_text(record: &Name<'_>) -> Option<String> {
    if record.is_unicode() {
        return record.to_string();
    }
    if record.platform_id == PlatformId::Macintosh && record.encoding_id == MAC_ROMAN_ENCODING {
        return Some(decode_mac_roman(record.name));
    }
    None
}

/// Decode Mac OS Roman bytes; every byte is a character, so this never
/// fails.
#[must_use]
pub fn decode_mac_roman(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if b < 0x80 {
                char::from(b)
            } else {
                MAC_ROMAN_UPPER[usize::from(b - 0x80)]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{decode_mac_roman, name_record_text};
    use ttf_parser::PlatformId;
    use ttf_parser::name::Name;

    fn record(platform_id: PlatformId, encoding_id: u16, name: &[u8]) -> Name<'_> {
        Name {
            platform_id,
            encoding_id,
            language_id: 0,
            name_id: 1,
            name,
        }
    }

    #[test]
    fn a_macintosh_roman_record_reads_as_text() {
        // "Helvetica Neue" as Apple stores it, and a family name with
        // an accented letter (0x8E is e-acute in Mac OS Roman).
        assert_eq!(
            name_record_text(&record(PlatformId::Macintosh, 0, b"Helvetica Neue")).as_deref(),
            Some("Helvetica Neue")
        );
        assert_eq!(
            name_record_text(&record(PlatformId::Macintosh, 0, b"Caf\x8E")).as_deref(),
            Some("Caf\u{00E9}")
        );
    }

    #[test]
    fn a_unicode_record_reads_as_before() {
        let utf16: Vec<u8> = "Noto Sans"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(
            name_record_text(&record(PlatformId::Windows, 1, &utf16)).as_deref(),
            Some("Noto Sans")
        );
    }

    #[test]
    fn a_macintosh_record_in_another_encoding_stays_undecoded() {
        // Encoding 1 is Japanese (Shift-JIS), which is multi-byte.
        assert_eq!(
            name_record_text(&record(PlatformId::Macintosh, 1, b"\x83\x81\x83\x43")),
            None
        );
    }

    #[test]
    fn the_upper_half_covers_the_table_ends() {
        assert_eq!(decode_mac_roman(b"\x80"), "\u{00C4}");
        assert_eq!(decode_mac_roman(b"\xCA"), "\u{00A0}");
        assert_eq!(decode_mac_roman(b"\xDB"), "\u{20AC}");
        assert_eq!(decode_mac_roman(b"\xFF"), "\u{02C7}");
    }
}
