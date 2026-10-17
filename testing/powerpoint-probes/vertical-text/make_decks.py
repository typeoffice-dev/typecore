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
  one slide of `NAMES` boxes and `ELLIPSIS` boxes in a Japanese run; then `TURNED_MARKS` boxes,
  one slide per run language.
- slots.pptx: one box per mark of `SLOT_MARKS`, Arial Unicode MS in the Latin slot, one slide
  per run language and variant (`SLOT_LANGS`, `SLOT_VARIANTS`).
- sweep.pptx: every mark of `sweep_marks`, in `eaVert` columns and lying lines.
- bullets.pptx: character bullets `BULLETS` beside a run naming Arial Unicode MS and Noto Sans
  CJK JP, under en-US and ja-JP.
- cells.pptx: `eaVert` boxes of `CELL_TEXT` under en-US, the Latin slot naming each of
  `CELL_FACES`.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/turned.pptx, forms.pptx, slots.pptx, sweep.pptx, bullets.pptx, cells.pptx and
boxes.json.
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

# The characters outside the East Asian ranges a variable Noto face's `vert` lookups substitute as
# PowerPoint reads them, each between ideographs in a box per face and run language, the face in
# both slots: ˇ and ˫ substitute combining marks of no advance, the others glyphs of the same
# advance. Variable faces of all four scripts and static faces beside them.
TURNED_MARKS = "日ˇ日˫日―日⋯日⎱日￣日\U0001F200日"
TURNED_FACES_V = [
    "Noto Sans KR", "Noto Sans JP", "Noto Sans SC", "Noto Sans TC", "Noto Serif KR",
    "Noto Serif SC", "Source Han Sans VF", "Noto Sans CJK KR", "Noto Sans CJK JP",
    "Noto Sans CJK SC", "Noto Sans CJK TC", "Malgun Gothic", "Microsoft YaHei", "MS Gothic",
]
TURNED_LANGS = ["en-US", "ko-KR", "ja-JP", "zh-CN", "zh-TW"]
# Which slot draws a mark: Arial Unicode MS in the Latin slot (it carries every mark, so a mark the
# East Asian face draws was given to that slot, not fallen back to it) and an East Asian face in
# the other, one box per mark, between ideographs and between Latin letters, lying (`horz`) and
# standing (`eaVert`), one slide per (run language, variant). The marks: ASCII and Latin-1
# punctuation, the General Punctuation marks, letterlike symbols, arrows, mathematical operators,
# enclosed alphanumerics, box drawing, shapes, Greek, Cyrillic, spacing modifiers, CJK radicals,
# the vertical, compatibility and small forms, the fullwidth signs and East Asian controls.
SLOT_MARKS = (
    "\"'(),.:;?!-~"
    "¡§¨°±´¶·×÷«»é"
    "‐–—―‖‘’‚“”„†‡•"
    "‥…‧‰′″‵‹›※‼‾"
    "℃№™ÅⅠⅰ"
    "←↑→↓↔⇒⇔"
    "∀∂∃∇∈∑−√∞∠∧∩∫∴"
    "∵≒≠≡≦≪⊂⊥⋯⌒⎱"
    "①⑴⒈─│┌■□▲△◆○◎●"
    "★☆♀♂♪"
    "αΩДяˇ˘˙˫"
    "⺀⽇⿰︐︰﹁﹐﹑"
    "￠￡￢￣￤￥￦￨\U0001F200"
    "、「・㈠！～"
)
SLOT_LATIN = "Arial Unicode MS"
SLOT_EA = "Noto Sans CJK JP"
# (label, lang, altLang): no East Asian language, each of the four, and an East Asian language
# named by altLang alone.
SLOT_LANGS = [
    ("en-US", "en-US", None), ("ko-KR", "ko-KR", None), ("ja-JP", "ja-JP", None),
    ("zh-CN", "zh-CN", None), ("zh-TW", "zh-TW", None), ("en-US altLang ko-KR", "en-US", "ko-KR"),
]
# (variant, vert, context, East Asian face): each mark between ideographs or between Latin
# letters; the last with Malgun Gothic, whose cmap is narrower than Noto's.
SLOT_VARIANTS = [
    ("horz ideographs", "horz", "日{}日", SLOT_EA),
    ("horz latin", "horz", "a{}a", SLOT_EA),
    ("eaVert ideographs", "eaVert", "日{}日", SLOT_EA),
    ("eaVert latin", "eaVert", "a{}a", SLOT_EA),
    ("horz ideographs malgun", "horz", "日{}日", "Malgun Gothic"),
]
SLOT_SIZE = 14

BOXES = {}


def esc(t):
    return t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def run(text, size, face, lang, latin=None, alt_lang=None):
    alt = f' altLang="{alt_lang}"' if alt_lang else ""
    return (
        f'<a:r><a:rPr lang="{lang}"{alt} sz="{int(size * 100)}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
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
    # The turned marks, one slide per run language.
    pitch = SLIDE_W / len(TURNED_FACES_V)
    for lang in TURNED_LANGS:
        shapes = []
        for i, face in enumerate(TURNED_FACES_V):
            x, w, h = 6 + i * pitch, pitch - 8, 520
            boxes.append({"slide": len(slides) + 1, "label": f"{face} {lang} turned", "face": face,
                          "lang": lang, "x": x, "y": 10, "w": w, "h": h, "size": FORM_SIZE,
                          "text": TURNED_MARKS, "advances": True})
            shapes.append(box(len(boxes), x, 10, w, h, "eaVert",
                              [para(run(TURNED_MARKS, FORM_SIZE, face, lang))]))
        slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "forms.pptx"), slides)
    BOXES["forms"] = boxes


def slots_deck():
    """One box per SLOT_MARKS mark on a grid, one slide per (language, variant)."""
    slides, boxes = [], []
    cols = 14
    for label, lang, alt in SLOT_LANGS:
        for variant, vert, context, ea in SLOT_VARIANTS:
            shapes = []
            for i, mark in enumerate(SLOT_MARKS):
                if vert == "horz":
                    w, h = SLIDE_W / cols - 6, 24
                    x, y = 4 + (i % cols) * (SLIDE_W / cols), 6 + (i // cols) * 30
                else:
                    w, h = 30, 60
                    x, y = 4 + (i % 22) * (SLIDE_W / 22), 6 + (i // 22) * 66
                boxes.append({"slide": len(slides) + 1, "label": f"{label} {variant}", "lang": lang,
                              "alt_lang": alt, "variant": variant, "vert": vert, "ea": ea,
                              "mark": mark, "context": context, "x": x, "y": y, "w": w, "h": h,
                              "size": SLOT_SIZE})
                shapes.append(box(len(boxes), x, y, w, h, vert, [para(run(
                    context.format(mark), SLOT_SIZE, ea, lang, latin=SLOT_LATIN, alt_lang=alt))]))
            slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "slots.pptx"), slides)
    BOXES["slots"] = boxes


def sweep_marks(latin_file):
    """The code points Noto Sans CJK JP and the face of `latin_file` both map, outside the
    ideographs, Hangul, the Private Use Area and the supplementary planes, that are neither
    controls, format characters, separators nor combining marks."""
    import unicodedata

    from fontTools.ttLib import TTCollection, TTFont

    latin = TTFont(latin_file, lazy=True).getBestCmap()
    noto = next(f for f in TTCollection(os.path.expanduser("~/Library/Fonts/NotoSansCJK.ttc"),
                                        lazy=True).fonts
                if f["name"].getDebugName(1) == "Noto Sans CJK JP").getBestCmap()
    out = []
    for cp in sorted(latin):
        if cp not in noto or cp > 0xFFFF or 0x1100 <= cp <= 0x11FF or 0x3400 <= cp <= 0x9FFF:
            continue
        if 0xAC00 <= cp <= 0xD7A3 or 0xE000 <= cp <= 0xFAFF:
            continue
        if unicodedata.category(chr(cp))[0] not in "CZM":
            out.append(chr(cp))
    return "".join(out)


# The sweep: every mark of `sweep_marks`, SWEEP_COLUMN to an `eaVert` column between ideographs,
# under each run language, Arial Unicode MS in the Latin slot; and lying in single lines under
# en-US and ja-JP; and under ja-JP with Times New Roman in the Latin slot (its own marks), lying
# and standing.
SWEEP_COLUMN = 20
SWEEP_LINE = 25
SWEEP_SIZE = 12
ARIAL_UNICODE = "/Library/Fonts/Arial Unicode.ttf"
TIMES = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts/times.ttf"


def sweep_deck():
    slides, boxes = [], []
    marks = sweep_marks(ARIAL_UNICODE)
    times_marks = sweep_marks(TIMES)

    def pages(text, per_box, per_slide, place, vert, lang, latin, label):
        chunks = [text[i:i + per_box] for i in range(0, len(text), per_box)]
        for start in range(0, len(chunks), per_slide):
            shapes = []
            for k, chunk in enumerate(chunks[start:start + per_slide]):
                x, y, w, h = place(k)
                boxes.append({"slide": len(slides) + 1, "label": label, "lang": lang, "vert": vert,
                              "latin": latin, "marks": chunk, "x": x, "y": y, "w": w, "h": h,
                              "size": SWEEP_SIZE})
                shapes.append(box(len(boxes), x, y, w, h, vert, [para(run(
                    "日" + "日".join(chunk) + "日", SWEEP_SIZE, SLOT_EA, lang, latin=latin))]))
            slides.append(slide(shapes))

    column = lambda k: (6 + k * 20, 8, 18, 524)  # noqa: E731
    line = lambda k: (6, 6 + k * 24, 708, 20)  # noqa: E731
    for lang in TURNED_LANGS:
        pages(marks, SWEEP_COLUMN, 35, column, "eaVert", lang, SLOT_LATIN, f"{lang} eaVert")
    for lang in ("en-US", "ja-JP"):
        pages(marks, SWEEP_LINE, 22, line, "horz", lang, SLOT_LATIN, f"{lang} horz")
    pages(times_marks, SWEEP_LINE, 22, line, "horz", "ja-JP", "Times New Roman",
          "ja-JP horz Times New Roman")
    pages(times_marks, SWEEP_COLUMN, 35, column, "eaVert", "ja-JP", "Times New Roman",
          "ja-JP eaVert Times New Roman")
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "sweep.pptx"), slides)
    BOXES["sweep"] = boxes


# Which face draws a character bullet whose character the East Asian slot draws in a run: with
# a `buFont` (a symbol face, a Latin face) and without, under en-US and ja-JP.
BULLETS = [("Wingdings", "§"), ("Arial", "§"), ("Arial", "■"), (None, "§"), (None, "■")]


def bullets_deck():
    boxes, shapes = [], []
    for row, lang in enumerate(("en-US", "ja-JP")):
        for col, (font, char) in enumerate(BULLETS):
            x, y, w, h = 10 + col * 140, 20 + row * 120, 130, 60
            boxes.append({"slide": 1, "label": f"{lang} {font} {char}", "lang": lang,
                          "bullet_font": font, "char": char, "x": x, "y": y, "w": w, "h": h})
            bu = (f'<a:buFont typeface="{font}"/>' if font else "") + f'<a:buChar char="{char}"/>'
            ppr = f'<a:pPr marL="342900" indent="-342900">{bu}</a:pPr>'
            paras = [f"<a:p>{ppr}{run('x', 24, SLOT_EA, lang, latin=SLOT_LATIN)}</a:p>"]
            shapes.append(box(len(boxes), x, y, w, h, "horz", paras))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "bullets.pptx"), [slide(shapes)])
    BOXES["bullets"] = boxes


# The cell an upright body gives `“` and `’` drawn from the Latin face (under en-US): Latin faces
# with no `vmtx` whose typographic and `hhea` extents differ.
CELL_FACES = ["Arial", "Calibri", "Times New Roman", "Verdana", "Arial Unicode MS"]
CELL_TEXT = "日“日’日"


def cells_deck():
    boxes, shapes = [], []
    for i, face in enumerate(CELL_FACES):
        x, w, h = 20 + i * 60, 40, 300
        boxes.append({"slide": 1, "label": f"en-US {face}", "face": face, "x": x, "y": 20,
                      "w": w, "h": h, "size": FORM_SIZE, "text": CELL_TEXT})
        shapes.append(box(len(boxes), x, 20, w, h, "eaVert",
                          [para(run(CELL_TEXT, FORM_SIZE, SLOT_EA, "en-US", latin=face))]))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "cells.pptx"), [slide(shapes)])
    BOXES["cells"] = boxes


turned_deck()
forms_deck()
slots_deck()
sweep_deck()
bullets_deck()
cells_deck()
with open(os.path.join(OUT, "boxes.json"), "w") as f:
    json.dump({"forms_text": FORMS, **BOXES}, f, indent=1, ensure_ascii=False)
