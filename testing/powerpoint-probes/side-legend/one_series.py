"""The charts of one series, whose points may take a colour each: what the series, its marker and one of its
points state, by the kind of the chart."""

from chart_parts import (
    AXES,
    AXIS_IDS,
    COLOURS,
    DEPTH,
    INVERT,
    PARTS,
    SMOOTH,
    VALUES,
    crossed_axes,
    filled,
    numbers,
    solid,
    stroke,
    trendline,
    words,
)

# What the only series of a chart states, by the kind of the chart: the fill and the line of its shape, its
# marker and the marker of one point.
LINED = ((), ("fill",), ("line",), ("fill", "line"), ("no line",), ("marker",), ("marker fill",), ("no marker",))
ONE = {
    "line": LINED + (("no fill",), ("width",), ("marker line",), ("line", "marker fill"), ("point",), ("fill", "point")),
    "scatter": LINED + (("line", "marker fill"),),
    "radar": LINED,
    "filled radar": ((), ("fill",), ("line",), ("fill", "line")),
    "area": ((), ("fill",), ("line",)),
    "column": ((), ("fill",), ("no fill",), ("line",), ("fill", "line"), ("point",), ("fill", "point")),
    "bubble": ((), ("fill",), ("line",)),
    "solid column": ((), ("fill",)),
}
MORE = {
    "line": (("alone",), ("alone", "fill"), ("alone", "marker fill"), ("alone", "point"), ("trend",), ("left out",), ("gap",)),
    "scatter": (("alone", "fill"), ("trend",)),
    "radar": (("alone", "fill"),),
    "filled radar": (("alone",), ("alone", "line")),
    "area": (("alone",),),
    "column": (("trend",), ("gap",), ("more names",), ("fewer names",)),
    "bar": ((),),
    "stacked column": ((),),
    "stacked bar": ((),),
    "pie": ((), ("fill",), ("line",), ("point",), ("alone",), ("alone", "fill"), ("gap",), ("left out",)),
    "doughnut": ((), ("fill",), ("alone",), ("alone", "fill")),
    "pie of a pie": ((), ("fill",)),
    "solid line": ((), ("fill",)),
    "solid area": ((),),
    "solid pie": ((),),
    "pair of rings": ((), ("fill",), ("alone",)),
}
OWN = {
    "line": (("alone", "bare point"), ("alone", "fill point"), ("alone", "dashed", "wide point"), ("alone", "dashed", "hidden point"))
    + (("alone", "marker point"), ("trend", "point"), ("errors",), ("dash",), ("dash", "wide point")),
    "scatter": (("alone", "point"), ("alone", "dashed", "wide point"), ("alone", "marker point")),
    "radar": (("alone", "point"), ("alone", "dashed", "wide point"), ("alone", "marker point")),
    "filled radar": (("alone", "point"),),
    "area": (("alone", "point"),),
    "column": (("alone", "point"), ("alone", "bare point"), ("alone", "fill", "same point"), ("alone", "hidden point"), ("trend", "point"), ("errors",)),
    "bubble": (("alone", "point"),),
    "pie": (("alone", "point"),),
    "doughnut": (("alone", "point"), ("alone", "bare point")),
    "pair of rings": (("alone", "point"),),
    "pair of columns": ((), ("alone", "point")),
    "pair of lines": ((), ("alone", "point")),
}
LITTLE = {
    "scatter": (("decimals across",), ("words across",), ("gap across",), ("alone", "no line", "point")),
    "bubble": (("decimals across",),),
    "column": (("decimals across",), ("alone", "empty point"), ("alone", "far point")),
    "line": (("alone", "no line", "point"), ("alone", "line", "coloured point"), ("alone", "marker fill", "sized point")),
    "doughnut": (("alone", "exploded point"),),
}
PARTLY = {
    "column": (("levels across",), ("decimals across", "axis format"), ("alone", "line", "fill point"), ("alone", "fill", "wide point")),
    "line": (("alone", "line", "fill point"), ("alone", "marker line", "marker point")),
    "pie": (("levels across",),),
    "scatter": (("dates across",),),
}
WHOLE = {
    "column": (("fill", "wide point"), ("fill", "unfilled point"), ("alone", "fill", "empty point"), ("alone", "fill", "bare point"))
    + (("alone", "fill", "unfilled point"),),
    "scatter": (("dates across", "first dates"), ("dates across", "second dates")),
    "line": (("more names",), ("line", "fill point"), ("alone", "no line", "fill point"))
    + (("alone", "line", "empty point"), ("alone", "line", "bare point"), ("alone", "marker line", "empty marker point")),
    "radar": (("alone", "line", "fill point"),),
    "bubble": (("alone", "line", "fill point"),),
    "solid column": (("alone", "fill", "wide point"),),
    "pie": (("alone", "fill", "wide point"), ("line", "fill point"), ("fill", "wide point")),
    "pair of rings": (("fill", "wide point"), ("alone", "fill", "wide point")),
    "pair of columns": (("alone", "more names", "longer second"),),
    "bar": (("three levels across",), ("late level across",)),
}
# What the axis and the numbers of the categories state, where those may be dates.
FIRST = ("first dates",)
SHOWN = ("axis labels", *FIRST)
AS_DATES = ("date axis", *FIRST)
DATED = {
    "column": (("dates across",), ("dates across", "axis labels"), ("dates across", *SHOWN), ("dates across", "axis labels", "second dates"))
    + (("days across", "date axis"), ("days across", *AS_DATES), ("days across", "date axis", "second dates"))
    + (("days across", "date axis", "more names"), ("dates across", "name labels"))
    + tuple(("gapped days across", *SHOWN, *more) for more in ((), ("auto off",), ("no auto",), ("time code",)))
    + (("gapped days across", *AS_DATES), ("gapped days across", *AS_DATES, "auto off"))
    + (("mid months across", *SHOWN), ("mid months across", *SHOWN, "auto off"), ("mid months across", *AS_DATES))
    + (("mid months across", *AS_DATES, "months"), ("mid months across", *AS_DATES, "months", "auto off"))
    + tuple(("mid months across", *FIRST, "name labels", *more) for more in ((), ("auto off",), ("date axis", "months")))
    + (("dates across", "axis labels", "auto off"), ("dates across", *SHOWN, "gap across"))
    + (("numbers across", "axis labels"), ("numbers across", "axis labels", "axis dates"), ("numbers across", "date axis"))
    + (("numbers across", "date axis", "auto off"), ("date axis",), ("date axis", "auto off")),
    "line": (("gapped days across", *SHOWN), ("gapped days across", *SHOWN, "auto off")),
    "radar": (("gapped days across", *SHOWN),),
    "pie": (("mid months across", *FIRST), ("mid months across", *FIRST, "name labels")),
    "scatter": (("dates across", "axis labels"), ("mid months across", *FIRST)),
    "bar": (("mid months across", *SHOWN),),
}


# The element of a chart of one series, what it states before the series and what after it.
CLUSTERED = '<c:grouping val="clustered"/>'
STANDARD = '<c:grouping val="standard"/>'
STACKED = '<c:grouping val="stacked"/>'
GAP, ON_TOP, BOX = '<c:gapWidth val="150"/>', '<c:overlap val="100"/>', '<c:shape val="box"/>'
UP, ALONG = '<c:barDir val="col"/>', '<c:barDir val="bar"/>'
ANGLE, HOLE = '<c:firstSliceAng val="0"/>', '<c:holeSize val="50"/>'
CHARTS = {
    "line": ("line", STANDARD, '<c:marker val="1"/>'),
    "scatter": ("scatter", '<c:scatterStyle val="lineMarker"/>', ""),
    "radar": ("radar", '<c:radarStyle val="marker"/>', ""),
    "filled radar": ("radar", '<c:radarStyle val="filled"/>', ""),
    "area": ("area", STANDARD, ""),
    "column": ("bar", UP + CLUSTERED, GAP),
    "bar": ("bar", ALONG + CLUSTERED, GAP),
    "stacked column": ("bar", UP + STACKED, GAP + ON_TOP),
    "stacked bar": ("bar", ALONG + STACKED, GAP + ON_TOP),
    "bubble": ("bubble", "", '<c:bubbleScale val="50"/>'),
    "solid column": ("bar3D", UP + CLUSTERED, GAP + BOX),
    "solid line": ("line3D", STANDARD, ""),
    "solid area": ("area3D", STANDARD, ""),
    "solid pie": ("pie3D", "", ""),
    "pie": ("pie", "", ANGLE),
    "doughnut": ("doughnut", "", ANGLE + HOLE),
    "pair of rings": ("doughnut", "", ANGLE + HOLE),
    "pair of columns": ("bar", UP + CLUSTERED, GAP),
    "pair of lines": ("line", STANDARD, '<c:marker val="1"/>'),
    "pie of a pie": ("ofPie", '<c:ofPieType val="pie"/>', '<c:gapWidth val="100"/><c:secondPieSize val="75"/><c:serLines/>'),
}
CROSSED = ("scatter", "bubble")
SLICED = ("pie", "doughnut", "pair of rings", "pie of a pie", "solid pie")
ACROSS = (1, 2.5, 3.2, 4.8)
# The first days of January to April 2024, as the numbers a sheet holds them as, the fifteenth ones, and
# days in a row and apart, by state.
MONTHS = (45292, 45323, 45352, 45383)
COUNTED = {
    "dates across": MONTHS,
    "mid months across": (45306, 45337, 45366, 45397),
    "days across": tuple(range(45292, 45298)),
    "gapped days across": (45292, 45293, 45296, 45300),
    "numbers across": (1, 2, 5, 9),
}
CODE = "d\\ mmm\\ yyyy"
# The names over the categories, each with the category its group begins at, by level.
YEARS, PLANS, LATE = ((0, "2024"), (2, "2025")), ((0, "Plan"), (3, "Forecast")), ((2, "2025"),)
LEVELS = {"levels across": (YEARS,), "three levels across": (YEARS, PLANS), "late level across": (LATE,)}


def varied(kind, categories, states):
    """A chart one kind whose first series states `states`, its points left to take a colour each."""
    green = COLOURS[2]
    shape = {
        "fill": solid(green),
        "no fill": "<a:noFill/>",
        "line": stroke(green, 2.25, None),
        "no line": "<a:ln><a:noFill/></a:ln>",
        "width": f"<a:ln{PARTS['width']}</a:ln>",
        "dashed": stroke(green, 1.5, "sysDash"),
        "dash": f"<a:ln{PARTS['dash']}</a:ln>",
    }
    circle = '<c:symbol val="circle"/><c:size val="9"/>'
    markers = {
        "marker": circle,
        "marker fill": f"{circle}{filled(green)}",
        "marker line": f"{circle}<c:spPr>{stroke(green, 1.5, None)}</c:spPr>",
        "no marker": '<c:symbol val="none"/>',
    }
    look = "".join(drawn for state, drawn in shape.items() if state in states)
    own = "".join(f"<c:marker>{drawn}</c:marker>" for state, drawn in markers.items() if state in states)
    lined = kind in ("line", "scatter", "radar", "pair of lines")
    star = '<c:marker><c:symbol val="star"/><c:size val="12"/></c:marker>' if lined else ""
    points_of_their_own = {
        "point": (star, f'{solid("FFC000")}{stroke("FFC000", 3, None)}'),
        "bare point": ("", ""),
        "fill point": ("", solid("FFC000")),
        "same point": ("", solid(green)),
        "wide point": ("", f"<a:ln{PARTS['width']}</a:ln>"),
        "hidden point": ("", "<a:ln><a:noFill/></a:ln>"),
        "marker point": (f'<c:marker>{circle}{filled("FFC000")}</c:marker>', ""),
        "coloured point": ("", f'<a:ln>{solid("FFC000")}</a:ln>'),
        "sized point": ('<c:marker><c:size val="14"/></c:marker>', ""),
        "empty point": ("", " "),
        "unfilled point": ("", "<a:noFill/>"),
        "empty marker point": (f"<c:marker>{circle}<c:spPr/></c:marker>", ""),
        "far point": ("", solid("FFC000")),
        "exploded point": ("", ""),
    }
    for state, (mark, drawn) in points_of_their_own.items():
        if state in states:
            inverted = "" if lined or kind in SLICED else INVERT
            drawn = f"<c:spPr>{drawn}</c:spPr>" if drawn else ""
            place = 7 if state == "far point" else 1
            apart = '<c:explosion val="20"/>' if state == "exploded point" else ""
            own += f'<c:dPt><c:idx val="{place}"/>{inverted}{mark}<c:bubble3D val="0"/>{apart}{drawn}</c:dPt>'
    if "trend" in states:
        own += trendline()
    if "name labels" in states:
        shown = "".join(f'<c:show{part} val="{int(part == "CatName")}"/>' for part in ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"))
        own += f"<c:dLbls>{shown}</c:dLbls>"
    if "errors" in states:
        own += '<c:errBars><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="1"/><c:val val="3"/></c:errBars>'
    values = [VALUES[0][i % 4] for i in range(4 if len(categories) < 5 else len(categories))]
    if "more names" in states:
        categories = [*categories, "Q5", "Q6"]
    if "fewer names" in states:
        categories = categories[:3]
    crossed = kind in CROSSED
    days = next((COUNTED[state][: max(4, len(categories))] for state in states if state in COUNTED), ())
    counted = crossed or days or "decimals across" in states
    across = numbers(f"Sheet1!$A$2:$A${len(days or ACROSS) + 1}", days or ACROSS) if counted else words(f"Sheet1!$A$2:$A${len(categories) + 1}", categories)
    if "decimals across" in states:
        across = across.replace("General", "0.00")
    if days and "numbers across" not in states:
        across = across.replace("General", "h:mm" if "time code" in states else CODE)
    for levels in (LEVELS[state] for state in states if state in LEVELS):
        held = "".join(
            f'<c:lvl>{"".join(f"""<c:pt idx="{i}"><c:v>{name}</c:v></c:pt>""" for i, name in level)}</c:lvl>'
            for level in (tuple(enumerate(categories)), *levels)
        )
        across = f'<c:multiLvlStrRef><c:f>Sheet1!$A$2:$B$5</c:f><c:multiLvlStrCache><c:ptCount val="4"/>{held}</c:multiLvlStrCache></c:multiLvlStrRef>'
    if "words across" in states:
        across = words("Sheet1!$A$2:$A$5", categories)
    if "gap across" in states:
        across = across.replace(f'<c:pt idx="2"><c:v>{(days or ACROSS)[2]}</c:v></c:pt>', "")
    place = "xVal" if crossed else "cat"
    name = "" if "nameless" in states else f"<c:{place}>{across}</c:{place}>"
    data = numbers(f"Sheet1!$B$2:$B${len(values) + 1}", values)
    if "gap" in states:
        data = data.replace(f'<c:pt idx="2"><c:v>{values[2]}</c:v></c:pt>', "")
    side = "yVal" if crossed else "val"
    sizes = f'<c:bubbleSize>{numbers("Sheet1!$I$2:$I$5", (1, 2, 1, 2))}</c:bubbleSize>' if kind == "bubble" else ""
    drawn = (
        f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$B$1", ["Sales"])}</c:tx>'
        f'{f"<c:spPr>{look}</c:spPr>" if look else ""}{own}{name}<c:{side}>{data}</c:{side}>{sizes}'
        f'{SMOOTH if kind in ("line", "scatter") else ""}</c:ser>'
    )
    if kind.startswith("pair"):
        longer = "longer second" in states
        costs = numbers(f"Sheet1!$C$2:$C${7 if longer else 5}", VALUES[1] + ((13, 8) if longer else ()))
        drawn += f'<c:ser><c:idx val="1"/><c:order val="1"/><c:tx>{words("Sheet1!$C$1", ["Costs"])}</c:tx>{name}<c:val>{costs}</c:val></c:ser>'
    tag, head, tail = CHARTS[kind]
    vary = f'<c:varyColors val="{0 if "alone" in states else 1}"/>'
    ids = "" if kind in SLICED else AXIS_IDS
    third = {"solid column": '<c:axId val="0"/>', "solid line": '<c:axId val="3"/>', "solid area": '<c:axId val="3"/>'}.get(kind, "")
    return f"<c:{tag}Chart>{head}{vary}{drawn}{tail}{ids}{third}</c:{tag}Chart>"


def axes_of(kind, states=()):
    """The axes a chart one kind of one series stands on, the one of its categories in a format of its own
    where `states` names it."""
    first = '<c:axPos val="b"/>'
    if "axis format" in states:
        return axes_of(kind).replace(first, f'{first}<c:numFmt formatCode="0.0" sourceLinked="0"/>', 1)
    if "date axis" in states or "axis labels" in states or "auto off" in states:
        shown = axes_of(kind)
        if "date axis" in states or "axis labels" in states:
            shown = shown.replace('<c:delete val="1"/>', '<c:delete val="0"/>', 1)
        if "auto off" in states or "no auto" in states:
            shown = shown.replace('<c:auto val="1"/>', '<c:auto val="0"/>' if "auto off" in states else "", 1)
        if kind in CROSSED:
            between = '<c:crossBetween val="between"/>'
            shown = shown.replace('<c:max val="5"/><c:min val="0"/>', f'<c:max val="{MONTHS[-1]}"/><c:min val="{MONTHS[0]}"/>')
            shown = shown.replace(between, f'{between}<c:majorUnit val="{MONTHS[-1] - MONTHS[0]}"/>', 1)
        else:
            code = f'formatCode="{CODE}" sourceLinked="0"' if "axis dates" in states else 'formatCode="General" sourceLinked="1"'
            side = '<c:axPos val="l"/>' if kind == "bar" else first
            shown = shown.replace(side, f"{side}<c:numFmt {code}/>", 1)
        if "date axis" in states:
            unit = "months" if "months" in states else "days"
            shown = shown.replace("c:catAx>", "c:dateAx>").replace('<c:lblAlgn val="ctr"/>', "").replace('<c:noMultiLvlLbl val="0"/>', f'<c:baseTimeUnit val="{unit}"/>')
        return shown
    if kind in SLICED:
        return ""
    if kind in CROSSED:
        return crossed_axes()
    if "bar" in kind:
        return AXES.replace('<c:axPos val="b"/>', '<c:axPos val="x"/>').replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:axPos val="x"/>', '<c:axPos val="l"/>')
    return AXES + (DEPTH if kind in ("solid line", "solid area") else "")
