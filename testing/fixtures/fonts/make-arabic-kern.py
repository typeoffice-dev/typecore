#!/usr/bin/env python3
"""Derive SlideglanceTest-ArabicKern.ttf from DejaVuSans.ttf beside it.

A face with Arabic contextual forms in `GSUB`, a legacy `kern` table
and no `GPOS` is the shape that sends a shaper down its `kern`-table
path for an Arabic run: Arial is one on macOS. rustybuzz 0.20.1 walks
that path by reversing a right-to-left buffer, skipping the subtable
when the run asked for no kerning, and skipping the reverse-back with
it, so the glyphs come out in logical order and the line draws
mirrored. The repository cannot carry Arial, so this face reproduces
the shape from DejaVu Sans: the Arabic letters with their joining
forms, `A` and `V` with one legacy kern pair between them, `GPOS`
removed, and the family renamed as the DejaVu licence asks of a
modified face.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-arabic-kern.py
"""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont, newTable

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "DejaVuSans.ttf"
TARGET = HERE / "SlideglanceTest-ArabicKern.ttf"
FAMILY = "Slideglance Test Arabic Kern"
# The Arabic letters of the two words the test shapes, and the Latin
# pair the kern entry is between.
TEXT = "عربيالأبجدة AV"
# Font units: DejaVu Sans is 2048 per em.
KERN_AV = -200


def main() -> None:
    font = TTFont(str(SOURCE))
    options = subset.Options()
    options.layout_features = ["init", "medi", "fina", "isol", "rlig", "calt"]
    options.drop_tables += ["GPOS"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(text=TEXT)
    subsetter.subset(font)
    assert "GPOS" not in font, "GPOS is dropped so the kern table is the only kerning"
    assert "GSUB" in font, "the joining forms stay"

    glyph_a = font.getBestCmap()[ord("A")]
    glyph_v = font.getBestCmap()[ord("V")]
    kern = newTable("kern")
    kern.version = 0
    kern.kernTables = []
    from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0

    table = KernTable_format_0()
    table.version = 0
    table.coverage = 1
    table.format = 0
    table.tupleIndex = None
    table.kernTable = {(glyph_a, glyph_v): KERN_AV}
    kern.kernTables.append(table)
    font["kern"] = kern

    name = font["name"]
    for record in name.names:
        if record.nameID in (1, 16):
            record.string = FAMILY
        elif record.nameID == 4:
            record.string = f"{FAMILY} Book"
        elif record.nameID == 6:
            record.string = "SlideglanceTestArabicKern-Book"
    font.save(str(TARGET))
    print(f"wrote {TARGET}")


if __name__ == "__main__":
    main()
