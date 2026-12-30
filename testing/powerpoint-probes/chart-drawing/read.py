"""Reads what PowerPoint drew for the slides of one module of the deck of make_deck.py.

Usage: python3 -I read.py <module> <readings.json> (<chart-drawing.json> <deck.pdf>)...
Needs PyMuPDF. Every deck is read with what it states, the slides of all of them one after another. A slide
keeps what it states and has beside it:

- plot: the rectangle filled in the colour make_deck.py gave the plot area;
- words: what every run of text says that shows in the frame, where it begins and, of a turned one, how far
  it is turned, degrees;
- shapes, of a slide that states "drawn": what the page holds beside the plot area in the order it was drawn
  in, a fill, a line and every piece of either of several each a shape of its own, a piece drawn twice once: the
  colour, the width of the line or 0 for a fill, the box of its path and the dashes of a dashed line. The box of
  what the page cuts at the plot area is what the plot area leaves of it, and a piece outside of it is left out;
  the box of a line beside the plot area that is wide enough to reach into it lies on the side it stands at.
  "words" stands where runs of text stand between them.

Every length is in pt from the top left of the chart's frame.
"""

import json
import math
import sys

import pymupdf

MODULE, DEST, *DECKS = sys.argv[1:]
PLOT = "FF00FF"

# The farthest a side of the plot area stands from where it cuts: two of them past it, all at whole points of the page.
ROUNDED = 1.3
# The least of a line beside the plot area that shows in it, pt.
SHOWS = 0.05
# How far the origins of two letters stand apart, in ems of the first: with a space between them, and at
# most where the text goes on.
SPACED, NEXT = 1.05, 1.6
# The letters of text under so many points stand at whole points of the page, the next one at most so far past the
# end of the last, pt.
SMALL, STEP = 5, 1
# The least gap between the last letter of a text and the first of the next one: letters stand at whole points, pt.
APART = 1.05


def hexed(colour):
    return "".join(f"{round(v * 255):02X}" for v in colour) if colour else None


def pieces(items):
    """The boxes of the pieces of a path, each a run of segments that begin where the one before them ends."""
    runs, end = [], None
    for kind, *points in items:
        if kind in ("re", "qu"):
            box = points[0] if kind == "re" else points[0].rect
            runs.append([box.tl, box.br])
            end = None
            continue
        if points[0] != end:
            runs.append([])
        runs[-1] += points
        end = points[-1]
    once = [run for at, run in enumerate(runs) if run not in runs[:at]]
    return [pymupdf.Rect(min(p.x for p in run), min(p.y for p in run), max(p.x for p in run), max(p.y for p in run)) for run in once]


def clipped(page):
    """The paths of a page, each with the box the page cuts it at, None for none."""
    held = {}
    for d in page.get_drawings(extended=True):
        held = {level: box for level, box in held.items() if level < d["level"]}
        if d["type"] == "clip":
            held[d["level"]] = d["scissor"]
        elif d["type"] != "group":
            box = None
            for one in held.values():
                box = one if box is None else box & one
            yield d, box


def left(rect, width, plot, cut):
    """What the plot area `plot` leaves of `rect`, the box of a line `width` wide or of a fill, where the page cuts it
    at `cut`, None for nothing."""
    if plot is None or cut is None or max(abs(a - b) for a, b in zip(plot, cut)) > ROUNDED:
        return rect
    spans = []
    for low, high, start, end in ((rect.x0, rect.x1, plot.x0, plot.x1), (rect.y0, rect.y1, plot.y0, plot.y1)):
        beside = low > end or high < start
        if beside and min(high + width / 2, end) - max(low - width / 2, start) < SHOWS:
            return None
        spans.append([min(max(v, start), end) for v in (low, high)])
    (x0, x1), (y0, y1) = spans
    return pymupdf.Rect(x0, y0, x1, y1)


def shapes(page, at):
    """The fills and the lines of a page but its background and its plot area with its words between them, and
    the plot area."""

    def boxed(rect):
        return [round(v, 2) for v in (rect.x0 - at[0], rect.y0 - at[1], rect.x1 - at[0], rect.y1 - at[1])]

    held, plot = [], None
    parts = [*clipped(page), *((words, None) for words in page.get_texttrace())]
    for d, cut in sorted(parts, key=lambda part: part[0]["seqno"]):
        if "chars" in d:
            if held[-1:] != ["words"]:
                held.append("words")
            continue
        fill, line, rect = hexed(d.get("fill")), hexed(d.get("color")), d["rect"]
        if fill == PLOT and plot is None:
            plot = rect
            continue
        width = round(d.get("width") or 0, 2)

        def kept(width):
            held = (left(piece, width, plot, cut) for piece in pieces(d["items"]))
            return [boxed(piece) for piece in held if piece is not None]

        if fill and (rect.width < page.rect.width - 1 or rect.height < page.rect.height - 1):
            held += [[fill, 0, *box] for box in kept(0)]
        if line:
            dash = [float(v) for v in d["dashes"].partition("]")[0].strip("[ ").split()]
            held += [[line, width, *box, *([dash] if dash else [])] for box in kept(width)]
    return held, plot and boxed(plot)


def level_runs(chars, way):
    """The runs of the letters of a span that stand on one baseline each, the text running along `way`."""
    runs = []
    for char in chars:
        off = [a - b for a, b in zip(char["origin"], runs[-1][0]["origin"])] if runs else None
        if off is None or abs(off[1] * way[0] - off[0] * way[1]) > 0.1:
            runs.append([])
        runs[-1].append(char)
    return runs


def texts(span, way):
    """The letters of every text of a span that runs along `way`: of a level one the letters of another text stand
    farther past the last."""
    held = [[]]
    for char in span["chars"]:
        if char["synthetic"]:
            continue
        last = held[-1][-1] if held[-1] else None
        if last and way[1] == 0 and not east_asian(last) and char["origin"][0] - last["bbox"][2] > APART:
            held.append([])
        held[-1].append(char)
    return held


def east_asian(char):
    return char["c"] >= "\u1100" and char["c"] != "…"


def joined(line):
    """The runs of a line, those of two faces that go on on one baseline as one and those of small letters that
    stand at whole points: a letter, its size and whether a space stands before it, which PowerPoint draws none
    for after an East Asian letter. A space that only the reader of the PDF saw in a gap is none."""
    runs, way = [], line["dir"]
    for span in line["spans"]:
        for run in (run for text in texts(span, way) for run in level_runs(text, way)):
            letters = [[char, span["size"], False] for char in run]
            if runs and runs[-1][-1][0]["c"] != " ":
                last, size, _ = runs[-1][-1]
                off = [a - b for a, b in zip(run[0]["origin"], last["origin"])]
                along, across = off[0] * way[0] + off[1] * way[1], off[1] * way[0] - off[0] * way[1]
                if east_asian(last) or east_asian(run[0]):
                    goes_on = 0 < along < NEXT * size
                else:
                    wide = last["bbox"][2] - last["origin"][0]
                    goes_on = size < SMALL and wide <= along <= wide + STEP
                if goes_on and abs(across) <= 0.1:
                    runs[-1] += letters
                    continue
            runs.append(letters)
    for run in runs:
        for (last, size, _), letter in zip(run, run[1:]):
            step = math.dist(last["origin"], letter[0]["origin"])
            letter[2] = east_asian(last) and letter[0]["c"] != " " and step > SPACED * size
    return runs


def here(char):
    return char["c"], *(round(v, 1) for v in char["origin"])


def doubled(page):
    """The letters that stand a second time where they stand, two equal ones of a run of small text: the runs of
    a page have them once."""
    held = set()
    for span in page.get_texttrace():
        for (one, _, at, _), (other, _, there, _) in zip(span["chars"], span["chars"][1:]):
            if one == other and math.dist(at, there) < 0.01:
                held.add(here({"c": chr(one), "origin": at}))
    return held


def words(page, frame):
    """The runs of text a part of which stands in the frame, those cut at its sides whole."""
    held, inside = [], pymupdf.Rect(frame[0], frame[1], frame[0] + frame[2], frame[1] + frame[3])
    twice = doubled(page)
    for block in page.get_text("rawdict", flags=pymupdf.TEXTFLAGS_RAWDICT & ~pymupdf.TEXT_CLIP)["blocks"]:
        for line in block.get("lines", []):
            turn = round(math.degrees(math.atan2(line["dir"][1], line["dir"][0])))
            for run in joined(line):
                text = "".join((" " if spaced else "") + char["c"] * (1 + (here(char) in twice)) for char, _, spaced in run)
                text = text.rstrip()
                if text.strip() and any(inside.intersects(char["bbox"]) for char, _, _ in run):
                    x, y = run[0][0]["origin"]
                    held.append([text, round(x - frame[0], 2), round(y - frame[1], 2), *([turn] if turn else [])])
    return held


readings = []
for stated, pdf in zip(DECKS[::2], DECKS[1::2]):
    slides, doc = json.load(open(stated)), pymupdf.open(pdf)
    assert len(slides) == len(doc), (pdf, len(slides), len(doc))
    for slide, page in zip(slides, doc):
        if slide["group"] != MODULE:
            continue
        drawn, plot = shapes(page, slide["frame"][:2])
        read = {**slide, "plot": plot, "words": words(page, slide["frame"])}
        if slide.get("drawn"):
            read["shapes"] = drawn
        del read["group"]
        readings.append(read)
with open(DEST, "w") as out:
    out.write("[\n" + ",\n".join(json.dumps(slide, ensure_ascii=False, separators=(",", ":")) for slide in readings) + "\n]\n")
print(len(readings), "slides")
