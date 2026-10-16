"""Reads what PowerPoint drew for the decks of make_decks.py.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz). Each slide's plot area, chart title and axis title boxes are read from the
PDF's filled rectangles in the colours make_decks.py gave them, and its text from the PDF's
spans; every length is in px at 96 dpi from the chart frame's top-left.
"""

import json
import os
import sys

import fitz

DECKS, OUT, DEST = sys.argv[1:4]
SLIDES = json.load(open(os.path.join(DECKS, "slides.json")))
# The frame's top-left on the page, pt (make_decks.FRAME).
FRAME_PT = 36.0
COLOURS = {"plot": (1.0, 0.0, 1.0), "title": (0.0, 1.0, 0.0), "bottom": (0.0, 1.0, 1.0), "left": (1.0, 1.0, 0.0)}


def px(v):
    return round((v - FRAME_PT) * 4.0 / 3.0, 2)


def boxes(pg):
    found = {}
    for d in pg.get_drawings():
        colour = d.get("fill")
        if not colour:
            continue
        for name, want in COLOURS.items():
            if all(abs(a - b) < 0.01 for a, b in zip(colour, want)):
                r = d["rect"]
                found[name] = {"x": px(r.x0), "y": px(r.y0), "w": round(r.width * 4 / 3, 2), "h": round(r.height * 4 / 3, 2)}
    return found


def spans(pg):
    out = []
    for b in pg.get_text("dict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                if s["text"].strip():
                    out.append({
                        "text": s["text"],
                        "x": px(s["origin"][0]),
                        "y": px(s["origin"][1]),
                        "size": round(s["size"], 2),
                        "font": s["font"],
                        "dir": [round(v, 3) for v in line["dir"]],
                    })
    return out


readings = json.load(open(DEST)) if os.path.exists(DEST) else {}
for deck, specs in SLIDES.items():
    folder = os.path.join(OUT, deck)
    if not os.path.exists(os.path.join(folder, "deck.pdf")):
        continue
    pages = json.load(open(os.path.join(folder, "reference.json")))["pages"]
    pdf = fitz.open(os.path.join(folder, "deck.pdf"))
    readings[deck] = []
    for i, spec in enumerate(specs):
        pg = pdf[pages.index(i + 1)]
        readings[deck].append({"spec": spec, "boxes": boxes(pg), "spans": spans(pg)})
json.dump(readings, open(DEST, "w"), indent=1)
print(f"wrote {DEST}")
