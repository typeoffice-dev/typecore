# Undrawn parts probe

Settles what PowerPoint draws for the parts no code of the drawing stack named (plan 03 T16f): an
ink content part in a locked canvas (`a14:contentPart`) and in a chart's drawing
(`cdr14:contentPart`), a content part's comment flag and locks, the canvas flag `a14:isCanvas`, a
DrawingML picture (`pic:pic`) in a graphic frame, a chart's label ranges (`c15:datalabelsRange`,
`c15:showDataLabelsRange`) and label field tables (`c15:dlblFieldTable`), and text in a face the
deck embeds (`p:embeddedFontLst`). Each deck is written over the masters of
`writer/05_charts.pptx` as commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it; the ink is
`ppt/ink/ink1.xml` of `testing/corpus/decks/slideglance1/ink.pptx`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [<deck>...]
```

`make_decks.py` writes the decks and `cases.json`; `run.sh` has PowerPoint draw the named decks
(every deck when none is named) through `testing/reference render` (`$REFERENCE` names a built
binary to use instead of `cargo run`), one deck per lock hold, and `read.py` writes
`readings.json` with poppler's `pdftotext` and `pdffonts`. A `same-*` deck's first slide leaves
the part out and every later slide states it: slides that `alike` lists together are pixel for
pixel the same. `fonttool.py` makes the embedded faces in plain Python: Liberation Mono renamed
`SG Probe Mono` (installed nowhere), a copy whose character map keeps only `Probe`, the Embedded
OpenType container (version 0x00020001 or 0x00020002, with or without XORENCRYPTDATA) and the
GUID obfuscation of ECMA-376 Part 2. `sg1-probe-hangul.fntdata` is the face SlideGlance 1's
`testing/corpus/decks/probes/font-substitution.pptx` embeds, an EOT of a subset of Noto Sans CJK
KR under the SIL Open Font License 1.1.

The extension URIs of the label ranges are `{02D57815-91ED-43cb-92C2-25804820EDAC}` (a series)
and `{CE6537A1-D6FC-4f65-9D91-7224C49458BB}` (labels); PowerPoint drawing the range texts under
them confirms them. The URI under which `a14:isCanvas` is written,
`{42C33886-CC25-47F2-ACA8-312CCD89CECE}`, is the one beside the element's name in
`OfficeArt.framework`'s string table.

| Deck | What it states | What is read |
| --- | --- | --- |
| `same-ink-comment` | a `p:contentPart` of ink, then with `isComment` 1 and 0 and with `a14:cpLocks` | alike |
| `same-gvml-ink` | a locked canvas holding a rectangle, then the rectangle and an `a14:contentPart` of ink | alike |
| `same-gvml-canvas` | the canvas, then with `a14:isCanvas` 1 in its `a:cNvGrpSpPr` | alike |
| `same-cdr-ink` | a chart whose drawing holds a rectangle, then the rectangle and a `cdr14:contentPart` of ink | alike |
| `same-pic` | a rectangle, then the rectangle and a graphic frame holding `pic:pic` of a picture | (repair prompt) |
| `labels-range` | a column chart a slide: values; values and a range of 5 under `showDataLabelsRange`; the range alone, 3 of 5 points cached; a range without the flag; range, series, category and value parted by `; `; rich labels with `CELLRANGE`, `CELLREF` (field table), `VALUE` and `SERIESNAME` fields | `words` |
| `font-none` | text in `SG Probe Mono`, nothing embedded | `faces`, `same_as` |
| `font-attrs-*` | the face in an EOT, the presentation stating neither, one or both of `embedTrueTypeFonts` and `saveSubsetFonts` | `faces`, `same_as` |
| `font-sfnt`, `font-eot2`, `font-eot-xor` | the face as a bare sfnt, in a 0x00020002 EOT, in an EOT under XORENCRYPTDATA, under `embedTrueTypeFonts` | `faces`, `same_as` |
| `font-guid`, `font-guid-plain` | the EOT in a part named for a GUID, obfuscated with it and not | (repair prompt) |
| `font-subset`, `font-listed`, `font-slots` | the face mapping only `Probe`; listed and run as `SG Listed Name`; named in the run's Latin, East Asian and complex script slots | `faces`, `same_as` |
| `font-sg1` | SlideGlance 1's embedded face, a Hangul and Latin run in it | `faces` |

## Results

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6, PNGs by pdftocairo 25.12.0;
982 s in PowerPoint for the full run.

- **Ink**: a locked canvas's `a14:contentPart` and a chart drawing's `cdr14:contentPart` draw their
  ink. The chart drawing's ink fills its anchor's box exactly (its first trace along the box's top
  edge, 70 px down a frame at 48 px whose anchor starts at 5%). The canvas's ink moved the
  canvas's rectangle: the box laid on the frame reached from 13 pt left of the ink's frame and 5 pt
  above it to 7 pt below it. `isComment` 1 and 0 and `a14:cpLocks` draw a content part alike;
  `a14:isCanvas` draws a canvas alike.
- **`pic:pic`** in a graphic frame stops PowerPoint at its repair prompt.
- **Label ranges**: a label under `showDataLabelsRange` shows its point's range text first, before
  the series name, the category and the value, parted by the separator (`Rb; Sales; Q2; 30`); a
  point the cache leaves out shows nothing of it, and a range under labels without the flag shows
  nothing. A point's own rich label fills its fields from the chart, not from the text they store:
  `CELLRANGE` with the range text (`Rb`, not `[Stored]`), a field the label's `dlblFieldTable`
  names with the table's cache (`At Cached`, not `At Oldref`), `VALUE` with the value and
  `SERIESNAME` with the series name (`26 / Sales`, not `999 / Oldname`).
- **Embedded faces**: the face draws only where the presentation states `embedTrueTypeFonts`,
  whatever `saveSubsetFonts` states; it draws from an EOT of either version, with or without
  XORENCRYPTDATA, and a bare sfnt draws as though nothing were embedded (Calibri, pixel for pixel
  the slide of `font-none`). It draws under the typeface the list names whatever family the face
  names, and in whichever slot the run names it. The subset face draws `Probe` and the characters
  it lacks in Calibri. A part named for a GUID stops PowerPoint at its repair prompt, obfuscated or
  not. PowerPoint embeds the face in its PDF under a number (`AAAAAB+13`), not its name.
- **Two earlier sessions** of the same day drew Calibri for EOT faces under both attributes
  (`font-eot-flag`, `font-eot2` as first written); every session after the first face PowerPoint
  drew (`font-sg1`) drew the face under `embedTrueTypeFonts`, in two repeats of four decks too.
