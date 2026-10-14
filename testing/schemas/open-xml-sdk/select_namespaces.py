"""Select the Open XML SDK schema descriptions SlideGlance models.

A schema description is selected when its target namespace belongs to
PresentationML, DrawingML, the PowerPoint extensions, the drawing extensions or
ThemeML, and no ECMA-376 schema under testing/schemas/ecma-376 already declares
that namespace. DrawingML for Word and Excel hosts is left out, because its
elements only occur in Word and Excel documents.

Reachability through the SDK's child lists is not used: those lists do not link
an element that only occurs inside mc:AlternateContent, such as the morph
transition or a 3D model, so a walk over them misses namespaces PowerPoint writes.

Usage: python3 select_namespaces.py <sdk-data-dir> <ecma-376-dir>   (prints JSON)
"""
import glob
import json
import os
import re
import sys

FAMILIES = (
    "http://schemas.openxmlformats.org/presentationml/",
    "http://schemas.openxmlformats.org/drawingml/",
    "http://schemas.microsoft.com/office/powerpoint/",
    "http://schemas.microsoft.com/office/drawing/",
    "http://schemas.microsoft.com/office/thememl/",
)
OTHER_HOSTS = (
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing",
)


def load(path):
    with open(path, encoding="utf-8-sig") as f:
        return json.load(f)


def main(sdk_root, ecma_dir):
    declared = set()
    for xsd in glob.glob(os.path.join(ecma_dir, "*.xsd")):
        with open(xsd, encoding="utf-8-sig") as f:
            m = re.search(r'targetNamespace="([^"]+)"', f.read())
        if m:
            declared.add(m.group(1))
    prefixes = {n["Uri"]: n["Prefix"] for n in load(os.path.join(sdk_root, "namespaces.json"))}
    selected = {}
    for path in sorted(glob.glob(os.path.join(sdk_root, "schemas", "*.json"))):
        doc = load(path)
        uri = doc.get("TargetNamespace", "")
        if not uri.startswith(FAMILIES) or uri in OTHER_HOSTS or uri in declared:
            continue
        selected[os.path.basename(path)] = {
            "prefix": prefixes.get(uri, ""),
            "uri": uri,
            "types": len(doc.get("Types", [])),
            "enums": len(doc.get("Enums", [])),
        }
    json.dump(selected, sys.stdout, indent=2)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
