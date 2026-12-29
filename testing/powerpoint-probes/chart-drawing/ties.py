"""Bars, columns, lines and gridlines whose edges stand half way between two lines of the grid of 1/300 inch the
chart is drawn on."""

from chart_parts import AXES, filled, numbers, stroke, words

NAMES = ("Q1", "Q2", "Q3", "Q4")
VALUES = (32, 24, 16, 8)


def case(kind, frame):
    return {"kind": f"ties {kind}", "size": 18, "frame": list(frame), "states": [], "drawn": True}


# The edge that stands between two lines: the end of the bar of 32, that of the column of 24 and the gridline at
# 24, the left of every column, and the second point of a line.
CASES = (
    [case("bars", (left, 36, 648, 333)) for left in (36, 36.24, 36.48)]
    + [case("columns", (36, top, 648, 333)) for top in (36.08, 36.32, 36.56)]
    + [case("columns", (left, 36, 662, 333)) for left in (36.24, 36.48)]
    + [case("lines", (left, 36, 662, 333)) for left in (36.16, 36.4)]
)


def chart(stated):
    kind = stated["kind"].removeprefix("ties ")
    lined = kind == "lines"
    look = f'<c:spPr>{stroke("4472C4", 2.25, None)}</c:spPr><c:marker><c:symbol val="none"/></c:marker>' if lined else f'{filled("4472C4")}<c:invertIfNegative val="0"/>'
    data = f'<c:cat>{words("Sheet1!$A$2:$A$5", NAMES)}</c:cat><c:val>{numbers("Sheet1!$B$2:$B$5", VALUES)}</c:val>'
    smooth = '<c:smooth val="0"/>' if lined else ""
    drawn = f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$B$1", ("S1",))}</c:tx>{look}{data}{smooth}</c:ser>'
    ids = '<c:axId val="1"/><c:axId val="2"/>'
    grid = f'<c:majorGridlines><c:spPr>{stroke("7F7F7F", 0.75, None)}</c:spPr></c:majorGridlines>'
    axes = AXES.replace('<c:axPos val="l"/>', f'<c:axPos val="l"/>{grid}').replace("</c:valAx>", '<c:majorUnit val="8"/></c:valAx>')
    if lined:
        return f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}<c:marker val="1"/>{ids}</c:lineChart>{axes}'
    if kind == "bars":
        axes = axes.replace('<c:axPos val="b"/>', '<c:axPos val="x"/>').replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:axPos val="x"/>', '<c:axPos val="l"/>')
    way = "bar" if kind == "bars" else "col"
    return f'<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="100"/>{ids}</c:barChart>{axes}'
