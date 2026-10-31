# testing/fixtures/fonts

Test fonts loaded by font-driven tests from a stable path
(`testing/fixtures/fonts/<file>`) without depending on the host's
installed font catalog.

## What lives here

Synthetic faces built for one test each: `SlideglanceTest-Regular.ttf`,
its `.woff2` form, and `SlideglanceTest.ttc`, a two-face collection.
`SlideglanceTest-MacNames.ttc` is the same collection with the
Windows-platform name records removed from every face but Light, the
shape of Apple's bundled collections; `make-mac-names.py` derives it
from `SlideglanceTest.ttc` with fontTools.
`SlideglanceTest-SemiBold.ttf` is the Regular renamed the way a face of a
family with more than two weights is named: `Slideglance Test SemiBold` as
its legacy family (name ID 1), `Slideglance Test` as its typographic
family (name ID 16), weight class 600; `make-typographic-names.py`
derives it. A face answers to both names, and a reader that takes one of
them calls the other missing.
`SlideglanceTest-ArabicKern.ttf` is the Arabic letters and `A` · `V` of
DejaVu Sans with their `GSUB` joining forms, a legacy `kern` table
holding one pair and no `GPOS`, the shape of Arial on macOS, which
sends a shaper down its `kern`-table path for an Arabic run;
`make-arabic-kern.py` derives it from `DejaVuSans.ttf` here, renamed as the DejaVu
licence (`LICENSE-DejaVu.txt` beside the source) asks of a modified
face.

`embed-font-guid.fntdata` is a small face written as an embedded font part named
`{12345678-1234-1234-1234-1234567890AB}.fntdata`, its first 32 bytes obfuscated with that
GUID as ECMA-376 Part 2 describes; the key order is the standard's, not this
repository's code, so a reader that unscrambles it reads the standard the same way.

`SlideglanceTest-MtxSample.ttf` is the printable ASCII and a row of accented letters
of DejaVu Sans, hinted, with composite glyphs and an `hdmx` table whose widths differ
from the advance-width prediction by -1, 0 or +1, renamed as the DejaVu licence asks of a
modified face. `SlideglanceTest-MtxSample.eot` and `DejaVuSans.mtx.eot` are it and
DejaVu Sans whole as MicroType Express compressed Embedded OpenType, written by the
encoder of sfntly (Apache License 2.0, https://github.com/googlefonts/sfntly);
`make-mtx-sample.py` derives all three, deterministically, given sfntly's classes.

`SlideglanceTest-Localized.ttf` is the Regular named `Slideglance Test
Localized` in English and once each in Korean, Japanese, Simplified
Chinese and Traditional Chinese (Windows `name` records, id 1), the shape
of a family a deck written on a CJK system names in its own language;
`make-localized-names.py` derives it.
`SlideglanceTest-LocalizedSemilight.ttf` is a weight-300 face of that
family whose typographic family (id 16) is spelled in the same five
languages and whose legacy family (id 1) carries `Semilight`, the shape of
`malgunsl.ttf` beside `malgun.ttf`; `make-localized-semilight.py` derives it.
`SlideglanceTest-Symbol.ttf` is the Regular named `Slideglance Test
Pictures` with bit 31 of the `OS/2` `ulCodePageRange1` (the symbol
character set) set and a Microsoft Symbol `cmap` subtable (platform 3,
encoding 0), the two marks a symbol font carries in the face whatever
its name says; `make-symbol-face.py` derives it.

`SlideglanceTest-FallbackA.ttf`, `SlideglanceTest-FallbackB.ttf` and
`SlideglanceTest-FallbackC.otf` are the three faces the per-glyph
fallback cases draw from; `make-fallback-trio.py` derives them from
`DejaVuSans.ttf` here and the app set's Noto Sans CJK KR, renamed as their licences
ask. A carries `xyze`, a space and a combining acute; B carries `#`
alone; C carries `#`, `한`, `か`, `漢`, `xyz` and a space. `#` is in B
and in C at different advances, so which of the two a run asked first
shows in its width, and no face carries Thai `ก`.
`SlideglanceTest-ColourGlyph.ttf` is A with one colour glyph more, mapped to U+1F600 as
Apple Color Emoji draws one: an em-wide advance, an outline of two lone points that encloses
nothing, and a PNG in an `sbix` strike; `make-colour-glyph.py` derives it.
`SlideglanceTest-FallbackSerif.ttf` is A with its `OS/2` PANOSE saying a
serifed Latin text face (2, 2), the letterform that sends a run's missing
East Asian characters to the platform's serif list;
`make-fallback-serif.py` derives it.

`SlideglanceTest-PairRegular.otf` and `SlideglanceTest-PairBold.otf` are
one family, `Slideglance Test Pair`, whose bold file lacks what its
regular file carries; `make-bold-gap-pair.py` derives them from the
app set's Noto Sans CJK KR (`scripts/fetch-fonts.py` fetches it),
renamed as its licence asks. Both carry
`Abxyz` and a space; the regular file also carries `한`, `か`, `汉` and
`漢`. The bold file's weight is its descriptors (700, bold), not its
ink.

`SlideglanceTest-VertVariable.ttf` and `SlideglanceTest-VertStatic.ttf`
are one face drawn twice, with and without an `fvar` table: squares for
`日`, `、`, `。`, `，`, `（`, `）`, `「`, `」`, `‥`, `…`, `ˊ` and `ˇ`, their
vertical forms and the combining acute and caron, and a `vert` lookup whose
coverage is glyph ranges, `、` to `」`, `‥` `…` and `ˊ` `ˇ`, the shape of
Noto Sans CJK's, so PowerPoint's reading of it draws `…` as the vertical
`‥` (U+FE30) and `ˇ` (600 units) as the combining acute (no advance).
`make-vert-ellipsis.py` writes them with fontTools and checks the coverage is
written as ranges.

`DejaVuSans.ttf` is a real face a test reads when it needs one, under
`LICENSE-DejaVu.txt` beside it. It covers Latin, Greek, Cyrillic, Hebrew
and Arabic and carries no Han, kana or Hangul. A test about CJK reads the
app set's faces from the cache `scripts/fetch-fonts.py` fills.

A fixture added here is a TTF / OTF / TTC file whose licence permits
redistribution: a **SIL Open Font License** face (ship `OFL.txt`
alongside), or an **Apache-2.0** / **MIT** one. A copyrighted system
face (Apple SD Gothic Neo, Microsoft Yi Baiti, …) is licensed for OS
use only and is never checked in.

## Existing call sites

Search for `testing/fixtures/fonts` in the workspace to find tests
that load from this directory. Without the matching file present they
panic at runtime, but the surrounding crate still compiles.

`SlideglanceTest-Shape-*.ttf` carry the `name` tables, weights and slant
bits of Malgun Gothic, Yu Gothic, Microsoft YaHei and Microsoft JhengHei
(regular and their Light or Semilight), of Calibri (regular, Light,
Light Italic) and of Arial (regular), over the Regular's outlines, so a test registers those
families as a machine holds them; `make-family-shapes.py` derives them.
