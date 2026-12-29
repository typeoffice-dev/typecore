"""Writes how far the letters of the names a probe states and of the words it drew advance in the faces they are
drawn in, in em.

Usage: python3 -I advances.py <readings.json>... <folder of PowerPoint's own fonts> <advances.json>
Needs PyMuPDF. Georgia is read from the fonts of macOS, which PowerPoint takes it from.
"""

import json
import os
import sys

import pymupdf

*READINGS, FONTS, DEST = sys.argv[1:]
FILES = {
    "Calibri": "Calibri.ttf",
    "Calibri Bold": "Calibrib.ttf",
    "Arial": "arial.ttf",
    "Verdana": "Verdana.ttf",
    "Times New Roman": "times.ttf",
    "Georgia": "/System/Library/Fonts/Supplemental/Georgia.ttf",
    "Cambria": "Cambria.ttc",
    "Consolas": "Consola.ttf",
    "Tahoma": "tahoma.ttf",
    "Malgun Gothic": "malgun.ttf",
    "Malgun Gothic Bold": "malgunbd.ttf",
    "Yu Gothic": "YuGothR.ttc",
    "SimSun": "Simsun.ttc",
}

letters = set("…")
for slide in (slide for path in READINGS for slide in json.load(open(path))):
    words = (word["text"] if isinstance(word, dict) else word[0] for word in slide["words"])
    letters.update(*slide.get("names", ()), *words)
advances = {}
for face, file in FILES.items():
    font = pymupdf.Font(fontfile=os.path.join(FONTS, file))
    advances[face] = {c: round(font.glyph_advance(ord(c)), 5) for c in sorted(letters - {"\n"}) if font.has_glyph(ord(c))}
with open(DEST, "w") as out:
    out.write("{\n" + ",\n".join(f"{json.dumps(face)}:{json.dumps(own, ensure_ascii=False, separators=(',', ':'))}" for face, own in advances.items()) + "\n}\n")
print({face: len(own) for face, own in advances.items()})
