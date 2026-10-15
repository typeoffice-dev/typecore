"""Reads the width PowerPoint strokes each probe line at into readings.json.

Usage: python3 -I read.py <manifest.json> <render dir> <readings.json>
<render dir> is what `testing/reference render` wrote: emf-pen-<scale>/deck.pdf and slide-N.png.
For every slide the PDF's stroked paths in the pen colour are taken top to bottom (PyMuPDF's
`get_drawings`, whose widths are in page points after the content's transforms), and the PNG's
dark rows are counted down the picture's middle column for each line.
"""

import json
import os
import sys

import fitz
from PIL import Image

COLOUR = (0x1A / 255, 0x3D / 255, 0x7A / 255)
EMU_PER_PX = 9525


def pen_strokes(page):
    out = []
    for d in page.get_drawings():
        colour = d.get("color")
        if not colour or any(abs(a - b) > 0.02 for a, b in zip(colour, COLOUR)):
            continue
        out.append({"y_pt": round(d["rect"].y0, 3), "width_pt": round(d.get("width") or 0.0, 4)})
    return sorted(out, key=lambda s: s["y_pt"])


def dark_runs(image, x, top, bottom):
    """The lengths of the runs of rows darker than the background down column `x`."""
    runs, length = [], 0
    for y in range(top, bottom):
        if sum(image.getpixel((x, y))) < 600:
            length += 1
        elif length:
            runs.append(length)
            length = 0
    if length:
        runs.append(length)
    return runs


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
            x, y, cx, cy = (v / EMU_PER_PX for v in slide["box_emu"])
            image = Image.open(os.path.join(folder, f"slide-{number}.png")).convert("RGB")
            slides.append(
                {
                    "mode": slide["mode"],
                    "kind": slide["kind"],
                    "widths": slide["widths"],
                    "pdf": pen_strokes(pdf[pages.index(number)]),
                    "png_rows": dark_runs(image, round(x + cx / 2), round(y), round(y + cy)),
                }
            )
        readings[deck] = {"scale": entry["scale"], "slides": slides}
    with open(target, "w") as f:
        json.dump(readings, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
