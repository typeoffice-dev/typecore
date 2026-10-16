"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz), numpy and fontTools.

- turned: each box's column baselines in pt from its leading edge (the inset included), read
  from the origins of the PDF's characters: a `vert` box's from its right edge, a `vert270`
  box's from its left edge.
- forms: each mark of FORMS in each box, read from the ink of the page drawn at 8 times 72
  dpi: the ink box of the mark between the ideographs before and after it, in em of the
  size, against the column's centre (dx: right of it positive) and the midpoint between the
  two ideographs (dy: below it positive), its width and height; and the form it matches,
  `horizontal` or `vertical`, by the same figures of the face's own glyphs (the nominal glyph
  and the one its GSUB `vert` feature substitutes) and the glyph PowerPoint's reading of the
  `vert` lookups predicts (`powerpoint`, `vertical_forms` of
  `crates/slideglance-font/data/extract-metrics.py`), read from the face file found on this
  machine; the font name the PDF records; and each mark's name in the PDF and whether it is
  the name of the glyph the rule predicts (`named_as_rule`, `rule_named`). A box's text is
  FORMS unless it names its own.
"""

import importlib.util
import json
import os
import sys

import fitz
import numpy as np
from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTCollection, TTFont

DECKS, OUT, DEST = sys.argv[1:4]
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../.."))
_spec = importlib.util.spec_from_file_location(
    "extract_metrics", os.path.join(REPO, "crates/slideglance-font/data/extract-metrics.py"))
extract_metrics = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(extract_metrics)
BOXES = json.load(open(os.path.join(DECKS, "boxes.json")))
ZOOM = 8
FONT_DIRS = [
    "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts",
    os.path.expanduser("~/Library/Fonts"),
    "/Library/Fonts",
    "/System/Library/Fonts",
    "/System/Library/Fonts/Supplemental",
    "/System/Library/AssetsV2",
]


def page(deck, slide):
    pages = json.load(open(os.path.join(OUT, deck, "reference.json")))["pages"]
    return fitz.open(os.path.join(OUT, deck, "deck.pdf"))[pages.index(slide)]


def chars(pg):
    out = []
    for b in pg.get_text("rawdict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                for c in s["chars"]:
                    out.append({"c": c["c"], "x": c["origin"][0], "y": c["origin"][1],
                                "bbox": c["bbox"], "font": s["font"], "dir": line["dir"]})
    return out


def columns(found, bx):
    """The baselines of the characters inside `bx`, leading edge first, in pt from that edge."""
    x0, x1 = bx["x"], bx["x"] + bx["w"]
    inside = [c for c in found if x0 - 1 <= c["x"] <= x1 + 1 and bx["y"] - 1 <= c["y"] <= bx["y"] + bx["h"] + 1
              and c["c"].strip()]
    xs = []
    for c in sorted(inside, key=lambda c: c["x"]):
        if xs and abs(xs[-1][-1] - c["x"]) < 0.3:
            xs[-1].append(c["x"])
        else:
            xs.append([c["x"]])
    lines = [sum(g) / len(g) for g in xs]
    if bx["vert"] == "vert":
        return sorted(round(x1 - x, 2) for x in lines)
    return sorted(round(x - x0, 2) for x in lines)


readings = json.load(open(DEST)) if os.path.exists(DEST) else {}

if os.path.exists(os.path.join(OUT, "turned", "deck.pdf")):
    turned = []
    cache = {}
    for bx in BOXES["turned"]:
        if bx["slide"] not in cache:
            cache[bx["slide"]] = chars(page("turned", bx["slide"]))
        found = columns(cache[bx["slide"]], bx)
        turned.append({k: bx[k] for k in ("label", "face", "size", "kind", "vert", "inset", "w", "h")}
                      | {"baselines": found})
    readings["turned"] = turned


# ── forms ──

def face_file(family):
    """The font (a TTFont) whose family or full name is `family`, from the first of FONT_DIRS
    holding one: its regular face of the highest revision there, else the first match. A folder
    holding two versions of a face (`~/Library/Fonts`: Noto Sans CJK KR 1.004 as OTF files and
    2.004 in `NotoSansCJK.ttc`) is drawn from by PowerPoint in the newer one: the PDF names `‘`
    U+02BB, which only 2.004 maps to its glyph."""
    for d in FONT_DIRS:
        found = []
        for root, _, files in os.walk(d):
            for fn in sorted(files):
                if not fn.lower().endswith((".ttf", ".otf", ".ttc")):
                    continue
                path = os.path.join(root, fn)
                try:
                    fonts = TTCollection(path, lazy=True).fonts if fn.lower().endswith(".ttc") else [TTFont(path, lazy=True)]
                except Exception:  # noqa: BLE001 - a file fontTools cannot read is skipped
                    continue
                for f in fonts:
                    names = {f["name"].getDebugName(i) for i in (1, 4, 16)}
                    if family in names:
                        found.append(f)
        regular = [f for f in found if f["name"].getDebugName(1) == family]
        if regular:
            return max(regular, key=lambda f: f["head"].fontRevision)
        if found:
            return found[0]
    return None


def vert_map(font):
    """Every single substitution of the face's `vert` feature, under any script and language."""
    out = {}
    if "GSUB" not in font:
        return out
    g = font["GSUB"].table
    for fr in g.FeatureList.FeatureRecord:
        if fr.FeatureTag != "vert":
            continue
        for li in fr.Feature.LookupListIndex:
            for st in g.LookupList.Lookup[li].SubTable:
                st = getattr(st, "ExtSubTable", st)
                for k, v in (getattr(st, "mapping", None) or {}).items():
                    out.setdefault(k, v)
    return out


def glyph_figures(font, glyph):
    """A glyph's ink: (dx, width, height) in em, dx being its centre right of its advance's."""
    gs = font.getGlyphSet()
    pen = BoundsPen(gs)
    gs[glyph].draw(pen)
    if pen.bounds is None:
        return None
    x0, _, x1, y1 = pen.bounds
    y0 = pen.bounds[1]
    upm = font["head"].unitsPerEm
    advance = font["hmtx"][glyph][0]
    return ((x0 + x1) / 2 - advance / 2) / upm, (x1 - x0) / upm, (y1 - y0) / upm


def candidates(font, ch):
    cmap = font.getBestCmap()
    nominal = cmap.get(ord(ch))
    if nominal is None:
        return {}
    out = {"horizontal": glyph_figures(font, nominal)}
    vertical = vert_map(font).get(nominal)
    if vertical is not None and vertical != nominal:
        out["vertical"] = glyph_figures(font, vertical)
    order = font.getGlyphOrder()
    drawn = extract_metrics.substituted(extract_metrics.vert_lookups(font), order.index(nominal), True)
    if order[drawn] not in (nominal, vertical):
        out["powerpoint"] = glyph_figures(font, order[drawn])
    return out


def ink_runs(mask):
    """Runs of rows holding ink: [(start, end)], end exclusive."""
    rows = mask.any(axis=1)
    runs, start = [], None
    for i, r in enumerate(rows):
        if r and start is None:
            start = i
        elif not r and start is not None:
            runs.append((start, i))
            start = None
    if start is not None:
        runs.append((start, len(rows)))
    return runs


def marks_in(pix, bx, size):
    """Each mark between ideographs in `bx`: its ink figures in em."""
    scale = ZOOM
    x0, y0 = int(bx["x"] * scale), int(bx["y"] * scale)
    x1, y1 = int((bx["x"] + bx["w"]) * scale), int((bx["y"] + bx["h"]) * scale)
    img = np.frombuffer(pix.samples, dtype=np.uint8).reshape(pix.height, pix.width, pix.n)[y0:y1, x0:x1, :3]
    mask = img.min(axis=2) < 128
    em = size * scale
    # The ideographs are the runs at least 0.6 em tall and 0.45 em wide (a bracket or a parenthesis is
    # one or the other in either form); a mark is every ink between two.
    def wide(r):
        cols = np.where(mask[r[0]:r[1]].any(axis=0))[0]
        return cols.max() + 1 - cols.min() >= 0.45 * em

    runs = ink_runs(mask)
    ideographs = [r for r in runs if r[1] - r[0] >= 0.6 * em and wide(r)]
    if not ideographs:
        return []
    cols = np.where(mask[ideographs[0][0]:ideographs[0][1]].any(axis=0))[0]
    centre = (cols.min() + cols.max() + 1) / 2
    out = []
    for (a0, a1), (b0, b1) in zip(ideographs, ideographs[1:]):
        region = mask[a1:b0]
        ys, xs = np.where(region)
        if len(ys) == 0:
            out.append(None)
            continue
        mid = (b0 - a1) / 2
        out.append({
            "dx": round(((xs.min() + xs.max() + 1) / 2 - centre) / em, 3),
            "dy": round(((ys.min() + ys.max() + 1) / 2 - mid) / em, 3),
            "w": round((xs.max() + 1 - xs.min()) / em, 3),
            "h": round((ys.max() + 1 - ys.min()) / em, 3),
        })
    return out


def rule_named(font, ch, name):
    """Whether the PDF names `ch`'s glyph as the rule's glyph would be named: PowerPoint names a
    glyph by one of the code points the face maps to it, not always the same one (Noto names
    `日` U+2F47, the lowest, and Hiragino Sans names `〈` U+3008, not U+2329), and a glyph the
    face maps nothing to by a code point of no relation to it (Noto Sans CJK JP's vertical `：`
    as U+FFAE), so a glyph with code points is matched by any of them and one without by a name
    that is none of the nominal glyph's."""
    cmap = font.getBestCmap()
    order = font.getGlyphOrder()
    gid = {n: i for i, n in enumerate(order)}
    codes = {}
    for cp, n in cmap.items():
        codes.setdefault(gid[n], set()).add(cp)
    nominal = gid[cmap[ord(ch)]]
    drawn = extract_metrics.substituted(extract_metrics.vert_lookups(font), nominal, True)
    if drawn in codes:
        return ord(name) in codes[drawn]
    return ord(name) not in codes[nominal]


def classify(mark, cands):
    """The candidate form whose glyph's (dx, width, height) lies nearest the mark's."""
    best = None
    for form, fig in cands.items():
        if fig is None:
            continue
        d = (mark["dx"] - fig[0]) ** 2 + (mark["w"] - fig[1]) ** 2 + (mark["h"] - fig[2]) ** 2
        if best is None or d < best[1]:
            best = (form, d)
    if best is None:
        return None
    if len([f for f in cands.values() if f is not None]) == 1:
        return f"{best[0]} (only form)"
    return best[0]


if os.path.exists(os.path.join(OUT, "forms", "deck.pdf")):
    fonts = {}
    forms = []
    pages = {}
    for bx in BOXES["forms"]:
        if bx["slide"] not in pages:
            pg = page("forms", bx["slide"])
            pages[bx["slide"]] = (pg.get_pixmap(matrix=fitz.Matrix(ZOOM, ZOOM), alpha=False), chars(pg))
        pix, found = pages[bx["slide"]]
        marks = [c for c in bx.get("text", BOXES["forms_text"]) if c != "日"]
        face = bx["face"]
        if face not in fonts:
            fonts[face] = face_file(face)
        font = fonts[face]
        inside = [c for c in found if bx["x"] - 1 <= c["x"] <= bx["x"] + bx["w"] + 1]
        pdf_fonts = sorted({c["font"] for c in inside})
        # The PDF's names of the marks, in column order: every character but the ideograph,
        # which PowerPoint names U+65E5 or U+2F47.
        names = [c["c"] for c in sorted(inside, key=lambda c: c["y"]) if c["c"] not in "日⽇"]
        read = marks_in(pix, bx, bx["size"])
        entry = {"label": bx["label"], "face": face, "lang": bx["lang"], "pdf_fonts": pdf_fonts,
                 "face_file_found": font is not None, "marks": {}}
        for ch, mark in zip(marks, read):
            if mark is None:
                entry["marks"][ch] = None
                continue
            cands = candidates(font, ch) if font is not None else {}
            entry["marks"][ch] = mark | {
                "form": classify(mark, cands),
                "candidates": {k: [round(v, 3) for v in f] for k, f in cands.items() if f is not None},
            }
            if len(names) == len(marks) and font is not None and ord(ch) in font.getBestCmap():
                name = names[marks.index(ch)]
                entry["marks"][ch] |= {"pdf_name": f"U+{ord(name):04X}",
                                       "named_as_rule": rule_named(font, ch, name)}
        if len(read) != len(marks):
            entry["note"] = f"{len(read)} marks read for {len(marks)}"
        forms.append(entry)
    readings["forms"] = forms

with open(DEST, "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
    f.write("\n")
print("wrote", DEST)
