#!/usr/bin/env python3
"""Write SlideglanceTest-VertVariable.ttf and SlideglanceTest-VertStatic.ttf.

Two faces alike but for an `fvar` table: the variable one carries a weight axis
(and an empty `gvar`), the static one neither. Both map `日`, `、`, `。`, `，`,
`（`, `）`, `‥` and `…`, each drawn as a square, and carry one `vert` lookup in
the shape of Noto Sans CJK's: a single substitution whose coverage is glyph
ranges, `、` to `）` in one and `‥` `…` in the other, turning each mark into its
vertical form (`…` into U+FE19, `‥` into U+FE30). Read as PowerPoint reads a
range coverage, by its ranges' last glyphs each standing for its range's start
index, `…` is drawn as the vertical `‥`.

The coverage has to be glyph ranges: fontTools writes a coverage as a glyph list
when that is smaller, so the five marks of the first range are what make the
ranges smaller, and the script checks the written format.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-vert-ellipsis.py
"""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
UPEM = 1000
# The glyph order: the first range's marks, an ideograph between them so the ranges stay
# apart, `‥` and `…`, then the vertical forms.
MAPPED = [
    ("uni3001", 0x3001), ("uni3002", 0x3002), ("uniFF0C", 0xFF0C), ("uniFF08", 0xFF08),
    ("uniFF09", 0xFF09), ("uni65E5", 0x65E5), ("uni2025", 0x2025), ("uni2026", 0x2026),
    ("uniFE11", 0xFE11), ("uniFE12", 0xFE12), ("uniFE10", 0xFE10), ("uniFE35", 0xFE35),
    ("uniFE36", 0xFE36), ("uniFE30", 0xFE30), ("uniFE19", 0xFE19),
]
VERT = """
feature vert {
    sub uni3001 by uniFE11;
    sub uni3002 by uniFE12;
    sub uniFF0C by uniFE10;
    sub uniFF08 by uniFE35;
    sub uniFF09 by uniFE36;
    sub uni2025 by uniFE30;
    sub uni2026 by uniFE19;
} vert;
"""


def square():
    pen = TTGlyphPen(None)
    pen.moveTo((100, 0))
    pen.lineTo((100, 800))
    pen.lineTo((900, 800))
    pen.lineTo((900, 0))
    pen.closePath()
    return pen.glyph()


def build(variable: bool, path: Path) -> None:
    family = "Slideglance Test Vert " + ("Variable" if variable else "Static")
    order = [".notdef"] + [name for name, _ in MAPPED]
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({cp: name for name, cp in MAPPED})
    fb.setupGlyf({name: square() for name in order})
    fb.setupHorizontalMetrics({name: (UPEM, 100) for name in order})
    fb.setupHorizontalHeader(ascent=880, descent=-120)
    fb.setupNameTable({"familyName": family, "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=880, sTypoDescender=-120, usWinAscent=880, usWinDescent=120)
    fb.setupPost()
    if variable:
        fb.setupFvar([("wght", 100, 400, 900, "Weight")], [])
        fb.setupGvar({})
    addOpenTypeFeaturesFromString(fb.font, VERT)
    # Fixed timestamps, so the script writes the same bytes every run.
    fb.font["head"].created = fb.font["head"].modified = 0
    fb.font.recalcTimestamp = False
    fb.save(str(path))
    assert coverage_format(path) == 2, f"{path.name}: the coverage is not glyph ranges"
    print(f"wrote {path}")


def coverage_format(path: Path) -> int:
    """The format of the coverage of the first subtable of the first `GSUB` lookup, read from
    the written bytes."""
    data = TTFont(str(path)).reader["GSUB"]
    u16 = lambda at: int.from_bytes(data[at:at + 2], "big")  # noqa: E731
    lookups = u16(8)
    lookup = lookups + u16(lookups + 2)
    subtable = lookup + u16(lookup + 6)
    return u16(subtable + u16(subtable + 2))


def main() -> None:
    build(True, HERE / "SlideglanceTest-VertVariable.ttf")
    build(False, HERE / "SlideglanceTest-VertStatic.ttf")


if __name__ == "__main__":
    main()
