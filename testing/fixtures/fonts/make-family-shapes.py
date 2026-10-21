#!/usr/bin/env python3
"""Derive the SlideglanceTest-Shape-*.ttf faces from SlideglanceTest-Regular.ttf.

Each face carries the `name` table and the weight and slant bits of an
installed family's face, so a test can register a family the way a
machine holds it without shipping the family itself. A lighter weight of
these families spells its typographic family (name ID 16) in every
language the family carries, and its legacy family (ID 1) with the weight
appended; a Light Italic face shares its legacy family with the upright
Light. Modelled on PowerPoint for Mac's bundled files:

* Malgun Gothic: `malgun.ttf` (400) and `malgunsl.ttf` (Semilight, 300).
* Yu Gothic: `YuGothR.ttc` (400) and `YuGothL.ttc` (Light, 300).
* Microsoft YaHei: `msyh.ttc` (400) and `msyhl.ttc` (Light, 290).
* Microsoft JhengHei: `MSJH.ttf` (400) and Windows' `msjhl.ttc` (Light, 290).
* Calibri: `Calibri.ttf` (400), `calibril.ttf` (Light, 300) and
  `calibrili.ttf` (Light Italic, 300).
* Arial: `Arial.ttf` (400).

Each of the five families also has its Bold (700), named as the bundled
`malgunbd.ttf`, `YuGothB.ttc`, `msyhbd.ttc`, `MSJHBD.ttf` and
`Calibrib.ttf` are: the legacy family unchanged and `Bold` as the
subfamily.

The four East Asian families are named alike, each in English and its
own language (CJK equality). The outlines and metrics are the Regular's.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-family-shapes.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest-Regular.ttf"

EN = 0x409
# (file stem, weight, italic, {lang: (id1, id2, id16 or None, id17 or None)})
FACES = [
    ("MalgunGothic-Regular", 400, False, {EN: ("Malgun Gothic", "Regular", None, None),
                                          0x412: ("맑은 고딕", "Regular", None, None)}),
    ("MalgunGothic-Semilight", 300, False, {EN: ("Malgun Gothic Semilight", "Regular", "Malgun Gothic", "Semilight"),
                                            0x412: ("맑은 고딕 Semilight", "Regular", "맑은 고딕", "Semilight")}),
    ("YuGothic-Regular", 400, False, {EN: ("Yu Gothic", "Regular", None, None),
                                      0x411: ("游ゴシック", "Regular", None, None)}),
    ("YuGothic-Light", 300, False, {EN: ("Yu Gothic Light", "Regular", "Yu Gothic", "Light"),
                                    0x411: ("游ゴシック Light", "Regular", "游ゴシック", "Light")}),
    ("MicrosoftYaHei-Regular", 400, False, {EN: ("Microsoft YaHei", "Regular", None, None),
                                            0x804: ("微软雅黑", "Regular", None, None)}),
    ("MicrosoftYaHei-Light", 290, False, {EN: ("Microsoft YaHei Light", "Regular", "Microsoft YaHei", "Light"),
                                          0x804: ("微软雅黑 Light", "Regular", "微软雅黑", "Light")}),
    ("MicrosoftJhengHei-Regular", 400, False, {EN: ("Microsoft JhengHei", "Regular", None, None),
                                               0x404: ("微軟正黑體", "Regular", None, None)}),
    ("MicrosoftJhengHei-Light", 290, False, {EN: ("Microsoft JhengHei Light", "Regular", "Microsoft JhengHei", "Light"),
                                             0x404: ("微軟正黑體 Light", "Regular", "微軟正黑體", "Light")}),
    ("MalgunGothic-Bold", 700, False, {EN: ("Malgun Gothic", "Bold", None, None),
                                       0x412: ("맑은 고딕", "Bold", None, None)}),
    ("YuGothic-Bold", 700, False, {EN: ("Yu Gothic", "Bold", None, None),
                                   0x411: ("游ゴシック", "Bold", None, None)}),
    ("MicrosoftYaHei-Bold", 700, False, {EN: ("Microsoft YaHei", "Bold", None, None),
                                         0x804: ("微软雅黑", "Bold", None, None)}),
    ("MicrosoftJhengHei-Bold", 700, False, {EN: ("Microsoft JhengHei", "Bold", None, None),
                                            0x404: ("微軟正黑體", "Bold", None, None)}),
    ("Calibri-Bold", 700, False, {EN: ("Calibri", "Bold", None, None)}),
    ("Calibri-Regular", 400, False, {EN: ("Calibri", "Regular", None, None)}),
    ("Calibri-Light", 300, False, {EN: ("Calibri Light", "Regular", "Calibri", "Light")}),
    ("Calibri-LightItalic", 300, True, {EN: ("Calibri Light", "Italic", "Calibri", "Light Italic")}),
    ("Arial-Regular", 400, False, {EN: ("Arial", "Regular", None, None)}),
]


def main() -> None:
    for stem, weight, italic, langs in FACES:
        font = TTFont(str(SOURCE))
        name = font["name"]
        for name_id in (1, 2, 3, 4, 6, 16, 17):
            name.removeNames(nameID=name_id)
        for lang, (family, sub, typo, typo_sub) in langs.items():
            name.setName(family, 1, 3, 1, lang)
            name.setName(sub, 2, 3, 1, lang)
            full = family if sub == "Regular" else f"{family} {sub}"
            name.setName(full, 4, 3, 1, lang)
            if typo is not None:
                name.setName(typo, 16, 3, 1, lang)
                name.setName(typo_sub, 17, 3, 1, lang)
        name.setName(f"SlideglanceTestShape-{stem}", 6, 3, 1, EN)
        name.setName(f"SlideglanceTestShape-{stem};fixture", 3, 3, 1, EN)
        os2 = font["OS/2"]
        os2.usWeightClass = weight
        if weight >= 700:
            os2.fsSelection = (os2.fsSelection | 0x20) & ~0x40
            font["head"].macStyle |= 0x01
        if italic:
            os2.fsSelection = (os2.fsSelection | 0x01) & ~0x40
            font["head"].macStyle |= 0x02
        font.save(str(HERE / f"SlideglanceTest-Shape-{stem}.ttf"))


if __name__ == "__main__":
    main()
