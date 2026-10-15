#!/usr/bin/env python3
"""Create ``testing/fixtures/vector-metafile.emf``.

The deck fixtures need a metafile that draws with records rather than by
wrapping a bitmap, and one written here is the only kind whose licence is
not somebody else's question. It is also the only kind whose content is
known: a metafile taken from a corpus draws whatever it draws, and a
snapshot of it says nothing about which records the interpreter played.

The records are the ones a drawing program emits for filled shapes: a
pen and a brush, a rectangle, an ellipse and a triangle. Field layouts
are [MS-EMF] sections 2.3.4.2 (EMR_HEADER), 2.3.5 (the drawing records)
and 2.3.7 (the object records).

Run from anywhere; the path resolves against this file. The output is a
pure function of this script, so re-running without a change to it
leaves the fixture byte-identical.

    python3 scripts/create-metafile.py
"""

from __future__ import annotations

import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "testing" / "fixtures" / "vector-metafile.emf"

EMR_HEADER = 0x01
EMR_EOF = 0x0E
EMR_SELECTOBJECT = 0x25
EMR_CREATEPEN = 0x26
EMR_CREATEBRUSHINDIRECT = 0x27
EMR_ELLIPSE = 0x2A
EMR_RECTANGLE = 0x2B
EMR_POLYGON16 = 0x56

# The picture's device extent in pixels, and the same box in .01 mm,
# which is what the frame field is measured in.
WIDTH_PX, HEIGHT_PX = 200, 120
HUNDREDTHS_MM_PER_PX = 2540 / 96

BRUSH_SOLID = 0x0000
PEN_SOLID = 0x0000


def record(kind: int, payload: bytes) -> bytes:
    """One record: its type, its total size, then its fields."""
    return struct.pack("<II", kind, 8 + len(payload)) + payload


def rectl(left: int, top: int, right: int, bottom: int) -> bytes:
    return struct.pack("<iiii", left, top, right, bottom)


def colorref(red: int, green: int, blue: int) -> bytes:
    """A colour is blue-green-red and one reserved byte, not RGB."""
    return struct.pack("<BBBB", red, green, blue, 0)


def create_pen(handle: int, width: int, color: bytes) -> bytes:
    return record(
        EMR_CREATEPEN,
        struct.pack("<I", handle) + struct.pack("<II", PEN_SOLID, width)
        + struct.pack("<I", 0) + color,
    )


def create_brush(handle: int, color: bytes) -> bytes:
    return record(
        EMR_CREATEBRUSHINDIRECT,
        struct.pack("<I", handle) + struct.pack("<I", BRUSH_SOLID) + color
        + struct.pack("<I", 0),
    )


def select(handle: int) -> bytes:
    return record(EMR_SELECTOBJECT, struct.pack("<I", handle))


def polygon16(points: list[tuple[int, int]]) -> bytes:
    xs = [x for x, _ in points]
    ys = [y for _, y in points]
    bounds = rectl(min(xs), min(ys), max(xs), max(ys))
    body = b"".join(struct.pack("<hh", x, y) for x, y in points)
    return record(EMR_POLYGON16, bounds + struct.pack("<I", len(points)) + body)


def body() -> list[bytes]:
    """The drawing, as the records that make it."""
    return [
        create_pen(1, 3, colorref(0x1A, 0x3D, 0x7A)),
        select(1),
        create_brush(2, colorref(0xE8, 0xC8, 0x60)),
        select(2),
        record(EMR_RECTANGLE, rectl(10, 10, 90, 70)),
        create_brush(3, colorref(0x50, 0xA0, 0x70)),
        select(3),
        record(EMR_ELLIPSE, rectl(110, 10, 190, 70)),
        create_brush(4, colorref(0xC0, 0x50, 0x50)),
        select(4),
        polygon16([(20, 110), (100, 85), (180, 110)]),
    ]


def build() -> bytes:
    records = body()
    # The header counts itself and the end-of-file record.
    count = len(records) + 2
    # One more than the highest handle, per [MS-EMF] 2.3.4.2.
    handles = 5
    eof = record(EMR_EOF, struct.pack("<III", 0, 0x10, 0x14))
    payload = b"".join(records) + eof
    frame_w = round(WIDTH_PX * HUNDREDTHS_MM_PER_PX)
    frame_h = round(HEIGHT_PX * HUNDREDTHS_MM_PER_PX)
    total = 88 + len(payload)
    header = struct.pack("<II", EMR_HEADER, 88)
    header += rectl(0, 0, WIDTH_PX - 1, HEIGHT_PX - 1)
    header += rectl(0, 0, frame_w, frame_h)
    header += struct.pack("<I", 0x464D4520)  # " EMF"
    header += struct.pack("<I", 0x00010000)  # version
    header += struct.pack("<I", total)
    header += struct.pack("<I", count)
    header += struct.pack("<HH", handles, 0)
    header += struct.pack("<II", 0, 0)  # no description
    header += struct.pack("<I", 0)  # no palette entries
    header += struct.pack("<ii", WIDTH_PX, HEIGHT_PX)
    header += struct.pack("<ii", frame_w // 100, frame_h // 100)
    assert len(header) == 88, len(header)
    return header + payload


def main() -> None:
    TARGET.write_bytes(build())
    print(f"wrote {TARGET.relative_to(ROOT)} ({TARGET.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
