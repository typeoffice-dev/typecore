# Chart styles probe

Settles what PowerPoint fills, outlines and shades the shapes of a chart with: what the 48 chart styles give them,
what a series, a point or a marker states of its own, what their keys show of it, and in which order all of it is
painted. One chart a slide over the masters of the builder's `testing/consistency/decks/05_charts.pptx`, under
themes whose three fill, line and effect styles are told apart by what they paint.

| Module | Holds |
| --- | --- |
| `kinds` | the plot areas of the kinds of charts, written from what their series state |
| `themes` | the themes: three opacities and widths (`told`, `faint`), three shadows without a blur (`shadowed`), a tile and a picture in the shape's colour (`pictured`), the theme of Office 2007 (`older`), light text on a dark ground (`dark`) |
| `cases` | the decks, each a theme and what its slides state |

```bash
PYTHONPATH=<folder of probe_deck.py> python3 make_decks.py <work-dir> <prefix> [<deck> ...]
python3 -I read.py <work-dir>/<prefix><deck>.json <deck.pptx> <deck.pdf> <deck>.json
```

`make_decks.py` writes the decks named, or all of them, and beside each what its slides state. PowerPoint exports a
deck as a PDF, and `read.py` (PyMuPDF) writes its readings: the theme, and per slide the chart part and every fill,
line, gradient, pattern, picture and shadow of its page in the order they are painted in.
`crates/typecore-render/src/chart/rig/painted.rs` draws a slide again from its readings and compares each of them.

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

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6. Its PDF states most points on a grid of 0.24 pt, paints
a gradient by samples in a linear colour space, and holds bevels, blurred shadows, glows and soft edges as pictures.

*Row* is the row of eight a style stands in: 1 for the styles 1 to 8, 6 for 41 to 48. *phClr* is the colour the theme's
format styles take. All lengths are in pt.

## What a style gives a shape

A shape is a bar, an area, a slice, a piece of a ring or a filled radar.

- **Fill**: the theme's first fill style in the rows 1, 2 and 5, its third one in 3, 4 and 6. *phClr* is the shape's own
  automatic colour, each point's own where they vary. No style is style 2.
- **Border**: the theme's first line style, its width and its opacity with it. In `lt1` in row 2, in `dk1` shaded by half
  under style 33, in the shape's own automatic colour shaded by half under 34, and in the accent of the style's place
  shaded by half under 35 to 40; none in the other rows. Its corners are round and its ends flat.
- **Effects**: the theme's first effect style in row 2, its second in 3, its third in 4 and 6; none in 1 and 5. The bevel of
  that style lies on the shape and on its key, its shadow under the shape alone.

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
  gives none, one of `tx1` 0.75 wide, and with the style's shadow and bevel;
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

- **Chart**: the fill of the chart space; the plot area, the gridlines, the minor ones first, the series, the axes, the
  names, the legend, cut at the frame; and over them the border of the chart space.
- **Series**: the outer shadows of the shapes of every series, then each shape: its glow, over what was drawn before it, its
  fill with the inner effects, and its border.
- **Outer shadow**: cast from the shape as its glow, its soft edge and its blur leave it; an inner shadow changes nothing
  of it. It lies under the whole of the shape, so that a soft edge shows it.
- **Bars** of a series: the bars that have a look of their own or stand for a negative value first, each with its border, then
  the others and their borders over all of them, their glow under them all. Where the points vary, each bar with its border.
