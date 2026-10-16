"""Writes the vertical text probe decks over kinsoku-strict.pptx's masters (its slides dropped).

- turned.pptx: `vert` and `vert270` boxes of East Asian and Latin text, no insets, anchored at
  the top, so each column's baseline is its distance from the box's leading edge (the right
  edge of a `vert` box, the left edge of a `vert270` one). One slide per face at seven sizes,
  three columns a box, wrapped from one paragraph and in three paragraphs of one line each;
  then `vert270`, and the feature deck's `text/vertical` box as
  it is written there.
- forms.pptx: `eaVert` boxes of `FORMS` (each mark between ideographs), one box per face, one
  slide per run language; then the Chinese Noto faces' boxes of `FORMS` and `EXTRA_FORMS`, with
  the Korean and Japanese Noto faces' boxes of `EXTRA_FORMS`, one slide per run language; then
  one slide of `NAMES` boxes and `ELLIPSIS` boxes in a Japanese run.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/turned.pptx, <out dir>/forms.pptx and <out dir>/boxes.json.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding kinsoku-strict.pptx, whose masters the decks are written over.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/kinsoku-strict.pptx"
OUT = sys.argv[1]
EMU_PER_PT = 12700
SLIDE_W, SLIDE_H = 720, 540

SIZES = [14, 16, 18, 22, 24, 32, 40]
# (face, run language, text): a phrase with no punctuation, repeated to two and a half lines.
TURNED_FACES = [
    ("Noto Sans CJK KR", "ko-KR", "세로쓰기의줄간격을확인하는문장"),
    ("Malgun Gothic", "ko-KR", "세로쓰기의줄간격을확인하는문장"),
    ("Yu Gothic", "ja-JP", "縦書きの行間を確かめる文章です"),
    ("Microsoft YaHei", "zh-CN", "竖排的行距检查用的句子文本"),
    ("Microsoft JhengHei", "zh-TW", "直排的行距檢查用的句子文本"),
    ("Calibri", "en-US", "measuring the column pitch of turned text "),
]
LINE_LENGTH = 200

FORMS = "日「日」日、日。日，日ー日（日）日『日』日【日】日〈日〉日！日？日～日"
FORM_FACES = [
    "Malgun Gothic", "Yu Gothic", "Noto Sans CJK KR", "Noto Sans CJK JP", "Batang",
    "Microsoft YaHei", "Meiryo", "MS Gothic", "MS Mincho", "SimSun", "Microsoft JhengHei",
    "Gulim", "Yu Mincho", "DengXian", "Noto Serif CJK KR", "Hiragino Sans",
    "Apple SD Gothic Neo", "PingFang SC",
]
FORM_LANGS = ["ja-JP", "ko-KR", "zh-CN"]
FORM_SIZE = 14
# Marks beyond FORMS whose vertical forms the Noto faces' `vert` lookups cover, and the Chinese
# Noto faces drawn on slides of their own, FORMS and EXTRA_FORMS in a box each; the Korean and
# Japanese Noto faces draw EXTRA_FORMS beside them.
EXTRA_FORMS = "日‘日’日“日”日《日》日〔日〕日…日：日；日"
CHINESE_NOTO = [
    "Noto Sans CJK SC", "Noto Sans CJK TC", "Noto Serif CJK SC", "Noto Serif CJK TC",
    "Noto Sans SC", "Noto Sans TC",
]
EXTRA_ONLY = ["Noto Sans CJK KR", "Noto Sans CJK JP"]
# How the PDF names a glyph the face maps two characters to: the angle brackets typed as U+3008
# and U+2329, U+3009 and U+232A, the wave dash as U+301C and U+FF5E, in the Japan1-keyed
# Hiragino faces and in an Identity-keyed Noto face.
NAMES = "日\u3008日\u2329日\u3009日\u232A日\u301C日\uFF5E日"
NAME_FACES = ["Hiragino Sans", "Hiragino Kaku Gothic ProN", "Hiragino Mincho ProN", "Noto Sans CJK JP"]
# Which faces draw `…` turned in the glyph their `vert` lookups substitute: CFF and TrueType,
# static and variable, Noto and others, each face's lookups substituting it (PowerPoint's
# reading) but Hiragino Sans's; the last box names Calibri in the Latin slot and Noto Sans SC in
# the East Asian one.
ELLIPSIS = "日…日"
ELLIPSIS_FACES = [
    "Noto Sans CJK KR", "Noto Sans CJK SC", "Noto Sans KR", "Noto Sans SC", "Noto Serif SC",
    "Source Han Sans VF", "NanumSquare Neo variable", "Malgun Gothic", "Meiryo", "Microsoft YaHei",
    "MS Gothic", "Yu Gothic UI", "Apple SD Gothic Neo", "Hiragino Sans",
]

BOXES = {}


def esc(t):
    return t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def run(text, size, face, lang, latin=None):
    return (
        f'<a:r><a:rPr lang="{lang}" sz="{int(size * 100)}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="{latin or face}"/><a:ea typeface="{face}"/></a:rPr><a:t>{esc(text)}</a:t></a:r>'
    )


def para(*runs):
    return f"<a:p><a:pPr><a:buNone/></a:pPr>{''.join(runs)}</a:p>"


def box(i, x, y, w, h, vert, paras, inset=0.0):
    e = lambda v: int(round(v * EMU_PER_PT))  # noqa: E731
    ins = e(inset)
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="probe {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr vert="{vert}" wrap="square" lIns="{ins}" tIns="{ins}" rIns="{ins}" bIns="{ins}" anchor="t">'
        f"<a:noAutofit/></a:bodyPr><a:lstStyle/>{''.join(paras)}</p:txBody></p:sp>"
    )


def slide(shapes):
    xml = (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
        '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f"<p:grpSpPr/>{''.join(shapes)}</p:spTree></p:cSld></p:sld>"
    )
    return Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))


def long_text(text, size):
    """`text` repeated to two and a half lines of LINE_LENGTH at `size`: three columns."""
    need = int(2.5 * LINE_LENGTH / (size * (0.5 if text.isascii() else 1.0))) + 1
    return (text * (need // len(text) + 1))[:need]


def turned_deck():
    slides, boxes = [], []

    def add(label, x, y, w, h, vert, paras, inset=0.0, **meta):
        n = len(slides) + 1
        boxes.append({"slide": n, "label": label, "x": x, "y": y, "w": w, "h": h, "vert": vert,
                      "inset": inset, **meta})
        return box(len(boxes), x, y, w, h, vert, paras, inset)

    # One slide per face: a wrapped paragraph at each size, LINE_LENGTH tall.
    for face, lang, text in TURNED_FACES:
        shapes, x = [], 10.0
        for size in SIZES:
            w = 3.9 * size
            shapes.append(add(f"{face} {size}", x, 20, w, LINE_LENGTH, "vert",
                              [para(run(long_text(text, size), size, face, lang))],
                              face=face, size=size, kind="wrapped"))
            x += w + 8
        # The same sizes again below in paragraphs of a few characters, one line each, three of them.
        x = 10.0
        for size in SIZES:
            w = 3.9 * size
            short = text[: max(2, int(LINE_LENGTH / size / (0.5 if text.isascii() else 1.0)) // 2)]
            shapes.append(add(f"{face} {size} paragraphs", x, 300, w, LINE_LENGTH, "vert",
                              [para(run(short, size, face, lang)) for _ in range(3)],
                              face=face, size=size, kind="paragraphs"))
            x += w + 8
        slides.append(slide(shapes))
    # vert270, the same wrapped paragraphs in the faces whose readings split the rules.
    shapes = []
    for row, (face, lang, text) in enumerate(TURNED_FACES[:3]):
        x = 10.0
        for size in (16, 18, 24, 32):
            w = 3.9 * size
            shapes.append(add(f"{face} {size} vert270", x, 20 + row * 170, w, 160, "vert270",
                              [para(run(long_text(text, size), size, face, lang))],
                              face=face, size=size, kind="wrapped"))
            x += w + 8
    slides.append(slide(shapes))
    # The feature deck's text/vertical `vert` box as written there (90 by 330 pt, 6 pt insets).
    feature = "한글 세로쓰기「日本語」、縦書き。ページー Latin 12"
    shapes = [add("feature-deck vert", 40, 40, 90, 330, "vert", [
        para(run(feature, 16, "Noto Sans CJK KR", "ko-KR", latin="Arial")),
        para(run("둘째 문단。", 16, "Noto Sans CJK KR", "ko-KR", latin="Arial")),
    ], inset=6.0, face="Noto Sans CJK KR", size=16, kind="feature")]
    shapes.append(add("feature-deck vert, Noto alone", 190, 40, 90, 330, "vert", [
        para(run(feature, 16, "Noto Sans CJK KR", "ko-KR")),
        para(run("둘째 문단。", 16, "Noto Sans CJK KR", "ko-KR")),
    ], inset=6.0, face="Noto Sans CJK KR", size=16, kind="feature"))
    slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "turned.pptx"), slides)
    BOXES["turned"] = boxes


def forms_deck():
    slides, boxes = [], []
    pitch = SLIDE_W / len(FORM_FACES)
    for lang in FORM_LANGS:
        shapes = []
        for i, face in enumerate(FORM_FACES):
            x, w, h = 6 + i * pitch, pitch - 8, 520
            boxes.append({"slide": len(slides) + 1, "label": f"{face} {lang}", "face": face,
                          "lang": lang, "x": x, "y": 10, "w": w, "h": h, "size": FORM_SIZE})
            shapes.append(box(len(boxes), x, 10, w, h, "eaVert",
                              [para(run(FORMS, FORM_SIZE, face, lang))]))
        slides.append(slide(shapes))
    columns = [(face, FORMS) for face in CHINESE_NOTO] + [
        (face, EXTRA_FORMS) for face in CHINESE_NOTO + EXTRA_ONLY]
    pitch = SLIDE_W / len(columns)
    for lang in FORM_LANGS:
        shapes = []
        for i, (face, text) in enumerate(columns):
            x, w, h = 6 + i * pitch, pitch - 8, 520
            label = f"{face} {lang}" + (" extra" if text == EXTRA_FORMS else "")
            boxes.append({"slide": len(slides) + 1, "label": label, "face": face, "lang": lang,
                          "x": x, "y": 10, "w": w, "h": h, "size": FORM_SIZE, "text": text})
            shapes.append(box(len(boxes), x, 10, w, h, "eaVert",
                              [para(run(text, FORM_SIZE, face, lang))]))
        slides.append(slide(shapes))
    # One slide of the names boxes and the ellipsis boxes, in a Japanese run.
    columns = [(face, NAMES, None) for face in NAME_FACES] + [
        (face, ELLIPSIS, None) for face in ELLIPSIS_FACES] + [("Noto Sans SC", ELLIPSIS, "Calibri")]
    pitch = SLIDE_W / len(columns)
    shapes = []
    for i, (face, text, latin) in enumerate(columns):
        x, w, h = 6 + i * pitch, pitch - 8, 200 if text == ELLIPSIS else 520
        kind = "names" if text == NAMES else "ellipsis"
        label = f"{face} ja-JP {kind}" + (f" latin {latin}" if latin else "")
        boxes.append({"slide": len(slides) + 1, "label": label, "face": face, "lang": "ja-JP",
                      "x": x, "y": 10, "w": w, "h": h, "size": FORM_SIZE, "text": text,
                      **({"latin": latin} if latin else {})})
        shapes.append(box(len(boxes), x, 10, w, h, "eaVert",
                          [para(run(text, FORM_SIZE, face, "ja-JP", latin=latin))]))
    slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "forms.pptx"), slides)
    BOXES["forms"] = boxes


turned_deck()
forms_deck()
with open(os.path.join(OUT, "boxes.json"), "w") as f:
    json.dump({"forms_text": FORMS, **BOXES}, f, indent=1, ensure_ascii=False)
