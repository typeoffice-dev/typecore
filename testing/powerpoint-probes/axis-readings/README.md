# Axis readings probe

Settles where PowerPoint draws a combination chart's second value axis and the room it takes
beside the first one, and which dividers a multi-level category axis draws with each major tick
mark setting. Every deck is written over the masters of `writer/05_charts.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`FIXTURES_COMMIT`), one chart a slide in a
648 x 333 pt frame at 36, 36 pt, with the plot area filled magenta, the first value axis grey
with dark labels and the second green with green labels, so a slide reads back from the PDF.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> [<deck>...]
```

`make_decks.py` writes the decks and `cases.json` (what each slide states); `run.sh` has
PowerPoint draw them through `testing/reference render`, which takes the PowerPoint lock itself
(do not wrap it in `lockf`), and `read.py` (PyMuPDF) writes `readings.json`: per slide the plot
area, every straight stroke as `[colour, orientation, position, from, to, width]` and every text
span with its colour, all in pt from the frame's top-left.
`crates/typeslides-render/src/chart/layout/tests/second.rs` lays the `side`, `side-room` and
`side-step` slides out again and compares them with these readings.

| Deck | What varies |
| --- | --- |
| `side` | the second category axis `minMax` or `maxMin` against the second value axis crossing `max`, `autoZero`, `min`, `crossesAt` 1 and 5, or stating nothing, and `c:axPos` `l` and `r`; the second category axis deleted and drawn |
| `side-room` | the second value axis on the left with its labels left out, at 18 pt, over a first axis with no labels, with a title, both titled; on the right with a title; both pairs on the right; the first on the right and the second on the left; `tickLblPos` `high` and `low`; crossing tick marks |
| `side-step` | the first axis's labels at 18 pt and at four digits, the second's at four digits; tick marks none and crossing; a title on the first axis alone, with and without its labels; a title on the second axis without labels; both pairs on the right with titles and 18 pt labels on the second; gridlines on both |
| `side-more` | `crossesAt` 6, 3.5 and 0 on a `minMax` category axis, 6 and 3 on a `maxMin` one, with 18 pt labels and a title, with no first labels; `tickLblPos` `low` on each crossing and orientation, with a title, with 18 pt labels |
| `side-at` | `crossesAt` 1, 1.01, 1.5, 2, 5.5, 6, 7 and 100 on a `minMax` category axis, 1, 2, 6 and 7 on a `maxMin` one, with `c:axPos` `l`, with 18 pt labels, a title, no first labels |
| `side-at2` | `crossesAt` 1 with the labels of the two axes at 8 to 18 pt, titled, with four-digit labels |
| `side-high` | `tickLblPos` `high` on `autoZero` crossings, `low` on `max` with a title and 18 pt labels |
| `side-width` | line widths of 0.75 and 6 pt on either value axis |
| `seats` | one series of columns whose axes state one text: Calibri at 8 to 32 pt, Arial at 10 to 24, Verdana, Times New Roman, Malgun Gothic and Consolas at 18; `majorTickMark` `cross`, `in` and `none`, `minorTickMark` `out` and `cross`, `lblOffset` 0 and 1000, no labels, the category axis along the top, bars |
| `names` | category names too wide for their slots: three and seven words, one long word, Korean and hyphened names over 4 to 30 categories, at 10 and 18 pt, level, at -45 and at -90 degrees; months and numbers of 12 to 200 categories; the names of bars |
| `turns` | how far names turn and which are left out: 17 to 60 names of one long word at 10 to 20 pt, with `c:tickLblSkip` 1 to 4; the lines of the names up a side |
| `low` | names of one to eighty words in charts 80 to 400 pt high and 130 to 720 wide: broken within a word, ended by an ellipsis or level over one another; names on the tick marks |
| `region` | names beside a legend, a chart title, axis titles and a second value axis, and in manual layouts of the plot with and without its labels |
| `cut`, `kept` | names of two to seven words with one long word at each place: where a cut name leans and where it lies level |
| `grouped` | wide names under a level of two groups, in rows of its own and flattened |
| `han` | names of ideographs and kana |
| `stated-turns` | `a:bodyPr @rot` of each axis, of titles, data labels and display-unit labels, and the automatic -60000000 |
| `date-names`, `date-steps` | date axes stating no major unit, 13 to 3000 days or months long, in four formats and at three sizes, and a day or a month more a slide where the step or the turn changes |
| `levels-skip` | `tickMarkSkip` 1, 2, 3 and 5 over 5 and 6 points with two and three levels, tick marks none, out and cross, minor tick marks, one level, a horizontal bar chart |
| `levels` | a two-level category axis with `majorTickMark` `none`, `out`, `in` and `cross`, with `minorTickMark` `out`, without an axis line, with `tickMarkSkip` 2; a three-level axis with `none` and `out`; a horizontal bar chart's two-level axis with each mark |

## Results

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6, PDFs read at 0.01 pt.

- **Side**: the second value axis stands where it crosses its category axis. `max` on a `minMax`
  category axis: right; on a `maxMin` one: left; `autoZero`, `min` and no `c:crosses` the other
  way round. `c:axPos` changes nothing. `crossesAt` k puts the line at the start of category k
  along the axis (the plot's low edge for 1, one category in from the high edge for 5 of 5), the labels on
  the low side of the line away from the edge, and for `crossesAt` 1 the room of an axis at the
  edge with its line on the plot's edge. `tickLblPos` `high` is `nextTo`; `low` puts the line on
  the plot's edge and the labels across the plot, with the room there.
- **Beside the first axis**: from the plot out, the first axis's labels, the second axis's line,
  its labels, the first title, the second title. The line stands one first-labels band from the
  plot: the widest label, its offset and 1.5 pt (20.92 pt for 10 pt two-digit labels, 36.44 pt
  for 18 pt, 31.05 pt for four digits); with no first labels, none. Tick marks and line widths
  change nothing. The plot gives up the first labels' band, the second's and 6 pt, and for each
  title its box and 6 pt where a labels band lies inside it. A second axis with no labels adds no
  room (its line still stands at the step); a title on it adds its box and the gap.
- **Both pairs on the right** (first category axis `maxMin`): the plot ends 46.83 pt from the
  frame's edge, the first line 20.91 pt before the second's, the titles outside the labels, the
  first title nearer. The first pair on the right and the second on the left stand each in a band
  of its own.
- **Dividers**: with `majorTickMark` `none` a two-level axis draws dividers only at the two ends
  and where an outer level starts a group, through every row; with `out`, `in` or `cross` also
  one through the leaf row at every boundary, beside the tick mark (3.16 pt long). Minor tick
  marks alone bring none. No axis line, no dividers. A three-level axis (`none`) runs a divider
  through the rows of each level that starts a group there. The bar chart's left axis is the
  same turned.
- **Tick label position**: `low` and `high` put the labels at the category axis's low or high
  end and leave the line on the edge it crosses: `max` on a `minMax` category axis with `low`
  has the line on the right edge and the labels left, in the band beside (outside) the first
  axis's, without the step; `autoZero` with `high` the mirror. A title stays on the line's side.
  The side the labels stand on gives the room, and the line takes none.
- **`crossesAt`**: the line stands at the start of category k along the axis (k - 1 slots of the
  plot, 0 for k of 1 or less, all of it past the last), the labels beside it toward the axis's
  low end, with no room in the frame; a title takes its box and 6 pt on that side. A crossing
  at 1 or less is the `autoZero` layout. A line within a label band of the low edge (1.01 of
  five categories) pushes the plot in by what the labels overhang, a band and 1.5 pt less the
  distance. Past the last category the line stands on the far edge with the labels inside the
  plot beside it. That is for an axis written for the category axis's low side (`c:axPos` `l`
  on a `minMax` axis, `r` on a `maxMin` one). Written for the other side, a crossing after the
  last category drew the line on the far edge and the labels in the low side's band as `low`
  does, and a crossing at 1 or less on a `minMax` axis (`r`) drew the line on the plot's edge
  with the labels beside it over the first axis's, the room of a stacked axis; a `maxMin` axis
  written for `l` at 1 or less is the `autoZero` layout.
- **`tickMarkSkip` n over a multi-level axis**: the tick marks and the leaf-row dividers stand
  at every nth boundary from the start (with tick marks none only the groups' dividers); an
  outer group's divider stands n - 1 boundaries after the group's first point (the first group's
  at the start), through the outer rows only, and none past the last boundary: 5 points, n of 2:
  at 0 and 4; n of 3: at 0 and 5; n of 5: at 0 only; 6 points, n of 2: at 0 and 4, n of 3: at
  0 and 5; three levels, n of 2: the second level's at 0 and 3, the third's at 0 and 5.
- **Names wider than their slots** (`names`, `turns`, `low`, `region`, `cut`, `kept`): a name whose
  words all fit its slot stays level and breaks between them. With a word wider than the slot, every
  k-th name is drawn, k the least that leaves a line's height between two of them; they lean 45 degrees
  where they stand 1.414 lines apart and stand upright where they stand closer. A turned name longer
  than half of the chart's height, less its title and legend and the gap to the axis, ends in an
  ellipsis. A name cut below 0.655 of its length, at least half of it before the first wide word, is
  drawn level in lines five slots wide, over its neighbours. `c:tickLblSkip` states k, and a stated
  turn of 0 or -90 degrees is kept. Names of bars break in the height of their slots, at most half of the
  chart's width long.
- **The plot beside its names**: the first and the last name keep 6 pt from the ends of the room the legend
  and the titles leave. Where the axes take less there, the plot gives up the rest.
- **Marks and gaps** (`seats`): a major mark is a third of the names' ascent long and a minor one a
  quarter, and the names stand a mark and a quarter of a line for each 100 of `c:lblOffset` from the axis.
- **Date axes** (`date-names`, `date-steps`): the major step is the least of 1, 2, 7 and 14 days, 1, 2, 3
  and 4 months and a year whose upright labels stand 1.21 lines apart. The labels are level where they
  stand 1.21 of the first one's width apart, lean where they stand 1.21 of a leaning one's width apart
  (1.42 for 7 and 14 days), and stand upright otherwise.
- **A turn of -60000000** leaves the turn of tick labels to the chart; in any other text it is -1000 degrees.
