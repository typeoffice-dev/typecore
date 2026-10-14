#!/usr/bin/env python3
"""Derive SlideglanceTest-Symbol.ttf from SlideglanceTest-Regular.ttf.

A symbol font (Wingdings, Symbol, Webdings and their kind) says so in
the face: the OS/2 code page range sets bit 31, the symbol character
set, and the cmap holds a Microsoft Symbol subtable (platform 3,
encoding 0) mapping U+F020-U+F0FF. A picker that shows a family's name
written in the family itself draws such a name as pictures, so the
reader tells a symbol font from the face, never from its name. This
face carries both marks under a name that says nothing about symbols.

The outlines and metrics are the Regular's; the names, the code page
bit and a (3,0) subtable mapping U+F041 to the glyph of `A` change.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-symbol-face.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-Regular.ttf"
TARGET = HERE / "SlideglanceTest-Symbol.ttf"

FAMILY = "Slideglance Test Pictures"
SYMBOL_CODE_PAGE = 1 << 31


def main() -> None:
    font = TTFont(str(SOURCE))
    name = font["name"]
    for name_id in (1, 4, 6, 16):
        name.removeNames(nameID=name_id)
    for platform, encoding, language in ((3, 1, 0x409), (1, 0, 0)):
        name.setName(FAMILY, 1, platform, encoding, language)
        name.setName(FAMILY, 4, platform, encoding, language)
    name.setName("SlideglanceTest-Pictures", 6, 3, 1, 0x409)

    os2 = font["OS/2"]
    assert os2.version >= 1, "ulCodePageRange1 needs OS/2 version 1"
    os2.ulCodePageRange1 |= SYMBOL_CODE_PAGE

    glyph_a = font.getBestCmap()[ord("A")]
    symbol = CmapSubtable.newSubtable(4)
    symbol.platformID = 3
    symbol.platEncID = 0
    symbol.language = 0
    symbol.cmap = {0xF041: glyph_a}
    font["cmap"].tables.append(symbol)
    font.save(str(TARGET))
    print(f"wrote {TARGET}")


if __name__ == "__main__":
    main()
