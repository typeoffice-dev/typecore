# Chart plot area probe

Settles where PowerPoint lays out a chart's plot area against its titles and tick labels, by
size and by face. Every deck holds column charts (and one deck horizontal bar charts) in a
864 x 384 px frame, the size of the feature deck's writer charts, with the plot area, the chart
title and the axis titles filled in colours of their own, so each box reads back from the PDF
PowerPoint saves. `make_decks.py` writes the decks over the masters of `writer/05_charts.pptx` as
commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`FIXTURES_COMMIT`); the
`writer-chart` deck is written over `testing/feature-deck/feature-deck.pptx`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>
```

`run.sh` writes the decks and `slides.json` (what each slide states), has PowerPoint draw them
through `testing/reference render`, and `read.py` (PyMuPDF) writes `readings.json`: each slide's
spec, its filled boxes and its text spans (with each span's width from the decks that hold it),
in px at 96 dpi from a frame standing 36 pt in from the page's top-left; the decks whose frame
stands lower (`writer-chart`, `gradient-chart`, `effect-charts`) read 112 px lower than their
frame's top. `read.py` replaces only the decks whose render folder it is given, so a run of some
decks keeps the others' readings.
`crates/typeslides-render/src/chart/layout/tests/probe.rs` lays every slide out again and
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
| `unstated-none`, `unstated-14`, `unstated-24`, `unstated-defppr-24` | a chart title, an axis title and tick labels stating no size; the chart title under a chart space stating 14 pt; titles stating no paragraph properties | the presentation's default text style: none, 14 or 24 pt at its first level, 24 pt in `a:defPPr` alone |
| `space-sizes` | a chart title, axis titles along the bottom and up the left stating paragraph defaults but no size, and a chart title stating no paragraph properties | the chart space's text size: 8, 12, 18 and 24 pt |
| `label-widths` | value labels up the left; a horizontal bar chart's category labels | labels of one, two, four and six digits and of two decimals at 10, 18 and 24 pt in Calibri, Arial, Verdana and Times New Roman; short and long categories at 10 and 18 pt in Calibri and Arial |
| `ea-title-faces`, `ea-label-faces` | a Latin axis title along the bottom; tick labels | 10, 18 and 32 pt (labels 18 pt) in Malgun Gothic, Batang, Gulim, Meiryo, MingLiU, MS Gothic, MS PGothic, MS Mincho, SimHei, SimSun, Yu Gothic and Yu Mincho |
| `multi-line` | titles of more than one line | two paragraphs at 10, 18 and 32 pt in Calibri and Arial; three paragraphs; paragraphs of 12 and 24 pt; a line broken by `a:br`; one long line; axis titles of two paragraphs |
| `title-wrap`, `title-wrap-narrow` | a chart title of one-letter words long enough to break | 10 and 18 pt, in the 864 px frame and in one 480 px wide |
| `effect-charts` | the feature deck's `chart-effects/style-3`, `series-column`, `soft-edge-column`, `scope-column` and `gradients-1` charts, each as it is and with its plot area filled; every path, clip and picture of the page is recorded | |
| `defrpr-bold` | a chart title and an axis title along the bottom whose paragraph defaults state no `b`; two axis titles up the left | the defaults stating nothing, a size, a face, both, a fill, a size and a fill, the size and face on the paragraph alone over a bare run, and `b="0"`, in Calibri and Arial |
| `axis-order` | 4 pt red axis lines with crossing tick marks, blue gridlines, green series; every path of the page is recorded | a column chart, a horizontal bar chart, a 6 pt line lying on both axes, an area chart and a stacked area chart |
| `left-cap`, `left-cap-narrow` | axis titles up the left of 32 pt paragraphs (one to three in Malgun Gothic, two to four in Calibri) and along the bottom (three of 18 pt, two of 32 pt, Calibri); in the narrow deck also single lines of 48 pt Malgun Gothic and 72 pt Calibri up the left and 48 pt Calibri along the bottom | the frame: 864 and 480 px wide |
| `combo-order` | a column chart and a 6 pt line lying on the category axis, and an area chart and the line, on one pair of axes and with the line on a second pair whose value axis line is orange; an area under a column; every path of the page is recorded with its place in the content stream | |
| `label-order` | data labels filled yellow, at values small enough to straddle the 4 pt category axis line; every path and text of the page is recorded with its place in the content stream | an area, a stacked area, a `midCat` area, a column and a line chart |
| `right-title`, `right-title-narrow` | a column chart with a line on a second pair of axes whose value axis up the right carries a title filled orange | 10, 18 and 32 pt; turned by 5400000 and stating no turn; no labels on the second axis; two to four 32 pt paragraphs; beside a title up the left; in the 480 px frame the paragraphs and one 72 pt line |
| `right-labels` | the `right-title` chart with the second value axis's labels and title varied, the left labels 10 pt Calibri | labels of 18 and 24 pt in Calibri and 18 pt in Arial under an 18 pt title; labels of 10 and 18 pt and no title; no labels under titles of 10 and 32 pt and under none |
| `second-cat` | the `combo-order` chart with the line on a second pair whose category axis is drawn, its line 4 pt olive with crossing tick marks; every path and text is recorded with its place in the content stream | a column chart and an area chart under the line; the second category axis along the bottom and stating the top |
| `scatter-stock` | a scatter chart (a 6 pt line through filled labels) or a stock chart (high-low lines) as the first pair's only chart, the first pair's axis lines 4 pt red; every path and text is recorded | with columns or an area on a second pair; the stock chart with columns on a second pair; columns with the stock chart on a second pair; each alone |
| `line-labels` | 6 pt line series crossing each other, each series' labels filled a colour of their own; every path and text is recorded | two series without markers, two and three with square markers, two scatter series with markers |
| `scatter-labels` | two 6 pt scatter series with labels filled a colour of their own, every point at the same place | the five `c:scatterStyle` values with the series' marker unstated, `none` and square; label positions `t`, `b`, `l`, `r` with marker `none`; the same five styles with the series stating no `c:spPr` and no marker; labels above the points of a scatter and a line chart with the marker unstated, `none` and square at line widths of 0.75, 2.25, 6 and 10 pt |

The faces were chosen for where their metrics part: Arial's `hhea` line with its gap (1.1499 em)
is larger than its Windows extent (1.1172 em), Corbel's the other way (1.2075 against 1.2207),
Aptos asks for its typographic metrics, Consolas, Verdana and Cambria differ in ascent and line.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1. The first four decks were drawn in two
sessions (250 s and 243 s for everything in them) and read back the same to the hundredth of a
pixel; `title-faces` and `label-faces` came from the second session, `writer-chart` and
`bar-labels`, `bare-plot` and `gradient-chart` from one session each; the `unstated-*`,
`label-widths`, `ea-*`, `multi-line` and `effect-charts` decks from one session (260 s), and
`space-sizes` and `title-wrap*` from another (82 s), in the same build; `defrpr-bold`,
`axis-order` and `left-cap*` from one session (125 s), and `left-cap-narrow` again with its single
lines from another. `combo-order`, `label-order` and `right-title*` were drawn by PowerPoint 16.114 in one
session (78 s), and `right-labels`, `second-cat`, `scatter-stock` and `line-labels` by
PowerPoint 16.114 (build 16.114.26101123) in another (37 s); `scatter-labels` by the same build in one session. E is a face's single-line extent (`usWinAscent` plus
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
- **East Asian faces**: a Latin title set in any of the twelve East Asian faces stood its line at
  1.3 times E whatever H, within 0.02 px; their `OS/2.ulCodePageRange1` names a Japanese, Chinese
  or Korean code page, and none of the Latin faces' does. Its baseline stood 1.5 pt below the box's
  top plus A and half of what the line adds to E, rounded to the whole point. A 32 pt title in
  Malgun Gothic or Meiryo, whose box exceeds a fifth of the frame's height, stood the plot's foot a
  fifth of the frame over the inset and ran its box past it.
- **Insets**: with the axes deleted, the plot stands 11 pt in from every edge of the frame, with
  or without a fill on its area or the chart space, titled or not (`gradient-chart`: 14.667 to
  445.333 px of a 460 px frame); an axis title stands 11 pt from the frame's edge with the plot
  against it; the chart title stands 6 pt from the frame's top with the plot 11 pt below it.
- **Gradient bars in the raster**: in `gradient-chart`'s PNG the bars' gradient fills end a row
  above the plot's foot at 605.33 px: the PDF clips the shading at the plot area's clip, which
  it writes rounded down to 0.24 pt (605.12 px; read in `effect-charts` from the
  `chart-effects/gradients-1` bars, whose own clip runs to 605.33), so a bar's foot drawn where
  the plot's foot stands differs from the reference by a row of strong pixels.
- **Side labels at the top**: the plot's top stands at the greater of 11 pt and 5 pt plus half of
  E times the side labels' size, in all nine faces within 0.01 px.
- **Labels along the bottom**: the plot's foot stands 6.5 pt plus E and two thirds of A times the
  labels' size above the frame's foot, for column charts' categories and bar charts' values in all
  nine faces within 0.03 px; an axis title beneath them adds 8 px and its box.
- **Side label band**: value labels up the left start 6.5 pt in from the frame, and the plot's
  left edge stands past the widest by five sixths of A plus half of the descent, times the size
  (0.851 of the size in Times New Roman to 1.028 in Malgun Gothic), within 0.7 px of the widths
  the PDF states over every slide of `label-widths` and `ea-label-faces`; a horizontal bar chart's
  category labels the same.
- **Unstated sizes**: the presentation's default text style decides nothing. A title paragraph
  stating `a:defRPr` but no size drew bold in the theme's minor face, an axis title at the chart
  space's text size and the chart title at 1.2 times it (its box standing that size's lines, its
  PDF stating the text at the whole point), both at 10 pt under a chart space stating no size. A
  title paragraph stating no properties drew at 18 pt in Arial, not bold, under every chart space
  and default text style; the feature deck's writer charts are of that kind.
- **Lines**: a title of several paragraphs, of paragraphs of two sizes or of lines broken by
  `a:br` stood its lines summed, each line by the box rule, within 0.03 px. A chart title broke
  where its next word would take the text past four fifths of the frame less 8 px.
- **Effect charts**: PowerPoint draws gradient fills and effect pictures (glow, shadows, soft
  edges, the styled bars of `c:style` 42) clipped to the plot area, and its PDF writes that clip
  rounded down to 0.24 pt: at 605.12 px of the page where the plot's foot and the solid bar fills
  stand at 605.33. It draws the gridlines, then the bars, then the axis lines and tick marks.
- **Weight of a title**: a title paragraph whose `a:defRPr` states no `b` drew bold whatever else
  it stated (a size, a face, a fill, or the size and face on the paragraph alone over a run stating
  only its language), in the chart title and the axis titles; one stating `b="0"` drew regular.
- **What draws over the series**: in a column, horizontal bar, area and stacked area chart the PDF
  draws the gridlines, then the series, then the axis lines and tick marks; in a line chart the
  gridlines, then the axis lines and tick marks, then the line.
- **Tall axis titles**: an axis title keeps the whole lines whose box stands within a fifth of the
  frame's side across it (its width for a title up the left, its height for one along the bottom),
  at least one, and the last line kept ends in `…`: up the left, two 32 pt lines in Malgun Gothic
  (151.5 px) and three in Calibri (160.2 px) of 172.8 px, one of each of 96 px; along the bottom,
  two 18 pt lines (62.6 px) and one 32 pt line of 76.8 px. A single line taller than that keeps its
  box, and the plot stands the fifth from the inset: along the bottom the box runs past the frame's
  inset, up the left it stands at the inset and runs into the plot (48 pt Malgun Gothic and 72 pt
  Calibri, boxes of 114.7 and 121.2 px, the plot from 110.67 px in the 480 px frame).
- **Combination charts**: the PDF draws the gridlines, the areas and the columns, the second
  pair's value axis line and tick marks, the first pair's axis lines and tick marks, then the line,
  on one pair of axes and with the line on a second; an area chart under a column chart the same,
  the axis lines last. The value axis's tick marks come with the axis lines, after the series.
- **Data labels**: in an area, a stacked area, a `midCat` area, a column and a line chart the
  labels' boxes and texts come after the axis lines and tick marks; the tick labels come last.
- **Title up the right**: the second value axis's title stands as the left one mirrored: its box
  (the title box rule) against the frame's right inset, middled on the plot, the band between it
  and the plot the left one's (27.89 px for 10 pt Calibri labels, none where the axis draws no
  labels), kept to the whole lines within a fifth of the width (three of four 32 pt lines, one in
  the 480 px frame, the last ending in `…`); a 72 pt line's box (121.2 px) stood its band at 96 px,
  the box from the band's inner edge past the frame. A title stating `rot` -5400000 or no turn
  reads bottom to top, one stating 5400000 top to bottom.
- **Labels up the right**: the second value axis's labels lay their band out as the left
  ones do at every size read (18 and 24 pt Calibri, 18 pt Arial), and the plot's top stands
  clear of the taller side's labels: 5 pt plus half their line (21.31 px for 18 pt Calibri,
  26.20 px for 24 pt, 20.07 px for 18 pt Arial, over 10 pt Calibri up the left). With no
  title the labels end 6.5 pt in from the frame's right edge, as the left ones start; with a
  title and no labels the plot ends at the title's box (10 and 32 pt), and with neither at
  the frame's inset.
- **Second category axis**: a drawn second category axis stands one label band under the
  first one's labels whatever `c:axPos` states, and its line and tick marks draw after the
  second value axis's and before the first pair's.
- **Scatter and stock axes**: a scatter or stock chart that is the first pair's only chart
  draws its axis lines and tick marks after the second pair's columns or area and the second
  value axis line, then its own series, then the labels; alone, its gridlines, its axis lines
  and tick marks, then its series. Columns with a stock chart on a second pair draw the same.
- **Several series' labels**: two and three line series, and two scatter series, draw each
  series' line and then its markers in turn, and every series' labels after the last series,
  in series order.
- **The writer chart**: its titles are 18 pt Arial, the bottom one 31.6 px high, and the plot stands
  at 46.27, 14.67, 803.07 x 323.07 px with or without its legend, as the title box rule gives.
- **Scatter styles**: PowerPoint 16.114 ignores `c:scatterStyle`. Under all five values a
  series drew its line as its `c:spPr` states it (a 1.5 pt line in the series' accent colour
  where it states none, whatever the style, `marker` included), its markers as its `c:marker`
  states them (the automatic marker, sized by the line's width, where it states none, under
  `line` and `smooth` too).
- **Scatter labels**: a series stating the marker `none` drew its data labels, at the
  positions of the same series with a marker, in all five styles and at `ctr`, `t`, `b`, `l`
  and `r`.
- **Label clearance**: a label above a point stood its marker's half width plus 3.9 px over
  it (a 9 pt square: 9.86 px; the automatic marker: 6.52, 8.52, 13.86 and 19.19 px at 0.75,
  2.25, 6 and 10 pt lines), and 7.19 px over a point whose series states the marker `none`
  at every line width, as over a 5 pt marker, in a scatter chart and in a line chart.
