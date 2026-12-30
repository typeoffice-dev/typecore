"""Writes side-legend.pptx and side-legend.json into <out-dir>: how a chart's legend lays out its keys
and its words, and what the plot area gives up for it.

One chart a slide in a frame at 36, 36 pt, its axes deleted, its plot area magenta and its legend's box
violet, so that both read back from the PDF. The legend's text varies by its size, its face and its
width, its keys by the kind of the chart and in number, and it stands at each side of the plot and in
boxes a layout of its own states. side-legend.json holds what each slide states.

Usage: python3 make_deck.py <out-dir> [<first case, from 1>], with the folder of probe_deck.py on
PYTHONPATH where it is not the one above.
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

import probe_deck  # noqa: E402
from chart_parts import (  # noqa: E402
    AXES,
    AXIS_IDS,
    CATEGORIES,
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
from one_series import DATED, LITTLE, MORE, ONE, OWN, PARTLY, WHOLE, axes_of, varied  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

# The deck whose masters the slides stand on, in the repository that holds probe_deck.py.
BASE = os.path.join(os.path.dirname(probe_deck.__file__), "..", "consistency", "decks", "05_charts.pptx")
FRAME = (36, 36, 648, 333)
PLOT, LEGEND = "FF00FF", "8000FF"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_NS = "http://schemas.openxmlformats.org/drawingml/2006/chart"
NS = (
    f'xmlns:c="{CHART_NS}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
NAMES = ("North", "South", "East")
SIZES = (10, 18, 32)
LINES = ("북부&#10;지역&#10;North", "North&#10;지역", "North&#10;South&#10;지역", "북부&#10;North&#10;South&#10;East")


# The boxes a layout of the legend's own states, in shares of the frame: a wide one and a high one.
WIDE, HIGH = (0.05, 0.7, 0.9, 0.2), (0.6, 0.1, 0.35, 0.8)
MANY = " ".join("ab cd ef gh ij kl mn op qr st uv wx yz".split() * 3)
NARROW = (36, 36, 324, 333)
SMALL = (0.6, 0.4, 0.2, 0.2)
REGIONS = ("North", "South", "East", "West", "Central", "Overseas", "Online", "Partners", "Retail", "Wholesale")
REGIONS += ("Services", "Licensing", "Repairs", "Training", "Rental", "Export", "Direct", "Agents", "Public", "Other")
QUARTERS = ("First quarter of 2025", "Second quarter", "Third quarter of the year", "Fourth", "Fifth quarter", "Sixth")
WORD = "abcdefghij" * 6
KOREAN = "북부 지역과 남부 지역의 모든 지점에서 보고한 분기별 매출 합계"
MIXED = "North 지역과 South 지역의 모든 지점에서 reported 분기별 sales"
# A line whose width and dash are not stated.
UNSTATED = (None, None)
DASHES = ("sysDot", "sysDash", "dash", "lgDash", "dashDot", "lgDashDot", "lgDashDotDot", "sysDashDot", "sysDashDotDot")


# Names of one line that stand in one column and in two at 18 pt along the foot of the widest frame.
ONE_COLUMN = tuple(f"{name} as reported by the branch offices" for name in REGIONS)
TWO_COLUMNS = tuple(f"{name} and its branch offices" for name in REGIONS)
# What 18 pt Calibri takes: a line, the key column and the longest of the first eight names, the same and
# "The northern region", and the first three names with their keys side by side.
LINE = 21.9727
WIDEST, NORTHERN, ROW = 86.72, 167.28, 175.39


def case(size, face="Calibri", pos="r", kind="columns", names=NAMES, filled=True, box=None, frame=FRAME, title=None, ea=None, strokes=None, mark=None, **curve):
    return {
        "size": size,
        "face": face,
        "pos": pos,
        "kind": kind,
        "names": list(names),
        "filled": filled,
        "box": box,
        "frame": frame,
        "title": title,
        "ea": ea,
        "strokes": strokes,
        "mark": mark,
        **curve,
    }


def framed(width=648, height=333):
    return (36, 36, round(width, 3), round(height, 3))


def boxed(width, height):
    return (0.1, 0.1, round(width / 648, 6), round(height / 333, 6))


CASES = (
    [case(size) for size in (8, 10, 12, 14, 18, 24, 32, 44)]
    + [case(size, face) for face in ("Arial", "Malgun Gothic") for size in SIZES]
    + [case(size, pos=pos) for pos in ("l", "tr", "b") for size in SIZES]
    + [case(size, kind=kind) for kind in ("lines", "columns and a line") for size in SIZES]
    + [case(18, kind="doughnut"), case(18, filled=False)]
    + [case(size, names=names) for names in (("A", "B", "C"), ("The northern region", "South", "East")) for size in SIZES]
    + [case(size, box=box) for box in (WIDE, HIGH) for size in SIZES]
    + [case(18, kind="lines", box=box) for box in (WIDE, HIGH)]
    + [case(size, pos=pos, names=(MANY, "South", "East")) for pos in ("r", "b") for size in SIZES]
    + [case(18, names=(MANY, "South", "East"), frame=NARROW)]
    # More entries than one row or one column holds.
    + [case(size, pos="b", names=REGIONS[:8]) for size in (10, 14, 18, 24, 32)]
    + [case(size, pos="b", names=REGIONS[:12]) for size in (10, 18, 24)]
    + [case(size, pos="b", names=REGIONS) for size in (10, 18)]
    + [case(18, pos="t", names=REGIONS[:n]) for n in (3, 8)]
    + [case(18, pos="b", names=REGIONS[:4], frame=NARROW)]
    + [case(size, pos="b", names=REGIONS[:8], frame=NARROW) for size in (10, 18)]
    + [case(18, pos="b", kind="lines", names=REGIONS[:8])]
    + [case(size, names=REGIONS[:8]) for size in (18, 24, 32)]
    + [case(size, names=REGIONS[:12]) for size in (18, 24)]
    + [case(size, names=REGIONS) for size in (10, 18)]
    + [case(10, names=REGIONS, frame=(36, 36, 648, height)) for height in (300, 260, 200)]
    # How high a legend may be.
    + [case(18, pos=pos, names=(MANY, "South", "East"), frame=(36, 36, 648, height)) for pos in "rb" for height in (260, 200)]
    + [case(size, pos="b", names=(MANY, "South", "East"), frame=NARROW) for size in (10, 14, 18)]
    + [case(size, pos="tr") for size in (20, 22, 24, 26, 28)]
    # One word wider than a line, and other keys beside names of several lines.
    + [case(18, pos=pos, names=(WORD, "South", "East")) for pos in "rb"]
    + [case(18, kind="lines", names=(MANY, "South", "East"))]
    + [case(size, kind="doughnut", names=QUARTERS, frame=NARROW) for size in (14, 18)]
    # Many entries in the boxes a layout states.
    + [case(size, names=REGIONS[:8], box=box) for box in (WIDE, HIGH) for size in SIZES]
    + [case(18, names=(MANY, "South", "East"), box=HIGH), case(18, names=REGIONS[:8], box=SMALL)]
    # More rows along the foot than half of the frame holds.
    + [case(18, pos="b", names=ONE_COLUMN[:n]) for n in (5, 6, 7, 9, 12)]
    + [case(18, pos="b", names=ONE_COLUMN[:6], frame=framed(height=260))]
    + [case(18, pos="b", names=TWO_COLUMNS[:n]) for n in (10, 14, 20)]
    # How low a legend at the corner may reach with the plot area under it.
    + [case(18, pos="tr", frame=framed(height=height)) for height in (260, 252, 247)]
    # How low the rows and how narrow the columns of a stated box may be.
    + [case(18, names=REGIONS[:8], box=boxed(129.6, 8 * share * LINE)) for share in (0.86, 0.885, 0.91, 0.93, 0.95, 0.965)]
    + [case(18, names=REGIONS[:8], box=boxed(2 * WIDEST + more, 133.2)) for more in (5, 6.3)]
    + [case(18, names=REGIONS[:8], box=boxed(3 * WIDEST + more, 133.2)) for more in (4, 6.3, 9.3)]
    + [case(18, names=(MANY, MANY, "South"), box=boxed(226.8, height)) for height in (166.5, 199.8)]
    + [case(18, names=(MANY, "South", "East"), box=box) for box in (boxed(226.8, 166.5), WIDE)]
    # A frame that takes the tenth row, the third word of a line or the third entry of a row by so much.
    + [case(10, names=REGIONS, frame=framed(height=(180.849 - more) / 0.9)) for more in (1.6, 2.5, 3.5, 4.5)]
    + [case(18, names=("The northern region", "South", "East"), frame=framed(3 * (NORTHERN + more))) for more in (1.35, 1.65, 2.0, 2.3)]
    + [case(18, pos="b", frame=framed((ROW + more) / 0.9)) for more in (-0.5, 0.3, 1.6, 3.2)]
    + [case(18, pos=pos, names=("North",)) for pos in "rb"]
    # Under a title.
    + [case(10, names=REGIONS, title="Title")]
    + [case(18, pos=pos, title="Title") for pos in ("r", "tr", "t")]
    + [case(24, pos="b", names=REGIONS[:8], title="Title"), case(18, pos="b", names=ONE_COLUMN[:6], title="Title")]
    # The other sides, more long names than one, and a word wider than its line in a narrow frame.
    + [case(32, pos="b", names=(" ".join((MANY, MANY, MANY)), "South"))]
    + [case(18, pos=pos, names=(MANY, MANY, "South")) for pos in "rb"]
    + [case(24, pos="t", names=REGIONS[:8]), case(10, pos="tr", names=REGIONS), case(18, pos="tr", names=(MANY, "South", "East"))]
    + [case(18, pos="b", kind="doughnut", names=QUARTERS, frame=NARROW), case(14, names=REGIONS[:8], frame=framed(200))]
    # How many rows along the foot frames of many heights hold, and one with a title.
    + [case(10, pos="b", names=ONE_COLUMN, frame=framed(324, height)) for height in range(100, 440, 24)]
    + [case(10, pos="b", names=ONE_COLUMN, frame=framed(324, 333), title="Title")]
    # How low a legend of five and of eight rows may reach at the corner, and one under a title.
    + [case(10, pos="tr", names=REGIONS[:5], frame=framed(324, height)) for height in (273, 276, 279)]
    + [case(10, pos="tr", names=REGIONS[:8], frame=framed(324, height)) for height in (436, 439, 442)]
    + [case(10, pos="tr", names=REGIONS[:5], frame=framed(324, height), title="Title") for height in (276, 300, 310)]
    # How narrow a column of a stated box may be at other sizes, and how low its rows.
    + [case(32, names=REGIONS[:8], box=boxed(width, 266.4)) for width in (325, 332, 345)]
    + [case(10, names=REGIONS[:8], box=boxed(width, 133.2)) for width in (104.5, 107.2, 110)]
    + [case(18, names=REGIONS[:8], box=boxed(3 * WIDEST + more, 133.2)) for more in (12, 16, 22, 30)]
    + [case(18, names=REGIONS[:8], box=boxed(129.6, 8 * share * LINE)) for share in (0.866, 0.872, 0.878)]
    + [case(18, names=REGIONS[:8], box=boxed(226.8, 45)), case(18, names=REGIONS[:5], box=boxed(420, 133.2))]
    # A place alone, a name of two lines of its own, and names of Korean letters.
    + [case(18, box=(0.5, 0.3)), case(18, names=("North&#10;and east", "South", "East"))]
    + [case(18, names=names, ea="Malgun Gothic") for names in (("북부 지역", "남부", "동부"), ("북부", "South", "East"))]
    + [case(18, pos="b", names=("북부", "South", "East"), ea="Malgun Gothic")]
    # The height that takes one more row along the foot: of one line at two sizes, under a title, and of two
    # and of four lines.
    + [case(10, pos="b", names=ONE_COLUMN, frame=framed(324, height)) for height in (149.5, 152, 155, 158)]
    + [case(18, pos="b", names=ONE_COLUMN[:8], frame=framed(height=height)) for height in (282, 285, 288, 291)]
    + [case(10, pos="b", names=ONE_COLUMN, frame=framed(324, height), title="Title") for height in (345, 360)]
    + [case(10, pos="b", names=(MANY,) * 8, frame=framed(324, height)) for height in (130, 160, 190, 220, 250, 280, 310, 340)]
    + [case(10, pos="b", names=(f"{MANY} {MANY}",) * 6, frame=framed(324, height)) for height in (150, 190, 230, 270, 310, 350)]
    # The width that takes one more column of a stated box, at two sizes, and fewer entries than its columns hold.
    + [case(18, names=REGIONS[:8], box=boxed(2 * WIDEST + more, 133.2)) for more in (6.6, 7, 7.4, 7.8)]
    + [case(32, names=REGIONS[:8], box=boxed(2 * 154.16 + more, 266.4)) for more in (6.6, 7.4, 9, 12)]
    + [case(18, names=REGIONS[3:8], box=boxed(365, 133.2))]
    # A name of more lines than its box is high.
    + [case(18, names=(MANY, "South"), box=boxed(226.8, height)) for height in (30, 50, 70)]
    # A column's key beside a trendline's.
    + [case(18, pos=pos, kind="columns and a trend", names=("North", "South", "Linear (North)")) for pos in "rb"]
    # The keys of lines of other widths and dashes, of a legend that has several, beside a dashed trendline and
    # of markers alone.
    + [case(18, kind="lines", strokes=[(width, None)] * 3) for width in (0.75, 1.5, 3, 4.5, 6, 10)]
    + [case(18, kind="lines", strokes=[(2.25, dash)] * 3) for dash in DASHES]
    + [case(18, kind="lines", strokes=[(width, "sysDot")] * 3) for width in (1, 1.5, 3, 4.5, 6)]
    + [case(18, kind="lines", strokes=[(width, "lgDashDotDot")] * 3) for width in (1, 1.5, 3, 4.5)]
    + [case(18, kind="lines", strokes=[(width, "dash")] * 3) for width in (1.5, 3, 4.5)]
    + [case(18, kind="lines", strokes=[(2.25, None), (2.25, "sysDot"), (2.25, "lgDashDotDot")])]
    + [case(18, kind="columns and a trend", names=("North", "South", "Linear (North)"), strokes=[(1.5, dash)]) for dash in ("sysDot", "dash")]
    + [case(18, kind="lines", strokes=[None], mark=7)]
    # The last name of several lines, a stated box as high as part of a line, and Korean names of several lines.
    + [case(18, pos="b", names=("South", "East", MANY)), case(18, pos="b", names=("South", MANY))]
    + [case(18, names=(MANY, "South"), box=boxed(226.8, height)) for height in (20, 41, 63)]
    + [case(18, names=(name, "South", "동부"), ea="Malgun Gothic") for name in (KOREAN, KOREAN.replace(" ", ""), MIXED)]
    # How wide a key draws its line and how large its marker, by the size of the text.
    + [case(size, kind="lines", strokes=[(20, None), (6, None), (4, None)]) for size in (8, 10, 12, 14, 16, 18, 20, 24, 32, 44)]
    + [case(size, kind="lines", strokes=[(20, "sysDot"), (10, "dash"), (2.25, "dash")]) for size in (10, 18, 32)]
    + [case(size, kind="lines", strokes=[None], mark=20) for size in (8, 10, 12, 14, 18, 24, 32, 44)]
    + [case(size, kind="lines", mark=20) for size in (10, 18, 32)]
    # Lines that are drawn beside one that is not, and a combined chart whose line is hidden or dashed.
    + [case(18, kind="lines", strokes=[(2.25, None), None, (2.25, None)], mark=9)]
    + [case(18, kind="columns and a line", strokes=[stroke], mark=9) for stroke in (None, (2.25, "sysDash"))]
    + [case(18, kind="lines", strokes=[(2.25, dash)] * 3) for dash in ("solid", "custom")]
    + [case(18, kind=kind) for kind in ("radar", "filled radar", "scatter", "bubble")]
    # Names of several lines in an East Asian face, and of lines of their own in a stated box and along the foot.
    + [case(18, face="Malgun Gothic", names=(name, "South", "East")) for name in (MANY, KOREAN)]
    + [case(18, names=("North&#10;and east", "South", "East"), box=box) for box in (WIDE, HIGH)]
    + [case(18, pos="b", names=("North&#10;and east", "South", "East"))]
    # Frames hardly as high as a row.
    + [case(18, frame=framed(height=height)) for height in (18, 22, 25, 28, 32, 60)]
    + [case(18, pos="b", frame=framed(height=height)) for height in (30, 45, 60)]
    # The widest line and marker of a key at more sizes, and lines that state nothing.
    + [case(size, kind="lines", strokes=[(20, None)], mark=20) for size in (9, 10.5, 11, 13, 15, 17)]
    + [case(18, kind=kind, names=("North", "South", "Linear (North)"), strokes=[UNSTATED]) for kind in ("columns and a trend", "lines and a trend")]
    + [case(18, kind="lines and a trend", names=("North", "South", "Linear (North)"), strokes=[(1.5, None)])]
    + [case(18, kind="lines", strokes=[UNSTATED])]
    # East Asian names at other sizes and of other scripts, one of them of two lines.
    + [case(size, names=("북부 지역", "South", "동부&#10;지역"), ea="Malgun Gothic") for size in (10, 14, 24, 32)]
    + [case(size, face="Malgun Gothic", names=("북부 지역", "South", "동부&#10;지역")) for size in (10, 24)]
    + [case(18, names=("東部地域", "South", "北部&#10;地域"), ea="Yu Gothic"), case(18, names=("东部地区", "South", "北部&#10;地区"), ea="SimSun")]
    # The lines and the markers of the other charts that draw their series as lines, and the keys of solid ones.
    + [case(18, kind="radar", strokes=[drawn], mark=mark) for drawn, mark in (((2.25, "sysDash"), None), ((2.25, None), 8), (None, 8))]
    + [case(18, kind="stock", strokes=[drawn], mark=mark) for drawn, mark in (((2.25, None), None), ((2.25, "sysDash"), 8), (None, 8))]
    + [case(18, kind="stock", strokes=[None, None, (2.25, None)], mark=8), case(18, kind="columns and a line", mark=8)]
    + [case(18, kind=kind) for kind in ("area", "solid columns", "solid lines", "solid area")]
    # Trendlines that state only a width, a colour or a dash.
    + [case(18, kind="lines and a trend", names=("North", "South", "Linear (North)"), strokes=[("part", part)]) for part in PARTS]
    # Keys of shapes with a border.
    + [case(18, kind=kind, strokes=[(width, None)]) for kind in ("bordered columns", "bordered doughnut") for width in (1, 8)]
    # A chart's other lines where they state only a width, a colour or a dash.
    + [case(18, kind=kind, strokes=[("part", part)]) for kind in ("axis lines", "high-low lines", "marker lines", "error bars") for part in PARTS]
    # The names PowerPoint gives the other trendlines and series that state none.
    + [case(18, kind="columns and a trend", names=("North", "South", "Trend"), curve=curve) for curve in ("exp", "log", "poly", "power")]
    + [case(18, kind="columns and a trend", names=("North", "South", "Trend"), curve="movingAvg", period=period) for period in (2, 3)]
    + [case(18, kind=kind, names=names) for kind, names in (("nameless columns", NAMES), ("nameless columns and a trend", ("North", "South", "Trend")))]
    # Names whose lines are not all of one script.
    + [case(size, names=(LINES[first], "South", "East"), ea="Malgun Gothic") for first in range(len(LINES)) for size in (18, 24)]
    # Charts of one series whose points vary, by what the series states.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in ONE.items() for states in all_states]
    + [case(18, kind="one line", names=[f"P{n}" for n in range(1, 13)], states=())]
    + [case(18, kind=kind, names=CATEGORIES, states=("nameless",)) for kind in ("one column", "one scatter")]
    + [case(18, kind="one column and one line", names=("North", "South"), states=())]
    # The same where the points do not vary, of the charts of slices, and what a legend of points leaves out,
    # turns round and lists after them.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in MORE.items() for states in all_states]
    + [case(18, pos="b", kind=f"one {kind}", names=CATEGORIES, states=()) for kind in ("bar", "stacked column")]
    # The same where a point states something of its own, and where the series has error bars.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in OWN.items() for states in all_states]
    # What names the points of a legend, and points that state little or stand past the last value.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in LITTLE.items() for states in all_states]
    # Names of several levels, dates and names in a format of their axis, and points that state a part of what
    # their series states.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in PARTLY.items() for states in all_states]
    # Dates counted from either year, in the names and on the axes, names past the values, and points whose
    # shape states less than their series'.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in WHOLE.items() for states in all_states]
    # Categories that are dates, on an axis written for names or for dates, chosen by itself or not.
    + [case(18, kind=f"one {kind}", names=CATEGORIES, states=states) for kind, all_states in DATED.items() for states in all_states]
)


def nameless(plotted):
    return re.sub("<c:tx>.*?</c:tx>", "", plotted)


def series(i, name, as_line, trend="", drawn=(2.25, None), mark=None, data=None):
    rgb, values = COLOURS[i], VALUES[i % 3]
    col = "BCDEFGHIJKLMNOPQRSTU"[i]
    look, own, end = solid(rgb), '<c:invertIfNegative val="0"/>' + trend, ""
    if as_line:
        look = "" if drawn == UNSTATED else stroke(rgb, *drawn) if drawn else "<a:ln><a:noFill/></a:ln>"
        own = (f'<c:marker><c:symbol val="circle"/><c:size val="{mark}"/>{filled(rgb)}</c:marker>' if mark else NO_MARKER) + trend
        end = '<c:smooth val="0"/>'
    data = data or (
        f'<c:cat>{words("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat><c:val>{numbers(f"Sheet1!${col}$2:${col}$5", values)}</c:val>'
    )
    return (
        f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{words(f"Sheet1!${col}$1", [name])}</c:tx><c:spPr>{look}</c:spPr>{own}'
        f"{data}{end}</c:ser>"
    )


NO_MARKER = '<c:marker><c:symbol val="none"/></c:marker>'
def columns(names, which, trend=""):
    return (
        '<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
        f'{"".join(series(i, names[i], False, trend if i == 0 else "") for i in which)}<c:gapWidth val="150"/>{AXIS_IDS}</c:barChart>'
    )


def lines(names, which, strokes=None, mark=None, trend=""):
    strokes = strokes or [(2.25, None)]
    return (
        '<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>'
        f'{"".join(series(i, names[i], True, trend if i == 0 else "", strokes[i % len(strokes)], mark) for i in which)}<c:marker val="1"/>{AXIS_IDS}'
        "</c:lineChart>"
    )


def radar(names, style, strokes=None, mark=None):
    outlined, strokes = style != "filled", strokes or [(2.25, None)]
    drawn = (series(i, name, outlined, "", strokes[i % len(strokes)], mark) for i, name in enumerate(names))
    return (
        f'<c:radarChart><c:radarStyle val="{style}"/><c:varyColors val="0"/>'
        f'{"".join(drawn).replace(SMOOTH, "").replace(INVERT, "")}{AXIS_IDS}</c:radarChart>'
    )


def stock(names, strokes, mark):
    drawn = "".join(series(i, name, True, "", strokes[i % len(strokes)], mark) for i, name in enumerate(names))
    return f"<c:stockChart>{drawn}<c:hiLowLines/>{AXIS_IDS}</c:stockChart>"


def areas(names, kind="area"):
    drawn = "".join(series(i, name, False).replace(INVERT, "") for i, name in enumerate(names))
    depth = '<c:axId val="3"/>' if kind == "area3D" else ""
    return f'<c:{kind}Chart><c:grouping val="standard"/><c:varyColors val="0"/>{drawn}{AXIS_IDS}{depth}</c:{kind}Chart>'


def solid_columns(names):
    return columns(names, range(len(names))).replace("barChart>", "bar3DChart>").replace(AXIS_IDS, f'<c:shape val="box"/>{AXIS_IDS}<c:axId val="0"/>')


def solid_lines(names):
    drawn = lines(names, range(len(names))).replace("lineChart>", "line3DChart>").replace('<c:marker val="1"/>', "")
    return drawn.replace(AXIS_IDS, f'{AXIS_IDS}<c:axId val="3"/>')


def bordered(plotted, stated):
    """The series or the points of a chart of shapes with black borders."""
    border = f'<a:ln w="{round(stated[0] * 12700)}">{solid("000000")}</a:ln>'
    if "<c:spPr>" in plotted:
        return plotted.replace("</a:solidFill></c:spPr>", f"</a:solidFill>{border}</c:spPr>")
    return plotted.replace('<c:order val="0"/>', f'<c:order val="0"/><c:spPr>{border}</c:spPr>')


def in_part(names, kind, part):
    """A chart one kind of whose lines states only `part` of itself."""
    look = f"<c:spPr><a:ln{PARTS[part]}</a:ln></c:spPr>"
    if kind == "axis lines":
        shown = AXES.replace('<c:delete val="1"/>', '<c:delete val="0"/>').replace('<c:tickLblPos val="nextTo"/>', f'<c:tickLblPos val="none"/>{look}')
        return columns(names, range(len(names))) + shown.replace('<c:axPos val="l"/>', f'<c:axPos val="l"/><c:majorGridlines>{look}</c:majorGridlines>')
    if kind == "high-low lines":
        bars = "".join(f"<c:{way}Bars>{look}</c:{way}Bars>" for way in ("up", "down"))
        drawn = stock(names, [None], None).replace("<c:hiLowLines/>", f'<c:hiLowLines>{look}</c:hiLowLines><c:upDownBars><c:gapWidth val="150"/>{bars}</c:upDownBars>')
        return drawn + AXES
    if kind == "marker lines":
        return lines(names, range(len(names)), None, 12).replace("</a:solidFill></c:spPr></c:marker>", f"</a:solidFill><a:ln{PARTS[part]}</a:ln></c:spPr></c:marker>") + AXES
    bars = f'<c:errBars><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="1"/><c:val val="3"/>{look}</c:errBars>'
    return columns(names, range(len(names)), bars) + AXES


# The view of a solid chart.
VIEW = '<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="1"/></c:view3D>'
def pairs(names, kind):
    """A scatter or a bubble chart: numbers across too, on two value axes."""
    bubble = kind == "bubble"
    data = lambda i: (  # noqa: E731
        f'<c:xVal>{numbers("Sheet1!$H$2:$H$5", (1, 2, 3, 4))}</c:xVal><c:yVal>{numbers("Sheet1!$B$2:$B$5", VALUES[i % 3])}</c:yVal>'
        + (f'<c:bubbleSize>{numbers("Sheet1!$I$2:$I$5", (1, 2, 1, 2))}</c:bubbleSize>' if bubble else "")
    )
    drawn = "".join(series(i, name, not bubble, data=data(i)) for i, name in enumerate(names))
    head = '<c:varyColors val="0"/>' if bubble else '<c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>'
    scale = '<c:bubbleScale val="50"/>' if bubble else ""
    return f"<c:{kind}Chart>{head}{drawn}{scale}{AXIS_IDS}</c:{kind}Chart>{crossed_axes()}"


def varied_pair(names):
    """A column and a line, each the only series of its group, both groups with points that vary."""
    vary = ('<c:varyColors val="0"/>', '<c:varyColors val="1"/>')
    return columns(names, (0,)).replace(*vary) + lines(names, (1,), None, 9).replace(*vary)


def doughnut(names):
    return (
        '<c:doughnutChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/>'
        f'<c:cat>{words(f"Sheet1!$A$2:$A${len(names) + 1}", names)}</c:cat>'
        f'<c:val>{numbers(f"Sheet1!$B$2:$B${len(names) + 1}", (18, 24, 21) * (len(names) // 3))}</c:val></c:ser>'
        '<c:firstSliceAng val="0"/><c:holeSize val="50"/></c:doughnutChart>'
    )


def plot(stated):
    names, strokes, mark = stated["names"], stated["strokes"], stated["mark"]
    if stated["kind"] == "one column and one line":
        return varied_pair(names) + AXES
    if stated["kind"].startswith("one "):
        kind = stated["kind"].removeprefix("one ")
        return varied(kind, names, stated["states"]) + axes_of(kind, stated["states"])
    return {
        "columns": lambda: columns(names, range(len(names))) + AXES,
        "lines": lambda: lines(names, range(len(names)), strokes, mark) + AXES,
        "radar": lambda: radar(names, "marker", strokes, mark) + AXES,
        "stock": lambda: stock(names, strokes, mark) + AXES,
        "area": lambda: areas(names) + AXES,
        "solid columns": lambda: solid_columns(names) + AXES,
        "solid lines": lambda: solid_lines(names) + AXES + DEPTH,
        "solid area": lambda: areas(names, "area3D") + AXES + DEPTH,
        "filled radar": lambda: radar(names, "filled") + AXES,
        "scatter": lambda: pairs(names, "scatter"),
        "bubble": lambda: pairs(names, "bubble"),
        "columns and a line": lambda: columns(names, (0, 1)) + lines(names, (2,), strokes, mark) + AXES,
        "lines and a trend": lambda: lines(names, (0, 1), None, None, trendline(*strokes[0])) + AXES,
        "columns and a trend": lambda: columns(names, (0, 1), trendline(*(strokes or [(1.5, None)])[0], stated.get("curve", "linear"), stated.get("period"))) + AXES,
        "nameless columns": lambda: nameless(columns(names, range(len(names)))) + AXES,
        "nameless columns and a trend": lambda: nameless(columns(names, (0, 1), trendline())) + AXES,
        "doughnut": lambda: doughnut(names),
        "bordered columns": lambda: bordered(columns(names, range(len(names))), strokes[0]) + AXES,
        "bordered doughnut": lambda: bordered(doughnut(names), strokes[0]),
        **{kind: lambda kind=kind: in_part(names, kind, strokes[0][1]) for kind in ("axis lines", "high-low lines", "marker lines", "error bars")},
    }[stated["kind"]]()


def layout(box):
    if box is None:
        return ""
    sides = "".join(f'<c:{side} val="{share}"/>' for side, share in zip("xywh", box))
    return f'<c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/>{sides}</c:manualLayout></c:layout>'


def titled(title):
    if title is None:
        return '<c:autoTitleDeleted val="1"/>'
    run = f'<a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>{title}</a:t></a:r></a:p>'
    return f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/>{run}</c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>'


def chart(stated):
    ea = f'<a:ea typeface="{stated["ea"]}"/>' if stated["ea"] else ""
    text = (
        f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{round(stated["size"] * 100)}"><a:latin typeface="{stated["face"]}"/>'
        f'{ea}</a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
    )
    states = stated.get("states", ())
    left_out = '<c:legendEntry><c:idx val="1"/><c:delete val="1"/></c:legendEntry>' if "left out" in states else ""
    system = "".join(f'<c:date1904 val="{int(year == "second")}"/>' for year in ("first", "second") if f"{year} dates" in states)
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}>{system}<c:roundedCorners val="0"/><c:chart>{titled(stated["title"])}{VIEW if "solid" in stated["kind"] else ""}<c:plotArea><c:layout/>'
        f'{plot(stated)}{filled(PLOT)}</c:plotArea><c:legend><c:legendPos val="{stated["pos"]}"/>{left_out}{layout(stated["box"])}<c:overlay val="0"/>'
        f'{filled(LEGEND) if stated["filled"] else ""}{text}</c:legend><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        "<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"
    ).encode()


def slide(number, stated):
    frame = (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(*stated["frame"], "p:xfrm")}<a:graphic><a:graphicData uri="{CHART_NS}"><c:chart xmlns:c="{CHART_NS}" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, f"../charts/chart{number}.xml"))
    return Slide(slide_xml(frame), rels, parts={f"ppt/charts/chart{number}.xml": (CHART_TYPE, chart(stated))})


def main():
    out = sys.argv[1]
    cases = CASES[int(sys.argv[2]) - 1 if len(sys.argv) > 2 else 0 :]
    os.makedirs(out, exist_ok=True)
    slides = [slide(i + 1, stated) for i, stated in enumerate(cases)]
    write_deck(BASE, os.path.join(out, "side-legend.pptx"), slides)
    print(len(slides), "slides")
    with open(os.path.join(out, "side-legend.json"), "w") as f:
        json.dump([{**stated, "colours": COLOURS[: len(stated["names"])]} for stated in cases], f, indent=1)


if __name__ == "__main__":
    main()
