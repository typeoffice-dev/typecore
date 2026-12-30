# Legend probe

Settles how a chart's legend lays its entries out, how large its box is, what the plot area gives up
for it, how its keys draw the series, and what the lines of a chart take where they state only a part
of their look. One chart a slide over the masters of the builder's
`testing/consistency/decks/05_charts.pptx`, 604 slides: the plot area is filled magenta and the legend's
box violet, the axes are deleted, so a slide reads back from the PDF.

```bash
PYTHONPATH=<folder of probe_deck.py> python3 make_deck.py <work-dir>
python3 -I read.py <work-dir>/side-legend.json readings.json <deck.pdf>...
python3 -I advances.py readings.json <folder of PowerPoint's own fonts> advances.json
```

`make_deck.py` writes the deck and `side-legend.json`, what each slide states. PowerPoint exports it as
a PDF, whole or in parts (`make_deck.py <work-dir> <first case>` writes the cases from one on), and
`read.py` (PyMuPDF) writes `readings.json`: per slide what it states, the plot area, the legend's box,
its keys, the lines of its names and, where the slide draws any, the labels of the axes and of the points,
in pt from the chart frame's top left. `advances.py` writes how far the letters of the names advance in the
faces they are drawn in.
`crates/typecore-render/src/chart/common/legend/tests.rs` lays every slide out again and compares it
with these readings.

| Slides | What varies |
| --- | --- |
| 1 to 45 | the size (8 to 44 pt), the face (Calibri, Arial, Malgun Gothic), the side, the kind of the chart, short and long names, boxes a layout states |
| 46 to 95 | names of several lines and 4 to 20 entries at each side, in frames of several heights and widths |
| 96 to 158 | many entries in stated boxes, more rows along the foot than it holds, how high a legend at the corner may be, how wide a line, a row and a column may be, titles |
| 159 to 241 | how many rows frames 100 to 436 pt high hold, the corner and the columns of a stated box at other sizes, a place without a size, Korean names, a trendline's entry |
| 242 to 280 | keys of lines 0.75 to 10 pt wide in every preset dash, a hidden line with a marker, cut names and Korean names of several lines |
| 281 to 327 | the widest line and the largest marker of a key by the size of the names; hidden and dashed lines among others; radar, scatter and bubble charts; frames hardly as high as a row |
| 328 to 360 | sizes between whole points, lines and trendlines that state a part of their look, names in Malgun Gothic, Yu Gothic and SimSun, radar, stock, area and 3D charts |
| 361 to 376 | keys of shapes with a border; axis, high-low, marker and error-bar lines that state only a width, a colour or a dash |
| 377 to 392 | the names of trendlines of every other kind and of series that state none; names with lines of Korean and of Latin words |
| 393 to 446 | charts of one series whose points vary, by what the series and one of its points state; twelve points, points without names, a column and a line of one series each |
| 447 to 489 | the same where the points do not vary, with a trendline, an entry left out, a blank, more and fewer names than values, along the foot; charts of slices, solid charts and doughnuts of two rings |
| 490 to 521 | points that state a fill, a line, a marker or nothing of their own, error bars, a dash alone, two series |
| 522 to 533 | names of numbers in a format, of words and with a gap; a point's line where the series' is hidden; a point of an empty look, past the last value or pulled out |
| 534 to 565 | names under groups of one and two levels, in a format of the axis, of dates counted from either year and more of them than values; points whose shape or marker states a part of what their series does, nothing or no fill, in every kind of chart |
| 566 to 604 | names that are dates or numbers, days beside one another, days apart and days in the middle of months, counted from either year, on axes that find their own kind or are stated, with the labels of the axis or data labels that name the points; lines, bars, radar, pie and scatter charts |

Slides 1 to 533 were drawn in one run of the program and the later ones in another, which stood the
Latin words of every chart, tick labels among them, lower in their rows: in Calibri 0.62 pt at 18 pt, 2.7
at 44 and nothing at 10. Words in Malgun Gothic and everything else stood in the same places in both. The
rules follow the first run, as the tick labels of `axis-readings` and the frames of the shows recorded for
the builder's `testing/vrt` do.

## Results

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6, PDFs read at 0.01 pt: boxes stand within
0.05 pt of these rules and words, whose places a PDF states on a grid of 0.24 pt, within 0.33. *h* is the
single line of the legend's Latin face at its size (its win ascent and descent), a line in a row 0.9898
*h*, a row its lines and 6 pt. The frame is *W* by *H* and *R* is the height under the title.

- **Keys**: they stand in the middle of a column, the names 0.387 pt before its end. The column is 24 pt
  wide at every size where an entry draws a line (line, scatter, radar and stock charts, a trendline) and
  31.5 where one of them has a preset dash; a line runs over four fifths of it. Where none draws a line it
  is 0.9 *h* and a key a square of 0.45 *h*, in the shapes' own fill and border. Columns and areas beside
  a line take bars as long as the lines, 0.45 *h* high. A key draws its line at most half of the size's
  whole points less one wide (4 pt at 10 pt, 8 at 18) and its marker at most 0.6 of the size, in whole
  points. A line in a dash of its own (`a:custDash`) takes the narrower column and its key that dash, and
  a hidden line leaves its marker.
- **Rows**: the key and the middle of the first line stand 3 pt and half a line under the row's top.
  Names in a Latin face stand their further lines *h* apart. A name with East Asian words stands on the
  lines of the faces it is drawn in, each baseline a whole number of points under its top, and the middle
  of its first line is taken as if every line were as high as they are on average.
- **Lines of a name**: broken between words, a word wider than the line between its letters. A name has as
  many lines as *V* less 3 pt holds, *V* 0.9 *R* at a side, half of *R* along the top and the foot and the
  height of a stated box; the last ends in an ellipsis.
- **At a side**: key and line take at most *W*/3 less 1.5 pt. The box is 6 pt wider than the widest entry,
  at most *W*/3 + 3, and 6 pt from the frame's edge, the plot 11 pt from it. Every row is as high as the
  highest while they fit 0.9 *R* + 3, then as high as its own lines; the rest are left out.
- **At the corner** (`tr`): as at the right side, from 6 pt under the title, with the plot under it, where
  it takes at most a third of *R* less 6 pt; else from 12 pt under the title with the plot beside it.
- **Along the top and the foot**: in one row where the entries fit 0.9 *W* side by side, in a box 1.2
  times as wide as they are with equal gaps; else in columns as wide as the widest entry, as few as need no
  more rows than the most columns would, in rows as high as the highest.
- **In a stated box**: 0.75 pt right of its place; in one row where the entries fit, else in equal columns
  with 3.75 pt to spare that share its height, the widest entry of all, drawn or not, in the middle of
  its column and the others from where it starts. A place without a size moves the automatic box. The
  plot leaves the automatic box's room either way, and none for an overlaid legend.
- **Lines that state a part of their look**: axis lines, gridlines, high-low lines, up-down bars, error
  bars and trendlines take what they leave out as a line that states nothing: black (`tx1`), solid, as
  wide as the theme's first line style. The outline of a marker takes the series' automatic colour, also
  round a marker that states its fill.
- **Series or points**: a pie, also one of a pie or in depth, lists its points, an area and a filled radar
  their series, whatever they state. A doughnut of several rings lists its points where `c:varyColors` is
  on, any other chart of several series and a combined one its series. A chart of one series lists its
  points where one of its `c:dPt` has a `c:spPr` or a `c:marker`, whatever they state and whichever point
  it names, else where `c:varyColors` is on or left out and the series has no trendline. The fill, the
  line and the marker the series states, its error bars and an explosion change nothing in this.
- **Entries of points**: one for each value, blanks among them, in the order of the values, also in charts
  of bars and of stacked columns; `c:legendEntry` counts them. They are named by the categories, by the x
  values in a scatter or a bubble chart: numbers in the format of their cells, not in that of the axis, a
  name of several levels after the names of the groups it stands in, the outermost first ("2024 Q1"), with
  nothing where the cells are fewer or hold nothing, and 1, 2, 3 where there are none. Names past the values
  of the longest series are used neither here nor in the plot. A key is drawn as the plot draws the point.
- **Entries of dates**: on an axis of dates a point is named by the first day of its slot, so days in the
  middle of months by the first of each where the axis runs by months, and the points are listed in the order of
  their days. A point without a date is left out, yet there are as many entries as values: those left over
  repeat the last name beside keys in the colours that follow. In a pie, a radar and a scatter chart and on a
  category axis every point has its own day. Where the chart does not state `c:date1904`, serial 0 is the
  first of January 1904.
- **Lines and markers of points**, in line, scatter and radar charts: a fill the series or a point states
  colours neither. Where the points vary, the marker of the *n*th is the one of the *n*th of as many series,
  and every segment is a line of its own, its dashes begun anew, in the colour of the point it ends at or
  in the one the series' `a:ln` states. The outline of a radar begins at its last spoke. A filled radar that
  states no fill is filled in its automatic colour, and outlined only by a stated line. In a 3D line chart a
  strip takes the colour of the point it ends at.
- **Points with a `c:spPr` of their own**: it takes the place of the series' whole, and what it leaves out
  is automatic. A column, a slice or a bubble that states no fill is in the automatic colour of its place
  where the points vary, of its series where they do not, has a border only where its `a:ln` states a fill,
  and with `a:noFill` is not filled, nor is its key. The segment into the point takes the point's `a:ln`:
  the point's automatic colour, 1.5 pt under this theme and solid where that states nothing else, drawn
  also where the series' line is hidden, and not drawn with `a:noFill`. The segments between run on in one
  line, that of a radar through the point its outline begins at. A point's marker takes the symbol and the
  size it leaves out from the series' marker, and its look where it has no `c:spPr`.
- **Names it gives itself**: a series that states none is 「계열1」 by its number, a trendline its kind and
  its series: 「선형 (North)」, 「지수」, 「로그」, 「다항식」, 「거듭제곱」, 「2 구간의 이동 평균」. They are in the
  language of the interface, Korean here.
