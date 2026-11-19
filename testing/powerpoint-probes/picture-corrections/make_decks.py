"""Writes the picture-corrections probe decks: one picture whose blip carries the picture
corrections extension (`a14:imgProps` under `{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}`), so a
saved copy shows what PowerPoint writes for each correction.

    python3 -I make_decks.py <out dir> [<HD Photo file>]

Each deck is one slide holding one picture, 256 by 192 px drawn at 256 by 192 pt. The test
picture (`TEST`) holds flat ramps, a palette of patches, two impulses and an edge, and hue
ramps; the layer picture of the `pc-open-*` decks (`OTHER`) is a checkerboard, so a render
shows whether PowerPoint drew the blip or the layer.

| Deck | What it states |
| --- | --- |
| `pc-open-hd-png` | blip the test picture; layer the checkerboard as PNG under the hdphoto relationship; brightness +40 % |
| `pc-open-img-png` | the same with the layer under the image relationship |
| `pc-open-hd-jpg` | the same with the layer a JPEG under the hdphoto relationship |
| `pc-open-hd-wdp` | the same with the layer the HD Photo file named on the command line (only when one is named) |
| `pc-open-self` | blip the test picture; layer the test picture as PNG under the hdphoto relationship; brightness +40 % |
| `pc-plain` | the test picture with no correction, for picking corrections on screen |
| `pc-reset` | per slide the test picture stating every correction (a layer of its own), 회색조, 30 % transparency and a shadow, drawn at another aspect: what each 원래대로 takes off (`reset.py`), and a last slide with nothing stated for a slider dragged and cancelled |
"""

import colorsys
import json
import os
import struct
import zlib
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "shape-editing"))
from make_screen_decks import BASE, FIXTURES_COMMIT, markers  # noqa: E402

sys.path.insert(0, os.path.join(HERE, ".."))
from probe_deck import (  # noqa: E402
    IMAGE_REL, LAYOUT_REL, MEDIA_TYPES, Slide, deck_at, png, relationships, slide_xml, write_deck,
)

HDPHOTO_REL = "http://schemas.microsoft.com/office/2007/relationships/hdphoto"
EXT_URI = "{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}"
A14 = "http://schemas.microsoft.com/office/drawing/2010/main"
W, H = 256, 192
EMU_PER_PT = 12700
PALETTE = [
    (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (0, 255, 255), (255, 0, 200),
    (255, 255, 255), (0, 0, 0), (128, 128, 128), (200, 120, 40), (40, 120, 200), (120, 200, 40),
    (230, 190, 170), (60, 30, 90), (16, 16, 16), (240, 240, 240),
]


def test_pixel(x, y):
    """The test picture: rows of 16 px each, then the impulse field and the hue ramps."""
    if y < 16:
        return (x, x, x)
    if y < 32:
        return (x, 0, 0)
    if y < 48:
        return (0, x, 0)
    if y < 64:
        return (0, 0, x)
    if y < 80:
        return (x, 255 - x, 128)
    if y < 96:
        return PALETTE[x // 16]
    if y < 160:
        # Gray 128 holding a white impulse at (48, 128), a black one at (112, 128) and a step
        # from 64 to 192 at x = 192.
        if (x, y) == (48, 128):
            return (255, 255, 255)
        if (x, y) == (112, 128):
            return (0, 0, 0)
        if x >= 160:
            return (64, 64, 64) if x < 192 else (192, 192, 192)
        return (128, 128, 128)
    sat = 1.0 if y < 176 else 0.5
    r, g, b = colorsys.hsv_to_rgb(x / W, sat, 1.0)
    return (round(r * 255), round(g * 255), round(b * 255))


def mirrored_pixel(x, y):
    return test_pixel(W - 1 - x, y)


def other_pixel(x, y):
    return (255, 0, 255) if (x // 32 + y // 32) % 2 == 0 else (0, 160, 0)


def png_rgba(w, h, pixel):
    """An RGBA PNG of `w` by `h` pixels, `pixel(x, y)` giving each pixel's `(r, g, b, a)`."""
    raw = b"".join(b"\x00" + b"".join(bytes(pixel(x, y)) for x in range(w)) for y in range(h))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def alpha_pixel(x, y):
    """The test picture with alpha falling from 255 at the left to 0 at the right."""
    return (*test_pixel(x, y), 255 - x)


def mixed_alpha_pixel(x, y):
    """The test picture with an alpha that does not follow its colour: every level from 0 to 255
    on each row, in another order on each."""
    return (*test_pixel(x, y), (x * 7 + y * 13) % 256)


def big_pixel(x, y):
    """The test picture enlarged four times, each pixel a 4 by 4 block."""
    return test_pixel(x // 4, y // 4)


def jpeg_of(png_bytes):
    """The PNG re-encoded as a baseline JPEG by macOS's sips."""
    with tempfile.TemporaryDirectory() as tmp:
        src = os.path.join(tmp, "in.png")
        dst = os.path.join(tmp, "out.jpg")
        with open(src, "wb") as f:
            f.write(png_bytes)
        subprocess.run(["sips", "-s", "format", "jpeg", src, "--out", dst], check=True, capture_output=True)
        with open(dst, "rb") as f:
            return f.read()


def effects_xml(effects):
    """`a14:imgEffect` elements for `[(name, {attr: value})]`."""
    return "".join(
        "<a14:imgEffect><a14:{n} {a}/></a14:imgEffect>".format(
            n=name, a=" ".join(f'{k}="{v}"' for k, v in attrs.items()))
        for name, attrs in effects
    )


def picture(effects, layer_rid="rId3", size=(W, H)):
    ext = ""
    if effects is not None:
        ext = (
            f'<a:extLst><a:ext uri="{EXT_URI}"><a14:imgProps xmlns:a14="{A14}">'
            f'<a14:imgLayer r:embed="{layer_rid}">{effects_xml(effects)}</a14:imgLayer>'
            "</a14:imgProps></a:ext></a:extLst>"
        )
    x, y = 72 * EMU_PER_PT, 72 * EMU_PER_PT
    return (
        '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Probe"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rId2">{ext}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{size[0] * EMU_PER_PT}" cy="{size[1] * EMU_PER_PT}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def one(out, name, effects, layer=None):
    """A deck of one picture: blip the test picture, and the layer `(relationship type, part
    name, bytes)` when effects are stated."""
    media = {"test.png": png(W, H, test_pixel)}
    rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"), ("rId2", IMAGE_REL, "../media/test.png")]
    if layer is not None:
        kind, part, data = layer
        media[part] = data
        rels.append(("rId3", kind, f"../media/{part}"))
    slide = Slide(slide_xml(picture(effects)), relationships(*rels), media)
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), [slide])


# The on-screen decks: per slide, the corrections the XML states (a layer of the test picture
# under the hdphoto relationship when any is stated) and the pane row set on screen with its value.
PERCENTS = ("-80%", "-40%", "-20%", "20%", "40%", "80%")
SCREEN = {
    "pc-sharpen": [([], ("선명도", v)) for v in ("-100%", "-75%", "-50%", "-25%", "25%", "50%", "75%", "100%")],
    "pc-bright": [([], ("밝기", v)) for v in PERCENTS],
    "pc-contrast": [([], ("대비", v)) for v in PERCENTS],
    "pc-sat": [([], ("채도", v)) for v in ("0%", "33%", "66%", "150%", "200%", "300%", "400%")],
    "pc-temp": [([], ("온도", v)) for v in ("4700", "5300", "5900", "7200", "8800", "11200")],
    "pc-combo": [
        ([("brightnessContrast", {"bright": 40000})], ("대비", "40%")),
        ([("brightnessContrast", {"bright": -40000})], ("대비", "-40%")),
        ([("saturation", {"sat": 200000})], ("밝기", "40%")),
        ([("sharpenSoften", {"amount": 50000})], ("밝기", "40%")),
        ([("colorTemperature", {"colorTemp": 8800})], ("채도", "200%")),
        ([("saturation", {"sat": 200000}), ("brightnessContrast", {"bright": 40000})], ("선명도", "50%")),
        ([("brightnessContrast", {"bright": 40000}), ("saturation", {"sat": 200000})], ("선명도", "50%")),
        ([("colorTemperature", {"colorTemp": 4700})], ("밝기", "-40%")),
    ],
    # Blip the test picture, layer the test picture mirrored: which one the corrections start from.
    "pc-source": [(None, ("밝기", "20%"))],
    # Two rows set in turn on one picture: what PowerPoint writes and bakes for two corrections.
    "pc-pairs": [
        ([], [["밝기", "40%"], ["대비", "40%"]]),
        ([], [["대비", "40%"], ["밝기", "40%"]]),
        ([], [["채도", "200%"], ["밝기", "40%"]]),
        ([], [["밝기", "40%"], ["채도", "50%"]]),
        ([], [["선명도", "50%"], ["밝기", "40%"]]),
        ([], [["온도", "8800"], ["채도", "50%"]]),
        ([], [["채도", "50%"], ["온도", "8800"], ["대비", "-40%"], ["선명도", "-50%"]]),
    ],
    # Whether the pane shows the corrections a deck states (a PNG layer under hdphoto).
    "pc-reread": [
        ([("brightnessContrast", {"bright": 40000})], ["밝기", None]),
        ([("saturation", {"sat": 50000})], ["채도", None]),
    ],
    # Soften on grey fields of other sizes and shapes: what the blur's reach follows.
    "pc-soften": [([], ("선명도", "-50%"), k) for k in ("field-256x192", "field-512x128", "field-128x512", "field-400x300", "field-512x512")],
    "pc-soften-tall": [([], ("선명도", "-50%"), k) for k in ("field-128x512", "field-192x256")],
    # The picture's kind: a JPEG blip with no layer (what PowerPoint makes the layer and the
    # baked picture), a picture with alpha, a picture four times larger drawn at the same size,
    # and the test picture drawn twice as large.
    "pc-kinds": [
        ([], ("밝기", "20%"), "jpeg"),
        ([], ("밝기", "20%"), "alpha"),
        ([], ("선명도", "50%"), "big"),
        ([], ("선명도", "-50%"), "big"),
        ([], ("선명도", "50%"), "wide"),
        ([], ("채도", "200%"), "alpha"),
        ([], ("대비", "-80%"), "alpha"),
        ([], ("밝기", "0%"), "png"),
        ([], ("온도", "4700"), "png"),
        ([], ("온도", "1500"), "png"),
    ],
    # Partly transparent pixels under each correction: the test picture with an alpha that does
    # not follow its colour (`mixed_alpha_pixel`).
    "pc-alpha": [
        ([], ("온도", "4700"), "alpha-mixed"),
        ([], ("온도", "4700"), "alpha-mixed"),
        ([], ("온도", "8800"), "alpha-mixed"),
        ([], ("선명도", "50%"), "alpha-mixed"),
        ([], ("선명도", "-50%"), "alpha-mixed"),
        ([], ("밝기", "-40%"), "alpha-mixed"),
        ([], ("밝기", "40%"), "alpha-mixed"),
        ([], ("대비", "40%"), "alpha-mixed"),
        ([], ("대비", "-40%"), "alpha-mixed"),
        ([], ("채도", "50%"), "alpha-mixed"),
        ([], ("채도", "300%"), "alpha-mixed"),
        ([], [["온도", "8800"], ["밝기", "40%"]], "alpha-mixed"),
        ([], [["선명도", "50%"], ["대비", "-40%"]], "alpha-mixed"),
    ],
}


def field_pixel(w, h):
    """A grey field of `w` by `h` pixels: a white 4 by 4 block at its centre and a step from 64
    to 192 a quarter of the way in, for reading a blur's reach."""
    def pixel(x, y):
        if w // 2 - 2 <= x < w // 2 + 2 and h // 2 - 2 <= y < h // 2 + 2:
            return (255, 255, 255)
        if x >= w // 4 and x < w // 4 + w // 8:
            return (64, 64, 64) if x < w // 4 + w // 16 else (192, 192, 192)
        return (128, 128, 128)
    return pixel


def screen_media(kind):
    """The blip of a screen slide of `kind`: (part name, bytes, size drawn in points)."""
    if kind.startswith("field-"):
        w, h = (int(v) for v in kind[len("field-"):].split("x"))
        return f"{kind}.png", png(w, h, field_pixel(w, h)), (256, 256 * h // w) if w >= h else (400 * w // h, 400)
    if kind == "jpeg":
        return "test.jpeg", jpeg_of(png(W, H, test_pixel)), (W, H)
    if kind == "alpha":
        return "alpha.png", png_rgba(W, H, alpha_pixel), (W, H)
    if kind == "alpha-mixed":
        return "alpha-mixed.png", png_rgba(W, H, mixed_alpha_pixel), (W, H)
    if kind == "big":
        return "big.png", png(4 * W, 4 * H, big_pixel), (W, H)
    if kind == "wide":
        return "test.png", png(W, H, test_pixel), (2 * W, 2 * H)
    return "test.png", png(W, H, test_pixel), (W, H)


def screen_deck(out, name, plan):
    """A deck of one picture per slide between the screen markers, and its plan beside it. A
    plan row is (the corrections the XML states, the pane row set, and optionally the picture's
    kind: png, jpeg, alpha, big or wide)."""
    slides = []
    for row in plan:
        stated, kind = row[0], (row[2] if len(row) > 2 else "png")
        part, data, size = screen_media(kind)
        media = {part: data}
        rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"), ("rId2", IMAGE_REL, f"../media/{part}")]
        effects = None
        if stated is None:
            media["mirrored.png"] = png(W, H, mirrored_pixel)
            rels.append(("rId3", HDPHOTO_REL, "../media/mirrored.png"))
            effects = []
        elif stated:
            rels.append(("rId3", HDPHOTO_REL, f"../media/{part}"))
            effects = stated
        slides.append(Slide(slide_xml(markers() + picture(effects, size=size)), relationships(*rels), media))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), slides)
    with open(os.path.join(out, f"{name}.json"), "w") as f:
        rows = []
        for r in plan:
            size = screen_media(r[2] if len(r) > 2 else "png")[2]
            # The picture's centre in inches, where the driver clicks it.
            centre = [1 + size[0] / 2 / 72, 1 + size[1] / 2 / 72]
            rows.append({"stated": r[0], "set": list(r[1]), "kind": r[2] if len(r) > 2 else "png", "centre": centre})
        json.dump(rows, f, ensure_ascii=False, indent=1)


# Every correction, stated with a layer of its own (the mirrored test picture), so the pane reads
# them: what each 원래대로 takes off.
RESET_EFFECTS = [
    ("sharpenSoften", {"amount": 25000}),
    ("colorTemperature", {"colorTemp": 7200}),
    ("saturation", {"sat": 150000}),
    ("brightnessContrast", {"bright": 20000, "contrast": 20000}),
]
# What each pc-reset slide presses: a 원래대로 of the pane by its section, the ribbon's two, and
# the cancelled drag of the last slide.
RESETS = ["그림 수정", "그림 색", "그림 원래대로", "그림 및 크기 원래대로", "drag"]


def reset_picture(stated):
    """A picture with the corrections, 회색조, 70 % opacity and an outer shadow when `stated`,
    drawn 300 by 150 pt (not the picture's own aspect), between the screen markers."""
    if not stated:
        return markers() + picture(None)
    ext = (
        f'<a:extLst><a:ext uri="{EXT_URI}"><a14:imgProps xmlns:a14="{A14}">'
        f'<a14:imgLayer r:embed="rId3">{effects_xml(RESET_EFFECTS)}</a14:imgLayer>'
        "</a14:imgProps></a:ext></a:extLst>"
    )
    x, y = 72 * EMU_PER_PT, 72 * EMU_PER_PT
    return markers() + (
        '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Probe"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rId2"><a:alphaModFix amt="70000"/><a:grayscl/>{ext}</a:blip>'
        '<a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{300 * EMU_PER_PT}" cy="{150 * EMU_PER_PT}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:effectLst><a:outerShdw blurRad="50800" dist="38100" '
        'dir="2700000" algn="tl" rotWithShape="0"><a:prstClr val="black"><a:alpha val="40000"/></a:prstClr>'
        "</a:outerShdw></a:effectLst></p:spPr></p:pic>"
    )


def reset_deck(out):
    slides = []
    for press in RESETS:
        stated = press != "drag"
        media = {"test.png": png(W, H, test_pixel)}
        rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"), ("rId2", IMAGE_REL, "../media/test.png")]
        if stated:
            media["mirrored.png"] = png(W, H, mirrored_pixel)
            rels.append(("rId3", HDPHOTO_REL, "../media/mirrored.png"))
        slides.append(Slide(slide_xml(reset_picture(stated)), relationships(*rels), media))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "pc-reset.pptx"), slides)
    with open(os.path.join(out, "pc-reset.json"), "w") as f:
        centre = [1 + 300 / 2 / 72, 1 + 150 / 2 / 72]
        plain = [1 + W / 2 / 72, 1 + H / 2 / 72]
        json.dump([{"press": p, "centre": plain if p == "drag" else centre} for p in RESETS], f, ensure_ascii=False, indent=1)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    # The probe deck writer gives a content type to the extensions it knows; HD Photo is added here.
    MEDIA_TYPES.setdefault("wdp", "image/vnd.ms-photo")
    bright = [("brightnessContrast", {"bright": 40000})]
    other = png(W, H, other_pixel)
    one(out, "pc-open-hd-png", bright, (HDPHOTO_REL, "other.png", other))
    one(out, "pc-open-img-png", bright, (IMAGE_REL, "other.png", other))
    one(out, "pc-open-hd-jpg", bright, (HDPHOTO_REL, "other.jpeg", jpeg_of(other)))
    one(out, "pc-open-self", bright, (HDPHOTO_REL, "self.png", png(W, H, test_pixel)))
    if len(sys.argv) > 2:
        with open(sys.argv[2], "rb") as f:
            one(out, "pc-open-hd-wdp", bright, (HDPHOTO_REL, "hdphoto1.wdp", f.read()))
    one(out, "pc-plain", None)
    reset_deck(out)
    for name, plan in SCREEN.items():
        screen_deck(out, name, plan)


if __name__ == "__main__":
    main()
