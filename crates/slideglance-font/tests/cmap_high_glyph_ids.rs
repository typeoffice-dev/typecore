//! A `cmap` format 4 glyph id is the glyph array value plus `idDelta`
//! modulo 65536, so an id from 32768 resolves.
//!
//! ttf-parser 0.25.1 read the sum as `i16` and dropped every such id:
//! Batang carries `尾` as glyph 32952 and `最` beyond it, and both read as
//! missing, so a run fell to another face for them (corpus
//! `poi/with_japanese` slide 1, where PowerPoint drew them in Batang). The
//! workspace patches in `vendor/ttf-parser` for it.
//!
//! The first case builds the subtable itself and always runs; the second
//! reads Batang from PowerPoint for Mac's bundle, a face this repository
//! may not ship, and is ignored with the reason where it is absent unless
//! `SLIDEGLANCE_REQUIRE_FONTS` is set.

use libtest_mimic::{Arguments, Failed, Trial};
use slideglance_font::FontFace;
use ttf_parser::cmap::Subtable4;

/// One segment for U+5C3E through U+5C3F whose `idRangeOffset` points at
/// the glyph array, holding 32952 and 40000, and the closing 0xFFFF
/// segment.
fn subtable() -> Vec<u8> {
    let seg_count: u16 = 2;
    let mut out = Vec::new();
    let mut push = |v: u16| out.extend_from_slice(&v.to_be_bytes());
    push(4); // format
    push(0); // length, not read
    push(0); // language
    push(seg_count * 2);
    push(2); // searchRange
    push(0); // entrySelector
    push(2); // rangeShift
    push(0x5C3F); // endCode[0]
    push(0xFFFF); // endCode[1]
    push(0); // reservedPad
    push(0x5C3E); // startCode[0]
    push(0xFFFF); // startCode[1]
    push(0); // idDelta[0]
    push(1); // idDelta[1]
    push(4); // idRangeOffset[0]: two entries ahead, to glyphIdArray[0]
    push(0); // idRangeOffset[1]
    push(32952); // glyphIdArray[0]
    push(40000); // glyphIdArray[1]
    out
}

fn built_subtable() -> Result<(), Failed> {
    let data = subtable();
    let table = Subtable4::parse(&data).ok_or("the subtable parses")?;
    for (ch, id) in [('\u{5C3E}', 32952), ('\u{5C3F}', 40000)] {
        let found = table.glyph_index(ch as u32).map(|g| g.0);
        if found != Some(id) {
            return Err(format!("U+{:04X}: {found:?}, expected {id}", ch as u32).into());
        }
    }
    Ok(())
}

const BATANG: &str = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts/batang.ttc";

fn batang() -> Result<(), Failed> {
    let bytes = std::fs::read(BATANG).map_err(|e| format!("{BATANG}: {e}"))?;
    let face = FontFace::from_bytes(bytes, 0).map_err(|e| format!("{BATANG}: {e}"))?;
    for ch in ['尾', '最'] {
        if face.glyph_index(ch).is_none() {
            return Err(format!("Batang reads {ch} as missing").into());
        }
    }
    Ok(())
}

fn main() {
    let args = Arguments::from_args();
    let required = std::env::var_os("SLIDEGLANCE_REQUIRE_FONTS").is_some();
    let absent = !std::path::Path::new(BATANG).exists();
    if absent && !args.list {
        println!("batang_carries_its_high_glyph_ids: ignored, {BATANG} is not on this machine");
    }
    let trials = vec![
        Trial::test("a_built_subtable_resolves_ids_from_32768", built_subtable),
        Trial::test("batang_carries_its_high_glyph_ids", batang)
            .with_ignored_flag(absent && !required),
    ];
    libtest_mimic::run(&args, trials).exit();
}
