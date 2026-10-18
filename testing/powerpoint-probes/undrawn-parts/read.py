"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

- every deck: which slides PowerPoint drew pixel for pixel alike (`alike`, lists of slide
  numbers), and the PDF's status in `reference.json`;
- `labels-range`: per slide, the words of the chart's labels as PowerPoint's PDF holds them, left
  to right and top to bottom (`words`), the axis labels left out;
- `fields-*`: the words of the chart's labels, as `labels-range`, nothing left out (the
  charts' axes are deleted);
- `canvas-*`: per slide, the pixel box (left, top, right, bottom, exclusive) of each probe colour
  that slide shows (`boxes`), read from its PNG;
- `font-*`: the faces PowerPoint's PDF embeds (`faces`, subset prefixes removed), and which other
  font deck the slide matches pixel for pixel (`same_as`).

Usage: python3 -I read.py <decks dir> <render root> <readings.json>
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png and <deck>/deck.pdf.
A deck not drawn yet keeps the readings an earlier run wrote for it. The PDFs are read with
poppler's `pdftotext` and `pdffonts` (on PATH, as testing/reference wants them); two PNGs are
alike when their files are, pdftocairo writing the same pixels to the same bytes.
"""

import hashlib
import json
import os
import re
import struct
import subprocess
import sys
import zlib

DECKS, ROOT, OUT = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))
AXIS_WORDS = {"Q1", "Q2", "Q3", "Q4", "Q5", "0", "10", "20", "30", "40"}


def digests(deck):
    out = []
    for i in range(len(CASES[deck])):
        path = os.path.join(ROOT, deck, f"slide-{i + 1}.png")
        out.append(hashlib.sha256(open(path, "rb").read()).hexdigest() if os.path.exists(path) else None)
    return out


def alike(deck):
    groups = {}
    for i, digest in enumerate(digests(deck)):
        if digest:
            groups.setdefault(digest, []).append(i + 1)
    return sorted(groups.values())


def pdf(deck):
    path = os.path.join(ROOT, deck, "deck.pdf")
    return path if os.path.exists(path) else None


WORD = re.compile(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="[\d.]+" yMax="[\d.]+">([^<]*)</word>')


def words(path, leave_out=AXIS_WORDS):
    html = subprocess.run(["pdftotext", "-bbox", path, "-"], check=True, capture_output=True, text=True).stdout
    out = []
    for page in html.split("<page ")[1:]:
        found = sorted(((float(x), float(y), t) for x, y, t in WORD.findall(page)), key=lambda w: (round(w[1]), w[0]))
        out.append([[t, round(x, 1), round(y, 1)] for x, y, t in found if t not in leave_out])
    return out


def png_rows(path):
    """The rows of an 8-bit RGB or RGBA PNG, unfiltered, and its bytes a pixel."""
    data = open(path, "rb").read()
    pos, idat = 8, b""
    while pos < len(data):
        n, tag = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if tag == b"IHDR":
            w, h, _, ctype = struct.unpack(">IIBB", body[:10])
        elif tag == b"IDAT":
            idat += body
        pos += 12 + n
    bpp = {2: 3, 6: 4}[ctype]
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev = [], bytearray(stride)
    for y in range(h):
        f = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(line)
        prev = line
    return rows, bpp


# The probe's colours, each with how far a pixel may stray from it and still count (the ink's
# strokes are smoothed at their edges, the shapes' fills are flat).
COLOURS = {"C0E0FF": 3, "FFE0C0": 3, "0000FF": 3, "FF0000": 120, "E71224": 60, "0070C0": 60, "00B050": 60}


def boxes(path):
    rows, bpp = png_rows(path)
    found = {}
    for name, tol in COLOURS.items():
        want = [int(name[i:i + 2], 16) for i in (0, 2, 4)]
        xs, ys = [], []
        for y, r in enumerate(rows):
            for x in range(len(r) // bpp):
                if all(abs(r[x * bpp + k] - want[k]) <= tol for k in range(3)):
                    xs.append(x)
                    ys.append(y)
        if xs:
            found[name] = [min(xs), min(ys), max(xs) + 1, max(ys) + 1]
    return found


def faces(path):
    listing = subprocess.run(["pdffonts", path], check=True, capture_output=True, text=True).stdout
    names = set()
    for line in listing.splitlines()[2:]:
        name = line.split()[0]
        names.add(name.split("+", 1)[1] if "+" in name[:7] else name)
    return sorted(names)


readings = json.load(open(OUT)) if os.path.exists(OUT) else {}
font_digests = {d: digests(d)[0] for d in CASES if d.startswith("font-") and os.path.exists(os.path.join(ROOT, d))}
for deck in CASES:
    if not os.path.exists(os.path.join(ROOT, deck)):
        continue
    entry = {"cases": CASES[deck], "alike": alike(deck)}
    status = os.path.join(ROOT, deck, "reference.json")
    if os.path.exists(status):
        entry["status"] = json.load(open(status)).get("status")
    doc = pdf(deck)
    if doc is not None and deck == "labels-range":
        entry["words"] = words(doc)
    if doc is not None and deck.startswith("fields-"):
        entry["words"] = words(doc, ())
    if deck.startswith("canvas-"):
        entry["boxes"] = [boxes(os.path.join(ROOT, deck, f"slide-{i + 1}.png")) for i in range(len(CASES[deck]))]
    if doc is not None and deck.startswith("font-"):
        entry["faces"] = faces(doc)
        entry["same_as"] = sorted(d for d, h in font_digests.items() if d != deck and h and h == font_digests[deck])
    readings[deck] = entry
with open(OUT, "w") as f:
    json.dump(readings, f, indent=1)
    f.write("\n")
