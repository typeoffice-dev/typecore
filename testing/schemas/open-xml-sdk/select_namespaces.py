"""Select the Open XML SDK schema descriptions SlideGlance models.

A schema description is selected when its target namespace belongs to
PresentationML, DrawingML, the PowerPoint extensions, the drawing extensions or
ThemeML, or is Office Math. DrawingML for Word and Excel hosts is left out,
because its elements only occur in Word and Excel documents. The model is
generated from these descriptions; the ECMA-376 XSDs stay the authority for the
coverage table's rows, so a description that departs from them shows as an
unbound row.

Reachability through the SDK's child lists is not used: those lists do not link
an element that only occurs inside mc:AlternateContent, such as the morph
transition or a 3D model, so a walk over them misses namespaces PowerPoint writes.

Usage: python3 select_namespaces.py <sdk-data-dir>   (prints JSON)
"""
import glob
import json
import os
import sys

MATH = "http://schemas.openxmlformats.org/officeDocument/2006/math"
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


def main(sdk_root):
    prefixes = {n["Uri"]: n["Prefix"] for n in load(os.path.join(sdk_root, "namespaces.json"))}
    selected = {}
    for path in sorted(glob.glob(os.path.join(sdk_root, "schemas", "*.json"))):
        doc = load(path)
        uri = doc.get("TargetNamespace", "")
        if not (uri.startswith(FAMILIES) or uri == MATH) or uri in OTHER_HOSTS:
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
    main(sys.argv[1])
