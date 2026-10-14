#!/usr/bin/env python3
"""Derive the three faces the per-glyph fallback tests draw from.

A run whose face lacks a character is drawn in the first loaded face
that carries it, so a test needs faces whose coverage it knows exactly,
and three of them, because with two the order they are asked in cannot
be seen:

* `SlideglanceTest-FallbackA.ttf`: Latin letters, a space and a
  combining acute from DejaVu Sans. It carries no `#` and no East Asian
  character, so it is the face a run is chosen to draw in and lacks
  something.
* `SlideglanceTest-FallbackB.ttf`: `#` alone from DejaVu Sans.
* `SlideglanceTest-FallbackC.otf`: `#`, Hangul `한`, kana `か`, Han `漢`
  and the Latin letters from Noto Sans CJK KR.

`#` is carried by both B and C, so a run asking B first and a run asking
C first draw it from different faces; `한` is carried by C alone. No
face carries Thai `ก`, which is the floor. Each family is renamed, as
the DejaVu licence and the SIL Open Font License ask of a modified face.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-fallback-trio.py
"""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
DEJAVU = HERE / "DejaVuSans.ttf"
NOTO = HERE.parents[2] / "target" / "fonts" / "NotoSansCJKkr-Regular.otf"

FACES = [
    (DEJAVU, "SlideglanceTest-FallbackA.ttf", "Slideglance Test Fallback A", "xyze \u0301"),
    (DEJAVU, "SlideglanceTest-FallbackB.ttf", "Slideglance Test Fallback B", "#"),
    (NOTO, "SlideglanceTest-FallbackC.otf", "Slideglance Test Fallback C", "#한か漢xyz "),
]


def rename(font: TTFont, family: str) -> None:
    """Every family and full name record says `family`."""
    postscript = family.replace(" ", "")
    for record in font["name"].names:
        if record.nameID in (1, 16):
            record.string = family
        elif record.nameID in (4, 18):
            record.string = family
        elif record.nameID == 6:
            record.string = postscript
        elif record.nameID in (2, 17):
            record.string = "Regular"
        elif record.nameID == 3:
            record.string = f"{postscript};fixture"
    if "CFF " in font:
        cff = font["CFF "].cff
        cff.fontNames = [postscript]
        top = cff.topDictIndex[0]
        top.FamilyName = family
        top.FullName = family


def main() -> None:
    for source, target, family, text in FACES:
        font = TTFont(str(source))
        options = subset.Options()
        options.name_IDs = ["*"]
        options.notdef_outline = True
        options.layout_features = ["*"]
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(text=text)
        subsetter.subset(font)
        rename(font, family)
        cmap = font.getBestCmap()
        for ch in text:
            assert ord(ch) in cmap, f"{target} lost {ch!r}"
        font.save(str(HERE / target))
        print(f"{target}: {sorted(chr(c) for c in cmap)}")


if __name__ == "__main__":
    main()
