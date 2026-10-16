# Equation width probe

Settles where PowerPoint breaks a displayed equation wider than its column, and how wide it
measures each line to decide: the long equation of the fixture `equation-wrap.pptx` (the feature
deck's `math/equation-wrap`, `y=a+b-c+d-e+f-g+h-i+j-k+l-m`, one glyph a member) stands alone in a text box, one box a slide,
the box's column stepping across the widths where the equation breaks.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes the decks over the masters of `testing/fixtures/equation-wrap.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`FIXTURES_COMMIT`)
(`../probe_deck.py`); `run.sh` has PowerPoint draw them through `testing/reference render`, and
`read.py` (PyMuPDF) writes `readings.json`: for every box its column, insets and size, and for
each line PowerPoint set the members it holds, its glyphs' extent and every glyph's origin in pt.

| Deck | Size | Insets | Alignment | Columns |
| --- | --- | --- | --- | --- |
| `s14`, `s18`, `s24`, `s32` | 14, 18, 24, 32 pt, `a:rPr sz` on every run | 8 px | centred | 120 to 600 px at 18 pt in steps of 15, scaled by size / 18 |
| `s18-inset0`, `s18-inset16` | 18 pt | 0 and 16 px | centred | as `s18` |
| `s18-left` | 18 pt | 8 px | left | as `s18` |
| `bare` | the master's, runs without properties as the fixture writes them | 8 px | centred | as `s18` |

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, Cambria Math; PowerPoint drew this probe
and `../emf-pen` in one session of 173 s, the reference tool's build included.

- **Where it breaks**: before an operator. `y` stands alone, and each line after it takes as
  many members as fit, starting at the block's left edge. The block is centred in the column as a
  whole (left aligned in `s18-left`).
- **The width it breaks at**: the column itself. The decks with insets of 0, 8 and 16 px and the
  left-aligned deck break at the same members for the same column.
- **How wide a line is**: each glyph stands after the one before it by that glyph's advance at
  the size it is laid out at, rounded half away from zero to 1/8 pt (1/576 inch), plus its italic
  correction and the space after it (4/18 em beside `+` and `-`, 5/18 em beside `=`), both exact.
  Every step between neighbouring glyphs on every slide agrees with that to 0.003 pt at all four
  sizes; the operators' advance of 0.747 em comes to 13.5 pt at 18 pt and 17.875 pt at 24 pt, and
  `h`'s 13.3125 pt at 24 pt to 13.375.
- **The comparison**: a line fits when its width, rounded to 1/8 pt, is no wider than the column
  rounded the same way: at 32 pt a line of 320.254 pt fits a column of 320.25 pt, at 18 pt a line of
  213.275 pt breaks in a column of 213 pt (`math/equation-wrap`) and fits one of 213.75 pt.

`readings.json` holds every reading. `vendor/formulary` rounds the advances and compares the
widths by the last two results (`LayoutOptions::advance_step`, set by `slideglance-math` to
`ADVANCE_STEP_PT`), `slideglance-math` writes italic corrections to seven decimals of an em, and
`crates/slideglance-math/tests/cambria_measured/wrap.rs` sets every box whose glyphs all reached
the page and compares its lines and every step with these readings.
