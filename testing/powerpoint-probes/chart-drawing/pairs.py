"""Charts whose second pair of axes is drawn: the axis across it, of numbers where a scatter chart stands on the pair and
of categories under any other, and the rooms the two pairs take beside one another."""

from chart_parts import SMOOTH, numbers, solid, words
from layers import WIDE

NAMES = ("Q1", "Q2", "Q3", "Q4")
LONG = ("January 2024", "February 2024", "March 2024", "April 2024")
FIRST, SECOND = (18, 24, 21, 30), (30, 60, 45, 70)
ACROSS, SIGNED = (1, 2, 3, 4), (-2, 1, 3, 5)
DAYS = (45292, 45293, 45294, 45296)
# The line of each axis of the second pair, by which it is told from the first pair's.
X_LINE, Y_LINE = "7030A0", "00B050"


def case(kind, *states, frame=WIDE, size=18):
    return {"kind": f"pair {kind}", "size": size, "frame": list(frame), "states": list(states), "drawn": True}


SCATTER = (
    [("x max",), ("x zero",), ("x min",), ("x max", "y zero"), ("x zero", "y zero"), ("x at 20",), ("x max", "y reversed"), ("x zero", "y reversed")]
    + [("x max", "x reversed"), ("x zero", "x reversed"), ("x max", "x low"), ("x max", "x high"), ("x zero", "x high"), ("x zero", "x low"), ("x max", "x none"), ("x zero", "x none")]
    + [("x max", "x title"), ("x zero", "x title"), ("x max", "x grid"), ("x max", "marks out"), ("x zero", "marks out"), ("x max", "y deleted"), ("x zero", "y deleted")]
    + [(way, first) for first in ("first deleted", "first max", "first none", "first title") for way in ("x max", "x zero")]
    + [("x max", "signed", "y zero"), ("x zero", "signed", "y zero"), ("x max", "signed"), ("x max", "title"), ("x max", "legend t"), ("x zero", "legend b")]
)
NAMED = (
    [("x max",), ("x zero",), ("x max", "y reversed"), ("x zero", "y reversed"), ("x max", "y zero"), ("x max", "x reversed"), ("x at 20",)]
    + [("x max", "x low"), ("x max", "x high"), ("x zero", "x high"), ("x zero", "x low"), ("x max", "x none"), ("x zero", "x none"), ("x max", "x title"), ("x zero", "x title")]
    + [("x max", "marks out"), ("x zero", "marks out"), ("x max", "long"), ("x zero", "long"), ("x max", "y deleted"), ("x zero", "y deleted")]
    + [(way, first) for first in ("first deleted", "first max", "first none") for way in ("x max", "x zero")]
)
CASES = (
    [case("scatter", *states) for states in SCATTER]
    + [case("scatter", way, size=10) for way in ("x max", "x zero")]
    + [case("scatter", "x max", frame=(36, 36, 300, 200)), case("scatter", "x max", "on lines"), case("scatter", "x max", "on areas"), case("scatter", "x max", "on scatter"), case("scatter", "x zero", "on scatter")]
    + [case("lines", *states) for states in NAMED]
    + [case("lines", way, size=10) for way in ("x max", "x zero")]
    + [case(kind, way) for kind in ("dates", "columns", "areas") for way in ("x max", "x zero")]
    + [case("bars", *states) for states in (("x max",), ("x zero",), ("x max", "x title"), ("x zero", "x title"), ("x max", "marks out"), ("x max", "first deleted"))]
    + [case("bars", way, size=10) for way in ("x max", "x zero")]
)


def crossing(states, axis):
    """Where an axis crosses the other: `<axis> max`, `min`, `zero` or `at <value>`."""
    for state in states:
        way = state.removeprefix(f"{axis} ")
        if way == state:
            continue
        if way.startswith("at "):
            return f'<c:crossesAt val="{way[3:]}"/>'
        if way in ("max", "min", "zero"):
            return f'<c:crosses val="{way.replace("zero", "autoZero")}"/>'
    return '<c:crosses val="max"/>' if axis == "y" else '<c:crosses val="autoZero"/>'


def axis_title(text):
    run = f'<a:p><a:pPr><a:defRPr sz="1400"/></a:pPr><a:r><a:rPr lang="en-US" sz="1400"/><a:t>{text}</a:t></a:r></a:p>'
    return f"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/>{run}</c:rich></c:tx><c:overlay val=\"0\"/></c:title>"


def axis(tag, ids, place, cross, *, runs="minMax", limits="", deleted=False, grid="", title="", code="", marks="none", labels="nextTo", line="", tail=""):
    own, other = ids
    look = f'<c:spPr><a:ln w="12700">{solid(line)}</a:ln></c:spPr>' if line else ""
    return (
        f'<c:{tag}><c:axId val="{own}"/><c:scaling><c:orientation val="{runs}"/>{limits}</c:scaling><c:delete val="{int(deleted)}"/><c:axPos val="{place}"/>'
        f'{grid}{title}{code}<c:majorTickMark val="{marks}"/><c:minorTickMark val="none"/><c:tickLblPos val="{labels}"/>{look}<c:crossAx val="{other}"/>{cross}{tail}</c:{tag}>'
    )


NAMES_TAIL = '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>'
DATES_TAIL = '<c:auto val="1"/><c:lblOffset val="100"/><c:baseTimeUnit val="days"/>'
BETWEEN, MID = '<c:crossBetween val="between"/>', '<c:crossBetween val="midCat"/>'
GENERAL = '<c:numFmt formatCode="General" sourceLinked="1"/>'


def limits(low, high):
    return f'<c:max val="{high}"/><c:min val="{low}"/>'


def series(at, colour, cats, values, line, *, tag="cat", marker=""):
    look = f'<c:spPr><a:ln w="28575">{solid(colour)}</a:ln></c:spPr>' if line else f"<c:spPr>{solid(colour)}</c:spPr>"
    if tag == "xVal":
        across, up = f"<c:xVal>{cats}</c:xVal>", f'<c:yVal>{numbers("Sheet1!$C$2:$C$5", values)}</c:yVal>{SMOOTH}'
    else:
        across, up = f"<c:cat>{cats}</c:cat>", f'<c:val>{numbers("Sheet1!$C$2:$C$5", values)}</c:val>'
    return f'<c:ser><c:idx val="{at}"/><c:order val="{at}"/><c:tx>{words("Sheet1!$B$1", (f"S{at + 1}",))}</c:tx>{look}{marker}{across}{up}</c:ser>'


NONE = '<c:marker><c:symbol val="none"/></c:marker>'


def plot(kind, at, colour, cats, values, ids):
    ids = "".join(f'<c:axId val="{one}"/>' for one in ids)
    if kind in ("columns", "bars"):
        way = "col" if kind == "columns" else "bar"
        gap = 50 if at == 0 else 300
        return f'<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series(at, colour, cats, values, False)}<c:gapWidth val="{gap}"/>{ids}</c:barChart>'
    if kind == "areas":
        return f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{series(at, colour, cats, values, False)}{ids}</c:areaChart>'
    if kind == "scatter":
        body = series(at, colour, cats, values, True, tag="xVal", marker=NONE)
        return f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{body}{ids}</c:scatterChart>'
    return f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{series(at, colour, cats, values, True, marker=NONE)}<c:marker val="1"/>{ids}</c:lineChart>'


def chart(stated):
    kind, states = stated["kind"].split()[1], stated["states"]
    beside = kind == "bars"
    under = next((state.removeprefix("on ") for state in states if state.startswith("on ")), "bars" if beside else "columns")
    marks = "out" if "marks out" in states else "none"
    names = LONG if "long" in states else NAMES
    cats = words("Sheet1!$A$2:$A$5", names)
    foot, side, far, over = ("l", "b", "t", "r") if beside else ("b", "l", "r", "t")
    if under == "scatter":
        first_cats = numbers("Sheet1!$A$2:$A$5", ACROSS)
        first = axis("valAx", (1, 2), foot, '<c:crosses val="autoZero"/>', limits=limits(0, 5), code=GENERAL, tail=MID)
    else:
        first_cats = cats
        first = axis(
            "catAx", (1, 2), foot, '<c:crosses val="max"/>' if "first max" in states else '<c:crosses val="autoZero"/>',
            deleted="first deleted" in states, labels="none" if "first none" in states else "nextTo", marks=marks, tail=NAMES_TAIL,
            title=axis_title("First") if "first title" in states else "",
        )
    values = axis("valAx", (2, 1), side, '<c:crosses val="autoZero"/>', limits=limits(0, 40), code=GENERAL, tail=MID if under in ("areas", "scatter") else BETWEEN)
    second_values = axis(
        "valAx", (4, 3), far, crossing(states, "y"), runs="maxMin" if "y reversed" in states else "minMax", limits=limits(0, 80), code=GENERAL,
        deleted="y deleted" in states, line=Y_LINE, tail=MID if kind in ("areas", "scatter") else BETWEEN,
    )
    position = next((state.removeprefix("x ") for state in states if state in ("x low", "x high", "x none")), "nextTo")
    common = {
        "runs": "maxMin" if "x reversed" in states else "minMax",
        "marks": marks,
        "labels": position,
        "line": X_LINE,
        "title": axis_title("Second") if "x title" in states else "",
        "grid": f'<c:majorGridlines><c:spPr><a:ln w="9525">{solid("C00000")}</a:ln></c:spPr></c:majorGridlines>' if "x grid" in states else "",
    }
    place = over if any(state == "x max" for state in states) else foot
    if kind == "scatter":
        low, high = (-4, 6) if "signed" in states else (0, 5)
        across = axis("valAx", (3, 4), place, crossing(states, "x"), limits=limits(low, high), code=GENERAL, tail=MID, **common)
        second_cats = numbers("Sheet1!$D$2:$D$5", SIGNED if "signed" in states else ACROSS)
    elif kind == "dates":
        across = axis("dateAx", (3, 4), place, crossing(states, "x"), code='<c:numFmt formatCode="d\\ mmm" sourceLinked="0"/>', tail=DATES_TAIL, **common)
        second_cats = numbers("Sheet1!$D$2:$D$5", DAYS).replace("General", "d\\ mmm")
    else:
        across = axis("catAx", (3, 4), place, crossing(states, "x"), tail=NAMES_TAIL, **common)
        second_cats = cats
    drawn = "lines" if kind == "dates" else kind
    return plot(under, 0, "4472C4", first_cats, FIRST, (1, 2)) + plot(drawn, 1, "ED7D31", second_cats, SECOND, (3, 4)) + first + values + second_values + across
