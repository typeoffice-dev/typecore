"""The line and stock charts of the deck, and charts of areas and columns with the same parts: what stands over what
where bars between the first and the last series, lines from the highest to the lowest, drop lines, markers, labels,
error bars and trendlines meet, and how long the ends of error bars are."""

import re

from chart_parts import AXES, filled, numbers, solid, stroke, trendline, words

WIDE = (36, 36, 648, 333)
NAMES = ("Q1", "Q2", "Q3", "Q4")
SERIES = (("4472C4", (30, 12, 28, 16)), ("70AD47", (20, 22, 18, 24)), ("ED7D31", (14, 26, 10, 32)))
STOCK = (("4472C4", (20, 26, 16, 30)), ("70AD47", (32, 34, 28, 36)), ("FFC000", (10, 12, 8, 16)), ("ED7D31", (27, 18, 24, 20)))
# Values whose columns are lower than their labels, and some that are higher; on both sides of the axis; and in stacks.
SHORT = ((0, 1, 2, 3), (3.5, 4, 5, 6), (8, 7, 4.5, 2.5))
SHORT_SIGNED = ((-1, -2, -4, -6), (1, 2, 4, 6), (0, -3, -8, -12))
SHORT_STACKED = ((2, 3, 1, 5), (1, 2, 8, 3), (6, 2, 1, 4))
UP, DOWN, DROP, HIGH = "BDD7EE", "F8CBAD", "7030A0", "000000"
ALL = ("drops", "high-low", "bars", "errors", "every", "trend", "labels", "markers")
AXES_DRAWN = ("names drawn", "values drawn")


def case(kind, states, frame=WIDE, size=18):
    return {"kind": kind, "size": size, "frame": list(frame), "states": list(states), "drawn": True}


CASES = (
    [case("lines", states) for states in (("bars",), ("bars", "markers"), ("bars", "high-low"), ("bars", "drops"), ("bars", "markers", "high-low", "drops"))]
    + [case("lines", ("bars", "markers", "high-low", "drops", more)) for more in ("labels", "errors", "trend")]
    + [case("lines", ("markers", "high-low", "drops")), case("lines", ("markers", "drops", "errors", "trend", "labels"))]
    + [case("stock", states) for states in (("bars", "high-low"), ("bars", "high-low", "markers"), ("bars", "high-low", "lines", "markers"), ("bars", "high-low", "markers", "labels"), ("high-low", "markers", "lines"))]
    + [case("columns and lines", ("bars", "markers", "high-low", "drops")), case("stacked lines", ("bars", "markers", "high-low", "drops"))]
    + [case("lines", ("bars", "markers", f"gap {gap}")) for gap in (0, 50, 500)]
    + [case("lines", ("bars", "markers", "unstated"))]
    + [case("bare lines", states) for states in (("bars", "markers"), ("bars", "markers", "high-low", "drops"), ("bars", "markers", "high-low", "drops", "labels", "errors", "trend"), ("markers", "high-low"))]
    + [case("one bare line", ("bars", "markers", "high-low", "drops"))]
    # Drop lines, error bars and a trendline of a stock chart, and lines that state nothing.
    + [case("stock", states) for states in (("drops",), ("high-low", "markers", "drops"), ("bars", "high-low", "lines", "markers", "drops", "labels", "errors", "trend"), ("bars", "high-low", "markers", "drops", "labels", "errors", "trend"))]
    + [case(kind, ("bars", "high-low", "drops", "markers", "unstated")) for kind in ("lines", "stock")]
    + [case("lines", ("bars", "labels", "trend")), case("columns and lines", ("bars", "markers", "labels", "errors", "trend"))]
    # The outlines of the markers are automatic: which colours they take beside columns with a number far from theirs.
    + [case("columns and lines", ("markers", f"index {index}")) for index in (5, 6, 12, 40)]
    # Error bars with ends, by the width of their line and the frame.
    + [case("lines", ("markers", "errors", "caps", *more)) for more in ((), ("errors 0.5",), ("errors 6",), ("errors unstated",))]
    + [case("lines", ("markers", "errors", "caps"), frame) for frame in ((36, 36, 200, 160), (0, 0, 720, 405))]
    # Drop lines and high-low lines of points on both sides of the axis.
    + [case(kind, ("drops", "markers", "under", *more)) for kind in ("lines", "stock") for more in ((), ("high-low", "bars"))]
    # The same parts of areas and of columns and bars, one half over the next.
    + [case("areas", states) for states in (("drops",), ("drops", "errors", "trend", "labels"), ("drops", "unstated"), ("drops", "under"))]
    + [case(kind, states) for kind in ("columns", "bars") for states in (("errors",), ("errors", "caps", "trend", "labels"))]
    # The same with the axes and the gridlines drawn, error bars on every series, and one chart over another.
    + [case(kind, ("errors", "every", "trend", "labels", "axes")) for kind in ("columns", "bars", "stacked columns")]
    + [case(kind, ("drops", "errors", "every", "trend", "labels", "axes")) for kind in ("areas", "stacked areas", "stacked lines")]
    + [case(kind, ("drops", "high-low", "bars", "errors", "every", "trend", "labels", "markers", "axes")) for kind in ("lines", "one bare line", "stock")]
    + [case(kind, ("drops", "high-low", "bars", "errors", "every", "trend", "labels", "markers", "axes")) for kind in ("columns and lines", "areas and lines")]
    # Two charts of one kind, or columns and lines, each over a pair of axes and with parts of its own.
    + [case(f"two {kind}", ("drops", "high-low", "bars", "errors", "every", "trend", "labels", "markers")) for kind in ("lines", "columns", "areas", "stacked columns")]
    + [case(kind, ("drops", "high-low", "bars", "errors", "every", "trend", "labels", "markers", "second axes")) for kind in ("columns and lines", "areas and lines")]
    + [case(f"two {kind}", ("labels", "larger", "automatic")) for kind in ("lines", "columns")]
    + [case(kind, ("labels", "second axes", "second drawn")) for kind in ("columns and lines", "areas and lines")]
    # The axes the other way round.
    + [
        case(kind, ("drops", "high-low", "bars", "errors", "every", "trend", "labels", "axes", *turned))
        for turned in (("names turned",), ("values turned",), ("names turned", "values turned"))
        for kind in ("lines", "columns", "bars", "areas", "stacked columns")
    ]
    # One of the two axes left out or its line, and the gridlines of both drawn.
    + [case(kind, ("axes", less)) for kind in ("lines", "columns") for less in ("names deleted", "values deleted", "names unpainted", "values unpainted")]
    # The first point and the last on the ends of the axis.
    + [case(kind, ("drops", "high-low", "bars", "errors", "every", "labels", "axes", "on ticks")) for kind in ("lines", "stock", "columns", "areas")]
    # A trendline before the first category and past the last.
    + [case("lines", ("trend", f"{way} {periods}")) for way in ("forward", "backward") for periods in (0.3, 0.5, 0.6, 1.5)]
    + [case(kind, ("trend", f"forward {periods}")) for kind in ("columns", "areas") for periods in (0.5, 0.6)]
    # Values past both ends of the axis, and outlines on the edges of the plot.
    + [case(kind, (*ALL, "past")) for kind in ("lines", "stock", "columns", "bars", "areas", "stacked columns", "stacked areas", "stacked lines", "columns and lines")]
    + [case(kind, ("outlined", *more)) for more in ((), ("past",)) for kind in ("columns", "bars", "areas", "stacked columns")]
    # Categories without a name.
    + [case(kind, ("unnamed", *AXES_DRAWN)) for kind in ("lines", "columns", "bars", "areas", "stock")]
    # Values on both sides of the axis where one chart stands over another.
    + [case(kind, ("under", *AXES_DRAWN, *more)) for kind, *more in (("columns",), ("columns", "names low"), ("columns and lines",), ("columns and lines", "names low"), ("areas and lines",), ("two columns",), ("columns and lines", "second axes"))]
    # A trendline past the points on the ends of the axis, over one chart of two and beside an axis that crosses at a
    # category.
    + [case("lines", ("trend", past, "on ticks")) for past in ("forward 0.5", "forward 1", "forward 1.5", "backward 0.5", "backward 1.5")]
    + [case("areas", ("trend", "forward 0.6", "on ticks"))]
    + [case("columns and lines", ("trend", past)) for past in ("forward 0.6", "backward 0.6")]
    + [case("lines", ("trend", past, crossing, *AXES_DRAWN)) for past, crossing in (("backward 0.6", "crossing 1"), ("backward 0.6", "crossing 2"), ("forward 0.6", "crossing 3"))]
    # The labels of the values without names beside them, in a box of its own and turned.
    + [case(kind, ("values drawn", box)) for box in ("inner box", "outer box") for kind in ("lines", "bars")]
    + [case(kind, (*AXES_DRAWN, "outer box")) for kind in ("lines", "bars")]
    + [case(kind, ("values drawn", f"turned {turn}")) for kind, turn in (("bars", -45), ("bars", 45), ("bars", -90))]
    # The glow and the shadow of a series past the edges of the plot, which stand in the PDF as pictures.
    + [
        {**case(kind, (effect, "past", *more)), "drawn": False}
        for kind, effect, *more in (("lines", "glow"), ("lines", "shadow"), ("columns", "glow"), ("columns", "shadow"), ("bars", "glow"), ("areas", "glow"), ("areas", "shadow"), ("bare lines", "glow", "markers"))
    ]
    # An axis along the top of the plot or on its right, or only its labels there, by the size and the face of its text and
    # with a title of its own.
    + [case("columns", (*AXES_DRAWN, state)) for state in ("names far", "names high", "values turned")]
    + [case("bars", (*AXES_DRAWN, state)) for state in ("values far", "values high", "names turned")]
    + [
        case(kind, (*AXES_DRAWN, state), size=size)
        for size in (10, 28)
        for kind, state in (("columns", "names far"), ("columns", "names high"), ("bars", "values far"), ("bars", "values high"))
    ]
    + [{**case("columns", (*AXES_DRAWN, state)), "face": face} for face in ("Arial", "Malgun Gothic") for state in ("names far", "names high")]
    + [case("columns", (*AXES_DRAWN, "names far", "names titled")), case("bars", (*AXES_DRAWN, "values far", "values titled"))]
    + [case("columns", (*AXES_DRAWN, "names far", "values far"))]
    + [case(kind, ("drops", "high-low", "bars", "markers", *AXES_DRAWN, "names far")) for kind in ("lines", "areas")]
    # Slots before the first category beside an axis that crosses at a category.
    + [
        case("lines", ("trend", past, crossing, *AXES_DRAWN))
        for past, crossing in (("backward 1", "crossing 1"), ("backward 1", "crossing 2"), ("backward 1.5", "crossing 3"), ("forward 1", "crossing 5"))
    ]
    # Categories without a name in data labels and on an axis of days.
    + [case(kind, ("unnamed", "labels", "named labels", *AXES_DRAWN)) for kind in ("lines", "columns")]
    + [case("lines", ("unnamed", "dated", *AXES_DRAWN))]
    # Marks and gridlines at every third category.
    + [case(kind, ("axes", "skip 3", *turned)) for turned in ((), ("names turned",)) for kind in ("lines", "columns", "bars")]
    + [case("lines", ("axes", "skip 3", "on ticks", *turned)) for turned in ((), ("names turned",))]
    # Labels at the edges of the frame, by their size.
    + [case("lines", ("markers", "labels", "past"), size=size) for size in (10, 28)]
    + [case("lines", ("labels", "named labels", "on ticks"), size=size) for size in (10, 18, 28)]
    + [case("columns", ("labels", "past"), size=28), case("bars", ("labels", "past"), size=10)]
    # The glow and the shadow of a series that ends at the edges of the plot.
    + [
        {**case(kind, (effect, *more)), "drawn": False}
        for kind, effect, *more in (
            ("columns", "glow"), ("columns", "shadow"), ("bars", "glow"), ("areas", "glow", "on ticks"), ("areas", "shadow", "on ticks"),
            ("lines", "glow", "on ticks"), ("bare lines", "glow", "markers", "on ticks"),
        )
    ]
    # Labels in and on bars shorter than they are.
    + [case(kind, ("short", "labels", f"at {place}")) for kind in ("columns", "bars") for place in ("ctr", "inBase", "inEnd", "outEnd")]
    + [case(kind, ("short", "signed", "labels", f"at {place}")) for kind in ("columns", "bars") for place in ("ctr", "inBase", "inEnd", "outEnd")]
    + [case("stacked columns", ("short", "labels", f"at {place}")) for place in ("ctr", "inBase", "inEnd")]
    + [case("columns", ("short", "labels", "at ctr", "values turned", "values drawn"))]
    # An axis whose last label stands short of its end, or whose first does not stand at 0.
    + [case(kind, (*AXES_DRAWN, ends)) for ends in ("ends 0 33", "ends 3 33") for kind in ("columns", "bars")]
    # A plot whose box leaves its labels no room in the frame.
    + [
        {**case("bars", (*AXES_DRAWN, "inner box")), "box": list(box)}
        for box in ((0, 0.3, 0.6, 0.4), (0.5, 0.3, 0.5, 0.4), (0.3, 0, 0.5, 0.5), (0.3, 0.5, 0.5, 0.5))
    ]
    + [{**case(kind, (*AXES_DRAWN, target)), "box": [0, 0, 1, 1]} for target in ("inner box", "outer box") for kind in ("columns", "bars")]
    # A category axis inside the plot of an axis that runs the other way, its names beside it or along either side.
    + [case(kind, ("under", *AXES_DRAWN, "ticked", "values turned", *more)) for kind in ("columns", "bars", "lines") for more in ((), ("names low",), ("names high",))]
    + [case(kind, ("under", *AXES_DRAWN, "ticked", more)) for kind in ("columns", "bars") for more in ("names high", "names turned")]
    # Labels along the side their axis does not stand on, with a title.
    + [case(kind, (*AXES_DRAWN, "ticked", *more)) for kind in ("columns", "bars") for more in (("names high", "names titled"), ("values high", "values titled"))]
    # The low and the high side of an axis that stands at the far end, and of one that runs the other way.
    + [case(kind, (*AXES_DRAWN, "ticked", f"{name} far", f"{name} {side}")) for kind in ("columns", "bars") for name in ("names", "values") for side in ("low", "high")]
    + [case("columns", (*AXES_DRAWN, "ticked", turned, side)) for turned, side in (("names turned", "values low"), ("names turned", "values high"), ("values turned", "names low"), ("values turned", "names high"))]
    # A second value axis in a stated box.
    + [{**case("columns and lines", (*AXES_DRAWN, "second axes", "second drawn", target)), "box": list(box)} for target, box in (("outer box", (0.3, 0.3, 0.5, 0.5)), ("inner box", (0, 0, 1, 1)))]
    # Turned labels up a plot, and boxes at one edge of the frame round columns, under titles and beside a second value axis.
    + [case("lines", ("values drawn", "turned -45"))]
    + [{**case("columns", (*AXES_DRAWN, "inner box")), "box": list(box)} for box in ((0, 0.3, 0.6, 0.4), (0.5, 0.3, 0.5, 0.4), (0.3, 0, 0.5, 0.5), (0.3, 0.5, 0.5, 0.5))]
    + [{**case("columns", (*AXES_DRAWN, "inner box", titled)), "box": list(box)} for titled, box in (("names titled", (0.3, 0.5, 0.5, 0.5)), ("values titled", (0, 0.3, 0.6, 0.4)))]
    + [{**case("columns and lines", (*AXES_DRAWN, "second axes", "second drawn", "inner box")), "box": [0.5, 0.3, 0.5, 0.4]}]
)


# What an axis from 0 to 40 is where some of the values are under 0.
UNDER = '<c:max val="40"/><c:min val="-40"/>'
# What a series states that glows or throws a shadow.
EFFECTS = {
    "glow": '<a:glow rad="190500"><a:srgbClr val="FF0000"/></a:glow>',
    "shadow": '<a:outerShdw blurRad="0" dist="190500" dir="{way}" algn="ctr" rotWithShape="0"><a:srgbClr val="FF0000"/></a:outerShdw>',
}
# The title of an axis.
TITLE = (
    '<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800" b="0"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800" b="0"/>'
    '<a:t>Title</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>'
)
# The colours of the error bars where every series has its own.
EVERY = ("0070C0", "00B0F0", "002060", "33CCCC")
# The colours of the chart over the second pair of axes, by those of the same part over the first.
SECOND = {
    "4472C4": "FFC000", "70AD47": "7F6000", "ED7D31": "996633", DROP: "C09000", HIGH: "804000", UP: "FFF2CC", DOWN: "D9D2E9",
    "1F4E79": "806000", "843C0C": "351C75", "0070C0": "C00000", "00B0F0": "FF66CC", "002060": "990033",
}


def look(colour, width=1.5):
    return f"<c:spPr>{stroke(colour, width, None)}</c:spPr>"


def error_bars(colour, width, caps, way='<c:errDir val="y"/>'):
    bar = "" if width == "unstated" else look(colour, float(width))
    return f'<c:errBars>{way}<c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="{int(not caps)}"/><c:val val="5"/>{bar}</c:errBars>'


def with_axes(drawn):
    """A chart whose two axes are drawn, the lines and marks of each in a colour of its own, its gridlines in another."""
    colours = iter((("7F7F7F", "D0CECE"), ("808000", "E2F0D9")))

    def one(axis):
        line, grid = next(colours)
        held = axis[0].replace('<c:delete val="1"/>', '<c:delete val="0"/>').replace('<c:majorTickMark val="none"/>', '<c:majorTickMark val="cross"/>')
        held = re.sub('<c:axPos val="."/>', lambda side: f"{side[0]}<c:majorGridlines>{look(grid, 1)}</c:majorGridlines>", held)
        return held.replace('<c:tickLblPos val="nextTo"/>', f'<c:tickLblPos val="none"/>{look(line, 2)}')

    return re.sub("<c:(catAx|valAx)>.*?</c:\\1>", one, drawn)


def second_axes(axes, most):
    """The second pair of axes, deleted as the first."""
    held = re.sub('(axId|crossAx) val="(.)"', lambda axis: f'{axis[1]} val="{int(axis[2]) + 2}"', axes)
    held = held.replace('<c:axPos val="l"/>', '<c:axPos val="r"/>').replace('<c:crosses val="autoZero"/><c:crossBetween', '<c:crosses val="max"/><c:crossBetween')
    category, value = held.index("<c:catAx>"), held.index("<c:valAx>")
    return re.sub('<c:max val=".."/>', f'<c:max val="{most}"/>', held[value:] + held[category:value])


def altered(drawn, states):
    """A chart whose axes run the other way or lack their line or all of it but their gridlines, as `states` says."""
    for name, tag in (("names", "catAx"), ("values", "valAx")):
        changes = {
            "turned": lambda axis: axis.replace('val="minMax"', 'val="maxMin"'),
            "deleted": lambda axis: axis.replace('<c:delete val="0"/>', '<c:delete val="1"/>'),
            "unpainted": lambda axis: re.sub('(<c:tickLblPos val="none"/>)<c:spPr>.*?</c:spPr>', r"\1<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>", axis),
        }
        for how, change in changes.items():
            if f"{name} {how}" in states:
                drawn = re.sub(f"<c:{tag}>.*?</c:{tag}>", lambda axis: change(axis[0]), drawn)
    return drawn


def shown(drawn, states):
    """A chart with the axes `states` names drawn with their labels, where and as it says, the value axis crossing at a
    category."""
    for name, tag, after in (("names", "catAx", "<c:majorTickMark"), ("values", "valAx", "<c:numFmt")):
        changes = {
            f"{name} drawn": ("<c:delete val=\"1\"/>", "<c:delete val=\"0\"/>"),
            f"{name} low": ("<c:tickLblPos val=\"nextTo\"/>", "<c:tickLblPos val=\"low\"/>"),
            f"{name} high": ("<c:tickLblPos val=\"nextTo\"/>", "<c:tickLblPos val=\"high\"/>"),
            f"{name} far": ('<c:crosses val="autoZero"/>', '<c:crosses val="max"/>'),
            f"{name} turned": ('val="minMax"', 'val="maxMin"'),
            f"{name} titled": (after, TITLE + after),
            "ticked": ('<c:majorTickMark val="none"/>', '<c:majorTickMark val="out"/>'),
        }
        for state, change in changes.items():
            if state in states:
                drawn = re.sub(f"<c:{tag}>.*?</c:{tag}>", lambda axis: axis[0].replace(*change), drawn, count=1)
    turn = next((state.split()[1] for state in states if state.startswith("turned ")), None)
    crossing = next((state.split()[1] for state in states if state.startswith("crossing ")), None)
    at = drawn.index("<c:valAx>")
    plots, values = drawn[:at], drawn[at:]
    if turn:
        text = f'<c:txPr><a:bodyPr rot="{int(turn) * 60000}" vert="horz"/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"><a:latin typeface="Calibri"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
        values = values.replace('<c:tickLblPos val="nextTo"/>', f'<c:tickLblPos val="nextTo"/>{text}', 1)
    if crossing:
        values = values.replace('<c:crosses val="autoZero"/>', f'<c:crossesAt val="{crossing}"/>', 1)
    if "dated" in states:
        ends = '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>'
        plots = plots.replace(ends, '<c:auto val="0"/><c:lblOffset val="100"/><c:baseTimeUnit val="days"/>').replace("c:catAx>", "c:dateAx>")
    return plots + values


def spaced(drawn, states):
    """A chart with the marks, the gridlines and the labels of its category axis at every category `states` counts to."""
    skip = next((state.split()[1] for state in states if state.startswith("skip ")), None)
    last = '<c:noMultiLvlLbl val="0"/>'
    return drawn.replace(last, f'<c:tickLblSkip val="{skip}"/><c:tickMarkSkip val="{skip}"/>{last}') if skip else drawn


def twice(drawn, larger=False):
    """A chart and the same once more over a second pair of axes, twice as long, in colours of its own."""
    plot, axes = drawn[: drawn.index("<c:catAx>")], drawn[drawn.index("<c:catAx>") :]
    again = re.sub("|".join(SECOND), lambda colour: SECOND[colour[0]], plot)
    again = re.sub('<c:(idx|order) val="(.)"/>', lambda held: f'<c:{held[1]} val="{int(held[2]) + 3}"/>', again)
    again = again.replace('<c:axId val="1"/><c:axId val="2"/>', '<c:axId val="3"/><c:axId val="4"/>')
    if larger:
        again = re.sub("<c:v>([0-9]+)</c:v>", lambda value: f"<c:v>{int(value[1]) * 3}</c:v>", again)
    return plot + again + axes + second_axes(axes, 80)


def chart(stated):
    if stated["kind"].startswith("two "):
        both = twice(parts({**stated, "kind": stated["kind"].removeprefix("two ")}), "larger" in stated["states"])
        if "automatic" in stated["states"]:
            first = both.index("<c:valAx>")
            both = both[:first] + both[first:].replace('<c:max val="40"/><c:min val="0"/>', "", 1).replace('<c:delete val="1"/>', '<c:delete val="0"/>', 1)
        return shown(both, stated["states"])
    drawn = parts(stated)
    if "second axes" in stated["states"]:
        # The columns or the area of the chart, its first plot, stand over the second pair.
        first = re.sub('<c:axId val="(.)"/>', lambda axis: f'<c:axId val="{int(axis[1]) + 2}"/>', drawn[: drawn.index("<c:lineChart>")])
        rest, axes = drawn[drawn.index("<c:lineChart>") : drawn.index("<c:catAx>")], drawn[drawn.index("<c:catAx>") :]
        second = second_axes(axes, 80)
        if "second drawn" in stated["states"]:
            second = second.replace('<c:delete val="1"/><c:axPos val="r"/>', '<c:delete val="0"/><c:axPos val="r"/>')
        return shown(first + rest + axes + second, stated["states"])
    if "on ticks" in stated["states"]:
        drawn = drawn.replace('<c:crossBetween val="between"/>', '<c:crossBetween val="midCat"/>')
    return spaced(altered(with_axes(drawn), stated["states"]), stated["states"]) if "axes" in stated["states"] else shown(drawn, stated["states"])


def parts(stated):
    states, kind = stated["states"], stated["kind"]
    of_stock = kind == "stock"
    drawn, solids = "", {"areas": "area", "stacked areas": "area", "columns": "bar", "stacked columns": "bar", "bars": "bar"}
    for i, (colour, values) in enumerate(STOCK if of_stock else SERIES):
        if "under" in states:
            values = [value - 20 for value in values]
        if "short" in states:
            values = (SHORT_SIGNED if "signed" in states else SHORT_STACKED if kind.startswith("stacked") else SHORT)[i]
        lined = "lines" in states if of_stock else kind != "bare lines" and not (kind == "one bare line" and i == 1)
        line = look(colour, 6) if lined else "<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"
        marker = f'<c:marker><c:symbol val="circle"/><c:size val="14"/>{filled(colour)}</c:marker>' if "markers" in states else '<c:marker><c:symbol val="none"/></c:marker>'
        told = ("Val", "CatName") if "named labels" in states else ("Val",)
        shown = "".join(f'<c:show{part} val="{int(part in told)}"/>' for part in ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"))
        place = next((state.split()[1] for state in states if state.startswith("at ")), "ctr")
        labels = f'<c:dLbls><c:dLblPos val="{place}"/>{shown}</c:dLbls>' if "labels" in states else ""
        trend = trendline() if "trend" in states and i == 0 else ""
        for way in ("backward", "forward"):
            periods = next((state.split()[1] for state in states if state.startswith(f"{way} ")), None)
            trend = trend.replace('<c:dispRSqr', f'<c:{way} val="{periods}"/><c:dispRSqr') if periods else trend
        width = next((state.split()[1] for state in states if state.startswith("errors ")), "3")
        colour_of_bars = EVERY[i] if "every" in states else "00B0F0"
        errors = error_bars(colour_of_bars, width, "caps" in states) if "errors" in states and (i == 1 or "every" in states) else ""
        smooth = '<c:smooth val="0"/>'
        if kind in solids:
            outline = stroke("404040", 6, None) if "outlined" in states else ""
            line = f"<c:spPr>{solid(colour)}{outline}</c:spPr>"
            marker, smooth = "" if solids[kind] == "area" else '<c:invertIfNegative val="0"/>', ""
            labels = labels.replace('<c:dLblPos val="ctr"/>', "") if solids[kind] == "area" else labels
            errors = errors.replace('<c:errDir val="y"/>', "") if solids[kind] != "area" else errors
        for effect, stated_effect in EFFECTS.items():
            if effect in states and i == 0:
                held = f"<a:effectLst>{stated_effect.format(way=(5400000, 16200000)[kind == "bars"])}</a:effectLst></c:spPr>"
                line, marker = (line, marker.replace("</c:spPr>", held)) if kind == "bare lines" else (line.replace("</c:spPr>", held), marker)
        names = "" if "unnamed" in states else f'<c:cat>{words("Sheet1!$A$2:$A$5", NAMES)}</c:cat>'
        drawn += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{words(f"Sheet1!${chr(66 + i)}$1", (("Open", "High", "Low", "Close")[i],))}</c:tx>{line}{marker}{labels}{trend}{errors}'
            f'{names}<c:val>{numbers(f"Sheet1!${chr(66 + i)}$2:${chr(66 + i)}$5", values)}</c:val>{smooth}</c:ser>'
        )
    gap = next((state.split()[1] for state in states if state.startswith("gap ")), "150")
    bars = "".join(f"<c:{way}Bars>{'' if 'unstated' in states else f'<c:spPr>{solid(fill)}{stroke(line, 1, None)}</c:spPr>'}</c:{way}Bars>" for way, fill, line in (("up", UP, "1F4E79"), ("down", DOWN, "843C0C")))
    drops, high = (
        f"<c:{tag}>{'' if 'unstated' in states else look(colour, 3)}</c:{tag}>" if state in states else ""
        for state, tag, colour in (("drops", "dropLines", DROP), ("high-low", "hiLowLines", HIGH))
    )
    between = f'<c:upDownBars><c:gapWidth val="{gap}"/>{bars}</c:upDownBars>' if "bars" in states else ""
    ids = '<c:axId val="1"/><c:axId val="2"/>'
    ends = next((state.split()[1:] for state in states if state.startswith("ends ")), None)
    if "under" in states or "signed" in states:
        axes = AXES.replace('<c:max val="40"/><c:min val="0"/>', UNDER)
    elif ends:
        axes = AXES.replace('<c:max val="40"/><c:min val="0"/>', f'<c:max val="{ends[1]}"/><c:min val="{ends[0]}"/>')
    else:
        axes = AXES
    if "past" in states:
        axes = axes.replace('<c:max val="40"/><c:min val="0"/>', '<c:max val="60"/><c:min val="25"/>' if kind.startswith("stacked") else '<c:max val="28"/><c:min val="12"/>')
    if of_stock:
        return f"<c:stockChart>{drawn}{drops}{high}{between}{ids}</c:stockChart>{axes}"
    if kind.startswith("stacked") and "short" not in states:
        axes = axes.replace('<c:max val="40"/>', '<c:max val="100"/>')
    if solids.get(kind) == "area":
        grouping = "stacked" if kind == "stacked areas" else "standard"
        return f'<c:areaChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{drawn}{drops}{ids}</c:areaChart>{axes}'
    if kind in solids:
        if kind == "bars":
            axes = axes.replace('<c:axPos val="b"/>', '<c:axPos val="x"/>').replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:axPos val="x"/>', '<c:axPos val="l"/>')
        way = "bar" if kind == "bars" else "col"
        grouping, overlap = ("stacked", 100) if kind == "stacked columns" else ("clustered", 50)
        return f'<c:barChart><c:barDir val="{way}"/><c:grouping val="{grouping}"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="50"/><c:overlap val="{overlap}"/>{ids}</c:barChart>{axes}'
    columns = ""
    if kind == "columns and lines":
        index = next((state.split()[1] for state in states if state.startswith("index ")), "9")
        first = f'<c:ser><c:idx val="{index}"/><c:order val="9"/>{filled("D9D9D9")}<c:invertIfNegative val="0"/><c:cat>{words("Sheet1!$A$2:$A$5", NAMES)}</c:cat><c:val>{numbers("Sheet1!$H$2:$H$5", (8, 38, 20, 12))}</c:val></c:ser>'
        columns = f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{first}<c:gapWidth val="20"/>{ids}</c:barChart>'
    if kind == "areas and lines":
        bars = error_bars("C00000", 3, False)
        first = f'<c:ser><c:idx val="9"/><c:order val="9"/>{filled("D9D9D9")}{bars}<c:cat>{words("Sheet1!$A$2:$A$5", NAMES)}</c:cat><c:val>{numbers("Sheet1!$H$2:$H$5", (8, 38, 20, 12))}</c:val></c:ser>'
        columns = f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{first}{drops.replace("7030A0", "C09000")}{ids}</c:areaChart>'
    elif kind == "columns and lines" and "every" in states:
        columns = columns.replace("<c:cat>", error_bars("C00000", 3, False, "") + "<c:cat>", 1)
    grouping = "stacked" if kind == "stacked lines" else "standard"
    return f'{columns}<c:lineChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{drawn}{drops}{high}{between}<c:marker val="1"/>{ids}</c:lineChart>{axes}'
