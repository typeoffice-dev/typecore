"""The scatter charts of the deck: what stands over what where lines, markers, labels, error bars and trendlines meet."""

import re

from chart_parts import SMOOTH, crossed_axes, filled, numbers, stroke, trendline, words
from layers import TITLE, WIDE, with_axes

SERIES = (("4472C4", (30, 12, 28, 16)), ("70AD47", (20, 22, 18, 24)), ("ED7D31", (14, 26, 10, 32)))


def case(states, kind="scatter", size=18, frame=WIDE):
    return {"kind": kind, "size": size, "frame": list(frame), "states": list(states), "drawn": True}


CASES = (
    [case(states) for states in (("markers",), ("markers", "errors"), ("markers", "errors across"), ("markers", "errors", "errors across", "caps"))]
    + [case(("markers", "errors", "errors across", "trend", "labels"))]
    + [case(states, "bare scatter") for states in (("markers",), ("markers", "errors", "errors across", "trend", "labels"))]
    + [case(("markers", "errors", "trend", "labels"), "one bare scatter")]
    # The error bars up before the ones across in the file, and the axes drawn.
    + [case(("markers", "errors", "errors across", "up first"))]
    + [case(("markers", "errors", "errors across", "trend", "labels", "axes"), kind) for kind in ("scatter", "one bare scatter")]
    # Points past the ends of both axes.
    + [case(("markers", "errors", "errors across", "trend", "labels", "axes", "past"))]
    # Numbers on both sides of the axes, whose labels stand beside them or along the plot, and axes the other way round.
    + [case(("signed", *states)) for states in ((), ("across low",), ("up low",), ("across low", "up low"), ("across high", "up high"), ("across turned", "up turned"), ("across far", "up far"))]
    # The same axes crossing where they do between the categories of a chart of categories, on them or as the file leaves
    # it, and at a number; and axes from 0 on.
    + [case(states) for states in (("signed", "on numbers"), ("signed", "untold"), ("signed", "at numbers"), ("signed", "on numbers", "at numbers"), ("drawn",), ("drawn", "on numbers"))]
    + [case(("signed", f"{name} on numbers")) for name in ("across", "up")]
    # The axis across along the top of the plot and the one up on its right, by the size of their text and the frame.
    + [case(("signed", *states)) for states in (("across far",), ("up far",), ("on numbers", "across far"), ("on numbers", "across far", "up far"), ("across far", "up high"), ("across high", "up far"))]
    + [case(("signed", *states), size=size) for size in (10, 28) for states in (("across far",), ("across far", "up far"))]
    + [case(("signed", "across far", "up far"), frame=(36, 36, 420, 240)), case(("drawn", "across far", "up far"))]
    # A plot whose box leaves its labels no room in the frame.
    + [{**case(("drawn", target)), "box": [0, 0, 1, 1]} for target in ("inner box", "outer box")]
    # One axis that runs the other way, the labels of the other beside it or along either side, and titles.
    + [case(("signed", "ticked", f"{turned} turned", *more)) for turned, other in (("across", "up"), ("up", "across")) for more in ((), (f"{other} low",), (f"{other} high",))]
    + [case(("signed", "ticked", "titled", *more)) for more in ((), ("across high", "up high"), ("across far", "up far"))]
    # Plots whose boxes stand at one edge of the frame.
    + [{**case(("drawn", "inner box")), "box": list(box)} for box in ((0, 0.3, 0.6, 0.4), (0.5, 0.3, 0.5, 0.4), (0.3, 0, 0.5, 0.5), (0.3, 0.5, 0.5, 0.5))]
)


def labelled(axes, states):
    """Two axes that choose their ends, their labels drawn: beside them, or along the low or the high side of the plot; each
    running the other way or crossing the other at its far end where `states` says so."""
    whole = axes.index("<c:valAx>", 1)
    held = []
    for name, axis in (("across", axes[:whole]), ("up", axes[whole:])):
        axis = re.sub('<c:max val="[^"]*"/><c:min val="[^"]*"/>', "", axis).replace('<c:delete val="1"/>', '<c:delete val="0"/>')
        for side in ("low", "high"):
            axis = axis.replace('val="nextTo"', f'val="{side}"') if f"{name} {side}" in states else axis
        axis = axis.replace('val="minMax"', 'val="maxMin"') if f"{name} turned" in states else axis
        axis = axis.replace('<c:crosses val="autoZero"/>', f'<c:crossesAt val="{5 if name == "across" else 1}"/>') if "at numbers" in states else axis
        axis = axis.replace('<c:majorTickMark val="none"/>', '<c:majorTickMark val="out"/>') if "ticked" in states else axis
        axis = axis.replace("<c:numFmt", f"{TITLE}<c:numFmt", 1) if "titled" in states else axis
        between = '<c:crossBetween val="between"/>'
        axis = axis.replace(between, between.replace("between", "midCat")) if {"on numbers", f"{name} on numbers"} & set(states) else axis.replace(between, "") if "untold" in states else axis
        held.append(axis.replace('<c:crosses val="autoZero"/>', '<c:crosses val="max"/>') if f"{name} far" in states else axis)
    return "".join(held)


def chart(stated):
    states, kind, drawn = stated["states"], stated["kind"], ""
    for i, (colour, up) in enumerate(SERIES):
        signed = "signed" in states
        across = [round((-1.5 if signed else 1) + 0.9 * at + 0.3 * i, 4) for at in range(4)]
        up = [value - 20 for value in up] if signed else up
        bare = kind == "bare scatter" or (kind == "one bare scatter" and i == 1)
        line = f'<c:spPr>{"<a:ln><a:noFill/></a:ln>" if bare else stroke(colour, 6, None)}</c:spPr>'
        marker = f'<c:marker><c:symbol val="circle"/><c:size val="14"/>{filled(colour)}</c:marker>'
        shown = "".join(f'<c:show{part} val="{int(part == "Val")}"/>' for part in ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"))
        labels = f'<c:dLbls><c:dLblPos val="ctr"/>{shown}</c:dLbls>' if "labels" in states else ""
        trend = trendline() if "trend" in states and i == 0 else ""
        errors = ""
        ways = (("errors across", "x", 0.4), ("errors", "y", 5))
        for state, way, amount in reversed(ways) if "up first" in states else ways:
            bar = f'<c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="{int("caps" not in states)}"/><c:val val="{amount}"/><c:spPr>{stroke("00B0F0", 3, None)}</c:spPr>'
            errors += f'<c:errBars><c:errDir val="{way}"/>{bar}</c:errBars>' if state in states and i == 1 else ""
        drawn += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{words(f"Sheet1!${chr(66 + i)}$1", (f"S{i + 1}",))}</c:tx>{line}{marker}{labels}{trend}{errors}'
            f'<c:xVal>{numbers("Sheet1!$A$2:$A$5", across)}</c:xVal><c:yVal>{numbers(f"Sheet1!${chr(66 + i)}$2:${chr(66 + i)}$5", up)}</c:yVal>{SMOOTH}</c:ser>'
        )
    axes = with_axes(crossed_axes()) if "axes" in states else labelled(crossed_axes(), states) if {"signed", "drawn"} & set(states) else crossed_axes()
    if "past" in states:
        axes = axes.replace('<c:max val="40"/><c:min val="0"/>', '<c:max val="28"/><c:min val="12"/>').replace('<c:max val="5"/><c:min val="0"/>', '<c:max val="3.5"/><c:min val="1.5"/>')
    return f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{drawn}<c:axId val="1"/><c:axId val="2"/></c:scatterChart>{axes}'
