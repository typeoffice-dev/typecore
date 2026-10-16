"""Reads where PowerPoint broke the probe equation on each slide into readings.json.

Usage: python3 -I read.py <manifest.json> <render dir> <readings.json>
<render dir> is what `testing/reference render` wrote: math-wrap-<variant>/deck.pdf.
Each line of the equation is the glyphs of the PDF's text sharing a baseline; a line is read as
the number of members it holds (every member is one glyph), the extent of its glyphs' boxes and
each glyph's origin.
"""

import json
import os
import sys

import fitz

PX_PER_PT = 96 / 72


def lines_of(page):
    glyphs = []
    for block in page.get_text("rawdict")["blocks"]:
        for line in block.get("lines", []):
            for span in line["spans"]:
                for ch in span["chars"]:
                    if ch["c"].strip():
                        glyphs.append((round(ch["origin"][1], 1), ch["bbox"][0], ch["bbox"][2], ch["c"], ch["origin"][0]))
    rows = {}
    origins = {}
    for baseline, x0, x1, c, origin in glyphs:
        key = next((k for k in rows if abs(k - baseline) < 2.0), baseline)
        rows.setdefault(key, []).append((x0, x1, c))
        origins.setdefault(key, []).append(origin)
    for key in origins:
        origins[key].sort()
    out = []
    for baseline in sorted(rows):
        row = sorted(rows[baseline])
        out.append(
            {
                "members": len(row),
                "text": "".join(c for _, _, c in row),
                "baseline_px": round(baseline * PX_PER_PT, 2),
                "left_px": round(row[0][0] * PX_PER_PT, 2),
                "right_px": round(row[-1][1] * PX_PER_PT, 2),
                "origins_pt": [round(o, 3) for o in origins[baseline]],
            }
        )
    return out


def main():
    manifest_path, render, target = sys.argv[1:4]
    manifest = json.load(open(manifest_path))
    readings = {}
    for deck, entry in manifest.items():
        folder = os.path.join(render, deck)
        pages = json.load(open(os.path.join(folder, "reference.json")))["pages"]
        pdf = fitz.open(os.path.join(folder, "deck.pdf"))
        slides = []
        for number, slide in enumerate(entry["slides"], start=1):
            lines = lines_of(pdf[pages.index(number)])
            slides.append({**slide, "lines": lines})
        readings[deck] = {k: entry[k] for k in ("size", "inset", "align", "members")} | {"slides": slides}
    with open(target, "w") as f:
        json.dump(readings, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
