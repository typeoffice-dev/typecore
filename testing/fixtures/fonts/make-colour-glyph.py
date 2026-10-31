#!/usr/bin/env python3
"""Derive SlideglanceTest-ColourGlyph.ttf from SlideglanceTest-FallbackA.ttf.

A colour emoji face such as Apple Color Emoji draws its glyphs from bitmaps in an `sbix`
table; the glyph's outline is two lone points at the corners of its em, which enclose nothing.
This face is A (`xyze`, a space, a combining acute) with one more glyph of that kind, mapped to
U+1F600: an em-wide advance, an outline of two lone points and a 4 by 4 pixel PNG at one strike.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-colour-glyph.py
"""

import struct
import zlib
from pathlib import Path

from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable
from fontTools.ttLib.tables._g_l_y_f import Glyph as GlyfGlyph
from fontTools.ttLib.tables._g_l_y_f import GlyphCoordinates
from fontTools.ttLib.tables.ttProgram import Program
from fontTools.ttLib.tables.sbixGlyph import Glyph as SbixGlyph
from fontTools.ttLib.tables.sbixStrike import Strike

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-FallbackA.ttf"
TARGET = HERE / "SlideglanceTest-ColourGlyph.ttf"
FAMILY = "Slideglance Test Colour"
NAME = "smile"
CODE_POINT = 0x1F600


def png(side: int) -> bytes:
    """A `side` by `side` opaque yellow RGB PNG."""

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    rows = b"".join(b"\x00" + b"\xff\xd0\x20" * side for _ in range(side))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def main() -> None:
    font = TTFont(str(SOURCE))
    upem = font["head"].unitsPerEm
    order = font.getGlyphOrder() + [NAME]
    font.setGlyphOrder(order)

    # Two contours of one point each, at the em's corners, as Apple Color Emoji writes them.
    glyph = GlyfGlyph()
    glyph.numberOfContours = 2
    glyph.coordinates = GlyphCoordinates([(0, 0), (upem, upem)])
    glyph.endPtsOfContours = [0, 1]
    glyph.flags = bytearray([1, 1])
    glyph.program = Program()
    glyph.program.fromBytecode(b"")
    font["glyf"].glyphs[NAME] = glyph
    font["glyf"].glyphOrder = order
    font["hmtx"].metrics[NAME] = (upem, 0)
    # A code point past the BMP needs a format 12 subtable (platform 3, encoding 10).
    full = CmapSubtable.newSubtable(12)
    full.platformID, full.platEncID, full.language = 3, 10, 0
    full.cmap = dict(font.getBestCmap())
    full.cmap[CODE_POINT] = NAME
    font["cmap"].tables.append(full)

    sbix = newTable("sbix")
    sbix.version = 1
    sbix.flags = 1
    strike = Strike(ppem=upem, resolution=72)
    for name in order:
        strike.glyphs[name] = SbixGlyph(glyphName=name)
    strike.glyphs[NAME] = SbixGlyph(glyphName=NAME, graphicType="png ", imageData=png(4))
    sbix.strikes = {upem: strike}
    font["sbix"] = sbix
    font["maxp"].numGlyphs = len(order)

    name = font["name"]
    for name_id in (1, 4, 6, 16):
        name.removeNames(nameID=name_id)
    for platform, encoding, language in ((3, 1, 0x409), (1, 0, 0)):
        name.setName(FAMILY, 1, platform, encoding, language)
        name.setName(FAMILY, 4, platform, encoding, language)
    name.setName("SlideglanceTest-Colour", 6, 3, 1, 0x409)
    font.save(str(TARGET))
    print(f"wrote {TARGET}")


if __name__ == "__main__":
    main()
