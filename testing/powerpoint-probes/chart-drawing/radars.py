"""The radar charts of the deck: what draws their rings and spokes, where the names of their categories and
the labels of their value axis stand, and how large the room these leave makes them."""

from functools import lru_cache
from itertools import combinations_with_replacement

from chart_parts import SMOOTH, numbers, solid, stroke, words

NAMES = ("North", "South", "East", "West", "Central", "Overseas", "Online", "Partners", "Retail", "Export", "Direct", "Agents")
LONG = ("Northern region", "Southern region", "East", "Western region and islands", "Central", "Overseas territories")
SHORT = ("Q1", "Q2", "Q3", "Q4")
VALUES = (18, 24, 21, 30, 12, 27, 15, 9, 22, 28, 17, 25)
WIDE, NARROW, FLAT, LARGE, SMALL = (36, 36, 648, 333), (36, 36, 324, 333), (36, 36, 480, 200), (0, 0, 720, 405), (36, 36, 200, 160)
TALL = (36, 36, 160, 333)
# A colour for each line an axis of a radar may state.
LINES = {"cat line": "FF0000", "cat grid": "00B050", "val line": "0070C0", "val grid": "7F7F7F", "val minor": "FFC000"}


def case(names=SHORT, size=18, frame=WIDE, style="marker", values=None, states=(), scale=(0, 40, 10), **more):
    """What one slide states: `states` names what its axes state."""
    held = {"kind": "radar", "names": list(names), "size": size, "frame": list(frame), "style": style}
    held["values"] = [list(row) for row in (values or (VALUES[: len(names)],))]
    return {**held, "states": list(states), "scale": list(scale) if scale else None, **more}


def read_whole(stated):
    """`stated` with "drawn" where a slide is there for its rings, spokes and series, not for the names round them alone."""
    plain = case(stated["names"], states=("val grid",))
    return {**stated, "drawn": True} if any(stated[key] != plain[key] for key in ("states", "scale", "style", "values")) else stated


COLOURED = tuple(LINES)
FRAMES = (WIDE, NARROW, FLAT, LARGE, SMALL)
# The advances of some of Calibri's letters and of its space, in 2048ths of the size.
ADVANCES = {"n": 1076, "o": 1080, "m": 1636, "i": 470, "r": 714, "s": 801, "c": 866, "a": 981, "e": 1019, "w": 1464}
SPACE = 463
HANGUL = "북부지역과섬들모두함께"
KOREAN = ("북부 지역과 섬들", "남부", "동부 지역", "서부")
STACKED = "&#10;".join("ABCDEF")


@lru_cache(None)
def word(width, size):
    """A word as wide as `width` pt at `size` pt, a run of n that at most three other letters end."""
    units, best = width / size * 2048, None
    for count in range(4):
        for tail in combinations_with_replacement(ADVANCES, count):
            rest = units - sum(ADVANCES[letter] for letter in tail)
            run = max(round(rest / ADVANCES["n"]), 0)
            off = abs(rest - run * ADVANCES["n"])
            if best is None or off < best[0] - 1e-9:
                best = (off, "n" * run + "".join(tail))
    return best[1]


def pair(width, size):
    """Two words that make one line `width` pt wide."""
    first = word(0.4 * width, size)
    taken = (sum(ADVANCES[letter] for letter in first) + SPACE) * size / 2048
    return f"{first} {word(width - taken, size)}"


def quarter(frame):
    """A quarter of the width a chart alone in its frame leaves its plot area."""
    return (frame[2] - 22) / 4


def column(frame, size, count=10):
    """A name of `count` words of which a quarter of the plot's width holds one a line."""
    return " ".join([word(0.7 * quarter(frame), size)] * count)


def reaching(most):
    """Four values, the greatest `most`."""
    return (tuple(round(most * share, 2) for share in (1, 0.6, 0.5, 0.8)),)


# How far past a quarter of the plot's width the names of one chart reach, pt.
PAST = (-3, -2, -1, -0.4, 0.4, 1, 2, 3)
# The greatest values of charts whose scale is automatic, by what else they state.
GREATEST = (
    ({}, (4, 5, 6, 7, 8)),
    ({"names": LONG[:4], "frame": NARROW}, (3, 4, 5, 6, 7)),
    ({"size": 10}, (8, 9, 10)),
    ({"frame": FLAT}, (2, 3, 4)),
    ({"size": 10, "frame": SMALL}, (3, 4, 5, 6)),
    ({"size": 28}, (2, 3, 4)),
    ({"size": 40}, (2, 3)),
    ({"size": 14}, (7, 8, 9)),
    ({"frame": LARGE}, (6, 7, 8, 9)),
    ({"size": 28, "val_size": 10}, (8, 9, 10)),
    ({"size": 10, "val_size": 28}, (3, 4, 5)),
)
CASES = tuple(
    read_whole(stated)
    for stated in
    # What each line draws, together and alone, and where none is stated.
    [case(states=states) for states in ((), ("plain val grid",), ("plain cat grid",), COLOURED)]
    + [case(states=(line,)) for line in LINES]
    + [case(states=("cat hidden", *states)) for states in (("val grid",), ("val line",), ("val grid", "val line", "cat line"))]
    + [case(states=("val hidden", *states)) for states in (("val grid",), ("val line",), ("cat line",), ("val grid", "val line", "cat line"))]
    + [case(states=("cat hidden", "val hidden", "val grid", "val line"))]
    + [case(states=("val grid", "val line", f"val ticks {ticks}")) for ticks in ("in", "out", "cross")]
    + [case(states=("val grid", "cat line", f"cat ticks {ticks}")) for ticks in ("out", "cross")]
    + [case(states=("val grid", "val line", "val minor", "val minor ticks out"), scale=(0, 40, 10, 5))]
    + [case(states=("val grid", f"{axis} labels {place}")) for axis in ("val", "cat") for place in ("low", "high", "none")]
    # The room the names and the labels leave, by their size, by the frame and by how many names there are.
    + [case(size=size, frame=frame, states=("val grid",)) for frame in (WIDE, NARROW, FLAT, LARGE, SMALL) for size in (8, 12, 18, 28, 40)]
    + [case(names=NAMES[:count], size=size, frame=frame, states=("val grid",)) for count in (3, 5, 6, 7, 8, 12) for size, frame in ((10, WIDE), (18, WIDE), (18, NARROW), (18, FLAT))]
    + [case(names=LONG[:count], size=size, frame=frame, states=("val grid",)) for count in (3, 4, 5, 6) for size, frame in ((12, WIDE), (18, WIDE), (18, NARROW), (12, SMALL))]
    + [case(names=NAMES[:5], size=size, frame=WIDE, states=("val grid", "val hidden")) for size in (10, 18, 28)]
    + [case(names=NAMES[:5], size=size, frame=WIDE, states=("val grid", "cat hidden")) for size in (10, 18, 28)]
    + [case(names=("", "", "", ""), states=("val grid",)), case(names=("A", "", "C", ""), states=("val grid",))]
    + [case(names=("Two&#10;lines", "One", "Two&#10;lines", "One"), states=("val grid",))]
    + [case(names=NAMES[:5], face="Arial", size=size, states=("val grid",)) for size in (12, 24)]
    + [case(names=("북부 지역", "남부", "동부", "서부"), face="Malgun Gothic", states=("val grid",))]
    # The size of the names apart from the labels'.
    + [case(names=NAMES[:5], size=size, val_size=other, states=("val grid",)) for size, other in ((10, 28), (28, 10))]
    # The scale: the automatic one, one with a least value, values under it, a smallest value under zero, turned round.
    + [case(states=("val grid",), scale=None, values=values) for values in (None, ((0.3, 0.7, 0.5, 0.9),), ((1800, 2400, 2100, 3000),), ((-5, 10, 20, 30),), ((104, 108, 110, 109),))]
    + [case(states=("val grid",), scale=(10, 40, 10)), case(states=("val grid",), scale=(20, 40, 5)), case(states=("val grid",), scale=(0, 25, 5))]
    + [case(states=("val grid", "turned")), case(states=("val grid", "cat turned")), case(states=("val grid", "log"), scale=(1, 100, 10))]
    + [case(states=("val grid", "format"), scale=(0, 40, 10)), case(states=("val grid",), scale=(0, 40, 20)), case(states=("val grid",), scale=(0, 35, 10))]
    # What stands over what, blanks, several series, filled ones, and what else takes room of the frame.
    + [case(style=style, values=(VALUES[:4], (12, 9, 15, 11)), states=("val grid", "val line")) for style in ("standard", "marker", "filled")]
    + [case(style="filled", states=("val grid", "cat grid", "val line", "cat line"))]
    + [case(values=((18, None, 21, 30),), states=("val grid",)), case(values=((18, 24, 21, 30, 12),), states=("val grid",))]
    + [case(names=NAMES[:5], states=("val grid", *more)) for more in (("title",), ("legend r",), ("legend b",), ("title", "legend b"), ("inner box",), ("outer box",))]
    + [case(names=("A",), states=("val grid",)), case(names=("A", "B"), states=("val grid",))]
    + [case(names=NAMES[:5], states=("val grid", "labels", *more)) for more in ((), ("cat hidden", "val hidden"))]
    + [case(names=NAMES[:5], states=("val grid", f"{axis} turn {turn}")) for axis, turn in (("cat", 45), ("val", 45), ("cat", 90))]
    # How wide a line of a name is, alone in the frame, beside a legend and in stated boxes.
    + [case(names=[pair(quarter(frame) + past, size) for past in PAST], size=size, frame=frame, states=("val grid",)) for frame in FRAMES for size in (10, 18)]
    + [case(names=[pair(width, 18) for width in widths], states=("val grid", state)) for state, widths in (("legend r", (125, 130, 134, 137, 140, 144, 150, 157)), ("inner box", (70, 78, 84, 95, 120, 140, 153, 160)), ("outer box", (70, 78, 84, 95, 120, 140, 153, 160)))]
    # How many lines a name takes, by where it stands, how many names there are, the frame and the size.
    + [case(names=[column(frame, size)] * count, size=size, frame=frame, states=("val grid",)) for frame in FRAMES for size in (10, 18) for count in (2, 3, 4, 5, 6, 7, 8, 10, 12)]
    + [case(names=[column(frame, size) if at == long else "Q" for at in range(count)], size=size, frame=frame, states=("val grid",)) for frame, size in ((WIDE, 18), (NARROW, 18), (SMALL, 10)) for count in (4, 6) for long in (0, 1, count // 2)]
    # Words wider than a line, names of one syllable block after the other, stated breaks and turned names.
    + [case(names=["n" * 40] * count, size=size, frame=frame, states=("val grid",)) for frame, size in ((WIDE, 18), (NARROW, 18), (SMALL, 10)) for count in (3, 4, 6)]
    + [case(names=[f"{word(1.06 * quarter(SMALL), 10)} nn"] * count, size=10, frame=SMALL, states=("val grid",)) for count in (3, 4, 6)]
    + [case(names=[HANGUL] * count, face="Malgun Gothic", frame=frame, states=("val grid",)) for frame in (WIDE, NARROW) for count in (4, 6)]
    + [case(names=["&#10;".join("ABCDEFG"[:lines]) if at == long else "Q" for at in range(4)], states=("val grid",)) for lines, long in ((3, 0), (4, 0), (6, 0), (3, 2), (6, 2), (6, 1))]
    + [case(names=LONG[:4], states=("val grid", f"cat turn {turn}")) for turn in (45, -45, 90)]
    # The automatic scale: how many steps it takes, and where it begins.
    + [case(states=("val grid",), scale=None, values=reaching(most), **more) for more, reach in GREATEST for most in reach]
    + [case(states=("val grid", "cat hidden"), scale=None, values=reaching(most)) for most in (6, 7, 8)]
    + [case(states=("val grid",), scale=None, values=(row,)) for row in ((250, 260, 280, 290), (240, 260, 280, 290), (95, 97, 99, 100), (-5, -10, -20, -30), (-10, 10, 20, 30), (-3, 10, 20, 29))]
    # Spokes where the value axis is hidden or states that it has no line.
    + [case(states=states) for states in (("cat grid", "val hidden"), ("cat grid", "val no line"), ("cat grid", "cat hidden"), ("val grid", "val no line"))]
    # What the axes of other charts have: titles, a unit, names of two levels and names left out.
    + [case(states=("val grid", *more)) for more in (("cat title",), ("val title",), ("cat title", "val title"), ("unit",))]
    + [case(names=NAMES[:count], over=over, states=("val grid", *more)) for count, over in ((4, ("2024", "2025")), (6, ("2024", "2025", "2026"))) for more in ((), ("one level",))]
    + [case(names=NAMES[:count], states=("val grid", f"cat skip {step}")) for count, step in ((6, 2), (6, 4), (12, 3))]
    # Points the scale does not reach, with their labels and filled, and a series that ends before its categories do.
    + [case(states=("val grid", "labels"), scale=scale) for scale in ((0, 25, 5), (20, 40, 5))]
    + [case(style="filled", states=("val grid",), scale=scale) for scale in ((0, 25, 5), (20, 40, 5))]
    + [case(names=NAMES[:5], values=((18, 24, 21),), style=style, states=("val grid",)) for style in ("marker", "filled")]
    + [case(values=((10, 24, 21, 30),), states=("val grid", "labels"), scale=(20, 25, 1))]
    + [case(names=NAMES[:5], style=style, values=(VALUES[:5], (12, 9, 15, 11, 20)), states=("val grid", "labels")) for style in ("filled", "standard")]
    # How much of the radius the names take at most, by the sizes of the names and of the labels.
    + [case(size=40, val_size=10, frame=frame, states=("val grid",)) for frame in (FLAT, SMALL)]
    + [case(size=40, frame=frame, states=("val grid", "val hidden")) for frame in (FLAT, SMALL)]
    + [case(names=[STACKED] * 4, size=size, val_size=other, frame=frame, states=("val grid",)) for size, other, frame in ((10, 40, FLAT), (10, 28, FLAT), (28, 10, WIDE), (20, 20, WIDE), (21, 21, WIDE), (12, 12, SMALL))]
    # Frames higher than wide.
    + [case(frame=TALL, states=("val grid", *more)) for more in ((), ("cat hidden",), ("val hidden",), ("cat hidden", "val hidden"))]
    + [case(frame=TALL, states=("val grid", "cat hidden"), scale=(0, 4000, 1000), values=((1800, 2400, 2100, 3000),))]
    + [case(frame=TALL, states=("val grid", *more), scale=None, values=reaching(most)) for more in ((), ("cat hidden",)) for most in (2, 3, 4, 5, 6)]
    + [case(states=("val grid", "val hidden"), scale=None, values=reaching(most)) for most in (6, 7, 8)]
    # Names beside a stated inner box.
    + [case(names=[pair(width, 18)] * count, states=("val grid", "inner box")) for count, widths in ((8, (60, 100, 130, 144, 160, 200, 260)), (4, (100, 160, 220))) for width in widths]
    # Turned names that are long, and more of them.
    + [case(names=LONG[:4], states=("val grid", f"cat turn {turn}")) for turn in (10, 30, 75, -90)]
    + [case(names=["n" * 20] * 4, states=("val grid", f"cat turn {turn}")) for turn in (45, 90)]
    + [case(names=(LONG + LONG)[:8], states=("val grid", f"cat turn {turn}")) for turn in (45, 90)]
    # A unit's label, by its size, the names and the frame.
    + [case(states=("val grid", "unit"), **more) for more in ({"size": 10}, {"size": 28}, {"names": LONG[:4]}, {"frame": NARROW}, {"frame": FLAT})]
    + [case(states=("val grid", "unit", "unit unnamed"))]
    # Categories without names, very many of them, very many labels, and names further off.
    + [case(states=("val grid", "no names"))]
    + [case(names=[f"N{at + 1}" for at in range(count)], values=((VALUES * 9)[:count],), size=size, states=("val grid",)) for count, size in ((36, 10), (36, 18), (100, 10))]
    + [case(states=("val grid",), scale=(0, 40, step)) for step in (2, 1)]
    + [case(states=("val grid", f"cat offset {offset}")) for offset in (0, 400)]
    # Turned names in frames that are narrow for them.
    + [case(names=LONG[:4], frame=frame, states=("val grid", f"cat turn {turn}")) for frame in (NARROW, TALL, SMALL) for turn in (45, 90)]
    + [case(names=[pair(width, 18)] * 4, frame=NARROW, states=("val grid", f"cat turn {turn}")) for width in (60, 130) for turn in (45, -45, 60, 90)]
    # Automatic scales in stated boxes, and an outer box round a web without names or labels.
    + [case(states=("val grid", box), scale=None, values=reaching(most)) for box in ("inner box", "outer box") for most in (3, 4, 5, 6, 7, 8)]
    + [case(states=("val grid", "outer box", *more)) for more in (("cat hidden", "val hidden"), ("cat hidden",), ("val hidden",))]
    # One category of many words.
    + [case(names=[" ".join(["nnnnora"] * 10)], values=((18,),), size=size, frame=frame, states=("val grid",)) for size, frame in ((18, WIDE), (10, NARROW), (18, FLAT))]
    # A series shorter than the other, and blanks.
    + [case(names=NAMES[:5], style=style, values=rows, states=("val grid", "val line")) for style in ("marker", "filled") for rows in (((18, 24, 21, 30, 12), (12, 9, 15)), ((None, 24, 21, 30, 12),), ((18, 24, None, 30, 12),), ((18, 24, 21, 30, None),))]
    # Names of two levels at other sizes, in other faces and too long for one line.
    + [case(names=NAMES[:4], over=("2024", "2025"), size=size, face=face, states=("val grid",)) for size, face in ((10, "Calibri"), (28, "Calibri"), (40, "Calibri"), (18, "Arial"), (28, "Arial"), (18, "Malgun Gothic"))]
    + [case(names=LONG[:4], over=("2024", "2025"), size=size, frame=frame, states=("val grid",)) for size, frame in ((18, WIDE), (12, NARROW), (18, FLAT))]
    # Names in Korean, in a face of their own and in a Latin one, and Latin names in a Korean face.
    + [case(names=[HANGUL] * 4, face=face, size=size, frame=frame, states=("val grid",)) for face in ("Malgun Gothic", "Calibri") for size, frame in ((10, WIDE), (28, WIDE), (18, FLAT))]
    + [case(names=KOREAN, face=face, size=size, states=("val grid",)) for face in ("Malgun Gothic", "Calibri", "Arial") for size in (10, 18, 28)]
    + [case(names=LONG[:4], face="Malgun Gothic", size=size, states=("val grid",)) for size in (10, 18, 28)]
    + [case(names=("북부 North", "South", "동부", "West"), states=("val grid",))]
    # Data labels at other sizes and in other frames, wide ones and some that reach out of the frame.
    + [case(names=NAMES[:5], size=size, frame=frame, states=("val grid", "labels")) for size, frame in ((10, WIDE), (12, WIDE), (28, WIDE), (18, NARROW), (18, FLAT), (10, SMALL))]
    + [case(names=NAMES[:5], values=((1800, 2400, 2100, 3000, 1200),), size=size, states=("val grid", "labels"), scale=(0, 3000, 1000)) for size in (10, 28)]
    # Four values at each size of the labels, the greatest of which two units would fit.
    + [case(states=("val grid",), size=size, scale=None, values=reaching(most)) for size in (12, 24) for most in (5, 6, 7, 8)]
    # Webs in boxes stated in other places and sizes, beside names of one line and of two.
    + [case(names=[pair(width, 18)] * 8, states=("val grid", "inner box")) for width in (110, 120, 125, 135, 138, 150, 155, 170, 180)]
    + [case(names=[pair(width, 18)] * 8, box=box, states=("val grid", "inner box")) for box, widths in (((0.1, 0.2, 0.5, 0.6), (60, 100, 130, 160)), ((0.25, 0.2, 0.5, 0.6), (130, 160, 200)), ((0, 0, 1, 1), (100, 160))) for width in widths]
    + [case(names=[pair(width, 18)] * 4, box=(0.4, 0.2, 0.2, 0.6), states=("val grid", "inner box")) for width in (60, 100, 160, 250)]
    + [case(names=names, box=box, states=("val grid", "inner box")) for box in ((0.3, 0.05, 0.5, 0.9), (0.3, 0, 0.5, 1), (0.3, 0.3, 0.5, 0.68), (0.3, 0.02, 0.4, 0.5)) for names in (SHORT, [pair(100, 18)] * 8, [pair(200, 18)] * 8)]
    + [case(names=[pair(width, size)] * 8, size=size, states=("val grid", "inner box")) for size, width in ((10, 60), (10, 130), (28, 130), (28, 200))]
    + [case(names=[pair(width, 18)] * 4, frame=frame, states=("val grid", "inner box")) for frame, widths in ((NARROW, (40, 60, 90)), (FLAT, (60, 100, 140))) for width in widths]
    + [case(names=[pair(width, 18)] * count, box=box, states=("val grid", "outer box")) for box, count, width in (((0.3, 0.2, 0.5, 0.6), 8, 60), ((0.3, 0.2, 0.5, 0.6), 8, 100), ((0.3, 0.2, 0.5, 0.6), 4, 100), ((0.3, 0.2, 0.5, 0.6), 4, 160), ((0.4, 0.2, 0.2, 0.6), 4, 40), ((0.4, 0.2, 0.2, 0.6), 4, 60), ((0.1, 0.1, 0.8, 0.8), 8, 100), ((0.1, 0.1, 0.8, 0.8), 8, 160))]
    + [case(size=size, face=face, states=("val grid", "outer box", "cat hidden", "val hidden")) for size, face in ((10, "Calibri"), (28, "Calibri"), (18, "Arial"))]
    + [case(size=40, states=("val grid", "cat hidden", "val hidden"))]
    # Turned names of thin letters, how many of which make a line.
    + [case(names=["i" * 80] * count, size=size, states=("val grid", "cat turn 90")) for count, size in ((3, 18), (4, 18), (5, 18), (6, 18), (8, 18), (12, 18), (4, 10), (8, 10), (4, 28), (8, 28))]
    + [case(names=["i" * 80] * count, size=size, states=("val grid", "cat turn 45")) for count, size in ((3, 18), (4, 18), (8, 18), (12, 18), (4, 10), (4, 28))]
    + [case(names=["i" * 80] * 4, frame=frame, states=("val grid", f"cat turn {turn}")) for frame in (NARROW, FLAT, LARGE, SMALL, TALL) for turn in (90, 45)]
    + [case(names=["i" * 80] * count, frame=frame, states=("val grid", f"cat turn {turn}")) for count, frame in ((4, WIDE), (8, WIDE), (4, NARROW)) for turn in (15, 30, 60, 75, 85)]
    + [case(names=KOREAN, states=("val grid", f"cat turn {turn}")) for turn in (45, 90)]
    # How far over their spoke names of other sizes stand, and in other faces.
    + [case(size=size, states=("val grid",)) for size in (8, 14, 20, 24, 32, 36, 44)]
    + [case(size=size, face=face, states=("val grid",)) for face, sizes in (("Arial", (14, 24, 28, 32, 40)), ("Verdana", (18, 36)), ("Times New Roman", (18, 36)), ("Georgia", (18, 36)), ("Cambria", (18, 36)), ("Consolas", (18, 36)), ("Tahoma", (18, 36))) for size in sizes]
    + [case(size=size, face=face, states=("val grid", f"cat offset {offset}")) for size, face, offset in ((10, "Calibri", 0), (10, "Calibri", 400), (28, "Calibri", 0), (28, "Calibri", 400), (18, "Calibri", 200), (18, "Calibri", 1000), (18, "Arial", 0), (18, "Arial", 400))]
    # A unit's label that states its turn, and typed ones.
    + [case(states=("val grid", "unit", state)) for state in ("unit turned", "unit typed", "unit typed turned")]
)


def text(size, face, turn=None):
    body = f'<a:bodyPr rot="{round(turn * 60000)}"/>' if turn is not None else "<a:bodyPr/>"
    return (
        f'<c:txPr>{body}<a:lstStyle/><a:p><a:pPr><a:defRPr sz="{round(size * 100)}"><a:latin typeface="{face}"/></a:defRPr></a:pPr>'
        '<a:endParaRPr lang="en-US"/></a:p></c:txPr>'
    )


def turn_of(states, axis):
    return next((float(state.rsplit(" ", 1)[1]) for state in states if state.startswith(f"{axis} turn ")), None)


def ticks(states, axis, which=""):
    stated = next((state.rsplit(" ", 1)[1] for state in states if state.startswith(f"{axis} {which}ticks ")), "none")
    return stated


def axes(stated):
    states, face = stated["states"], stated.get("face", "Calibri")

    def look(name):
        if name == "val line" and "val no line" in states:
            return "<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"
        return f"<c:spPr>{stroke(LINES[name], 1, None)}</c:spPr>" if name in states else ""

    def grid(tag, name):
        if f"plain {name}" in states:
            return f"<c:{tag}Gridlines/>"
        return f"<c:{tag}Gridlines>{look(name)}</c:{tag}Gridlines>" if name in states else ""

    def place(axis):
        return next((state.rsplit(" ", 1)[1] for state in states if state.startswith(f"{axis} labels ")), "nextTo")

    scale = stated["scale"] or ()
    limits = "".join(f'<c:{side} val="{value}"/>' for side, value in zip(("max", "min"), (scale[1], scale[0]))) if scale else ""
    units = "".join(f'<c:{which}Unit val="{value}"/>' for which, value in zip(("major", "minor"), scale[2:]))
    log = '<c:logBase val="10"/>' if "log" in states else ""
    run = f'<a:p><a:pPr><a:defRPr sz="{stated["size"] * 100}"/></a:pPr><a:r><a:rPr lang="en-US" sz="{stated["size"] * 100}"/><a:t>AXIS</a:t></a:r></a:p>'
    title = f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/>{run.replace("AXIS", "{}")}</c:rich></c:tx><c:overlay val="0"/></c:title>'
    titles = {axis: title.format(of) if f"{axis} title" in states else "" for axis, of in (("cat", "Region"), ("val", "Amount"))}
    up = "<a:bodyPr rot=\"-5400000\" vert=\"horz\"/>"
    typed = f'<c:tx><c:rich>{up if "unit typed turned" in states else "<a:bodyPr/>"}<a:lstStyle/>{run.replace("AXIS", "Hundreds")}</c:rich></c:tx>' if "unit typed" in " ".join(states) else ""
    spoken = text(stated["size"], face, -90) if "unit turned" in states else ""
    named = "" if "unit unnamed" in states else f"<c:dispUnitsLbl>{typed}{spoken}</c:dispUnitsLbl>" if typed or spoken else "<c:dispUnitsLbl/>"
    unit = f'<c:dispUnits><c:builtInUnit val="hundreds"/>{named}</c:dispUnits>' if "unit" in states else ""
    offset = next((state.rsplit(" ", 1)[1] for state in states if state.startswith("cat offset ")), "100")
    skip = next((f'<c:tickLblSkip val="{state.rsplit(" ", 1)[1]}"/>' for state in states if state.startswith("cat skip ")), "")
    code = "#,##0.00" if "format" in states else "General"
    way = {axis: "maxMin" if f"{axis}turned" in states else "minMax" for axis in ("", "cat ")}
    return (
        f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="{way["cat "]}"/></c:scaling><c:delete val="{int("cat hidden" in states)}"/><c:axPos val="b"/>'
        f'{grid("major", "cat grid")}{titles["cat"]}<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="{ticks(states, "cat")}"/><c:minorTickMark val="none"/>'
        f'<c:tickLblPos val="{place("cat")}"/>{look("cat line")}{text(stated["size"], face, turn_of(states, "cat"))}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/>'
        f'<c:lblAlgn val="ctr"/><c:lblOffset val="{offset}"/>{skip}<c:noMultiLvlLbl val="{int("one level" in states)}"/></c:catAx>'
        f'<c:valAx><c:axId val="2"/><c:scaling>{log}<c:orientation val="{way[""]}"/>{limits}</c:scaling><c:delete val="{int("val hidden" in states)}"/><c:axPos val="l"/>'
        f'{grid("major", "val grid")}{grid("minor", "val minor")}{titles["val"]}<c:numFmt formatCode="{code}" sourceLinked="0"/><c:majorTickMark val="{ticks(states, "val")}"/>'
        f'<c:minorTickMark val="{ticks(states, "val", "minor ")}"/><c:tickLblPos val="{place("val")}"/>{look("val line")}'
        f'{text(stated.get("val_size", stated["size"]), face, turn_of(states, "val"))}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/>{units}{unit}</c:valAx>'
    )


def across(names, over):
    """The names of the categories, under those of groups of two where `over` names some."""
    if not over:
        return words(f"Sheet1!$A$2:$A${len(names) + 1}", names)
    under = "".join(f'<c:pt idx="{i}"><c:v>{name}</c:v></c:pt>' for i, name in enumerate(names))
    groups = "".join(f'<c:pt idx="{2 * i}"><c:v>{name}</c:v></c:pt>' for i, name in enumerate(over))
    return (
        f'<c:multiLvlStrRef><c:f>Sheet1!$A$2:$B${len(names) + 1}</c:f><c:multiLvlStrCache><c:ptCount val="{len(names)}"/>'
        f"<c:lvl>{under}</c:lvl><c:lvl>{groups}</c:lvl></c:multiLvlStrCache></c:multiLvlStrRef>"
    )


def chart(stated):
    """The charts of the plot area and the axes they stand on."""
    names, colours = stated["names"], ("4472C4", "ED7D31")
    named = "" if "no names" in stated["states"] else f'<c:cat>{across(names, stated.get("over"))}</c:cat>'
    drawn = ""
    for i, values in enumerate(stated["values"]):
        held = numbers(f"Sheet1!$B$2:$B${len(values) + 1}", [0 if v is None else v for v in values])
        for at, value in enumerate(values):
            if value is None:
                held = held.replace(f'<c:pt idx="{at}"><c:v>0</c:v></c:pt>', "")
        filled = stated["style"] == "filled"
        look = solid(colours[i]) if filled else stroke(colours[i], 1.5, None)
        circle = f'<c:marker><c:symbol val="circle"/><c:size val="5"/><c:spPr>{solid(colours[i])}</c:spPr></c:marker>'
        marker = "" if filled else circle if stated["style"] == "marker" else '<c:marker><c:symbol val="none"/></c:marker>'
        shown = "".join(f'<c:show{part} val="{int(part == "Val")}"/>' for part in ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"))
        labels = f"<c:dLbls>{text(stated['size'], 'Calibri')}{shown}</c:dLbls>" if "labels" in stated["states"] else ""
        drawn += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{words(f"Sheet1!${chr(66 + i)}$1", (("Sales", "Costs")[i],))}</c:tx><c:spPr>{look}</c:spPr>{marker}{labels}'
            f'{named}<c:val>{held}</c:val></c:ser>'
        )
    style = "marker" if stated["style"] == "standard" else stated["style"]
    return f'<c:radarChart><c:radarStyle val="{style}"/><c:varyColors val="0"/>{drawn}<c:axId val="1"/><c:axId val="2"/></c:radarChart>{axes(stated)}'


__all__ = ("CASES", "SMOOTH", "chart")
