"""Writes the East Asian slot probe decks over kinsoku-strict.pptx's masters (its slides dropped).

- residue.pptx: every code point of 24EB-24FF, 2E80-2FFF and FE45-FE48 that Noto Sans CJK KR
  and JP both carry, `RESIDUE_LINE` to a line between ideographs, Noto Sans CJK KR in the Latin
  slot and Noto Sans CJK JP in the East Asian one, so the font the PDF names for a mark is its
  slot; the controls `CONTROLS` open the first line. One slide per run language
  (`RESIDUE_LANGS`), and once more under en-US with Yu Gothic in the Latin slot.
- langs.pptx: one box per mark of `QUOTES` between ideographs, Arial Unicode MS in the Latin
  slot and Noto Sans CJK JP in the East Asian one, for each case of `LANG_CASES`: the run stating
  a language or none, the body's list style, the paragraph's `defRPr` and the master stating one.
- nolang.pptx: the same boxes over masters and a presentation stating no language anywhere, for
  each case of `NOLANG_CASES`.
- breaks.pptx: for each mark of `BREAK_MARKS`, each context of `BREAK_CONTEXTS` and each run
  language of `BREAK_LANGS`, two boxes of `<before><mark><after>`: one as wide as the text
  through the mark plus `SLACK`, one as wide as the text before it plus `SLACK`. Widths are read
  from Arial Unicode MS (the Latin slot) and Noto Sans CJK JP (the East Asian slot), each mark
  measured in the slot the slot readings give it.

- kinsoku.pptx: the boxes of breaks.pptx for each mark of `kinsoku_marks`, between Latin
  letters and between ideographs, under each language of `KINSOKU_LANGS`.
- hangul.pptx: the boxes of breaks.pptx for each mark of `kinsoku_marks` plus the marks of
  `HANGUL_EXTRA`, in spaced Hangul (a mark after a space, a mark inside one long word, a sign after
  digits between Hangul words), under each language of `HANGUL_LANGS`.
- spaced.pptx: the same marks standing alone between two spaces after ideographs, after digits
  and after Latin letters, under each language of `HANGUL_LANGS`.
- korean.pptx: every other character the kinsoku tables name, with `₩ ￦ £`, alone between two
  spaces after spaced Hangul under `ko-KR`.
- glued.pptx: the unit and currency signs after a space with the word after them touching,
  after ideographs, digits and Latin letters, under the four languages of `HANGUL_LANGS`.
- paragraph.pptx: a box per case of `PARAGRAPH_CASES`, a paragraph's `defRPr` stating size,
  weight, typeface or language, beside the body's list style and the run's own.

Usage: python3 -I make_decks.py <out dir> [deck names]
Writes <out dir>/residue.pptx, langs.pptx, nolang.pptx, breaks.pptx, kinsoku.pptx,
hangul.pptx, spaced.pptx, korean.pptx, glued.pptx, paragraph.pptx and boxes.json.
"""

import json
import os
import re
import sys
import unicodedata
import zipfile

from fontTools.ttLib import TTCollection, TTFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding kinsoku-strict.pptx, whose masters the decks are written over.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/kinsoku-strict.pptx"
OUT = sys.argv[1]
EMU_PER_PT = 12700
SLIDE_W, SLIDE_H = 720, 540
NOTO_CJK = os.path.expanduser("~/Library/Fonts/NotoSansCJK.ttc")
ARIAL_UNICODE = "/Library/Fonts/Arial Unicode.ttf"
BOXES_FILE = os.path.join(OUT, "boxes.json")
# The boxes of the decks not written this time stay, so a deck read later still finds its own.
BOXES = json.load(open(BOXES_FILE)) if os.path.exists(BOXES_FILE) else {}


def esc(t):
    return t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def rpr(size, latin, ea, lang=None, alt_lang=None):
    attrs = (f' lang="{lang}"' if lang else "") + (f' altLang="{alt_lang}"' if alt_lang else "")
    return (
        f'<a:rPr{attrs} sz="{int(size * 100)}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="{latin}"/><a:ea typeface="{ea}"/></a:rPr>'
    )


def run(text, size, latin, ea, lang=None, alt_lang=None):
    return f"<a:r>{rpr(size, latin, ea, lang, alt_lang)}<a:t>{esc(text)}</a:t></a:r>"


def para(*runs, ppr="<a:pPr><a:buNone/></a:pPr>"):
    return f"<a:p>{ppr}{''.join(runs)}</a:p>"


def box(i, x, y, w, h, paras, lst=""):
    e = lambda v: int(round(v * EMU_PER_PT))  # noqa: E731
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="probe {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t">'
        f"<a:noAutofit/></a:bodyPr><a:lstStyle>{lst}</a:lstStyle>{''.join(paras)}</p:txBody></p:sp>"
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


def noto(name):
    return next(f for f in TTCollection(NOTO_CJK, lazy=True).fonts
                if f["name"].getDebugName(1) == name)


# ── residue ──

# Marks of known slot opening the first line of every slide: ① and ■ (East Asian), ← and ¶
# (Latin), 日 (East Asian).
CONTROLS = "①■←¶"
RESIDUE_RANGES = [(0x24EB, 0x24FF), (0x2E80, 0x2FFF), (0xFE45, 0xFE48)]
RESIDUE_LINE = 25
RESIDUE_SIZE = 12
RESIDUE_LANGS = ["en-US", "ko-KR", "ja-JP"]


def residue_marks():
    kr, jp = noto("Noto Sans CJK KR").getBestCmap(), noto("Noto Sans CJK JP").getBestCmap()
    return "".join(chr(cp) for lo, hi in RESIDUE_RANGES for cp in range(lo, hi + 1)
                   if cp in kr and cp in jp)


def residue_deck():
    slides, boxes = [], []
    marks = CONTROLS + residue_marks()
    lines = [marks[i:i + RESIDUE_LINE] for i in range(0, len(marks), RESIDUE_LINE)]
    variants = [(lang, "Noto Sans CJK KR") for lang in RESIDUE_LANGS] + [("en-US", "Yu Gothic")]
    for lang, latin in variants:
        shapes = []
        for k, chunk in enumerate(lines):
            x, y, w, h = 6, 6 + k * 20, 708, 18
            boxes.append({"slide": len(slides) + 1, "label": f"{lang} latin {latin}", "lang": lang,
                          "latin": latin, "marks": chunk, "x": x, "y": y, "w": w, "h": h})
            shapes.append(box(len(boxes), x, y, w, h, [para(run(
                "日" + "日".join(chunk) + "日", RESIDUE_SIZE, latin, "Noto Sans CJK JP", lang))]))
        slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "residue.pptx"), slides)
    BOXES["residue"] = boxes


# ── langs and nolang ──

# The six quotation marks the slot readings move with the language, and a control of each slot.
QUOTES = "‘’‚“”„①←"
QUOTE_SIZE = 14
QUOTE_LATIN, QUOTE_EA = "Arial Unicode MS", "Noto Sans CJK JP"


def lst_lang(lang):
    return f'<a:lvl1pPr><a:defRPr lang="{lang}"/></a:lvl1pPr>'


# (label, run lang, run altLang, list style lang, paragraph defRPr lang). The base deck's master
# (`otherStyle`) and presentation (`defaultTextStyle`) state `en-US`.
LANG_CASES = [
    ("run ko-KR", "ko-KR", None, None, None),
    ("run en-US", "en-US", None, None, None),
    ("run none", None, None, None, None),
    ("run none, list style ko-KR", None, None, "ko-KR", None),
    ("run none, list style ja-JP", None, None, "ja-JP", None),
    ("run none, list style zh-CN", None, None, "zh-CN", None),
    ("run en-US, list style ko-KR", "en-US", None, "ko-KR", None),
    ("run none, paragraph defRPr ko-KR", None, None, None, "ko-KR"),
    ("run none, altLang ko-KR", None, "ko-KR", None, None),
]
# The same over masters and a presentation stating no language.
NOLANG_CASES = [
    ("run none", None, None, None, None),
    ("run none, altLang ko-KR", None, "ko-KR", None, None),
    ("run none, altLang en-US", None, "en-US", None, None),
    ("run none, list style ko-KR", None, None, "ko-KR", None),
    ("run none, list style en-US", None, None, "en-US", None),
    ("run en-US", "en-US", None, None, None),
    ("run ko-KR", "ko-KR", None, None, None),
]


def quote_slides(cases, deck):
    slides, boxes, shapes = [], [], []
    for row, (label, lang, alt, lst, ppr_lang) in enumerate(cases):
        ppr = "<a:pPr><a:buNone/>" + (f'<a:defRPr lang="{ppr_lang}"/>' if ppr_lang else "") + "</a:pPr>"
        for col, mark in enumerate(QUOTES):
            x, y, w, h = 10 + col * 88, 10 + row * 50, 80, 30
            boxes.append({"slide": 1, "label": label, "lang": lang, "alt_lang": alt,
                          "list_lang": lst, "paragraph_lang": ppr_lang, "mark": mark,
                          "x": x, "y": y, "w": w, "h": h})
            shapes.append(box(len(boxes), x, y, w, h, [para(run(
                f"日{mark}日", QUOTE_SIZE, QUOTE_LATIN, QUOTE_EA, lang, alt), ppr=ppr)],
                lst=lst_lang(lst) if lst else ""))
    slides.append(slide(shapes))
    BOXES[deck] = boxes
    return slides


def langs_deck():
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "langs.pptx"),
               quote_slides(LANG_CASES, "langs"))


def without_lang(base):
    """The base deck's presentation, masters and layouts with every `lang` attribute removed."""
    replace = {}
    with zipfile.ZipFile(base) as z:
        for name in z.namelist():
            if re.match(r"ppt/(presentation|slideMasters/slideMaster\d+|slideLayouts/slideLayout\d+"
                        r"|notesMasters/notesMaster\d+|handoutMasters/handoutMaster\d+)\.xml$", name):
                xml = z.read(name).decode("utf-8")
                replace[name] = re.sub(r'\s(?:lang|altLang)="[^"]*"', "", xml).encode("utf-8")
    base.seek(0)
    return replace


def nolang_deck():
    base = deck_at(FIXTURES_COMMIT, BASE)
    replace = without_lang(base)
    write_deck(base, os.path.join(OUT, "nolang.pptx"), quote_slides(NOLANG_CASES, "nolang"),
               replace=replace)


# ── breaks ──

# The marks the slot readings put in the East Asian slot, the Latin-slot marks beside them, the
# quotation marks, and CJK punctuation whose kinsoku class is known.
BREAK_MARKS = (
    "§°±×÷™‼⁉↔①⑴⒈⓫■□▲○●◎★☆♪✓➡⸺⺀⽇⿰︐︰﹁﹅￠￡￥￨\U0001F200"
    "¶·←→※℃−α"
    "‘’“”"
    "、「」"
)
# (label, text before the mark, text after it).
BREAK_CONTEXTS = [
    ("latin", "xx aaaa", "bbbb"),
    ("digits", "xx 1234", "5678"),
    ("ideographs", "日日日日", "日日日日"),
]
BREAK_LANGS = ["en-US", "ja-JP", "zh-CN", "ko-KR"]
BREAK_SIZE = 20
SLACK = 1.0
BREAK_LATIN, BREAK_EA = "Arial Unicode MS", "Noto Sans CJK JP"

# The code points PowerPoint draws in the East Asian slot outside the East Asian blocks
# (`EAST_ASIAN_SYMBOLS` in slideglance-font's script.rs) and the quotation marks it draws there
# under an East Asian language.
EA_SYMBOLS = [(0x00A7, 0x00A8), (0x00B0, 0x00B1), (0x00B4, 0x00B4), (0x00D7, 0x00D7),
              (0x00F7, 0x00F7), (0x203C, 0x203C), (0x2047, 0x2049), (0x2122, 0x2122),
              (0x2194, 0x2199), (0x2460, 0x24FF), (0x25A0, 0x27BF), (0x2E3A, 0x2E3B),
              (0x2E80, 0x2FFF), (0xFE10, 0xFE1F), (0xFE30, 0xFE4F), (0xFFE0, 0xFFEE),
              (0x1F200, 0x1F2FF)]
EA_BLOCKS = [(0x1100, 0x11FF), (0x3000, 0x9FFF), (0xA960, 0xA97F), (0xAC00, 0xD7FF),
             (0xF900, 0xFAFF), (0xFF00, 0xFFEF), (0x20000, 0x2A6DF)]


def in_east_asian_slot(ch, lang):
    cp = ord(ch)
    if ch in "‘’‚“”„" and lang != "en-US":
        return True
    return any(lo <= cp <= hi for lo, hi in EA_SYMBOLS + EA_BLOCKS)


class Widths:
    def __init__(self, ea=BREAK_EA):
        self.latin = TTFont(ARIAL_UNICODE, lazy=True)
        # One face in both slots when `ea` names Arial Unicode MS: a width then needs no slot.
        self.ea = self.latin if ea == BREAK_LATIN else noto(ea)

    def carries(self, text):
        cmap = self.latin.getBestCmap()
        return all(ord(ch) in cmap or ord(ch) in self.ea.getBestCmap() for ch in text)

    def of(self, text, lang):
        total = 0.0
        for ch in text:
            font = self.ea if in_east_asian_slot(ch, lang) else self.latin
            if ord(ch) not in font.getBestCmap():
                # A mark the slot's face lacks is drawn in the other.
                font = self.latin if font is self.ea else self.ea
            glyph = font.getBestCmap()[ord(ch)]
            total += font["hmtx"][glyph][0] / font["head"].unitsPerEm * BREAK_SIZE
        return total


def kinsoku_marks(cmap=None):
    """The vertical, compatibility and small forms Noto Sans CJK JP (or the face whose `cmap` is
    given) carries, and the signs beside them that the kinsoku sets list."""
    jp = cmap if cmap is not None else noto(BREAK_EA).getBestCmap()
    forms = [chr(cp) for lo, hi in ((0xFE10, 0xFE19), (0xFE30, 0xFE4F), (0xFE50, 0xFE6B))
             for cp in range(lo, hi + 1)
             if cp in jp and unicodedata.category(chr(cp))[0] not in "CZM"]
    return "".join(forms) + KINSOKU_SIGNS


# The signs the kinsoku sets list at either end, beside the forms.
KINSOKU_SIGNS = "°℃℉￠￡￥¢£¥%％‰′″$＄"
KINSOKU_LANGS = ["en-US", "ja-JP", "zh-CN", "zh-TW"]


def breaks_deck(name="breaks", marks=BREAK_MARKS, contexts=BREAK_CONTEXTS, langs=BREAK_LANGS,
                ea=BREAK_EA, cols=4, stride=178):
    widths = Widths(ea)
    slides, boxes, shapes = [], [], []
    per_slide = cols * 4
    ppr = '<a:pPr eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:buNone/></a:pPr>'
    for lang in langs:
        for mark in marks:
            if not widths.carries(mark):
                continue
            for context, before, after in contexts:
                text = before + mark + after
                for kind, fitted in (("through", before + mark), ("before", before)):
                    k = len(shapes)
                    x, y = 8 + (k % cols) * stride, 8 + (k // cols) * 132
                    w, h = widths.of(fitted, lang) + SLACK, 120
                    boxes.append({"slide": len(slides) + 1, "label": f"{lang} {context} {kind}",
                                  "lang": lang, "context": context, "kind": kind, "mark": mark,
                                  "text": text, "x": x, "y": y, "w": round(w, 3), "h": h})
                    shapes.append(box(len(boxes), x, y, w, h, [para(run(
                        text, BREAK_SIZE, BREAK_LATIN, ea, lang), ppr=ppr)]))
                    if len(shapes) == per_slide:
                        slides.append(slide(shapes))
                        shapes = []
    if shapes:
        slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, f"{name}.pptx"), slides)
    BOXES[name] = boxes


def kinsoku_deck():
    breaks_deck("kinsoku", kinsoku_marks(), [BREAK_CONTEXTS[0], BREAK_CONTEXTS[2]], KINSOKU_LANGS)


# (label, text before the mark, text after it) with Hangul between the spaces: the mark touches
# the words either side, stands alone between two spaces, stands inside one long word, and follows
# digits between Hangul words. Boxes stand 236 pt apart: the long word is 180 pt wide.
HANGUL_CONTEXTS = [
    ("hangul-attached", "가나다 라마바", "사아 자차"),
    ("hangul-spaced", "가나다 라마바 ", " 사아 자차"),
    ("hangul-word", "가나다라마바사아", "자차카타파하"),
    ("hangul-digits", "가나다 1234", "5678 라마"),
]
HANGUL_LANGS = ["ko-KR", "ja-JP", "zh-CN", "zh-TW"]
# Marks beside the forms: the quotation marks, brackets and punctuation of the kinsoku sets.
HANGUL_EXTRA = "‘’“”、。「」『』（）［］！？：；，．…·ー々"


def hangul_deck():
    # Arial Unicode MS in both slots: the machine this was read on had no Noto Sans CJK installed,
    # and Arial Unicode MS carries Hangul, the ideographs and the forms below.
    breaks_deck("hangul",
                kinsoku_marks(TTFont(ARIAL_UNICODE, lazy=True).getBestCmap()) + HANGUL_EXTRA, HANGUL_CONTEXTS, HANGUL_LANGS,
                ea=BREAK_LATIN, cols=3, stride=236)


# The mark between two spaces, after the three kinds of text a line holds besides Hangul.
SPACED_CONTEXTS = [
    ("spaced-ideographs", "日日日 日日日 ", " 日日 日日"),
    ("spaced-digits", "日日日 60 ", " 日日 日日"),
    ("spaced-latin", "xx aaaa ", " bbbb 日日"),
]


def spaced_deck():
    breaks_deck("spaced",
                kinsoku_marks(TTFont(ARIAL_UNICODE, lazy=True).getBestCmap()) + HANGUL_EXTRA,
                SPACED_CONTEXTS, HANGUL_LANGS, ea=BREAK_LATIN, cols=3, stride=236)


# A sign after a space with the next word touching it, where `spaced` has a space on both sides.
GLUED_CONTEXTS = [
    ("glued-ideographs", "日日日 日日日 ", "日日 日日"),
    ("glued-digits", "日日日 60 ", "日日 日日"),
    ("glued-latin", "xx aaaa ", "bbbb 日日"),
]


def glued_deck():
    breaks_deck("glued", "%％℃°‰$＄￡￥￦₩", GLUED_CONTEXTS, HANGUL_LANGS, ea=BREAK_LATIN,
                cols=3, stride=236)


# The characters of slideglance-font's kinsoku tables (`predicates.rs`) the decks above do not
# hold, with the won and pound signs.
KOREAN_MARKS = ")]}〉》】〕｝〗〙〛｠⟩｣>＞›〞＂＇｀.,!?;:｡､∶・･‥⋯‧•–—―‖╴｜～¨ˇˉ゛゜ﾞﾟゝゞヽヾ〻〳〴〵〃" \
    "ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶｧｨｩｪｫｬｭｮｯｰ([{〈《【〔｛〖〘〚｟⟨｢〝‵#＃\\€₽₹₩￦£"


def korean_deck():
    breaks_deck("korean", KOREAN_MARKS, [HANGUL_CONTEXTS[1]], ["ko-KR"], ea=BREAK_LATIN,
                cols=3, stride=236)


# ── paragraph ──

# Which of a paragraph's `a:pPr/a:defRPr` properties PowerPoint gives a run stating none, and
# where it stands against the body's list style: (label, paragraph defRPr attributes and
# children, list style defRPr attributes, run attributes). Each box holds `日‘日“日` and `Ab`.
PARAGRAPH_CASES = [
    ("size and bold", 'sz="3200" b="1"', "", ""),
    ("typeface", '', "", "", '<a:latin typeface="Times New Roman"/>'),
    ("lang ko-KR over list style en-US", 'lang="ko-KR"', 'lang="en-US"', ""),
    ("lang en-US over list style ko-KR", 'lang="en-US"', 'lang="ko-KR"', ""),
    ("size over list style size", 'sz="3200"', 'sz="1000"', ""),
    ("run size over paragraph size", 'sz="3200"', "", 'sz="1000"'),
]


def paragraph_deck():
    boxes, shapes = [], []
    for i, case in enumerate(PARAGRAPH_CASES):
        label, ppr_attrs, lst_attrs, run_attrs = case[:4]
        child = case[4] if len(case) > 4 else ""
        x, y, w, h = 20, 20 + i * 80, 600, 70
        lst = f"<a:lvl1pPr><a:defRPr {lst_attrs}/></a:lvl1pPr>" if lst_attrs else ""
        ppr = f"<a:pPr><a:buNone/><a:defRPr {ppr_attrs}>{child}</a:defRPr></a:pPr>"
        rpr_ = (f'<a:rPr {run_attrs}><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
                f'<a:ea typeface="{QUOTE_EA}"/></a:rPr>')
        if not child:
            rpr_ = rpr_.replace("</a:solidFill>", f'</a:solidFill><a:latin typeface="{QUOTE_LATIN}"/>')
        boxes.append({"slide": 1, "label": label, "x": x, "y": y, "w": w, "h": h})
        shapes.append(box(len(boxes), x, y, w, h,
                          [f"<a:p>{ppr}<a:r>{rpr_}<a:t>日‘日“日 Ab</a:t></a:r></a:p>"], lst=lst))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "paragraph.pptx"), [slide(shapes)])
    BOXES["paragraph"] = boxes


DECKS = {"residue": residue_deck, "langs": langs_deck, "nolang": nolang_deck,
         "breaks": breaks_deck, "kinsoku": kinsoku_deck, "hangul": hangul_deck, "spaced": spaced_deck, "korean": korean_deck, "glued": glued_deck,
         "paragraph": paragraph_deck}
for wanted in sys.argv[2:] or DECKS:
    DECKS[wanted]()
with open(BOXES_FILE, "w") as f:
    json.dump(BOXES, f, indent=1, ensure_ascii=False)
