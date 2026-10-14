#!/usr/bin/env python3
"""Derive SlideglanceTest-MacNames.ttc from SlideglanceTest.ttc.

Apple's bundled collections (HelveticaNeue.ttc among them) name most
of their faces through Macintosh-platform records only, in Mac Roman,
and carry Unicode records on a few. A reader that decodes only the
Unicode records sees those few faces and registers the bare family
name on whichever of them it meets, which is how `Helvetica Neue`
came to draw in Thin.

This collection reproduces that shape without a copyrighted file:
Regular, Bold and Black keep only their Macintosh records, Light keeps
both. The names themselves are unchanged from the source collection.

Run from the repository root with fontTools installed:

    python3 testing/fixtures/fonts/make-mac-names.py
"""

from pathlib import Path

from fontTools.ttLib import TTCollection

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "SlideglanceTest.ttc"
TARGET = HERE / "SlideglanceTest-MacNames.ttc"
MACINTOSH = 1
WINDOWS = 3
# The face that keeps its Unicode records, by OS/2 weight class.
KEEPS_UNICODE_WEIGHT = 300


def main() -> None:
    collection = TTCollection(str(SOURCE))
    for font in collection.fonts:
        if font["OS/2"].usWeightClass == KEEPS_UNICODE_WEIGHT:
            continue
        name = font["name"]
        name.names = [record for record in name.names if record.platformID == MACINTOSH]
        assert name.names, "a face keeps at least its Macintosh records"
    collection.save(str(TARGET))
    print(f"wrote {TARGET}")


if __name__ == "__main__":
    main()
