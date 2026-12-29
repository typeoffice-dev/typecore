"""The elements the charts of this probe are written from: their colours, values and names, the fills and
lines of a shape, the references with their caches, a trendline, and the axes, all of them deleted."""

CATEGORIES = ("Q1", "Q2", "Q3", "Q4")
COLOURS = ("4472C4", "ED7D31", "70AD47") + tuple(f"{0x10 + 0xC * i:02X}{0xF0 - 0xA * i:02X}40" for i in range(17))
VALUES = ((18, 24, 21, 30), (12, 9, 15, 11), (6, 8, 5, 9))
# What a line states where it does not state all of its width, its colour and its dash.
PARTS = {"width": ' w="38100">', "colour": '><a:solidFill><a:srgbClr val="70AD47"/></a:solidFill>', "dash": '><a:prstDash val="sysDash"/>'}


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def filled(rgb):
    return f"<c:spPr>{solid(rgb)}</c:spPr>"


def points(values):
    return f'<c:ptCount val="{len(values)}"/>' + "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))


def words(ref, values):
    return f"<c:strRef><c:f>{ref}</c:f><c:strCache>{points(values)}</c:strCache></c:strRef>"


def numbers(ref, values):
    return f"<c:numRef><c:f>{ref}</c:f><c:numCache><c:formatCode>General</c:formatCode>{points(values)}</c:numCache></c:numRef>"


def stroke(rgb, width, dash):
    custom = '<a:custDash><a:ds d="300000" sp="100000"/></a:custDash>'
    pattern = custom if dash == "custom" else f'<a:prstDash val="{dash}"/>' if dash else ""
    return f'<a:ln w="{round(width * 12700)}">{solid(rgb)}{pattern}</a:ln>'


def trendline(width=1.5, dash=None, curve="linear", period=None):
    line = f"<a:ln{PARTS[dash]}</a:ln>" if width == "part" else stroke(COLOURS[2], width, dash) if width else ""
    look = f"<c:spPr>{line}</c:spPr>" if line else ""
    how = '<c:order val="2"/>' if curve == "poly" else f'<c:period val="{period}"/>' if period else ""
    return f'<c:trendline>{look}<c:trendlineType val="{curve}"/>{how}<c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>'


AXIS_IDS = '<c:axId val="1"/><c:axId val="2"/>'
AXES = (
    '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/>'
    '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/>'
    '<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
    '<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
    '<c:delete val="1"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/>'
    '<c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/>'
    '<c:crossBetween val="between"/></c:valAx>'
)
# The axis of a solid chart into the depth.
DEPTH = (
    '<c:serAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/>'
    '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:serAx>'
)
SMOOTH, INVERT = '<c:smooth val="0"/>', '<c:invertIfNegative val="0"/>'


def crossed_axes():
    """Two value axes, one across and one up."""
    up = AXES[AXES.index("<c:valAx>") :]
    across = up.replace('<c:axId val="2"/>', '<c:axId val="1"/>').replace('<c:crossAx val="1"/>', '<c:crossAx val="2"/>')
    return across.replace('<c:axPos val="l"/>', '<c:axPos val="b"/>').replace('<c:max val="40"/>', '<c:max val="5"/>') + up
