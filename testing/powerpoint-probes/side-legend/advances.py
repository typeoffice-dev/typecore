"""Writes how far the letters of the legends' names advance in the faces they are drawn in, in em.

Usage: python3 -I advances.py <readings.json> <folder of PowerPoint's own fonts> <advances.json>
Needs PyMuPDF.
"""

import json
import os
import sys

import pymupdf

READINGS, FONTS, DEST = sys.argv[1:4]
FILES = {"Calibri": "Calibri.ttf", "Arial": "arial.ttf", "Malgun Gothic": "malgun.ttf", "Yu Gothic": "YuGothR.ttc", "SimSun": "Simsun.ttc"}

letters = set("…")
for slide in json.load(open(READINGS)):
    letters.update(*slide["names"], *(word["text"] for word in slide["words"]))
advances = {}
for face, file in FILES.items():
    font = pymupdf.Font(fontfile=os.path.join(FONTS, file))
    advances[face] = {c: round(font.glyph_advance(ord(c)), 5) for c in sorted(letters - {"\n"}) if font.has_glyph(ord(c))}
with open(DEST, "w") as out:
    out.write("{\n" + ",\n".join(f"{json.dumps(face)}:{json.dumps(own, ensure_ascii=False, separators=(',', ':'))}" for face, own in advances.items()) + "\n}\n")
print({face: len(own) for face, own in advances.items()})
