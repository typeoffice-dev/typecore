"""What every slide of every deck states: `DECKS` holds for each deck its theme and its cases, and `CASES` of a case the
chart's plot area, its chart style and what else it states."""

import kinds
from chart_parts import solid as filled_in
from kinds import KINDS, SHOWN, TABLE
from themes import stretched, tiled

STYLES = (None, 1, 2, 3, 9, 10, 11, 17, 18, 19, 25, 26, 27, 33, 34, 35, 41, 42, 43)
ROWS = (2, 10, 18, 26, 34, 42)
# The side of the picture the decks hold, in pixels.
SIDE = 64
FRAME, WIDE, NARROW = (36, 36, 324, 216), (36, 36, 648, 333), (36, 36, 324, 333)


def case(kind, style=None, own="", plot=None, frame=FRAME, states=(), **more):
    """A slide of the kind `kind`, named by what its series state on their own."""
    return {"kind": kind, "style": style, "own": own, "plot": plot, "frame": list(frame), "states": list(states), **more}


def look(fill="", line="", effects=""):
    return f"<c:spPr>{fill}{line}{effects}</c:spPr>"


def gradient(angle=45, path=None):
    way = f'<a:path path="{path}"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>' if path else f'<a:lin ang="{angle * 60000}" scaled="0"/>'
    return f'<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs></a:gsLst>{way}</a:gradFill>'


PATTERN = '<a:pattFill prst="wdDnDiag"><a:fgClr><a:srgbClr val="C00000"/></a:fgClr><a:bgClr><a:srgbClr val="FFE0A0"/></a:bgClr></a:pattFill>'
GREEN = '<a:ln w="25400"><a:solidFill><a:srgbClr val="008000"/></a:solidFill></a:ln>'
KEYED = f'<c:dLbls>{SHOWN.replace("showLegendKey val=" + chr(34) + "0", "showLegendKey val=" + chr(34) + "1")}</c:dLbls>'
NEGATIVE = ((18, -24, 21, -30),)


def small(**how):
    """A tile a quarter as large as the picture."""
    return tiled(**{"sx": 25, "sy": 25, **how})


def options(form, unit=None):
    return f'<c:pictureOptions><c:pictureFormat val="{form}"/>{f"<c:pictureStackUnit val={chr(34)}{unit}{chr(34)}/>" if unit else ""}</c:pictureOptions>'


def crossing(plot, low):
    """The plot area `plot` over values from `low` on."""
    return plot.replace('<c:min val="0"/>', f'<c:min val="{low}"/>')


def point(at, own, explosion=None):
    far = f'<c:explosion val="{explosion}"/>' if explosion is not None else ""
    return f'<c:dPt><c:idx val="{at}"/><c:bubble3D val="0"/>{far}{own}</c:dPt>'


def marker(own="", symbol="", size=""):
    return f'<c:marker>{f"<c:symbol val={chr(34)}{symbol}{chr(34)}/>" if symbol else ""}{f"<c:size val={chr(34)}{size}{chr(34)}/>" if size else ""}{own}</c:marker>'


def one(fill, more="", **how):
    return kinds.columns(look(fill) if fill else "", count=1, options=more, **how)


def combined(fill):
    """Columns that state `fill` and a line of values beside them."""
    drawn = kinds.series(1, kinds.VALUES[1], "", kinds.STRAIGHT)
    line = f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}<c:marker val="1"/>{kinds.IDS}</c:lineChart>'
    return one(fill).replace("</c:barChart>", f"</c:barChart>{line}")


def told(names):
    return [case(kind, style) for kind in names for style in STYLES]


def own_fills():
    """Series, points and markers with pictures, gradients and patterns of their own, each with its key."""
    sides = ("tl", "t", "tr", "l", "ctr", "r", "bl", "b", "br")
    out = [case("columns", own=f"tile {side}", plot=one(small(algn=side))) for side in sides]
    out += [case("bars", own=f"tile {side}", plot=one(small(algn=side), way="bar")) for side in ("tl", "ctr", "br")]
    out += [case(f"negative {way}", own=f"tile {side}", plot=crossing(one(small(algn=side), way=of, values=NEGATIVE), -40)) for way, of, side in (("columns", "col", "tl"), ("columns", "col", "br"), ("bars", "bar", "tl"))]
    moved = {"offset": small(tx=4, ty=3), "wider": tiled(sx=40, sy=20), "flip x": small(flip="x"), "flip y": small(flip="y"), "flip xy": small(flip="xy"), "level": small(turns=0), "whole": tiled()}
    out += [case("columns", own=f"tile {name}", plot=one(fill)) for name, fill in moved.items()]
    forms = {"stretch": options("stretch"), "stack": options("stack"), "stackScale": options("stackScale", 10)}
    out += [case("columns", own=f"tile {name}", plot=one(small(), form)) for name, form in forms.items()]
    out += [case("columns", own=f"picture {name}", plot=one(stretched(), form)) for name, form in forms.items()]
    out += [case("areas", own=f"tile {side}", plot=kinds.areas(look(small(algn=side)), "", 1)) for side in ("tl", "ctr", "br")]
    out += [case("pie", own=f"tile {side}", plot=kinds.pie(look(small(algn=side)))) for side in ("tl", "ctr", "br")]
    out += [case("doughnut", own=f"tile {side}", plot=kinds.doughnut(look(small(algn=side)), 1)) for side in ("tl", "br")]
    out += [case("filled radar", own=f"tile {side}", plot=kinds.radar(look(small(algn=side)), "filled", 1)) for side in ("tl", "br")]
    out += [case("bubbles", own=f"tile {side}", plot=kinds.bubbles(look(small(algn=side)), 1)) for side in ("tl", "br")]
    out += [case("pie of pie", own="tile tl", plot=kinds.of_pie(look(small()))), case("stock", own="tile tl", plot=kinds.stock(look(small()), look(small(algn="br"))))]
    marks = {"tile tl": small(sx=15, sy=15), "tile br": small(sx=15, sy=15, algn="br"), "picture": stretched(), "gradient": gradient(), "pattern": PATTERN}
    out += [case("lines", own=name, plot=kinds.lines(marker(look(fill), "square", 24), count=1)) for name, fill in marks.items()]
    out += [case("columns 3-D", own="tile tl", plot=kinds.columns_3d(look(small()), count=1)), case("pie 3-D", own="tile tl", plot=kinds.pie_3d(look(small()))), case("pie 3-D", own="picture", plot=kinds.pie_3d(look(stretched())))]
    fills = {"picture": stretched(), "gradient": gradient(), "path": gradient(path="circle"), "pattern": PATTERN}
    round_ones = {"pie": kinds.pie, "doughnut": lambda own: kinds.doughnut(own, 1), "areas": lambda own: kinds.areas(own, "", 1), "filled radar": lambda own: kinds.radar(own, "filled", 1), "bubbles": lambda own: kinds.bubbles(own, 1), "pie of pie": kinds.of_pie}
    out += [case(kind, own=name, plot=draw(look(fill))) for kind, draw in round_ones.items() for name, fill in fills.items()]
    out += [case("columns", own=name, plot=one(fill)) for name, fill in list(fills.items())[1:]]
    inside = {"inset": stretched(inside=' l="10000" t="20000" r="30000" b="5000"'), "outset": stretched(inside=' l="-20000" r="-20000"'), "cropped": stretched(crop='<a:srcRect l="25000" t="25000"/>')}
    out += [case("columns", own=f"picture {name}", plot=one(fill)) for name, fill in inside.items()]
    out += [case("columns and a line", own=name, plot=combined(fill)) for name, fill in (("tile tl", small()), ("picture", stretched()), ("gradient", gradient()))]
    varied = kinds.columns(point(1, look(small())).replace('<c:bubble3D val="0"/>', '<c:invertIfNegative val="0"/><c:bubble3D val="0"/>'), vary=1, count=1)
    # The points of a series stand behind what it states of negative values.
    varied = varied.replace("</c:dPt>" + kinds.UPRIGHT, "</c:dPt>").replace("<c:dPt>", kinds.UPRIGHT + "<c:dPt>", 1)
    return out + [case("varied", own="point tile tl", plot=varied)]


def partly_stated():
    """Series, points and markers that state a part of their look under styles that give them all of it."""
    red = filled_in("C00000")
    parts = {"fill": look(red), "line": look(line=GREEN), "no line": look(line="<a:ln><a:noFill/></a:ln>"), "effects": look(effects="<a:effectLst/>"), "nothing": "<c:spPr/>"}
    alone = {"point fill": look(red), "point line": look(line=GREEN), "point nothing": "<c:spPr/>"}

    def pointed(own):
        return kinds.columns("", count=1).replace(kinds.UPRIGHT, kinds.UPRIGHT + point(1, own).replace('<c:bubble3D val="0"/>', '<c:invertIfNegative val="0"/><c:bubble3D val="0"/>'), 1)

    out = [case("columns", style, name, kinds.columns(own, count=1)) for name, own in parts.items() for style in ROWS]
    out += [case("columns", style, name, pointed(own)) for name, own in alone.items() for style in ROWS]
    out += [case("pie", style, name, kinds.pie(own)) for name, own in (("fill", look(red)), ("line", look(line=GREEN)), ("point fill", point(1, look(red))), ("point nothing", point(1, "<c:spPr/>"))) for style in ROWS]
    coloured, wide = '<a:ln><a:solidFill><a:srgbClr val="008000"/></a:solidFill></a:ln>', '<a:ln w="38100"/>'
    marks = {"line colour": look(line=coloured), "line width": look(line=wide), "symbol": marker(symbol="diamond"), "size": marker(size=14), "marker fill": marker(look(red)), "marker line": marker(look(line=GREEN)), "marker nothing": marker("<c:spPr/>")}
    out += [case("lines", style, name, kinds.lines(own, count=1)) for name, own in marks.items() for style in ROWS]
    out += [case("areas", style, name, kinds.areas(own, "", 1)) for name, own in (("fill", look(red)), ("line", look(line=GREEN))) for style in ROWS]
    out += [case("stock", style, name, kinds.stock(ups=own)) for name, own in (("up fill", look(red)), ("up line", look(line=GREEN))) for style in ROWS]
    inverted = crossing(kinds.columns("", count=1, values=NEGATIVE), -40).replace(kinds.UPRIGHT, '<c:invertIfNegative val="1"/>')
    return out + [case("columns", style, "inverted", inverted) for style in ROWS]


def pulled_out():
    """Slices of solid pies and of pies of pies that stand away from their middle."""

    def solid_pie(series=None, points=(), frame=WIDE, view=None, states=()):
        whole = f'<c:explosion val="{series}"/>' if series is not None else ""
        own = "".join(point(at, "", far) for at, far in points)
        name = f"series {series}, points {list(points)}, {view or 'as others'}"
        return case("pie 3-D", own=name, plot=kinds.pie_3d(whole + own), frame=frame, view=view, states=states)

    out = [solid_pie()] + [solid_pie(points=((1, far),)) for far in (10, 20, 50, 100)] + [solid_pie(far) for far in (10, 25, 100)]
    out += [solid_pie(25, ((1, 0),)), solid_pie(25, ((1, 60),))] + [solid_pie(points=((at, 90),)) for at in range(4)]
    out += [solid_pie(25, view=view) for view in ((15, 0, 30), (60, 0, 30), (30, 0, 0), (30, 90, 30))] + [solid_pie(points=((1, 40),), view=(60, 0, 30)), solid_pie(points=((1, 40),), view=(90, 0, 30))]
    out += [solid_pie(25, frame=NARROW), solid_pie(points=((1, 50),), frame=NARROW), solid_pie(points=((1, 50),), states=("legend",))]
    whole, slices = '<c:explosion val="25"/>', (point(1, "", 20), point(4, "", 20), point(6, "", 20))
    out += [case("pie of pie", own="series 25", plot=kinds.of_pie(whole), frame=WIDE), *(case("pie of pie", own=f"point {at}", plot=kinds.of_pie(own), frame=WIDE) for at, own in zip((1, 4, 6), slices))]
    return out + [case("bar of pie", own="series 25", plot=kinds.of_pie(whole, "bar"), frame=WIDE), case("bar of pie", own="point 4", plot=kinds.of_pie(slices[1], "bar"), frame=WIDE)]


def painted_keys():
    """Keys in data labels and in data tables of series that no single colour fills."""
    fills = {"gradient": gradient(), "pattern": PATTERN, "picture": stretched("rId1"), "tile": small()}
    out = [case("columns", own=f"labels, {name}", plot=kinds.columns(look(fill), count=1, options=KEYED), frame=WIDE) for name, fill in fills.items()]
    out += [case("areas", own=f"labels, {name}", plot=kinds.areas(look(fill), "", 1, KEYED), frame=WIDE) for name, fill in fills.items()]
    out += [case("pie", own=f"labels, {name}", plot=kinds.pie(look(fill), more=KEYED), frame=WIDE) for name, fill in fills.items()]
    out += [case("bubbles", own=f"labels, {name}", plot=kinds.bubbles(look(fill), 1).replace(kinds.UPRIGHT, kinds.UPRIGHT + KEYED), frame=WIDE) for name, fill in fills.items()]
    out += [case("lines", own=f"labels, marker {name}", plot=kinds.lines(marker(look(fill), "square", 12) + KEYED, count=1), frame=WIDE) for name, fill in fills.items()]
    out += [case("table", own=name, plot=kinds.columns(look(fill), count=1, deleted=False) + TABLE, frame=WIDE) for name, fill in fills.items()]
    return out + [case(kind, style, "labels", plot, WIDE) for style in (18, 26, 10, 34) for kind, plot in (("columns", kinds.columns("", count=2, options=KEYED)), ("pie", kinds.pie("", more=KEYED)))]

def inverted(fill, more="", style=None, name=""):
    """Columns of which two stand for negative values, which a series that inverts them draws in no fill of its own."""
    return case("columns", style, name, crossing(one(fill, more, values=NEGATIVE), -40).replace(kinds.UPRIGHT, '<c:invertIfNegative val="1"/>'))


def labelled(side):
    """Slices that stand a quarter of the radius away, with their values at the side `side`."""
    at = f'<c:dLblPos val="{side}"/>' if side else ""
    return '<c:explosion val="25"/>', f'<c:dLbls>{at}{SHOWN}<c:showLeaderLines val="1"/></c:dLbls>'


LABELLED = (
    ("pie", lambda side: kinds.pie(labelled(side)[0], more=labelled(side)[1]), ("outEnd", "inEnd", "ctr", "bestFit")),
    ("doughnut", lambda side: kinds.doughnut("".join(labelled(side)), 1), ("",)),
    ("pie of pie", lambda side: kinds.of_pie("".join(labelled(side))), ("outEnd", "ctr")),
    ("pie 3-D", lambda side: kinds.pie_3d("".join(labelled(side))), ("outEnd", "ctr")),
)


def solid_bubbles(style):
    return case("bubbles", style, "solid", kinds.bubbles(solid=1))


def of_shape(shape, style):
    """Solid columns of the shape `shape`."""
    return case("columns 3-D", style, shape, kinds.columns_3d().replace('<c:shape val="box"/>', f'<c:shape val="{shape}"/>'))


def varied(plot):
    """The plot area `plot`, each of whose points takes a colour of its own."""
    return plot.replace('<c:varyColors val="0"/>', '<c:varyColors val="1"/>')


def further():
    """Fills on negative values, on the boxes of a chart, under borders and shadows of their own, on points that vary and on
    solids."""
    fills = {"gradient": gradient(30), "circle": gradient(path="circle"), "rect": gradient(path="rect"), "pattern": PATTERN, "tile tl": small(), "tile ctr": small(algn="ctr"), "tile br": small(algn="br"), "picture": stretched(inside=' l="10000" t="20000" r="30000" b="5000"')}
    out = [inverted(fill, more, name=name) for name, fill, more in (("gradient", gradient(), ""), ("pattern", PATTERN, ""), ("picture", stretched(), ""), ("tile", small(), ""), ("stacked", stretched(), options("stack")))]
    out += [case("columns", own=f"boxes, {name}", plot=kinds.columns(count=1), boxes={at: look(fill) for at in ("plot", "legend", "title")}) for name, fill in fills.items()]
    out += [case("columns", own=f"chart, {name}", plot=kinds.columns(count=1), boxes={"chart": look(fill)}) for name, fill in fills.items()]
    edged = '<a:effectLst><a:outerShdw blurRad="0" dist="50800" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="800080"/></a:outerShdw></a:effectLst>'
    forms = {"picture": "", "stacked": options("stack"), "scaled": options("stackScale", 10)}
    out += [case("columns", own=f"{name}, edged", plot=kinds.columns(look(stretched(), GREEN, edged), count=1, options=more)) for name, more in forms.items()]
    out += [case("columns", 10, name, one(stretched(), more)) for name, more in list(forms.items())[:2]]
    one_line = kinds.lines(marker(symbol="square", size=12), count=1)
    out += [case("lines", style, "varied", varied(one_line)) for style in (2, 10, 18, 34)] + [case("radar", 18, "varied", varied(kinds.radar(count=1))), case("bubbles", 18, "varied", varied(kinds.bubbles(count=1)))]
    kept = {name: fills[name] for name in ("gradient", "circle", "pattern", "picture")}
    out += [case("columns 3-D", own=name, plot=kinds.columns_3d(look(fill), count=1)) for name, fill in kept.items()]
    out += [case("pie 3-D", own=name, plot=kinds.pie_3d(look(kept[name]))) for name in ("gradient", "pattern")]
    out += [case("areas 3-D", own=name, plot=kinds.areas_3d({0: look(fill)})) for name, fill in {**kept, "tile": small()}.items()]
    out += [of_shape(shape, style) for shape in ("cylinder", "cone") for style in (10, 18)]
    out += [solid_bubbles(style) for style in (None, 2, 10, 18, 26, 34)]
    return out + [case(kind, own=f"series 25, labels {side}", plot=draw(side), frame=WIDE) for kind, draw, sides in LABELLED for side in sides]


# Lines that leave out a part of what a line is drawn with, and one that states all of it but how wide it is.
DASH = '<a:prstDash val="sysDash"/>'
LINES = {"width": '<a:ln w="38100"/>', "dash": f"<a:ln>{DASH}</a:ln>", "width and dash": f'<a:ln w="38100">{DASH}</a:ln>', "colour and dash": f'<a:ln><a:solidFill><a:srgbClr val="008000"/></a:solidFill>{DASH}</a:ln>'}


def bordered(kind, own):
    """The plot area of a chart of the kind `kind` whose first series states `own`."""
    return {"columns": lambda: kinds.columns(own, count=1), "pie": lambda: kinds.pie(own), "areas": lambda: kinds.areas(own, "", 1)}[kind]()


def lined():
    """Shapes whose line states a part of it, under a style that gives them none and under two that give them one."""
    return [case(kind, style, f"line, {name}", bordered(kind, look(line=line))) for kind in ("columns", "pie", "areas") for name, line in LINES.items() for style in (None, 10, 34)]


def moulded():
    """Shapes that state a part of their look under styles that bevel them."""
    own = '<a:effectLst><a:outerShdw blurRad="0" dist="50800" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="800080"/></a:outerShdw></a:effectLst>'
    flat = '<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d/>'
    parts = {"fill": look(filled_in("C00000")), "line": look(line=GREEN), "effects": look(effects=own), "no effects": look(effects="<a:effectLst/>"), "flat": look(effects=flat)}
    out = [case(kind, style, name, bordered(kind, stated)) for kind in ("columns", "pie") for name, stated in parts.items() for style in (18, 26)]
    return out + [case("areas", 26, name, bordered("areas", stated)) for name, stated in parts.items()]

C14 = "http://schemas.microsoft.com/office/drawing/2007/8/2/chart"
SCENE = '<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>'
RAISED = {"low": f'{SCENE}<a:sp3d><a:bevelT w="63500" h="25400"/></a:sp3d>', "plain": f"{SCENE}<a:sp3d><a:bevelT/></a:sp3d>", "without a scene": '<a:sp3d><a:bevelT w="63500" h="25400"/></a:sp3d>'}


def turned(own="", style=None, name="", other=None):
    """Columns that turn their fill round below nought, `other` the colour the series states for those."""
    plot = crossing(kinds.columns(own, count=1, values=NEGATIVE), -40).replace(kinds.UPRIGHT, '<c:invertIfNegative val="1"/>')
    if other:
        shape = f'<c14:spPr xmlns:c14="{C14}">{filled_in(other)}</c14:spPr>'
        held = f'<c:extLst><c:ext uri="{{6F2FDCE9-48DA-4B69-8628-5D25D57E5C99}}" xmlns:c14="{C14}"><c14:invertSolidFillFmt>{shape}</c14:invertSolidFillFmt></c:ext></c:extLst>'
        plot = plot.replace("</c:ser>", f"{held}</c:ser>")
    return case("columns", style, name, plot)


def raised():
    """Columns below nought under styles that shade them, and shapes that state a bevel of their own."""
    red = look(filled_in("C00000"))
    out = [turned(style=style, name="turned") for style in (18, 26, 42)] + [turned(look(gradient()), 26, "turned, gradient")]
    out += [turned(own, style, "turned to a colour", "00A0A0") for own in ("", red) for style in (None, 10, 18)]
    kinds_of = ("columns", "pie", "areas")
    out += [case(kind, None, f"raised, {name}", bordered(kind, look(effects=form))) for kind in kinds_of for name, form in RAISED.items()]
    out += [case(kind, style, "raised, low", bordered(kind, look(line=GREEN, effects=RAISED["low"]))) for kind in kinds_of for style in (None, 10, 18)]
    out += [case("bubbles", None, "raised, low", kinds.bubbles(look(effects=RAISED["low"]))), case("lines", None, "raised, low", kinds.lines(marker(look(effects=RAISED["low"]), "square", 20), count=1))]
    return out


LINE_FORMS = {"gradient": f'<a:ln w="50800">{gradient(0)}</a:ln>', "pattern": f'<a:ln w="50800">{PATTERN}</a:ln>', "double": GREEN.replace('w="25400"', 'w="76200" cmpd="dbl"'), "mitred": GREEN.replace('w="25400"', 'w="76200"').replace("</a:ln>", '<a:miter lim="800000"/></a:ln>'), "bevelled": GREEN.replace('w="25400"', 'w="76200"').replace("</a:ln>", "<a:bevel/></a:ln>")}
AURAS = {"glow": '<a:glow rad="101600"><a:srgbClr val="00A000"/></a:glow>', "inner shadow": '<a:innerShdw blurRad="63500" dist="50800" dir="2700000"><a:srgbClr val="000000"/></a:innerShdw>', "soft edge": '<a:softEdge rad="63500"/>'}


AFTER = {"blur": '<a:blur rad="63500"/>', "overlay": '<a:fillOverlay blend="mult"><a:solidFill><a:srgbClr val="FFC000"/></a:solidFill></a:fillOverlay>', "preset": '<a:prstShdw prst="shdw1" dist="76200" dir="2700000"><a:srgbClr val="C00000"/></a:prstShdw>', "reflection": '<a:reflection stA="60000" endPos="50000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>'}


def beside():
    """Charts of two kinds, the lines a border can state and the effects of a shape and of its key."""
    out = [case("columns", style, "combined", combined("")) for style in (None, 10, 18, 26, 34, 42)]
    out += [case(kind, style, f"line, {name}", bordered(kind, look(line=line))) for kind in ("columns", "pie") for name, line in LINE_FORMS.items() for style in ((None, 10) if name == "gradient" else (None,))]
    return out + [case(kind, None, name, bordered(kind, look(effects=f"<a:effectLst>{form}</a:effectLst>"))) for kind in ("columns", "pie", "areas") for name, form in AURAS.items()]


def cast(colour, way=2700000):
    return f'<a:outerShdw blurRad="0" dist="76200" dir="{way}" algn="ctr" rotWithShape="0"><a:srgbClr val="{colour}"/></a:outerShdw>'


# What the first and the second series of a chart cast, told apart by their colours.
CASTS = {"glow": ('<a:glow rad="101600"><a:srgbClr val="00A000"/></a:glow>', '<a:glow rad="101600"><a:srgbClr val="C00000"/></a:glow>'), "shadow": (cast("00A000"), cast("C00000", 8100000))}


def lit():
    """What series that lie over each other cast, and the effects of the other kinds of shapes, of lines and of markers."""

    def casting(name):
        return {at: look(effects=f"<a:effectLst>{form}</a:effectLst>") for at, form in enumerate(CASTS[name])}

    over = {"columns": lambda own: kinds.columns(own, count=2, more='<c:overlap val="50"/>'), "stacked": lambda own: kinds.columns(own, grouping="stacked", count=2), "areas": lambda own: kinds.areas(own, ""), "bubbles": kinds.bubbles, "lines": lambda own: kinds.lines(own, count=2), "filled radar": lambda own: kinds.radar(own, "filled", 2), "doughnut": kinds.doughnut}
    out = [case(kind, None, f"two, {name}", draw(casting(name))) for kind, draw in over.items() for name in CASTS]
    out.append(case("pie of pie", None, "glow", kinds.of_pie(casting("glow")[0])))
    rounds = {"doughnut": lambda own: kinds.doughnut(own, 1), "filled radar": lambda own: kinds.radar(own, "filled", 1), "bubbles": lambda own: kinds.bubbles(own, 1), "lines": lambda own: kinds.lines(marker(own, "square", 20), count=1)}
    out += [case(kind, None, name, draw(look(effects=f"<a:effectLst>{form}</a:effectLst>"))) for kind, draw in rounds.items() for name, form in AURAS.items()]
    return out + [case(kind, None, name, bordered(kind, look(effects=f"<a:effectLst>{form}</a:effectLst>"))) for kind in ("columns", "pie") for name, form in AFTER.items()]


# Effects of one list whose shadow, without a blur, shows what it is cast from.
JOINED = {"glow": AURAS["glow"] + cast("800080"), "soft edge": cast("800080") + AURAS["soft edge"], "blur": AFTER["blur"] + cast("800080"), "inner shadow": AURAS["inner shadow"] + cast("800080"), "glow and soft edge": AURAS["glow"] + cast("800080") + AURAS["soft edge"]}


def joined():
    """Shapes, a line and markers whose list of effects holds an outer shadow and more."""

    def both(name, fill="", line=""):
        return look(fill, line, f"<a:effectLst>{JOINED[name]}</a:effectLst>")

    out = [case(kind, None, f"shadow and {name}", bordered(kind, both(name))) for kind in ("columns", "pie") for name in JOINED]
    out += [case(kind, None, "shadow and glow", draw(both("glow"))) for kind, draw in {"areas": lambda own: kinds.areas(own, "", 1), "bubbles": lambda own: kinds.bubbles(own, 1), "lines": lambda own: kinds.lines(own, count=1), "filled radar": lambda own: kinds.radar(own, "filled", 1)}.items()]
    out.append(case("lines", None, "shadow and glow of markers", kinds.lines(marker(both("glow"), "square", 20), count=1)))
    return out + [case("columns", None, f"shadow and {name}, {of}", bordered("columns", both(name, *parts))) for name in ("glow", "soft edge") for of, parts in {"no fill": ("<a:noFill/>", GREEN), "a border": ("", GREEN)}.items()]


def ruled():
    """The other lines of a chart as a gradient and as two lines."""
    out = []
    for name in ("gradient", "double"):
        own = look(line=LINE_FORMS[name])

        def axes(plot):
            return plot.replace("<c:majorGridlines/>", f"<c:majorGridlines>{own}</c:majorGridlines>").replace('<c:tickLblPos val="nextTo"/>', f'<c:tickLblPos val="nextTo"/>{own}')

        def tended(plot):
            return plot.replace('<c:trendlineType val="linear"/>', f'{own}<c:trendlineType val="linear"/>').replace('<c:val val="3"/></c:errBars>', f'<c:val val="3"/>{own}</c:errBars>')

        held = {
            "axes": case("columns", None, plot=axes(kinds.columns(count=1, deleted=False, grid="<c:majorGridlines/>"))),
            "boxes": case("columns", None, plot=kinds.columns(count=1), boxes={at: own for at in ("plot", "legend", "title", "chart")}),
            "lines": case("lines", None, plot=kinds.lines(own, count=2)),
            "drop lines": case("lines", None, plot=kinds.lines(count=2, more=f"<c:dropLines>{own}</c:dropLines>")),
            "trend and errors": case("scatter", None, plot=tended(kinds.scatter(more=kinds.TREND + kinds.BARS_OF_ERROR, count=1))),
            "marker": case("lines", None, plot=kinds.lines(marker(own, "square", 20), count=1)),
            "leader": case("led pie", None, plot=kinds.pie(more=kinds.LED.replace("</c:dLbls>", f"<c:leaderLines>{own}</c:leaderLines></c:dLbls>"))),
            "series lines": case("stacked", None, plot=kinds.columns(grouping="stacked", count=2, more=f"<c:serLines>{own}</c:serLines>")),
            "radar": case("radar", None, plot=kinds.radar(own, count=2)),
            "stock": case("stock", None, plot=kinds.stock(own, own, own)),
            "table": case("table", None, plot=kinds.columns(count=2, deleted=False) + TABLE.replace("</c:dTable>", f"{own}</c:dTable>")),
            "bubbles": case("bubbles", None, plot=kinds.bubbles(own)),
            "areas": case("areas", None, plot=kinds.areas(own, "")),
        }
        out += [{**stated, "own": f"{at}, {name}"} for at, stated in held.items()]
    return out


NO_FILL = "<a:noFill/>"


def negative(own, style, name):
    """Columns that turn their fill round below nought and state `own`."""
    return case("columns", style, name, crossing(kinds.columns(own, count=1, values=NEGATIVE), -40).replace(kinds.UPRIGHT, '<c:invertIfNegative val="1"/>'))


def unfilled():
    """Shapes, points, markers and up bars that state no fill, with a line and with effects of their own and without, and
    markers of the symbol `picture`."""
    shade = f"<a:effectLst>{cast('C00000')}</a:effectLst>"
    glow, inner = (f"<a:effectLst>{AURAS[name]}</a:effectLst>" for name in ("glow", "inner shadow"))
    no_line = "<a:ln><a:noFill/></a:ln>"
    parts = {"no fill": look(NO_FILL), "no fill, line": look(NO_FILL, GREEN), "no fill, no line": look(NO_FILL, no_line)}
    out = [case(kind, style, name, bordered(kind, own)) for kind in ("columns", "pie") for name, own in parts.items() for style in (None, 10, 26, 34)]
    cast_off = {"shadow": shade, "glow": glow, "inner shadow": inner}
    out += [case(kind, None, f"{name}, {effect}", bordered(kind, look(NO_FILL, line, form))) for kind in ("columns", "pie") for name, line in (("no fill", ""), ("no fill, line", GREEN)) for effect, form in cast_off.items()]
    out += [negative(own, style, f"turned, {name}") for name, own in list(parts.items())[:2] for style in (None, 10, 26, 34)]
    symbol = {"tile": small(sx=15, sy=15), "picture": stretched()}
    out += [case("lines", None, f"symbol picture, {name}", kinds.lines(marker(look(fill), "picture", 24), count=1)) for name, fill in symbol.items()]
    out += [case("lines", style, "marker, no fill", kinds.lines(marker(look(NO_FILL), "square", 14), count=1)) for style in (None, 18, 34)]
    rest = {name: look(NO_FILL, GREEN, f"<a:effectLst>{form}</a:effectLst>") for name, form in {"soft edge": AURAS["soft edge"], **AFTER}.items()}
    out += [case("columns", None, f"no fill, line, {name}", bordered("columns", own)) for name, own in rest.items()]
    ups = {**parts, "shadow": look(effects=shade), "no line": look(line=no_line), "nothing": "<c:spPr/>", "glow": look(effects=glow)}
    return out + [case("stock", style, f"up bars, {name}", kinds.stock(ups=own)) for name, own in ups.items() for style in (None, 26, 34)]


def unfilled_solids():
    """Shapes that state no fill under styles that bevel them."""
    parts = {"no fill": look(NO_FILL), "no fill, line": look(NO_FILL, GREEN)}
    return [case(kind, style, name, bordered(kind, own)) for kind in ("columns", "pie") for name, own in parts.items() for style in (18, 26)]


def symbols():
    """Markers of the symbol `picture`, of several sizes and with pictures of several sizes."""

    def drawn(own=None, size=24, picture=None, name="", kind="lines"):
        stated = marker(look(own or stretched()), "picture", size)
        plot = {"lines": kinds.lines, "scatter": kinds.scatter, "radar": kinds.radar}[kind](stated, count=1)
        return case(kind, None, name, plot, picture=picture)

    out = [drawn(size=size, name=f"size {size or 'unstated'}") for size in ("", 2, 5, 12, 24, 40, 72)]
    out += [drawn(size=24, picture=(side, side), name=f"{side} px") for side in (16, 32, 128, 256)]
    out += [drawn(size=20, picture=(32, 32), name="32 px, size 20")]
    out += [drawn(picture=(SIDE, SIDE, dpi), name=f"{dpi} dpi") for dpi in (72, 96, 300)]
    out += [drawn(picture=(96, 48), name="wide"), drawn(picture=(48, 96), name="tall"), drawn(stretched(crop='<a:srcRect l="25000" t="25000"/>'), name="cropped")]
    out += [drawn(own, size, name=f"tile, size {size}") for own, size in ((small(), 24), (small(), 72), (tiled(), 12))]
    out += [drawn(kind=kind, name="as the others") for kind in ("scatter", "radar")]

    def labelled(symbol, fill, size, side, picture=None, name=""):
        labels = f'<c:dLbls><c:dLblPos val="{side}"/>{SHOWN}</c:dLbls>'
        return case("lines", None, f"{symbol}, {name or f'size {size}'}, labels {side}", kinds.lines(marker(look(fill), symbol, size) + labels, count=1), picture=picture)

    kept = (("picture", stretched()), ("square", filled_in("C00000")))
    out += [labelled(symbol, fill, size, side) for symbol, fill in kept for size in (5, 40) for side in ("r", "t")]
    shapes = {"wide": (96, 48), "tall": (48, 96)}
    out += [labelled("picture", stretched(), 24, side, picture, name) for name, picture in shapes.items() for side in ("r", "t")]
    shade = '<a:effectLst><a:outerShdw blurRad="0" dist="76200" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="800080"/></a:outerShdw></a:effectLst>'
    stated = {"line": look(stretched(), GREEN), "no line": look(stretched(), "<a:ln><a:noFill/></a:ln>"), "shadow": look(stretched(), "", shade), "solid": look(filled_in("C00000"), GREEN), "nothing": "", "no fill": look("<a:noFill/>", GREEN)}
    return out + [case("lines", None, f"picture, {name}", kinds.lines(marker(own, "picture", 24), count=1)) for name, own in stated.items()]


SHADED = ("columns", "varied", "lines", "pie", "doughnut", "pie of pie", "areas", "radar", "filled radar", "bubbles", "scatter", "stock", "columns 3-D", "pie 3-D")
FAINT = ("columns", "lines", "pie", "areas", "stock", "columns 3-D", "pie 3-D", "bubbles", "filled radar", "surface", "table")
PULLED = {"pie": kinds.pie('<c:explosion val="25"/>'), "doughnut": kinds.doughnut('<c:explosion val="25"/>', 1), "pie 3-D": kinds.pie_3d('<c:explosion val="25"/>')}
PAINTED = ("columns", "varied", "pie", "doughnut", "pie of pie", "areas", "filled radar", "bubbles", "lines", "stock", "table", "columns 3-D", "pie 3-D", "areas 3-D", "surface")


def rows(names, styles=ROWS):
    return [case(kind, style) for kind in names for style in styles]


DECKS = {
    "told-1": ("told", told(("columns", "varied", "stacked", "lines"))),
    "told-2": ("told", told(("pie", "led pie", "doughnut", "pie of pie"))),
    "told-3": ("told", told(("areas", "radar", "filled radar", "bubbles"))),
    "told-4": ("told", told(("scatter", "stock", "table", "bar of pie"))),
    "told-5": ("told", told(("columns 3-D", "pie 3-D", "areas 3-D"))),
    "told-6": ("told", told(("lines 3-D", "surface", "wireframe"))),
    "dark": ("dark", [case(kind, style) for kind in ("columns", "stock", "scatter", "table") for style in (None, 1, 2, 3, 10, 18, 33, 34, 35, 41, 42)]),
    "faint": ("faint", [case(kind, style) for kind in FAINT for style in (2, 10, 34, 35)]),
    "shadows-1": ("shadowed", rows(SHADED[:7])),
    "shadows-2": ("shadowed", rows(SHADED[7:])),
    "older-1": ("older", rows(SHADED[:5], (10, 18, 26, 34, 42))),
    "older-2": ("older", rows(SHADED[5:10], (10, 18, 26, 34, 42))),
    "older-3": ("older", rows(SHADED[10:], (10, 18, 26, 34, 42))),
    "pictured": ("pictured", rows(PAINTED, (18, 26, 42)) + [case(kind, style, "pulled", plot) for kind, plot in PULLED.items() for style in (18, 26)]),
    "own": ("told", own_fills()),
    "parts-1": ("shadowed", partly_stated()[:72]),
    "parts-2": ("shadowed", partly_stated()[72:]),
    "pulled": ("told", pulled_out()),
    "keys": ("pictured", painted_keys()),
    "further": ("shadowed", further()),
    "lined": ("told", lined()),
    "moulded": ("older", moulded()),
    "unstyled": ("faint", rows(("columns", "lines", "pie", "areas", "stock", "table", "bubbles"), (None, 1)) + rows(("columns",), (3, 9))),
    "raised": ("older", raised()),
    "beside": ("shadowed", beside()),
    "lit": ("told", lit()),
    "joined": ("told", joined()),
    "ruled": ("told", ruled()),
    "unfilled": ("shadowed", unfilled()),
    "unfilled-older": ("older", unfilled_solids()),
    "symbols": ("told", symbols()),
}
