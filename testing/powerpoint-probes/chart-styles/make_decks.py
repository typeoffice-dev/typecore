"""Writes the decks named, or all of them, into <out-dir>, each with a json of what its slides state.

Usage: python3 make_decks.py <out-dir> <prefix> [<deck> ...], with the folder of probe_deck.py on PYTHONPATH.
"""

import json
import os
import re
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "side-legend")]

import cases  # noqa: E402
import forms  # noqa: E402
import kinds  # noqa: E402
import probe_deck  # noqa: E402
import solids  # noqa: E402
import themes  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(os.path.dirname(probe_deck.__file__), "..", "consistency", "decks", "05_charts.pptx")
OLDER = os.path.join(HERE, "..", "..", "..", "crates", "typecore-render", "src", "chart", "tests", "office-2007-theme.xml")
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_NS = "http://schemas.openxmlformats.org/drawingml/2006/chart"
NS = (
    f'xmlns:c="{CHART_NS}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
SIDE = 64
DECKS = {**cases.DECKS, **forms.DECKS, **solids.DECKS}
FORMATS = {"told": themes.TOLD, "dark": themes.TOLD, "faint": themes.FAINT, "shadowed": themes.SHADOWED, "pictured": themes.PICTURED, "dashed": themes.DASHED, "doubled": themes.DOUBLED, "centred": themes.CENTRED, "graded": themes.GRADED, "hatched": themes.HATCHED, "bare": themes.BARE}


def dense(picture, dpi):
    """The PNG `picture` stating `dpi` pixels to the inch."""
    held = struct.pack(">IIB", *[round(dpi / 0.0254)] * 2, 1)
    stated = struct.pack(">I", 9) + b"pHYs" + held + struct.pack(">I", zlib.crc32(b"pHYs" + held))
    # Behind the signature and the header, whose chunk holds 13 bytes.
    return picture[:33] + stated + picture[33:]


def pictured(rgb, width=SIDE, height=SIDE, dpi=None):
    """A picture framed in black whose top left quarter is `rgb`, the rest a paler one, a white dot low on the right, stating
    `dpi` pixels to the inch where it is given."""
    pale = tuple((c + 255) // 2 for c in rgb)

    def at(x, y):
        if x < 2 or y < 2 or x >= width - 2 or y >= height - 2:
            return (0, 0, 0)
        across, down = x * SIDE // width, y * SIDE // height
        if 44 <= across < 54 and 44 <= down < 54:
            return (255, 255, 255)
        return rgb if across < SIDE // 2 and down < SIDE // 2 else pale

    drawn = png(width, height, at)
    return dense(drawn, dpi) if dpi else drawn


PICTURES = {"told-chart.png": pictured((30, 150, 50)), "told-theme.png": pictured((200, 30, 30))}


def view(stated):
    if stated.get("seen"):
        return stated["seen"]
    if stated.get("view"):
        across, turn, far = stated["view"]
        return f'<c:view3D><c:rotX val="{across}"/><c:rotY val="{turn}"/><c:rAngAx val="0"/><c:perspective val="{far}"/></c:view3D>'
    return kinds.view(stated["kind"])


def part(stated):
    """The chart part of one slide."""
    text = '<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
    plot = stated["plot"] or kinds.KINDS[stated["kind"]]()
    style = f'<c:style val="{stated["style"]}"/>' if stated["style"] else ""
    # What the boxes of the chart state for their look: of its title, its plot area, its legend and of the chart itself.
    boxes = stated.get("boxes", {})
    title = '<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Title of it</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/>' + boxes["title"] + "</c:title>" if "title" in boxes else ""
    # A chart read for how far its slices stand away has no legend, unless it is there for it.
    legend = f'<c:legend><c:legendPos val="r"/><c:overlay val="0"/>{boxes.get("legend", "")}</c:legend>'
    if stated["frame"] != list(cases.FRAME) and "legend" not in stated["states"]:
        legend = ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:date1904 val="0"/><c:roundedCorners val="0"/>{style}<c:chart>{title}<c:autoTitleDeleted val="{int(not title)}"/>{view(stated)}{stated.get("walls", "")}'
        f'<c:plotArea><c:layout/>{plot}{boxes.get("plot", "")}</c:plotArea>{legend}<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>{boxes.get("chart", "")}{text}</c:chartSpace>'
    ).encode()


def slide(number, stated):
    frame = (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(*stated["frame"], "p:xfrm")}<a:graphic><a:graphicData uri="{CHART_NS}"><c:chart xmlns:c="{CHART_NS}" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, f"../charts/chart{number}.xml"))
    written = part(stated)
    media = {}
    if b"r:embed" in written:
        # A slide that names the size of its picture holds one of its own.
        own = stated.get("picture")
        name, picture = (f"told-chart{number}.png", pictured((30, 150, 50), *own)) if own else ("told-chart.png", PICTURES["told-chart.png"])
        media = {name: picture}
    made = Slide(slide_xml(frame), rels, media, {f"ppt/charts/chart{number}.xml": (CHART_TYPE, written)})
    return made, {f"ppt/charts/_rels/chart{number}.xml.rels": relationships(("rId1", IMAGE_REL, f"../media/{name}")) for name in media}


def themed(name):
    """The parts a theme writes anew in the base deck, and its relationships."""
    pictured_rels = {"ppt/theme/_rels/theme1.xml.rels": relationships(("rId1", IMAGE_REL, "../media/told-theme.png"))}
    if name == "older":
        return themes.replaced(BASE, own=open(OLDER, encoding="utf-8").read()), {}
    return themes.replaced(BASE, themes.colours(), FORMATS[name], dark_map=name == "dark"), pictured_rels if name == "pictured" else {}


def main():
    out, prefix, *named = sys.argv[1:]
    os.makedirs(out, exist_ok=True)
    for name in named or DECKS:
        theme, stated = DECKS[name]
        replace, extra = themed(theme)
        slides = []
        for number, one in enumerate(stated, 1):
            made, related = slide(number, one)
            slides.append(made)
            extra.update({path: body.encode() for path, body in related.items()})
        if theme == "pictured":
            slides[0].media = {**slides[0].media, "told-theme.png": PICTURES["told-theme.png"]}
        path = os.path.join(out, f"{prefix}{name}.pptx")
        write_deck(BASE, path, slides, replace, extra)
        with open(os.path.join(out, f"{prefix}{name}.json"), "w", encoding="utf-8") as told:
            json.dump([{"theme": theme, **one, "part": re.sub(r"^<\?xml.*?\?>\n", "", part(one).decode())} for one in stated], told, indent=1, ensure_ascii=False)
        print(f"{prefix}{name}: {len(slides)} slides")


if __name__ == "__main__":
    main()
