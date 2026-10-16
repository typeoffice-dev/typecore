# Chart plot area probe

Settles where PowerPoint lays out a chart's plot area against its titles and tick labels, by
size and by face. Every deck holds column charts (and one deck horizontal bar charts) in a
864 x 384 px frame, the size of the feature deck's writer charts, with the plot area, the chart
title and the axis titles filled in colours of their own, so each box reads back from the PDF
PowerPoint saves. `make_decks.py` writes the decks over the masters of `writer/05_charts.pptx` as
commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`FIXTURES_COMMIT`); the
`writer-chart` deck is written over `testing/feature-deck/feature-deck.pptx`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/sg-powerpoint/<work-dir>
```

`run.sh` writes the decks and `slides.json` (what each slide states), has PowerPoint draw them
through `testing/reference render`, and `read.py` (PyMuPDF) writes `readings.json`: each slide's
spec, its filled boxes and its text spans, in px at 96 dpi from the frame's top-left.
`crates/slideglance-render/src/chart/layout/tests/probe.rs` lays every slide out again and
compares it with these readings.

| Deck | Slides | What varies |
| --- | --- | --- |
| `bottom-title` | an axis title along the bottom, axes deleted | 8, 10, 14, 18, 24 and 32 pt in Calibri, Arial and Times New Roman; 18 pt Calibri bold; size unstated |
| `left-title` | an axis title up the left, turned | 8 to 32 pt in Calibri and Arial; size unstated |
| `chart-title` | the chart title | 8 to 32 pt in Calibri and Arial; size unstated |
| `labels` | tick labels on both axes, no titles; then with both axis titles at 14 pt | 8, 10, 14, 18 and 24 pt in Calibri and Arial |
| `title-faces` | an axis title along the bottom | 10, 18 and 32 pt in Corbel, Consolas, Aptos, Verdana, Cambria and Malgun Gothic |
| `label-faces` | tick labels on both axes | 10, 18 and 24 pt in Times New Roman and the faces of `title-faces` |
| `bar-labels` | a horizontal bar chart's tick labels | 10, 18 and 24 pt in Calibri, Arial and Verdana |
| `bare-plot` | nothing but the plot, axes deleted | its area filled; unfilled (read from its bars); unfilled in a chart space stating no `c:spPr` |
| `writer-chart` | the feature deck's `charts/stacked-column` chart, as it is, filled, and filled with its legend taken out | |
| `gradient-chart` | the feature deck's `chart-effects/gradients-2` chart, which states nothing but the plot, as it is and with its plot area filled | |

The faces were chosen for where their metrics part: Arial's `hhea` line with its gap (1.1499 em)
is larger than its Windows extent (1.1172 em), Corbel's the other way (1.2075 against 1.2207),
Aptos asks for its typographic metrics, Consolas, Verdana and Cambria differ in ascent and line.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1. The first four decks were drawn in two
sessions (250 s and 243 s for everything in them) and read back the same to the hundredth of a
pixel; `title-faces` and `label-faces` came from the second session, `writer-chart` and
`bar-labels`, `bare-plot` and `gradient-chart` from one session each. E is a face's single-line extent (`usWinAscent` plus
`usWinDescent`, or the `hhea` pair where `fsSelection` bit 7 asks for the typographic metrics),
A its ascent, and H its `hhea` ascender, descender and line gap together, each as a share of the
size.

- **Title boxes**: a chart title's box and an axis title's box, along the bottom or up the left,
  are the text plus 8 px across and the line plus 4 px (1.5 pt above and below), the line being
  the size times the larger of E and H. Every slide in Calibri, Arial, Times New Roman, Corbel,
  Consolas, Aptos, Verdana and Cambria fits within 0.02 px: Arial takes H, Corbel takes E.
- **Title baselines**: a title's baseline stands 1.5 pt below its box's top plus the line less
  the face's descent, rounded to the whole point, on every one of the 58 title slides in those
  eight faces.
- **Malgun Gothic titles**: a Latin title set in Malgun Gothic stood its box 1.3 times E high
  (1.729 em at 10, 18 and 32 pt); one East Asian face does not settle a rule, so the layout does
  not model it.
- **Insets**: with the axes deleted, the plot stands 11 pt in from every edge of the frame, with
  or without a fill on its area or the chart space, titled or not (`gradient-chart`: 14.667 to
  445.333 px of a 460 px frame); an axis title stands 11 pt from the frame's edge with the plot
  against it; the chart title stands 6 pt from the frame's top with the plot 11 pt below it.
- **Gradient bars in the raster**: in `gradient-chart`'s PNG the bars' gradient fills end at
  605.0 px where the plot's foot stands at 605.33 px in the PDF: pdftocairo snaps the shading's
  clip to the pixel, so a bar's foot drawn where the PDF puts it differs from the reference by a
  row of strong pixels.
- **Side labels at the top**: the plot's top stands at the greater of 11 pt and 5 pt plus half of
  E times the side labels' size, in all nine faces within 0.01 px.
- **Labels along the bottom**: the plot's foot stands 6.5 pt plus E and two thirds of A times the
  labels' size above the frame's foot, for column charts' categories and bar charts' values in all
  nine faces within 0.03 px; an axis title beneath them adds 8 px and its box.
- **Side label band**: the plot's left edge stands past the widest value label by a gap that grows
  with the size by a share differing from face to face (0.760 to 0.776 of E); not settled, and the
  layout keeps its 10 pt Calibri readings for it.
- **Unstated sizes**: titles stating no size drew at 10 pt over the fixture's masters and at 18 pt
  (in Arial) over the feature deck's, whose default text style states 18 pt.
- **The writer chart**: its titles are 18 pt Arial, the bottom one 31.6 px high, and the plot stands
  at 46.27, 14.67, 803.07 x 323.07 px with or without its legend, as the title box rule gives.
