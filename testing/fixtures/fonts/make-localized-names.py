#!/usr/bin/env python3
"""Derive SlideglanceTest-Localized.ttf from SlideglanceTest-Regular.ttf.

A family installed on a machine names itself in English and, on the
Windows platform, in the languages it was made for. A deck written on a
Korean, Japanese or Chinese system names the family the way that
system showed it, so a picker that compares only the English name calls
the family missing although the machine has it. This face carries one
family name in English and one each in Korean, Japanese, Simplified
Chinese and Traditional Chinese, every script treated alike.

The outlines and metrics are the Regular's; only the names change.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-localized-names.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-Regular.ttf"
TARGET = HERE / "SlideglanceTest-Localized.ttf"

ENGLISH = "Slideglance Test Localized"
# Windows language id -> the family's name in that language.
LOCALIZED = {
    0x0412: "슬라이드글랜스 시험체",  # Korean
    0x0411: "スライドグランス試験体",  # Japanese
    0x0804: "幻灯片测试体",  # Simplified Chinese (PRC)
    0x0404: "投影片測試體",  # Traditional Chinese (Taiwan)
}


def main() -> None:
    font = TTFont(str(SOURCE))
    name = font["name"]
    for name_id in (1, 4, 6, 16):
        name.removeNames(nameID=name_id)
    name.setName(ENGLISH, 1, 3, 1, 0x409)
    name.setName(ENGLISH, 1, 1, 0, 0)
    name.setName(ENGLISH, 4, 3, 1, 0x409)
    name.setName("SlideglanceTest-Localized", 6, 3, 1, 0x409)
    for language, text in LOCALIZED.items():
        name.setName(text, 1, 3, 1, language)
    font.save(str(TARGET))
    print(f"wrote {TARGET}")


if __name__ == "__main__":
    main()
