"""Write extracted-metrics.tsv: metrics of fonts a deck may name.

build.rs turns the table into the Rust faces and packed advances that
`crate::extracted_metrics` reads, so the text file is the only committed form.

For every face of the families listed in extract-metrics.toml found under the
given font directories, the script records the vertical metrics (hhea, OS/2
typo and win, cap height, x height) and the advance width of every character
it maps in the covered blocks. U+0020..U+00FF is written as one entry per
character; every other block is written as its usual advance plus the
characters that differ from it, which keeps a full-width CJK block to one
entry and its few proportional characters.

Variable fonts are instanced at `variable_weights`. Families listed in the
configuration but not found are reported and left out.

usage: python3 extract-metrics.py <font-dir> [<font-dir> ...]
requires: fontTools
"""
import sys
import tomllib
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTCollection, TTFont, TTLibError
from fontTools.varLib import instancer

HERE = Path(__file__).resolve().parent
CONFIG = HERE / "extract-metrics.toml"
OUT = HERE / "extracted-metrics.tsv"
RATIOS = HERE / "catalogue-ratios.tsv"
# The sample `FontMetricVector::from_face` averages the advance over.
ADVANCE_SAMPLE = " 0123456789abcdefghijklmnopqrstuvwxyz"

BASIC = range(0x20, 0x100)
# Blocks recorded beyond U+00FF: Latin Extended-A, the punctuation, currency,
# enclosed numbers and geometric shapes a deck sets as bullets, then the CJK
# blocks of all four scripts. Rarer blocks are left out to keep the table
# small in the wasm build; their characters measure through the fallback face.
RUN_BLOCKS = [
    (0x0100, 0x017F), (0x2000, 0x206F), (0x20A0, 0x20CF), (0x2190, 0x21FF),
    (0x2460, 0x24FF), (0x25A0, 0x25FF), (0x3000, 0x303F), (0x3040, 0x30FF),
    (0x3100, 0x312F), (0x3130, 0x318F), (0x31F0, 0x31FF), (0x3200, 0x32FF),
    (0x3300, 0x33FF), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xAC00, 0xD7A3),
    (0xF900, 0xFAFF), (0xFE30, 0xFE4F), (0xFF00, 0xFFEF),
]
ENGLISH = {0x409, 0}
FONT_SUFFIXES = {".ttf", ".otf", ".ttc", ".otc"}


def names(font, name_id):
    """Every distinct string of `name_id`, English ones first."""
    table = font["name"]
    english, local = [], []
    for rec in table.names:
        if rec.nameID != name_id:
            continue
        try:
            text = rec.toUnicode().strip()
        except UnicodeDecodeError:
            continue
        if not text:
            continue
        is_english = rec.langID in ENGLISH or rec.platformID == 1
        (english if is_english else local).append(text)
    seen, out = set(), []
    for text in english + local:
        if text not in seen:
            seen.add(text)
            out.append(text)
    return out


def typographic_family(font):
    return (names(font, 16) or names(font, 1) or [None])[0]


def glyph_height(font, char, fallback):
    cmap = font.getBestCmap()
    glyph = cmap.get(ord(char))
    if glyph is None:
        return fallback
    glyphs = font.getGlyphSet()
    pen = BoundsPen(glyphs)
    glyphs[glyph].draw(pen)
    return fallback if pen.bounds is None else round(pen.bounds[3])


def widths(font):
    """Per-character advances of U+0020..U+00FF, then each block's usual advance
    and the characters of the block that differ from it.

    A character the face does not map is not recorded: a run of such text is
    drawn and measured in another face, so its advance here is never asked for.
    """
    cmap = font.getBestCmap()
    hmtx = font["hmtx"].metrics
    basic = [(cp, hmtx[cmap[cp]][0]) for cp in BASIC if cp in cmap]
    blocks, exceptions = [], []
    for start, end in RUN_BLOCKS:
        present = [(cp, hmtx[cmap[cp]][0]) for cp in range(start, end + 1) if cp in cmap]
        if not present:
            continue
        counts = {}
        for _, advance in present:
            counts[advance] = counts.get(advance, 0) + 1
        usual = max(sorted(counts), key=counts.get)
        blocks.append((start, end, usual))
        exceptions.extend((cp, advance) for cp, advance in present if advance != usual)
    return basic, blocks, exceptions


def face_record(font, family, path):
    os2 = font["OS/2"]
    hhea = font["hhea"]
    upem = font["head"].unitsPerEm
    # Measured from the outlines: some faces state OS/2 heights their glyphs
    # do not have (MS Gothic states an x height of 0.449 em and draws 0.543).
    cap = glyph_height(font, "H", getattr(os2, "sCapHeight", 0))
    x = glyph_height(font, "x", getattr(os2, "sxHeight", 0))
    basic, blocks, exceptions = widths(font)
    aliases = [n for n in names(font, 1) + names(font, 16) + names(font, 4) if n != family]
    return {
        "family": family,
        "aliases": list(dict.fromkeys(aliases)),
        "weight": os2.usWeightClass,
        "italic": bool(os2.fsSelection & 1) or font["head"].macStyle & 2 != 0,
        "units_per_em": upem,
        "ascender": hhea.ascent,
        "descender": hhea.descent,
        "line_gap": hhea.lineGap,
        "typo_ascender": os2.sTypoAscender,
        "typo_descender": os2.sTypoDescender,
        "typo_line_gap": os2.sTypoLineGap,
        "win_ascent": os2.usWinAscent,
        "win_descent": os2.usWinDescent,
        "use_typo_metrics": bool(os2.fsSelection & (1 << 7)),
        "cap_height": cap,
        "x_height": x,
        "basic": basic,
        "blocks": blocks,
        "exceptions": exceptions,
        "source": path.name,
    }


def open_fonts(path):
    """Every face in a file, a collection yielding each member."""
    if path.suffix.lower() in {".ttc", ".otc"}:
        return list(TTCollection(str(path), lazy=True).fonts)
    return [TTFont(str(path), lazy=True)]


def instances(font, weights):
    if "fvar" not in font:
        yield font
        return
    axes = {a.axisTag: a for a in font["fvar"].axes}
    if "wght" not in axes:
        yield font
        return
    wght = axes["wght"]
    for weight in weights:
        if not wght.minValue <= weight <= wght.maxValue:
            continue
        full = TTFont(font.reader.file.name)
        instance = instancer.instantiateVariableFont(full, {"wght": weight}, updateFontNames=False)
        instance["OS/2"].usWeightClass = weight
        yield instance


def rust_str(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


SCALARS = ("weight", "italic", "units_per_em", "ascender", "descender", "line_gap",
           "typo_ascender", "typo_descender", "typo_line_gap", "win_ascent",
           "win_descent", "use_typo_metrics", "cap_height", "x_height")


def write(faces):
    """Write the table as text; build.rs turns it into Rust and packed advances.

    One `face` line per face (family, aliases joined by `|`, then SCALARS),
    followed by its `basic` line (the 224 advances of U+0020..U+00FF, 0 where
    the face maps nothing), its `block` lines (first, last, usual advance) and
    its `exception` lines (character, advance). Code points are hexadecimal.
    """
    lines = [
        "# @generated by data/extract-metrics.py from the font files; do not edit.",
        "# Regenerate with: python3 data/extract-metrics.py <font-dir> ...",
        "# face\tfamily\taliases\t" + "\t".join(SCALARS),
    ]
    for f in faces:
        scalars = [str(int(f[k])) for k in SCALARS]
        lines.append("\t".join(["face", f["family"], "|".join(f["aliases"])] + scalars))
        basic = dict(f["basic"])
        lines.append("basic\t" + " ".join(str(basic.get(cp, 0)) for cp in BASIC))
        for first, last, advance in f["blocks"]:
            lines.append(f"block\t{first:04X}\t{last:04X}\t{advance}")
        for cp, advance in f["exceptions"]:
            lines.append(f"exception\t{cp:04X}\t{advance}")
    OUT.write_text("\n".join(lines) + "\n")


def ratio_row(name, record):
    """One catalogue row: the ratios `FontMetricVector::from_face` reads.

    Ascender and descender follow ttf-parser (the typographic values where
    USE_TYPO_METRICS is set, else hhea); heights come from the outlines; the
    advance is the integer mean over ADVANCE_SAMPLE.
    """
    upem = record["units_per_em"]
    if record["use_typo_metrics"]:
        asc, desc = record["typo_ascender"], record["typo_descender"]
    else:
        asc, desc = record["ascender"], record["descender"]
    basic = dict(record["basic"])
    advances = [basic[ord(c)] for c in ADVANCE_SAMPLE if ord(c) in basic]
    mean = sum(advances) // len(advances) if advances else 0
    values = [asc / upem, abs(desc) / upem, record["x_height"] / upem,
              record["cap_height"] / upem, mean / upem]
    aliases = "|".join(record["aliases"])
    return "\t".join([name, aliases, str(record["weight"])] + [f"{v:.4f}" for v in values])


def write_ratios(rows):
    lines = [
        "# @generated by data/extract-metrics.py from the font files; do not edit.",
        "# The ratios font_metric.rs's catalogue states, read from each face's file;",
        "# a test holds the catalogue to them.",
        "# family\taliases\tweight\tascender\tdescender\tx_height\tcap_height\tadvance",
    ]
    RATIOS.write_text("\n".join(lines + rows) + "\n")


def main(dirs):
    if not dirs:
        sys.exit(__doc__)
    config = tomllib.loads(CONFIG.read_text())
    wanted = set(config["families"])
    catalogue = set(config["catalogue_families"])
    weights = config["variable_weights"]
    faces = {}
    ratios = {}
    for directory in dirs:
        for path in sorted(Path(directory).expanduser().rglob("*")):
            if path.suffix.lower() not in FONT_SUFFIXES:
                continue
            try:
                members = open_fonts(path)
            except (TTLibError, OSError, AssertionError) as error:
                print(f"skip {path}: {error}", file=sys.stderr)
                continue
            for member in members:
                family = typographic_family(member)
                listed = [n for n in [family] + names(member, 1) if n in wanted | catalogue]
                if not listed:
                    continue
                name = listed[0]
                for font in instances(member, weights):
                    record = face_record(font, name, path)
                    key = (name, record["weight"], record["italic"])
                    if not record["italic"] and key not in ratios:
                        ratios[key] = ratio_row(name, record)
                    if name not in wanted or key in faces:
                        continue
                    faces[key] = record
                    print(f"{family} {record['weight']}{' italic' if record['italic'] else ''}"
                          f" <- {path.name}: {len(record['basic'])} basic, {len(record['blocks'])} blocks,"
                          f" {len(record['exceptions'])} exceptions")
    found = {family for family, _, _ in faces}
    for family in sorted(wanted - found):
        print(f"not found: {family}", file=sys.stderr)
    for family in sorted(catalogue - {family for family, _, _ in ratios}):
        print(f"not found for the catalogue: {family}", file=sys.stderr)
    write([faces[k] for k in sorted(faces)])
    write_ratios([ratios[k] for k in sorted(ratios)])
    print(f"wrote {OUT} ({len(faces)} faces, {OUT.stat().st_size} bytes)")
    print(f"wrote {RATIOS} ({len(ratios)} faces)")


if __name__ == "__main__":
    main(sys.argv[1:])
