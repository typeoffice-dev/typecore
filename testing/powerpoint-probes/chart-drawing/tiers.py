"""Categories of several levels beside horizontal bars and over columns: how wide each column of names is and where the
names and the lines between their groups stand."""

from chart_parts import numbers, solid, words
from layers import WIDE
from pairs import BETWEEN, GENERAL, axis_title, limits

VALUES = (19, 24, 9, 18, 25, 6)
LEAVES = {
    "short": ("Q1", "Q2", "Q3", "Q4", "Q5", "Q6"),
    "goods": ("Dresses", "Tops", "Boots", "Flats", "Bags", "Belts"),
    "long names": ("Dresses for the summer season", "Tops", "Boots and rubber overshoes", "Flats", "Bags of leather or cloth", "Belts"),
    "one long name": ("Dresses", "Incomprehensibilities of the internationalization", "Boots", "Flats", "Bags", "Belts"),
    "Korean names": ("원피스", "윗옷", "장화", "단화", "가방", "허리띠"),
}
GROUPS = {
    "goods": ((0, "Clothing"), (2, "Shoes"), (4, "Accessories")),
    "uneven": ((0, "Clothing"), (1, "Shoes"), (4, "Accessories")),
    "words": ((0, "Clothing for the summer season"), (2, "Shoes and other footwear"), (4, "Accessories and all the rest")),
    "one word": ((0, "Clothing"), (2, "Internationalizations"), (4, "Accessories")),
    "Korean groups": ((0, "의류"), (2, "신발"), (4, "장신구")),
}
TOP = ((0, "Women"), (4, "Everyone"))


def case(kind, *states, frame=WIDE, size=18, face="Calibri"):
    return {"kind": f"tiers {kind}", "size": size, "face": face, "frame": list(frame), "states": list(states), "drawn": True}


CASES = (
    [case("bars", size=size) for size in (8, 9, 10, 12, 14, 18, 24, 32)]
    + [case("bars", face=face) for face in ("Arial", "Times New Roman", "Verdana", "Malgun Gothic")]
    + [case("bars", "three", size=size) for size in (10, 18)]
    + [case("bars", more, size=size) for more in ("words", "one word", "uneven", "long names", "one long name") for size in (10, 18)]
    + [case("bars", more) for more in ("right", "high", "low", "reversed values", "reversed names", "title", "offset 0", "offset 300")]
    + [case("bars", "three", more) for more in ("right", "title", "offset 300")]
    + [case("bars", f"turn {turn}") for turn in (0, 90, -90, 45, -45)]
    + [case("bars", f"marks {mark}") for mark in ("out", "in", "cross")]
    + [case("bars", "marks out", "skip 2"), case("bars", "Korean groups"), case("bars", "Korean names"), case("bars", "flat"), case("bars", "flat", "three")]
    + [case("bars", "words", frame=(36, 36, 300, 200)), case("bars", "legend l"), case("bars", "short", size=10)]
    + [case("columns", way, size=size) for way in ("right", "high") for size in (10, 18)]
    + [case("columns", "three", "right"), case("columns", "right", "title"), case("columns", "right", "offset 300"), case("columns", "right", "marks out")]
    + [case("columns", more, size=size) for more in ("words", "one word", "long names") for size in (10, 18)]
    + [case("columns", "turn -90"), case("columns", "turn 45")]
)


def levels(names, *groups):
    """A cache of several levels, the innermost first."""
    held = [tuple(enumerate(names)), *groups]
    body = "".join("<c:lvl>" + "".join(f'<c:pt idx="{at}"><c:v>{text}</c:v></c:pt>' for at, text in level) + "</c:lvl>" for level in held)
    last = "ABC"[len(held) - 1]
    return f'<c:multiLvlStrRef><c:f>Sheet1!$A$2:${last}$7</c:f><c:multiLvlStrCache><c:ptCount val="{len(names)}"/>{body}</c:multiLvlStrCache></c:multiLvlStrRef>'


def chart(stated):
    kind, states = stated["kind"].split()[1], stated["states"]
    names = next((held for name, held in LEAVES.items() if name in states), LEAVES["goods"])
    groups = next((held for name, held in GROUPS.items() if name in states), GROUPS["goods"])
    held = levels(names, groups, TOP) if "three" in states else levels(names, groups)
    bars = kind == "bars"
    foot, side = ("l", "b") if bars else ("b", "l")
    marks = next((state.split()[1] for state in states if state.startswith("marks ")), "none")
    turn = next((state.split()[1] for state in states if state.startswith("turn ")), None)
    offset = next((state.split()[1] for state in states if state.startswith("offset ")), "100")
    skip = '<c:tickMarkSkip val="2"/>' if "skip 2" in states else ""
    text = ""
    if turn is not None:
        text = f'<c:txPr><a:bodyPr rot="{int(turn) * 60000}" vert="horz"/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
    where = "high" if "high" in states else "low" if "low" in states else "nextTo"
    category = (
        f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="{"maxMin" if "reversed names" in states else "minMax"}"/></c:scaling><c:delete val="0"/><c:axPos val="{foot}"/>'
        f'{axis_title("Second") if "title" in states else ""}<c:majorTickMark val="{marks}"/><c:minorTickMark val="none"/><c:tickLblPos val="{where}"/>'
        f'<c:spPr><a:ln w="12700">{solid("7030A0")}</a:ln></c:spPr>{text}<c:crossAx val="2"/><c:crosses val="{"max" if "right" in states else "autoZero"}"/>'
        f'<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="{offset}"/>{skip}<c:noMultiLvlLbl val="{int("flat" in states)}"/></c:catAx>'
    )
    value = (
        f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="{"maxMin" if "reversed values" in states else "minMax"}"/>{limits(0, 40)}</c:scaling><c:delete val="0"/><c:axPos val="{side}"/>'
        f'{GENERAL}<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/>{BETWEEN}</c:valAx>'
    )
    look = f"<c:spPr>{solid('4472C4')}</c:spPr>"
    series = f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{words("Sheet1!$D$1", ("S1",))}</c:tx>{look}<c:invertIfNegative val="0"/><c:cat>{held}</c:cat><c:val>{numbers("Sheet1!$D$2:$D$7", VALUES)}</c:val></c:ser>'
    return f'<c:barChart><c:barDir val="{"bar" if bars else "col"}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}<c:gapWidth val="100"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{category}{value}'
