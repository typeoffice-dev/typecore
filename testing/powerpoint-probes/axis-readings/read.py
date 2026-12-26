"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz). Per slide: the plot area (the magenta fill), every straight stroke as
`[colour, orientation, position, from, to, width]` and every text span with its colour, all in
pt from the chart frame's top-left (36 pt in on the page).
"""

import json
import os
import sys

import fitz

DECKS, OUT, DEST = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))
FRAME_PT = 36.0
PLOT = (1.0, 0.0, 1.0)
NAMES = {(0.0, 0.0, 0.0): "black", (0.5, 0.5, 0.5): "grey", (0.0, 0.63, 0.0): "green"}


def pt(v):
    return round(v - FRAME_PT, 2)


def name(colour):
    key = tuple(round(c, 2) for c in colour)
    return NAMES.get(key, "#" + "".join(f"{round(c * 255):02X}" for c in colour))


def segments(page):
    out = []
    for d in page.get_drawings():
        colour = d.get("color")
        if colour is None or d["type"] not in ("s", "fs"):
            continue
        for item in d["items"]:
            if item[0] == "l":
                p, q = item[1], item[2]
                if abs(p.x - q.x) < 0.01:
                    out.append([name(colour), "v", pt(p.x), pt(min(p.y, q.y)), pt(max(p.y, q.y)), round(d["width"], 2)])
                elif abs(p.y - q.y) < 0.01:
                    out.append([name(colour), "h", pt(p.y), pt(min(p.x, q.x)), pt(max(p.x, q.x)), round(d["width"], 2)])
    return sorted(out)


def plot_box(page):
    for d in page.get_drawings():
        fill = d.get("fill")
        if fill and all(abs(a - b) < 0.01 for a, b in zip(fill, PLOT)):
            r = d["rect"]
            return [pt(r.x0), pt(r.y0), pt(r.x1), pt(r.y1)]
    return None


def spans(page):
    out = []
    for b in page.get_text("dict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                if s["text"].strip():
                    c = s["color"]
                    rgb = ((c >> 16) & 255, (c >> 8) & 255, c & 255)
                    bbox = s["bbox"]
                    out.append({"text": s["text"], "colour": "#%02X%02X%02X" % rgb, "size": round(s["size"], 2),
                                "x0": pt(bbox[0]), "x1": pt(bbox[2]), "y0": pt(bbox[1]), "y1": pt(bbox[3]),
                                "base": pt(s["origin"][1]),
                                "dir": [round(v, 2) for v in line["dir"]]})
    return out


readings = json.load(open(DEST)) if os.path.exists(DEST) else {}
for deck in CASES:
    path = os.path.join(OUT, deck, "deck.pdf")
    if not os.path.exists(path):
        continue
    doc = fitz.open(path)
    readings[deck] = [{"case": CASES[deck][i], "plot": plot_box(doc[i]), "strokes": segments(doc[i]),
                       "spans": spans(doc[i])} for i in range(len(doc))]
with open(DEST, "w") as f:
    json.dump(readings, f, indent=1)
