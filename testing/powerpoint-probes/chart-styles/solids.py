"""What the slides about solid charts state: how a fill lies on their faces, their walls and their effects."""

import kinds
from cases import FRAME, GREEN, WIDE, case, gradient, look, small
from chart_parts import numbers, words
from themes import stretched

# Lines eight pixels apart each way, whose steps on a page tell how many pixels a fill was painted in.
GRID = '<a:pattFill prst="lgGrid"><a:fgClr><a:srgbClr val="C00000"/></a:fgClr><a:bgClr><a:srgbClr val="FFE0A0"/></a:bgClr></a:pattFill>'
LEVEL = '<c:view3D><c:rotX val="0"/><c:rotY val="0"/><c:rAngAx val="1"/></c:view3D>'
FILLS = {"grid": GRID, "gradient 30": gradient(30), "gradient 60": gradient(60), "circle": gradient(path="circle"), "rect": gradient(path="rect"), "tile": small(), "picture": stretched(inside=' l="10000" t="20000" r="30000" b="5000"')}


def scaled(fill):
    return fill.replace('scaled="0"', 'scaled="1"')


def steps(count, own, shape="box"):
    """Solid columns that fill the plot from side to side, each higher than the one before it."""
    names = tuple(f"N{at}" for at in range(count))
    values = tuple(round(40 * (at + 1) / count, 3) for at in range(count))
    held = (
        f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$B$1", ("S1",))}</c:tx>{own}<c:invertIfNegative val="0"/>'
        f'<c:cat>{words(f"Sheet1!$A$2:$A${count + 1}", names)}</c:cat><c:val>{numbers(f"Sheet1!$B$2:$B${count + 1}", values)}</c:val></c:ser>'
    )
    return f'<c:bar3DChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{held}<c:gapWidth val="0"/><c:shape val="{shape}"/>{kinds.IDS}<c:axId val="0"/></c:bar3DChart>{kinds.across_and_up()}'


def level(count, name, fill, frame=WIDE):
    return case("columns 3-D", own=f"{count} level, {name}", plot=steps(count, look(fill)), frame=frame, seen=LEVEL)


def surfaced(fill):
    """A surface whose bands state `fill`."""
    bands = "".join(f'<c:bandFmt><c:idx val="{at}"/>{look(fill)}</c:bandFmt>' for at in range(8))
    return kinds.surface().replace("<c:bandFmts/>", f"<c:bandFmts>{bands}</c:bandFmts>")


def walled(own, thick):
    """What the floor and the walls of a solid chart state: `own`, on slabs `thick` percent thick."""
    return "".join(f'<c:{part}><c:thickness val="{thick}"/>{own}</c:{part}>' for part in ("floor", "sideWall", "backWall"))


AURAS = {
    "glow": '<a:glow rad="101600"><a:srgbClr val="00A000"/></a:glow>',
    "inner shadow": '<a:innerShdw blurRad="63500" dist="50800" dir="2700000"><a:srgbClr val="00A000"/></a:innerShdw>',
    "shadow": '<a:outerShdw blurRad="0" dist="50800" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="800080"/></a:outerShdw>',
    "blurred shadow": '<a:outerShdw blurRad="101600" dist="50800" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="800080"/></a:outerShdw>',
    "reflection": '<a:reflection blurRad="0" stA="50000" endPos="50000" dist="0" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>',
    "soft edge": '<a:softEdge rad="63500"/>',
}
BEVEL = '<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT w="63500" h="63500"/></a:sp3d>'


def laid():
    """Fills on fronts of many sizes, on the faces of the other solids, on turned ones, on bands and on walls."""
    out = [level(count, "grid", GRID) for count in (1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 16, 20)]
    out += [level(4, name, fill) for name, fill in FILLS.items() if name != "grid"]
    out += [level(4, "gradient 30, scaled", scaled(FILLS["gradient 30"])), level(4, "grid", GRID, FRAME), level(8, "gradient 30", FILLS["gradient 30"])]
    turned = (30, 40, 30)
    out += [case("columns 3-D", own=f"turned, {name}", plot=steps(3, look(fill)), frame=WIDE, view=turned) for name, fill in FILLS.items()]
    out += [case("pie 3-D", own=name, plot=kinds.pie_3d(look(fill)), frame=WIDE) for name, fill in FILLS.items()]
    out += [case("areas 3-D", own=name, plot=kinds.areas_3d({0: look(fill)}), frame=WIDE) for name, fill in FILLS.items()]
    out += [case("surface", own=name, plot=surfaced(fill), frame=WIDE) for name, fill in FILLS.items()]
    out += [case("columns 3-D", own=f"{shape}, {name}", plot=steps(3, look(FILLS[name]), shape), frame=WIDE) for shape in ("cylinder", "cone", "pyramid") for name in ("grid", "gradient 30", "picture")]
    out += [case("columns 3-D", own=f"walls {thick}, {name}", plot=steps(3, ""), frame=WIDE, walls=walled(look(FILLS[name], GREEN), thick)) for thick in (0, 10) for name in ("grid", "gradient 30", "tile")]
    return out


def stood():
    """Effects, borders and bevels of solids."""
    out = [case(kind, own=name, plot=draw(look(effects=f"<a:effectLst>{form}</a:effectLst>")), frame=WIDE) for kind, draw in (("columns 3-D", lambda own: steps(3, own)), ("pie 3-D", kinds.pie_3d)) for name, form in AURAS.items()]
    pale = '<a:solidFill><a:srgbClr val="4472C4"><a:alpha val="50000"/></a:srgbClr></a:solidFill>'
    out += [case("columns 3-D", own="shadow under a pale fill", plot=steps(3, look(pale, effects=f'<a:effectLst>{AURAS["shadow"]}</a:effectLst>')), frame=WIDE)]
    out += [case(kind, own="edged", plot=draw(look(line=GREEN)), frame=WIDE) for kind, draw in (("columns 3-D", lambda own: steps(3, own)), ("columns 3-D", lambda own: steps(3, own, "cylinder")), ("columns 3-D", lambda own: steps(3, own, "cone")), ("pie 3-D", kinds.pie_3d), ("areas 3-D", kinds.areas_3d))]
    out += [case(kind, own="edged, pale", plot=draw(look(pale, GREEN)), frame=WIDE) for kind, draw in (("columns 3-D", lambda own: steps(3, own)), ("pie 3-D", kinds.pie_3d), ("areas 3-D", kinds.areas_3d))]
    out += [case(kind, own="bevelled", plot=draw(look(effects=BEVEL)), frame=WIDE) for kind, draw in (("columns 3-D", lambda own: steps(3, own)), ("columns 3-D", lambda own: steps(3, own, "cylinder")), ("pie 3-D", kinds.pie_3d), ("areas 3-D", kinds.areas_3d))]
    return out


DECKS = {"laid": ("told", laid()), "stood": ("told", stood())}
