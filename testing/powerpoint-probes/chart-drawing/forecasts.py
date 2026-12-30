"""Lines over dates whose trendline runs past them, or whose error bars run along the dates."""

import re

from chart_parts import AXES, SMOOTH, numbers, stroke, trendline, words
from layers import WIDE, look

DAYS = {"days": (45292, 45293, 45294, 45296), "months": (45292, 45323, 45352, 45413)}
VALUES = (18, 24, 21, 30)


def case(unit, *states):
    return {"kind": f"forecast {unit}", "size": 18, "frame": list(WIDE), "states": list(states), "drawn": True}


CASES = (
    [case(unit, "trend", way) for unit in DAYS for way in ("forward 0.4", "forward 0.6", "forward 2", "backward 1", "backward 0.6")]
    + [case(unit, "errors along", amount) for unit in DAYS for amount in ("fixedVal 1", "percentage 0.01", "stdDev 1")]
    + [case("days", "trend", "forward 2", "on ticks"), case("days", "trend", "forward 2", "columns"), case("months", "trend", "forward 40", "automatic")]
)


def chart(stated):
    unit, states = stated["kind"].split()[1], stated["states"]
    trend = trendline() if "trend" in states else ""
    for way in ("backward", "forward"):
        periods = next((state.split()[1] for state in states if state.startswith(f"{way} ")), None)
        trend = trend.replace("<c:dispRSqr", f'<c:{way} val="{periods}"/><c:dispRSqr') if periods else trend
    errors = ""
    if "errors along" in states:
        kind, value = states[1].split()
        errors = f'<c:errBars><c:errDir val="x"/><c:errBarType val="both"/><c:errValType val="{kind}"/><c:noEndCap val="1"/><c:val val="{value}"/>{look("00B0F0")}</c:errBars>'
    columns = "columns" in states
    marker = '<c:invertIfNegative val="0"/>' if columns else '<c:marker><c:symbol val="none"/></c:marker>'
    line = "" if columns else look("4472C4", 2.25)
    across = numbers("Sheet1!$A$2:$A$5", DAYS[unit]).replace("General", "d\\ mmm")
    series = f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$B$1", ("S1",))}</c:tx>{line}{marker}{trend}{errors}<c:cat>{across}</c:cat><c:val>{numbers("Sheet1!$B$2:$B$5", VALUES)}</c:val>{"" if columns else SMOOTH}</c:ser>'
    axes = re.sub("<c:(catAx|valAx)>.*?</c:\\1>", lambda axis: axis[0].replace('<c:delete val="1"/>', '<c:delete val="0"/>'), AXES)
    base = "" if "automatic" in states else f'<c:baseTimeUnit val="{unit}"/>'
    axes = axes.replace("<c:catAx>", "<c:dateAx>").replace("</c:catAx>", "</c:dateAx>").replace('<c:lblAlgn val="ctr"/>', "").replace('<c:noMultiLvlLbl val="0"/>', base)
    axes = axes.replace('<c:axPos val="b"/>', '<c:axPos val="b"/><c:numFmt formatCode="d\\ mmm" sourceLinked="1"/>', 1)
    if "on ticks" in states:
        axes = axes.replace('val="between"', 'val="midCat"')
    ids = '<c:axId val="1"/><c:axId val="2"/>'
    if columns:
        return f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}<c:gapWidth val="50"/>{ids}</c:barChart>{axes}'
    return f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{series}<c:marker val="1"/>{ids}</c:lineChart>{axes}'
