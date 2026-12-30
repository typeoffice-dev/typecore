# Chart drawing probe

Settles how PowerPoint draws the kinds of charts that the plot area, axis and legend probes leave out. One
chart a slide over the masters of the builder's `testing/consistency/decks/05_charts.pptx`, its plot area
filled magenta, so that a slide reads back from the PDF. Each kind is a module of its own that holds the cases
and writes their chart parts:

| Module | Slides | Settles |
| --- | --- | --- |
| `radars` | 636 | the web of a radar chart, the names and labels round it, its scale and what stands over what |
| `layers` | 296 | what stands over what in charts of categories, alone and combined, what the plot area cuts, and where axes, labels and titles stand |
| `scatters` | 54 | the same of scatter charts |
| `errors` | 133 | how far error bars reach, and what they add to the axes |
| `ties` | 10 | where a position half way between two lines of the grid goes |
| `bubbles` | 73 | how large the bubbles of a chart are, and where their borders and labels stand |
| `scales` | 1700 | into how many intervals an axis that finds its own unit is divided, and what the axes of bubbles leave free |
| `dates` | 77 | which categories are dates, where their points stand and how dates and numbers are written |
| `forecasts` | 19 | how far trendlines and error bars reach past dates |
| `pairs` | 87 | where the axes of a second pair stand, the one across the plot too, and what room both pairs take |
| `tiers` | 67 | where the names of categories of several levels stand beside bars and along columns |

```bash
PYTHONPATH=<folder of probe_deck.py> python3 make_deck.py <work-dir> [<module>[:<first case>] ...]
python3 -I read.py <module> <module>.json (<work-dir>/chart-drawing.json <deck.pdf>)...
python3 -I ../side-legend/advances.py <module>.json... <folder of PowerPoint's own fonts> advances.json
```

`make_deck.py` writes the deck and `chart-drawing.json`, what each slide states, for all modules or for those
named, each from its first case on or from the one stated. PowerPoint exports the deck as a PDF, and `read.py`
(PyMuPDF) writes the readings of one module: per slide what it states, the plot area, every run of text with
its place and its turn, and, for a slide that is there for them, its lines and shapes in the order they were
drawn in, in pt from the chart frame's top left. `advances.py` writes how far the letters of all readings
advance in the faces they are drawn in.
`crates/typecore-render/src/chart/rig/against.rs` draws every slide again and compares it with its readings.

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6. A PDF states a filled rectangle to 0.01 pt, a
point of a line to 0.12 and the origin of a run of text on a grid of 0.24 pt. The program stands the lines of a
face a little over the middle of their room, by a share of the size in one run and by the same few hundredths of
a point at every size in another; the rules follow the first, and the comparison allows for the second. It
measures text in parts of 1/200 pt: a letter advances the nearest of them, and the ascent and the descent of a
line are the ones under them, but for a title in a bold face, which takes up to 0.016 pt more. The comparison measures
the letters so: of 3095 plot areas 2999 then stand where PowerPoint put them to the hundredth of a point that the PDF
states, 90 up to 0.017 from there, one beside two levels of names in Arial 0.04, and five webs of radar charts up to
0.12.

## Radar charts

| Slides | What varies |
| --- | --- |
| 1 to 29 | the line, the gridlines, the tick marks and the labels each axis states, together and alone, and hidden axes |
| 30 to 108 | the size of the names and of the labels (8 to 40 pt), five frames, 3 to 12 names, the face |
| 109 to 122 | the scale: least, greatest and negative values, a reversed and a logarithmic axis, formats |
| 123 to 141 | several series, filled ones, blanks, titles, legends, stated boxes, one and two names, turned names |
| 142 to 287 | how wide a line of a name is and how many it takes, words wider than a line, stated breaks |
| 288 to 338 | automatic scales by the greatest value, the size and the frame; spokes where the value axis is hidden |
| 339 to 358 | axis titles, a display unit, names under those of groups, names left out, values the scale does not reach |
| 359 to 447 | how much of the radius names take at most, frames higher than wide, stated boxes, long turned names, a unit's label, categories without names, very many names and labels |
| 448 to 502 | one category, blanks, groups' names in other sizes and faces, Korean names, data labels, scales |
| 503 to 558 | names beside plot areas stated in other places and sizes |
| 559 to 601 | turned names of thin letters by their number, the size, the frame and the turn |
| 602 to 636 | names in eight faces from 8 to 44 pt and at other offsets; typed and turned labels of a unit |

*a* is the win ascent and *h* the win ascent and descent of the axis' face at its size, *R* the radius of the
web and *k* the number of categories, one for each value of the longest series. The room is the frame less 11 pt
at every edge, what the title takes and what the legend takes; the box of the web and its names is the room and
6 pt more on each side. All lengths are in pt.

- **Rings**: a major gridline of the value axis is a closed line through the spokes at its tick, from the centre
  out, none at the centre and none where the axis states no gridlines. Minor ones are drawn under them, and at
  the major ticks too where there are no major ones.
- **Spokes**: the line of the value axis, drawn where that axis is not deleted and either states a line or the
  category axis states major gridlines. What the category axis states for its own line and its gridlines is
  drawn nowhere, nor are tick marks and axis titles, which take no room either. The first spoke runs straight
  up, the others follow clockwise, or anticlockwise under a category axis running `maxMin`; one category has a
  spoke up and one down.
- **Radius**: as large as the names and labels let it be. Over the web stay free: 6, in the box that a layout
  states for the plot with its labels nothing, and at least half a line of the value labels; and for level names
  0.75 + *a*/3, (`c:lblOffset` − 100) % of *h*/8 and their lines, at most half of what the web would reach without
  names. Those lines are the most any name breaks into between its words in 2/(*k* + 1) of the room's width; where
  a word is wider than that, or the lines are higher than that half, as many as names take over one another in
  lines five times as long. Beside the web stay free 3 + *h*/4 and the widest line drawn. Without names a third
  of *a* stays free where there are no labels either. Names under those of groups keep half of 0.75 and of 3.
  A web without any room is a dot at the end of the names on its left.
- **Lines of a name**: at most a quarter of the room wide, or of a stated box, broken between words and a longer
  word between its letters, at most 4 *R*/(*k* *h*) of them, at least one, the last cut with an ellipsis, which
  counts in the room it is cut to and in no width. Where all names are empty none takes room; categories without
  names are numbered from 1; a name stands behind those of its groups, "2024 North".
- **Turned names**: one line each, cut where it would be higher than level names may be; drawn, they are cut to
  a quarter of the room's width instead. Upright names break into lines, by the height they may have for the room
  they take and at most 4 *R*/(*k* + 1) long as they are drawn. For the room, a leaning name with East Asian words
  that does not fit takes all of it, and an East Asian letter of an upright one a whole em.
- **Places**: names stand 1.04 *R* out on their spokes, beside the web with the middle of their lines on the
  spoke, at its top and foot centred over and under it. Names with East Asian words stand on the lines of the
  faces they are drawn in, each baseline a whole number of points under their top. The chart is cut at its frame.
- **Value labels**: at every major tick from the centre to the rim, ending the width of "00" left of the first
  spoke, the middle of their line on the tick; a turned one ends at its tick.
- **Automatic scale**: at most as many intervals as lines of the value labels, each 1.11 *h* high, find room in
  half of the shorter side of the box, or of the plot area where a layout states that, and at most ten. The
  factor lies between 1.1025 and 1.1235. Labels that are not drawn count as well. The scale leaves half of
  the values' range free at its near end where that is not zero, and nothing at its far one.
- **Values the scale does not reach**: one under its least runs through the centre to the other side with its marker
  and label; one over its greatest is cut round the square of the web as every plot area cuts its series, without a
  marker, its label drawn. A series with fewer values than another ends at its last point.
- **Data labels**: their middle stands 0.2 *R* farther out on the spoke than the point, kept in the frame.
- **Display unit**: its label stands level whatever turn it states, before the value labels and 1.5 under the top
  of the web, and takes its width and 12 of the room at the left. PowerPoint names it in its own language, bold;
  a typed one whose paragraph states defaults is in the theme's minor face, bold.
- **What stands over what**: the minor and the major rings; the spokes and each series' line with its markers,
  or the areas of all series and the spokes over them; the data labels, the value labels, the names; the title;
  the legend.
- **A stated plot area** (`c:layoutTarget` `inner`): the web is the largest in it while the names stay in the
  frame, their room taken in it as in the automatic one. Past one end of the frame the box round web and names is
  moved in by as much and the web laid out anew in it.

Not measured: where a stated plot area whose names reach past both ends of the frame stands near one of them,
names in East Asian letters at other turns than 45 and 90 degrees, and a radar chart beside another in one plot
area.

## Charts of categories

| Slides | What varies |
| --- | --- |
| 1 to 48 | up and down bars, high-low lines, drop lines, markers, error bars, labels and a trendline of line and stock charts, alone and together, their looks, the gap, the frame, values on both sides of zero |
| 49 to 67 | the same parts of areas, columns and bars, stacked and combined, with the axes and gridlines drawn |
| 68 to 77 | two charts in one plot area, over one pair of axes and over two |
| 78 to 100 | axes that run `maxMin`, are deleted or have no line |
| 101 to 116 | points on the ticks, trendlines before the first category and past the last |
| 117 to 133 | values past both ends of the axis, fills with a line round them |
| 134 to 156 | categories without names, a category axis at zero inside the plot, trendlines past points on the ticks and beside an axis that crosses at a category |
| 157 to 165 | stated boxes, turned labels |
| 166 to 173, 219 to 225 | glows and shadows that end at the edges of the plot or pass them; the PDF holds them as pictures, which are looked at and not read |
| 174 to 196 | an axis or its labels along the top or on the right, by the size and the face, with titles |
| 197 to 203 | empty slots before the first category, categories without names in data labels and on an axis of days |
| 204 to 211 | marks and gridlines at every third category |
| 212 to 218, 226 to 245 | data labels at the edges of the frame, and in and on bars shorter than they are |
| 246 to 249 | an axis whose first or last label stands off its end |
| 250 to 257, 287, 288 | stated boxes that leave the labels no room in the frame, or hold a second value axis |
| 258 to 286 | labels along the low and the high side of the plot, marks and titles beside them, a value axis that runs `maxMin` |
| 289 | turned labels of an axis up the plot |
| 290 to 296 | boxes stated at an edge of the frame, under titles and beside a second value axis |

- **What stands over what**, from below: the gridlines, the value axis' before the category axis'; the bars of
  each series, all their fills before all their outlines, and its series lines, or the areas of all series; the
  drop lines of an area chart; the error bars of bars and areas; the line of the value axis with its marks, then
  the category axis'; the error bars of every series of a line or stock chart; every series that draws a line,
  its line and then its markers; the drop lines; the high-low lines; the up bars and the down bars, the fills of
  each before their outlines; the markers of every series that draws no line; the data labels of each series,
  its trendline over them; the labels of the axes. A combined chart draws areas, then columns, then lines,
  whichever pair of axes each stands on; of two charts of one kind everything of the first pair's comes before
  everything of the second's, but for the labels and the trendlines.
- **What the plot area cuts**: everything a series draws, glows and shadows with it, at the left and the top of the
  plot and 0.75 past its right and its foot, each edge moved to the last whole unit before it of what is drawn on:
  the points of a page, the pixels of a picture. The 217 plot areas of all modules, the radars' among them, were cut
  so on their pages, one whose right stood 0.2442 past a whole point at that and one 0.25 past it at the next. The
  pictures PowerPoint saved at 330 pixels to the inch of charts of these kinds, with outlines 0.75 and 6 wide and
  with frames 0, 0.15, 0.25 and 0.6 past a whole point, were cut so at their pixels, and so were those of three
  charts with glows and shadows (slides 129, 133 and 135 of the feature deck). An error bar is cut at the edge
  itself in the direction it runs along, in a scatter chart each of the two in its own. A trendline is cut at the
  edge itself on every side, on a page at 46 where the left or the top is 47.0. Markers with their glow, axis lines
  and marks are cut at the frame alone. The marker of a point outside of the plot is not drawn, one on its edge is
  whole. A bar past an end of the axis still shows the half of its line that reaches into the plot, a bar of no
  length at that end nothing.
- **Bars**: from the value at which the category axis crosses, or the end of the axis nearest to it; the first of
  a stack from the end nearest to zero, every other from where the one before it ends though that lies past the
  axis. A category axis that runs `maxMin` turns the bars of a category round with the categories.
- **Up and down bars**: as wide as their category's slot divided by 1 + `c:gapWidth` %, between the first and the
  last series. Ones that state no look are F9F9F9 and 3F3F3F in a line 0.5 wide in 000000. One at an edge of the
  plot, where the points stand on the ticks, is as wide as the others and stands inside against that edge. Their
  sides stand on the page's grid of 0.24, but for the furthest: the left of the first bar drawn, the right of the
  last one and the highest top of all, and the lowest foot of the up bars and of the down bars, which stay where the
  values put them.
- **Drop lines**: one line a category, from its highest point to the axis, or on to its lowest where that lies
  beyond the axis; in a stack from the top. One that states no look is 0.5 wide in 000000.
- **Trendlines**: of a stacked series fitted to its own values and drawn at them; of horizontal bars along the
  categories.
- **Slots of the category axis**: a trendline or an error bar that reaches past the categories adds whole slots:
  the axis begins at slot min(1, ⌈least number⌉) and ends at slot max(*n*, ⌈greatest number − 0.5⌉), the points
  between the ticks or on them, and for every chart of a combination.
- **Gridlines**: the one that would lie under the line of the other axis is left out where that line is drawn.
  Marks and gridlines at every `c:tickMarkSkip`th category count from the start of the axis, whichever way it
  runs; its end has one only where the count reaches it.
- **Two pairs of axes**: series whose value axis is deleted stand on the scale of the other pair's where that is
  drawn, else on the first pair's, the one whose axes the file states first; a scale that finds its own ends
  then holds the values of both.
- **Where an axis stands**: the category axis at zero, or where it states to cross, inside the plot, in combined
  charts and over two pairs too. A value axis crossing at category *n* stands at the start of that category's
  slot, past the empty ones before the first. Beside a value axis that runs `maxMin` the names and marks of a
  category axis inside the plot lie on the other side of its line.
- **Where labels stand**: `low` and `high` name an end of the axis that theirs crosses, whichever way that runs
  and wherever theirs stands; the title stays on the axis' own side, and the gap between them falls away where
  the labels stand on the other.
- **Room for labels**: along the top as much as along the foot, on the right as much as on the left. A side takes
  the larger of the band of the labels along it and what the end labels of the other axis reach past the plot,
  never both: 5 and half a line at the top and the foot, half a label at the sides, though it stands off the
  axis' end.
- **Stated boxes**: `outer` holds the labels and 6 beside them, and half a line over the topmost. `inner` is the
  plot; where its labels would leave the frame it is moved in and then made smaller, by the same rooms. Titles do
  not count; they stay in the frame over the labels.
- **Data labels**: a label's box is its words with 3 beside them and 1.5 over and under, and stays in the frame.
  On bars side by side it never lies across the end the bar grows from: `ctr` stands in the middle of the whole
  bar, `inBase` at its base, `inEnd` within its end and `outEnd` past it, and one that would reach over the base
  is moved to begin there. In a stack it stands between the bar's end and its base, the base cut at the plot; in
  stacked areas between the area's edge and the one under it, for the lowest the axis.
- **Words**: categories without names are 1, 2, 3 on the axis, in data labels and on an axis of days. The labels
  of an axis of shares are whole percents where its format is linked to the source or not stated.
- **Automatic colours**: dealt out to one place more than the greatest number of a series in the plot area, or to
  as many as there are series where that is more.

## Scatter charts

| Slides | What varies |
| --- | --- |
| 1 to 12 | lines, markers, error bars both ways, trendlines and labels, series without a line, the axes drawn, points past their ends |
| 13 to 27 | numbers on both sides of zero, labels low and high, axes running `maxMin` or crossing at the far end, `c:crossBetween` |
| 28 to 39 | axes along the top and on the right by the size of their text and the frame |
| 40, 41 | stated boxes that leave the labels no room in the frame |
| 42 to 50 | marks and titles beside labels low and high and axes running `maxMin` |
| 51 to 54 | boxes stated at an edge of the frame |

- **What stands over what**: the gridlines of the axis up and the axis across, all drawn; the lines of both axes;
  the error bars of every series, those up and those across in the order of the file; each series' line with its
  markers; the markers of series without a line; labels, trendlines and the labels of the axes as above.
- **Where an axis stands**: at the number it crosses at; one that states `c:crossBetween val="between"` itself
  stands half a unit of numbers before it, both kept in the plot. Its labels go with it into the plot.
- **Room for labels**: as in charts of categories. Where the axis across crosses at the far end and stands half
  a unit under it, its labels begin there too, so the plot is higher: its top is (*T* − *r E*)/(1 − *r*), *T* the
  top that leaves the whole band free, *r* half a unit as a share of the axis up, and *E* the foot of the frame
  less 5 and what the labels of the axis up reach past the plot. A title and its gap are added to that.

## Error bars

| Slides | What varies |
| --- | --- |
| 1 to 26 | each kind of amount (`c:errValType`) in line, column, bar, stacked and area charts |
| 27 to 40 | the same in charts of shares |
| 41 to 65 | one half alone, blanks, negative values |
| 66 to 98 | bars reaching past the ends of the axis, along the categories, on a logarithmic axis, in scatter charts |
| 99 to 110 | negative amounts, stated amounts by point and by reference, one amount for all, one point alone |
| 111 to 127 | scales that find their own ends round error bars |
| 128 to 133 | error bars of bubbles |

- **What is drawn**: at every point the half towards less and the half towards more, then the end of each, 4.5
  long whatever the line. A line stating nothing is 0.5 wide in 000000. `errBarType` leaves one half out, an
  amount of 0 too. A blank has no error bar; shown as zero it has one.
- **Which way**: `c:errDir` names the way on the page, so in a horizontal bar chart `x` runs along the values and
  `y` along the categories. Stating none, they run along the values.
- **Where**: at the end of the point's value, in a stack at the sum. `stdDev` stands round the mean of the series
  instead, in a stack round the mean of the sums. Along the categories, columns' bars start from the middle of
  their own column.
- **How far**: `fixedVal` its number; `percentage` (0.1 where none is stated) of the point's own value, with its
  sign, or of the category's number; `stdDev` as many times (1 where none is stated) the deviation of a sample;
  `stdErr` that deviation divided by the root of the number of points; `cust` the amount of its point, one amount
  alone for all points, with its sign, none where it states none. A series of one point has no bar of `stdDev`
  or `stdErr`. In charts of shares an amount counts in the values' own units.
- **Logarithmic axes**: a half that ends at or under zero is not drawn and does not count.
- **Scales that find their own ends** treat the ends of error bars as values, also those of shares, which then
  pass 0 and 100 %.

## Bubble charts

| Slides | What varies |
| --- | --- |
| 1 to 13 | nine frames, and four of them with the axes drawn |
| 14 to 18 | a title, a legend on the right and along the foot, stated boxes |
| 19 to 36 | `c:bubbleScale` from 0 to 300 and none, sizes that are widths |
| 37 to 45 | one bubble, equal, very different and very small sizes, 0, two series, negative sizes, none stated |
| 46 to 53 | titles of the axes, axes drawn round bubbles half and twice as large |
| 54 to 57 | labels, a trendline and error bars, the border of a negative bubble |
| 58 to 66 | labels over, under and beside bubbles by the size of their text |
| 67 to 73 | borders 0.25 to 12 wide, error bars across |

*D* is the shorter side of the frame less 5 pt at every edge, what the title takes and what the legend takes, and
*s* is `c:bubbleScale` / 100, 1 where none is stated.

- **How large**: the largest bubble is 0.3 *s D* / (1 + 0.3 *s*) across, whatever the axes with their labels and
  titles take and however large a plot is stated. The others are as much smaller as the roots of their sizes, or as
  the sizes themselves where `c:sizeRepresents` is `w`.
- **What is drawn**: nothing for a size of 0 and for a series without sizes. A negative size counts by its amount;
  its bubble is FFFFFF in the border its series states, or in one 0.75 wide in 000000. Where `c:showNegBubbles` is 0
  it is not drawn and does not count.
- **Borders** end 0.24 past the edge of the bubble, however wide they are.
- **Labels** over, under and beside a bubble begin 2.5 past its edge.
- **What stands over what**: the gridlines, the axes with their marks, the error bars of every series, the bubbles
  of each series over those of the one before it, the data labels and the trendlines, the labels of the axes.

## Scales that find their own unit

| Slides | What varies |
| --- | --- |
| 1 to 325 | scatter charts, columns and bars at 10, 18 and 28 pt, their frames growing about the length that takes each count |
| 326 to 377 | a title, a legend on the right and along the foot, titles of the axes |
| 378 to 455 | an axis without labels, labels in Arial and Malgun Gothic, axes in two sizes |
| 456 to 481 | names in two lines and turned ones |
| 482 to 507 | a title beside a legend at 10 pt, display units |
| 508 to 586 | a data table, a second value axis |
| 587 to 950 | stated boxes |
| 951 to 1376 | labels turned by 15 to 90 degrees either way |
| 1377 to 1535 | 3D columns and bars, under right-angle axes and in perspective |
| 1536 to 1700 | bubbles, over axes that find their own ends |

Every chart but those of bubbles asks one count: its greatest number is such that the unit 1 divides the axis into
just so many intervals, 2 into half and 0.5 into twice as many. All lengths are in pt.

- **Unit**: the least of 1, 2 and 5 times a power of ten that goes at most ⌊*L* / *p*⌋ − *f* times into what the axis
  covers before its ends are moved to whole units, that count at least 1 and at most 10. *L* is the length of the
  axis, *p* what one label takes of it and *f* how many of them are left free. A label is *w* wide, 7.5 digits of its
  face whatever it says, and *h* high, the line of the face with the gap it states under a line. Of labels turned by *t*:

| *t* | up the plot | across it |
| --- | --- | --- |
| under 45° | *p* = *w* sin *t* + *h* cos *t*, *f* = 2 | *p* = *w* cos *t* + *h* sin *t*, *f* = 0 |
| 45° | *p* = *w* cos *t* + *h* sin *t*, *f* = 0 | *p* = *w* cos *t* + *h* sin *t*, *f* = 0 |
| 45° to 90° | *p* = *w* cos *t* + *h* sin *t*, *f* = 0 | not measured |
| 90° | *p* = *w*, *f* = 0 | *p* = *h*, *f* = 2 |

- **Length**: the frame less 11 at every edge, what the title and the legend take, and the boxes of the titles of the
  axes and of the labels of display units along that side, without the gaps beside them. The labels of the axes take
  nothing of it, however many lines they have and however they are turned, nor does a data table or a second pair of
  axes. An axis without labels is divided as one with them, and each of two value axes by the size of its own.
- **Stated boxes**: `outer` gives both of its sides, `inner` its width alone, and the length up stays that of the
  automatic layout. Where the labels beside an `inner` box leave the frame it gives the width it has with them once
  it is moved in.
- **3D charts**: the edge of the box along the values as the box would stand in the frame less 11 at every edge, in
  perspective as it is drawn. Under right-angle axes it is the box fitted as below into the frame less 5.5 at every
  edge, with 16 in place of 4; all 128 charts take their unit so with every number from 15.25 to 16.25.
- **Labels across** are left out where the widest of them, lying level, would reach the next: every second, third or
  further one is drawn from the first on, turned labels too.
- **Axes of bubbles**: at both ends they cover *s* / 6 more of what they cover without it, from zero on where the least
  number is under 5/6 of the greatest; there they begin under zero only where the least number is less than that much
  over it.
- **The box of a 3D chart** under right-angle axes: with *W* and *H* the sides of the plot inside its labels and *D* the
  depth of a box of that front, the front is drawn as large as *W* × *H* times the lesser of
  *W* / (*W* + 4 + *d* sin `rotY`) and *H* / (*H* + 4 + *d* sin `rotX`), *d* = *D* + 0.00265 *W* + 4. The plot area is
  filled as large as the room of the plot with its labels, in perspective too.
- **Labels of display units**: the box is that of a title, its words with 3 beside them and 1.5 over and under, up the
  plot on end. It stands 11 from the edge of the frame, at the plot's top or at its right end, and leaves 6 more
  between it and the room of the labels.
- **Titles up the plot** stand in its middle, one longer than the plot from its top on.
- **Turned labels across** keep as much free at the ends of the plot as the first and the last reach past their ticks:
  on the side they run to their length times cos *t*, on the other their line times cos *t*. Read at 30 and 45 degrees
  either way on the right, at 45 on the left (`layers`).

## Dates and numbers along an axis

| Slides | What varies |
| --- | --- |
| 1 to 18 | days in order, out of it, twice, a year apart, months out of order and numbers from 1 in a code of dates; columns, lines and areas |
| 19 to 25 | a point without a date, two series |
| 26 to 32 | the code of the cells and the one of the axis, linked to them or not; numbers |
| 33 to 36 | a data table under dates and under numbers |
| 37 to 45 | data labels that name categories of two levels, dates and numbers, a point with a code of its own; pies |
| 46 to 48 | the code of the values |
| 49 to 54 | `c:auto` 0, an axis that runs `maxMin`, points on the ticks, a unit of three days, numbers held as words |
| 55 to 70 | thirteen codes of dates, times and numbers, days with hours |
| 71 to 77 | bars, solid columns and lines, a stock chart, columns with a line over one pair of axes and over two |

- **Which categories are dates**: numbers, where the axis finds its own kind (`c:auto` on or left out, whether it is
  written `c:catAx` or `c:dateAx`) and the code of their cells writes a date, or where it is a `c:dateAx` with
  `c:auto` 0. A code writes a date that holds `y`, `d`, `aaa` or `aaaa`, or `m` as a month, in any of its sections,
  outside of quotes, escapes and brackets: `[$-409]d\-mmm;@` and `General;d`, but not `h:mm`, `mm:ss` or `0 "d"`. The
  code the axis states does not count. Numbers held as words are no dates, whatever the axis is, and a radar chart
  has none (`side-legend` slide 599).
- **Where points stand**: at their days, hours dropped, drawn and joined in the order of the days, those of one day in
  the order of the file. A point without a date is left out, and a line runs on over it. Colours that vary go by the
  place among the points that stay. With `c:auto` 0 on a `c:catAx` each point has a slot, in the order of the file.
- **How the axis writes them**: in the code of the cells where it is linked to them or states none, else in its own.
  A slot is named by its first day at midnight. A category axis writes numbers by the same codes.
- **How points are named**, in data labels and legends: on an axis of dates by the first day of their slot, else by
  their own number, in the code of the point or else of the cells. Under groups: "2024 Q1", the outermost first.
- **Values**: an axis linked to the cells, or stating no code, writes the code of the values.
- **Labels every so many slots**: the step is the least whose upright labels stand 1.21 lines apart. They stand level,
  broken into lines as wide as the step, where the widest word is at most the step / 1.21 wide; else they lean, else
  they stand upright. Between the ticks the first and the last level one may reach half of a step past the middle of
  its slot before the plot makes room for it (`side-legend` slide 583); on the ticks the plot keeps half of each
  free. In a bar chart every label is one line, and the step the least that holds as many lines, 1.21 apart, as the
  label would break into along a foot of such slots.
- **Words of an East Asian face** under an axis stand on the lines of the faces they are drawn in, as in a legend: 2/3 of
  the ascent of the axis' face under the axis, then 1.3 lines of the East Asian face, the baseline a whole number of
  points under that line's top (slide 65).
- **Rows of groups**: each 0.75 pt, 2/3 of the ascent and a line high. Their dividers are drawn with the axis, before
  the series of a line chart, a line of its own for every row, that of the innermost row first.
- **A data table** under an axis of dates holds the points in equal columns, named in the code of the cells whatever
  the axis states; the labels of the axis stay over it, and it begins 12 under their band. Under a category axis its
  names are in the code of the axis.
- **Solid charts**: the front is as wide as the slots, the box as deep as that of as many categories side by side as
  there are points. Every day is labelled where the names lie along a front that faces the page.

| Slides of `forecasts` | What varies |
| --- | --- |
| 1 to 10 | a trendline forward 0.4, 0.6 and 2 and backward 1 and 0.6, over days and over months |
| 11 to 16 | error bars along the axis by a number, by shares and by deviations, over days and over months |
| 17 to 19 | points on the ticks, columns, forward 40 over months the axis finds itself |

- **What counts**: on an axis of dates the periods of a trendline and the amounts of error bars along it are its base
  units, the first date being 1; the slots they add are those of the law above and are labelled with their dates.
- **What a trendline is fitted to**: the days, over months too: forward and backward run by the calendar, a part of a
  month being as much of that month's days. The line itself is straight between its two ends.

## A second pair of axes across the plot

| Slides | What varies |
| --- | --- |
| 1 to 40 | a scatter chart over columns: where its axis across crosses, runs, is labelled, titled and marked, an axis of either pair hidden, 10 pt, a small frame |
| 41 to 44 | the scatter chart over lines, areas and another scatter chart |
| 45 to 73 | a line over columns, each with categories of its own |
| 74 to 79 | a line over dates, columns and areas on the second pair |
| 80 to 87 | horizontal bars on both pairs |

- **Which side**: the one the axis would stand on in a chart of its own: at the top where it crosses the second values at
  `max`, at the foot for `autoZero` and `min`, the other way round where those run `maxMin`. Crossing at a value it
  stands there in the plot, its labels under it, and takes no room. `low` and `high` move the labels and their room,
  not the line, and the title stays with the line.
- **Beside the first pair's axis** it stands outside: its line where that one's labels end, 34.89 pt out of the plot
  under names of 18 pt and 20.05 under those of 10, with no gap more. A first axis that is hidden leaves no step, one
  without labels the length of a tick mark, 5.71. Without labels of its own an axis of names keeps 5.71 beyond its
  line, one of numbers nothing.
- **What it writes**: under a scatter chart numbers by a scale of its own, else the categories of its own series, on
  slots of its own `c:crossBetween`: areas of the second pair run from edge to edge over columns that stand between
  their ticks. Areas of the second pair are drawn first, and their axis stands nearer the plot.
- **Titles** stand outside every row of labels, 26.09 pt for one of 14 pt.
- **What is drawn when**: the axes in the reverse of the order the file states them, each with its marks, then their
  labels in the same order. A gridline of the second pair is left out where that pair's value axis stands.
- **Horizontal bars** of a second pair have their values at the top and their names up the right, or outside the first
  pair's where they cross at `autoZero`.
- **A value under the crossing** takes the inverted fill (`c:invertIfNegative`) where the series does not say whether it
  does, and such a bar stands off the grid: 64.99 to 159.18 pt where others stand at 65.04 to 159.12.

## Categories of several levels

| Slides | What varies |
| --- | --- |
| 1 to 12 | the size of the names (8 to 32 pt) and their face, beside horizontal bars |
| 13 to 24 | three levels, long names and long words of either level, groups of one to three categories |
| 25 to 35 | the side the names stand on, both orientations, a title, `c:lblOffset` |
| 36 to 44 | stated turns, tick marks and `c:tickMarkSkip` |
| 45 to 51 | Korean names, `c:noMultiLvlLbl`, a small frame, a legend beside them |
| 52 to 67 | the same over and under columns |

- **The room of a level**, the innermost or an outer one, on either side of the plot: 0.75 pt, the names and their
  offset, `c:lblOffset` for every level. An outer level's names take their most lines, 21.965 pt each at 18 pt.
- **Beside bars** the outer names stand upright whatever turn the axis states, each line in the middle of its group, the
  first a whole ascent and 0.75 pt from the outer edge of its column; under and over columns they stay level.
- **They break** in the whole length of their group, inside a word that is longer, and beside bars into as many lines
  as half the width of the chart holds, the last of them ending in an ellipsis.
- **Upright names of the innermost level** are written every so many that every word stands in its slots.
- **Lines between the groups**: every column or row draws those of its own groups, the innermost those of the next
  level, or one at every slot where the axis has tick marks; with a `c:tickMarkSkip` of 2 the outer ones stand at the
  slots 0, 3 and 5.
- **One line for all levels** (`c:noMultiLvlLbl`): a category's name on the first line and that of a group which starts
  at it on the next, both in the middle. A name no group starts at ends in a space, which keeps it 4.1 pt further from
  the axis at 18 pt.

## Positions half way between two lines of the grid

A position goes to the nearest of the lines 0.24 pt apart that the page holds, one half way between two to the
greater across and down; only the end of a horizontal bar goes to the lesser. The first and the last point of a line
and of an area stay where they are, beside empty slots too, and so does a bar's base on an edge of the plot area. A
bar whose value is the greatest of its axis ends on the line beside that edge, 0.04 from it on these pages, one past
it at the edge.

Not measured: a value axis crossing at a category in a combined chart whose labels stand high, labels low and high
beside those of groups, stated boxes beside a legend, minor marks and gridlines under a `c:tickMarkSkip`, an axis
of shares with a linked format of its own, a bar of no length inside the plot with a line round it, stacks over a
category axis that states where it crosses, picture fills with a line round them, the unit of an axis across whose
labels are turned by more than 45 and less than 90 degrees, 3D charts with a title, a legend or titles of their axes,
the plot area of 3D lines, areas and surfaces and of a 3D chart whose layout is stated, labels of display units beside
turned labels, and titles longer than their plot along its foot and beside a second axis. Of dates: a look or a label
of one point among days out of order, two points of one day in a stack, the second category axis over dates, a data
table at other sizes than 18 pt or for days out of order, solid charts whose points share a day, leaning labels every
second slot or more at the ends of the plot, trendlines that are not straight and the equations they show, and Korean
names elsewhere than level under an axis. Of a second pair: more than one point fewer or more than the first pair's,
its categories in data labels, categories of several levels, a data table over its names, a stacked pair that hangs
from the greatest value, and which of two pairs' gridlines across is drawn first. Of levels: names of several lines
at the right of the plot, Korean names over it, minor marks, and how far out a name stands on one line for three
levels when a group of the middle level starts at it (`tiers` slide 48 is compared by its numbers).
