"""Reads what PowerPoint painted on the slides of a deck of make_decks.py.

Usage: python3 -I read.py <deck.json> <deck.pptx> <deck.pdf> <readings.json>
Needs PyMuPDF. The readings hold the theme part of the deck, whether its master shows light text on a dark ground (`dark`)
and its slides. A slide keeps what it states and has beside it `drawn`, what its page paints within the chart's frame in the
order it is painted in, one entry for each piece of a path:

- ["fill", colour, opacity, box]: a piece filled in one colour;
- ["shadow", colour, opacity, box]: the shadows of shapes one after another, each a fill of its shape and of its border in
  the colour of an outer or a preset shadow that the slide or the theme states, without a blur;
- ["line", colour, opacity, width, box, dashes]: a piece of a line in one colour, its dashes left out where it is solid;
- ["shade", [first, last], run, box]: a shape filled with a gradient, the colours at the ends of its run and where that begins
  and ends, or the middle and the radius of a round one;
- ["hatch", [colours], box]: a shape filled with a preset pattern;
- ["tile", [left, top, width, height], box]: a shape filled with copies of a picture, one copy of them;
- ["picture", placed, box]: a shape a picture is laid over once, and the box the whole picture is placed in;
- ["raster"]: a picture of an effect, a bevel or a shape in several opacities.

A box is that of what the page leaves of the piece, of a line without its width. Every length is in pt from the top left
of the chart's frame.

What the chart parts of the slides have in common is written once: `texts` holds it, and a part names the text at place
`n` there `§n§`.
"""

import functools
import json
import re
import sys
import zipfile

import pymupdf

# The parts of a chart part that many slides share.
SHARED = r"<c:(tx|cat|val|xVal|yVal|bubbleSize|catAx|valAx|serAx|legend|txPr|dLbls)>.*?</c:\1>"
# The colour of an outer or a preset shadow.
SHADOW = r'<a:(?:outer|prst)Shdw[^>]*><a:srgbClr val="(\w+)"'
FAR = (-1e6, -1e6, 1e6, 1e6)
TOKEN = re.compile(rb"\[|\]|<<|>>|/[^\s/\[\]<>()]*|\((?:\\.|[^\\)])*\)|<[0-9A-Fa-f\s]*>|[^\s/\[\]<>()]+")


def times(m, n):
    """The map that applies `m` and then `n`."""
    a, b, c, d, e, f = m
    p, q, r, s, t, u = n
    return (a * p + b * r, a * q + b * s, c * p + d * r, c * q + d * s, e * p + f * r + t, e * q + f * s + u)


def at(m, x, y):
    return (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])


def around(points):
    xs, ys = zip(*points)
    return (min(xs), min(ys), max(xs), max(ys))


def shared(a, b):
    """The box the boxes `a` and `b` have in common, None for none."""
    box = (max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3]))
    return box if box[0] <= box[2] and box[1] <= box[3] else None


def hexed(colour):
    channels = colour if len(colour) == 3 else colour[:1] * 3
    return "".join(f"{round(min(max(v, 0), 1) * 255):02X}" for v in channels)


def curved(v):
    """A channel of a linear colour space as sRGB holds it."""
    return 12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055


def tokens(content):
    """The operators of a content stream, each with what stands before it."""
    held, open_arrays = [], []
    for token in TOKEN.findall(content):
        if token == b"[":
            open_arrays.append([])
            continue
        if token == b"]":
            value = open_arrays.pop()
        elif token[:1] in b"/(<":
            value = token.decode("latin1")
        else:
            try:
                value = float(token)
            except ValueError:
                yield token.decode("latin1"), held
                held = []
                continue
        (open_arrays[-1] if open_arrays else held).append(value)


class Page:
    """The resources of a page, read as they are asked for."""

    def __init__(self, doc, page):
        self.doc = doc
        self.page = page
        kind, value = doc.xref_get_key(page.xref, "Resources")
        self.resources = doc.xref_object(int(value.split()[0]), compressed=True) if kind == "xref" else value

    def named(self, group, name):
        """The number of the object that the resources of the kind `group` call `name`."""
        found = re.search(rf"/{group}(<<.*?>>| (\d+) 0 R)", self.resources)
        body = self.doc.xref_object(int(found[2]), compressed=True) if found[2] else found[1]
        return int(re.search(rf"{re.escape(name)} (\d+) 0 R", body)[1])

    def numbers(self, xref, key):
        return [float(v) for v in self.doc.xref_get_key(xref, key)[1].strip("[]").split()]

    def opacities(self, name):
        """The opacities of fills and of lines a graphics state sets, None for one it does not."""
        xref = self.named("ExtGState", name)
        read = [self.doc.xref_get_key(xref, key) for key in ("ca", "CA")]
        return [None if kind == "null" else float(value) for kind, value in read]

    def shading(self, name, way):
        """The colours at the ends of a shading and its run where `way` lays it."""
        shading = self.named("Shading", name)
        ends = self.numbers(shading, "Coords")
        if len(ends) == 4:
            run = [*at(way, *ends[:2]), *at(way, *ends[2:])]
        else:
            run = [*at(way, *ends[3:5]), ends[5] * abs(way[0])]
        function = int(self.doc.xref_get_key(shading, "Function")[1].split()[0])
        samples = self.doc.xref_stream(function)
        size, deep = (int(self.numbers(function, key)[0]) for key in ("Size", "BitsPerSample"))
        across = len(self.numbers(function, "Range")) // 2
        wide = deep // 8
        most = (1 << deep) - 1

        def sample(i):
            read = (samples[(i * across + c) * wide :][:wide] for c in range(across))
            return hexed([curved(int.from_bytes(v, "big") / most) for v in read])

        return [sample(0), sample(size - 1)], run

    def picture(self, xref):
        """The size of the picture the object `xref` holds, None for another object."""
        if self.doc.xref_get_key(xref, "Subtype")[1] != "/Image":
            return None
        return tuple(int(self.doc.xref_get_key(xref, key)[1]) for key in ("Width", "Height"))

    def pattern(self, name):
        """What a tiling pattern is made of: the size of its picture and the number of it, and the box of the picture's first copy
        with the steps to the next."""
        xref = self.named("Pattern", name)
        matrix = tuple(self.numbers(xref, "Matrix"))
        steps = [self.numbers(xref, key)[0] for key in ("XStep", "YStep")]
        way = (1, 0, 0, 1, 0, 0)
        kind, value = self.doc.xref_get_key(xref, "Resources")
        held = self.doc.xref_object(int(value.split()[0]), compressed=True) if kind == "xref" else value
        stack = []
        for operator, given in tokens(self.doc.xref_stream(xref)):
            if operator == "q":
                stack.append(way)
            elif operator == "Q":
                way = stack.pop()
            elif operator == "cm":
                way = times(tuple(given), way)
            elif operator == "Do":
                image = int(re.search(rf"{re.escape(given[0])} (\d+) 0 R", held)[1])
                placed = times(way, matrix)
                box = around([at(placed, x, y) for x in (0, 1) for y in (0, 1)])
                return self.picture(image), image, box, [abs(steps[0] * matrix[0]), abs(steps[1] * matrix[3])]
        return None, None, None, None

    @functools.cache
    def colours(self, xref):
        """The colours of the picture `xref`, the commonest first. A preset pattern is a picture in two."""
        pixels = pymupdf.Pixmap(self.doc, xref)
        if pixels.colorspace.n != 3:
            pixels = pymupdf.Pixmap(pymupdf.csRGB, pixels)
        counted = pixels.color_count(colors=True)
        return [hexed([v / 255 for v in key[:3]]) for key, _ in sorted(counted.items(), key=lambda one: (-one[1], one[0]))]


class Reader:
    """Reads what one page paints."""

    def __init__(self, page, frame, sizes):
        self.page = page
        self.sizes = sizes
        high = page.page.rect.height
        # The page counts up from its foot, a reading down from the frame's top.
        self.place = (1, 0, 0, -1, -frame[0], high - frame[1])
        self.whole = shared((0, 0, page.page.rect.width, high), FAR)
        self.state = {"way": self.place, "fill": None, "line": None, "opacity": [1.0, 1.0], "width": 1.0, "dash": [], "cuts": []}
        self.drawn = []

    def cut(self):
        box = FAR
        for piece in self.state["cuts"]:
            box = box and shared(box, piece)
        return box

    def boxes(self, path):
        """The boxes the page leaves of the pieces of `path`."""
        cut = self.cut()
        left = (shared(around(piece), cut) for piece in path if piece) if cut else ()
        return [[round(v, 2) for v in box] for box in left if box]

    def painted(self, path):
        """Notes `path` filled in what the page fills with now, but for its straight lines, which hold no area."""
        path = [piece for piece in path if len(piece) > 2]
        fill = self.state["fill"]
        if isinstance(fill, str):
            size, image, copy, steps = self.page.pattern(fill)
            shape = self.shape()
            if size and len(self.page.colours(image)) <= 2:
                self.drawn.append(["hatch", self.page.colours(image), shape])
            elif size:
                # The page lays a pattern from its own corner, whatever its content is moved by.
                left, top, right, foot = around([at(self.place, *copy[:2]), at(self.place, *copy[2:])])
                self.drawn.append(["tile", [round(v, 2) for v in (left, top, right - left, foot - top)], shape])
            return
        for box in self.boxes(path):
            self.drawn.append(["fill", hexed(fill), round(self.state["opacity"][0], 2), box])

    def shaded(self, colours, run):
        """Notes a shape filled with a gradient. A gradient that ends within its shape goes on turned round, each run a shading of its
        own over the same shape: the one noted lies over the middle of the shape."""
        shape = self.shape()
        if shape is None:
            return
        entry = ["shade", colours, [round(v, 2) for v in run], shape]
        if len(run) == 4:
            (x0, y0, x1, y1), middle = run, [(shape[0] + shape[2]) / 2, (shape[1] + shape[3]) / 2]
            along = (x1 - x0, y1 - y0)
            share = ((middle[0] - x0) * along[0] + (middle[1] - y0) * along[1]) / (along[0] ** 2 + along[1] ** 2)
            if not 0 <= share <= 1:
                return
        self.drawn.append(entry)

    def shape(self):
        """The box of the shape that the page cuts what it paints now with."""
        cut = self.cut()
        return [round(v, 2) for v in cut] if cut else None

    def read(self):
        path, piece, cutting, stack = [], None, None, []
        for operator, given in tokens(self.page.page.read_contents()):
            state = self.state
            way = state["way"]
            if operator == "q":
                stack.append({key: list(value) if isinstance(value, list) else value for key, value in state.items()})
            elif operator == "Q":
                self.state = stack.pop()
            elif operator == "cm":
                state["way"] = times(tuple(given), way)
            elif operator == "w":
                state["width"] = given[0]
            elif operator == "d":
                state["dash"] = given[0]
            elif operator == "gs":
                state["opacity"] = [new if new is not None else old for new, old in zip(self.page.opacities(given[0]), state["opacity"])]
            elif operator in ("sc", "scn", "rg", "g"):
                state["fill"] = given[-1] if isinstance(given[-1], str) else given
            elif operator in ("SC", "SCN", "RG", "G"):
                state["line"] = given
            elif operator == "m":
                piece = [at(way, *given)]
                path.append(piece)
            elif operator == "l":
                piece.append(at(way, *given))
            elif operator == "c":
                ends = [piece[-1], *(at(way, *given[i : i + 2]) for i in (0, 2, 4))]
                for k in range(1, 33):
                    t, u = k / 32, 1 - k / 32
                    parts = (u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t)
                    piece.append(tuple(sum(p * end[i] for p, end in zip(parts, ends)) for i in (0, 1)))
            elif operator == "re":
                x, y, w, h = given
                path.append([at(way, *corner) for corner in ((x, y), (x + w, y), (x + w, y + h), (x, y + h))])
            elif operator in ("W", "W*"):
                cutting = path
            elif operator in ("f", "f*", "S", "n"):
                if operator[0] == "f":
                    self.painted(path)
                elif operator == "S":
                    wide = abs(state["width"] * way[0])
                    dash = [round(v * abs(way[0]), 2) for v in state["dash"]]
                    for box in self.boxes(path):
                        self.drawn.append(["line", hexed(state["line"]), round(state["opacity"][1], 2), round(wide, 2), box, *([dash] if dash else [])])
                if cutting:
                    state["cuts"].append(around([point for one in cutting for point in one]))
                path, piece, cutting = [], None, None
            elif operator == "sh":
                self.shaded(*self.page.shading(given[0], way))
            elif operator == "Do":
                xref = self.page.named("XObject", given[0])
                size = self.page.picture(xref)
                box = around([at(way, x, y) for x in (0, 1) for y in (0, 1)])
                if size in self.sizes:
                    self.drawn.append(["picture", [round(v, 2) for v in box], self.shape()])
                else:
                    self.drawn.append(["raster"])
        return self.drawn


def shadowed(drawn, colours):
    """`drawn` with the fills in the `colours` of shadows that follow each other as one shadow."""
    out = []
    for one in drawn:
        if one[0] != "fill" or one[1] not in colours:
            out.append(one)
        elif out and out[-1][:3] == ["shadow", *one[1:3]]:
            out[-1][3] = list(around([out[-1][3][:2], out[-1][3][2:], one[3][:2], one[3][2:]]))
        else:
            out.append(["shadow", *one[1:]])
    return out


def compact(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def main():
    stated, deck, pages, dest = sys.argv[1:]
    with open(stated, encoding="utf-8") as told:
        slides = json.load(told)
    with zipfile.ZipFile(deck) as held:
        theme = held.read("ppt/theme/theme1.xml").decode()
        dark = b'bg1="dk1"' in held.read("ppt/slideMasters/slideMaster1.xml")
    doc = pymupdf.open(pages)
    texts = {}

    def named(found):
        return f"§{texts.setdefault(found[0], len(texts))}§"

    for page, slide in zip(doc, slides, strict=True):
        size = tuple((slide.get("picture") or (64, 64))[:2])
        x, y, w, h = slide["frame"]
        drawn = Reader(Page(doc, page), (x, y), {size}).read()
        # The page and the slide's background stand past the frame.
        inside = [one for one in drawn if len(one) == 1 or not (one[-1] and one[0] == "fill" and one[-1][0] < -1 and one[-1][2] > w + 1)]
        slide["drawn"] = shadowed(inside, re.findall(SHADOW, theme + slide["part"], flags=re.S))
        slide["part"] = re.sub(SHARED, named, slide["part"], flags=re.S)
        for key in ("theme", "plot", "boxes", "states"):
            slide.pop(key, None)
    with open(dest, "w", encoding="utf-8") as held:
        lines = ",\n".join(compact(slide) for slide in slides)
        held.write(f'{{"theme":{compact(theme)},\n"dark":{compact(dark)},\n"texts":{compact(list(texts))},\n"slides":[\n{lines}\n]}}\n')
    print(f"{len(slides)} slides")


if __name__ == "__main__":
    main()
