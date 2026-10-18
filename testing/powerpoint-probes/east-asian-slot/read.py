"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz). Each deck whose render is in the out dir is read and written over its
entry in readings.json; the entries of decks not rendered this time are kept.

- residue: each mark's slot, from the font the PDF names for it: `L` the Latin slot's face (Noto
  Sans CJK KR, Yu Gothic), `E` the East Asian slot's (Noto Sans CJK JP), `o` and the font for
  another face. Marks are the characters at the odd positions of a line, between its ideographs;
  a line whose character count is not twice its marks plus one is recorded whole instead.
- langs, nolang: each quotation mark's slot, `L` Arial Unicode MS and `E` Noto Sans CJK JP.
- breaks, kinsoku, hangul, spaced, korean, glued: each box's lines as PowerPoint broke them, top to bottom, spaces left out; a mark
  hanging up to `HANG` pt past the box's right edge ends the line it hangs from.
- paragraph: each character of each box with the font the PDF names and its box's height in pt.
"""

import json
import os
import sys

import fitz

DECKS, OUT, DEST = sys.argv[1:4]
BOXES = json.load(open(os.path.join(DECKS, "boxes.json")))
# Noto names its 日 glyph by U+2F47 (⽇), the lowest code point its cmap maps to it.
SUN = {"日", "⽇"}
# The characters the breaks deck types, as the PDF names them: 日 as U+2F47 and the left single
# quotation mark as U+02BB, each the lowest code point Noto Sans CJK JP maps to the glyph.
NAMED = {chr(0x2F47): "日", chr(0x02BB): chr(0x2018)}


def rendered(deck):
    return os.path.exists(os.path.join(OUT, deck, "deck.pdf"))


def page(deck, slide):
    pages = json.load(open(os.path.join(OUT, deck, "reference.json")))["pages"]
    return fitz.open(os.path.join(OUT, deck, "deck.pdf"))[pages.index(slide)]


def chars(pg):
    out = []
    for b in pg.get_text("rawdict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                for c in s["chars"]:
                    if c["c"].strip():
                        out.append({"c": c["c"], "x": c["origin"][0], "y": c["origin"][1],
                                    "bbox": c["bbox"], "font": s["font"]})
    return out


def inside(found, bx, past=1.0):
    """The characters whose centre lies inside `bx`, or up to `past` pt past its right edge."""
    return [c for c in found
            if bx["x"] - 1 <= (c["bbox"][0] + c["bbox"][2]) / 2 <= bx["x"] + bx["w"] + past
            and bx["y"] - 1 <= (c["bbox"][1] + c["bbox"][3]) / 2 <= bx["y"] + bx["h"] + 1]


def pages_of(deck):
    cache = {}

    def get(slide):
        if slide not in cache:
            cache[slide] = chars(page(deck, slide))
        return cache[slide]
    return get


readings = json.load(open(DEST)) if os.path.exists(DEST) else {}


def residue_letter(font):
    squeezed = font.replace(" ", "").replace("-", "").lower()
    if "notosanscjkkr" in squeezed or "yugothic" in squeezed:
        return "L"
    if "notosanscjkjp" in squeezed:
        return "E"
    return "o " + font


if rendered("residue"):
    get = pages_of("residue")
    table = {}
    for bx in BOXES["residue"]:
        drawn = sorted(inside(get(bx["slide"]), bx), key=lambda c: c["x"])
        entry = table.setdefault(bx["label"], {"lang": bx["lang"], "latin": bx["latin"],
                                               "marks": {}, "unread": []})
        if len(drawn) != 2 * len(bx["marks"]) + 1:
            entry["unread"].append({"marks": bx["marks"],
                                    "drawn": [[c["c"], c["font"]] for c in drawn]})
            continue
        for mark, c in zip(bx["marks"], drawn[1::2]):
            entry["marks"][f"U+{ord(mark):04X}"] = residue_letter(c["font"])
    readings["residue"] = table


def quote_letter(font):
    squeezed = font.replace(" ", "").replace("-", "").lower()
    if "arialunicode" in squeezed:
        return "L"
    if "notosanscjk" in squeezed:
        return "E"
    return "o " + font


for deck in ("langs", "nolang"):
    if not rendered(deck):
        continue
    get = pages_of(deck)
    table = {}
    for bx in BOXES[deck]:
        drawn = sorted(inside(get(bx["slide"]), bx), key=lambda c: c["x"])
        middle = [c for c in drawn if c["c"] not in SUN]
        entry = table.setdefault(bx["label"], {
            "lang": bx["lang"], "alt_lang": bx["alt_lang"], "list_lang": bx["list_lang"],
            "paragraph_lang": bx["paragraph_lang"], "marks": {}})
        entry["marks"][f"U+{ord(bx['mark']):04X}"] = (
            quote_letter(middle[0]["font"]) if middle else None)
    readings[deck] = table


# Boxes stand at least 28 pt apart, so a mark of 20 pt hanging past one is no nearer the next.
HANG = 20.0


def lines_of(found):
    found = sorted(found, key=lambda c: (c["y"], c["x"]))
    lines = []
    for c in found:
        if lines and abs(lines[-1][0]["y"] - c["y"]) < 1.0:
            lines[-1].append(c)
        else:
            lines.append([c])
    return ["".join(NAMED.get(c["c"], c["c"]) for c in sorted(line, key=lambda c: c["x"]))
            for line in lines]


for deck in ("breaks", "kinsoku", "hangul", "spaced", "korean", "glued"):
    if not rendered(deck):
        continue
    get = pages_of(deck)
    out = []
    for bx in BOXES[deck]:
        out.append({"lang": bx["lang"], "context": bx["context"], "kind": bx["kind"],
                    "mark": bx["mark"], "text": bx["text"], "w": bx["w"],
                    "lines": lines_of(inside(get(bx["slide"]), bx, HANG))})
    readings[deck] = out

if rendered("paragraph"):
    get = pages_of("paragraph")
    out = {}
    for bx in BOXES["paragraph"]:
        drawn = sorted(inside(get(bx["slide"]), bx), key=lambda c: c["x"])
        out[bx["label"]] = [{"c": NAMED.get(c["c"], c["c"]), "font": c["font"],
                             "size": round(c["bbox"][3] - c["bbox"][1], 2)} for c in drawn]
    readings["paragraph"] = out

with open(DEST, "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
print("wrote", DEST)
