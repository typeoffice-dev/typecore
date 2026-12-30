"""Writes chart-drawing.pptx and chart-drawing.json into <out-dir>: one deck of the charts of all modules.

One chart a slide, its plot area filled magenta, in the order of the modules below. chart-drawing.json holds
what each slide states.

Usage: python3 make_deck.py <out-dir> [<module>[:<first case>] ...], with the folder of probe_deck.py on PYTHONPATH.
Modules that are named are written from their first case on, or from the one stated; without names all are.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "side-legend")]

import bubbles  # noqa: E402
import dates  # noqa: E402
import errors  # noqa: E402
import forecasts  # noqa: E402
import layers  # noqa: E402
import pairs  # noqa: E402
import probe_deck  # noqa: E402
import radars  # noqa: E402
import scales  # noqa: E402
import scatters  # noqa: E402
import tiers  # noqa: E402
import ties  # noqa: E402
from chart_parts import filled  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

MODULES = (radars, layers, scatters, errors, ties, bubbles, scales, dates, forecasts, pairs, tiers)
# The deck whose masters the slides stand on, in the repository that holds probe_deck.py.
BASE = os.path.join(os.path.dirname(probe_deck.__file__), "..", "consistency", "decks", "05_charts.pptx")
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_NS = "http://schemas.openxmlformats.org/drawingml/2006/chart"
NS = (
    f'xmlns:c="{CHART_NS}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
PLOT = "FF00FF"
# The plot area a layout of its own states, in shares of the frame.
BOX = (0.3, 0.2, 0.5, 0.6)


def turned_box(states):
    """How the box of a 3D chart is turned."""
    if "solid" not in states:
        return ""
    angles = '<c:rAngAx val="0"/><c:perspective val="30"/>' if "perspective" in states else '<c:rAngAx val="1"/>'
    return f'<c:view3D><c:rotX val="15"/><c:rotY val="20"/>{angles}</c:view3D>'


def part(module, stated):
    """The chart part of one slide."""
    states = stated.get("states", ())
    title = '<c:autoTitleDeleted val="1"/>'
    if "title" in states:
        run = '<a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Title</a:t></a:r></a:p>'
        title = f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/>{run}</c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>'
    text = f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{stated["size"] * 100}"><a:latin typeface="{stated.get("face", "Calibri")}"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
    side = next((state.split()[1] for state in states if state.startswith("legend ")), None)
    legend = f'<c:legend><c:legendPos val="{side}"/><c:overlay val="0"/>{text}</c:legend>' if side else ""
    target = next((state.split()[0] for state in states if state in ("inner box", "outer box")), None)
    place = "<c:layout/>"
    if target:
        sides = "".join(f'<c:{name} val="{share}"/>' for name, share in zip("xywh", stated.get("box", BOX)))
        place = f'<c:layout><c:manualLayout><c:layoutTarget val="{target}"/><c:xMode val="edge"/><c:yMode val="edge"/>{sides}</c:manualLayout></c:layout>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:date1904 val="0"/><c:roundedCorners val="0"/><c:chart>{title}{turned_box(states)}<c:plotArea>{place}{module.chart(stated)}{filled(PLOT)}</c:plotArea>'
        f'{legend}<c:plotVisOnly val="1"/><c:dispBlanksAs val="{'zero' if 'zeros' in states else 'gap'}"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{text}</c:chartSpace>'
    ).encode()


def slide(number, module, stated):
    frame = (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(*stated["frame"], "p:xfrm")}<a:graphic><a:graphicData uri="{CHART_NS}"><c:chart xmlns:c="{CHART_NS}" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, f"../charts/chart{number}.xml"))
    return Slide(slide_xml(frame), rels, parts={f"ppt/charts/chart{number}.xml": (CHART_TYPE, part(module, stated))})


def main():
    out, *named = sys.argv[1:]
    os.makedirs(out, exist_ok=True)
    first = dict((name.split(":") + ["0"])[:2] for name in named)
    chosen = [module for module in MODULES if not named or module.__name__ in first]
    cases = [(module, stated) for module in chosen for stated in module.CASES[int(first.get(module.__name__, 0)) :]]
    write_deck(BASE, os.path.join(out, "chart-drawing.pptx"), [slide(i + 1, *case) for i, case in enumerate(cases)])
    with open(os.path.join(out, "chart-drawing.json"), "w") as f:
        json.dump([{"group": module.__name__, **stated} for module, stated in cases], f, indent=1, ensure_ascii=False)
    print(len(cases), "slides:", ", ".join(f"{sum(held is module for held, _ in cases)} of {module.__name__}" for module in chosen))


if __name__ == "__main__":
    main()
