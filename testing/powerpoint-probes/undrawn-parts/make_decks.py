"""Writes the decks of the undrawn-parts probe: what PowerPoint draws for the parts no code of the
drawing stack named (plan 03 T16f): a content part in a locked canvas and in a chart's drawing, a
content part's comment flag and locks, a DrawingML picture (`pic:pic`) in a graphic frame, a
chart's label ranges and field tables, and text in an embedded face.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx and <out dir>/cases.json, what each slide of each deck states.

- `same-*`: slide 1 is the case without the part, every later slide the same with it stated; a
  slide that matches slide 1 pixel for pixel draws nothing for it.
- `labels-range`: one column chart a slide, its labels read as text from PowerPoint's PDF.
- `font-*`: one slide of text in the typeface `SG Probe Mono`, one deck per way the face is
  embedded (each presentation lists its own faces); the faces PowerPoint's PDF embeds are read.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import fonttool  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

# The fixture the decks are written over: a 720 x 405 pt slide, one empty layout, a master stating
# no placeholder, Calibri (the unprobed-rows probe's base).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
INK_DECK = os.path.join(REPO, "testing", "corpus", "decks", "slideglance1", "ink.pptx")
FONT = os.environ.get("SLIDEGLANCE_FONTS", os.path.join(REPO, "target", "fonts"))
OUT = sys.argv[1]
CASES = {}

IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
USER_SHAPES_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartUserShapes"
# PowerPoint relates ink as custom XML (testing/powerpoint-probes/ink-relationship).
INK_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml"
FONT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
DRAWING_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml"
RELS_TYPE = "application/vnd.openxmlformats-package.relationships+xml"
INK_TYPE = "application/inkml+xml"
FONT_TYPE = "application/x-fontdata"
A14 = "http://schemas.microsoft.com/office/drawing/2010/main"
CDR14 = "http://schemas.microsoft.com/office/drawing/2010/chartDrawing"
MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"
INK = zipfile.ZipFile(INK_DECK).read("ppt/ink/ink1.xml")
INK_PART = {"ppt/ink/ink1.xml": (INK_TYPE, INK)}


def deck(name, slides, cases, replace=None):
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"), slides, replace)
    CASES[name] = cases


def layout_rels(*extra):
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *extra)


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def rect(sid, box, rgb, text="", typeface=None, size=4000, slots=("latin",)):
    font = "".join(f'<a:{slot} typeface="{typeface}"/>' for slot in slots) if typeface else ""
    body = (f'<p:txBody><a:bodyPr wrap="none" anchor="ctr"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="{size}">'
            f'{solid("000000")}{font}</a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>' if text else "")
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Shape {sid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{solid(rgb)}</p:spPr>{body}</p:sp>')


# ── content parts ────────────────────────────────────────────────────────────────────────────
def ink_nv(prefix, sid, attrs="", locks=""):
    inner = f'<{prefix}:cNvContentPartPr{attrs}>{locks}</{prefix}:cNvContentPartPr>'
    if attrs or locks:
        return f'<{prefix}:cNvPr id="{sid}" name="Ink {sid}"/>{inner}'
    return f'<{prefix}:cNvPr id="{sid}" name="Ink {sid}"/><{prefix}:cNvContentPartPr/>'


def p_content_part(sid, box, attrs="", locks=""):
    nv = ink_nv("p14", sid, attrs, locks)
    return (f'<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" '
            f'xmlns:a14="{A14}" Requires="p14"><p:contentPart p14:bwMode="auto" r:id="rId3"><p14:nvContentPartPr>{nv}<p14:nvPr/>'
            f'</p14:nvContentPartPr>{xfrm(*box, tag="p14:xfrm")}</p:contentPart></mc:Choice><mc:Fallback/></mc:AlternateContent>')


LOCKS = '<a14:cpLocks xmlns:a14="' + A14 + '" noGrp="1" noRot="1" noMove="1" noResize="1"/>'
COMMENT_CASES = [
    ("ink content part", {}),
    ("ink content part, cNvContentPartPr isComment 1", {"attrs": ' isComment="1"'}),
    ("ink content part, cNvContentPartPr isComment 0", {"attrs": ' isComment="0"'}),
    ("ink content part, cNvContentPartPr a14:cpLocks", {"locks": LOCKS}),
]
deck("same-ink-comment", [
    Slide(slide_xml(rect(2, (400, 60, 200, 100), "C0E0FF") + p_content_part(4, (60, 60, 280, 140), **kw)),
          layout_rels(("rId3", INK_REL, "../ink/ink1.xml")), parts=INK_PART)
    for _, kw in COMMENT_CASES], [d for d, _ in COMMENT_CASES])

LOCKED = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"
IS_CANVAS_URI = "{42C33886-CC25-47F2-ACA8-312CCD89CECE}"


def canvas_frame(children, grp_ext=""):
    """A graphic frame holding a locked canvas over the box (60, 60, 600, 280) pt."""
    x, y, w, h = 60, 60, 600, 280
    e = 12700
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(x, y, w, h, "p:xfrm")}<a:graphic><a:graphicData uri="{LOCKED}">'
        f'<lc:lockedCanvas xmlns:lc="{LOCKED}"><a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr>{grp_ext}</a:cNvGrpSpPr>'
        f'</a:nvGrpSpPr><a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w * e}" cy="{h * e}"/><a:chOff x="0" y="0"/>'
        f'<a:chExt cx="{w * e}" cy="{h * e}"/></a:xfrm></a:grpSpPr>{children}</lc:lockedCanvas></a:graphicData></a:graphic>'
        '</p:graphicFrame>'
    )


CANVAS_RECT = ('<a:sp><a:nvSpPr><a:cNvPr id="3" name="Rectangle"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
               f'{xfrm(340, 0, 200, 100)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{solid("C0E0FF")}</a:spPr></a:sp>')


def canvas_ink(attrs=""):
    return (f'<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice xmlns:a14="{A14}" Requires="a14">'
            f'<a14:contentPart r:id="rId3"><a14:nvContentPartPr><a14:cNvPr id="4" name="Ink 4"/>'
            f'<a14:cNvContentPartPr{attrs}/></a14:nvContentPartPr>{xfrm(0, 0, 280, 140, tag="a14:xfrm")}</a14:contentPart>'
            '</mc:Choice><mc:Fallback/></mc:AlternateContent>')


IS_CANVAS = f'<a:extLst><a:ext uri="{IS_CANVAS_URI}"><a14:isCanvas xmlns:a14="{A14}" val="1"/></a:ext></a:extLst>'
GVML_CASES = [
    ("locked canvas: a rectangle", {"children": CANVAS_RECT}),
    ("locked canvas: the rectangle and an a14:contentPart of ink", {"children": CANVAS_RECT + canvas_ink()}),
    ("locked canvas: the rectangle, a14:isCanvas 1 in its cNvGrpSpPr", {"children": CANVAS_RECT, "grp_ext": IS_CANVAS}),
]
for name, picked in [("same-gvml-ink", [0, 1]), ("same-gvml-canvas", [0, 2])]:
    chosen = [GVML_CASES[i] for i in picked]
    deck(name, [Slide(slide_xml(canvas_frame(**kw)), layout_rels(("rId3", INK_REL, "../ink/ink1.xml")), parts=INK_PART)
                for _, kw in chosen], [d for d, _ in chosen])


# ── chart drawing content part ───────────────────────────────────────────────────────────────
C_NS = ('xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
        'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart"')
CATEGORIES = ["Q1", "Q2", "Q3", "Q4", "Q5"]
VALUES = [18, 30, 12, 26, 20]


def str_cache(values, tag="c:strCache"):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return f'<{tag}><c:ptCount val="{len(values)}"/>{pts}</{tag}>'


def chart(dlbls="", ser_ext="", after=""):
    nums = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(VALUES))
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f>{str_cache(["Sales"])}</c:strRef></c:tx>'
           f'<c:spPr>{solid("4472C4")}</c:spPr><c:invertIfNegative val="0"/>{dlbls}'
           f'<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$6</c:f>{str_cache(CATEGORIES)}</c:strRef></c:cat>'
           f'<c:val><c:numRef><c:f>Sheet1!$B$2:$B$6</c:f><c:numCache><c:formatCode>General</c:formatCode>'
           f'<c:ptCount val="5"/>{nums}</c:numCache></c:numRef></c:val>{ser_ext}</c:ser>')
    axes = ('<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
            '<c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
            '<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'
            '<c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/>'
            '<c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>'
            '<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/>'
            '<c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/>'
            '<c:majorUnit val="10"/></c:valAx>')
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {C_NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
        f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}'
        f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{axes}</c:plotArea>'
        '<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        f'<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{after}</c:chartSpace>'
    ).encode()


def chart_slide(part, n, chart_rels=None, extra_parts=None):
    frame = (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(36, 36, 648, 333, "p:xfrm")}'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )
    parts = {f"ppt/charts/chart{n}.xml": (CHART_TYPE, part)}
    if chart_rels:
        parts[f"ppt/charts/_rels/chart{n}.xml.rels"] = (RELS_TYPE, relationships(*chart_rels).encode())
    parts.update(extra_parts or {})
    return Slide(slide_xml(frame), layout_rels(("rId2", CHART_REL, f"../charts/chart{n}.xml")), parts=parts)


CDR_NS = ('xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" '
          'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
          'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"')
CDR_RECT = ('<cdr:relSizeAnchor><cdr:from><cdr:x>0.6</cdr:x><cdr:y>0.05</cdr:y></cdr:from><cdr:to><cdr:x>0.9</cdr:x>'
            '<cdr:y>0.3</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="2" name="Rectangle"/>'
            f'<cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr>{xfrm(0, 0, 100, 50)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            f'{solid("FFC000")}</cdr:spPr></cdr:sp></cdr:relSizeAnchor>')
CDR_INK = ('<cdr:relSizeAnchor><cdr:from><cdr:x>0.1</cdr:x><cdr:y>0.05</cdr:y></cdr:from><cdr:to><cdr:x>0.5</cdr:x>'
           f'<cdr:y>0.45</cdr:y></cdr:to><mc:AlternateContent xmlns:mc="{MC}"><mc:Choice xmlns:cdr14="{CDR14}" Requires="cdr14">'
           '<cdr14:contentPart r:id="rId1"><cdr14:nvContentPartPr><cdr14:cNvPr id="3" name="Ink 3"/><cdr14:cNvContentPartPr/>'
           f'</cdr14:nvContentPartPr><cdr14:nvPr macro=""/>{xfrm(0, 0, 200, 100, tag="cdr14:xfrm")}</cdr14:contentPart>'
           '</mc:Choice><mc:Fallback/></mc:AlternateContent></cdr:relSizeAnchor>')


def drawing(anchors):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:userShapes xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" {CDR_NS}>{anchors}'
            "</c:userShapes>").encode()


def cdr_slide(n, anchors):
    part = chart(after='<c:userShapes r:id="rId1"/>')
    drawing_part = f"ppt/drawings/drawing{n}.xml"
    extra = {
        drawing_part: (DRAWING_TYPE, drawing(anchors)),
        f"ppt/drawings/_rels/drawing{n}.xml.rels": (RELS_TYPE, relationships(("rId1", INK_REL, "../ink/ink1.xml")).encode()),
    }
    extra.update(INK_PART)
    return chart_slide(part, n, [("rId1", USER_SHAPES_REL, f"../drawings/drawing{n}.xml")], extra)


deck("same-cdr-ink", [cdr_slide(1, CDR_RECT), cdr_slide(2, CDR_RECT + CDR_INK)],
     ["chart drawing: a rectangle", "chart drawing: the rectangle and a cdr14:contentPart of ink"])


# ── pic:pic in a graphic frame ───────────────────────────────────────────────────────────────
def quadrants(x, y):
    return [(255, 0, 0), (0, 160, 0), (0, 0, 255), (255, 200, 0)][(x >= 40) + 2 * (y >= 25)]


PICTURE = png(80, 50, quadrants)
PIC_URI = "http://schemas.openxmlformats.org/drawingml/2006/picture"
PIC_FRAME = (
    '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Picture frame"/><p:cNvGraphicFramePr/><p:nvPr/>'
    f'</p:nvGraphicFramePr>{xfrm(60, 60, 320, 200, "p:xfrm")}<a:graphic><a:graphicData uri="{PIC_URI}">'
    f'<pic:pic xmlns:pic="{PIC_URI}"><pic:nvPicPr><pic:cNvPr id="4" name="Picture 4"/><pic:cNvPicPr/></pic:nvPicPr>'
    '<pic:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>'
    f'<pic:spPr>{xfrm(60, 60, 320, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>'
    '</a:graphicData></a:graphic></p:graphicFrame>'
)
MARK = rect(2, (440, 60, 200, 100), "C0E0FF")
deck("same-pic", [
    Slide(slide_xml(MARK + tree), layout_rels(("rId2", IMAGE_REL, "../media/quadrants.png")), media={"quadrants.png": PICTURE})
    for tree in ("", PIC_FRAME)], ["a rectangle", "the rectangle and a graphic frame holding pic:pic of a picture"])


# ── label ranges and field tables ────────────────────────────────────────────────────────────
LABELS_URI = "{CE6537A1-D6FC-4f65-9D91-7224C49458BB}"
SERIES_URI = "{02D57815-91ED-43cb-92C2-25804820EDAC}"
RANGE = ["Ra", "Rb", "Rc", "Rd", "Re"]


def label_flags(val=0, cat=0, ser=0, sep=None):
    sep = f"<c:separator>{sep}</c:separator>" if sep is not None else ""
    return (f'<c:showLegendKey val="0"/><c:showVal val="{val}"/><c:showCatName val="{cat}"/><c:showSerName val="{ser}"/>'
            f'<c:showPercent val="0"/><c:showBubbleSize val="0"/>{sep}')


def labels_ext(show_range=None, table=""):
    inner = table + (f'<c15:showDataLabelsRange val="{show_range}"/>' if show_range is not None else "")
    return f'<c:extLst><c:ext uri="{LABELS_URI}">{inner}</c:ext></c:extLst>' if inner else ""


def dlbls(flags, show_range=None, per_point="", pos="outEnd"):
    return (f'<c:dLbls>{per_point}<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:dLblPos val="{pos}"/>{flags}'
            f'<c:showLeaderLines val="0"/>{labels_ext(show_range)}</c:dLbls>')


def range_ext(values=RANGE):
    return (f'<c:extLst><c:ext uri="{SERIES_URI}"><c15:datalabelsRange><c15:f>Sheet1!$C$2:$C$6</c15:f>'
            f'{str_cache(values, "c15:dlblRangeCache")}</c15:datalabelsRange></c:ext></c:extLst>')


def rich_label(idx, runs, flags, table="", show_range=None, pos="outEnd"):
    return (f'<c:dLbl><c:idx val="{idx}"/><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p>{runs}</a:p></c:rich></c:tx>'
            f'<c:dLblPos val="{pos}"/>{flags}{labels_ext(show_range, table)}</c:dLbl>')


def fld(kind, text, guid):
    return f'<a:fld id="{guid}" type="{kind}"><a:rPr lang="en-US"/><a:t>{text}</a:t></a:fld>'


def run(text):
    return f'<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r>'


G1, G2, G3, G4 = (f"{{0F0E0D0C-0000-4000-8000-00000000000{i}}}" for i in range(1, 5))
TABLE = (f'<c15:dlblFieldTable><c15:dlblFTEntry><c15:txfldGUID>{G2}</c15:txfldGUID><c15:f>Sheet1!$D$2</c15:f>'
         f'{str_cache(["Cached"], "c15:dlblFieldTableCache")}</c15:dlblFTEntry></c15:dlblFieldTable>')
RICH = (
    rich_label(1, fld("CELLRANGE", "[Stored]", G1), label_flags(val=1), "<c15:dlblFieldTable/>", show_range=1)
    + rich_label(2, run("At ") + fld("CELLREF", "Oldref", G2), label_flags(val=1), TABLE, show_range=0)
    + rich_label(3, fld("VALUE", "999", G3) + run(" / ") + fld("SERIESNAME", "Oldname", G4), label_flags(val=1, ser=1))
)
LABEL_CASES = [
    ("values", chart(dlbls(label_flags(val=1)))),
    ("values and showDataLabelsRange 1 with a range cache of 5", chart(dlbls(label_flags(val=1), 1), range_ext())),
    ("showDataLabelsRange 1 alone, a range cache of 3 of 5 points", chart(dlbls(label_flags(), 1), range_ext(RANGE[:3]))),
    ("values and a range cache, showDataLabelsRange not stated", chart(dlbls(label_flags(val=1)), range_ext())),
    ("range, series name, category and value, separator '; '",
     chart(dlbls(label_flags(val=1, cat=1, ser=1, sep="; "), 1), range_ext())),
    ("rich labels: point 2 a CELLRANGE field stored [Stored]; point 3 a CELLREF field stored Oldref whose "
     "field table caches Cached; point 4 VALUE stored 999 and SERIESNAME stored Oldname",
     chart(dlbls(label_flags(val=1), 1, per_point=RICH), range_ext())),
]
deck("labels-range", [chart_slide(part, i + 1) for i, (_, part) in enumerate(LABEL_CASES)], [d for d, _ in LABEL_CASES])


# ── embedded fonts ───────────────────────────────────────────────────────────────────────────
FAMILY = "SG Probe Mono"
TEXT = "Probe WWW iii 0123"
SUBSET = "Probe"
GUID = "{6A5F3B21-9C4D-4E8F-A1B2-C3D4E5F60718}"
BASE_FACE = open(os.path.join(FONT, "LiberationMono-Regular.ttf"), "rb").read()
FACE = fonttool.renamed(BASE_FACE, FAMILY)
# The presentation attributes a deck states: (embedTrueTypeFonts, saveSubsetFonts).
EMBED = (True, False)


def font_deck(name, case, part_name=None, data=None, listed=FAMILY, run_face=FAMILY, attrs=EMBED,
              slots=("latin",), text=None):
    base = deck_at(FIXTURES_COMMIT, BASE)
    zin = zipfile.ZipFile(base)
    replace, parts = {}, {}
    if data is not None:
        pres = zin.read("ppt/presentation.xml").decode()
        entry = (f'<p:embeddedFontLst><p:embeddedFont><p:font typeface="{listed}" pitchFamily="49" charset="0"/>'
                 '<p:regular r:id="rIdFont1"/></p:embeddedFont></p:embeddedFontLst>')
        pres, n = re.subn(r"(<p:notesSz[^>]*/>)", r"\1" + entry, pres)
        assert n == 1
        # The fixture states saveSubsetFonts="1" and no embedTrueTypeFonts.
        embed, subset = attrs
        stated = (' embedTrueTypeFonts="1"' if embed else "") + (' saveSubsetFonts="1"' if subset else "")
        assert ' saveSubsetFonts="1"' in pres
        pres = pres.replace(' saveSubsetFonts="1"', stated, 1)
        rels = zin.read("ppt/_rels/presentation.xml.rels").decode().replace(
            "</Relationships>", f'<Relationship Id="rIdFont1" Type="{FONT_REL}" Target="fonts/{part_name}"/></Relationships>')
        replace = {"ppt/presentation.xml": pres.encode(), "ppt/_rels/presentation.xml.rels": rels.encode()}
        parts = {f"ppt/fonts/{part_name}": (FONT_TYPE, data)}
    tree = rect(2, (36, 120, 648, 120), "FFFFFF", text or TEXT, typeface=run_face, slots=slots)
    write_deck(base, os.path.join(OUT, name + ".pptx"), [Slide(slide_xml(tree), layout_rels(), parts=parts)], replace)
    CASES[name] = [case]


EOT = fonttool.eot(FACE)
font_deck("font-none", f"text in {FAMILY}, no face embedded")
# The presentation's two attributes, the face in an EOT container.
for attrs, label in [((False, False), "neither"), ((True, False), "embedTrueTypeFonts"),
                     ((False, True), "saveSubsetFonts"), ((True, True), "both")]:
    font_deck(f"font-attrs-{label.lower()}", f"the face in an EOT container, the presentation stating {label}",
              "font1.fntdata", EOT, attrs=attrs)
# Each container under embedTrueTypeFonts alone.
font_deck("font-sfnt", "the face embedded as a bare sfnt", "font1.fntdata", FACE)
font_deck("font-eot2", "the face in a version 0x00020002 EOT container", "font1.fntdata",
          fonttool.eot(FACE, version=0x00020002))
font_deck("font-eot-xor", "the face in an EOT container under XORENCRYPTDATA", "font1.fntdata", fonttool.eot(FACE, xor=True))
font_deck("font-guid", "the face in an EOT container, the part named for a GUID and obfuscated with it",
          f"{GUID}.fntdata", fonttool.obfuscated(EOT, GUID))
font_deck("font-guid-plain", "the face in an EOT container, the part named for a GUID and not obfuscated",
          f"{GUID}.fntdata", EOT)
font_deck("font-subset", f"the face in an EOT container mapping only the characters of {SUBSET!r}", "font1.fntdata",
          fonttool.eot(fonttool.keeping(FACE, SUBSET)))
font_deck("font-listed", f"the face (family {FAMILY}) listed and run under the typeface SG Listed Name", "font1.fntdata",
          EOT, listed="SG Listed Name", run_face="SG Listed Name")
font_deck("font-slots", "the face in an EOT container, the run naming it in its Latin, East Asian and complex script "
          "slots", "font1.fntdata", EOT, slots=("latin", "ea", "cs"))
# The face SlideGlance 1's testing/corpus/decks/probes/font-substitution.pptx embeds
# (sg1-probe-hangul.fntdata, an EOT of a subset of Noto Sans CJK KR under the SIL Open Font License
# 1.1), the one embedding PowerPoint drew before this probe.
font_deck("font-sg1", "SlideGlance 1's embedded Slideglance Probe Hangul, a Hangul and Latin run in it in every slot",
          "font1.fntdata", open(os.path.join(HERE, "sg1-probe-hangul.fntdata"), "rb").read(),
          listed="Slideglance Probe Hangul", run_face="Slideglance Probe Hangul", slots=("latin", "ea", "cs"),
          text="한글 Probe")


# ── T16k: the canvas box around ink, the other label fields, faces PowerPoint embeds ──────────
INK2 = (b"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        b'<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:context xml:id="ctx0">'
        b'<inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" max="32767" units="cm"/>'
        b'<inkml:channel name="Y" type="integer" max="32767" units="cm"/></inkml:traceFormat><inkml:channelProperties>'
        b'<inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/>'
        b'<inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/></inkml:channelProperties>'
        b'</inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.01" units="cm"/>'
        b'<inkml:brushProperty name="height" value="0.01" units="cm"/><inkml:brushProperty name="color" value="#E71224"/>'
        b'</inkml:brush></inkml:definitions><inkml:trace contextRef="#ctx0" brushRef="#br0">0 0, 8000 4000</inkml:trace></inkml:ink>')


def canvas_ink_at(box, rid="rId3"):
    return (f'<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice xmlns:a14="{A14}" Requires="a14">'
            f'<a14:contentPart r:id="{rid}"><a14:nvContentPartPr><a14:cNvPr id="4" name="Ink 4"/>'
            f'<a14:cNvContentPartPr/></a14:nvContentPartPr>{xfrm(*box, tag="a14:xfrm")}</a14:contentPart>'
            '</mc:Choice><mc:Fallback/></mc:AlternateContent>')


OTHER_RECT = ('<a:sp><a:nvSpPr><a:cNvPr id="5" name="Other"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
              f'{xfrm(0, 0, 280, 140)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{solid("FFE0C0")}</a:spPr></a:sp>')
BOX_CASES = [
    ("the rectangle alone", CANVAS_RECT, "rId3"),
    ("the rectangle and ink 280 x 140 pt at 0, 0", CANVAS_RECT + canvas_ink_at((0, 0, 280, 140)), "rId3"),
    ("the rectangle and ink 140 x 70 pt at 0, 0", CANVAS_RECT + canvas_ink_at((0, 0, 140, 70)), "rId3"),
    ("the rectangle and ink 280 x 140 pt at 100, 40", CANVAS_RECT + canvas_ink_at((100, 40, 280, 140)), "rId3"),
    ("the rectangle and an orange rectangle 280 x 140 pt at 0, 0", CANVAS_RECT + OTHER_RECT, "rId3"),
    ("the rectangle and a thin one-trace ink 280 x 140 pt at 0, 0", CANVAS_RECT + canvas_ink_at((0, 0, 280, 140), "rId4"), "rId4"),
    ("the rectangle and ink 560 x 280 pt at 0, 0", CANVAS_RECT + canvas_ink_at((0, 0, 560, 280)), "rId3"),
]
deck("canvas-box", [
    Slide(slide_xml(canvas_frame(children)),
          layout_rels(("rId3", INK_REL, "../ink/ink1.xml"), ("rId4", INK_REL, "../ink/ink2.xml")),
          parts={**INK_PART, "ppt/ink/ink2.xml": (INK_TYPE, INK2)})
    for _, children, _ in BOX_CASES], [d for d, _, _ in BOX_CASES])


def inkml(trace, width_cm):
    """An InkML part of one red trace `trace` (points in thousandths of a centimetre) drawn
    with a round pen `width_cm` wide."""
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            '<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:context xml:id="ctx0">'
            '<inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" max="32767" units="cm"/>'
            '<inkml:channel name="Y" type="integer" max="32767" units="cm"/></inkml:traceFormat><inkml:channelProperties>'
            '<inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/>'
            '<inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/></inkml:channelProperties>'
            '</inkml:inkSource></inkml:context><inkml:brush xml:id="br0">'
            f'<inkml:brushProperty name="width" value="{width_cm}" units="cm"/>'
            f'<inkml:brushProperty name="height" value="{width_cm}" units="cm"/>'
            '<inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions>'
            f'<inkml:trace contextRef="#ctx0" brushRef="#br0">{trace}</inkml:trace></inkml:ink>').encode()


def small_rect(box):
    return ('<a:sp><a:nvSpPr><a:cNvPr id="3" name="Mark"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
            f'{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{solid("0000FF")}</a:spPr></a:sp>')


# Each ink beside a 40 pt mark past its far corner, then past its near corner, so the box laid
# on the frame reads each side of the box the ink adds.
INK_VARIANTS = [
    ("a thin horizontal trace", "0 0, 8000 0", 0.01, (100, 50, 280, 140)),
    ("a thin diagonal trace", "0 0, 8000 4000", 0.01, (100, 50, 280, 140)),
    ("a 0.2 cm diagonal trace", "0 0, 8000 4000", 0.2, (100, 50, 280, 140)),
    ("a 0.5 cm diagonal trace", "0 0, 8000 4000", 0.5, (100, 50, 280, 140)),
    ("a 0.2 cm diagonal trace in a frame twice as large", "0 0, 8000 4000", 0.2, (100, 50, 560, 280)),
    ("a thin diagonal trace of points 4 cm by 2 cm", "0 0, 4000 2000", 0.01, (100, 50, 280, 140)),
]
slides, cases = [], []
parts = {}
for i, (label, trace, width, box) in enumerate(INK_VARIANTS):
    part = f"ppt/ink/ink{10 + i}.xml"
    parts[part] = (INK_TYPE, inkml(trace, width))
    x, y, w, h = box
    for where, mark in (("far", (x + w + 60, y + h + 60, 40, 40)), ("near", (x - 100, y - 100, 40, 40))):
        children = small_rect(mark) + canvas_ink_at(box, f"rId{10 + i}")
        slides.append(Slide(slide_xml(canvas_frame(children)),
                            layout_rels((f"rId{10 + i}", INK_REL, f"../ink/ink{10 + i}.xml")), parts={part: parts[part]}))
        cases.append(f"{label}, frame {box}, a mark at {mark} ({where})")
deck("canvas-ink-box", slides, cases)


# Each ink alone in a canvas: the box is the ink's alone, so where its strokes land in the
# frame reads how far that box reaches past the ink's frame on each side.
ALONE = [
    ("0.05 cm diagonal, frame 280 x 140", "0 0, 8000 4000", 0.05, (0, 0, 280, 140)),
    ("0.05 cm diagonal, frame 560 x 280", "0 0, 8000 4000", 0.05, (0, 0, 560, 280)),
    ("0.05 cm diagonal, frame 140 x 140", "0 0, 8000 4000", 0.05, (0, 0, 140, 140)),
    ("0.2 cm diagonal, frame 280 x 140", "0 0, 8000 4000", 0.2, (0, 0, 280, 140)),
    ("0.5 cm diagonal, frame 280 x 140", "0 0, 8000 4000", 0.5, (0, 0, 280, 140)),
    ("0.05 cm diagonal of points 4 x 2 cm, frame 280 x 140", "0 0, 4000 2000", 0.05, (0, 0, 280, 140)),
    ("0.05 cm diagonal of points 16 x 8 cm, frame 280 x 140", "0 0, 16000 8000", 0.05, (0, 0, 280, 140)),
]
slides, cases = [], []
for i, (label, trace, width, box) in enumerate(ALONE):
    part = f"ppt/ink/ink{30 + i}.xml"
    slides.append(Slide(slide_xml(canvas_frame(canvas_ink_at(box, f"rId{30 + i}"))),
                        layout_rels((f"rId{30 + i}", INK_REL, f"../ink/ink{30 + i}.xml")),
                        parts={part: (INK_TYPE, inkml(trace, width))}))
    cases.append(label)
for box in ((0, 0, 280, 140), (0, 0, 560, 280)):
    slides.append(Slide(slide_xml(canvas_frame(canvas_ink_at(box))), layout_rels(("rId3", INK_REL, "../ink/ink1.xml")),
                        parts=INK_PART))
    cases.append(f"the corpus ink of three pens 0.05, 0.1 and 0.2 cm, frame {box[2]} x {box[3]}")
slides.append(Slide(slide_xml(canvas_frame(canvas_ink_at((0, 0, 280, 140), "rId40"))),
                    layout_rels(("rId40", INK_REL, "../ink/ink40.xml")),
                    parts={"ppt/ink/ink40.xml": (INK_TYPE, inkml("0 0, 8000 0, 8000 4000", 0.2))}))
cases.append("0.2 cm trace right then down, frame 280 x 140")
deck("canvas-ink-alone", slides, cases)


def nums(values):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return f'<c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{len(values)}"/>{pts}</c:numCache>'


def num_ref(col, values):
    return f'<c:numRef><c:f>Sheet1!${col}$2:${col}${len(values) + 1}</c:f>{nums(values)}</c:numRef>'


def cat_ref(values):
    return f'<c:strRef><c:f>Sheet1!$A$2:$A${len(values) + 1}</c:f>{str_cache(values)}</c:strRef>'


SER_TX = f'<c:tx><c:strRef><c:f>Sheet1!$B$1</c:f>{str_cache(["Sales"])}</c:strRef></c:tx>'
HIDDEN_AXES = ''.join(
    f'<c:valAx><c:axId val="{i}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/>'
    f'<c:axPos val="{pos}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/>'
    f'<c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="{3 - i}"/><c:crosses val="autoZero"/>'
    '<c:crossBetween val="midCat"/></c:valAx>' for i, pos in ((1, "b"), (2, "l")))
HIDDEN_CAT = (
    '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/>'
    '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/>'
    '<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>'
    '</c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/>'
    '</c:scaling><c:delete val="1"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/>'
    '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/>'
    '<c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>')


def space(plot):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<c:chartSpace {C_NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
            f'{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
            '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>').encode()


def field_labels(points, pos="outEnd"):
    """Rich labels for points `[(idx, runs)]` at `pos`, each showing the value otherwise."""
    return "".join(rich_label(i, r, label_flags(val=1), pos=pos) for i, r in points)


def G(i):
    return f"{{0F0E0D0C-0000-4000-8000-0000000001{i:02d}}}"


BAR_FIELDS = field_labels([
    (0, fld("CATEGORYNAME", "OldCat", G(1))),
    (1, fld("CELLRANGE", "[InCache]", G(2))),
    (3, fld("CELLRANGE", "[OutOfCache]", G(3))),
    (4, fld("PERCENTAGE", "OldPct", G(4)) + run(" | ") + fld("BUBBLESIZE", "OldB", G(5))),
])
BAR = space('<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/>'
            f'<c:order val="0"/>{SER_TX}<c:spPr>{solid("4472C4")}</c:spPr><c:invertIfNegative val="0"/>'
            f'{dlbls(label_flags(val=1), 1, per_point=BAR_FIELDS)}<c:cat>{cat_ref(CATEGORIES)}</c:cat>'
            f'<c:val>{num_ref("B", VALUES)}</c:val>{range_ext(RANGE[:3])}</c:ser><c:gapWidth val="150"/>'
            f'<c:axId val="1"/><c:axId val="2"/></c:barChart>{HIDDEN_CAT}')
BAR_NO_RANGE = space('<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/>'
                     f'<c:order val="0"/>{SER_TX}<c:spPr>{solid("4472C4")}</c:spPr><c:invertIfNegative val="0"/>'
                     f'{dlbls(label_flags(val=1), None, per_point=field_labels([(1, fld("CELLRANGE", "[NoRange]", G(6)))]))}'
                     f'<c:cat>{cat_ref(CATEGORIES)}</c:cat><c:val>{num_ref("B", VALUES)}</c:val></c:ser><c:gapWidth val="150"/>'
                     f'<c:axId val="1"/><c:axId val="2"/></c:barChart>{HIDDEN_CAT}')
PIE_CATS = ["Ka", "Kb", "Kc"]
PIE = space('<c:pieChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/>'
            f'{SER_TX}{dlbls(label_flags(val=1), None, per_point=field_labels([(0, fld("PERCENTAGE", "OldPct", G(7))), (1, fld("CATEGORYNAME", "OldCat", G(8)) + run(" ") + fld("PERCENTAGE", "OldPct", G(9))), (2, fld("VALUE", "999", G(10)))]), pos="outEnd")}'
            f'<c:cat>{cat_ref(PIE_CATS)}</c:cat><c:val>{num_ref("B", [15, 25, 60])}</c:val></c:ser><c:firstSliceAng val="0"/></c:pieChart>')
SCATTER = space('<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>'
                f'{SER_TX}<c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="circle"/><c:size val="7"/></c:marker>'
                f'{dlbls(label_flags(val=1), None, per_point=field_labels([(0, fld("XVALUE", "OldX", G(11))), (1, fld("YVALUE", "OldY", G(12))), (2, fld("XVALUE", "OldX", G(13)) + run(" ; ") + fld("YVALUE", "OldY", G(14)) + run(" ; ") + fld("CATEGORYNAME", "OldCat", G(15)))], pos="r"), pos="r")}'
                f'<c:xVal>{num_ref("A", [1.5, 2.5, 3.5])}</c:xVal><c:yVal>{num_ref("B", [11, 22, 33])}</c:yVal><c:smooth val="0"/></c:ser>'
                f'<c:axId val="1"/><c:axId val="2"/></c:scatterChart>{HIDDEN_AXES}')
BUBBLE = space('<c:bubbleChart><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>'
               f'{SER_TX}<c:spPr>{solid("4472C4")}</c:spPr><c:invertIfNegative val="0"/>'
               f'{dlbls(label_flags(val=1), None, per_point=field_labels([(0, fld("BUBBLESIZE", "OldB", G(16))), (1, fld("XVALUE", "OldX", G(17)) + run(" ; ") + fld("YVALUE", "OldY", G(18))), (2, fld("BUBBLESIZE", "OldB", G(19)) + run(" ; ") + fld("PERCENTAGE", "OldPct", G(20)))], pos="r"), pos="r")}'
               f'<c:xVal>{num_ref("A", [1, 2, 3])}</c:xVal><c:yVal>{num_ref("B", [14, 24, 34])}</c:yVal>'
               f'<c:bubbleSize>{num_ref("C", [5, 7, 9])}</c:bubbleSize><c:bubble3D val="0"/></c:ser><c:bubbleScale val="100"/>'
               f'<c:showNegBubbles val="0"/><c:axId val="1"/><c:axId val="2"/></c:bubbleChart>{HIDDEN_AXES}')
FIELD_CASES = [
    ("columns: CATEGORYNAME at point 1, CELLRANGE in the 3-point cache at 2 and outside it at 4, PERCENTAGE | BUBBLESIZE at 5", BAR),
    ("columns without a label range: CELLRANGE at point 2", BAR_NO_RANGE),
    ("pie of 15, 25, 60: PERCENTAGE; CATEGORYNAME PERCENTAGE; VALUE", PIE),
    ("scatter: XVALUE; YVALUE; XVALUE ; YVALUE ; CATEGORYNAME", SCATTER),
    ("bubbles: BUBBLESIZE; XVALUE ; YVALUE; BUBBLESIZE ; PERCENTAGE", BUBBLE),
]
# One deck a chart, so a deck PowerPoint asks to repair names its chart.
for name, (label, part) in zip(["bar", "bar-no-range", "pie", "scatter", "bubble"], FIELD_CASES):
    deck(f"fields-{name}", [chart_slide(part, 1)], [label])


def save_deck(name, case, face, attrs=' embedTrueTypeFonts="1"'):
    """A deck of text in `face`, its presentation stating `attrs` in place of the fixture's
    saveSubsetFonts, for PowerPoint to open and save with the faces it embeds."""
    base = deck_at(FIXTURES_COMMIT, BASE)
    pres = zipfile.ZipFile(base).read("ppt/presentation.xml").decode().replace(' saveSubsetFonts="1"', attrs, 1)
    tree = rect(2, (36, 120, 648, 120), "FFFFFF", "Embed WWW iii 0123", typeface=face)
    write_deck(base, os.path.join(OUT, name + ".pptx"), [Slide(slide_xml(tree), layout_rels())],
               {"ppt/presentation.xml": pres.encode()})
    CASES[name] = [case]


for face in ("Verdana", "Georgia", "Courier New"):
    slug = face.lower().replace(" ", "-")
    save_deck(f"save-{slug}", f"text in {face}, embedTrueTypeFonts, nothing embedded", face)
    save_deck(f"save-{slug}-subset", f"text in {face}, embedTrueTypeFonts and saveSubsetFonts, nothing embedded", face,
              ' embedTrueTypeFonts="1" saveSubsetFonts="1"')

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
