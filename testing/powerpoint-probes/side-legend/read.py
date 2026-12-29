"""Reads what PowerPoint drew for the deck of make_deck.py.

Usage: python3 -I read.py <side-legend.json> <readings.json> <deck.pdf>...
Needs PyMuPDF. The PDFs are the parts of the deck, in their order. A slide's plot area and its legend's
box are the filled rectangles in the colours make_deck.py gave them; the legend's keys are the shapes no
larger than a key can be that stand in the legend's box or, where it has none, those in a series' colour
beside the plot area. A line has its width, the box of its path and its dash where the PDF states one;
where the PDF holds the dashes as shapes, it has their box and no width. The words are the lines of the
names, each with its origin. Of a chart of one series the shapes of the plot in a series' colour that are
larger than a key are read too, in the order they were drawn in, and the words that stand left of its
legend, those of its axis and its data labels, are its labels. Every length is in pt from the chart frame's
top left.
"""

import json
import sys

import pymupdf

STATED, DEST, *PDFS = sys.argv[1:]
FRAME = 36.0
PLOT, LEGEND = "FF00FF", "8000FF"
# The longest key with its caps, and how far those of its line may stand out of the legend's box.
LONGEST = 42
CAPS = 4
# How far apart in em the spans of one line stand at most: less than a key and its gaps.
TOUCHING = 0.3


def hexed(colour):
    return "".join(f"{round(v * 255):02X}" for v in colour) if colour else None


def box(r):
    return [round(v, 2) for v in (r.x0 - FRAME, r.y0 - FRAME, r.x1 - FRAME, r.y1 - FRAME)]


def turns(a, b, c, d):
    """Where between its ends a curve turns back in one direction, from its four points in it."""
    p, q, r = d - 3 * c + 3 * b - a, 2 * (c - 2 * b + a), b - a
    if abs(p) < 1e-9:
        at = [-r / q] if abs(q) > 1e-9 else []
    else:
        root = q * q - 4 * p * r
        at = [(-q + sign * root**0.5) / (2 * p) for sign in (1, -1)] if root >= 0 else []
    return [t for t in at if 0 < t < 1]


def shapes(items):
    """The shapes a path is told apart in: each rectangle of one that holds rectangles alone, as bars of one
    look are drawn, and otherwise all of it."""
    return [[item] for item in items] if all(item[0] == "re" for item in items) else [items]


def encloses(items):
    """Whether a path has an inside to fill, which loose lines, as of a star, have none of."""
    joined = any(a[0] == b[0] == "l" and a[2] == b[1] for a, b in zip(items, items[1:]))
    return joined or any(item[0] != "l" for item in items)


def edges(items):
    """The box of what a path draws, which is smaller than the one of the points its curves are drawn by."""
    curves = [item[1:] for item in items if item[0] == "c"]
    points = []
    for item in items:
        if item[0] == "l":
            points += item[1:3]
        elif item[0] in ("re", "qu"):
            points += [item[1].tl, item[1].tr, item[1].bl, item[1].br] if item[0] == "re" else list(item[1])
    for curve in curves:
        at = {0, 1, *turns(*(p.x for p in curve)), *turns(*(p.y for p in curve))}
        for t in at:
            weights = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3)
            points.append(pymupdf.Point(*(sum(w * p[i] for w, p in zip(weights, curve)) for i in (0, 1))))
    xs, ys = [p.x for p in points], [p.y for p in points]
    return pymupdf.Rect(min(xs), min(ys), max(xs), max(ys))


def read(page, stated):
    out = {"plot": None, "legend": None, "keys": [], "words": []}
    # The points of a doughnut take the first three of a series' colours from the theme.
    colours = set(stated.get("colours", ())) | {"4472C4", "ED7D31", "70AD47", "FFC000", "5B9BD5", "A5A5A5"}
    for d in page.get_drawings():
        fill, line = hexed(d.get("fill")), hexed(d.get("color"))
        if fill == PLOT:
            out["plot"] = box(d["rect"])
        elif fill == LEGEND:
            out["legend"] = box(d["rect"])
        else:
            # A shape filled and outlined in one colour may be read as one.
            for items in shapes(d["items"]):
                if fill and encloses(items):
                    out["keys"].append({"colour": fill, "box": box(edges(items)), "line": 0})
                if line:
                    out["keys"].append({"colour": line, "box": box(edges(items)), "line": round(d.get("width") or 0, 2)})
                    dash = [float(length) for length in d["dashes"].partition("]")[0].strip("[ ").split()]
                    if dash:
                        out["keys"][-1]["dash"] = dash
    left, top, right, bottom = out["legend"] or out["plot"] or (0, 0, 0, 0)
    beside = out["legend"] is None

    def is_key(k):
        x0, y0, x1, y1 = k["box"]
        inside = left - CAPS <= x0 and x1 <= right + CAPS and top - 1 <= y0 and y1 <= bottom + 1
        return inside != beside and (inside or k["colour"] in colours) and x1 - x0 <= LONGEST and y1 - y0 <= LONGEST

    def is_drawn(k):
        x0, y0, x1, y1 = k["box"]
        inside = left - 1 <= x0 and x1 <= right + 1 and top - 1 <= y0 and y1 <= bottom + 1
        return inside and k["colour"] in colours and max(x1 - x0, y1 - y0) > LONGEST

    every = out["keys"]
    out["keys"] = [k for k in every if is_key(k)]
    if stated["kind"].startswith("one "):
        left, top, right, bottom = out["plot"]
        out["drawn"] = [k for k in every if is_drawn(k)]
    last = None
    # A name may stand partly under the frame, whose clip hides the rest of it.
    for block in page.get_text("dict", flags=pymupdf.TEXTFLAGS_DICT & ~pymupdf.TEXT_CLIP)["blocks"]:
        for line in block.get("lines", []):
            for span in line["spans"]:
                if not span["text"].strip() or span["text"] == stated.get("title"):
                    continue
                (x, y), end = span["origin"], span["bbox"][2]
                # A line in letters of two scripts is a span of each of them.
                if last and abs(last["y"] - y) < 0.3 and abs(x - last["end"]) < TOUCHING * span["size"]:
                    out["words"][-1]["text"] += span["text"]
                else:
                    out["words"].append({"text": span["text"], "x": round(x - FRAME, 2), "baseline": round(y - FRAME, 2)})
                last = {"y": y, "end": end}
    for word in out["words"]:
        word["text"] = word["text"].rstrip()
    if "drawn" in out:
        named = [word["x"] >= out["legend"][0] for word in out["words"]]
        out["labels"] = [word for word, of_legend in zip(out["words"], named) if not of_legend]
        out["words"] = [word for word, of_legend in zip(out["words"], named) if of_legend]
        if not out["labels"]:
            del out["labels"]
    return out


stated = json.load(open(STATED))
pages = [page for pdf in PDFS for page in pymupdf.open(pdf)]
assert len(pages) == len(stated), f"{len(pages)} pages of {len(stated)} slides"
readings = [{**case, **read(page, case)} for page, case in zip(pages, stated)]
with open(DEST, "w") as out:
    out.write("[\n" + ",\n".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in readings) + "\n]\n")
print(f"wrote {len(readings)} slides")
