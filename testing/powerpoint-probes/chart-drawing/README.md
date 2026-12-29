# Chart drawing probe

Settles how PowerPoint draws the kinds of charts that the plot area, axis and legend probes leave out. One
chart a slide over the masters of the builder's `testing/consistency/decks/05_charts.pptx`, its plot area
filled magenta, so that a slide reads back from the PDF. Each kind is a module of its own that holds the cases
and writes their chart parts:

| Module | Slides | Settles |
| --- | --- | --- |
| `radars` | 636 | the web of a radar chart, the names and labels round it, its scale and what stands over what |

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
a point at every size in another; the rules follow the first, and the comparison allows for the second.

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
- **Values the scale does not reach**: one under its least runs through the centre to the other side with its
  marker and label; one over its greatest is cut at the square round the web, without a marker, its label
  drawn. A series with fewer values than another ends at its last point.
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
