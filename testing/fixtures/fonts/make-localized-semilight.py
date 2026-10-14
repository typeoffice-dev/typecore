#!/usr/bin/env python3
"""Derive SlideglanceTest-LocalizedSemilight.ttf from SlideglanceTest-Localized.ttf.

A lighter weight of a family a CJK system names in its own language
spells its typographic family (name ID 16) in every language the family
carries, and its legacy family (name ID 1) with the weight appended:
`malgunsl.ttf` is `맑은 고딕 Semilight` under ID 1 and `맑은 고딕` under
ID 16 in Korean, `Malgun Gothic Semilight` and `Malgun Gothic` in
English. A deck naming `맑은 고딕` asks for the regular face, so the
localized ID 16 spelling is as much the bare family as the English one.

The family is spelled in Korean, Japanese, Simplified Chinese and
Traditional Chinese alike (CJK equality). The outlines and metrics are
the Regular's; only the names and the OS/2 weight class change.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-localized-semilight.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-Localized.ttf"
TARGET = HERE / "SlideglanceTest-LocalizedSemilight.ttf"

FAMILIES = {
    0x0409: "Slideglance Test Localized",
    0x0412: "슬라이드글랜스 시험체",
    0x0411: "スライドグランス試験体",
    0x0804: "幻灯片测试体",
    0x0404: "投影片測試體",
}


def main() -> None:
    font = TTFont(str(SOURCE))
    name = font["name"]
    for name_id in (1, 2, 4, 6, 16, 17):
        name.removeNames(nameID=name_id)
    for lang, family in FAMILIES.items():
        name.setName(f"{family} Semilight", 1, 3, 1, lang)
        name.setName("Regular", 2, 3, 1, lang)
        name.setName(f"{family} Semilight", 4, 3, 1, lang)
        name.setName(family, 16, 3, 1, lang)
        name.setName("Semilight", 17, 3, 1, lang)
    name.setName("SlideglanceTest-LocalizedSemilight", 6, 3, 1, 0x409)
    font["OS/2"].usWeightClass = 300
    font.save(str(TARGET))


if __name__ == "__main__":
    main()
