#!/usr/bin/env python3
"""Write the preset geometry tables of slideglance_model::geometry from ECMA-376 Part 1's
presetShapeDefinitions.xml and presetTextWarpDefinitions.xml.

    python3 -I scripts/gen-geometry.py [--check]

The sources are testing/schemas/ecma-376-geometries/, corrected by
scripts/geometry-errata.xml. With ``--check`` nothing is written and the exit status
says whether the tables on disk are the ones the sources produce. Each table holds
every preset's adjust values, guides, adjust handles, text rectangle, connection sites
and paths, as the standard writes them, one entry per name.

The errata file supplies a definition the published file leaves out (``<shape>``) and
names a preset the published file defines more than once (``<duplicate>``). A name
defined twice that no ``<duplicate>`` names is an error, as are a ``<shape>`` for a
name the published file defines and a ``<duplicate>`` whose copies are not identical.
"""

from __future__ import annotations

import copy
import hashlib
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

NS = "{http://schemas.openxmlformats.org/drawingml/2006/main}"
ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "testing/schemas/ecma-376-geometries"
ERRATA = ROOT / "scripts/geometry-errata.xml"
OUT = ROOT / "crates/slideglance-model/src/geometry"
TABLES = [
    ("presetShapeDefinitions.xml", ERRATA, "presets.rs", "SHAPES", "preset geometry"),
    ("presetTextWarpDefinitions.xml", None, "warps.rs", "WARPS", "text warp"),
]
FILL = {
    "norm": "Norm",
    "none": "None",
    "lighten": "Lighten",
    "lightenLess": "LightenLess",
    "darken": "Darken",
    "darkenLess": "DarkenLess",
}


def q(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def guides(node: ET.Element | None) -> str:
    if node is None:
        return "&[]"
    items = [f"({q(g.get('name'))}, {q(g.get('fmla'))})" for g in node.findall(NS + "gd")]
    return "&[" + ", ".join(items) + "]"


def point(el: ET.Element) -> str:
    pt = el.find(NS + "pt")
    return f"{q(pt.get('x'))}, {q(pt.get('y'))}"


def points(el: ET.Element) -> str:
    pts = el.findall(NS + "pt")
    return "&[" + ", ".join(f"{q(p.get('x'))}, {q(p.get('y'))}" for p in pts) + "]"


def command(el: ET.Element) -> str:
    tag = el.tag[len(NS):]
    if tag == "moveTo":
        return f"StaticCmd::Move({point(el)})"
    if tag == "lnTo":
        return f"StaticCmd::Line({point(el)})"
    if tag == "arcTo":
        return "StaticCmd::Arc({}, {}, {}, {})".format(*(q(el.get(k)) for k in ("wR", "hR", "stAng", "swAng")))
    if tag == "quadBezTo":
        return f"StaticCmd::Quad({points(el)})"
    if tag == "cubicBezTo":
        return f"StaticCmd::Cubic({points(el)})"
    if tag == "close":
        return "StaticCmd::Close"
    raise ValueError(f"unknown path command {tag}")


def sites(shape: ET.Element) -> str:
    lst = shape.find(NS + "cxnLst")
    if lst is None:
        return "&[]"
    items = []
    for cxn in lst.findall(NS + "cxn"):
        pos = cxn.find(NS + "pos")
        items.append(f"({q(pos.get('x'))}, {q(pos.get('y'))}, {q(cxn.get('ang'))})")
    return "&[" + ", ".join(items) + "]"


def handles(shape: ET.Element) -> str:
    lst = shape.find(NS + "ahLst")
    if lst is None:
        return "&[]"
    items = []
    for ah in lst:
        tag = ah.tag[len(NS):]
        if tag == "ahXY":
            polar, a, b = "false", ("gdRefX", "minX", "maxX"), ("gdRefY", "minY", "maxY")
        elif tag == "ahPolar":
            polar, a, b = "true", ("gdRefR", "minR", "maxR"), ("gdRefAng", "minAng", "maxAng")
        else:
            raise ValueError(f"unknown adjust handle {tag}")
        pos = ah.find(NS + "pos")
        axis = lambda names: "[" + ", ".join(q(ah.get(n, "")) for n in names) + "]"
        items.append("StaticHandle {{ polar: {}, a: {}, b: {}, pos: [{}, {}] }}".format(
            polar, axis(a), axis(b), q(pos.get("x")), q(pos.get("y"))))
    return "&[" + ", ".join(items) + "]"


def flag(path: ET.Element, name: str) -> str:
    return "false" if path.get(name) in ("0", "false") else "true"


def detached(el: ET.Element) -> bytes:
    """The element as serialized, without the text that follows it."""
    el = copy.deepcopy(el)
    el.tail = None
    return ET.tostring(el)


def definitions(root: ET.Element, errata: ET.Element | None) -> list[ET.Element]:
    """The published definitions with the errata applied, one per name."""
    by_name: dict[str, list[ET.Element]] = {}
    for shape in root:
        by_name.setdefault(shape.tag, []).append(shape)
    duplicates = {}
    supplied = {}
    for entry in [] if errata is None else errata:
        name = entry.get("name")
        if entry.tag == "duplicate":
            duplicates[name] = entry.get("resolution")
        elif entry.tag == "shape":
            children = list(entry)
            if len(children) != 1 or children[0].tag != name:
                raise ValueError(f"erratum <shape name={name!r}> must hold one <{name}>")
            supplied[name] = children[0]
        else:
            raise ValueError(f"unknown erratum <{entry.tag}>")
    for name, copies in by_name.items():
        if len(copies) == 1:
            if name in duplicates:
                raise ValueError(f"erratum names {name} as a duplicate; it is defined once")
            continue
        resolution = duplicates.get(name)
        if resolution is None:
            raise ValueError(f"{name} is defined {len(copies)} times and no erratum resolves it")
        if resolution != "identical":
            raise ValueError(f"unknown resolution {resolution!r} for {name}")
        if len({detached(c) for c in copies}) != 1:
            raise ValueError(f"the copies of {name} are not identical")
    for name, shape in supplied.items():
        if name in by_name:
            raise ValueError(f"erratum supplies {name}, which the source defines")
        by_name[name] = [shape]
    return [by_name[name][0] for name in sorted(by_name)]


def table(source: Path, errata_path: Path | None, const: str, what: str) -> str:
    data = source.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    root = ET.fromstring(data)
    out = [
        "// @generated by scripts/gen-geometry.py from ECMA-376 Part 1",
        f"// {source.name} (sha256 {digest}). Do not edit by hand.",
    ]
    errata = None
    if errata_path is not None:
        errata_data = errata_path.read_bytes()
        errata = ET.fromstring(errata_data)
        errata_digest = hashlib.sha256(errata_data).hexdigest()
        out.append(f"// Errata: {errata_path.relative_to(ROOT)} (sha256 {errata_digest}).")
    out += [
        "",
        "use super::{PathFill, StaticCmd, StaticDef, StaticHandle, StaticPath};",
        "",
        f"/// Every ECMA-376 {what}, sorted by name.",
        f"pub(super) static {const}: &[StaticDef] = &[",
    ]
    for shape in definitions(root, errata):
        rect = shape.find(NS + "rect")
        rect_s = "None" if rect is None else "Some([{}])".format(
            ", ".join(q(rect.get(k)) for k in ("l", "t", "r", "b")))
        paths = []
        for p in shape.find(NS + "pathLst").findall(NS + "path"):
            cmds = ", ".join(command(c) for c in p)
            paths.append(
                "StaticPath {{ w: {}, h: {}, fill: PathFill::{}, stroke: {}, extrusion_ok: {}, cmds: &[{}] }}".format(
                    p.get("w", "0") + ".0", p.get("h", "0") + ".0", FILL[p.get("fill", "norm")],
                    flag(p, "stroke"), flag(p, "extrusionOk"), cmds))
        out.append(
            "    StaticDef {{ name: {}, av: {}, gd: {}, ah: {}, rect: {}, cxn: {}, paths: &[{}] }},".format(
                q(shape.tag), guides(shape.find(NS + "avLst")), guides(shape.find(NS + "gdLst")),
                handles(shape), rect_s, sites(shape), ", ".join(paths)))
    out.append("];")
    return "\n".join(out) + "\n"


def main() -> None:
    check = "--check" in sys.argv[1:]
    stale = []
    for source, errata, target, const, what in TABLES:
        text = table(SOURCES / source, errata, const, what)
        path = OUT / target
        if check:
            if not path.exists() or path.read_text() != text:
                stale.append(str(path))
        else:
            path.write_text(text)
    if stale:
        sys.exit("not the tables the sources produce; rerun without --check: " + ", ".join(stale))


if __name__ == "__main__":
    main()
