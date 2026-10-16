"""Writes the EMF pen width probe decks: metafiles that stroke horizontal lines with pens of
known widths under each mapping mode, placed as pictures at three scales.

Each metafile's reference device is 500 x 300 pixels over 132 x 79 mm (about 96 dpi; the
`text-300dpi` mode states 1563 x 938 pixels over the same millimetres). It strokes lines
from x 50 to 450 device pixels (96 dpi pixels) at y 30, 70, ... 270, each with a pen of its own
width in logical units: 0, 1 and 3, then the widths that make 2, 6, 12 and 24 pixels of the
reference device under the mapping mode. A pen is `EMR_CREATEPEN` (`pen`), or `EMR_EXTCREATEPEN`
geometric (`geometric`) or cosmetic (`cosmetic`).

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/emf-pen-<scale>.pptx and manifest.json (each slide's mode, pen kind and
widths).
"""

import json
import os
import struct
import sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the base deck, deleted when the feature deck took its check over.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"
OUT = sys.argv[1]

DEVICE = (500, 300)
MILLIMETRES = (132, 79)
FRAME = (13229, 7938)  # 0.01 mm: the device at 96 dpi
LINE_Y = [30 + 40 * i for i in range(7)]
TARGET_PX = [2, 6, 12, 24]
EMU_PER_PX = 9525

MM_TEXT, MM_LOMETRIC, MM_HIMETRIC, MM_TWIPS, MM_ISOTROPIC, MM_ANISOTROPIC = 1, 2, 3, 6, 7, 8

# mode name -> (map mode, window ext, viewport ext, y up, device size, device px per logical unit)
PX_PER_MM = DEVICE[0] / MILLIMETRES[0]
MODES = {
    "text": (MM_TEXT, None, None, False, DEVICE, 1.0),
    "lometric": (MM_LOMETRIC, None, None, True, DEVICE, 0.1 * PX_PER_MM),
    "himetric": (MM_HIMETRIC, None, None, True, DEVICE, 0.01 * PX_PER_MM),
    "twips": (MM_TWIPS, None, None, True, DEVICE, 25.4 / 1440 * PX_PER_MM),
    "anisotropic-half": (MM_ANISOTROPIC, (1000, 600), (500, 300), False, DEVICE, 0.5),
    "anisotropic-double": (MM_ANISOTROPIC, (250, 150), (500, 300), False, DEVICE, 2.0),
    "isotropic-double": (MM_ISOTROPIC, (250, 150), (500, 300), False, DEVICE, 2.0),
    "text-300dpi": (MM_TEXT, None, None, False, (1563, 938), 1.0),
}
KINDS = ["pen", "geometric", "cosmetic"]
SCALES = {"x0.5": 0.5, "x1": 1.0, "x1.8": 1.8}
COLOUR = 0x007A3D1A  # COLORREF 1A3D7A


def record(kind, payload):
    return struct.pack("<II", kind, 8 + len(payload)) + payload


def metafile(mode, kind):
    map_mode, window, viewport, y_up, device, px_per_unit = MODES[mode]
    # Device pixels of this metafile per 96 dpi pixel of the drawing.
    dev_scale = device[0] / DEVICE[0]
    widths = [0, 1, 3] + [round(t * dev_scale / px_per_unit) for t in TARGET_PX]
    body = [record(17, struct.pack("<I", map_mode))]
    if window:
        body.append(record(9, struct.pack("<ii", *window)))
        body.append(record(11, struct.pack("<ii", *viewport)))

    def logical(px):
        return round(px * dev_scale / px_per_unit)

    for i, (width, y) in enumerate(zip(widths, LINE_Y)):
        handle = i + 1
        if kind == "pen":
            body.append(record(38, struct.pack("<IIiiI", handle, 0, width, 0, COLOUR)))
        else:
            style = 0x00010000 if kind == "geometric" else 0
            body.append(
                record(95, struct.pack("<IIIII6I", handle, 0, 0, 0, 0, style, width, 0, COLOUR, 0, 0))
            )
        body.append(record(37, struct.pack("<I", handle)))
        ly = -logical(y) if y_up else logical(y)
        body.append(record(27, struct.pack("<ii", logical(50), ly)))
        body.append(record(54, struct.pack("<ii", logical(450), ly)))
        body.append(record(37, struct.pack("<I", 0x80000007)))  # BLACK_PEN, so the pen can go
        body.append(record(40, struct.pack("<I", handle)))
    body.append(record(14, struct.pack("<III", 0, 16, 20)))
    records = len(body) + 1
    size = 88 + sum(len(r) for r in body)
    header = struct.pack(
        "<II4i4iIIIIHHIII2i2i",
        1, 88,
        0, 0, device[0] - 1, device[1] - 1,
        0, 0, FRAME[0], FRAME[1],
        0x464D4520, 0x10000, size, records, len(widths) + 1, 0, 0, 0, 0,
        device[0], device[1], MILLIMETRES[0], MILLIMETRES[1],
    )
    return header + b"".join(body), widths


SLIDE = (
    "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
    '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
    '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/>'
    '</p:nvGrpSpPr><p:grpSpPr/><p:pic><p:nvPicPr><p:cNvPr id="2" name="{name}"/><p:cNvPicPr/>'
    '<p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdMetafile"/><a:stretch><a:fillRect/>'
    '</a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/>'
    '</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree>'
    "</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
)


def slide(index, name, emf, box):
    media = f"pen{index}.emf"
    x, y, cx, cy = box
    rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"),
        ("rIdMetafile", IMAGE_REL, f"../media/{media}"),
    )
    return Slide(SLIDE.format(name=name, x=x, y=y, cx=cx, cy=cy), rels, {media: emf})


def main():
    os.makedirs(OUT, exist_ok=True)
    manifest = {}
    for scale_name, scale in SCALES.items():
        slides = []
        entries = []
        for mode in MODES:
            for kind in KINDS:
                emf, widths = metafile(mode, kind)
                box = (
                    457200,
                    457200,
                    round(DEVICE[0] * scale * EMU_PER_PX),
                    round(DEVICE[1] * scale * EMU_PER_PX),
                )
                slides.append(slide(len(slides) + 1, f"{mode} {kind}", emf, box))
                entries.append({"mode": mode, "kind": kind, "widths": widths, "box_emu": box})
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, f"emf-pen-{scale_name}.pptx"), slides)
        manifest[f"emf-pen-{scale_name}"] = {"scale": scale, "slides": entries}
    with open(os.path.join(OUT, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
