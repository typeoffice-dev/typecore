"""The automatic scales of the deck: into how many intervals an axis across and one up are divided at most, by their
length and the size of their labels, and how far the axes of bubbles reach past them. Every chart but those of bubbles
asks one count of an axis: its greatest number is such that the unit 1 divides the axis into just so many, the unit 2
into about half of them and 0.5 into about twice as many."""

import re

from chart_parts import AXES, SMOOTH, crossed_axes, filled, numbers, words

NAMES = ("Q1", "Q2", "Q3", "Q4")
# What the frame is wider and higher than the plot of a scatter chart by, pt, by the size of the labels.
ROOM = {10: (39.5, 36.2), 18: (57.0, 55.9), 28: (79.0, 80.5)}
WHOLE = (720, 405)
SHARES = (0.1, 0.4, 0.7, 1)


def case(kind, size, asked, frame, times=1):
    return {"kind": f"scale {kind}", "size": size, "frame": [0, 0, *(round(v, 1) for v in frame)], "asked": asked, "times": times}


def asked(kind, size, count, step, times=1):
    """A chart about as long as an axis is that takes `count` intervals first, `step` steps longer."""
    across, up = ROOM[size]
    wide = across + size * (4 * (count - 0.85) + 0.5 * step)
    high = up + size * (count / 0.826 + 0.33 * step)
    frame = (wide, high) if kind == "scatter" else (400, high) if kind == "column" else (wide, 250)
    return case(kind, size, count, frame, times) if frame[0] <= WHOLE[0] and frame[1] <= WHOLE[1] else None


def beside(states, size=18, count=4, face=None, kind="scatter", sizes=None, steps=range(-3, 10)):
    """The same chart with what else takes room of its frame, from three steps shorter to nine steps longer."""
    held = []
    for step in steps:
        stated = asked(kind, size, count, step)
        if sizes:
            (across, up), (wide, high) = sizes, (ROOM[sizes[1]][0] - ROOM[size][0], ROOM[sizes[0]][1] - ROOM[size][1])
            room = (ROOM[size][0] + wide + across * (4 * (count - 0.85) + 0.5 * step), ROOM[size][1] + high + up * (count / 0.826 + 0.33 * step))
            stated = {**case(kind, size, count, room), "sizes": list(sizes)}
        held.append({**stated, "states": list(states), **({"face": face} if face else {})})
    return held


def boxed(target, frame):
    """A chart whose plot area states its box, by every count."""
    return [{**case("scatter", 18, count, frame), "states": [target], "box": [0.2, 0.1, 0.6, 0.6]} for count in range(2, 11)]


def placed(target, size, frame, sides):
    """A chart whose plot area states a box so wide and so high a share of its frame, by every count."""
    return [{**case("scatter", size, count, frame), "states": [target], "box": [0.2, 0.1, *sides]} for count in range(2, 11)]


LONG = ("First quarter", "Second quarter", "Third quarter", "Fourth quarter")


def own_text(axis, size, face, turn=None):
    """An axis whose labels state their size and face, and their turn."""
    body = f'<a:bodyPr rot="{turn * 60000}" vert="horz"/>' if turn else "<a:bodyPr/>"
    letters = f'<a:defRPr sz="{size * 100}"><a:latin typeface="{face}"/><a:ea typeface="{face}"/></a:defRPr>'
    return re.sub('(<c:tickLblPos val="nextTo"/>)', f'\\1<c:txPr>{body}<a:lstStyle/><a:p><a:pPr>{letters}</a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>', axis)


def told(stated, axes):
    """The axes, the first of them the one across, with what the chart states beside its size."""
    states = stated.get("states", ())
    across, up = axes[: axes.rindex("<c:valAx>")], axes[axes.rindex("<c:valAx>") :]
    if "titles" in states:
        run = '<a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Amount</a:t></a:r></a:p>'
        title = f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/>{run}</c:rich></c:tx><c:overlay val="0"/></c:title>'
        across, up = (re.sub('(<c:axPos val="."/>)', lambda side: side[0] + title, axis) for axis in (across, up))
    none = ('<c:tickLblPos val="nextTo"/>', '<c:tickLblPos val="none"/>')
    across = across.replace(*none) if "across unlabelled" in states else across
    up = up.replace(*none) if "up unlabelled" in states else up
    sizes, face = stated.get("sizes", (stated["size"],) * 2), stated.get("face", "Calibri")
    turns = stated.get("turns", (None, None))
    if "sizes" in stated or "face" in stated or "turns" in stated:
        across, up = own_text(across, sizes[0], face, turns[0]), own_text(up, sizes[1], face, turns[1])
    if "units" in states:
        unit = '<c:dispUnits><c:builtInUnit val="thousands"/><c:dispUnitsLbl><c:layout/></c:dispUnitsLbl></c:dispUnits>'
        across, up = (axis.replace("</c:valAx>", unit + "</c:valAx>") for axis in (across, up))
    return across + up


def bubbles(stated):
    """Bubbles over automatic scales: where each stands across and up and how large it is are stated."""
    axes = crossed_axes()
    for most in (5, 40):
        axes = axes.replace(f'<c:max val="{most}"/><c:min val="0"/>', "")
    axes = told(stated, axes.replace('<c:delete val="1"/>', '<c:delete val="0"/>'))
    bar = '<c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="1"/><c:val val="1"/>'
    errors = "".join(f'<c:errBars><c:errDir val="{way}"/>{bar}</c:errBars>' for way in "xy") if "errors" in stated["states"] else ""
    x, y, size = (numbers(f"Sheet1!${column}$2:${column}$5", stated[key]) for column, key in zip("ABC", ("x", "y", "bubbles")))
    drawn = (
        f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$B$1", ("S1",))}</c:tx>{filled("4472C4")}<c:invertIfNegative val="0"/>{errors}'
        f'<c:xVal>{x}</c:xVal><c:yVal>{y}</c:yVal><c:bubbleSize>{size}</c:bubbleSize><c:bubble3D val="0"/></c:ser>'
    )
    return f'<c:bubbleChart><c:varyColors val="0"/>{drawn}<c:bubbleScale val="{stated["bubble_scale"]}"/><c:showNegBubbles val="0"/><c:axId val="1"/><c:axId val="2"/></c:bubbleChart>{axes}'


def bubble(end, frame=(648, 333), sizes=(1, 2, 3, 4), scale=100, states=(), start=1):
    """Bubbles from `start` to `end` along both axes, whose labels are so small that ten intervals find room on them."""
    places = [start, 2, 3, end] if start < 2 else [start, start + 1, start + 2, end]
    return {"kind": "scale bubble", "size": 18, "frame": [0, 0, *frame], "x": places, "y": places, "sizes": list(sizes[:2]), "bubbles": list(sizes), "bubble_scale": scale, "states": list(states)}


def chart(stated):
    kind = stated["kind"].split()[1]
    solid = "solid" in stated.get("states", ())
    if kind == "bubble":
        return bubbles(stated)
    greatest = stated["times"] * (stated["asked"] - 0.5) / 1.05
    values = [round(greatest * share, 6) for share in SHARES]
    axes = crossed_axes() if kind == "scatter" else AXES
    for most in (5, 40):
        axes = axes.replace(f'<c:max val="{most}"/><c:min val="0"/>', "")
    axes = told(stated, axes.replace('<c:delete val="1"/>', '<c:delete val="0"/>'))
    names = LONG if "two lines" in stated.get("states", ()) else NAMES
    head = f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$B$1", ("S1",))}</c:tx>'
    ids = '<c:axId val="1"/><c:axId val="2"/>'
    if kind == "scatter":
        up = [round(stated.get("times up", 1) * (stated["asked"] - 0.5) / 1.05 * share, 6) for share in SHARES]
        drawn = f'{head}<c:xVal>{numbers("Sheet1!$A$2:$A$5", values)}</c:xVal><c:yVal>{numbers("Sheet1!$B$2:$B$5", up)}</c:yVal>{SMOOTH}</c:ser>'
        return f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{drawn}{ids}</c:scatterChart>{axes}'
    way = "col" if kind == "column" else "bar"
    if kind == "bar":
        axes = axes.replace('<c:axPos val="b"/>', '<c:axPos val="x"/>').replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:axPos val="x"/>', '<c:axPos val="l"/>')
    places = f'<c:cat>{words("Sheet1!$A$2:$A$5", names)}</c:cat><c:val>{numbers("Sheet1!$B$2:$B$5", values)}</c:val>'
    drawn = f'{head}{filled("4472C4")}<c:invertIfNegative val="0"/>{places}</c:ser>'
    table = ""
    if "table" in stated.get("states", ()):
        drawn += "".join(drawn.replace('<c:idx val="0"/><c:order val="0"/>', f'<c:idx val="{i}"/><c:order val="{i}"/>') for i in (1, 2))
        table = '<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="1"/></c:dTable>'
    if solid:
        return f'<c:bar3DChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="50"/><c:shape val="box"/>{ids}<c:axId val="0"/></c:bar3DChart>{axes}'
    first = f'<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="50"/>{ids}</c:barChart>'
    if "second" in stated:
        size, seconds = stated["second"], [value * 10 for value in values]
        head = head.replace('val="0"', 'val="1"')
        line = f'{head}<c:marker><c:symbol val="none"/></c:marker><c:cat>{words("Sheet1!$A$2:$A$5", names)}</c:cat><c:val>{numbers("Sheet1!$C$2:$C$5", seconds)}</c:val><c:smooth val="0"/></c:ser>'
        first += f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{line}<c:marker val="1"/><c:axId val="3"/><c:axId val="4"/></c:lineChart>'
        across, up = axes[: axes.rindex("<c:valAx>")], axes[axes.rindex("<c:valAx>") :]
        other = lambda axis: re.sub('<c:(axId|crossAx) val="([12])"/>', lambda held: f'<c:{held[1]} val="{int(held[2]) + 2}"/>', axis)
        up = other(up).replace('<c:axPos val="l"/>', '<c:axPos val="r"/>').replace('<c:crosses val="autoZero"/>', '<c:crosses val="max"/>')
        across = other(across).replace('<c:delete val="0"/>', '<c:delete val="1"/>')
        axes += own_text(up, size, "Calibri") + across
    return f'{first}{axes}{table}'


STEPS = range(-3, 4)
TURNS = (-90, -60, -45, -30, -15, 15, 45, 90)
# The boxes the plot of a scatter chart states inside its labels, by the size of these and the frame.
INNER = (
    (18, (648, 333), ((0.2, 0.1, 0.5, 0.2), (0.2, 0.1, 0.5, 0.4), (0.2, 0.1, 0.5, 0.6), (0.2, 0.1, 0.48, 0.8), (0.2, 0.1, 0.52, 0.8), (0.2, 0.1, 0.6, 0.8), (0.2, 0.1, 0.6, 0.2), (0.2, 0.1, 0.3, 0.8))),
    (18, (480, 250), ((0.2, 0.1, 0.5, 0.2), (0.2, 0.1, 0.5, 0.6), (0.2, 0.1, 0.5, 0.8), (0.2, 0.1, 0.7, 0.4), (0.2, 0.1, 0.3, 0.4), (0.2, 0.3, 0.5, 0.4), (0.4, 0.1, 0.5, 0.4))),
    (18, (324, 200), ((0.2, 0.1, 0.6, 0.4), (0.2, 0.1, 0.6, 0.6), (0.2, 0.1, 0.6, 0.8))),
    (28, (648, 333), ((0.2, 0.1, 0.6, 0.2), (0.2, 0.1, 0.6, 0.4), (0.2, 0.1, 0.6, 0.6), (0.2, 0.1, 0.6, 0.8))),
)


def every(first, last, step):
    return range(first, last + 1, step)


# Scatter charts, columns and bars whose frames grow about the length that takes each count.
CASES = [
    held
    for held in (
        [asked("scatter", size, count, step) for size in (10, 18, 28) for count in range(2, 11) for step in STEPS]
        + [asked("scatter", 18, count, step, 1000) for count in (3, 5, 8) for step in STEPS]
        + [asked(kind, size, count, step) for kind in ("column", "bar") for size in (10, 18, 28) for count in (2, 4, 7, 10) for step in STEPS]
    )
    if held
]
# What else takes room of the frame, or states the text of the labels.
CASES += (
    [held for states in (("title",), ("legend r",), ("legend b",), ("titles",), ("up unlabelled",), ("across unlabelled",)) for held in beside(states)]
    + [held for face in ("Arial", "Malgun Gothic") for held in beside((), face=face)]
    + [held for sizes in ((10, 28), (28, 10)) for held in beside((), sizes=sizes, steps=range(-6, 7))]
    + beside(("two lines",), kind="column")
    + [{**held, "turns": [-45, None]} for held in beside((), kind="column")]
    + beside(("title", "legend r"), size=10)
    + [{**held, "times up": 1000, "times": 1000} for held in beside(("units",))]
    + [{**case("column", 18, 4, (400, high)), "states": ["table"]} for high in every(200, 400, 8)]
    + [{**case("column", 10, 4, (400, high)), "states": ["table"]} for high in every(120, 300, 8)]
    + [{**case("column", size, 4, (400, high)), "second": second} for size, second in ((18, 10), (10, 18)) for high in every(84, 168, 6)]
)
# Plots that state their box.
CASES += (
    [held for target in ("inner box", "outer box") for frame in ((648, 333), (480, 250)) for held in boxed(target, frame)]
    + [held for sides in ((0.3, 0.2), (0.45, 0.3), (0.75, 0.4), (0.6, 0.5), (0.5, 0.8)) for held in placed("inner box", 18, (648, 333), sides)]
    + [held for sides in ((0.3, 0.2), (0.45, 0.35)) for held in placed("inner box", 10, (648, 333), sides)]
    + placed("inner box", 18, (480, 250), (0.5, 0.4))
    + [held for sides in ((0.45, 0.4), (0.75, 0.8)) for held in placed("outer box", 18, (648, 333), sides)]
    + [{**case("scatter", size, count, frame), "states": ["inner box"], "box": list(box)} for size, frame, boxes in INNER for box in boxes for count in range(2, 11)]
    + [{**case("bar", 18, count, (648, 333)), "states": [target], "box": [0.2, 0.2, wide, 0.5]} for target in ("inner box", "outer box") for wide, counts in ((0.3, (2, 3)), (0.45, (4, 5)), (0.6, (5, 6)), (0.75, (7, 8))) for count in counts]
    + [{**case(kind, 18, count, (648, 333)), "states": ["inner box"], "box": list(box)} for kind in ("scatter", "bar") for box in ((0, 0.3, 0.6, 0.4), (0.4, 0.3, 0.6, 0.4), (0.2, 0, 0.6, 0.4)) for count in (5, 6, 7)]
    + [{**case(kind, 18, count, (648, 333)), "states": ["inner box"], "box": [0, 0, 1, 1]} for kind in ("scatter", "bar") for count in (8, 9, 10)]
)
# Labels that are turned.
CASES += (
    [{**case("scatter", 18, 4, (400, 22 + high)), "turns": [None, turn]} for turn in TURNS for high in every(100, 380, 14)]
    + [{**case("scatter", 18, 4, (400, 22 + high)), "turns": [None, turn], "times up": 1000} for turn in (-90, -45) for high in every(100, 380, 14)]
    + [{**case("scatter", 18, 4, (22 + wide, 300)), "turns": [turn, None]} for turn in (-90, -45, -30, 30, 45, 90) for wide in every(60, 424, 14)]
    + [{**case("scatter", 18, 4, (22 + wide, 300), 1000), "turns": [turn, None]} for turn in (-90, -45) for wide in every(60, 424, 14)]
)
# Solid columns and bars.
CASES += (
    [{**case("column", 18, 4, (400, high)), "states": ["solid"]} for high in every(100, 400, 10)]
    + [{**case("column", 18, 7, (400, high)), "states": ["solid"]} for high in every(200, 400, 10)]
    + [{**case("column", 18, 4, (700, high)), "states": ["solid"]} for high in every(100, 250, 10)]
    + [{**case("column", 18, 4, (400, high)), "states": ["solid", "perspective"]} for high in every(100, 400, 10)]
    + [{**case("column", 10, 7, (400, high)), "states": ["solid"]} for high in every(100, 250, 6)]
    + [{**case("bar", 18, 4, (wide, 250)), "states": ["solid"]} for wide in every(200, 600, 12)]
)
# Bubbles whose axes choose their ends.
CASES += (
    [bubble(round(3 + 0.1 * step, 1), scale=scale) for scale in (100, 50, 200) for step in range(23)]
    + [bubble(round(3 + 0.1 * step, 1), frame=(324, 333)) for step in range(23)]
    + [bubble(round(3 + 0.1 * step, 1), sizes=(4, 3, 2, 1)) for step in range(23)]
    + [bubble(4, start=round(-0.4 + 0.1 * step, 1), sizes=sizes) for sizes in ((4, 3, 2, 1), (1, 2, 3, 4)) for step in range(17)]
    + [bubble(round(3 + 0.2 * step, 1), states=("errors",)) for step in range(11)]
    + [bubble(start + 4, start=start) for start in (10, 20, 30, 50, 100)]
)
