# Vertical text probe

Settles where PowerPoint for macOS stands the columns of a turned body (`vert`, `vert270`) and
which vertical forms each face draws for a character standing upright (`eaVert`).

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes two decks over `kinsoku-strict.pptx`'s masters (read from commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e`) and `boxes.json`; `run.sh` has PowerPoint draw them
through `testing/reference render`, and `read.py` (PyMuPDF, numpy, fontTools) writes
`readings.json`.

| Deck | Boxes | What is read |
| --- | --- | --- |
| `turned` | `vert` boxes with no insets, anchored at the top, three columns each, at 14, 16, 18, 22, 24, 32 and 40 pt in Noto Sans CJK KR, Malgun Gothic, Yu Gothic, Microsoft YaHei, Microsoft JhengHei and Calibri, wrapped from one paragraph and in three paragraphs of one line; `vert270` boxes of the first three faces at 16, 18, 24 and 32 pt; the feature deck's `text/vertical` `vert` box as written there (6 pt insets), and the same with Noto alone | each column's baseline from the box's leading edge, from the PDF's character origins |
| `forms` | an `eaVert` box per face of `日「日」日、日。日，日ー日（日）日『日』日【日】日〈日〉日！日？日～日` at 14 pt, in Malgun Gothic, Yu Gothic, Noto Sans CJK KR and JP, Batang, Microsoft YaHei, Meiryo, MS Gothic, MS Mincho, SimSun, Microsoft JhengHei, Gulim, Yu Mincho, DengXian, Noto Serif CJK KR, Hiragino Sans, Apple SD Gothic Neo and PingFang SC; one slide per run language (Japanese, Korean, Simplified Chinese) | each mark's ink between the ideographs around it, from the page drawn at 576 dpi: its width, height and centre in em, and the form of the face's own glyphs it matches |

The PDF's character names are not read for the forms: PowerPoint names a glyph by the lowest code
point the face's `cmap` maps to it (Noto and Yu Gothic name `日` U+2F47), so a name tells which
glyph was drawn only where that glyph has a code point of its own.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1; the two decks took 195 s in PowerPoint
with the reference tool's build.

- **Turned columns**: all 96 `vert` and `vert270` boxes stand their three columns on the whole
  point nearest the first baseline plus the exact steps, as a horizontal body's lines stand: the
  first baseline 1.2 of the size split by the face's Windows ascent and descent, each step 1.2 of
  the size (Noto Sans CJK KR at 16 pt: 15, 35 and 54 pt). Wrapped lines and paragraphs of one
  line read the same. A rule pitching the columns by a phase of a tenth of the size (17 and 17 pt
  apart at 14 pt whatever the face) fits 62 of the 96. The feature deck's box stands at 21, 41 and
  60 pt from its edge, its 6 pt inset and the same three.
- **Vertical forms**: PowerPoint reads the `vert` lookups the `DFLT` script's default language
  system names (every `vert` lookup in a face with no `DFLT` script), whatever the run's language:
  the three languages drew alike in every face. A lookup whose coverage lists glyphs substitutes
  as the specification says; one whose coverage is glyph ranges substitutes only each range's last
  glyph, with the substitute of the range's first. So Malgun Gothic, Batang, Gulim, Microsoft
  YaHei, Microsoft JhengHei, DengXian, SimSun, Meiryo, MS Gothic, MS Mincho and Apple SD Gothic
  Neo (glyph lists) draw every mark their lookups cover in its vertical form; Yu Gothic, Yu Mincho
  and Hiragino Sans (ranges) draw every mark as it lies but `】`, which they draw as the vertical
  `〜` leading its range; Noto Sans and Serif CJK draw `。` as the vertical `、`, `）` as the
  vertical `（` and `】` as the vertical `〈`, `，` in its own form, and the rest as they lie, and
  the KR face draws `！` and `？` in their forms from a glyph-list lookup its default system names,
  which the JP face's leaves out. Against each face's own glyphs, the rule gives the width,
  height and centre of 263 of the 269 marks read (16 faces; PingFang SC drew in Malgun Gothic and
  Apple SD Gothic Neo wrapped into two columns); the other six (Yu Gothic `ー` and `？`, Hiragino
  Sans `『`, `』`, `！` and `？`) stand in the same form and centre with ink a few hundredths of
  an em apart.

`readings.json` holds every reading. `crate::shaping::vertical` in `slideglance-font` reads a
face by the forms rule, `data/extract-metrics.py` records each Office face's forms for the faces
drawing in their stead, and `slideglance-text`'s `line_boxes` stands turned columns as horizontal
lines; the tests `each_face_stands_the_marks_powerpoint_drew_in_vertical_forms`,
`powerpoint_reads_a_range_coverage_by_its_last_glyphs` and
`turned_columns_stand_where_powerpoint_drew_them_for_every_script` pin the readings.
