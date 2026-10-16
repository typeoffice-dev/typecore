"""Writes the equation width probe decks: the long equation of the fixture `equation-wrap.pptx`
(`y=a+b-c+d-e+f-g+h-i+j-k+l-m`) set alone in a text box, one box per slide, the box's column
(its width less its insets) stepping across the widths where the equation breaks.

A deck per variant:
- `s14`, `s18`, `s24`, `s32`: every run in Cambria Math at that size (`a:rPr sz` on each
  `m:r`, as PowerPoint writes it), insets 8 px, centred;
- `s18-inset0`, `s18-inset16`: the same at 18 pt with insets of 0 and 16 px;
- `s18-left`: the same at 18 pt, left aligned;
- `bare`: the runs without properties, as the fixture writes them (the size the master gives).

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/math-wrap-<variant>.pptx and manifest.json (each slide's column in px, insets,
size).
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the base deck, deleted when the feature deck took its check over.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/equation-wrap.pptx"
OUT = sys.argv[1]
EMU_PER_PX = 9525
MEMBERS = list("y=a+b-c+d-e+f-g+h-i+j-k+l-m")
# The columns at 18 pt, in px; a variant at another size scales them by size / 18.
COLUMNS_18 = list(range(120, 601, 15))

VARIANTS = {
    "s14": {"size": 14, "inset": 8, "align": "ctr"},
    "s18": {"size": 18, "inset": 8, "align": "ctr"},
    "s24": {"size": 24, "inset": 8, "align": "ctr"},
    "s32": {"size": 32, "inset": 8, "align": "ctr"},
    "s18-inset0": {"size": 18, "inset": 0, "align": "ctr"},
    "s18-inset16": {"size": 18, "inset": 16, "align": "ctr"},
    "s18-left": {"size": 18, "inset": 8, "align": "l"},
    "bare": {"size": None, "inset": 8, "align": "ctr"},
}

SLIDE = (
    "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
    '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
    '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/>'
    '</p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="{name}"/>'
    '<p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="381000" y="381000"/>'
    '<a:ext cx="{cx}" cy="5715000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
    '<a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" lIns="{inset}" tIns="{inset}" '
    'rIns="{inset}" bIns="{inset}"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p>'
    '<a:pPr algn="{align}"/><mc:AlternateContent '
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice '
    'xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14"><a14:m '
    'xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath>{runs}'
    "</m:oMath></a14:m></mc:Choice><mc:Fallback><a:r><a:rPr lang=\"en-US\"/><a:t>[equation]</a:t>"
    "</a:r></mc:Fallback></mc:AlternateContent></a:p></p:txBody></p:sp></p:spTree></p:cSld>"
    "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
)


def run(member, size):
    if size is None:
        return f"<m:r><m:t>{member}</m:t></m:r>"
    italic = ' i="1"' if member.isalpha() else ""
    return (
        f'<m:r><a:rPr lang="en-US" sz="{size * 100}"{italic}><a:latin typeface="Cambria Math" '
        'panose="02040503050406030204" pitchFamily="18" charset="0"/></a:rPr>'
        f"<m:t>{member}</m:t></m:r>"
    )


def main():
    os.makedirs(OUT, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"))
    manifest = {}
    for variant, v in VARIANTS.items():
        size = v["size"] or 18
        runs = "".join(run(m, v["size"]) for m in MEMBERS)
        slides = []
        entries = []
        for column_18 in COLUMNS_18:
            column = round(column_18 * size / 18)
            width_px = column + 2 * v["inset"]
            xml = SLIDE.format(
                name=f"column {column}",
                cx=width_px * EMU_PER_PX,
                inset=v["inset"] * EMU_PER_PX,
                align=v["align"],
                runs=runs,
            )
            slides.append(Slide(xml, rels))
            entries.append({"column_px": column, "inset_px": v["inset"], "box_px": width_px})
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, f"math-wrap-{variant}.pptx"), slides)
        manifest[f"math-wrap-{variant}"] = {**v, "members": MEMBERS, "slides": entries}
    with open(os.path.join(OUT, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
