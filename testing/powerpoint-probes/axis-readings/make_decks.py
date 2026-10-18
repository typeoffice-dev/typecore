"""Writes the decks of the axis-readings probe (plan 03 T16i): where a secondary value axis stands
and what room it takes, and which dividers a multi-level category axis draws.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx and <out dir>/cases.json, what each slide of each deck states.

- `side`: a column chart on the first pair of axes (value axis 2 up the left) and a line on a
  second pair whose category axis 3 (deleted) and value axis 4 state the orientation, `crosses`
  and `axPos` named in the case.
- `side-room`: the same with the second value axis's labels, title and the first pair's variants.
- `levels`: columns over a two-level category axis, one case for each tick mark setting.
Every chart colours its parts so a slide reads back from the PDF: the plot area magenta, the
first value axis grey with dark labels, the second value axis green with green labels.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROBES = os.path.dirname(HERE)
sys.path.insert(0, PROBES)
sys.path.insert(0, os.path.join(PROBES, "unprobed-rows"))

import chart_decks as cd  # noqa: E402
from parts import CHART_REL, CHART_TYPE, layout_rels  # noqa: E402
from probe_deck import Slide, deck_at, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]
CASES = {}
GREEN, GREY, PLOT = "00A000", "808080", "FF00FF"


def deck(name, cases):
    """`cases` is a list of `(description, chart part)`."""
    slides = []
    for i, (_, part) in enumerate(cases):
        frame = (
            '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(36, 36, 648, 333, "p:xfrm")}'
            '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
            '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
            "</a:graphicData></a:graphic></p:graphicFrame>"
        )
        slides.append(Slide(slide_xml(frame), layout_rels(("rId2", CHART_REL, f"../charts/chart{i + 1}.xml")),
                            parts={f"ppt/charts/chart{i + 1}.xml": (CHART_TYPE, part)}))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"), slides)
    CASES[name] = [d for d, _ in cases]


def txpr(rgb, size=1000):
    return (f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"><a:solidFill>'
            f'<a:srgbClr val="{rgb}"/></a:solidFill><a:latin typeface="Calibri"/></a:defRPr></a:pPr>'
            '<a:endParaRPr lang="en-US"/></a:p></c:txPr>')


def title(text, rgb, size=1000, turn="-5400000"):
    return (f'<c:title><c:tx><c:rich><a:bodyPr rot="{turn}" vert="horz"/><a:lstStyle/><a:p><a:pPr>'
            f'<a:defRPr sz="{size}"/></a:pPr><a:r><a:rPr lang="en-US" sz="{size}"><a:solidFill>'
            f'<a:srgbClr val="{rgb}"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
            '</c:rich></c:tx><c:overlay val="0"/></c:title>')


def line(rgb, w=25400):
    return f'<c:spPr><a:ln w="{w}"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>'


def crosses(kind):
    """`kind` is `autoZero`, `min`, `max` or a number for `crossesAt`."""
    if kind == "omit":
        return ""
    if isinstance(kind, (int, float)):
        return f'<c:crossesAt val="{kind}"/>'
    return f'<c:crosses val="{kind}"/>'


def cat_axis(id_, cross, *, delete=False, orientation="minMax", pos="b", crosses_="autoZero", ticks="none",
             labels="nextTo", rgb="000000", extra="", tail=None):
    tail = tail or ('<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>')
    return (f'<c:catAx><c:axId val="{id_}"/><c:scaling><c:orientation val="{orientation}"/></c:scaling>'
            f'<c:delete val="{int(delete)}"/><c:axPos val="{pos}"/><c:majorTickMark val="{ticks}"/>'
            f'<c:minorTickMark val="none"/><c:tickLblPos val="{labels}"/>{line(rgb)}{txpr(rgb)}{extra}'
            f'<c:crossAx val="{cross}"/>{crosses(crosses_)}{tail}</c:catAx>')


def val_axis(id_, cross, top, *, pos="l", crosses_="autoZero", rgb=GREY, label_rgb="404040", size=1000,
             head="", labels="nextTo", orientation="minMax", ticks="out", width=25400):
    return (f'<c:valAx><c:axId val="{id_}"/><c:scaling><c:orientation val="{orientation}"/><c:max val="{top}"/>'
            f'<c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{head}'
            '<c:numFmt formatCode="General" sourceLinked="1"/>'
            f'<c:majorTickMark val="{ticks}"/><c:minorTickMark val="none"/><c:tickLblPos val="{labels}"/>'
            f'{line(rgb, width)}{txpr(label_rgb, size)}<c:crossAx val="{cross}"/>{crosses(crosses_)}'
            f'<c:crossBetween val="between"/><c:majorUnit val="{top // 4}"/></c:valAx>')


def plot_fill():
    return f'<c:spPr><a:solidFill><a:srgbClr val="{PLOT}"/></a:solidFill></c:spPr>'


def combo(*, first_cat="", first_val="", second_cat="", second_val=""):
    plot = (cd.bar_group() + cd.line_group()
            + (first_cat or cat_axis(1, 2)) + (first_val or val_axis(2, 1, 40))
            + (second_cat or cat_axis(3, 4, delete=True)) + (second_val or val_axis(4, 3, 80, pos="r", crosses_="max", rgb=GREEN, label_rgb=GREEN))
            + plot_fill())
    return cd.space(plot)


def side(orientation, crosses_, pos="r", delete=True, **look):
    return combo(second_cat=cat_axis(3, 4, delete=delete, orientation=orientation),
                 second_val=val_axis(4, 3, 80, pos=pos, crosses_=crosses_, rgb=GREEN, label_rgb=GREEN, **look))


SIDE = [
    ("secondary category minMax, value axis crosses max, axPos r", side("minMax", "max")),
    ("secondary category maxMin, value axis crosses max, axPos r", side("maxMin", "max")),
    ("secondary category minMax, value axis crosses autoZero, axPos r", side("minMax", "autoZero")),
    ("secondary category maxMin, value axis crosses autoZero, axPos r", side("maxMin", "autoZero")),
    ("secondary category minMax, value axis crosses min, axPos r", side("minMax", "min")),
    ("secondary category maxMin, value axis crosses min, axPos r", side("maxMin", "min")),
    ("secondary category minMax, value axis crossesAt 1, axPos r", side("minMax", 1)),
    ("secondary category minMax, value axis crossesAt 5, axPos r", side("minMax", 5)),
    ("secondary category maxMin, value axis crossesAt 1, axPos r", side("maxMin", 1)),
    ("secondary category maxMin, value axis crossesAt 5, axPos r", side("maxMin", 5)),
    ("secondary category maxMin, value axis crosses max, axPos l", side("maxMin", "max", pos="l")),
    ("secondary category minMax, value axis crosses max, axPos l", side("minMax", "max", pos="l")),
    ("secondary category maxMin shown (not deleted), value axis crosses max", side("maxMin", "max", delete=False)),
    ("secondary category minMax shown (not deleted), value axis crosses max", side("minMax", "max", delete=False)),
]
SIDE += [
    ("secondary category minMax, value axis states no crosses", side("minMax", "omit")),
    ("secondary category maxMin, value axis states no crosses", side("maxMin", "omit")),
]
deck("side", SIDE)


ROOM = [
    ("left: maxMin, crosses max; no labels on either side but the first value axis",
     side("maxMin", "max", labels="none")),
    ("left: maxMin, crosses max; 18 pt labels", side("maxMin", "max", size=1800)),
    ("left: maxMin, crosses max; 18 pt labels, no first-axis labels",
     combo(first_val=val_axis(2, 1, 40, labels="none"), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, size=1800))),
    ("left: maxMin, crosses max; title 'SECOND' 14 pt",
     side("maxMin", "max", head=title("SECOND", GREEN, 1400))),
    ("left: maxMin, crosses max; title 'SECOND' 14 pt, 18 pt labels",
     side("maxMin", "max", head=title("SECOND", GREEN, 1400), size=1800)),
    ("left: maxMin, crosses max; both value axes titled (first 'FIRST')",
     combo(first_val=val_axis(2, 1, 40, head=title("FIRST", "000000", 1400)),
           second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN,
                               head=title("SECOND", GREEN, 1400)))),
    ("right: minMax, crosses max; title 'SECOND' 14 pt, 18 pt labels",
     side("minMax", "max", head=title("SECOND", GREEN, 1400, "5400000"), size=1800)),
    ("both on the right: first category maxMin, second minMax crosses max",
     combo(first_cat=cat_axis(1, 2, orientation="maxMin"))),
    ("first on the right (category maxMin), second on the left (maxMin, crosses max)",
     combo(first_cat=cat_axis(1, 2, orientation="maxMin"), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"))),
    ("left: maxMin, crosses max; tickLblPos high on the second value axis",
     side("maxMin", "max", labels="high")),
    ("left: maxMin, crosses max; tickLblPos low on the second value axis",
     side("maxMin", "max", labels="low")),
    ("left: maxMin, crosses max; second value axis ticks cross",
     side("maxMin", "max", ticks="cross")),
]
deck("side-room", ROOM)


STEP = [
    ("left: first labels 18 pt, second 10 pt",
     combo(first_val=val_axis(2, 1, 40, size=1800), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN))),
    ("left: first labels 10 pt of four digits (0 to 4000)",
     combo(first_val=val_axis(2, 1, 4000), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN))),
    ("left: second labels 10 pt of four digits (0 to 8000)",
     combo(second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 8000, crosses_="max", rgb=GREEN, label_rgb=GREEN))),
    ("left: first ticks none, second out",
     combo(first_val=val_axis(2, 1, 40, ticks="none"), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN))),
    ("left: first ticks cross, second none",
     combo(first_val=val_axis(2, 1, 40, ticks="cross"), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, ticks="none"))),
    ("left: first title FIRST 14 pt only",
     combo(first_val=val_axis(2, 1, 40, head=title("FIRST", "000000", 1400)),
           second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN))),
    ("left: first title FIRST 14 pt only, first labels none",
     combo(first_val=val_axis(2, 1, 40, head=title("FIRST", "000000", 1400), labels="none"),
           second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN))),
    ("left: second title SECOND 14 pt, second labels none",
     combo(second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, labels="none",
                               head=title("SECOND", GREEN, 1400)))),
    ("both right: first FIRST 14 pt, second 18 pt labels and SECOND 14 pt",
     combo(first_cat=cat_axis(1, 2, orientation="maxMin"),
           first_val=val_axis(2, 1, 40, head=title("FIRST", "000000", 1400, "5400000")),
           second_val=val_axis(4, 3, 80, pos="r", crosses_="max", rgb=GREEN, label_rgb=GREEN, size=1800,
                               head=title("SECOND", GREEN, 1400, "5400000")))),
    ("left: first gridlines, second gridlines",
     combo(first_val=val_axis(2, 1, 40, head="<c:majorGridlines/>"),
           second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN,
                               head='<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="00FFFF"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>'))),
]
deck("side-step", STEP)


deck("side-width", [
    ("left: both value axis lines 0.75 pt",
     combo(first_val=val_axis(2, 1, 40, width=9525), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, width=9525))),
    ("left: first 0.75 pt, second 6 pt",
     combo(first_val=val_axis(2, 1, 40, width=9525), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, width=76200))),
    ("left: first 6 pt, second 0.75 pt",
     combo(first_val=val_axis(2, 1, 40, width=76200), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
           second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, width=9525))),
])


# Multi-level category labels: columns over two (and three) levels, the axis stating each tick mark.
def multi_ref(levels, count):
    """`levels` lists the outer levels, each a list of `(idx, label)`."""
    inner = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(cd.CATEGORIES[:count]))
    outer = "".join(
        "<c:lvl>" + "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in lvl) + "</c:lvl>" for lvl in levels)
    return (f'<c:multiLvlStrRef><c:f>Sheet1!$A$2:$C$7</c:f><c:multiLvlStrCache><c:ptCount val="{count}"/>'
            f'<c:lvl>{inner}</c:lvl>{outer}</c:multiLvlStrCache></c:multiLvlStrRef>')


TWO = [[(0, "H1"), (3, "H2")]]
THREE = [[(0, "A"), (2, "B"), (4, "C")], [(0, "X"), (4, "Y")]]


def levels(ticks="none", minor="none", outer=TWO, bar=False, axis_line=True, extra="", skip="", lines=True):
    cat = multi_ref(outer, 5)
    if bar:
        group = ('<c:barChart><c:barDir val="bar"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
                 + cd.bar_series(cat)
                 + '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>')
        cpos, vpos = "l", "b"
    else:
        group = cd.bar_group(cat)
        cpos, vpos = "b", "l"
    ln = line("000000") if axis_line else '<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>'
    cat_ax = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling>'
              f'<c:delete val="0"/><c:axPos val="{cpos}"/><c:majorTickMark val="{ticks}"/>'
              f'<c:minorTickMark val="{minor}"/><c:tickLblPos val="nextTo"/>{ln}{txpr("000000")}'
              f'<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/>'
              f'<c:lblOffset val="100"/>{skip}<c:noMultiLvlLbl val="0"/></c:catAx>')
    val_ax = val_axis(2, 1, 40, pos=vpos, ticks="none", label_rgb="404040")
    return cd.space(group + cat_ax + val_ax + plot_fill())


LEVELS = [
    ("two levels, majorTickMark none", levels("none")),
    ("two levels, majorTickMark out", levels("out")),
    ("two levels, majorTickMark in", levels("in")),
    ("two levels, majorTickMark cross", levels("cross")),
    ("two levels, majorTickMark none, minorTickMark out", levels("none", "out")),
    ("two levels, majorTickMark out, no axis line", levels("out", axis_line=False)),
    ("two levels, majorTickMark none, no axis line", levels("none", axis_line=False)),
    ("two levels, majorTickMark out, tickMarkSkip 2", levels("out", skip='<c:tickMarkSkip val="2"/>')),
    ("two levels, majorTickMark none, tickMarkSkip 2", levels("none", skip='<c:tickMarkSkip val="2"/>')),
    ("three levels, majorTickMark none", levels("none", outer=THREE)),
    ("three levels, majorTickMark out", levels("out", outer=THREE)),
    ("bar chart, two levels, majorTickMark none", levels("none", bar=True)),
    ("bar chart, two levels, majorTickMark out", levels("out", bar=True)),
    ("bar chart, two levels, majorTickMark in", levels("in", bar=True)),
    ("bar chart, two levels, majorTickMark cross", levels("cross", bar=True)),
]
deck("levels", LEVELS)

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
