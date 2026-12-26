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
from datetime import date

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
    """`cases` is a list of `(description, chart part)`, and the chart's width and height, pt, where it
    is not the slides' own."""
    slides = []
    for i, (_, part, *size) in enumerate(cases):
        width, height = size[0] if size else (648, 333)
        frame = (
            '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(36, 36, width, height, "p:xfrm")}'
            '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
            '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
            "</a:graphicData></a:graphic></p:graphicFrame>"
        )
        slides.append(Slide(slide_xml(frame), layout_rels(("rId2", CHART_REL, f"../charts/chart{i + 1}.xml")),
                            parts={f"ppt/charts/chart{i + 1}.xml": (CHART_TYPE, part)}))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"), slides)
    CASES[name] = [case[0] for case in cases]


def txpr(rgb, size=1000, face="Calibri"):
    return (f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"><a:solidFill>'
            f'<a:srgbClr val="{rgb}"/></a:solidFill><a:latin typeface="{face}"/></a:defRPr></a:pPr>'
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


MORE = [
    ("minMax, crossesAt 6", side("minMax", 6)),
    ("minMax, crossesAt 3.5", side("minMax", 3.5)),
    ("minMax, crossesAt 0", side("minMax", 0)),
    ("maxMin, crossesAt 6", side("maxMin", 6)),
    ("maxMin, crossesAt 3", side("maxMin", 3)),
    ("minMax, crossesAt 3, 18 pt labels, title SECOND", combo(
        second_cat=cat_axis(3, 4, delete=True), second_val=val_axis(
            4, 3, 80, crosses_=3, rgb=GREEN, label_rgb=GREEN, size=1800, head=title("SECOND", GREEN, 1400)))),
    ("minMax, crossesAt 1, 18 pt labels, title SECOND", combo(
        second_cat=cat_axis(3, 4, delete=True), second_val=val_axis(
            4, 3, 80, crosses_=1, rgb=GREEN, label_rgb=GREEN, size=1800, head=title("SECOND", GREEN, 1400)))),
    ("minMax, crossesAt 3, first labels none", combo(
        first_val=val_axis(2, 1, 40, labels="none"), second_cat=cat_axis(3, 4, delete=True),
        second_val=val_axis(4, 3, 80, crosses_=3, rgb=GREEN, label_rgb=GREEN))),
    ("minMax, crosses max, tickLblPos low", side("minMax", "max", labels="low")),
    ("minMax, crosses autoZero, tickLblPos low", side("minMax", "autoZero", labels="low")),
    ("maxMin, crosses autoZero, tickLblPos low", side("maxMin", "autoZero", labels="low")),
    ("maxMin, crosses max, tickLblPos low, 18 pt labels, title SECOND", combo(
        second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"), second_val=val_axis(
            4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, size=1800, labels="low",
            head=title("SECOND", GREEN, 1400)))),
    ("minMax, crosses max, tickLblPos low, first labels none", combo(
        first_val=val_axis(2, 1, 40, labels="none"), second_cat=cat_axis(3, 4, delete=True),
        second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, labels="low"))),
    ("maxMin, crosses max, tickLblPos low, first labels at 18 pt", combo(
        first_val=val_axis(2, 1, 40, size=1800), second_cat=cat_axis(3, 4, delete=True, orientation="maxMin"),
        second_val=val_axis(4, 3, 80, crosses_="max", rgb=GREEN, label_rgb=GREEN, labels="low"))),
]
deck("side-more", MORE)


def at(k, orientation="minMax", size=1000, titled=False, first_labels=True):
    head = title("SECOND", GREEN, 1400) if titled else ""
    return combo(
        first_val=val_axis(2, 1, 40) if first_labels else val_axis(2, 1, 40, labels="none"),
        second_cat=cat_axis(3, 4, delete=True, orientation=orientation),
        second_val=val_axis(4, 3, 80, crosses_=k, rgb=GREEN, label_rgb=GREEN, size=size, head=head))


deck("side-at", [
    ("minMax, crossesAt 1, 18 pt labels", at(1, size=1800)),
    ("minMax, crossesAt 1, 10 pt labels, title", at(1, titled=True)),
    ("minMax, crossesAt 2, 18 pt labels, title", at(2, size=1800, titled=True)),
    ("minMax, crossesAt 7", at(7)),
    ("maxMin, crossesAt 7", at(7, "maxMin")),
    ("maxMin, crossesAt 1, 18 pt labels, title", at(1, "maxMin", 1800, True)),
    ("maxMin, crossesAt 6, 18 pt labels, title", at(6, "maxMin", 1800, True)),
    ("minMax, crossesAt 6, 18 pt labels, title", at(6, size=1800, titled=True)),
    ("minMax, crossesAt 100", at(100)),
    ("minMax, crossesAt 1, first labels none", at(1, first_labels=False)),
    ("minMax, crossesAt 1.5", at(1.5)),
    ("minMax, crossesAt 1.01", at(1.01)),
    ("minMax, crossesAt 5.5", at(5.5)),
    ("minMax, crossesAt 6, first labels none", at(6, first_labels=False)),
    ("maxMin, crossesAt 2", at(2, "maxMin")),
])


def at2(k, second_size, first_size=1000, second_head="", first_head=""):
    return combo(
        first_val=val_axis(2, 1, 40, size=first_size, head=first_head),
        second_cat=cat_axis(3, 4, delete=True),
        second_val=val_axis(4, 3, 80, crosses_=k, rgb=GREEN, label_rgb=GREEN, size=second_size, head=second_head))


deck("side-at2", [
    ("crossesAt 1: second 10, first 10", at2(1, 1000)),
    ("crossesAt 1: second 11, first 10", at2(1, 1100)),
    ("crossesAt 1: second 12, first 10", at2(1, 1200)),
    ("crossesAt 1: second 14, first 10", at2(1, 1400)),
    ("crossesAt 1: second 10, first 8", at2(1, 1000, 800)),
    ("crossesAt 1: second 10, first 12", at2(1, 1000, 1200)),
    ("crossesAt 1: second 10, first 18", at2(1, 1000, 1800)),
    ("crossesAt 1: second 8, first 10", at2(1, 800)),
    ("crossesAt 1: second 10, first 10, first title", at2(1, 1000, first_head=title("FIRST", "000000", 1400))),
    ("crossesAt 1: second 10, first 10, second title", at2(1, 1000, second_head=title("SECOND", GREEN, 1400))),
    ("crossesAt 1: second 10 (80), first 10 four digits", combo(
        first_val=val_axis(2, 1, 4000), second_cat=cat_axis(3, 4, delete=True),
        second_val=val_axis(4, 3, 80, crosses_=1, rgb=GREEN, label_rgb=GREEN))),
    ("crossesAt 1: second 10 (8000), first 10", combo(
        second_cat=cat_axis(3, 4, delete=True),
        second_val=val_axis(4, 3, 8000, crosses_=1, rgb=GREEN, label_rgb=GREEN))),
])


def sec(orientation, crosses_, labels, titled=False, size=1000):
    head = title("SECOND", GREEN, 1400, "-5400000") if titled else ""
    return combo(second_cat=cat_axis(3, 4, delete=True, orientation=orientation),
                 second_val=val_axis(4, 3, 80, crosses_=crosses_, rgb=GREEN, label_rgb=GREEN, labels=labels,
                                     head=head, size=size))


deck("side-high", [
    ("minMax, crosses autoZero, tickLblPos high", sec("minMax", "autoZero", "high")),
    ("maxMin, crosses autoZero, tickLblPos high", sec("maxMin", "autoZero", "high")),
    ("minMax, crosses max, tickLblPos low, title", sec("minMax", "max", "low", True)),
    ("minMax, crosses autoZero, tickLblPos high, title", sec("minMax", "autoZero", "high", True)),
    ("minMax, crosses max, tickLblPos low, 18 pt, title", sec("minMax", "max", "low", True, 1800)),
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


def levels(ticks="none", minor="none", outer=TWO, bar=False, axis_line=True, extra="", skip="", lines=True, count=5):
    if count == 6 and len(cd.CATEGORIES) == 5:
        saved = cd.CATEGORIES, cd.VALUES
        cd.CATEGORIES = cd.CATEGORIES + ["Q6"]
        cd.VALUES = [v + [v[0]] for v in cd.VALUES]
        try:
            return levels(ticks, minor, outer, bar, axis_line, extra, skip, lines, 6)
        finally:
            cd.CATEGORIES, cd.VALUES = saved
    cat = multi_ref(outer, count)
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


SIX = [[(0, "H1"), (3, "H2")]]
SKIP = [
    ("6 categories, tick out, tickMarkSkip 2", levels("out", skip='<c:tickMarkSkip val="2"/>', count=6, outer=SIX)),
    ("6 categories, tick out, tickMarkSkip 3", levels("out", skip='<c:tickMarkSkip val="3"/>', count=6, outer=SIX)),
    ("6 categories, tick none, tickMarkSkip 3", levels("none", skip='<c:tickMarkSkip val="3"/>', count=6, outer=SIX)),
    ("5 categories, tick out, tickMarkSkip 3", levels("out", skip='<c:tickMarkSkip val="3"/>')),
    ("5 categories, tick out, tickMarkSkip 5", levels("out", skip='<c:tickMarkSkip val="5"/>')),
    ("5 categories, tick out, tickMarkSkip 1", levels("out", skip='<c:tickMarkSkip val="1"/>')),
    ("5 categories, three levels, tick out, tickMarkSkip 2", levels("out", skip='<c:tickMarkSkip val="2"/>', outer=THREE)),
    ("5 categories, three levels, tick none, tickMarkSkip 3", levels("none", skip='<c:tickMarkSkip val="3"/>', outer=THREE)),
    ("5 categories, tick cross, tickMarkSkip 2", levels("cross", skip='<c:tickMarkSkip val="2"/>')),
    ("5 categories, tick out, tickMarkSkip 2, minor out", levels("out", "out", skip='<c:tickMarkSkip val="2"/>')),
    ("bar, 5 categories, tick out, tickMarkSkip 2", levels("out", skip='<c:tickMarkSkip val="2"/>', bar=True)),
    ("bar, 5 categories, tick none, tickMarkSkip 2", levels("none", skip='<c:tickMarkSkip val="2"/>', bar=True)),
    ("5 categories, one level, tick out, tickMarkSkip 2", levels("out", skip='<c:tickMarkSkip val="2"/>', outer=[])),
]
deck("levels-skip", SKIP)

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


# One series of columns whose two axes state one text and one tick mark: how far the marks run and
# the labels stand from their lines, by the size and the face.
def seats(size, face="Calibri", major="out", minor="none", offset=100, labels="nextTo", over=False, bar=False):
    cat = cd.str_ref(cd.CATEGORIES)
    if bar:
        group = ('<c:barChart><c:barDir val="bar"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
                 + cd.bar_series(cat) + '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>')
    else:
        group = cd.bar_group(cat)
    cpos, vpos = ("l", "b") if bar else ("t" if over else "b", "l")
    marks = f'<c:majorTickMark val="{major}"/><c:minorTickMark val="{minor}"/><c:tickLblPos val="{labels}"/>'
    text = txpr("404040", size * 100, face)
    cat_ax = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
              f'<c:axPos val="{cpos}"/>{marks}{line("000000", 9525)}{text}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
              f'<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="{offset}"/><c:noMultiLvlLbl val="0"/></c:catAx>')
    turned = "maxMin" if over else "minMax"
    val_ax = (f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="{turned}"/><c:max val="40"/><c:min val="0"/>'
              f'</c:scaling><c:delete val="0"/><c:axPos val="{vpos}"/><c:numFmt formatCode="General" sourceLinked="1"/>'
              f'{marks}{line(GREY, 9525)}{text}<c:crossAx val="1"/><c:crosses val="autoZero"/>'
              '<c:crossBetween val="between"/><c:majorUnit val="10"/><c:minorUnit val="5"/></c:valAx>')
    return cd.space(group + cat_ax + val_ax + plot_fill())


SEATS = [(f"{size} pt {face}", seats(size, face)) for size, face in
         [(s, "Calibri") for s in (8, 10, 12, 14, 18, 24, 32)]
         + [(s, "Arial") for s in (10, 14, 18, 24)]
         + [(18, f) for f in ("Verdana", "Times New Roman", "Malgun Gothic", "Consolas")]]
SEATS += [(f"18 pt Calibri, majorTickMark {m}", seats(18, major=m)) for m in ("cross", "in", "none")]
SEATS += [(f"18 pt Calibri, minorTickMark {m}", seats(18, major="none", minor=m)) for m in ("out", "cross")]
SEATS += [(f"{s} pt {f}, lblOffset {o}", seats(s, f, offset=o))
          for s, f, o in ((18, "Calibri", 0), (18, "Calibri", 1000), (18, "Arial", 1000), (10, "Calibri", 1000))]
SEATS += [("18 pt Calibri, tickLblPos none", seats(18, labels="none"))]
SEATS += [(f"{s} pt {f}, the category axis along the top", seats(s, f, over=True))
          for s, f in ((10, "Calibri"), (18, "Calibri"), (18, "Arial"), (24, "Calibri"))]
SEATS += [(f"{s} pt {f}, bar", seats(s, f, bar=True)) for s, f in ((10, "Calibri"), (18, "Calibri"), (18, "Arial"))]
deck("seats", SEATS)


# Names of a category axis too wide for their slots: the lines they break into, when they turn, which
# of them are left out, and the room they take, by their number, length and size.
def names(texts, size=10, body="<a:bodyPr/>", bar=False, face="Calibri"):
    count = len(texts)
    points = "".join(f'<c:pt idx="{i}"><c:v>{t}</c:v></c:pt>' for i, t in enumerate(texts))
    cat = (f'<c:strRef><c:f>Sheet1!$A$2:$A${count + 1}</c:f><c:strCache><c:ptCount val="{count}"/>{points}'
           '</c:strCache></c:strRef>')
    values = "".join(f'<c:pt idx="{i}"><c:v>{10 + 7 * i % 28}</c:v></c:pt>' for i in range(count))
    series = (f'<c:ser><c:idx val="0"/><c:order val="0"/><c:invertIfNegative val="0"/><c:cat>{cat}</c:cat><c:val><c:numRef>'
              f'<c:f>Sheet1!$B$2:$B${count + 1}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{count}"/>'
              f'{values}</c:numCache></c:numRef></c:val></c:ser>')
    way, cpos, vpos = ("bar", "l", "b") if bar else ("col", "b", "l")
    group = (f'<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}'
             '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>')
    marks = '<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
    text = txpr("404040", size * 100, face)
    cat_ax = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
              f'<c:axPos val="{cpos}"/>{marks}{line("000000", 9525)}{text.replace("<a:bodyPr/>", body)}<c:crossAx val="2"/>'
              '<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>')
    val_ax = (f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/>'
              f'</c:scaling><c:delete val="0"/><c:axPos val="{vpos}"/><c:numFmt formatCode="General" sourceLinked="1"/>'
              f'{marks}{line(GREY, 9525)}{text}<c:crossAx val="1"/><c:crosses val="autoZero"/>'
              '<c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>')
    return cd.space(group + cat_ax + val_ax + plot_fill())


def counted(text, count):
    """`count` names of `text`, a number at the end of each."""
    return [f"{text} {i + 1}" for i in range(count)]


LEVEL, UP, STEEP_TURN = ('<a:bodyPr rot="0" vert="horz"/>', '<a:bodyPr rot="-5400000" vert="horz"/>', '<a:bodyPr rot="-2700000" vert="horz"/>')
AUTO = '<a:bodyPr rot="-60000000" vert="horz"/>'
WORDS, SENTENCE, ONE_WORD = "Category number", "The first long name of category", "Internationalization"
KOREAN = "대한민국 서울특별시 강남구"
NAMES = [(f"three words, {n} categories", names(counted(WORDS, n))) for n in (4, 6, 8, 10, 12, 16, 20, 30)]
NAMES += [(f"seven words, {n} categories", names(counted(SENTENCE, n))) for n in (4, 6, 8, 10, 12, 16, 20)]
NAMES += [(f"one long word, {n} categories", names([ONE_WORD] * n)) for n in (4, 6, 8, 10, 14, 20, 30)]
NAMES += [("one name long among eight", names(["A", "B", SENTENCE, "D", "E", "F", "G", "H"])),
          ("one word long among eight", names(["A", "B", ONE_WORD * 2, "D", "E", "F", "G", "H"]))]
NAMES += [(f"seven words, {n} categories, 18 pt", names(counted(SENTENCE, n), 18)) for n in (4, 6, 8)]
NAMES += [(f"seven words, 10 categories, {what}", names(counted(SENTENCE, 10), body=body))
          for what, body in (("rot 0", LEVEL), ("rot -5400000", UP), ("rot -2700000", STEEP_TURN), ("rot -60000000", AUTO))]
NAMES += [("one long word, 10 categories, rot 0", names([ONE_WORD] * 10, body=LEVEL)),
          ("three words, 30 categories, rot 0", names(counted(WORDS, 30), body=LEVEL))]
NAMES += [(f"months, {n} categories", names([f"M{i + 1} 2026" for i in range(n)])) for n in (12, 24, 48, 96)]
NAMES += [(f"numbers, {n} categories", names([str(i + 1) for i in range(n)])) for n in (30, 60, 200)]
NAMES += [(f"Korean words, {n} categories", names(counted(KOREAN, n), face="Malgun Gothic")) for n in (4, 8, 12)]
NAMES += [("Korean without spaces, 8 categories", names([KOREAN.replace(" ", "")] * 8, face="Malgun Gothic")),
          ("words joined by hyphens, 8 categories", names(["north-south-east-west"] * 8))]
NAMES += [(f"bars, seven words, {n} categories", names(counted(SENTENCE, n), bar=True)) for n in (4, 10, 30)]
NAMES += [("bars, two sentences, 4 categories", names([SENTENCE + " and " + SENTENCE + " and " + SENTENCE] * 4, bar=True)),
          ("bars, numbers, 60 categories", names([str(i + 1) for i in range(60)], bar=True))]
deck("names", NAMES)


def stating(part, old, new):
    """The chart part with `old`, which it states once, written as `new`."""
    assert part.count(old.encode()) == 1, old
    return part.replace(old.encode(), new.encode())


def skipping(texts, k):
    return stating(names(texts), "<c:noMultiLvlLbl", f'<c:tickLblSkip val="{k}"/><c:noMultiLvlLbl')


# How far names turn and which are left out, by the slot and the size; the lines of the names up a side.
GREEK = ["Alpha", "Beta", "Gamma", "Delta"]
TURNS = [(f"one long word, {n} categories", names([ONE_WORD] * n)) for n in (32, 34, 36, 38, 40, 44, 60)]
TURNS += [(f"one long word, {n} categories, 20 pt", names([ONE_WORD] * n, 20)) for n in (3, 4, 6, 8, 10, 14, 17, 20, 30)]
TURNS += [(f"four short words, {size} pt, {w} by {h}", names(GREEK, size), (w, h))
          for size, w, h in ((20, 300, 247), (20, 250, 247), (20, 200, 247), (20, 160, 247), (20, 250, 400), (10, 160, 247), (10, 130, 247))]
TURNS += [(f"one long word, 10 categories, 648 by {h}", names([ONE_WORD] * 10), (648, h)) for h in (200, 140, 100)]
TURNS += [(f"seven words, {n} categories, 648 by {h}", names(counted(SENTENCE, n)), (648, h)) for n, h in ((10, 140), (10, 100), (20, 200), (20, 140))]
TURNS += [(f"one long word, 20 categories, tickLblSkip {k}",
           skipping([ONE_WORD] * 20, k)) for k in (1, 2, 4)]
TURNS += [(f"seven words, 20 categories, tickLblSkip {k}",
           skipping(counted(SENTENCE, 20), k)) for k in (1, 2)]
TURNS += [("numbers, 200 categories, tickLblSkip 1",
           skipping([str(i + 1) for i in range(200)], 1))]
TURNS += [(f"one long word, {n} categories, rot 0", names([ONE_WORD] * n, body=LEVEL)) for n in (8, 20, 30)]
TURNS += [(f"months, {n} categories, rot -5400000", names([f"M{i + 1} 2026" for i in range(n)], body=UP)) for n in (12, 60)]
TURNS += [(f"months, {n} categories, rot -2700000", names([f"M{i + 1} 2026" for i in range(n)], body=STEEP_TURN)) for n in (30, 60, 96)]
TURNS += [(f"months, {n} categories, rot 2700000", names([f"M{i + 1} 2026" for i in range(n)], body='<a:bodyPr rot="2700000" vert="horz"/>')) for n in (12, 60)]
TURNS += [(f"bars, {k} words, 4 categories", names([" ".join(["Sentence"] * k)] * 4, bar=True)) for k in (4, 5, 6, 7, 8, 9, 16)]
TURNS += [(f"bars, {k} words, 4 categories, 300 wide", names([" ".join(["Sentence"] * k)] * 4, bar=True), (300, 333)) for k in (2, 3, 4, 6)]
TURNS += [("bars, one long word, 4 categories, 200 wide", names([ONE_WORD * 2] * 4, bar=True), (200, 333)),
          ("bars, two sentences, 30 categories", names([SENTENCE + " and " + SENTENCE + " and " + SENTENCE] * 30, bar=True))]
TURNS += [(f"over the plot, {what}", stating(names(texts), '<c:orientation val="minMax"/><c:max', '<c:orientation val="maxMin"/><c:max'))
          for what, texts in (("seven words, 10 categories", counted(SENTENCE, 10)), ("one long word, 10 categories", [ONE_WORD] * 10), ("months, 48 categories", [f"M{i + 1} 2026" for i in range(48)]))]
TURNS += [(f"one long word, 7 categories, {w} by 333", names([ONE_WORD] * 7), (w, 333)) for w in (588, 594, 600, 606, 612, 620)]
TURNS += [(f"three words, 17 categories, {w} by 333", names(counted(WORDS, 17)), (w, 333)) for w in (640, 652, 664)]
deck("turns", TURNS)


# The most room names take of a low or a narrow chart, and what becomes of longer ones: broken within a
# word, ended by an ellipsis or drawn level.
def on_ticks(texts):
    return stating(names(texts), '<c:crossBetween val="between"/>', '<c:crossBetween val="midCat"/>')


def titled_space(texts, chart=False, axis=False):
    part = names(texts)
    if chart:
        part = stating(part, '<c:autoTitleDeleted val="1"/>', title("Title", "404040", 1800, "0") + '<c:autoTitleDeleted val="0"/>')
    if axis:
        part = stating(part, '<c:axPos val="b"/>', '<c:axPos val="b"/>' + title("Axis", "404040", 1000, "0"))
    return part


LOW = [(f"one long word, 10 categories, 648 by {h}", names([ONE_WORD] * 10), (648, h)) for h in (90, 110, 120, 130, 146, 152, 160, 170, 180)]
LOW += [(f"one long word, 40 categories, 648 by {h}", names([ONE_WORD] * 40), (648, h)) for h in (80, 100, 120, 140, 160, 180)]
LOW += [(f"one long word, 10 categories, 20 pt, 648 by {h}", names([ONE_WORD] * 10, 20), (648, h)) for h in (160, 200, 240, 280, 310)]
LOW += [(f"one long word, 20 categories, 20 pt, 648 by {h}", names([ONE_WORD] * 20, 20), (648, h)) for h in (200, 250, 300)]
LOW += [("one long word, 10 categories, titled, 648 by 180", titled_space([ONE_WORD] * 10, chart=True), (648, 180)),
        ("one long word, 10 categories, axis titled, 648 by 180", titled_space([ONE_WORD] * 10, axis=True), (648, 180))]
LOW += [(f"seven words, 20 categories, 648 by {h}", names(counted(SENTENCE, 20)), (648, h)) for h in (100, 120, 150, 160, 170, 180, 220)]
LOW += [(f"{k} words, {n} categories, 648 by {h}", names([" ".join(["Sentence"] * k)] * n), (648, h))
        for k, n, h in ((40, 4, 333), (40, 4, 200), (40, 4, 140), (80, 4, 333), (16, 10, 333), (16, 10, 200), (16, 10, 140))]
LOW += [(f"one long word, 30 categories, rot 0, {w} by 333", names([ONE_WORD] * 30, body=LEVEL), (w, 333)) for w in (652, 660, 667, 675, 682)]
LOW += [(f"one long word, 8 categories, rot 0, {w} by 333", names([ONE_WORD] * 8, body=LEVEL), (w, 333)) for w in (680, 685, 693)]
LOW += [(f"bars, one long word, 4 categories, {w} by 333", names([ONE_WORD * 2] * 4, bar=True), (w, 333)) for w in (160, 180, 220, 240, 260, 300)]
LOW += [("bars, one long word, 4 categories, 20 pt, 300 by 333", names([ONE_WORD * 2] * 4, 20, bar=True), (300, 333))]
LOW += [(f"bars, 16 words, {n} categories, 300 by 333", names([" ".join(["Sentence"] * 16)] * n, bar=True), (300, 333)) for n in (6, 10, 16)]
LOW += [("one long word, 10 categories, rot -5400000, 648 by 140", names([ONE_WORD] * 10, body=UP), (648, 140))]
LOW += [("one long word, 8 categories, on the ticks", on_ticks([ONE_WORD] * 8)), ("three words, 10 categories, on the ticks", on_ticks(counted(WORDS, 10))),
        ("one long word, 20 categories, on the ticks", on_ticks([ONE_WORD] * 20)), ("three words, 4 categories, on the ticks", on_ticks(counted(WORDS, 4)))]
deck("low", LOW)

# What the rooms of names are taken from: the frame less the legend, the titles and the other axes.
def legend(side):
    return (f'<c:legend><c:legendPos val="{side}"/><c:overlay val="0"/>' + txpr("404040") + '</c:legend>')


def around(texts, old=None, new=None, **look):
    return stating(names(texts, **look), old, new) if old else names(texts, **look)


PLOT_ONLY = '<c:plotVisOnly val="1"/>'
LONG_WORDS, LONG_BARS = [ONE_WORD] * 10, [ONE_WORD * 2] * 4


def manual(target, x, y, w, h):
    return (f'<c:layout><c:manualLayout><c:layoutTarget val="{target}"/><c:xMode val="edge"/><c:yMode val="edge"/>'
            f'<c:x val="{x}"/><c:y val="{y}"/><c:w val="{w}"/><c:h val="{h}"/></c:manualLayout></c:layout>')


REGION = [(f"one long word, 10 categories, a legend at {side}, 648 by {h}", around(LONG_WORDS, PLOT_ONLY, legend(side) + PLOT_ONLY), (648, h))
          for side, h in (("r", 333), ("l", 333), ("r", 180), ("t", 180), ("b", 180))]
REGION += [("one long word, 10 categories, the value axis titled", around(LONG_WORDS, '<c:axPos val="l"/>', '<c:axPos val="l"/>' + title("Values", "404040"))),
           ("one long word, 10 categories, value labels of five digits", around(LONG_WORDS, '<c:numFmt formatCode="General"', '<c:numFmt formatCode="0.0000"')),
           ("one long word, 10 categories, no value axis", around(LONG_WORDS, '<c:delete val="0"/><c:axPos val="l"/>', '<c:delete val="1"/><c:axPos val="l"/>'))]
REGION += [(f"bars, one long word, 4 categories, a legend at {side}, 300 by 333", around(LONG_BARS, PLOT_ONLY, legend(side) + PLOT_ONLY, bar=True), (300, 333))
           for side in ("r", "l")]
REGION += [("bars, one long word, 4 categories, the category axis titled, 300 by 333",
            around(LONG_BARS, '<c:axPos val="l"/>', '<c:axPos val="l"/>' + title("Names", "404040"), bar=True), (300, 333))]
REGION += [(f"{what}, 10 categories, {target} layout {w} wide", around(texts, "<c:layout/>", manual(target, x, 0.1, w, 0.6)))
           for what, texts in (("one long word", LONG_WORDS), ("three words", counted(WORDS, 10)))
           for target, x, w in (("inner", 0.3, 0.6), ("outer", 0.3, 0.6), ("inner", 0.05, 0.9))]
REGION += [(f"{what}, lblOffset {o}, 648 by {h}", around(texts, '<c:lblOffset val="100"/>', f'<c:lblOffset val="{o}"/>'), (648, h))
           for what, texts, o, h in (("one long word, 10 categories", LONG_WORDS, 500, 180), ("one long word, 10 categories", LONG_WORDS, 500, 333),
                                     ("three words, 10 categories", counted(WORDS, 10), 500, 333))]
REGION += [(f"three words, 10 categories, lblAlgn {a}", around(counted(WORDS, 10), '<c:lblAlgn val="ctr"/>', f'<c:lblAlgn val="{a}"/>')) for a in ("l", "r")]
REGION += [(f"one long word, 10 categories, lblAlgn {a}", around(LONG_WORDS, '<c:lblAlgn val="ctr"/>', f'<c:lblAlgn val="{a}"/>')) for a in ("l", "r")]
REGION += [(f"bars, 9 words, 4 categories, lblAlgn {a}, 300 by 333",
            around([" ".join(["Sentence"] * 5)] * 4, '<c:lblAlgn val="ctr"/>', f'<c:lblAlgn val="{a}"/>', bar=True), (300, 333)) for a in ("l", "r")]
REGION += [(f"over the plot, {what}, 648 by {h}", around(texts, '<c:orientation val="minMax"/><c:max', '<c:orientation val="maxMin"/><c:max'), (648, h))
           for what, texts, h in (("one long word, 10 categories", LONG_WORDS, 140),)]
REGION += [("one long word, 10 categories, turned over", around(LONG_WORDS, '<c:axId val="1"/><c:scaling><c:orientation val="minMax"/>', '<c:axId val="1"/><c:scaling><c:orientation val="maxMin"/>')),
           ("one long word, 60 categories, turned over", around([ONE_WORD] * 60, '<c:axId val="1"/><c:scaling><c:orientation val="minMax"/>', '<c:axId val="1"/><c:scaling><c:orientation val="maxMin"/>'))]
deck("region", REGION)

# Turns stated on the other axis and on the other texts of a chart, and the value PowerPoint writes for an
# automatic one.
AUTO_TURN = "-60000000"


def turned(which, turn, texts=None, bar=False):
    """Columns or bars whose axis `which` states `turn` in its text."""
    part = names(texts or list("ABCD"), bar=bar).decode()
    at = part.index("<c:catAx>" if which == "cat" else "<c:valAx>")
    head, tail = part[:at], part[at:]
    return (head + tail.replace("<a:bodyPr/>", f'<a:bodyPr rot="{turn}" vert="horz"/>', 1)).encode()


def finer(part, unit, code=None):
    part = stating(part, '<c:majorUnit val="10"/>', f'<c:majorUnit val="{unit}"/>')
    return stating(part, '<c:numFmt formatCode="General"', f'<c:numFmt formatCode="{code}"') if code else part


def data_labels(turn):
    text = txpr("0000FF").replace("<a:bodyPr/>", f'<a:bodyPr rot="{turn}" vert="horz"/>')
    flags = "".join(f'<c:{k} val="{int(k == "showVal")}"/>' for k in ("showLegendKey", "showVal", "showCatName", "showSerName", "showPercent", "showBubbleSize"))
    return stating(names(list("ABCD")), "<c:gapWidth", f"<c:dLbls>{text}{flags}</c:dLbls><c:gapWidth")


def units(turn):
    text = txpr("0000FF").replace("<a:bodyPr/>", f'<a:bodyPr rot="{turn}" vert="horz"/>')
    return stating(names(list("ABCD")), '<c:majorUnit val="10"/>',
                   f'<c:majorUnit val="10"/><c:dispUnits><c:builtInUnit val="hundreds"/><c:dispUnitsLbl>{text}</c:dispUnitsLbl></c:dispUnits>')


def axis_named(pos, turn):
    return stating(names(list("ABCD")), f'<c:axPos val="{pos}"/>', f'<c:axPos val="{pos}"/>' + title("The title", "0000FF", 1000, turn))


STATED = [(f"values up the side, rot {t}", turned("val", t)) for t in ("-5400000", "-2700000", "2700000", "5400000", AUTO_TURN)]
STATED += [(f"values along the foot, rot {t}", turned("val", t, bar=True)) for t in ("-5400000", "-2700000", "2700000", "5400000", AUTO_TURN)]
STATED += [(f"values along the foot by {u}, {c}, rot {t}", finer(turned("val", t, bar=True), u, c))
           for u, c, t in ((2, "0.0000", AUTO_TURN), (1, "0.0000", AUTO_TURN), (0.5, "0.0000", AUTO_TURN), (1, "0.0000", "0"), (0.5, "0.0000", "0"), (1, "0.0000", "-5400000"), (1, "0.0000", "-2700000"))]
STATED += [(f"values up the side by {u}, rot {t}", finer(turned("val", t), u)) for u, t in ((1, AUTO_TURN), (1, "0"), (0.5, AUTO_TURN))]
STATED += [(f"names of bars, rot {t}", turned("cat", t, counted(WORDS, 4), bar=True)) for t in ("-5400000", "-2700000", "2700000", AUTO_TURN)]
STATED += [(f"30 names of bars, rot {t}", turned("cat", t, counted(WORDS, 30), bar=True)) for t in ("-5400000", "-2700000", "0")]
STATED += [(f"data labels, rot {t}", data_labels(t)) for t in ("-5400000", AUTO_TURN)]
STATED += [(f"display units, rot {t}", units(t)) for t in ("-5400000", AUTO_TURN)]
STATED += [(f"the title of the axis at {p}, rot {t}", axis_named(p, t)) for p in ("l", "b") for t in ("-5400000", AUTO_TURN, "0")]
deck("stated-turns", STATED)

# The names of a date axis that states no major unit: which dates are named, by their number and their width.
def month_starts(count):
    """The serials of the first days of `count` months from January 2023."""
    first = date(1899, 12, 30)
    return [(date(2023 + k // 12, k % 12 + 1, 1) - first).days for k in range(count)]


def dates(serials, base, code, stated="", body="<a:bodyPr/>", size=10):
    part = names([str(v) for v in serials], size, body).decode()
    part = part.replace("<c:strRef><c:f>Sheet1!$A", "<c:numRef><c:f>Sheet1!$A").replace(
        "<c:strCache>", f"<c:numCache><c:formatCode>{code}</c:formatCode>").replace("</c:strCache></c:strRef></c:cat>", "</c:numCache></c:numRef></c:cat>")
    head, axis = part.split("<c:catAx>")
    axis, tail = axis.split("</c:catAx>")
    axis = axis.replace('<c:majorTickMark', f'<c:numFmt formatCode="{code}" sourceLinked="0"/><c:majorTickMark', 1)
    axis = axis[:axis.index('<c:lblAlgn')] + f'<c:lblOffset val="100"/><c:baseTimeUnit val="{base}"/>{stated}'
    return (head + "<c:dateAx>" + axis + "</c:dateAx>" + tail).encode()


DAY = "m/d/yyyy"
DATES = [(f"{n} days", dates(range(44927, 44927 + n), "days", DAY)) for n in (5, 10, 12, 14, 20, 31, 45, 60, 90, 120, 180, 365, 730, 1500)]
DATES += [(f"{n} days, 300 wide", dates(range(44927, 44927 + n), "days", DAY), (300, 333)) for n in (5, 14, 31, 90, 365)]
DATES += [(f"{n} days, d", dates(range(44927, 44927 + n), "days", "d")) for n in (31, 60, 90)]
DATES += [(f"{n} months, mmm-yy", dates(month_starts(n), "months", "mmm-yy")) for n in (12, 18, 24, 36, 48, 60, 120, 240)]
DATES += [(f"{n} years, yyyy", dates([month_starts(12 * n)[12 * k] for k in range(n)], "years", "yyyy")) for n in (10, 25, 40, 77)]
DATES += [("60 days, majorUnit 1", dates(range(44927, 44987), "days", DAY, '<c:majorUnit val="1"/><c:majorTimeUnit val="days"/>')),
          ("60 days, majorUnit 7", dates(range(44927, 44987), "days", DAY, '<c:majorUnit val="7"/><c:majorTimeUnit val="days"/>')),
          ("365 days, majorUnit 1 month", dates(range(44927, 45292), "days", DAY, '<c:majorUnit val="1"/><c:majorTimeUnit val="months"/>')),
          ("60 days, rot 0", dates(range(44927, 44987), "days", DAY, body=LEVEL)), ("365 days, rot 0", dates(range(44927, 45292), "days", DAY, body=LEVEL)),
          ("60 days, rot -5400000", dates(range(44927, 44987), "days", DAY, body=UP)), ("60 days, rot -2700000", dates(range(44927, 44987), "days", DAY, body=STEEP_TURN)),
          ("365 days, rot -5400000", dates(range(44927, 45292), "days", DAY, body=UP)), ("60 days, 18 pt", dates(range(44927, 44987), "days", DAY, size=18))]
deck("date-names", DATES)

# Where a date axis goes from one unit and one turn to the next: a day or a month more a slide.
STEPS = [(f"{n} days", dates(range(44927, 44927 + n), "days", DAY)) for n in (*range(13, 52), *range(76, 96, 2), 130, 150, 160, 170, 190, 210, 240, 270, 300, 330)]
STEPS += [(f"{n} days, 300 wide", dates(range(44927, 44927 + n), "days", DAY), (300, 333)) for n in (*range(6, 24), 60, 70, 80, 120, 180, 240, 300, 330)]
STEPS += [(f"{n} months, mmm-yy", dates(month_starts(n), "months", "mmm-yy")) for n in (*range(17, 34), 42, 45, 54)]
STEPS += [(f"{n} days, 14 pt", dates(range(44927, 44927 + n), "days", DAY, size=14)) for n in range(8, 32)]
STEPS += [(f"{n} days, d", dates(range(44927, 44927 + n), "days", "d")) for n in (40, 45, 50, 52, 54, 56, 58, 62, 66)]
STEPS += [(f"{n} days, rot {t}", dates(range(44927, 44927 + n), "days", DAY, body=body))
          for t, body in (("0", LEVEL), ("-2700000", STEEP_TURN), ("-5400000", UP)) for n in (40, 45, 50, 80, 100, 120, 200, 300, 500, 800, 1500, 3000)]
deck("date-steps", STEPS)

# What becomes of names of several words that are higher broken, and longer turned, than half the chart: which
# are ended by an ellipsis and which are drawn level over one another, and how wide those run.
CUT = [(f"{what}, 10 categories, 648 by {h}", names([text] * 10), (648, h))
       for what, text in (("two words, the first long", ONE_WORD + " again"), ("two words, the last long", "of " + ONE_WORD)) for h in (100, 120, 140, 160, 180)]
CUT += [(f"seven words, 20 categories, 648 by {h}", names(counted(SENTENCE, 20)), (648, h)) for h in (161, 163, 165, 167)]
CUT += [(f"seven words, 10 categories, 18 pt, 648 by {h}", names(counted(SENTENCE, 10), 18), (648, h)) for h in (333, 300, 260, 220, 180)]
CUT += [(f"{k} words, 10 categories, 648 by {h}", names([" ".join(["Sentence"] * k)] * 10), (648, h))
        for k, hs in ((16, (380, 410, 420)), (8, (180, 200, 215, 225)), (4, (90, 100, 110, 118, 124)), (3, (90, 94, 98)), (2, (60, 68, 74))) for h in hs]
CUT += [(f"40 words, {n} categories, 648 by 200", names([" ".join(["Sentence"] * 40)] * n), (648, 200)) for n in (2, 3, 5, 6, 8, 12)]
deck("cut", CUT)

# How short a leaning name of several words is cut before the names are drawn level: names of two to seven
# words none of which is long, names with one long word among several, and more or fewer names.
KEPT = [(f"{what}, 20 categories, 648 by {h}", names([text] * 20), (648, h))
        for what, text in (("two short words", "Category number"), ("three short words", "Category number one"),
                           ("four short words", "Category number one here")) for h in (76, 90, 104)]
KEPT += [(f"{what}, 10 categories, 648 by {h}", names([text] * 10), (648, h))
         for what, text in (("seven words, the first long", ONE_WORD + " of the whole of the one"),
                            ("seven words, the last long", "the whole of the one of " + ONE_WORD),
                            ("three words, the middle long", "of " + ONE_WORD + " again")) for h in (110, 150, 190)]
KEPT += [(f"seven words, {n} categories, 648 by {h}", names(counted(SENTENCE, n), 10), (648, h)) for n in (17, 30, 40, 60) for h in (140, 200)]
deck("kept", KEPT)

# The names of the innermost level of an axis of two levels, wider than their slots.
def grouped(texts, flat=False, size=10):
    """`names` over a level of two groups, in rows of its own or, `flat`, on the names' own axis."""
    part, count, half = names(texts, size).decode(), len(texts), (len(texts) + 1) // 2
    leaves = part[part.index("<c:pt idx"):part.index("</c:strCache>")]
    outer = "".join(f'<c:pt idx="{i}"><c:v>{t}</c:v></c:pt>' for i, t in ((0, "First"), (half, "Second")))
    head, tail = part[:part.index("<c:strRef>")], part[part.index("</c:strRef>") + len("</c:strRef>"):]
    part = (head + f'<c:multiLvlStrRef><c:f>Sheet1!$A$2:$B${count + 1}</c:f><c:multiLvlStrCache><c:ptCount val="{count}"/>'
            f'<c:lvl>{leaves}</c:lvl><c:lvl>{outer}</c:lvl></c:multiLvlStrCache></c:multiLvlStrRef>' + tail)
    return part.replace('<c:noMultiLvlLbl val="0"/>', f'<c:noMultiLvlLbl val="{int(flat)}"/>').encode()


GROUPED = [(f"{what}, {n} categories in two groups{', flattened' if flat else ''}", grouped(texts, flat))
           for flat in (False, True)
           for what, n, texts in (("three words", 8, counted(WORDS, 8)), ("three words", 16, counted(WORDS, 16)), ("three words", 30, counted(WORDS, 30)),
                                  ("one long word", 6, [ONE_WORD] * 6), ("one long word", 10, [ONE_WORD] * 10), ("one long word", 40, [ONE_WORD] * 40),
                                  ("numbers", 200, [str(i + 1) for i in range(200)]))]
deck("grouped", GROUPED)

# Names of ideographs and kana, which have no spaces between their words.
deck("han", [(f"{what}, {n} categories, {size} pt", names([text] * n, size))
             for size in (10, 18)
             for what, text in (("Chinese", "中华人民共和国北京市朝阳区"), ("Japanese", "東京都千代田区丸の内一丁目"), ("kana", "インターナショナルセンター"),
                                ("Korean and a Latin word", "대한민국서울특별시Internationalization"))
             for n in (6, 10, 20)])

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
