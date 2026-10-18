"""TrueType edits the embedded-font decks of the undrawn-parts probe are made with, in plain Python
(no fontTools on the machine): a face renamed so no installed font shares its family, a face whose
character map keeps only some characters (what a subset embedding leaves), the Embedded OpenType
container PowerPoint wraps a face in, with and without its XOR flag, and the GUID obfuscation of
ECMA-376 Part 2.
"""

import struct


def tables(sfnt):
    """`{tag: bytes}` of the sfnt's tables, and its version tag."""
    version, count = struct.unpack(">4sH", sfnt[:6])
    out = {}
    for i in range(count):
        tag, _, offset, length = struct.unpack(">4sIII", sfnt[12 + 16 * i:28 + 16 * i])
        out[tag.decode("latin-1")] = sfnt[offset:offset + length]
    return version, out


def checksum(data):
    data += b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def build(version, tabs):
    """The sfnt of `tabs`, checksums and the head's checkSumAdjustment computed."""
    tags = sorted(tabs)
    count = len(tags)
    power = 1
    while power * 2 <= count:
        power *= 2
    header = struct.pack(">4sHHHH", version, count, power * 16, power.bit_length() - 1, count * 16 - power * 16)
    tabs = dict(tabs)
    if "head" in tabs:
        head = bytearray(tabs["head"])
        head[8:12] = b"\0\0\0\0"
        tabs["head"] = bytes(head)
    offset = 12 + 16 * count
    records, body = b"", b""
    for tag in tags:
        data = tabs[tag]
        records += struct.pack(">4sIII", tag.encode("latin-1"), checksum(data), offset + len(body), len(data))
        body += data + b"\0" * (-len(data) % 4)
    font = bytearray(header + records + body)
    if "head" in tabs:
        i = tags.index("head")
        at = struct.unpack(">I", font[12 + 16 * i + 8:12 + 16 * i + 12])[0]
        adjust = (0xB1B0AFBA - checksum(bytes(font))) & 0xFFFFFFFF
        font[at + 8:at + 12] = struct.pack(">I", adjust)
    return bytes(font)


def name_table(family, style="Regular"):
    """A format 0 name table naming `family` and `style` on the Macintosh and Windows platforms."""
    full = f"{family} {style}" if style != "Regular" else family
    postscript = full.replace(" ", "")
    names = {1: family, 2: style, 3: f"{postscript};probe", 4: full, 6: postscript}
    records = []
    for nid, text in names.items():
        records.append((1, 0, 0, nid, text.encode("mac_roman")))
        records.append((3, 1, 0x409, nid, text.encode("utf-16-be")))
    records.sort()
    head = struct.pack(">HHH", 0, len(records), 6 + 12 * len(records))
    strings, recs = b"", b""
    for platform, encoding, language, nid, data in records:
        recs += struct.pack(">HHHHHH", platform, encoding, language, nid, len(data), len(strings))
        strings += data
    return head + recs + strings


def renamed(sfnt, family):
    version, tabs = tables(sfnt)
    tabs["name"] = name_table(family)
    return build(version, tabs)


def cmap_glyphs(cmap):
    """`{code point: glyph}` from the (3, 1) format 4 subtable."""
    _, count = struct.unpack(">HH", cmap[:4])
    for i in range(count):
        platform, encoding, offset = struct.unpack(">HHI", cmap[4 + 8 * i:12 + 8 * i])
        if (platform, encoding) == (3, 1) and struct.unpack(">H", cmap[offset:offset + 2])[0] == 4:
            sub = cmap[offset:]
            segs = struct.unpack(">H", sub[6:8])[0] // 2
            ends = struct.unpack(f">{segs}H", sub[14:14 + 2 * segs])
            starts = struct.unpack(f">{segs}H", sub[16 + 2 * segs:16 + 4 * segs])
            deltas = struct.unpack(f">{segs}h", sub[16 + 4 * segs:16 + 6 * segs])
            ro_at = 16 + 6 * segs
            ranges = struct.unpack(f">{segs}H", sub[ro_at:ro_at + 2 * segs])
            out = {}
            for s in range(segs):
                for c in range(starts[s], ends[s] + 1):
                    if c == 0xFFFF:
                        continue
                    if ranges[s] == 0:
                        g = (c + deltas[s]) & 0xFFFF
                    else:
                        at = ro_at + 2 * s + ranges[s] + 2 * (c - starts[s])
                        g = struct.unpack(">H", sub[at:at + 2])[0]
                        g = (g + deltas[s]) & 0xFFFF if g else 0
                    if g:
                        out[c] = g
            return out
    raise ValueError("no (3, 1) format 4 cmap")


def format4(glyphs):
    """A cmap of one (3, 1) format 4 subtable mapping each code point to its glyph, one segment
    a character."""
    codes = sorted(glyphs) + [0xFFFF]
    segs = len(codes)
    ends = codes
    starts = codes
    deltas = [(glyphs[c] - c) & 0xFFFF if c != 0xFFFF else 1 for c in codes]
    power = 1
    while power * 2 <= segs:
        power *= 2
    body = struct.pack(">HHHH", segs * 2, power * 2, power.bit_length() - 1, segs * 2 - power * 2)
    body += struct.pack(f">{segs}H", *ends) + b"\0\0" + struct.pack(f">{segs}H", *starts)
    body += struct.pack(f">{segs}H", *deltas) + struct.pack(f">{segs}H", *([0] * segs))
    sub = struct.pack(">HHH", 4, 6 + len(body), 0) + body
    return struct.pack(">HHHHI", 0, 1, 3, 1, 12) + sub


def keeping(sfnt, chars):
    """The face with a character map holding only `chars`: the others have no glyph."""
    version, tabs = tables(sfnt)
    glyphs = cmap_glyphs(tabs["cmap"])
    tabs["cmap"] = format4({ord(c): glyphs[ord(c)] for c in set(chars) if ord(c) in glyphs})
    return build(version, tabs)


def utf16(text):
    data = text.encode("utf-16-le")
    return struct.pack("<H", len(data)) + data


def eot(sfnt, xor=False, version=0x00020001):
    """The face in an Embedded OpenType container of `version` (0x00020001 or 0x00020002, which
    adds an empty signature and EUDC font), its payload XOR'd with 0x50 under the
    XORENCRYPTDATA flag when `xor`."""
    _, tabs = tables(sfnt)
    os2, head = tabs["OS/2"], tabs["head"]
    names = {}
    name = tabs["name"]
    count, strings = struct.unpack(">2xHH", name[:6])
    for i in range(count):
        platform, _, _, nid, length, offset = struct.unpack(">HHHHHH", name[6 + 12 * i:18 + 12 * i])
        if platform == 3:
            names[nid] = name[strings + offset:strings + offset + length].decode("utf-16-be")
    payload = bytes(b ^ 0x50 for b in sfnt) if xor else sfnt
    flags = 0x10000000 if xor else 0
    weight = struct.unpack(">H", os2[4:6])[0]
    fs_type = struct.unpack(">H", os2[8:10])[0]
    panose = os2[32:42]
    unicode_range = struct.unpack(">4I", os2[42:58])
    selection = struct.unpack(">H", os2[62:64])[0]
    code_pages = struct.unpack(">2I", os2[78:86]) if len(os2) >= 86 else (0, 0)
    adjust = struct.unpack(">I", head[8:12])[0]
    tail = (b"\0\0" + utf16(names.get(1, "")) + b"\0\0" + utf16(names.get(2, "")) + b"\0\0"
            + utf16(names.get(5, "Version 1.0")) + b"\0\0" + utf16(names.get(4, "")) + b"\0\0" + utf16(""))
    if version == 0x00020002:
        # RootStringCheckSum, EUDCCodePage, Padding6, SignatureSize, EUDCFlags, EUDCFontSize.
        tail += struct.pack("<IIHHII", 0x50475342, 0, 0, 0, 0, 0)
    fixed = struct.pack("<II", version, flags) + panose + struct.pack(
        "<BBIHH4I2II4I", 1, selection & 1, weight, fs_type, 0x504C, *unicode_range, *code_pages, adjust, 0, 0, 0, 0)
    size = 8 + len(fixed) + len(tail) + len(payload)
    return struct.pack("<II", size, len(payload)) + fixed + tail + payload


def obfuscated(data, guid):
    """`data` with its first 32 bytes XOR'd with `guid` (written `{XXXXXXXX-...}`) read back to
    front, as a part named for the GUID is stored."""
    digits = bytes.fromhex(guid.strip("{}").replace("-", ""))
    out = bytearray(data)
    for i in range(32):
        out[i] ^= digits[15 - i % 16]
    return bytes(out)
