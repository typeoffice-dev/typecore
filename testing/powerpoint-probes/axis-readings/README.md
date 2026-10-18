# Axis readings probe

Settles where PowerPoint draws a combination chart's second value axis and the room it takes
beside the first one, and which dividers a multi-level category axis draws with each major tick
mark setting. Every deck is written over the masters of `writer/05_charts.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`FIXTURES_COMMIT`), one chart a slide in a
648 x 333 pt frame at 36, 36 pt, with the plot area filled magenta, the first value axis grey
with dark labels and the second green with green labels, so a slide reads back from the PDF.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/sg-powerpoint/<work-dir> [<deck>...]
```

`make_decks.py` writes the decks and `cases.json` (what each slide states); `run.sh` has
PowerPoint draw them through `testing/reference render`, which takes the PowerPoint lock itself
(do not wrap it in `lockf`), and `read.py` (PyMuPDF) writes `readings.json`: per slide the plot
area, every straight stroke as `[colour, orientation, position, from, to, width]` and every text
span with its colour, all in pt from the frame's top-left.
`crates/slideglance-render/src/chart/layout/tests/second.rs` lays the `side`, `side-room` and
`side-step` slides out again and compares them with these readings.

| Deck | What varies |
| --- | --- |
| `side` | the second category axis `minMax` or `maxMin` against the second value axis crossing `max`, `autoZero`, `min`, `crossesAt` 1 and 5, or stating nothing, and `c:axPos` `l` and `r`; the second category axis deleted and drawn |
| `side-room` | the second value axis on the left with its labels left out, at 18 pt, over a first axis with no labels, with a title, both titled; on the right with a title; both pairs on the right; the first on the right and the second on the left; `tickLblPos` `high` and `low`; crossing tick marks |
| `side-step` | the first axis's labels at 18 pt and at four digits, the second's at four digits; tick marks none and crossing; a title on the first axis alone, with and without its labels; a title on the second axis without labels; both pairs on the right with titles and 18 pt labels on the second; gridlines on both |
| `side-width` | line widths of 0.75 and 6 pt on either value axis |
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
- **Not drawn**: `tickMarkSkip` 2 over five categories put the tick marks and the leaf dividers
  at boundaries 0, 2 and 4, and the outer-row dividers at 0 and 4 only (not at the second
  group's start, not at the end).
