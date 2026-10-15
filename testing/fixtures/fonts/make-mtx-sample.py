#!/usr/bin/env python3
"""Derive SlideglanceTest-MtxSample.ttf from DejaVuSans.ttf beside it, and the
MicroType Express compressed Embedded OpenType forms of both:
SlideglanceTest-MtxSample.eot and DejaVuSans.mtx.eot.

The face is the printable ASCII and a row of accented letters of DejaVu Sans, hinted
(`cvt `, `fpgm`, `prep` and glyph instructions kept) so the compressed form carries
glyph push data and code, with composite glyphs, and with an `hdmx` table whose widths
differ from the advance-width prediction by -1, 0 or +1 so the compressed form carries
surprises. The family is renamed as the DejaVu licence asks of a modified face.
DejaVu Sans whole adds the copies, distances and hop codes a large font's streams hold.

The compressed form is written by sfntly's SfntTool (Apache License 2.0,
https://github.com/googlefonts/sfntly), which implements the W3C MicroType Express
submission's encoder; set SFNTLY_CLASSPATH to its compiled classes and jars. Run from
the repository root with fontTools installed:

    SFNTLY_CLASSPATH=... python3 testing/fixtures/fonts/make-mtx-sample.py
"""

import os
import subprocess
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont, newTable

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "DejaVuSans.ttf"
TARGET = HERE / "SlideglanceTest-MtxSample.ttf"
COMPRESSED = HERE / "SlideglanceTest-MtxSample.eot"
WHOLE_COMPRESSED = HERE / "DejaVuSans.mtx.eot"
FAMILY = "Slideglance Test Mtx Sample"
TEXT = "".join(chr(c) for c in range(0x20, 0x7F)) + "ÀÉÎÕÜàéîõüÅåÇç"
PPEMS = [9, 12, 16]


def add_hdmx(font: TTFont) -> None:
    upem = font["head"].unitsPerEm
    hmtx = font["hmtx"]
    hdmx = newTable("hdmx")
    hdmx.version = 0
    hdmx.hdmx = {}
    for ppem in PPEMS:
        widths = {}
        for gid, name in enumerate(font.getGlyphOrder()):
            advance = hmtx[name][0]
            predicted = ((64 * ppem * advance + upem // 2) // upem + 32) // 64
            surprise = (gid * 7 + ppem) % 3 - 1
            widths[name] = max(0, predicted + surprise)
        hdmx.hdmx[ppem] = widths
    font["hdmx"] = hdmx


def main() -> None:
    font = TTFont(str(SOURCE), recalcTimestamp=False)
    options = subset.Options()
    options.layout_features = []
    options.drop_tables += ["GSUB", "GPOS", "GDEF", "MATH", "kern", "FFTM"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.hinting = True
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(text=TEXT)
    subsetter.subset(font)
    add_hdmx(font)
    name = font["name"]
    for record in name.names:
        if record.nameID in (1, 16):
            record.string = FAMILY
        elif record.nameID == 4:
            record.string = f"{FAMILY} Book"
        elif record.nameID == 6:
            record.string = "SlideglanceTestMtxSample-Book"
    font.save(str(TARGET))
    print(f"wrote {TARGET}")
    classpath = os.environ.get("SFNTLY_CLASSPATH")
    if not classpath:
        raise SystemExit("set SFNTLY_CLASSPATH to write the compressed form")
    for source, target in [(TARGET, COMPRESSED), (SOURCE, WHOLE_COMPRESSED)]:
        subprocess.run(
            [
                "java",
                "-cp",
                classpath,
                "com.google.typography.font.tools.sfnttool.SfntTool",
                "-e",
                "-x",
                str(source),
                str(target),
            ],
            check=True,
        )
        print(f"wrote {target}")


if __name__ == "__main__":
    main()
