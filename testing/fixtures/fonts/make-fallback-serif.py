#!/usr/bin/env python3
"""Derive SlideglanceTest-FallbackSerif.ttf from SlideglanceTest-FallbackA.ttf.

The faces PowerPoint draws an East Asian character a run's face lacks in
depend on that face's letterform, which the `OS/2` PANOSE states: a Latin
text face (family kind 2) with a serifed serif style (2 to 10) asks the
serif list. This is face A, carrying the same characters, with its
PANOSE saying Latin text, cove serif (2, 2) as Times New Roman's does,
and renamed, as the DejaVu licence asks of a modified face.

Run from the repository root with fontTools installed, after
make-fallback-trio.py:

    python3 testing/fixtures/fonts/make-fallback-serif.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-FallbackA.ttf"
TARGET = HERE / "SlideglanceTest-FallbackSerif.ttf"
FAMILY = "Slideglance Test Fallback Serif"


def main() -> None:
    font = TTFont(str(SOURCE))
    postscript = FAMILY.replace(" ", "")
    for record in font["name"].names:
        if record.nameID in (1, 4, 16, 18):
            record.string = FAMILY
        elif record.nameID == 6:
            record.string = postscript
        elif record.nameID == 3:
            record.string = f"{postscript};fixture"
    panose = font["OS/2"].panose
    panose.bFamilyType = 2
    panose.bSerifStyle = 2
    font.save(str(TARGET))


if __name__ == "__main__":
    main()
