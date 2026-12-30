"""The error bars of the deck: how long they are by the kind of amount they state, over blanks, negative values and
the edge of the plot, in charts whose values are summed or stand for shares, and along either axis."""

import re

from chart_parts import AXES, SMOOTH, crossed_axes, filled, numbers, solid, stroke, words
from layers import EVERY, WIDE, with_axes

NAMES = ("Q1", "Q2", "Q3", "Q4")
SERIES = (("4472C4", (30, 12, 28, 16)), ("70AD47", (20, 22, 18, 24)), ("ED7D31", (14, 26, 10, 32)))
BLANK = (("4472C4", (30, None, 28, 16)), ("70AD47", (20, 22, None, None)), ("ED7D31", (14, 26, 10, 32)))
SIGNED = (("4472C4", (30, -12, 28, -16)), ("70AD47", (-20, 22, -18, 24)), ("ED7D31", (14, -26, 10, -32)))
ACROSS = (1, 1.9, 2.8, 3.7)
PLUS, MINUS = (2, 4, 6, 8), (1, 3, 0, 5)
AREAS, BARS = ("areas", "percent areas"), ("columns", "stacked columns", "percent columns", "bars")


def case(kind, *states):
    return {"kind": f"errors {kind}", "size": 18, "frame": list(WIDE), "states": list(states), "drawn": True}


AMOUNTS = ("fixedVal 5", "percentage 25", "stdDev 1", "stdErr")
CASES = (
    [case("lines", amount) for amount in (*AMOUNTS, "stdDev 2", "cust", "cust short", "cust plus alone", "fixedVal", "stdDev", "percentage")]
    + [case(kind, amount) for kind in ("columns", "bars", "stacked columns", "stacked lines", "areas") for amount in AMOUNTS[1:]]
    + [case(kind, amount) for kind in ("percent columns", "percent lines") for amount in (*AMOUNTS, "fixedVal 0.05", "cust")]
    + [case("percent areas", amount, "drops") for amount in ("fixedVal 5", "percentage 25")]
    + [case("lines", amount, way) for amount in ("fixedVal 5", "stdDev 1", "cust") for way in ("plus", "minus")]
    + [case("lines", amount, "blanks") for amount in AMOUNTS[1:]]
    + [case(kind, amount, "signed") for kind in ("lines", "columns", "stacked columns") for amount in ("percentage 25", "cust", "stdDev 1", "stdErr")]
    + [case(kind, "fixedVal 5", "signed", way) for kind in ("columns", "stacked columns") for way in ("plus", "minus")]
    # Past the edges of the plot.
    + [case(kind, "fixedVal 25") for kind in ("lines", "columns", "bars", "scatter")]
    # Along either axis, and stating none.
    + [case("scatter", amount, "crossed") for amount in ("percentage 25", "stdDev 1", "stdErr", "cust")]
    + [case(kind, "fixedVal 5", "no way") for kind in ("scatter", "lines")]
    + [case(kind, "fixedVal 0.3", "along") for kind in ("lines", "columns", "bars", "areas", "scatter")]
    + [case("lines", "fixedVal 5", "logarithmic"), case("stacked columns", "fixedVal 5", "series lines", "axes")]
    # Along the categories, past the last of them too, and across the rows of a bar chart.
    + [case("lines", amount, "along") for amount in ("fixedVal 0.5", "fixedVal 0.6", "fixedVal 1.5", "fixedVal 1.6", "percentage 25", "stdDev 1", "stdErr", "cust")]
    + [case("columns", amount, "along") for amount in ("fixedVal 0.2", "fixedVal 0.25", "fixedVal 1.2", "percentage 10", "stdDev 1")]
    + [case("areas", "fixedVal 0.6", "along"), case("bars", "fixedVal 0.3", "up"), case("columns and lines", "fixedVal 0.6", "along")]
    # Amounts below nothing, stated for one point and without a sheet, and over what has none.
    + [case("lines", amount) for amount in ("fixedVal -5", "percentage -25", "stdDev -1", "cust turned", "cust one", "cust literal", "cust literals")]
    + [case("lines", "fixedVal 25", "logarithmic")]
    + [case("lines", amount, "blanks", "zeros") for amount in ("fixedVal 5", "stdDev 1")]
    + [case("lines", amount, "one point") for amount in ("stdDev 1", "stdErr")]
    # Whether the bars widen the ends an axis chooses.
    + [case(kind, "fixedVal 25", "automatic") for kind in ("lines", "columns", "bars", "stacked columns", "areas", "scatter")]
    + [case("lines", "fixedVal 25", "automatic", way) for way in ("plus", "minus")]
    + [case("lines", "stdDev 2", "automatic"), case("scatter", "fixedVal 2.5", "crossed", "automatic")]
    # The same of an axis that counts by powers of ten, of shares, and of points on the ends of the axis of the categories.
    + [case("lines", amount, "logarithmic", "automatic") for amount in ("fixedVal 5", "fixedVal 25")]
    + [case(kind, amount, "automatic") for kind, amount in (("percent columns", "fixedVal 5"), ("percent columns", "fixedVal 25"), ("percent lines", "percentage 50"))]
    + [case(kind, "fixedVal 0.6", "along", "on ticks") for kind in ("lines", "areas")]
    # Round bubbles.
    + [case("bubble", *states) for states in (("fixedVal 25",), *((amount, "crossed") for amount in ("percentage 25", "stdDev 1", "stdErr", "cust")), ("fixedVal 5", "no way"))]
)


def error_bars(states, i, way):
    kind, _, value = states[0].partition(" ")
    side = next((state for state in states if state in ("plus", "minus")), "both")
    amounts = ""
    if kind == "cust":
        count = 2 if value == "short" else 1 if value in ("one", "literal") else 4
        plus, minus = ([-one if value == "turned" else one for one in held[:count]] for held in (PLUS, MINUS))
        amounts = f'<c:plus>{numbers("Sheet1!$J$2:$J$5", plus)}</c:plus>'
        amounts += "" if value == "plus alone" else f'<c:minus>{numbers("Sheet1!$K$2:$K$5", minus)}</c:minus>'
        if value.startswith("literal"):
            amounts = re.sub("<c:numRef><c:f>.*?</c:f><c:numCache>", "<c:numLit>", amounts).replace("</c:numCache></c:numRef>", "</c:numLit>")
        value = ""
    amounts += f'<c:val val="{value}"/>' if value else ""
    way = f'<c:errDir val="{way}"/>' if way else ""
    return f'<c:errBars>{way}<c:errBarType val="{side}"/><c:errValType val="{kind}"/><c:noEndCap val="1"/>{amounts}<c:spPr>{stroke(EVERY[i], 1.5, None)}</c:spPr></c:errBars>'


def chosen_ends(axes):
    """The axes with the ends of the values left to them and their labels drawn."""
    across, up = axes[: axes.rindex("<c:valAx>")], axes[axes.rindex("<c:valAx>") :]
    chosen = [re.sub('<c:max val="[^"]*"/><c:min val="[^"]*"/>', "", axis) for axis in (across, up)]
    return "".join(axis.replace('<c:delete val="1"/>', '<c:delete val="0"/>') if axis != whole else axis for axis, whole in zip(chosen, (across, up)))


def blanked(ref, values):
    """The numbers of a reference, those that are None left out."""
    held = numbers(ref, ["" if value is None else value for value in values])
    for i, value in enumerate(values):
        held = held.replace(f'<c:pt idx="{i}"><c:v></c:v></c:pt>', "") if value is None else held
    return held


def chart(stated):
    states, kind, drawn = stated["states"], stated["kind"].removeprefix("errors "), ""
    crossed = kind in ("scatter", "bubble")
    held = BLANK if "blanks" in states else SIGNED if "signed" in states else SERIES
    if "one point" in states:
        held = [(colour, (values[0], None, None, None)) for colour, values in held]
    for i, (colour, values) in enumerate(held):
        line = f"<c:spPr>{stroke(colour, 2.25, None)}</c:spPr>" if kind.endswith("lines") or kind == "scatter" else filled(colour)
        marker = "" if kind in AREAS or kind == "bubble" else '<c:invertIfNegative val="0"/>' if kind in BARS else '<c:marker><c:symbol val="none"/></c:marker>'
        ways = ["x"] if "along" in states else ["y"] if "up" in states else [""] if "no way" in states else ["x", "y"] if "crossed" in states else ["y"] if kind not in BARS else [""]
        errors = "".join(error_bars(states, i, way) for way in ways)
        head = f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{words(f"Sheet1!${chr(66 + i)}$1", (f"S{i + 1}",))}</c:tx>{line}{marker}{errors}'
        up = blanked(f"Sheet1!${chr(66 + i)}$2:${chr(66 + i)}$5", values)
        if crossed:
            across = numbers("Sheet1!$A$2:$A$5", [round(x + 0.3 * i, 2) for x in ACROSS])
            sizes = f'<c:bubbleSize>{numbers("Sheet1!$H$2:$H$5", (1, 1, 1, 1))}</c:bubbleSize><c:bubble3D val="0"/>' if kind == "bubble" else SMOOTH
            drawn += f"{head}<c:xVal>{across}</c:xVal><c:yVal>{up}</c:yVal>{sizes}</c:ser>"
        else:
            smooth = SMOOTH if kind.endswith("lines") else ""
            drawn += f'{head}<c:cat>{words("Sheet1!$A$2:$A$5", NAMES)}</c:cat><c:val>{up}</c:val>{smooth}</c:ser>'
    ids = '<c:axId val="1"/><c:axId val="2"/>'
    if crossed:
        element = "bubbleChart" if kind == "bubble" else "scatterChart"
        style = "" if kind == "bubble" else '<c:scatterStyle val="lineMarker"/>'
        scale = '<c:bubbleScale val="20"/>' if kind == "bubble" else ""
        axes = chosen_ends(crossed_axes()) if "automatic" in states else crossed_axes()
        return f'<c:{element}>{style}<c:varyColors val="0"/>{drawn}{scale}{ids}</c:{element}>{axes}'
    share, stacked = kind.startswith("percent"), kind.startswith("stacked")
    axes = AXES.replace('<c:max val="40"/>', f'<c:max val="{1 if share else 100 if stacked else 40}"/>')
    if "signed" in states:
        axes = axes.replace('<c:min val="0"/>', f'<c:min val="{-100 if stacked else -40}"/>')
    if "logarithmic" in states:
        axes = axes.replace('<c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/>', '<c:scaling><c:logBase val="10"/><c:orientation val="minMax"/><c:max val="100"/><c:min val="1"/>')
    if "on ticks" in states:
        axes = axes.replace('<c:crossBetween val="between"/>', '<c:crossBetween val="midCat"/>')
    axes = chosen_ends(axes) if "automatic" in states else axes
    grouping = "percentStacked" if share else "stacked" if stacked else "clustered" if kind in BARS else "standard"
    varied = f'<c:grouping val="{grouping}"/><c:varyColors val="0"/>{drawn}'
    if kind in AREAS:
        drops = f"<c:dropLines><c:spPr>{stroke('7030A0', 3, None)}</c:spPr></c:dropLines>" if "drops" in states else ""
        return f"<c:areaChart>{varied}{drops}{ids}</c:areaChart>{axes}"
    if kind == "columns and lines":
        first, rest = drawn[: drawn.index("</c:ser>") + 8], drawn[drawn.index("</c:ser>") + 8 :]
        columns = re.sub("<c:marker>.*?</c:marker>|<c:smooth .*?/>", "", re.sub("<c:spPr>.*?</c:spPr>", filled(SERIES[0][0]), first, count=1))
        columns = f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{columns}<c:gapWidth val="50"/>{ids}</c:barChart>'
        return f'{columns}<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{rest}<c:marker val="1"/>{ids}</c:lineChart>{axes}'
    if kind.endswith("lines"):
        return f'<c:lineChart>{varied}<c:marker val="1"/>{ids}</c:lineChart>{axes}'
    way = "bar" if kind == "bars" else "col"
    if kind == "bars":
        axes = axes.replace('<c:axPos val="b"/>', '<c:axPos val="x"/>').replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:axPos val="x"/>', '<c:axPos val="l"/>')
    joined = f"<c:serLines><c:spPr>{stroke('000000', 3, None)}</c:spPr></c:serLines>" if "series lines" in states else ""
    axes = with_axes(axes) if "axes" in states else axes
    overlap = 100 if grouping != "clustered" else 0
    return f'<c:barChart><c:barDir val="{way}"/>{varied}<c:gapWidth val="50"/><c:overlap val="{overlap}"/>{joined}{ids}</c:barChart>{axes}'
