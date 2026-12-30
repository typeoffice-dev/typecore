# Chart styles probe

Settles what PowerPoint fills, outlines and shades the shapes of a chart with: what the 48 chart styles give them,
what a series, a point or a marker states of its own, what their keys show of it, and in which order all of it is
painted. One chart a slide over the masters of the builder's `testing/consistency/decks/05_charts.pptx`, under
themes whose three fill, line and effect styles are told apart by what they paint.

| Module | Holds |
| --- | --- |
| `kinds` | the plot areas of the kinds of charts, written from what their series state |
| `themes` | the themes: three opacities and widths (`told`, `faint`), three shadows without a blur (`shadowed`), a tile and a picture in the shape's colour (`pictured`), first line styles of other forms: a dash, two lines, a gradient, a pattern, none (`dashed`, `doubled`, `centred`, `graded`, `hatched`, `bare`), the theme of Office 2007 (`older`), light text on a dark ground (`dark`) |
| `cases` | the decks about fills, borders, effects and keys, each a theme and what its slides state |
| `forms` | the decks about the first line style, about shapes lit by scenes of their own and about minor marks and lines without a width |
| `solids` | the decks about the faces, the walls and the effects of solid charts |

```bash
PYTHONPATH=<folder of probe_deck.py> python3 make_decks.py <work-dir> <prefix> [<deck> ...]
python3 -I read.py <work-dir>/<prefix><deck>.json <deck.pptx> <deck.pdf> <deck>.json
```

`make_decks.py` writes the decks named, or all of them, and beside each what its slides state. PowerPoint exports a
deck as a PDF, and `read.py` (PyMuPDF) writes its readings: the theme, and per slide the chart part and every fill,
line, gradient, pattern, picture and shadow of its page in the order they are painted in.
`crates/typecore-render/src/chart/rig/painted.rs` draws a slide again from its readings and compares each of them. It sets
text with `advances.json`, which `advances.py <font folder> advances.json` (fontTools) writes: how wide the letters of the
decks are in the fonts PowerPoint set them in. The folder holds the readings `chart/dress/decks.rs` compares with; those of
the other decks are written again as above.

| Deck | Slides | What varies |
| --- | --- | --- |
| `told-1` to `told-6` | 418 | no style and 18 styles, three of each row of eight, for 22 kinds of charts |
| `dark`, `faint` | 88 | styles on a dark ground, and under a theme whose first fill and line are not opaque |
| `shadows-1`, `shadows-2` | 84 | a style of each row for 14 kinds, each effect style of the theme a shadow of its own |
| `older-1` to `older-3` | 70 | the same under gradients, bevels and soft shadows |
| `pictured` | 51 | the same under a tile and a picture |
| `own` | 84 | pictures, tiles, gradients and patterns that series, points and markers state, for 16 kinds |
| `parts-1`, `parts-2` | 144 | series, points and markers that state one part of their look under a style of each row |
| `lined` | 36 | lines that state their width, dash or colour alone |
| `moulded`, `raised` | 55 | parts of a look and bevels of their own under styles that bevel, columns below nought |
| `beside` | 27 | charts of two kinds, borders in a gradient, a pattern, two lines and other joins, effects of a shape |
| `lit` | 35 | the effects of series that lie over each other, and those of the other kinds |
| `joined` | 19 | an outer shadow without a blur in one list with a glow, a soft edge, a blur or an inner shadow, for 6 kinds and for markers, without a fill and with a border |
| `ruled` | 26 | the other lines of a chart in a gradient and as two lines |
| `unfilled`, `unfilled-older` | 83 | shapes, points, markers and up bars that state no fill |
| `symbols` | 41 | markers of the symbol `picture` |
| `keys`, `further`, `pulled`, `unstyled` | 139 | keys in labels and tables, fills on negative values and on the boxes of a chart, slices pulled out, charts without a style |
| `dashed`, `doubled`, `graded` | 108 | no style, 10 and 34 for 12 kinds, under first line styles that state a dash, two lines or a gradient without a width |
| `hatched`, `bare`, `centred` | 42 | the same for some kinds, under a pattern, no line, and two lines about the outline |
| `modelled`, `glazed` | 76 | light rigs, materials, bevels, cameras, extrusions and contours of columns, slices and bubbles; bevels on fills that let light through or are of several colours |
| `left`, `bare-widths`, `turned-dark` | 46 | minor tick marks, second pies of 5, 7 and 8 points, lines that state no width or 0, turned columns on a dark ground |
| `laid`, `stood` | 89 | fills on the faces, bands and walls of solid charts, their effects, borders and bevels |

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6, in Korean. Its PDF states most points on a grid of
0.24 pt, paints a gradient by samples whose ends it states as if the levels of their colours were those of a screen of
gamma 2.2, and holds bevels, blurred shadows, glows and soft edges as pictures.

*Row* is the row of eight a style stands in: 1 for the styles 1 to 8, 6 for 41 to 48. *phClr* is the colour the theme's
format styles take. All lengths are in pt.

## What a style gives a shape

A shape is a bar, a slice, a piece of a ring, an area, a filled radar, a bubble, a marker, an up or a down bar. `dk1` and `lt1`
are the theme's whatever the colour map of the master says, `tx1` follows it.

- **Fill**: the theme's first fill style in the rows 1, 2 and 5, its third one in 3, 4 and 6. *phClr* is the shape's own
  automatic colour, each point's own where they vary. No style is style 2.
- **Border**: the theme's first line style whole. In `lt1` in row 2, in `dk1` shaded by half under style 33, in the shape's own
  automatic colour shaded by half under 34, and in the accent of the style's place shaded by half under 35 to 40; none in the
  other rows. Its corners are round and its ends flat. A marker is ruled in its own colour in every row, 0.5 wide where the
  first line style is.
- **Up and down bars** are ruled in `tx1` in the rows 1 and 2, in `dk1` under 33 and 34 and in the accent of the place at a 25 %
  shade under 35 to 40, and not in the rows 3, 4 and 6. An up bar is `dk1` at a 25 % tint in place 1 of a row, at a 5 % tint in
  place 2, a down bar at an 85 % and a 95 % tint; in the other places they are the accent at a 25 % tint and at a 25 % shade. Up
  bars are `lt1` in row 5, and under style 42 they are `lt1` and the down bars `dk1`.
- **Effects**: the theme's first effect style in row 2, its second in 3, its third in 4 and 6; none in 1 and 5. The scene and the
  bevel of that style light the shape and its key, its shadow lies under the shape alone. Lines take none.
- **The slice for the second pie** of *n* points is drawn in the entry *n* of the automatic colours of *n*, which counts one on
  from the last without raising the count.

## Lines

Every line a chart does not state is the theme's first line style whole: its width, its dash, its ends, its compound, its
gradient or pattern. A first line style without a fill draws none of them, one without a width draws them 0.75 wide.

| Lines | Rows 1 to 4 | 33, 34 | 35 to 40 | Row 6 |
| --- | --- | --- | --- | --- |
| axes, tick marks, major gridlines | `tx1` | `dk1` | `dk1` | `dk1` |
| minor gridlines | `tx1`, 50 % tint | the same | the same | `tx1`, 90 % tint |
| error bars | `tx1` | `dk1` | `dk1` | `lt1` |
| drop, high-low, leader and series lines, trendlines | `tx1` | `dk1` | `dk1`, 25 % shade | `lt1` |
| data tables | `tx1`, 75 % tint | `dk1`, 75 % tint | the same | `lt1` |

- The line of a **series** is that line in the colour of the series, 3 times as wide in row 1, 5 times in 2, 3, 5 and 6 and
  7 times in row 4, with round ends and corners. Under a first line style without a width it is 0.75 wide in every row.
- The lines of series and **trendlines** have round ends, on the plot and in their keys, whatever the first line style states.
  The ends of all others are its own.
- An automatic **marker** beside a line *w* wide is 2*w* + 3 across, rounded down. One that states its symbol and no size is 5
  across.
- A line that states a width of 0 keeps it: the page holds none, a picture shows it a pixel wide
  (`text-outline-width`). One that states a line without a width is 0.75 wide.
- A **gradient** runs over what is stroked at once: the whole line of a series; all major gridlines of an axis, all its minor
  ones, all its major marks, all its minor ones; the error bar of a point with its caps; all lines between the bars of a stacked
  series; the borders of all bars of a series whose points do not vary, of all up bars, of all down bars. Drop lines, high-low
  lines and trendlines are stroked one by one. The run covers what is painted: half the width of the line on either side of a
  stroke, past both of its ends where they are round and past its last one alone where they are flat. In the border of a bubble
  it covers the bubble and half the width the border states.
- Two lines are drawn as two.
- `algn="in"` draws a border inside its shape and a line that is not closed on the right of its way.

## Reliefs

A shape with a bevel, an extrusion, a contour or a scene, of its own or of the style's effect style, is lit as a shape of a
slide with the same scene. The bars of a series are one solid where the points do not vary: a turned camera turns them together.
A bevel begins at the outer edge of the border, its strips show the fill lit, and as clear as the fill is. A scene without an
`a:sp3d` lights nothing where its camera looks straight at the shape; with an empty `a:sp3d` it lights the shape.

## What a shape states of its own

- The fill, the line, the effects and the bevel each take the place of the style's by themselves; what a shape leaves out
  is the style's, in its automatic colour. An empty `c:spPr` states nothing, an empty `a:effectLst` takes the shadow away,
  and a line with `a:noFill` the border.
- A line lays what it states, its fill, its width, its dash, over the style's border. Where the style gives none, a line without
  a fill draws nothing and one without a width is 0.75 wide.
- A point that has a `c:spPr` of its own leaves the rest to the style and not to its series.
- **Gradient**: over the box of each shape at the angle it states, whatever the box is; a round one from the middle of the box
  to its corners. **Border** in a gradient: over the box of the shape and the width of the line, and over the box of all bars of
  a series together where the points do not vary.
- **Picture**: stretched over the box of each shape with the insets of `a:fillRect`. Under `c:pictureFormat` `stack` and
  `stackScale` it stands on the axis, copy on copy.
- **Tile**: from the point of the box that `algn` names, copies of the picture at its own size and `sx` and `sy` of it, moved
  by `tx` and `ty`, every other one turned over under `flip`. `c:pictureFormat` `stretch` leaves it as it is, and `stack`
  and `stackScale` stand whole pictures on each other in its place. A picture is as large as its pixels at the resolution it
  states, at 144 to the inch where it states none.
- **Key**: a square, or a circle for bubbles, in all of the look of its series or its point, laid over the key: the gradient,
  the picture, the tile from the key's corner, the border, the bevel, the inner effects and the preset shadow. Not the outer
  shadow, not the glow, and no copies of a stacked picture. In a chart of two kinds a key is as wide as that of a line.

## Shapes without a fill

- The style's border and shadow stay. A shadow is that of the shape as if it were filled, opaque, and shown only round it; a
  preset shadow too. A glow is that of the border alone. An inner shadow, an overlay and a bevel are not drawn.
- A bar below nought that turns its fill round stays without one.

## Negative values

A series with `c:invertIfNegative` draws a bar below nought

- white where its fill is solid, or stated by `c14:invertSolidFillFmt` in that colour, with the style's border or, where that
  gives none, one of `dk1` 0.75 wide, and with the style's shadow and bevel;
- with the gradient turned round and with the colours of a pattern exchanged, without a border of its own;
- with a picture as it is.

The key shows the look of the values above nought.

## Markers of the symbol `picture`

- The marker is the picture at its own size, 64 pixels that state no resolution 32 wide, whatever `c:size` says; a
  picture that is not square keeps its shape. A tile covers the same box.
- Every marker has an outline 0.5 wide in the automatic colour of its series, or the line it states.
- In the key the longer side is at most 10 beside names of 18.
- Where no picture is stated nothing is drawn. A label beside or over the marker keeps clear of half its longer side.

## Order

- **Chart**: the fill of the chart space; the fill of the plot area, the gridlines, the minor ones first, the border of the plot
  area, the series, the axes, the names, the legend, cut at the frame; and over them the border of the chart space.
- **Marks** of an axis: the minor ones, one at every minor unit and so at the major ones too, then the major ones.
- **Series**: the outer shadows of the shapes of every series, then each shape: its glow, over what was drawn before it, its
  fill with the inner effects, and its border.
- **Lines and markers**: the shadows of the lines and the markers of every series, after the error bars and under every line; then
  for each series the glow of its line, the glows of its markers, its line and its markers.
- **Up and down bars**: the high-low lines; the shadows of the up bars, their fills and their borders; the same of the down bars.
- **Data table**: each row its rules and uprights in one path, then the keys of that row.
- **Outer shadow**: cast from the shape as its glow, its soft edge and its blur leave it; an inner shadow changes nothing
  of it. It lies under the whole of the shape, so that a soft edge shows it.
- **Bars** of a series: the bars that have a look of their own or stand for a negative value first, each with its border, then
  the others and their borders over all of them, their preset shadows and their glows under them all. Where the points vary, and
  where the fill is a gradient or a picture, each bar with its border.
