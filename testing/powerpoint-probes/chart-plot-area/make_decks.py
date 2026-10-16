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


def title(text, size, face, bold, rgb, turned=False):
    """A title of `text` at `size` pt (unstated when None) in `face`, filled `rgb`."""
    attrs, latin = run_props(size, face, bold)
    body = '<a:bodyPr rot="-5400000" vert="horz"/>' if turned else "<a:bodyPr/>"
    return (
        f"<c:title><c:tx><c:rich>{body}<a:lstStyle/><a:p><a:pPr><a:defRPr{attrs}>{latin}</a:defRPr></a:pPr>"
        f'<a:r><a:rPr lang="en-US"{attrs}>{latin}</a:rPr><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx>'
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


def chart(spec):
    """The chart part for one slide's `spec` (see `spec`)."""
    sers = ""
    for i, (name, rgb, values) in enumerate(SERIES):
        col = "BCD"[i]
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{str_ref(f"Sheet1!${col}$1", [name])}</c:tx>'
            f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>'
            f'<c:invertIfNegative val="0"/><c:cat>{str_ref("Sheet1!$A$2:$A$5", CATEGORIES)}</c:cat>'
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
        return title(t["text"], t.get("size"), t.get("face"), t.get("bold"), BOTTOM if which == "bottom" else LEFT, turned=which == "left")

    cat_ax = (
        f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling>{axis_tail("cat")}'
        f'<c:axPos val="{"l" if spec.get("bar") else "b"}"/>{axis_title("bottom")}{ticks()}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
        '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
    )
    val_ax = (
        f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
        f'{axis_tail("val")}<c:axPos val="{"b" if spec.get("bar") else "l"}"/><c:majorGridlines/>{axis_title("left")}'
        f'<c:numFmt formatCode="General" sourceLinked="1"/>{ticks()}<c:crossAx val="1"/><c:crosses val="autoZero"/>'
        '<c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>'
    )
    top = spec.get("title")
    chart_title = (
        title(top["text"], top.get("size"), top.get("face"), top.get("bold"), TITLE) + "" if top else ""
    )
    auto_deleted = '<c:autoTitleDeleted val="0"/>' if top else '<c:autoTitleDeleted val="1"/>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart>{chart_title}{auto_deleted}<c:plotArea><c:layout/>'
        f'<c:barChart><c:barDir val="{"bar" if spec.get("bar") else "col"}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
        f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{cat_ax}{val_ax}'
        f'{"" if spec.get("bare_plot") else fill(PLOT)}</c:plotArea>'
        '<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        f'{"" if spec.get("bare_space") else SPACE_NO_FILL}</c:chartSpace>'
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


def write_deck(name, specs, base=None, frame=FRAME, part=None):
    """<name>.pptx over the base deck's masters (the fixture unless `base` names another), one
    chart slide per spec in `frame`, its chart part `part(spec)` (`chart` unless given)."""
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

json.dump(SLIDES, open(os.path.join(OUT, "slides.json"), "w"), indent=1)
