"""Writes the chart plot area probe decks: column charts in a 864 x 384 px frame whose plot area,
chart title and axis titles are filled in colours of their own, so the boxes PowerPoint lays them
out in read back from its PDF. Each deck varies one part (an axis title, the chart title, the tick
labels) over sizes and faces.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx and <out dir>/slides.json, what each slide states.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import deck_at  # noqa: E402

# The last commit holding the fixture the decks are written over (its masters and theme: Calibri).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]

# The chart frame, EMU: 36 pt in from the slide's top-left, 648 x 288 pt (864 x 384 px), the
# feature deck's writer charts' size.
FRAME = (457200, 457200, 8229600, 3657600)

# Fill colours each box is read back by.
PLOT = "FF00FF"
TITLE = "00FF00"
BOTTOM = "00FFFF"
LEFT = "FFFF00"

SLIDE_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
SLIDE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
CATEGORIES = ["Q1", "Q2", "Q3", "Q4"]
SERIES = [("North", "4472C4", [18, 24, 21, 30]), ("South", "ED7D31", [12, 9, 15, 11]), ("East", "70AD47", [6, 8, 5, 9])]


def fill(rgb):
    return f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>'


def run_props(size, face, bold):
    attrs = (f' sz="{size * 100}"' if size else "") + (f' b="{int(bold)}"' if bold is not None else "")
    latin = f'<a:latin typeface="{face}"/>' if face else ""
    return attrs, latin


def title(text, size, face, bold, rgb, turned=False, lines=None, br=False, bare=False, run_bare=False, colour=None):
    """A title of `text` at `size` pt (unstated when None) in `face`, filled `rgb`. `lines`, where
    given, holds `(text, size)` for each paragraph in place of `text` and `size`; `br` sets the
    lines in one paragraph broken by `a:br`; `bare` states no paragraph properties and nothing
    but the language on the run, as the feature deck's writer charts do; `run_bare` states the
    size and face on the paragraph's `a:defRPr` alone; `colour` gives the `a:defRPr` a solid fill."""
    body = '<a:bodyPr rot="-5400000" vert="horz"/>' if turned else "<a:bodyPr/>"

    def run(t, sz):
        attrs, latin = run_props(None, None, None) if run_bare else run_props(sz, face, bold)
        return f'<a:r><a:rPr lang="en-US"{attrs}>{latin}</a:rPr><a:t>{t}</a:t></a:r>'

    def para(runs, sz):
        attrs, latin = run_props(sz, face, bold)
        solid = f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>' if colour else ""
        return f"<a:p><a:pPr><a:defRPr{attrs}>{solid}{latin}</a:defRPr></a:pPr>{runs}</a:p>"

    lines = lines or [(text, size)]
    if bare:
        paras = f'<a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>'
    elif br:
        paras = para('<a:br><a:rPr lang="en-US"/></a:br>'.join(run(t, sz) for t, sz in lines), lines[0][1])
    else:
        paras = "".join(para(run(t, sz), sz) for t, sz in lines)
    return (
        f"<c:title><c:tx><c:rich>{body}<a:lstStyle/>{paras}</c:rich></c:tx>"
        f'<c:overlay val="0"/>{fill(rgb)}</c:title>'
    )


def labels_txpr(size, face):
    attrs, latin = run_props(size, face, None)
    return f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr{attrs}>{latin}</a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'


def str_ref(ref, values):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return f'<c:strRef><c:f>{ref}</c:f><c:strCache><c:ptCount val="{len(values)}"/>{pts}</c:strCache></c:strRef>'


def num_ref(ref, values):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return (
        f"<c:numRef><c:f>{ref}</c:f><c:numCache><c:formatCode>General</c:formatCode>"
        f'<c:ptCount val="{len(values)}"/>{pts}</c:numCache></c:numRef>'
    )


SPACE_NO_FILL = "<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>"


def space_txpr(size):
    """The chart space's text properties stating `size` pt, or nothing when None."""
    if size is None:
        return ""
    return f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size * 100}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'


def chart(spec):
    """The chart part for one slide's `spec` (see `spec`)."""
    sers = ""
    scale = spec.get("scale", 1)
    categories = spec.get("categories") or CATEGORIES

    def scaled(v):
        v = round(v * scale, 6)
        return int(v) if v == int(v) else v

    for i, (name, rgb, values) in enumerate(SERIES):
        values = [scaled(v) for v in values]
        col = "BCD"[i]
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${col}$1", [name])}</c:tx>'
            f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>'
            f'<c:invertIfNegative val="0"/><c:cat>{str_ref("Sheet1!$A$2:$A$5", categories)}</c:cat>'
            f'<c:val>{num_ref(f"Sheet1!${col}$2:${col}$5", values)}</c:val></c:ser>'
        )
    shown = spec["labels"] is not None
    lab = spec["labels"] or {}

    def axis_tail(kind):
        if not shown:
            return '<c:delete val="1"/>'
        return '<c:delete val="0"/>'

    def ticks():
        if not shown:
            return '<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        return (
            '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
            + labels_txpr(lab.get("size"), lab.get("face"))
        )

    def axis_title(which):
        t = spec.get(which)
        if not t:
            return ""
        return title(t["text"], t.get("size"), t.get("face"), t.get("bold"), BOTTOM if which == "bottom" else LEFT,
                     turned=which == "left", lines=t.get("lines"), br=t.get("br", False), bare=t.get("bare", False),
                     run_bare=t.get("run_bare", False), colour=t.get("colour"))

    cat_ax = (
        f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling>{axis_tail("cat")}'
        f'<c:axPos val="{"l" if spec.get("bar") else "b"}"/>{axis_title("bottom")}{ticks()}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
        '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
    )
    val_ax = (
        f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="{scaled(40)}"/><c:min val="0"/></c:scaling>'
        f'{axis_tail("val")}<c:axPos val="{"b" if spec.get("bar") else "l"}"/><c:majorGridlines/>{axis_title("left")}'
        f'<c:numFmt formatCode="{spec.get("format", "General")}" sourceLinked="{0 if spec.get("format") else 1}"/>{ticks()}'
        f'<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="{scaled(10)}"/></c:valAx>'
    )
    top = spec.get("title")
    chart_title = (
        title(top["text"], top.get("size"), top.get("face"), top.get("bold"), TITLE, lines=top.get("lines"), br=top.get("br", False),
              bare=top.get("bare", False), run_bare=top.get("run_bare", False), colour=top.get("colour"))
        if top else ""
    )
    auto_deleted = '<c:autoTitleDeleted val="0"/>' if top else '<c:autoTitleDeleted val="1"/>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart>{chart_title}{auto_deleted}<c:plotArea><c:layout/>'
        f'<c:barChart><c:barDir val="{"bar" if spec.get("bar") else "col"}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
        f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{cat_ax}{val_ax}'
        f'{"" if spec.get("bare_plot") else fill(PLOT)}</c:plotArea>'
        '<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        f'{"" if spec.get("bare_space") else SPACE_NO_FILL}{space_txpr(spec.get("space_size"))}</c:chartSpace>'
    )


def slide_xml(frame):
    x, y, cx, cy = frame
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree>'
        '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p:xfrm>'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld>"
        "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def rels(*entries):
    body = "".join(f'<Relationship Id="{i}" Type="{t}" Target="{target}"/>' for i, t, target in entries)
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>'
    )


def write_deck(name, specs, base=None, frame=FRAME, part=None, default_style=None):
    """<name>.pptx over the base deck's masters (the fixture unless `base` names another), one
    chart slide per spec in `frame`, its chart part `part(spec)` (`chart` unless given), its
    presentation stating `default_style` as its `p:defaultTextStyle` where given."""
    zin = zipfile.ZipFile(base or deck_at(FIXTURES_COMMIT, BASE))
    zout = zipfile.ZipFile(os.path.join(OUT, name + ".pptx"), "w", zipfile.ZIP_DEFLATED)
    n = len(specs)
    for item in zin.infolist():
        name_ = item.filename
        if name_.startswith(("ppt/slides/", "ppt/charts/", "ppt/embeddings/", "ppt/notesSlides/")):
            continue
        data = zin.read(name_)
        if name_ in ("[Content_Types].xml", "ppt/_rels/presentation.xml.rels", "ppt/presentation.xml"):
            data = data.decode("utf-8")
        if name_ == "[Content_Types].xml":
            data = re.sub(r'<Override PartName="/ppt/(slides|charts|notesSlides)/[^"]+"[^>]*/>', "", data)
            over = "".join(
                f'<Override PartName="/ppt/slides/slide{i + 1}.xml" ContentType="{SLIDE_TYPE}"/>'
                f'<Override PartName="/ppt/charts/chart{i + 1}.xml" ContentType="{CHART_TYPE}"/>'
                for i in range(n)
            )
            data = data.replace("</Types>", over + "</Types>")
        elif name_ == "ppt/_rels/presentation.xml.rels":
            data = re.sub(rf'<Relationship Id="[^"]+" Type="{re.escape(SLIDE_REL)}"[^>]*/>', "", data)
            add = "".join(f'<Relationship Id="rIdProbe{i + 1}" Type="{SLIDE_REL}" Target="slides/slide{i + 1}.xml"/>' for i in range(n))
            data = data.replace("</Relationships>", add + "</Relationships>")
        elif name_ == "ppt/presentation.xml":
            ids = "".join(f'<p:sldId id="{256 + i}" r:id="rIdProbe{i + 1}"/>' for i in range(n))
            data, k = re.subn(r"<p:sldIdLst>.*?</p:sldIdLst>", f"<p:sldIdLst>{ids}</p:sldIdLst>", data, flags=re.S)
            assert k == 1
            # Sections name the base deck's slides.
            data = re.sub(r"<p:extLst>.*?</p:extLst>", "", data, flags=re.S)
            if default_style is not None:
                assert "<p:defaultTextStyle>" not in data
                data = data.replace("</p:presentation>", f"<p:defaultTextStyle>{default_style}</p:defaultTextStyle></p:presentation>")
        zout.writestr(item, data.encode("utf-8") if isinstance(data, str) else data)
    for i, spec in enumerate(specs):
        zout.writestr(f"ppt/slides/slide{i + 1}.xml", slide_xml(frame))
        zout.writestr(
            f"ppt/slides/_rels/slide{i + 1}.xml.rels",
            rels(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, f"../charts/chart{i + 1}.xml")),
        )
        zout.writestr(f"ppt/charts/chart{i + 1}.xml", (part or chart)(spec))
    zout.close()
    SLIDES[name] = specs


SLIDES = {}
FACES = ["Calibri", "Arial", "Times New Roman"]
SIZES = [8, 10, 14, 18, 24, 32]


def spec(**parts):
    base = {"labels": None, "title": None, "bottom": None, "left": None}
    base.update(parts)
    return base


# An axis title along the bottom alone, the axes deleted: its box over the frame's foot.
write_deck("bottom-title", [spec(bottom={"text": "Quarter", "size": s, "face": f, "bold": False}) for f in FACES for s in SIZES]
           + [spec(bottom={"text": "Quarter", "size": 18, "face": "Calibri", "bold": True}),
              spec(bottom={"text": "Quarter"})])
# An axis title up the left alone, turned.
write_deck("left-title", [spec(left={"text": "Sales", "size": s, "face": f, "bold": False}) for f in ["Calibri", "Arial"] for s in SIZES]
           + [spec(left={"text": "Sales"})])
# The chart title alone.
write_deck("chart-title", [spec(title={"text": "Chart Title Here", "size": s, "face": f, "bold": False}) for f in ["Calibri", "Arial"] for s in SIZES]
           + [spec(title={"text": "Chart Title Here"})])
# Tick labels shown, no titles, then with both axis titles.
write_deck("labels", [spec(labels={"size": s, "face": f}) for f in ["Calibri", "Arial"] for s in [8, 10, 14, 18, 24]]
           + [spec(labels={"size": s, "face": "Calibri"}, bottom={"text": "Quarter", "size": 14, "face": "Calibri", "bold": False},
                   left={"text": "Sales", "size": 14, "face": "Calibri", "bold": False}) for s in [10, 18]])

# The same parts in faces whose line metrics part where Calibri's, Arial's and Times New Roman's
# agree: Corbel and Consolas (hhea line gap, win extent apart from the hhea one), Aptos (typographic
# metrics asked for), Verdana, Cambria and Malgun Gothic.
OTHER_FACES = ["Corbel", "Consolas", "Aptos", "Verdana", "Cambria", "Malgun Gothic"]
write_deck("title-faces", [spec(bottom={"text": "Quarter", "size": s, "face": f, "bold": False}) for f in OTHER_FACES for s in [10, 18, 32]])
write_deck("label-faces", [spec(labels={"size": s, "face": f}) for f in ["Times New Roman"] + OTHER_FACES for s in [10, 18, 24]])

# A horizontal bar chart: its value labels along the bottom, its categories up the left.
write_deck("bar-labels", [spec(bar=True, labels={"size": s, "face": f}) for f in ["Calibri", "Arial", "Verdana"] for s in [10, 18, 24]])

# Nothing but the plot, its axes deleted: its area filled, unfilled (read from its bars), and
# unfilled in a chart space stating no `c:spPr`.
write_deck("bare-plot", [spec(), spec(bare_plot=True), spec(bare_plot=True, bare_space=True)])

# The feature deck's writer chart (`charts/stacked-column`) over the feature deck's own masters and
# default text style, in its own frame: as it is, its plot area and axis titles filled, and filled
# with its legend taken out.
FEATURE_DECK = os.path.join(HERE, "..", "..", "feature-deck", "feature-deck.pptx")
WRITER_CHART = zipfile.ZipFile(FEATURE_DECK).read("ppt/charts/chart1.xml").decode("utf-8")


def writer_chart(spec):
    xml = re.sub(r'<c:externalData r:id="[^"]+">.*?</c:externalData>', "", WRITER_CHART, flags=re.S)
    if spec["filled"]:
        xml = xml.replace("</c:valAx>", "</c:valAx>" + fill(PLOT), 1)
        cat, val = xml.split("<c:valAx>", 1)
        cat = cat.replace('<c:overlay val="0"/></c:title>', f'<c:overlay val="0"/>{fill(BOTTOM)}</c:title>', 1)
        val = val.replace('<c:overlay val="0"/></c:title>', f'<c:overlay val="0"/>{fill(LEFT)}</c:title>', 1)
        xml = cat + "<c:valAx>" + val
    if not spec["legend"]:
        xml = re.sub(r"<c:legend>.*?</c:legend>", "", xml, flags=re.S)
    return xml


write_deck("writer-chart", [{"filled": f, "legend": g} for f, g in [(False, True), (True, True), (True, False)]],
           base=FEATURE_DECK, frame=(457200, 1524000, 8229600, 3657600), part=writer_chart)

# The feature deck's `chart-effects/gradients-2` chart, which states nothing but the plot, as it
# is and with its plot area filled.
GRADIENT_CHART = zipfile.ZipFile(FEATURE_DECK).read("ppt/charts/chart54.xml").decode("utf-8")


def gradient_chart(spec):
    if spec["filled"]:
        return GRADIENT_CHART.replace("</c:valAx>", "</c:valAx>" + fill(PLOT), 1)
    return GRADIENT_CHART


write_deck("gradient-chart", [{"filled": False}, {"filled": True}], base=FEATURE_DECK,
           frame=(457200, 1524000, 8382000, 4381500), part=gradient_chart)

# Sizes no part states: a chart title, an axis title and tick labels stating none, over the
# fixture's masters (whose presentation states no default text style) and over presentations whose
# default text style states 14 or 24 pt at its first level, or 24 pt in `a:defPPr` alone; then the
# chart title over a chart space stating 14 pt in its own text properties; then the two titles
# stating no paragraph properties at all.
UNSTATED = [spec(title={"text": "Chart Title Here"}), spec(bottom={"text": "Quarter"}), spec(labels={}),
            spec(title={"text": "Chart Title Here"}, labels={}, space_size=14),
            spec(title={"text": "Chart Title Here", "bare": True}), spec(bottom={"text": "Quarter", "bare": True})]


def default_style(lvl1=None, defppr=None):
    attrs = lambda sz: f' sz="{sz * 100}"' if sz else ""
    return (f'<a:defPPr><a:defRPr lang="en-US"{attrs(defppr)}/></a:defPPr>'
            f'<a:lvl1pPr marL="0" algn="l" defTabSz="914400"><a:defRPr{attrs(lvl1)} kern="1200">'
            '<a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
            '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl1pPr>')


write_deck("unstated-none", UNSTATED)
write_deck("unstated-14", UNSTATED, default_style=default_style(lvl1=14))
write_deck("unstated-24", UNSTATED, default_style=default_style(lvl1=24))
write_deck("unstated-defppr-24", UNSTATED, default_style=default_style(defppr=24))

# The value labels' band up the left with labels of other widths: one digit, two, four and six,
# and two decimals, in four faces at three sizes; then a horizontal bar chart's category labels,
# short and long.
WIDTHS = [{"scale": 0.1}, {"scale": 1}, {"scale": 100}, {"scale": 10000}, {"scale": 1, "format": "0.00"}]
write_deck("label-widths", [spec(labels={"size": s, "face": f}, **w) for f in ["Calibri", "Arial", "Verdana", "Times New Roman"]
                            for s in [10, 18, 24] for w in WIDTHS]
           + [spec(bar=True, labels={"size": s, "face": f}, categories=c) for f in ["Calibri", "Arial"] for s in [10, 18]
              for c in [["A", "B", "C", "D"], ["North region", "South", "East coast", "West"]]])

# A Latin axis title, and tick labels, set in East Asian faces PowerPoint bundles.
EA_FACES = ["Malgun Gothic", "Batang", "Gulim", "Meiryo", "MingLiU", "MS Gothic", "MS PGothic", "MS Mincho",
            "SimHei", "SimSun", "Yu Gothic", "Yu Mincho"]
write_deck("ea-title-faces", [spec(bottom={"text": "Quarter", "size": s, "face": f, "bold": False}) for f in EA_FACES for s in [10, 18, 32]])
write_deck("ea-label-faces", [spec(labels={"size": 18, "face": f}) for f in EA_FACES])

# Titles of more than one line: two paragraphs at three sizes, three paragraphs, paragraphs of
# two sizes, axis titles of two paragraphs, a line break inside one paragraph, and one long line.
TWO = lambda s: [("Chart Title Here", s), ("Second Line", s)]
write_deck("multi-line", [spec(title={"text": "", "face": f, "bold": False, "lines": TWO(s)}) for f in ["Calibri", "Arial"] for s in [10, 18, 32]]
           + [spec(title={"text": "", "face": "Calibri", "bold": False, "lines": TWO(18) + [("Third Line", 18)]}),
              spec(title={"text": "", "face": "Calibri", "bold": False, "lines": [("Chart Title Here", 12), ("Second Line", 24)]}),
              spec(title={"text": "", "face": "Calibri", "bold": False, "lines": [("Chart Title Here", 24), ("Second Line", 12)]}),
              spec(title={"text": "", "face": "Calibri", "bold": False, "lines": TWO(18), "br": True}),
              spec(title={"text": "Quarterly sales by region for the whole of the financial year two thousand twenty six",
                          "size": 32, "face": "Calibri", "bold": False})]
           + [spec(**{k: {"text": "", "face": f, "bold": False, "lines": [("Quarter", 18), ("Second Line", 18)]}})
              for k in ["bottom", "left"] for f in ["Calibri", "Arial"]])

# Titles stating paragraph defaults but no size, and one stating no paragraph properties, under
# chart spaces stating 8, 12, 18 and 24 pt in their text properties.
write_deck("space-sizes", [spec(space_size=z, **part) for z in [8, 12, 18, 24]
                           for part in [{"title": {"text": "Chart Title Here"}}, {"bottom": {"text": "Quarter"}},
                                        {"left": {"text": "Sales"}}, {"title": {"text": "Chart Title Here", "bare": True}}]])

# Chart titles long enough to break, made of one-letter words so the break falls within a word's
# width of the limit: at 10 and 18 pt, in the 864 px frame and in one 480 px wide.
LONG = " ".join(["i"] * 400)
WRAPS = [spec(title={"text": LONG, "size": z, "face": "Calibri", "bold": False}) for z in [10, 18]]
write_deck("title-wrap", WRAPS)
write_deck("title-wrap-narrow", WRAPS, frame=(457200, 457200, 4572000, 3657600))

# The feature deck's effect charts as they are and with their plot areas filled, to read where
# PowerPoint ends their bars and clips their effects: chart-effects/style-3 (chart45),
# series-column (chart46), soft-edge-column (chart49), scope-column (chart52) and gradients-1
# (chart53).
EFFECT_CHARTS = ["chart45", "chart46", "chart49", "chart52", "chart53"]


def effect_chart(spec):
    xml = zipfile.ZipFile(FEATURE_DECK).read(f"ppt/charts/{spec['chart']}.xml").decode("utf-8")
    xml = re.sub(r'<c:externalData r:id="[^"]+">.*?</c:externalData>', "", xml, flags=re.S)
    if spec["filled"]:
        assert "</c:valAx><c:spPr>" not in xml
        xml = xml.replace("</c:valAx>", "</c:valAx>" + fill(PLOT), 1)
        if "xmlns:a=" not in xml:
            xml = xml.replace("<c:chartSpace ", '<c:chartSpace xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" ', 1)
    return xml


write_deck("effect-charts", [{"chart": c, "filled": f} for c in EFFECT_CHARTS for f in [False, True]], base=FEATURE_DECK,
           frame=(457200, 1524000, 8382000, 4381500), part=effect_chart)

# Titles whose paragraph defaults state attributes but no `b`: a size, a face, both, a colour,
# and the size and face on the paragraph alone with a bare run; then `b="0"` stated and nothing
# stated, the two forms whose weight is read already.
DEFAULTS = [{}] + [part for f in ["Calibri", "Arial"] for part in [
    {"size": 14}, {"face": f}, {"size": 14, "face": f}, {"size": 14, "face": f, "run_bare": True},
    {"size": 14, "face": f, "bold": False}]] + [{"colour": "C00000"}, {"size": 14, "colour": "C00000"}]
write_deck("defrpr-bold", [spec(**{k: dict(text=text, **d)}) for k, text in [("title", "Chart Title Here"), ("bottom", "Quarter")]
                           for d in DEFAULTS]
           + [spec(left=dict(text="Sales", **d)) for d in [{"size": 14}, {"size": 14, "face": "Arial"}]])

# Which of the series and the axis lines and tick marks PowerPoint draws on top: a column chart
# (the T23 reading's kind), a horizontal bar chart, a line lying on both axes (first point on the
# value axis with `crossBetween` midCat, the others at 0 on the category axis but one), an area
# chart and a stacked area chart. The axis lines are 4 pt red with crossing tick marks, the
# gridlines blue, the series green, and every path of the page is recorded.
AXIS = "FF0000"
GRID = "0000FF"
SERIES_RGB = ["00B050", "00B0F0"]


def ordered_chart(spec):
    kind = spec["kind"]
    line = kind == "line"
    values = [[0, 0, 30, 0], [0, 10, 5, 0]] if line else [[18, 24, 21, 30], [12, 9, 15, 11]]
    sers = ""
    for i, vals in enumerate(values[: 1 if line else 2]):
        look = (f'<c:spPr><a:ln w="76200" cap="flat"><a:solidFill><a:srgbClr val="{SERIES_RGB[i]}"/></a:solidFill></a:ln></c:spPr>'
                '<c:marker><c:symbol val="none"/></c:marker>' if line else
                f'<c:spPr><a:solidFill><a:srgbClr val="{SERIES_RGB[i]}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>')
        tail = '<c:smooth val="0"/>' if line else ""
        inv = '<c:invertIfNegative val="0"/>' if kind in ("col", "bar") else ""
        sers += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${"BC"[i]}$1", [f"S{i + 1}"])}</c:tx>'
                 f'{look}{inv}<c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat>'
                 f'<c:val>{num_ref(f"Sheet1!${"BC"[i]}$2:${"BC"[i]}$5", vals)}</c:val>{tail}</c:ser>')
    axes = '<c:axId val="1"/><c:axId val="2"/>'
    if kind in ("col", "bar"):
        plot = (f'<c:barChart><c:barDir val="{kind}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
                f'<c:gapWidth val="150"/>{axes}</c:barChart>')
    elif line:
        plot = f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/>{axes}</c:lineChart>'
    else:
        grouping = "stacked" if kind == "stacked-area" else "standard"
        plot = f'<c:areaChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{sers}{axes}</c:areaChart>'
    axis_ln = f'<c:spPr><a:ln w="50800"><a:solidFill><a:srgbClr val="{AXIS}"/></a:solidFill></a:ln></c:spPr>'
    grid = f'<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{GRID}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>'
    ticks = '<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
    bar = kind == "bar"
    cat_ax = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
              f'<c:axPos val="{"l" if bar else "b"}"/>{ticks}{axis_ln}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
              '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>')
    between = "midCat" if line else "between"
    val_ax = (f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
              f'<c:delete val="0"/><c:axPos val="{"b" if bar else "l"}"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>'
              f'{ticks}{axis_ln}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{between}"/>'
              '<c:majorUnit val="10"/></c:valAx>')
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'{plot}{cat_ax}{val_ax}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            f'{SPACE_NO_FILL}</c:chartSpace>')


write_deck("axis-order", [{"kind": k} for k in ["col", "bar", "line", "area", "stacked-area"]], part=ordered_chart)

# Axis titles up the left taller than a fifth of the frame's height (76.8 px) or width (172.8 px
# here, 96 px in a 480 px wide frame): 32 pt Latin text in Malgun Gothic of one, two and three
# paragraphs and in Calibri of two, three and four; then titles along the bottom of three 18 pt
# and two 32 pt paragraphs in Calibri, whose boxes pass a fifth of the height in a Latin face.
TALL = ([spec(left={"text": "", "face": "Malgun Gothic", "bold": False, "lines": [("Sales", 32)] * n}) for n in [1, 2, 3]]
        + [spec(left={"text": "", "face": "Calibri", "bold": False, "lines": [("Sales", 32)] * n}) for n in [2, 3, 4]]
        + [spec(bottom={"text": "", "face": "Calibri", "bold": False, "lines": [("Quarter", z)] * n}) for z, n in [(18, 3), (32, 2)]])
# In the 480 px wide frame, single lines taller than the cap: 48 pt in Malgun Gothic and 72 pt in
# Calibri up the left, 48 pt in Calibri along the bottom.
ONE = [spec(left={"text": "Sales", "size": z, "face": f, "bold": False}) for f, z in [("Malgun Gothic", 48), ("Calibri", 72)]] \
    + [spec(bottom={"text": "Quarter", "size": 48, "face": "Calibri", "bold": False})]
write_deck("left-cap", TALL)
write_deck("left-cap-narrow", TALL + ONE, frame=(457200, 457200, 4572000, 3657600))

# Combination charts' draw order: a column chart and a 6 pt line lying on the category axis
# (values 0, 0, 30, 0, as `axis-order`'s line), and an area chart and the line, each pair on one
# pair of axes and with the line on a second pair whose value axis stands on the right; then a
# column chart over an area chart on one pair. The first pair's axis lines are 4 pt red with
# crossing tick marks, the second pair's value axis line 4 pt orange, the gridlines blue, the
# columns green, the areas violet, the line cyan; every path of the page is recorded.
SECOND_AXIS = "FF8000"
SECOND_CAT = "808000"
AREA_RGB = "7030A0"
LINE_RGB = "00B0F0"


def combo_chart(spec):
    first, second = spec["kinds"]
    secondary = spec["secondary"]

    def ser(i, kind):
        col = "BC"[i]
        if kind == "line":
            look = (f'<c:spPr><a:ln w="76200" cap="flat"><a:solidFill><a:srgbClr val="{LINE_RGB}"/></a:solidFill></a:ln></c:spPr>'
                    '<c:marker><c:symbol val="none"/></c:marker>')
            vals = [0, 0, 30, 0]
        else:
            rgb = SERIES_RGB[0] if kind == "col" else AREA_RGB
            look = f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>'
            vals = [18, 24, 21, 30] if kind == "col" else [12, 20, 26, 16]
        inv = '<c:invertIfNegative val="0"/>' if kind == "col" else ""
        tail = '<c:smooth val="0"/>' if kind == "line" else ""
        return (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${col}$1", [f"S{i + 1}"])}</c:tx>'
                f'{look}{inv}<c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat>'
                f'<c:val>{num_ref(f"Sheet1!${col}$2:${col}$5", vals)}</c:val>{tail}</c:ser>')

    def group(i, kind, axes):
        ids = "".join(f'<c:axId val="{a}"/>' for a in axes)
        if kind == "col":
            return (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser(i, kind)}'
                    f'<c:gapWidth val="150"/>{ids}</c:barChart>')
        if kind == "line":
            return f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser(i, kind)}<c:marker val="1"/>{ids}</c:lineChart>'
        return f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser(i, kind)}{ids}</c:areaChart>'

    def ln(rgb):
        return f'<c:spPr><a:ln w="50800"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>'

    grid = f'<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{GRID}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>'
    ticks = '<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
    plots = group(0, first, (1, 2)) + group(1, second, (3, 4) if secondary else (1, 2))
    axes = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
            f'<c:axPos val="b"/>{ticks}{ln(AXIS)}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
            '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
            f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
            f'<c:delete val="0"/><c:axPos val="l"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>'
            f'{ticks}{ln(AXIS)}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/>'
            '<c:majorUnit val="10"/></c:valAx>')
    second_cat = spec.get("second_cat")
    if secondary and second_cat:
        # The second pair's category axis drawn, its line olive with crossing tick marks.
        axes += (f'<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
                 f'<c:axPos val="{second_cat}"/>{ticks}{ln(SECOND_CAT)}'
                 '<c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'
                 '<c:noMultiLvlLbl val="0"/></c:catAx>'
                 f'<c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
                 f'<c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/>{ticks}{ln(SECOND_AXIS)}'
                 '<c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>')
    elif secondary:
        axes += (f'<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/>'
                 '<c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
                 '<c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'
                 '<c:noMultiLvlLbl val="0"/></c:catAx>'
                 f'<c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
                 f'<c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/>{ticks}{ln(SECOND_AXIS)}'
                 '<c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>')
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'{plots}{axes}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            f'{SPACE_NO_FILL}</c:chartSpace>')


write_deck("combo-order", [{"kinds": k, "secondary": s} for k, s in [
    (("col", "line"), False), (("col", "line"), True), (("area", "line"), False), (("area", "line"), True),
    (("area", "col"), False)]], part=combo_chart)

# Data labels against the axis lines: an area chart, a stacked area chart, a column chart and a
# line chart whose labels are filled yellow with a black border, so each label is a path of its
# own, at values small enough (2 and 3 of 40) for the label to straddle the 4 pt red category
# axis line; the area chart again under `midCat`, its first label straddling the value axis
# line too. Every path and every text of the page is recorded with its place in the page's
# content stream.
LABEL_RGB = "FFFF00"


def labelled_chart(spec):
    kind = spec["kind"]
    line = kind == "line"
    values = [[2, 3, 2, 3], [3, 2, 3, 2]]
    dlbls = (f'<c:dLbls><c:spPr><a:solidFill><a:srgbClr val="{LABEL_RGB}"/></a:solidFill>'
             '<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr>'
             '<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/>'
             '<c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>')
    sers = ""
    count = 1 if kind in ("area", "line", "area-midcat") else 2
    for i, vals in enumerate(values[:count]):
        if line:
            look = (f'<c:spPr><a:ln w="28575" cap="flat"><a:solidFill><a:srgbClr val="{SERIES_RGB[i]}"/></a:solidFill></a:ln></c:spPr>'
                    '<c:marker><c:symbol val="none"/></c:marker>')
        else:
            look = f'<c:spPr><a:solidFill><a:srgbClr val="{SERIES_RGB[i]}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>'
        inv = '<c:invertIfNegative val="0"/>' if kind == "col" else ""
        tail = '<c:smooth val="0"/>' if line else ""
        sers += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${"BC"[i]}$1", [f"S{i + 1}"])}</c:tx>'
                 f'{look}{inv}{dlbls}<c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat>'
                 f'<c:val>{num_ref(f"Sheet1!${"BC"[i]}$2:${"BC"[i]}$5", vals)}</c:val>{tail}</c:ser>')
    axes = '<c:axId val="1"/><c:axId val="2"/>'
    if kind == "col":
        plot = (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
                f'<c:gapWidth val="150"/>{axes}</c:barChart>')
    elif line:
        plot = f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/>{axes}</c:lineChart>'
    else:
        grouping = "stacked" if kind == "stacked-area" else "standard"
        plot = f'<c:areaChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{sers}{axes}</c:areaChart>'
    axis_ln = f'<c:spPr><a:ln w="50800"><a:solidFill><a:srgbClr val="{AXIS}"/></a:solidFill></a:ln></c:spPr>'
    grid = f'<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{GRID}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>'
    ticks = '<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
    between = "midCat" if kind == "area-midcat" else "between"
    cat_ax = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
              f'<c:axPos val="b"/>{ticks}{axis_ln}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
              '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>')
    val_ax = (f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
              f'<c:delete val="0"/><c:axPos val="l"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>'
              f'{ticks}{axis_ln}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{between}"/>'
              '<c:majorUnit val="10"/></c:valAx>')
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'{plot}{cat_ax}{val_ax}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            f'{SPACE_NO_FILL}</c:chartSpace>')


write_deck("label-order", [{"kind": k} for k in ["area", "stacked-area", "area-midcat", "col", "line"]], part=labelled_chart)

# The title of a value axis on the right: a column chart on the first pair and a line on a second
# pair whose value axis stands on the right with a title filled orange, read as the left title is.
# Sizes 10, 18 and 32 pt in Calibri turned as PowerPoint writes it (`rot` -5400000); 18 pt turned
# the other way (5400000) and stating no turn; the second axis's labels left out
# (`tickLblPos` none); two, three and four 32 pt paragraphs (the cap at a fifth of the width);
# and the 18 pt title beside a title up the left. In the 480 px frame, the paragraphs again and
# one 72 pt line.
RIGHT = "FF8000"


def right_title_chart(spec):
    t = spec.get("right")
    tx = ""
    if t is not None:
        body = {None: "<a:bodyPr/>", -90: '<a:bodyPr rot="-5400000" vert="horz"/>', 90: '<a:bodyPr rot="5400000" vert="horz"/>'}[t.get("turn", -90)]
        tx = title(t.get("text", ""), t.get("size"), "Calibri", False, RIGHT, turned=True, lines=t.get("lines"))
        tx = tx.replace('<a:bodyPr rot="-5400000" vert="horz"/>', body, 1)
    left = spec.get("left")
    left_tx = title(left, 18, "Calibri", False, LEFT, turned=True) if left else ""
    sers = ""
    for i, (name, rgb, values) in enumerate(SERIES[:2]):
        col = "BC"[i]
        look = (f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/>' if i == 0 else
                f'<c:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>')
        sers += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${col}$1", [name])}</c:tx>{look}'
                 f'<c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat><c:val>{num_ref(f"Sheet1!${col}$2:${col}$5", values)}</c:val>'
                 f'{"<c:smooth val=\"0\"/>" if i else ""}</c:ser>')
    first, second = sers.split("</c:ser>", 1)
    first += "</c:ser>"
    lbl = labels_txpr(10, "Calibri")
    right_lbl = labels_txpr(*spec["right_labels"]) if "right_labels" in spec else lbl
    right_pos = "none" if spec.get("no_labels") else "nextTo"
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{first}'
            '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'
            f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{second}<c:marker val="1"/>'
            '<c:axId val="3"/><c:axId val="4"/></c:lineChart>'
            '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>'
            f'<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{lbl}<c:crossAx val="2"/>'
            '<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
            '<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
            f'<c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/>{left_tx}<c:numFmt formatCode="General" sourceLinked="1"/>'
            f'<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{lbl}<c:crossAx val="1"/>'
            '<c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>'
            '<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/>'
            '<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="4"/>'
            '<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
            '<c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
            f'<c:delete val="0"/><c:axPos val="r"/>{tx}<c:numFmt formatCode="General" sourceLinked="1"/>'
            f'<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{right_pos}"/>{right_lbl}<c:crossAx val="3"/>'
            '<c:crosses val="max"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>'
            f'{fill(PLOT)}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            f'{SPACE_NO_FILL}</c:chartSpace>')


PARAS = [{"right": {"lines": [("Rate", 32)] * n}} for n in [2, 3, 4]]
write_deck("right-title", [{"right": {"text": "Rate", "size": z}} for z in [10, 18, 32]]
           + [{"right": {"text": "Rate", "size": 18, "turn": t}} for t in [90, None]]
           + [{"right": {"text": "Rate", "size": 18}, "no_labels": True}]
           + PARAS + [{"right": {"text": "Rate", "size": 18}, "left": "Sales"}], part=right_title_chart)
write_deck("right-title-narrow", PARAS + [{"right": {"text": "Rate", "size": 72}}],
           frame=(457200, 457200, 4572000, 3657600), part=right_title_chart)

# The band of a value axis up the right at label sizes other than 10 pt and without a title,
# and its title where the axis draws no labels at sizes other than 18 pt: labels of 18 and 24 pt
# in Calibri and 18 pt in Arial under an 18 pt title; labels of 10 and 18 pt under no title; no
# labels under titles of 10 and 32 pt and under none. The left labels stay 10 pt Calibri.
write_deck("right-labels", [{"right": {"text": "Rate", "size": 18}, "right_labels": [z, f]}
                            for z, f in [(18, "Calibri"), (24, "Calibri"), (18, "Arial")]]
           + [{"right_labels": [z, "Calibri"]} for z in [10, 18]]
           + [{"right": {"text": "Rate", "size": z}, "no_labels": True} for z in [10, 32]]
           + [{"no_labels": True}], part=right_title_chart)

# The second pair's category axis drawn in a combination: a column chart and an area chart with
# the line on a second pair whose category axis is drawn with an olive 4 pt line, crossing tick
# marks and labels, along the bottom and once stating the top; every path and text is recorded.
write_deck("second-cat", [{"kinds": k, "secondary": True, "second_cat": p} for k, p in [
    (("col", "line"), "b"), (("area", "line"), "b"), (("col", "line"), "t")]], part=combo_chart)

# A scatter or stock chart as the first pair's only chart in a combination, so its axes are the
# ones the plot draws: a scatter (a 6 pt cyan line through filled labels) with columns or an area
# on a second pair, a stock chart (cyan high-low lines) with columns on a second pair, columns
# with a stock chart on a second pair as Excel writes a volume chart, and the scatter and the
# stock chart alone. The first pair's axis lines are 4 pt red, the second value axis's orange.
STOCK = [[30, 32, 28, 35], [10, 12, 8, 15], [20, 25, 18, 30]]


def furniture_chart(spec):
    kind = spec["kind"]
    ticks = '<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
    grid = f'<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{GRID}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>'

    def ln(rgb):
        return f'<c:spPr><a:ln w="50800"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>'

    dlbls = (f'<c:dLbls><c:spPr><a:solidFill><a:srgbClr val="{LABEL_RGB}"/></a:solidFill>'
             '<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr>'
             '<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/>'
             '<c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>')
    cats = f'<c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat>'

    def ser(i, look, body, tail=""):
        col = "BCDE"[i]
        return (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${col}$1", [f"S{i + 1}"])}</c:tx>'
                f'{look}{body}{tail}</c:ser>')

    def scatter(axes):
        look = (f'<c:spPr><a:ln w="76200" cap="flat"><a:solidFill><a:srgbClr val="{LINE_RGB}"/></a:solidFill></a:ln></c:spPr>'
                '<c:marker><c:symbol val="none"/></c:marker>')
        body = (f'{dlbls}<c:xVal>{num_ref("Sheet1!$A$2:$A$5", [1, 2, 3, 4])}</c:xVal>'
                f'<c:yVal>{num_ref("Sheet1!$B$2:$B$5", [0, 0, 30, 0])}</c:yVal>')
        return (f'<c:scatterChart><c:scatterStyle val="{spec.get("style", "lineMarker")}"/><c:varyColors val="0"/>{ser(0, look, body, "<c:smooth val=\"0\"/>")}'
                f'<c:axId val="{axes[0]}"/><c:axId val="{axes[1]}"/></c:scatterChart>')

    def column(i, axes):
        look = f'<c:spPr><a:solidFill><a:srgbClr val="{SERIES_RGB[0]}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr><c:invertIfNegative val="0"/>'
        body = f'{cats}<c:val>{num_ref("Sheet1!$B$2:$B$5", [18, 24, 21, 30])}</c:val>'
        return (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser(i, look, body)}'
                f'<c:gapWidth val="150"/><c:axId val="{axes[0]}"/><c:axId val="{axes[1]}"/></c:barChart>')

    def area(i, axes):
        look = f'<c:spPr><a:solidFill><a:srgbClr val="{AREA_RGB}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>'
        body = f'{cats}<c:val>{num_ref("Sheet1!$B$2:$B$5", [12, 20, 26, 16])}</c:val>'
        return (f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser(i, look, body)}'
                f'<c:axId val="{axes[0]}"/><c:axId val="{axes[1]}"/></c:areaChart>')

    def stock(first, axes):
        look = '<c:spPr><a:ln w="19050"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>'
        sers = "".join(ser(first + k, look, f'{cats}<c:val>{num_ref(f"Sheet1!${"BCDE"[first + k]}$2:${"BCDE"[first + k]}$5", v)}</c:val>',
                           "<c:smooth val=\"0\"/>") for k, v in enumerate(STOCK))
        hl = f'<c:hiLowLines><c:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="{LINE_RGB}"/></a:solidFill></a:ln></c:spPr></c:hiLowLines>'
        return f'<c:stockChart>{sers}{hl}<c:axId val="{axes[0]}"/><c:axId val="{axes[1]}"/></c:stockChart>'

    def val_ax(i, cross, pos, line, scale="<c:max val=\"40\"/><c:min val=\"0\"/>", unit=10, gridlines=True,
               crosses="autoZero", between="between"):
        return (f'<c:valAx><c:axId val="{i}"/><c:scaling><c:orientation val="minMax"/>{scale}</c:scaling>'
                f'<c:delete val="0"/><c:axPos val="{pos}"/>{grid if gridlines else ""}<c:numFmt formatCode="General" sourceLinked="1"/>'
                f'{ticks}{ln(line)}<c:crossAx val="{cross}"/><c:crosses val="{crosses}"/><c:crossBetween val="{between}"/>'
                f'<c:majorUnit val="{unit}"/></c:valAx>')

    def cat_ax(i, cross, deleted=False):
        drawn = '<c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>' \
            if deleted else f'<c:delete val="0"/><c:axPos val="b"/>{ticks}{ln(AXIS)}'
        return (f'<c:catAx><c:axId val="{i}"/><c:scaling><c:orientation val="minMax"/></c:scaling>{drawn}'
                f'<c:crossAx val="{cross}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/>'
                '<c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>')

    x_scale = '<c:max val="5"/><c:min val="0"/>'
    second = cat_ax(3, 4, deleted=True) + val_ax(4, 3, "r", SECOND_AXIS, gridlines=False, crosses="max")
    if kind in ("scatter+col", "scatter+area"):
        plots = scatter((1, 2)) + (column(1, (3, 4)) if kind == "scatter+col" else area(1, (3, 4)))
        axes = (val_ax(1, 2, "b", AXIS, scale=x_scale, unit=1, gridlines=False, between="midCat")
                + val_ax(2, 1, "l", AXIS, between="midCat") + second)
    elif kind == "scatter":
        plots = scatter((1, 2))
        axes = (val_ax(1, 2, "b", AXIS, scale=x_scale, unit=1, gridlines=False, between="midCat")
                + val_ax(2, 1, "l", AXIS, between="midCat"))
    elif kind == "stock+col":
        plots = stock(0, (1, 2)) + column(3, (3, 4))
        axes = cat_ax(1, 2) + val_ax(2, 1, "l", AXIS) + second
    elif kind == "col+stock":
        plots = column(0, (1, 2)) + stock(1, (3, 4))
        axes = cat_ax(1, 2) + val_ax(2, 1, "l", AXIS) + second
    else:
        plots = stock(0, (1, 2))
        axes = cat_ax(1, 2) + val_ax(2, 1, "l", AXIS)
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'{plots}{axes}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            f'{SPACE_NO_FILL}</c:chartSpace>')


write_deck("scatter-stock", [{"kind": k} for k in ["scatter+col", "scatter+area", "stock+col", "col+stock", "scatter", "stock"]],
           part=furniture_chart)

# Data labels of several line series: two and three 6 pt lines crossing each other (cyan, green,
# violet), each series' labels filled a colour of their own (yellow, gold, pink), without markers
# and with square markers filled dark red; then two scatter series with markers and labels.
LINE_SERIES = [("00B0F0", "FFFF00", [5, 30, 10, 35]), ("00B050", "FFC000", [30, 8, 32, 12]), ("7030A0", "FF66CC", [18, 18, 18, 18])]
MARKER_RGB = "C00000"


def line_labels_chart(spec):
    n, markers, scatter = spec["series"], spec["markers"], spec.get("scatter", False)
    sers = ""
    for i, (rgb, label, vals) in enumerate(LINE_SERIES[:n]):
        col = "BCD"[i]
        marker = (f'<c:marker><c:symbol val="square"/><c:size val="9"/><c:spPr><a:solidFill><a:srgbClr val="{MARKER_RGB}"/>'
                  '</a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker>' if markers else '<c:marker><c:symbol val="none"/></c:marker>')
        if spec.get("marker") == "unstated":
            marker = ""
        elif spec.get("marker") == "none":
            marker = '<c:marker><c:symbol val="none"/></c:marker>'
        look = f'<c:spPr><a:ln w="{spec.get("lw", 76200)}" cap="flat"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>{marker}'
        if spec.get("bare"):
            look = marker
        dlbls = (f'<c:dLbls><c:spPr><a:solidFill><a:srgbClr val="{label}"/></a:solidFill>'
                 '<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr>'
                 f'<c:dLblPos val="{spec.get("pos", "ctr")}"/><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/>'
                 '<c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>')
        if scatter:
            data = (f'<c:xVal>{num_ref("Sheet1!$A$2:$A$5", [1, 2, 3, 4])}</c:xVal>'
                    f'<c:yVal>{num_ref(f"Sheet1!${col}$2:${col}$5", vals)}</c:yVal>')
        else:
            data = f'<c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat><c:val>{num_ref(f"Sheet1!${col}$2:${col}$5", vals)}</c:val>'
        sers += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${col}$1", [f"S{i + 1}"])}</c:tx>'
                 f'{look}{dlbls}{data}<c:smooth val="{1 if spec.get("style") in ("smooth", "smoothMarker") else 0}"/></c:ser>')
    axis_ln = f'<c:spPr><a:ln w="50800"><a:solidFill><a:srgbClr val="{AXIS}"/></a:solidFill></a:ln></c:spPr>'
    grid = f'<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{GRID}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>'
    ticks = '<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
    y_ax = (f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
            f'<c:delete val="0"/><c:axPos val="l"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>'
            f'{ticks}{axis_ln}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{"midCat" if scatter else "between"}"/>'
            '<c:majorUnit val="10"/></c:valAx>')
    if scatter:
        plot = f'<c:scatterChart><c:scatterStyle val="{spec.get("style", "lineMarker")}"/><c:varyColors val="0"/>{sers}<c:axId val="1"/><c:axId val="2"/></c:scatterChart>'
        x_ax = (f'<c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/><c:max val="5"/><c:min val="0"/></c:scaling>'
                f'<c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/>{ticks}{axis_ln}'
                '<c:crossAx val="2"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/><c:majorUnit val="1"/></c:valAx>')
    else:
        plot = f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart>'
        x_ax = (f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
                f'<c:axPos val="b"/>{ticks}{axis_ln}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
                '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>')
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'{plot}{x_ax}{y_ax}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            f'{SPACE_NO_FILL}</c:chartSpace>')


write_deck("line-labels", [{"series": n, "markers": m} for n, m in [(2, False), (2, True), (3, True)]]
           + [{"series": 2, "markers": True, "scatter": True}], part=line_labels_chart)

# Scatter labels without markers: two scatter series (6 pt lines, labels filled) under each
# scatterStyle with the series' markers unstated, `none` or square, and the label positions.
SCATTER_LABEL_SPECS = (
    [{"series": 2, "markers": False, "scatter": True, "style": st, "marker": mk}
     for st in ("line", "smooth", "lineMarker", "smoothMarker", "marker")
     for mk in ("unstated", "none", "square")]
    + [{"series": 2, "markers": False, "scatter": True, "style": "line", "marker": "none", "pos": pos}
       for pos in ("t", "b", "l", "r")]
    + [{"series": 2, "markers": False, "scatter": True, "style": st, "marker": "unstated", "bare": True}
       for st in ("line", "smooth", "lineMarker", "smoothMarker", "marker")]
    # Label clearance above a point: the line's width and the marker, in a scatter and a line chart.
    + [{"series": 2, "markers": False, "scatter": sc, "style": "lineMarker", "marker": mk, "pos": "t", "lw": lw}
       for sc in (True, False) for mk in ("none", "unstated", "square") for lw in (9525, 28575, 76200, 127000)])
for spec in SCATTER_LABEL_SPECS:
    if spec["marker"] == "square":
        spec["markers"] = True
write_deck("scatter-labels", SCATTER_LABEL_SPECS, part=line_labels_chart)

json.dump(SLIDES, open(os.path.join(OUT, "slides.json"), "w"), indent=1)
