"""The slides of the decks that read what a style takes from the first line style of the theme, how shapes of a chart are lit by
scenes of their own, and what is left of the rules of the styles."""

import kinds
from cases import GREEN, PATTERN, case, gradient, look, marker, negative
from kinds import KINDS
from themes import stretched

LINED = ("columns", "lines", "led pie", "scatter", "stock", "table", "pie of pie", "stacked", "areas", "radar", "columns 3-D", "surface")

RIGS = (("threePt", "l"), ("threePt", "br"), ("balanced", "t"), ("twoPt", "tl"), ("flat", "t"), ("harsh", "b"), ("contrasting", "t"), ("morning", "r"), ("soft", "t"), ("glow", "t"), ("sunset", "t"), ("brightRoom", "tr"), ("legacyFlat1", "t"))
MATERIALS = ("matte", "plastic", "metal", "dkEdge", "softEdge", "flat", "powder", "translucentPowder", "clear", "softmetal", "legacyMatte")
BEVELS = ("angle", "artDeco", "convex", "coolSlant", "cross", "divot", "hardEdge", "relaxedInset", "riblet", "slope", "softRound")
CAMERAS = {"isometric": '<a:camera prst="isometricTopUp"/>', "perspective": '<a:camera prst="perspectiveRelaxed"/>', "turned": '<a:camera prst="orthographicFront"><a:rot lat="0" lon="2400000" rev="1200000"/></a:camera>'}
STRAIGHT_ON = '<a:camera prst="orthographicFront"/>'


def scene(rig="threePt", way="t", camera=STRAIGHT_ON, turned=""):
    return f'<a:scene3d>{camera}<a:lightRig rig="{rig}" dir="{way}">{turned}</a:lightRig></a:scene3d>'


def solid(bevel="circle", material="", more="", size='w="63500" h="25400"', states=""):
    made = f' prstMaterial="{material}"' if material else ""
    return f'<a:sp3d{states}{made}><a:bevelT {size} prst="{bevel}"/>{more}</a:sp3d>'


def lit_by_themselves():
    """Shapes with a scene and a solid of their own."""

    def shaped(name, held, kind="columns", fill="", line=""):
        own = look(fill, line, held)
        plots = {"columns": lambda: kinds.columns(own, count=1), "pie": lambda: kinds.pie(own), "bubbles": lambda: kinds.bubbles(own, 1), "columns 3-D": lambda: kinds.columns_3d(own, count=1)}
        return case(kind, None, name, plots[kind]())

    out = [shaped(f"rig {rig} {way}", scene(rig, way) + solid()) for rig, way in RIGS]
    out.append(shaped("rig threePt t, turned", scene(turned='<a:rot lat="0" lon="0" rev="1200000"/>') + solid()))
    out += [shaped(f"material {name}", scene() + solid(material=name)) for name in MATERIALS]
    out += [shaped(f"bevel {name}", scene() + solid(name, size='w="101600" h="50800"')) for name in BEVELS]
    out += [shaped(f"camera {name}", scene(camera=camera) + solid()) for name, camera in CAMERAS.items()]
    deep = '<a:extrusionClr><a:srgbClr val="C00000"/></a:extrusionClr>'
    edged = '<a:contourClr><a:srgbClr val="00A000"/></a:contourClr>'
    out.append(shaped("extrusion", scene() + solid(more=deep, states=' extrusionH="152400"')))
    out.append(shaped("extrusion, isometric", scene(camera=CAMERAS["isometric"]) + solid(more=deep, states=' extrusionH="152400"')))
    out.append(shaped("contour", scene() + solid(more=edged, states=' contourW="25400"')))
    out.append(shaped("bottom bevel", scene() + '<a:sp3d><a:bevelB w="63500" h="25400"/></a:sp3d>'))
    out.append(shaped("scene alone", scene("harsh", "b")))
    out += [shaped(f"line, {name}", scene() + held, line=GREEN.replace("25400", "50800")) for name, held in (("circle", solid()), ("metal", solid(material="metal")))]
    out += [shaped(f"gradient, {name}", scene() + held, fill=gradient(90)) for name, held in (("circle", solid()), ("metal", solid(material="metal")))]
    for kind in ("pie", "bubbles"):
        out += [shaped(name, scene(*rig) + solid(**held), kind) for name, rig, held in (("circle", (), {}), ("metal, harsh", ("harsh", "b"), {"material": "metal"}), ("cross", (), {"bevel": "cross", "size": 'w="101600" h="50800"'}))]
        out.append(shaped("gradient", scene() + solid(), kind, gradient(90)))
        out.append(shaped("line", scene() + solid(), kind, "", GREEN.replace("25400", "50800")))
    return out + [shaped("circle", scene() + solid(), "columns 3-D")]


def split_off(count):
    """A pie of a pie of `count` points, the last three of them in the second."""
    values = (18, 24, 21, 5, 4, 3, 6, 2)[:count]
    names = tuple(f"Q{at + 1}" for at in range(count))
    six = kinds.series(0, (18, 24, 21, 5, 4, 3), "", names=("Q1", "Q2", "Q3", "Q4", "Q5", "Q6"))
    return kinds.of_pie().replace(six, kinds.series(0, values, "", names=names))


def left_over():
    """The chart space and the plot of the last row, the minor tick marks, the border of a plot and the slice that stands for
    the second pie."""
    out = [case(kind, style) for kind in ("columns", "stock", "pie", "lines", "areas", "columns 3-D") for style in (18, 42)]
    marked = KINDS["columns"]().replace('<c:minorTickMark val="none"/>', '<c:minorTickMark val="out"/>')
    out += [case("columns", style, "minor marks", marked) for style in (None, 34, 42)]
    out += [case("columns", None, "bordered plot", KINDS["columns"](), boxes={"plot": look(line=GREEN)})]
    return out + [case("pie of pie", style, f"{count} points", split_off(count)) for count in (5, 7, 8) for style in (None, 1, 3)]


C15 = "http://schemas.microsoft.com/office/drawing/2012/chart"
# How far the label of a column was moved, so that a line can lead to it.
LED_AWAY = (
    f'<c:dLbls>{kinds.MOVED.replace(chr(34) + "0.2" + chr(34), chr(34) + "-0.2" + chr(34)).format(shown=kinds.SHOWN)}{kinds.SHOWN}'
    f'<c:extLst><c:ext uri="{{CE6537A1-D6FC-4f65-9D91-7224C49458BB}}" xmlns:c15="{C15}"><c15:showLeaderLines val="1"/></c:ext></c:extLst></c:dLbls>'
)


def led(line):
    """A pie whose leader lines state `line`."""
    return kinds.pie(more=kinds.LED.replace("</c:dLbls>", f"<c:leaderLines>{look(line=line)}</c:leaderLines></c:dLbls>"))


def bare_widths():
    """Lines that state no width at all, 0, and the leader lines of slices and of columns."""
    none, unfilled = GREEN.replace('w="25400"', 'w="0"'), '<a:ln w="0"/>'
    out = []
    for name, line in (("green", none), ("unfilled", unfilled)):
        own = look(line=line)
        ruled = kinds.columns(count=1, deleted=False, grid=f"<c:majorGridlines>{own}</c:majorGridlines>").replace('<c:tickLblPos val="nextTo"/>', f'<c:tickLblPos val="nextTo"/>{own}')
        out.append(case("columns", None, f"axes of no width, {name}", ruled))
        out += [case("columns", style, f"border of no width, {name}", kinds.columns(own, count=1)) for style in (None, 10)]
        out.append(case("pie", None, f"border of no width, {name}", kinds.pie(own)))
        out.append(case("lines", None, f"line of no width, {name}", kinds.lines(own, count=1)))
        out.append(case("lines", None, f"marker of no width, {name}", kinds.lines(marker(own, "square", 20), count=1)))
    out += [case("columns", style, "led", kinds.columns(count=1, options=LED_AWAY)) for style in (None, 34, 42)]
    return out + [case("led pie", None, f"leader lines, {name}", led(line)) for name, line in (("hidden", "<a:ln><a:noFill/></a:ln>"), ("wide", '<a:ln w="25400"/>'), ("green", GREEN))]


def glazed():
    """Bevelled shapes whose fill shows what lies behind them, or is of more than one colour."""
    clear = '<a:solidFill><a:srgbClr val="4472C4"><a:alpha val="50000"/></a:srgbClr></a:solidFill>'
    blended = gradient(90).replace('"FF0000"/>', '"FF0000"><a:alpha val="50000"/></a:srgbClr>').replace('"0000FF"/>', '"0000FF"><a:alpha val="50000"/></a:srgbClr>')
    fills = {"clear": clear, "clear gradient": blended, "pattern": PATTERN, "picture": stretched(), "level gradient": gradient(0)}
    held = scene() + solid(size='w="101600" h="50800"')
    drawn = {"columns": lambda own: kinds.columns(own, count=1), "pie": kinds.pie, "areas": lambda own: kinds.areas(own, "", 1)}
    out = [case(kind, None, name, plot(look(fill, "", held))) for kind, plot in drawn.items() for name, fill in fills.items()]
    return out + [case(kind, None, "clear, bordered", drawn[kind](look(clear, GREEN.replace("25400", "50800"), held))) for kind in ("columns", "pie")]


DECKS = {
    **{name: (name, [case(kind, style) for kind in LINED for style in (None, 10, 34)]) for name in ("dashed", "doubled", "graded")},
    **{name: (name, [case(kind, style) for kind in LINED[:6] for style in (None, 10, 34)]) for name in ("hatched", "bare")},
    "modelled": ("told", lit_by_themselves()),
    "left": ("faint", left_over()),
    "bare-widths": ("told", bare_widths()),
    "glazed": ("told", glazed()),
    "centred": ("centred", [case(kind, style) for kind in ("lines", "scatter", "columns") for style in (None, 10)]),
    "turned-dark": ("dark", [negative("", style, "turned") for style in (None, 18, 42)]),
}
