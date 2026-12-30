"""Charts whose categories are dates or numbers: dates out of their order, twice or missing, the formats of cells,
points and axes, a data table, and labels that name their categories."""

import re

from chart_parts import AXES, AXIS_IDS, SMOOTH, numbers, solid, stroke, words

WIDE = (36, 36, 648, 333)
CODE = "d\\ mmm\\ yyyy"
VALUES = (18, 24, 21, 30)
# The days of the points by what a slide says of them, 45292 the first of January 2024 as a sheet counts from 1900.
DAYS = {
    "in order": (45292, 45293, 45296, 45300),
    "out of order": (45296, 45292, 45300, 45293),
    "twice": (45292, 45294, 45294, 45297),
    "years apart": (45292, 45658, 46388, 46753),
    "months out of order": (45352, 45292, 45383, 45323),
    "numbers": (1, 2.5, 5, 9),
    "with hours": (45292.25, 45292.75, 45293.5, 45296.1),
    "small": (1, 2.5, 5, 9),
}
CODES = ("d", "mmm", "yyyy", "mm:ss", "h:mm", "m/d/yyyy\\ h:mm", "[$-409]d\\-mmm;@", "0\\ &quot;d&quot;", "[Red]0", "dddd", "aaaa", "General;d", "0;0;0;@")


def case(kind="column", days="in order", code=CODE, axis=(None, 1), states=()):
    """`code` is the format of the cells, `axis` the one the axis states and whether it is linked to the cells'."""
    return {"kind": f"dated {kind}", "size": 18, "frame": list(WIDE), "days": days, "code": code, "axis": list(axis), "states": list(states), "drawn": "solid" not in states}


def numbered(kind="column", axis=(None, 1), states=()):
    return case(kind, "numbers", "0.00", axis, states)


CASES = (
    [case(kind, days) for kind in ("column", "line", "area") for days in tuple(DAYS)[:6]]
    + [case(kind, states=("gap",)) for kind in ("column", "line", "area")]
    + [case(kind, days, states=("two series",)) for kind in ("column", "line") for days in ("out of order", "twice")]
    + [case(code="mmm\\ yy"), case(axis=("yyyy", 0)), case(axis=("yyyy", 1)), case(axis=("", None))]
    + [numbered(), numbered(axis=("0.0", 0)), numbered(axis=("", None))]
    + [case(states=("table",)), numbered(states=("table",)), case(axis=("yyyy", 0), states=("table",)), numbered(axis=("0.0", 0), states=("table",))]
    + [case(kind, states=("levels", "named")) for kind in ("column", "line", "pie")]
    + [held(kind, states=("named",)) for kind in ("column", "pie") for held in (case, numbered)]
    + [case(kind, states=("point format", "named")) for kind in ("column", "pie")]
    + [case(states=("values", *more)) for more in ((), ("stated values",), ("unlinked values",))]
    + [case(days=days, states=("off",)) for days in ("out of order", "twice")]
    + [case(states=("turned",)), case("line", states=("mid",)), case(states=("days written",)), numbered(states=("words of numbers",))]
    + [case(code=code) for code in CODES]
    + [case(days="with hours"), case(days="with hours", code="d\\ mmm\\ h:mm"), case(days="small"), case("bar"), case("bar", "twice")]
    + [case(states=("solid",)), case("line", states=("solid",)), case("stock"), case("columns and line")]
    + [case("columns and line", states=("second",))]
)


def across(stated):
    states, days = stated["states"], DAYS[stated["days"]]
    if "levels" in states:
        level = "".join(f'<c:pt idx="{i}"><c:v>Q{i + 1}</c:v></c:pt>' for i in range(4))
        over = '<c:pt idx="0"><c:v>2024</c:v></c:pt><c:pt idx="2"><c:v>2025</c:v></c:pt>'
        return f'<c:multiLvlStrRef><c:f>Sheet1!$A$2:$B$5</c:f><c:multiLvlStrCache><c:ptCount val="4"/><c:lvl>{level}</c:lvl><c:lvl>{over}</c:lvl></c:multiLvlStrCache></c:multiLvlStrRef>'
    if "words of numbers" in states:
        return words("Sheet1!$A$2:$A$5", days)
    held = numbers("Sheet1!$A$2:$A$5", days).replace("General", stated["code"])
    if "gap" in states:
        held = held.replace(f'<c:pt idx="2"><c:v>{days[2]}</c:v></c:pt>', "")
    if "point format" in states:
        held = held.replace('<c:pt idx="1">', '<c:pt idx="1" formatCode="yyyy">')
    return held


def series(number, kind, stated, own):
    """One series drawn as `kind`, a column, a line, an area or the slices of a pie, over the values of the column of
    the sheet numbered `own`."""
    states, column = stated["states"], chr(66 + own)
    colour = ("4472C4", "ED7D31", "70AD47")[number]
    look = "" if kind == "pie" else f"<c:spPr>{stroke(colour, 2.25, None) if kind == 'line' else solid(colour)}</c:spPr>"
    marker = '<c:marker><c:symbol val="circle"/><c:size val="7"/></c:marker>' if kind == "line" and "solid" not in states else ""
    parts = "".join(f'<c:show{part} val="{int(part == "CatName")}"/>' for part in ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"))
    labels = f"<c:dLbls>{parts}</c:dLbls>" if "named" in states else ""
    values = numbers(f"Sheet1!${column}$2:${column}$5", tuple(value - 6 * own for value in VALUES))
    if "values" in states:
        values = values.replace("General", "0.00")
    return (
        f'<c:ser><c:idx val="{number}"/><c:order val="{number}"/><c:tx>{words(f"Sheet1!${column}$1", (("Sales", "Costs")[own],))}</c:tx>'
        f'{look}{marker}{labels}<c:cat>{across(stated)}</c:cat><c:val>{values}</c:val>{SMOOTH if kind == "line" else ""}</c:ser>'
    )


def drawn_axes(stated):
    """The axis of the categories, drawn, and that of the values, drawn where the slide is there for its labels."""
    states, (code, linked) = stated["states"], stated["axis"]
    axes = AXES.replace('<c:delete val="1"/>', '<c:delete val="0"/>', 2 if "values" in states else 1)
    if linked is not None:
        axes = axes.replace('<c:axPos val="b"/>', f'<c:axPos val="b"/><c:numFmt formatCode="{code or "General"}" sourceLinked="{linked}"/>', 1)
    beside = '<c:axPos val="l"/><c:numFmt formatCode="{}" sourceLinked="{}"/>'
    if "stated values" in states:
        axes = axes.replace(beside.format("General", 1), beside.format("0", 1))
    if "unlinked values" in states:
        axes = axes.replace(beside.format("General", 1), beside.format("General", 0))
    if "off" in states:
        axes = axes.replace('<c:auto val="1"/>', '<c:auto val="0"/>')
    if "turned" in states:
        axes = axes.replace('<c:orientation val="minMax"/>', '<c:orientation val="maxMin"/>', 1)
    if "mid" in states:
        axes = axes.replace('<c:crossBetween val="between"/>', '<c:crossBetween val="midCat"/>')
    if "days written" in states:
        axes = axes.replace("c:catAx>", "c:dateAx>").replace('<c:lblAlgn val="ctr"/>', "").replace('<c:noMultiLvlLbl val="0"/>', '<c:majorUnit val="3"/><c:majorTimeUnit val="days"/>')
    if stated["kind"] == "dated bar":
        turned = {"b": "l", "l": "b"}
        axes = re.sub('<c:axPos val="([bl])"/>', lambda side: f'<c:axPos val="{turned[side[1]]}"/>', axes)
    return axes


def columns(way, drawn):
    return f'<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="50"/>{AXIS_IDS}</c:barChart>'


def lines(drawn, ids=AXIS_IDS):
    return f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}<c:marker val="1"/>{ids}</c:lineChart>'


def second_pair(axes):
    """The second pair of axes, neither drawn, and their numbers."""
    second = re.sub('<c:(axId|crossAx) val="([12])"/>', lambda held: f'<c:{held[1]} val="{int(held[2]) + 2}"/>', axes)
    second = second.replace('<c:delete val="0"/>', '<c:delete val="1"/>').replace('<c:axPos val="l"/>', '<c:axPos val="r"/>')
    first = second.index("<c:valAx>")
    return second[first:] + second[:first], '<c:axId val="3"/><c:axId val="4"/>'


def chart(stated):
    kind, states, axes = stated["kind"].removeprefix("dated "), stated["states"], drawn_axes(stated)
    held = (0, 1, 1) if kind == "stock" else (0, 1) if "two series" in states else (0,)
    each = {"stock": "line", "bar": "column", "columns and line": "column"}.get(kind, kind)
    drawn = "".join(series(i, each, stated, own) for i, own in enumerate(held))
    if kind == "pie":
        return f'<c:pieChart><c:varyColors val="1"/>{drawn}<c:firstSliceAng val="0"/></c:pieChart>'
    if kind == "area":
        return f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{AXIS_IDS}</c:areaChart>{axes}'
    if kind == "stock":
        return f"<c:stockChart>{drawn}<c:hiLowLines/>{AXIS_IDS}</c:stockChart>{axes}"
    if kind == "line" and "solid" in states:
        depth = '<c:serAx><c:axId val="5"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:serAx>'
        return f'<c:line3DChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{AXIS_IDS}<c:axId val="5"/></c:line3DChart>{axes}{depth}'
    if kind == "line":
        return lines(drawn) + axes
    if "solid" in states:
        return f'<c:bar3DChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="50"/><c:shape val="box"/>{AXIS_IDS}<c:axId val="0"/></c:bar3DChart>{axes}'
    if kind == "columns and line":
        second, ids = second_pair(axes) if "second" in states else ("", AXIS_IDS)
        return columns("col", drawn) + lines(series(1, "line", stated, 0), ids) + axes + second
    table = '<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="0"/></c:dTable>' if "table" in states else ""
    return columns("bar" if kind == "bar" else "col", drawn) + axes + table
