#!/usr/bin/env python3
"""Derive SlideglanceTest-SemiBold.ttf from SlideglanceTest-Regular.ttf.

A face of a family with more weights than regular and bold names the
family two ways: its legacy family (name ID 1) carries the weight,
`Slideglance Test SemiBold`, and its typographic family (name ID 16)
does not, `Slideglance Test`. A document asks for either, and the
renderer draws both with this face, since it registers a face under
every family-bearing name it carries (IDs 1, 4, 6, 16 and 21). A
reader that takes only one of the two calls the other missing.

The outlines and metrics are the Regular's; only the names and the
OS/2 weight class change.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-typographic-names.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-Regular.ttf"
TARGET = HERE / "SlideglanceTest-SemiBold.ttf"

NAMES = {
    1: "Slideglance Test SemiBold",
    2: "Regular",
    4: "Slideglance Test SemiBold",
    6: "SlideglanceTest-SemiBold",
    16: "Slideglance Test",
    17: "SemiBold",
}


def main() -> None:
    font = TTFont(str(SOURCE))
    name = font["name"]
    for record in list(name.names):
        if record.nameID in NAMES:
            name.removeNames(nameID=record.nameID)
    for name_id, text in NAMES.items():
        name.setName(text, name_id, 3, 1, 0x409)
        name.setName(text, name_id, 1, 0, 0)
    font["OS/2"].usWeightClass = 600
    font.save(str(TARGET))


if __name__ == "__main__":
    main()
