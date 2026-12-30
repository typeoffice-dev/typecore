"""The themes of the decks. The three fill, line and effect styles of each can be told apart in what is drawn: by their
opacity and width (`TOLD`), by the colour and side of their shadows (`SHADOWED`), or by a picture (`PICTURED`)."""

import re
import zipfile

SCHEMES = "http://schemas.openxmlformats.org/drawingml/2006/main"
RELATIONS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
THEME, MASTER = "ppt/theme/theme1.xml", "ppt/slideMasters/slideMaster1.xml"
ACCENTS = ("4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47")
DARK, LIGHT = "1F2A44", "FFF8E8"


def colours(accents=ACCENTS, dark=DARK, light=LIGHT):
    slots = "".join(f'<a:accent{i + 1}><a:srgbClr val="{c}"/></a:accent{i + 1}>' for i, c in enumerate(accents))
    return (
        f'<a:clrScheme name="Told"><a:dk1><a:srgbClr val="{dark}"/></a:dk1><a:lt1><a:srgbClr val="{light}"/></a:lt1><a:dk2><a:srgbClr val="7A1F5C"/></a:dk2>'
        f'<a:lt2><a:srgbClr val="C8F0D8"/></a:lt2>{slots}<a:hlink><a:srgbClr val="0000FF"/></a:hlink><a:folHlink><a:srgbClr val="800080"/></a:folHlink></a:clrScheme>'
    )


def held(alpha):
    return f'<a:schemeClr val="phClr"><a:alpha val="{alpha * 1000}"/></a:schemeClr>' if alpha < 100 else '<a:schemeClr val="phClr"/>'


def solid(alpha):
    return f"<a:solidFill>{held(alpha)}</a:solidFill>"


def lines(widths=(0.5, 0.8, 1.1), alphas=(100, 90, 70)):
    return "".join(f'<a:ln w="{round(w * 12700)}" cap="flat" cmpd="sng" algn="ctr">{solid(a)}<a:prstDash val="solid"/></a:ln>' for w, a in zip(widths, alphas))


def shadow(rgb, way):
    return f'<a:effectStyle><a:effectLst><a:outerShdw blurRad="0" dist="50800" dir="{way * 60000}" algn="ctr" rotWithShape="0"><a:srgbClr val="{rgb}"/></a:outerShdw></a:effectLst></a:effectStyle>'


PLAIN = "<a:effectStyle><a:effectLst/></a:effectStyle>" * 3
SHADOWS = shadow("FF0000", 45) + shadow("00B000", 135) + shadow("0000FF", 225)


def tiled(rid="rId1", tx=0, ty=0, sx=100, sy=100, flip="none", algn="tl", turns=1):
    return f'<a:blipFill rotWithShape="{turns}"><a:blip r:embed="{rid}"/><a:tile tx="{round(tx * 12700)}" ty="{round(ty * 12700)}" sx="{sx * 1000}" sy="{sy * 1000}" flip="{flip}" algn="{algn}"/></a:blipFill>'


def stretched(rid="rId1", inside="", crop=""):
    return f'<a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"/>{crop}<a:stretch><a:fillRect{inside}/></a:stretch></a:blipFill>'


TONED = '<a:blipFill rotWithShape="1"><a:blip r:embed="rId1"><a:duotone><a:prstClr val="black"/><a:schemeClr val="phClr"/></a:duotone></a:blip><a:stretch><a:fillRect/></a:stretch></a:blipFill>'


def formats(fills, line_styles, effects):
    return (
        f'<a:fmtScheme name="Told"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{line_styles}</a:lnStyleLst>'
        f"<a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{solid(100) * 3}</a:bgFillStyleLst></a:fmtScheme>"
    )


TOLD = formats(solid(100) + solid(80) + solid(60), lines(), PLAIN)
FAINT = formats(solid(90) + solid(80) + solid(60), lines(alphas=(95, 90, 70)), PLAIN)
SHADOWED = formats(solid(100) + solid(80) + solid(60), lines(), SHADOWS)
PICTURED = formats(solid(100) + tiled() + TONED, lines(), PLAIN)


def ruled_by(first):
    """The formats of `TOLD` with the line `first` in the place of the first line style."""
    return formats(solid(100) + solid(80) + solid(60), first + lines().split("</a:ln>", 1)[1], PLAIN)


# First line styles that state more than a colour and a width, or less: a dash with its ends and its corners, two lines inside
# the outline of a shape, a gradient, as wide as a line that states no width, a pattern, and no line.
DASHED = ruled_by(f'<a:ln w="12700" cap="rnd" cmpd="sng" algn="ctr">{solid(100)}<a:prstDash val="dash"/><a:bevel/></a:ln>')
DOUBLED = ruled_by(f'<a:ln w="38100" cap="flat" cmpd="dbl" algn="in">{solid(100)}<a:prstDash val="solid"/><a:miter lim="800000"/></a:ln>')
CENTRED = ruled_by(f'<a:ln w="38100" cap="flat" cmpd="dbl" algn="ctr">{solid(100)}<a:prstDash val="solid"/></a:ln>')
GRADED = ruled_by(
    f'<a:ln><a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0">{held(100)}</a:gs><a:gs pos="100000"><a:srgbClr val="00C000"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill></a:ln>'
)
HATCHED = ruled_by('<a:ln w="38100"><a:pattFill prst="wdDnDiag"><a:fgClr><a:schemeClr val="phClr"/></a:fgClr><a:bgClr><a:srgbClr val="FFE0A0"/></a:bgClr></a:pattFill></a:ln>')
BARE = ruled_by('<a:ln w="12700"><a:noFill/></a:ln>')


def replaced(base, *parts, dark_map=False, own=None):
    """The parts of the base deck written anew: its theme with `parts` in the place of its own, or the theme part `own`,
    and with `dark_map` its master, whose background is dark and whose text is light."""
    held = zipfile.ZipFile(base)
    theme = own or held.read(THEME).decode()
    if "xmlns:r=" not in theme.split("<a:themeElements", 1)[0]:
        theme = theme.replace("<a:theme ", f'<a:theme xmlns:r="{RELATIONS}" ', 1)
    for part in parts:
        tag = re.match(r"<(a:\w+)", part).group(1)
        theme, count = re.subn(rf"<{tag}[ >].*?</{tag}>", lambda _: part, theme, count=1, flags=re.S)
        if count != 1:
            raise SystemExit(f"the theme of the base deck holds no {tag}")
    out = {THEME: theme.encode()}
    if dark_map:
        master = held.read(MASTER).decode()
        turned, count = re.subn(r'bg1="lt1" tx1="dk1"', 'bg1="dk1" tx1="lt1"', master)
        if count != 1:
            raise SystemExit("the colour map of the base deck's master is another")
        out[MASTER] = turned.encode()
    return out
