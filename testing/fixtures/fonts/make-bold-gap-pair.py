#!/usr/bin/env python3
"""Derive a family of two files whose bold file lacks a character its
regular file carries.

A bold run whose bold file lacks a character is measured in the family's
regular file, which carries it, so the `font-family` chain written for the
run names the run's own family for that character too. The chain must
keep the family in its own place rather than move it behind another
entry, and a test of that needs exactly this gap:

* `SlideglanceTest-PairRegular.otf`: Latin letters, a space, Hangul `한`,
  kana `か`, simplified Han `汉` and traditional Han `漢`, weight 400.
* `SlideglanceTest-PairBold.otf`: the Latin letters and a space alone,
  weight 700, bold.

Both name the family `Slideglance Test Pair`. The outlines are Noto Sans
CJK KR's regular ones, renamed as the SIL Open Font License asks of a
modified face; the bold file's weight is its descriptors, not its ink.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-bold-gap-pair.py
"""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
NOTO = HERE.parents[2] / "target" / "fonts" / "NotoSansCJKkr-Regular.otf"
FAMILY = "Slideglance Test Pair"
LATIN = "Abxyz "
CJK = "한か汉漢"

FACES = [
    ("SlideglanceTest-PairRegular.otf", "Regular", 400, LATIN + CJK),
    ("SlideglanceTest-PairBold.otf", "Bold", 700, LATIN),
]


def rename(font: TTFont, style: str, weight: int) -> None:
    """Every family record says `FAMILY`, every style record `style`."""
    full = f"{FAMILY} {style}"
    postscript = f"{FAMILY.replace(' ', '')}-{style}"
    for record in font["name"].names:
        if record.nameID in (1, 16):
            record.string = FAMILY
        elif record.nameID in (2, 17):
            record.string = style
        elif record.nameID == 4:
            record.string = full
        elif record.nameID == 6:
            record.string = postscript
        elif record.nameID == 3:
            record.string = f"{postscript};fixture"
    os2 = font["OS/2"]
    os2.usWeightClass = weight
    bold = weight >= 700
    # fsSelection: bit 5 bold, bit 6 regular.
    os2.fsSelection = (os2.fsSelection & ~0b1100001) | (0b100000 if bold else 0b1000000)
    head = font["head"]
    head.macStyle = (head.macStyle & ~1) | (1 if bold else 0)
    cff = font["CFF "].cff
    cff.fontNames = [postscript]
    top = cff.topDictIndex[0]
    top.FamilyName = FAMILY
    top.FullName = full
    top.Weight = style


def main() -> None:
    for target, style, weight, text in FACES:
        font = TTFont(str(NOTO))
        options = subset.Options()
        options.name_IDs = ["*"]
        options.notdef_outline = True
        options.layout_features = ["*"]
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(text=text)
        subsetter.subset(font)
        rename(font, style, weight)
        cmap = font.getBestCmap()
        for ch in text:
            assert ord(ch) in cmap, f"{target} lost {ch!r}"
        if style == "Bold":
            for ch in CJK:
                assert ord(ch) not in cmap, f"{target} carries {ch!r}"
        font.save(str(HERE / target))
        print(f"{target}: {sorted(chr(c) for c in cmap)}")


if __name__ == "__main__":
    main()
