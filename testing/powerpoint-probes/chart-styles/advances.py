"""Writes how far the letters of the charts of the decks advance in the faces they are drawn in, in em: those of ASCII, and
in the East Asian face those of the names PowerPoint gives trendlines in Korean.

Usage: python3 -I advances.py <folder of PowerPoint's own fonts> <advances.json>
Needs PyMuPDF.
"""

import json
import os
import sys

import pymupdf

FONTS, DEST = sys.argv[1:]
ASCII = [chr(code) for code in range(0x20, 0x7F)] + ["…"]
FACES = {
    "Calibri": ("Calibri.ttf", ASCII),
    "Calibri Bold": ("Calibrib.ttf", ASCII),
    "Arial": ("arial.ttf", ASCII),
    "Malgun Gothic": ("malgun.ttf", "선형"),
}

advances = {}
for face, (file, letters) in FACES.items():
    font = pymupdf.Font(fontfile=os.path.join(FONTS, file))
    advances[face] = {letter: round(font.glyph_advance(ord(letter)), 5) for letter in letters}
with open(DEST, "w") as out:
    lines = (f"{json.dumps(face)}:{json.dumps(own, ensure_ascii=False, separators=(',', ':'))}" for face, own in advances.items())
    out.write("{\n" + ",\n".join(lines) + "\n}\n")
