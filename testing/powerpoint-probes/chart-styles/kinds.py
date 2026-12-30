"""The kinds of chart the decks draw under chart styles: `KINDS` holds for each name the parts of its plot area,
written from what its series state."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "side-legend"))

from chart_parts import numbers, words  # noqa: E402

NAMES = ("Q1", "Q2", "Q3", "Q4")
VALUES = ((18, 24, 21, 30), (12, 9, 15, 11), (6, 8, 5, 9))
STOCK = ((22, 14, 24, 12), (30, 27, 33, 26), (9, 8, 14, 6), (13, 23, 16, 20))
IDS, DEEP = '<c:axId val="1"/><c:axId val="2"/>', '<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/>'
GRID = "<c:majorGridlines/><c:minorGridlines/>"


def axis(kind, ident, side, crossed, more="", deleted=True, grid=""):
    ends = '<c:max val="40"/><c:min val="0"/>' if kind == "valAx" else ""
    if kind == "valAx" and side == "b":
        ends = '<c:max val="5"/><c:min val="0"/>'
    tail = {
        "catAx": '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>',
        "valAx": f'<c:crossBetween val="{more or "between"}"/>',
        "serAx": "",
    }[kind]
    marks = "none" if deleted else "out"
    return (
        f'<c:{kind}><c:axId val="{ident}"/><c:scaling><c:orientation val="minMax"/>{ends}</c:scaling><c:delete val="{int(deleted)}"/><c:axPos val="{side}"/>{grid}'
        f'<c:majorTickMark val="{marks}"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="{crossed}"/><c:crosses val="autoZero"/>{tail}</c:{kind}>'
    )


def across_and_up(deleted=True, grid="", between="between"):
    return axis("catAx", 1, "b", 2, deleted=deleted) + axis("valAx", 2, "l", 1, between, deleted, grid)


def series(at, values, before="", after="", names=NAMES):
    """A series of categories; `before` is what it states ahead of them and `after` behind them."""
    column = chr(66 + at)
    return (
        f'<c:ser><c:idx val="{at}"/><c:order val="{at}"/><c:tx>{words(f"Sheet1!${column}$1", (f"S{at + 1}",))}</c:tx>{before}'
        f'<c:cat>{words("Sheet1!$A$2:$A$5", names)}</c:cat><c:val>{numbers(f"Sheet1!${column}$2:${column}$5", values)}</c:val>{after}</c:ser>'
    )


def across(at, values, before="", after=""):
    """A series of places across and up."""
    column = chr(66 + at)
    return (
        f'<c:ser><c:idx val="{at}"/><c:order val="{at}"/><c:tx>{words(f"Sheet1!${column}$1", (f"S{at + 1}",))}</c:tx>{before}'
        f'<c:xVal>{numbers("Sheet1!$A$2:$A$5", (1, 2, 3, 4))}</c:xVal><c:yVal>{numbers(f"Sheet1!${column}$2:${column}$5", values)}</c:yVal>{after}</c:ser>'
    )


UPRIGHT = '<c:invertIfNegative val="0"/>'
STRAIGHT = '<c:smooth val="0"/>'
TREND = '<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>'
BARS_OF_ERROR = '<c:errBars><c:errDir val="y"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="3"/></c:errBars>'
VIEW = '<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="1"/></c:view3D>'
PIE_VIEW = '<c:view3D><c:rotX val="30"/><c:rotY val="0"/><c:rAngAx val="0"/><c:perspective val="30"/></c:view3D>'


def looks(own, count):
    """What each series states for its look: `own` for all of them, or of each by its place."""
    return [own.get(at, "") if isinstance(own, dict) else own for at in range(count)]


def columns(own="", way="col", grouping="clustered", more="", vary=0, count=3, values=VALUES, deleted=True, grid="", options=""):
    drawn = "".join(series(at, values[at], look + UPRIGHT + options) for at, look in enumerate(looks(own, count)))
    lap = '<c:overlap val="100"/>' if grouping == "stacked" else ""
    axes = across_and_up(deleted, grid)
    if way == "bar":
        axes = axes.replace('<c:axPos val="b"/>', '<c:axPos val="x"/>').replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:axPos val="x"/>', '<c:axPos val="l"/>')
    return f'<c:barChart><c:barDir val="{way}"/><c:grouping val="{grouping}"/><c:varyColors val="{vary}"/>{drawn}<c:gapWidth val="80"/>{lap}{more}{IDS}</c:barChart>{axes}'


def lines(own="", more="", count=3):
    drawn = "".join(series(at, VALUES[at], look, STRAIGHT) for at, look in enumerate(looks(own, count)))
    return f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{more}<c:marker val="1"/>{IDS}</c:lineChart>{across_and_up()}'


def pie(own="", angle=0, more=""):
    return f'<c:pieChart><c:varyColors val="1"/>{series(0, VALUES[0], own + more)}<c:firstSliceAng val="{angle}"/></c:pieChart>'


def doughnut(own="", rings=2, more=""):
    drawn = "".join(series(at, VALUES[at], look) for at, look in enumerate(looks(own, rings)))
    return f'<c:doughnutChart><c:varyColors val="1"/>{drawn}<c:firstSliceAng val="0"/><c:holeSize val="40"/></c:doughnutChart>'


def of_pie(own="", second="pie"):
    drawn = series(0, (18, 24, 21, 5, 4, 3), own, names=("Q1", "Q2", "Q3", "Q4", "Q5", "Q6"))
    return f'<c:ofPieChart><c:ofPieType val="{second}"/><c:varyColors val="1"/>{drawn}<c:gapWidth val="100"/><c:splitType val="pos"/><c:splitPos val="3"/><c:secondPieSize val="75"/><c:serLines/></c:ofPieChart>'


def areas(own="", more="<c:dropLines/>", count=2, options=""):
    drawn = "".join(series(at, VALUES[at], look + options) for at, look in enumerate(looks(own, count)))
    return f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{more}{IDS}</c:areaChart>{across_and_up(between="midCat")}'


def radar(own="", way="marker", count=3):
    drawn = "".join(series(at, VALUES[at], look) for at, look in enumerate(looks(own, count)))
    axes = axis("catAx", 1, "b", 2) + axis("valAx", 2, "l", 1)
    return f'<c:radarChart><c:radarStyle val="{way}"/><c:varyColors val="0"/>{drawn}{IDS}</c:radarChart>{axes}'


def scatter(own="", more="", count=2):
    drawn = "".join(across(at, VALUES[at], look + more, STRAIGHT) for at, look in enumerate(looks(own, count)))
    return f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{drawn}{IDS}</c:scatterChart>{axis("valAx", 1, "b", 2, "midCat")}{axis("valAx", 2, "l", 1, "midCat")}'


def bubbles(own="", count=2, solid=0):
    sizes = f'<c:bubbleSize>{numbers("Sheet1!$D$2:$D$5", (4, 9, 6, 12))}</c:bubbleSize><c:bubble3D val="{solid}"/>'
    drawn = "".join(across(at, VALUES[at], look + UPRIGHT, sizes) for at, look in enumerate(looks(own, count)))
    return f'<c:bubbleChart><c:varyColors val="0"/>{drawn}<c:bubbleScale val="60"/><c:showNegBubbles val="0"/>{IDS}</c:bubbleChart>{axis("valAx", 1, "b", 2, "midCat")}{axis("valAx", 2, "l", 1, "midCat")}'


def stock(ups="", downs="", lines=""):
    drawn = "".join(series(at, STOCK[at], f'<c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>', STRAIGHT) for at in range(4))
    return f'<c:stockChart>{drawn}<c:hiLowLines>{lines}</c:hiLowLines><c:upDownBars><c:gapWidth val="80"/><c:upBars>{ups}</c:upBars><c:downBars>{downs}</c:downBars></c:upDownBars>{IDS}</c:stockChart>{across_and_up()}'


def columns_3d(own="", way="clustered", count=2, options=""):
    drawn = "".join(series(at, VALUES[at], look + UPRIGHT + options) for at, look in enumerate(looks(own, count)))
    return f'<c:bar3DChart><c:barDir val="col"/><c:grouping val="{way}"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="80"/><c:shape val="box"/>{IDS}<c:axId val="0"/></c:bar3DChart>{across_and_up()}'


def pie_3d(own=""):
    return f'<c:pie3DChart><c:varyColors val="1"/>{series(0, VALUES[0], own)}</c:pie3DChart>'


def deep_axes():
    return across_and_up() + axis("serAx", 3, "b", 1)


def areas_3d(own=""):
    drawn = "".join(series(at, VALUES[at], look) for at, look in enumerate(looks(own, 2)))
    return f'<c:area3DChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{DEEP}</c:area3DChart>{deep_axes()}'


def lines_3d(own=""):
    drawn = "".join(series(at, VALUES[at], look, STRAIGHT) for at, look in enumerate(looks(own, 2)))
    return f'<c:line3DChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{DEEP}</c:line3DChart>{deep_axes()}'


def surface(own="", wire=0):
    drawn = "".join(series(at, VALUES[at], look) for at, look in enumerate(looks(own, 3)))
    return f'<c:surface3DChart><c:wireframe val="{wire}"/>{drawn}<c:bandFmts/>{DEEP}</c:surface3DChart>{deep_axes()}'


# How far the label of a slice was moved, so that a line leads to it.
MOVED = '<c:dLbl><c:idx val="1"/><c:layout><c:manualLayout><c:x val="0.12"/><c:y val="0.2"/></c:manualLayout></c:layout>{shown}</c:dLbl>'
SHOWN = '<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>'
LED = f'<c:dLbls>{MOVED.format(shown=SHOWN.replace("<c:showLegendKey", "<c:dLblPos val={q}outEnd{q}/><c:showLegendKey").format(q=chr(34)))}<c:dLblPos val="outEnd"/>{SHOWN}<c:showLeaderLines val="1"/></c:dLbls>'
TABLE = '<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="1"/></c:dTable>'

KINDS = {
    "columns": lambda own="": columns(own, deleted=False, grid=GRID),
    "varied": lambda own="": columns(own, vary=1, count=1),
    "stacked": lambda own="": columns(own, grouping="stacked", count=2, more="<c:serLines/>"),
    "lines": lines,
    "pie": pie,
    "led pie": lambda own="": pie(own, more=LED),
    "doughnut": doughnut,
    "pie of pie": of_pie,
    "bar of pie": lambda own="": of_pie(own, "bar"),
    "areas": areas,
    "radar": radar,
    "filled radar": lambda own="": radar(own, "filled", 2),
    "bubbles": bubbles,
    "scatter": lambda own="": scatter(own, TREND + BARS_OF_ERROR),
    "stock": lambda own="": stock(),
    "table": lambda own="": columns(own, count=2, deleted=False) + TABLE,
    "columns 3-D": columns_3d,
    "pie 3-D": pie_3d,
    "areas 3-D": areas_3d,
    "lines 3-D": lines_3d,
    "surface": surface,
    "wireframe": lambda own="": surface(own, 1),
}


def view(kind):
    """What the chart states of how it is seen."""
    if kind == "pie 3-D":
        return PIE_VIEW
    return VIEW if "3-D" in kind or kind in ("surface", "wireframe") else ""
