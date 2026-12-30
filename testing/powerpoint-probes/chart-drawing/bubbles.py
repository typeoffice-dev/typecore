"""The bubble charts of the deck: how large the largest bubble is by the plot, the frame and what the chart states."""

from chart_parts import crossed_axes, numbers, solid, stroke, trendline, words
from layers import with_axes

WIDE = (36, 36, 648, 333)
FRAMES = (WIDE, (36, 36, 324, 333), (36, 36, 480, 200), (0, 0, 720, 405), (36, 36, 200, 160), (36, 36, 160, 333), (36, 36, 300, 300), (36, 36, 648, 160), (36, 36, 110, 360))
COLOURS = ("4472C4", "ED7D31")


def case(frame=WIDE, sizes=((1, 2, 3, 4),), scale=100, states=(), size=18):
    stated = {"kind": "bubble", "size": size, "frame": list(frame), "sizes": [list(row) for row in sizes], "bubble_scale": scale, "states": list(states)}
    return stated if "shown" in states else {**stated, "drawn": True}


CASES = (
    [case(frame) for frame in FRAMES]
    + [case(frame, states=("shown",)) for frame in FRAMES[:4]]
    + [case(states=states) for states in (("title",), ("legend r",), ("legend b",), ("inner box",), ("inner box", "shown"))]
    + [case(scale=scale) for scale in (0, 5, 10, 25, 50, 75, 125, 150, 200, 250, 300)]
    + [case(FRAMES[1], scale=scale) for scale in (25, 50, 200)]
    + [case(scale=None)]
    + [case(scale=scale, states=("width",)) for scale in (100, 50, 200)]
    + [case(sizes=sizes) for sizes in (((3,),), ((2, 2, 2, 2),), ((1, 100, 25, 4),), ((0, 1, 2, 4),), ((-4, 1, 2, 3),), ((1, 2, 3, 4), (8, 2, 6, 5)), ((0.001, 0.002, 0.003, 0.004),))]
    + [case(sizes=((1, 2, 3, 4),), states=("no size",)), case(sizes=((-4, 1, 2, 3),), states=("no negatives",))]
    # Titles of the axes, axes shown over bubbles of other sizes, and what stands over what.
    + [case(frame, states=states) for frame in FRAMES[:2] for states in (("axis titles",), ("axis titles", "shown"))]
    + [case(frame, scale=scale, states=("shown",)) for frame in FRAMES[:2] for scale in (50, 200)]
    + [case(sizes=((1, 2, 3, 4), (8, 2, 6, 5)), scale=scale, states=("labels", "trend", "errors")) for scale in (100, 300)]
    + [case(sizes=((-4, 1, 2, 3),), states=(state,)) for state in ("border", "no border")]
    # Labels beside, over and under bubbles, borders of other widths, and error bars across.
    + [case(scale=40, states=("labels", f"at {place}")) for place in ("t", "b", "l", "r")]
    + [case(scale=40, states=("labels", f"at {place}"), size=size) for place in ("t", "r") for size in (10, 28)]
    + [case(scale=40, states=("labels", "at r", "border"))]
    + [case(states=(f"border {width}",)) for width in (0.25, 3, 6, 12)]
    + [case(states=("errors across",)), case(states=("errors across", "errors", "caps"))]
    + [case(states=("errors across", "errors", "trend", "labels", "axes"))]
)


def chart(stated):
    states, drawn = stated["states"], ""
    for i, sizes in enumerate(stated["sizes"]):
        across = [1 + 0.9 * at + 0.3 * i for at in range(len(sizes))]
        up = [(18, 24, 14, 22)[at] - 4 * i for at in range(len(sizes))]
        shown = "".join(f'<c:show{part} val="{int(part == "Val")}"/>' for part in ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"))
        place = next((state.split()[1] for state in states if state.startswith("at ")), "ctr")
        labels = f'<c:dLbls><c:dLblPos val="{place}"/>{shown}</c:dLbls>' if "labels" in states else ""
        trend = trendline() if "trend" in states and i == 0 else ""
        errors = ""
        for state, way, amount in (("errors across", "x", 0.4), ("errors", "y", 5)):
            bar = f'<c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="{int("caps" not in states)}"/><c:val val="{amount}"/><c:spPr>{stroke("00B0F0", 3, None)}</c:spPr>'
            errors += f'<c:errBars><c:errDir val="{way}"/>{bar}</c:errBars>' if state in states and i == 0 else ""
        width = next((float(state.split()[1]) for state in states if state.startswith("border ")), 1.5 if "border" in states else None)
        border = stroke("000000", width, None) if width else "<a:ln><a:noFill/></a:ln>" if "no border" in states else ""
        look = f"<c:spPr>{solid(COLOURS[i])}{border}</c:spPr>"
        size = "" if "no size" in states else f'<c:bubbleSize>{numbers("Sheet1!$C$2:$C$5", sizes)}</c:bubbleSize>'
        drawn += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{words("Sheet1!$B$1", (("Sales", "Costs")[i],))}</c:tx>{look}<c:invertIfNegative val="0"/>{labels}{trend}{errors}'
            f'<c:xVal>{numbers("Sheet1!$A$2:$A$5", across)}</c:xVal><c:yVal>{numbers("Sheet1!$B$2:$B$5", up)}</c:yVal>{size}<c:bubble3D val="0"/></c:ser>'
        )
    scale = "" if stated["bubble_scale"] is None else f'<c:bubbleScale val="{stated["bubble_scale"]}"/>'
    negative = f'<c:showNegBubbles val="{int("no negatives" not in states)}"/>'
    means = '<c:sizeRepresents val="w"/>' if "width" in states else ""
    axes = with_axes(crossed_axes()) if "axes" in states else crossed_axes()
    if "shown" in states:
        axes = axes.replace('<c:delete val="1"/>', '<c:delete val="0"/>')
    if "axis titles" in states:
        title = '<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Axis</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>'
        axes = axes.replace("<c:numFmt", f"{title}<c:numFmt")
    return f'<c:bubbleChart><c:varyColors val="0"/>{drawn}{scale}{negative}{means}<c:axId val="1"/><c:axId val="2"/></c:bubbleChart>{axes}'
